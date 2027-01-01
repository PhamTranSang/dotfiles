//! Reads what the kernel tells about the machine and its processes.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::gpu::{self, Gpu};

const PAGE: u64 = 4096;
const SECTOR: u64 = 512;
/// The flag of a thread of the kernel, PF_KTHREAD.
const KERNEL: u64 = 0x0020_0000;

/// A process; the start time tells it from a later one with the same number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Id {
    pub pid: i32,
    pub start: u64,
}

#[derive(Clone, Debug)]
pub struct Process {
    pub id: Id,
    pub parent: i32,
    /// A thread of the kernel, not a program.
    pub kernel: bool,
    pub name: String,
    pub command: String,
    /// Empty when it belongs to someone else.
    pub program: PathBuf,
    pub uid: u32,
    pub user: String,
    pub state: char,
    pub threads: u32,
    /// Share of the whole machine in percent.
    pub cpu: f64,
    /// Bytes of its own, without what it shares with others.
    pub memory: u64,
    /// Bytes per second, unknown for processes of others.
    pub disk: Option<f64>,
    /// Percent of the graphics processor, where it can be read.
    pub gpu: Option<f64>,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub cached: u64,
    pub swap_total: u64,
    pub swap_free: u64,
}

/// Bytes per second in and out.
#[derive(Clone, Copy, Default, Debug)]
pub struct Flow {
    pub input: f64,
    pub output: f64,
}

#[derive(Clone, Default, Debug)]
pub struct Machine {
    pub cpu: f64,
    /// Percent of each hardware thread.
    pub cores: Vec<f64>,
    pub frequency: Option<f64>,
    pub temperature: Option<f64>,
    pub memory: Memory,
    pub disk: Flow,
    /// Percent of the time in which the busiest disk worked.
    pub disk_busy: f64,
    pub network: Flow,
    pub gpu: Option<Gpu>,
    pub uptime: f64,
}

/// What does not change while a process runs the same program.
struct Fixed {
    short_name: String,
    name: String,
    command: String,
    program: PathBuf,
    uid: u32,
}

struct Before {
    fixed: Fixed,
    ticks: u64,
    disk: Option<u64>,
}

#[derive(Default)]
struct Counters {
    /// Busy and all ticks: first of the machine, then of each thread.
    cpu: Vec<(u64, u64)>,
    disks: HashMap<String, [u64; 3]>,
    network: (u64, u64),
}

pub struct Sampler {
    processes: HashMap<Id, Before>,
    counters: Counters,
    at: Instant,
    users: HashMap<u32, String>,
    temperature: Option<PathBuf>,
    gpu: gpu::Meter,
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn number(text: Option<&str>) -> u64 {
    text.and_then(|text| text.parse().ok()).unwrap_or(0)
}

fn names(directory: &str) -> Vec<String> {
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

impl Sampler {
    pub fn new() -> Self {
        let users = read("/etc/passwd")
            .lines()
            .filter_map(|line| {
                let mut fields = line.split(':');
                let name = fields.next()?.to_owned();
                Some((fields.nth(1)?.parse().ok()?, name))
            })
            .collect();
        Sampler {
            processes: HashMap::new(),
            counters: Counters::read(),
            at: Instant::now(),
            users,
            temperature: temperature_sensor(),
            gpu: gpu::Meter::new(),
        }
    }

    /// The rates are means since the last call.
    pub fn sample(&mut self) -> (Machine, Vec<Process>) {
        let seconds = self.at.elapsed().as_secs_f64().max(0.001);
        self.at = Instant::now();
        let counters = Counters::read();
        let before = std::mem::replace(&mut self.counters, counters);
        let mut machine = self.machine(&before, seconds);
        let total = |counters: &Counters| counters.cpu.first().map_or(0, |cpu| cpu.1);
        let ticks = total(&self.counters).saturating_sub(total(&before)).max(1);
        self.gpu.begin();
        let processes = self.read_processes(ticks as f64, seconds);
        machine.gpu = self.gpu.finish();
        (machine, processes)
    }

    fn machine(&self, before: &Counters, seconds: f64) -> Machine {
        let now = &self.counters;
        let mut cpu = now.cpu.iter().zip(&before.cpu).map(|(now, before)| {
            let all = now.1.saturating_sub(before.1).max(1);
            now.0.saturating_sub(before.0) as f64 * 100.0 / all as f64
        });
        let rate = |now: u64, before: u64| now.saturating_sub(before) as f64 / seconds;
        let mut disk = Flow::default();
        let mut disk_busy: f64 = 0.0;
        for (name, now) in &now.disks {
            let before = before.disks.get(name).unwrap_or(now);
            disk.input += rate(now[0], before[0]);
            disk.output += rate(now[1], before[1]);
            // Milliseconds of work in each second.
            disk_busy = disk_busy.max(rate(now[2], before[2]) / 10.0);
        }
        Machine {
            cpu: cpu.next().unwrap_or(0.0),
            cores: cpu.collect(),
            frequency: frequency(),
            temperature: self
                .temperature
                .as_ref()
                .and_then(|path| read(path).trim().parse().ok())
                .map(|millis: f64| millis / 1000.0),
            memory: memory(&read("/proc/meminfo")),
            disk,
            disk_busy: disk_busy.min(100.0),
            network: Flow {
                input: rate(now.network.0, before.network.0),
                output: rate(now.network.1, before.network.1),
            },
            gpu: None,
            uptime: read("/proc/uptime")
                .split(' ')
                .next()
                .and_then(|text| text.parse().ok())
                .unwrap_or(0.0),
        }
    }

    fn read_processes(&mut self, ticks: f64, seconds: f64) -> Vec<Process> {
        let mut seen = HashMap::new();
        let mut processes = Vec::new();
        for pid in names("/proc").iter().filter_map(|name| name.parse().ok()) {
            let directory = PathBuf::from(format!("/proc/{pid}"));
            // Empty when it has just ended.
            let Some(stat) = Stat::parse(&read(directory.join("stat"))) else {
                continue;
            };
            let id = Id {
                pid,
                start: stat.start,
            };
            let before = self.processes.remove(&id);
            let past = before.as_ref().map(|before| (before.ticks, before.disk));
            let fixed = match before {
                Some(before) if before.fixed.short_name == stat.name => before.fixed,
                _ => Fixed::read(&directory, &stat.name),
            };
            // Threads of the kernel have neither; there are many of them.
            let file = |name: &str| match stat.kernel {
                true => String::new(),
                false => read(directory.join(name)),
            };
            let disk = io_bytes(&file("io"));
            let (old_ticks, old_disk) = past.unwrap_or((stat.ticks, disk));
            let statm = file("statm");
            let mut pages = statm.split(' ').skip(1).map(|text| number(Some(text)));
            let (resident, shared) = (pages.next().unwrap_or(0), pages.next().unwrap_or(0));
            processes.push(Process {
                id,
                parent: stat.parent,
                kernel: stat.kernel,
                name: fixed.name.clone(),
                command: fixed.command.clone(),
                program: fixed.program.clone(),
                uid: fixed.uid,
                user: self
                    .users
                    .get(&fixed.uid)
                    .cloned()
                    .unwrap_or_else(|| fixed.uid.to_string()),
                state: stat.state,
                threads: stat.threads,
                cpu: stat.ticks.saturating_sub(old_ticks) as f64 * 100.0 / ticks,
                memory: resident.saturating_sub(shared) * PAGE,
                gpu: match stat.kernel {
                    true => None,
                    false => self.gpu.process(id, &directory),
                },
                disk: disk
                    .map(|disk| disk.saturating_sub(old_disk.unwrap_or(disk)) as f64 / seconds),
            });
            let now = Before {
                fixed,
                ticks: stat.ticks,
                disk,
            };
            seen.insert(id, now);
        }
        self.processes = seen;
        processes
    }
}

struct Stat {
    name: String,
    state: char,
    parent: i32,
    kernel: bool,
    ticks: u64,
    threads: u32,
    start: u64,
}

impl Stat {
    /// The name may hold spaces and brackets, so the last bracket ends it.
    fn parse(text: &str) -> Option<Self> {
        let (head, rest) = text.rsplit_once(") ")?;
        let fields: Vec<&str> = rest.split_ascii_whitespace().collect();
        let field = |index: usize| fields.get(index).copied();
        Some(Stat {
            name: head.split_once('(')?.1.to_owned(),
            state: field(0)?.chars().next()?,
            parent: field(1)?.parse().ok()?,
            kernel: number(field(6)) & KERNEL != 0,
            ticks: number(field(11)) + number(field(12)),
            threads: number(field(17)) as u32,
            start: field(19)?.parse().ok()?,
        })
    }
}

/// The start time of a process that has not ended.
pub fn start_of(pid: i32) -> Option<u64> {
    let stat = Stat::parse(&read(format!("/proc/{pid}/stat")))?;
    (!matches!(stat.state, 'Z' | 'X')).then_some(stat.start)
}

impl Fixed {
    fn read(directory: &Path, short_name: &str) -> Self {
        let command = read(directory.join("cmdline"));
        let first = command.split('\0').next().unwrap_or_default();
        // The kernel cuts names after 15 letters; the command has all of it.
        let whole = first.rsplit('/').next().unwrap_or_default();
        let whole = whole.split(' ').next().unwrap_or_default();
        let name = if short_name.len() == 15 && whole.starts_with(short_name) {
            whole
        } else {
            short_name
        };
        let mut program = fs::read_link(directory.join("exe")).unwrap_or_default();
        // After an update of its package.
        if let Some(path) = program.to_str().and_then(|p| p.strip_suffix(" (deleted)")) {
            program = path.into();
        }
        Fixed {
            short_name: short_name.to_owned(),
            name: name.to_owned(),
            command: command.trim_end_matches('\0').replace('\0', " "),
            program,
            uid: fs::metadata(directory).map_or(0, |data| data.uid()),
        }
    }
}

fn io_bytes(text: &str) -> Option<u64> {
    let field = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        line.trim().parse::<u64>().ok()
    };
    Some(field("read_bytes:")? + field("write_bytes:")?)
}

impl Counters {
    fn read() -> Self {
        let cpu = read("/proc/stat")
            .lines()
            .take_while(|line| line.starts_with("cpu"))
            .map(|line| {
                // The guest times after these are already part of them.
                let fields = line.split_ascii_whitespace().skip(1).take(8);
                let ticks: Vec<u64> = fields.map(|text| number(Some(text))).collect();
                let all = ticks.iter().sum();
                // All but idle and iowait.
                let rest: u64 = ticks.iter().skip(3).take(2).sum();
                (all - rest, all)
            })
            .collect();
        // Real devices only: no partitions, zram, bridges or tunnels.
        let disks = names("/sys/block")
            .into_iter()
            .filter(|name| Path::new(&format!("/sys/block/{name}/device")).exists())
            .map(|name| {
                let stat = read(format!("/sys/block/{name}/stat"));
                let fields: Vec<&str> = stat.split_ascii_whitespace().collect();
                let field = |index: usize| number(fields.get(index).copied());
                (name, [field(2) * SECTOR, field(6) * SECTOR, field(9)])
            })
            .collect();
        let network = network_devices()
            .iter()
            .map(|name| {
                let bytes = |which: &str| {
                    let path = format!("/sys/class/net/{name}/statistics/{which}_bytes");
                    number(Some(read(path).trim()))
                };
                (bytes("rx"), bytes("tx"))
            })
            .fold((0, 0), |sum, next| (sum.0 + next.0, sum.1 + next.1));
        Counters {
            cpu,
            disks,
            network,
        }
    }
}

pub fn network_devices() -> Vec<String> {
    let mut devices = names("/sys/class/net");
    devices.retain(|name| Path::new(&format!("/sys/class/net/{name}/device")).exists());
    devices.sort();
    devices
}

fn memory(text: &str) -> Memory {
    let field = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name));
        number(line.and_then(|rest| rest.split_ascii_whitespace().next())) * 1024
    };
    Memory {
        total: field("MemTotal:"),
        available: field("MemAvailable:"),
        cached: field("Cached:") + field("Buffers:") + field("SReclaimable:"),
        swap_total: field("SwapTotal:"),
        swap_free: field("SwapFree:"),
    }
}

/// The mean of all threads in GHz.
fn frequency() -> Option<f64> {
    let speeds: Vec<f64> = names("/sys/devices/system/cpu/cpufreq")
        .iter()
        .filter_map(|policy| {
            let path = format!("/sys/devices/system/cpu/cpufreq/{policy}/scaling_cur_freq");
            read(path).trim().parse::<f64>().ok()
        })
        .collect();
    (!speeds.is_empty()).then(|| speeds.iter().sum::<f64>() / speeds.len() as f64 / 1e6)
}

/// Of the whole processor, on Intel or AMD.
fn temperature_sensor() -> Option<PathBuf> {
    names("/sys/class/hwmon").iter().find_map(|name| {
        let directory = PathBuf::from(format!("/sys/class/hwmon/{name}"));
        let driver = read(directory.join("name"));
        matches!(driver.trim(), "coretemp" | "k10temp" | "zenpower")
            .then(|| directory.join("temp1_input"))
    })
}

pub fn cpu_model() -> String {
    read("/proc/cpuinfo")
        .lines()
        .find_map(|line| line.strip_prefix("model name"))
        .map(|rest| rest.trim_start_matches([' ', '\t', ':']).to_owned())
        .unwrap_or_else(|| "Processor".into())
}

pub fn disk_model() -> String {
    let models: Vec<String> = names("/sys/block")
        .iter()
        .map(|name| read(format!("/sys/block/{name}/device/model")))
        .map(|model| model.trim().to_owned())
        .filter(|model| !model.is_empty())
        .collect();
    models.join(", ")
}

/// Used and all bytes of the file system at `path`.
pub fn space(path: &str) -> Option<(u64, u64)> {
    let space = rustix::fs::statvfs(path).ok()?;
    let used = space.f_blocks.saturating_sub(space.f_bfree);
    Some((used * space.f_frsize, space.f_blocks * space.f_frsize))
}

#[cfg(test)]
mod tests {
    use super::{Instant, Sampler, Stat};

    #[test]
    fn reads_a_name_with_brackets() {
        let text = "42 (a) b (c)) S 7 42 42 0 -1 4 1 2 3 4 100 50 0 0 20 0 9 0 1234 5 6";
        let stat = Stat::parse(text).unwrap();
        assert_eq!(stat.name, "a) b (c)");
        assert_eq!((stat.state, stat.parent, stat.ticks), ('S', 7, 150));
        assert_eq!((stat.threads, stat.start), (9, 1234));
        assert!(Stat::parse("").is_none());
    }

    #[test]
    fn finds_itself_working() {
        let mut sampler = Sampler::new();
        sampler.sample();
        let start = Instant::now();
        while start.elapsed().as_millis() < 400 {
            std::hint::black_box(0);
        }
        let (machine, processes) = sampler.sample();
        let me = std::process::id() as i32;
        let me = processes.iter().find(|process| process.id.pid == me);
        let me = me.expect("this process");
        // One busy thread of the machine.
        let one = 100.0 / machine.cores.len() as f64;
        assert!(me.cpu > one * 0.7, "{} of {one}", me.cpu);
        assert!(me.memory > 0 && me.disk.is_some());
        assert!(machine.cpu > one * 0.7 && machine.cpu <= 100.0);
        assert!(machine.memory.available < machine.memory.total);
    }
}
