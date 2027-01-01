//! Use of the graphics processor, from the files that the kernel describes in
//! Documentation/gpu/drm-usage-stats.rst.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::sample::Id;

/// A browser has thousands of open files, so only every so many samples all of
/// them are searched for graphics devices. Between, those found are read again.
const SEARCH: u32 = 5;

/// Nanoseconds of work by engine, such as "render" and "video".
type Engines = HashMap<String, u64>;

/// An open graphics device. Several files, also of different processes, can
/// lead to the same one.
type Client = (String, u64);

#[derive(Clone, Copy, Default, Debug)]
pub struct Gpu {
    /// Percent of the time in which it did not sleep, whoever used it.
    pub awake: Option<f64>,
    /// Percent of the busiest engine, of the processes that can be read.
    pub programs: f64,
    /// Percent of the engine for videos.
    pub video: f64,
    /// MHz.
    pub speed: Option<f64>,
    /// Bytes that the same processes hold.
    pub memory: u64,
}

pub struct Meter {
    card: Option<PathBuf>,
    before: HashMap<Client, Engines>,
    now: HashMap<Client, Engines>,
    /// Of this sample, by device and engine.
    load: HashMap<(String, String), f64>,
    memory: u64,
    /// The open graphics devices of each process, now and before.
    files: HashMap<Id, Vec<OsString>>,
    known: HashMap<Id, Vec<OsString>>,
    round: u32,
    asleep: Option<u64>,
    at: Instant,
    seconds: f64,
}

/// What one file of a process tells.
#[derive(Debug, PartialEq)]
struct Usage {
    client: Client,
    engines: Engines,
    memory: u64,
}

fn number(path: PathBuf) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// The first graphics card, such as /sys/class/drm/card1.
pub fn card() -> Option<PathBuf> {
    let mut cards: Vec<PathBuf> = fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let digits = name.strip_prefix("card").unwrap_or("-");
            digits.chars().all(|digit| digit.is_ascii_digit()) && path.join("device").exists()
        })
        .collect();
    cards.sort();
    cards.into_iter().next()
}

impl Meter {
    pub fn new() -> Self {
        let card = card();
        Meter {
            files: HashMap::new(),
            known: HashMap::new(),
            round: 0,
            asleep: card.as_deref().and_then(asleep),
            card,
            before: HashMap::new(),
            now: HashMap::new(),
            load: HashMap::new(),
            memory: 0,
            at: Instant::now(),
            seconds: 1.0,
        }
    }

    /// Before the processes of a sample.
    pub fn begin(&mut self) {
        self.seconds = self.at.elapsed().as_secs_f64().max(0.001);
        self.at = Instant::now();
        self.before = std::mem::take(&mut self.now);
        self.known = std::mem::take(&mut self.files);
        self.round = self.round.wrapping_add(1);
        self.load.clear();
        self.memory = 0;
    }

    /// Percent of the engine that the process uses most. Unknown for those of
    /// others, and for sway, which has a special right.
    pub fn process(&mut self, id: Id, directory: &Path) -> Option<f64> {
        // Not all processes in the same second.
        let search = self
            .round
            .wrapping_add(id.pid as u32)
            .is_multiple_of(SEARCH);
        let files = match self.known.remove(&id) {
            Some(files) if !search => files,
            _ => devices(directory)?,
        };
        let mut own: HashMap<(String, String), f64> = HashMap::new();
        for file in &files {
            let info = directory.join("fdinfo").join(file);
            let Some(usage) = parse(&fs::read_to_string(info).unwrap_or_default()) else {
                continue;
            };
            if self.now.contains_key(&usage.client) {
                continue;
            }
            self.memory += usage.memory;
            let before = self.before.get(&usage.client);
            let mut engines = usage.engines;
            for (engine, time) in &mut engines {
                let before = before.and_then(|before| before.get(engine));
                let before = before.copied().unwrap_or(*time);
                // It may run back for a moment.
                *time = before.max(*time);
                let part = (*time - before) as f64 / 1e7 / self.seconds;
                let key = (usage.client.0.clone(), engine.clone());
                *own.entry(key.clone()).or_default() += part;
                *self.load.entry(key).or_default() += part;
            }
            self.now.insert(usage.client, engines);
        }
        self.files.insert(id, files);
        Some(own.into_values().fold(0.0, f64::max).min(100.0))
    }

    /// After the processes.
    pub fn finish(&mut self) -> Option<Gpu> {
        let card = self.card.as_deref()?;
        let asleep = asleep(card);
        let awake = asleep.zip(self.asleep).map(|(now, before)| {
            let share = now.saturating_sub(before) as f64 / 10.0 / self.seconds;
            (100.0 - share).clamp(0.0, 100.0)
        });
        self.asleep = asleep;
        let most = |fits: fn(&str) -> bool| {
            let engines = self.load.iter().filter(|((_, engine), _)| fits(engine));
            engines
                .map(|(_, &load)| load)
                .fold(0.0, f64::max)
                .min(100.0)
        };
        Some(Gpu {
            awake,
            programs: most(|_| true),
            video: most(|engine| engine.starts_with("video") || engine.starts_with("dec")),
            // The real speed is 0 in the many short naps; then the wanted one.
            speed: ["gt_act_freq_mhz", "gt_cur_freq_mhz"]
                .iter()
                .filter_map(|name| number(card.join(name)))
                .find(|&speed| speed > 0)
                .map(|speed| speed as f64),
            memory: self.memory,
        })
    }
}

/// The numbers of the open files that are graphics devices.
fn devices(directory: &Path) -> Option<Vec<OsString>> {
    let files = fs::read_dir(directory.join("fd")).ok()?.flatten();
    let devices = files.filter(|file| {
        let target = fs::read_link(file.path()).unwrap_or_default();
        target.starts_with("/dev/dri")
    });
    Some(devices.map(|file| file.file_name()).collect())
}

/// Milliseconds of sleep since the start of the machine, on Intel.
fn asleep(card: &Path) -> Option<u64> {
    number(card.join("gt/gt0/rc6_residency_ms"))
}

/// `None` without times: then nothing is known of its use.
fn parse(text: &str) -> Option<Usage> {
    let mut client = None;
    let mut device = String::new();
    let mut engines = Engines::new();
    let mut capacity = HashMap::new();
    let mut memory = 0;
    for (key, value) in text.lines().filter_map(|line| line.split_once(':')) {
        let value = value.trim();
        let mut words = value.split_whitespace();
        let amount: Option<u64> = words.next().and_then(|word| word.parse().ok());
        if key == "drm-pdev" {
            device = value.to_owned();
        } else if key == "drm-client-id" {
            client = amount;
        } else if let Some(engine) = key.strip_prefix("drm-engine-capacity-") {
            capacity.insert(engine, amount?);
        } else if let Some(engine) = key.strip_prefix("drm-engine-") {
            engines.insert(engine.to_owned(), amount?);
        } else if key.starts_with("drm-resident-") {
            memory += amount?
                * match words.next() {
                    Some("KiB") => 1024,
                    Some("MiB") => 1024 * 1024,
                    _ => 1,
                };
        }
    }
    // Some engines are several of a kind.
    for (engine, time) in &mut engines {
        *time /= capacity.get(engine.as_str()).copied().unwrap_or(1).max(1);
    }
    (!engines.is_empty()).then_some(Usage {
        client: (device, client?),
        engines,
        memory,
    })
}

/// From the list of names that comes with the package hwdata.
pub fn model() -> String {
    let id = |card: &Path, which: &str| {
        let id = fs::read_to_string(card.join("device").join(which)).ok()?;
        Some(id.trim().trim_start_matches("0x").to_owned())
    };
    let name = || {
        let card = card()?;
        let list = fs::read("/usr/share/hwdata/pci.ids").ok()?;
        let list = String::from_utf8_lossy(&list);
        find_name(&list, &id(&card, "vendor")?, &id(&card, "device")?)
    };
    name().unwrap_or_default()
}

fn find_name(list: &str, vendor: &str, device: &str) -> Option<String> {
    let mut lines = list.lines().skip_while(|line| !line.starts_with(vendor));
    let maker = lines.next()?.split_whitespace().nth(1)?.to_owned();
    let found = lines
        .take_while(|line| line.starts_with(['\t', '#']))
        .find_map(|line| line.strip_prefix('\t')?.strip_prefix(device))?
        .trim();
    // The name on the box is in brackets.
    let name = found
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map_or(found, |(name, _)| name);
    Some(format!("{maker} {name}"))
}

#[cfg(test)]
mod tests {
    use super::{find_name, parse};

    #[test]
    fn reads_the_use_of_a_client() {
        let text = "pos:\t0\ndrm-driver:\ti915\ndrm-client-id:\t20\n\
                    drm-pdev:\t0000:00:02.0\ndrm-total-system0:\t900 KiB\n\
                    drm-resident-system0:\t8 KiB\ndrm-resident-stolen-system0:\t0\n\
                    drm-engine-render:\t500 ns\ndrm-engine-video:\t800 ns\n\
                    drm-engine-capacity-video:\t2\n";
        let usage = parse(text).unwrap();
        assert_eq!(usage.client, ("0000:00:02.0".into(), 20));
        assert_eq!(usage.memory, 8192);
        assert_eq!(usage.engines["render"], 500);
        assert_eq!(usage.engines["video"], 400);
        assert!(parse("drm-client-id:\t20\n").is_none());
        assert!(parse("pos:\t0\n").is_none());
    }

    #[test]
    fn finds_the_name_on_the_box() {
        let list = "# ids\n1002  Advanced Micro\n\t4c8b  Wrong\n8086  Intel Corporation\n\
                    \t4c8a  Other\n\t4c8b  RocketLake-S GT1 [UHD Graphics 730]\n\
                    \t\t1849 4c8b  Board\n\t4c8c  Plain\nffff  Last\n\t4c8d  No\n";
        let name = |device| find_name(list, "8086", device);
        assert_eq!(name("4c8b").as_deref(), Some("Intel UHD Graphics 730"));
        assert_eq!(name("4c8c").as_deref(), Some("Intel Plain"));
        assert_eq!(name("4c8d"), None);
    }
}
