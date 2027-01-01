//! Numbers as text.

pub fn bytes(bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let digits = if value >= 99.95 || unit == 0 { 0 } else { 1 };
    format!("{value:.digits$} {}", UNITS[unit])
}

pub fn rate(value: f64) -> String {
    format!("{}/s", bytes(value))
}

pub fn percent(value: f64) -> String {
    format!("{value:.1}%")
}

pub fn duration(seconds: f64) -> String {
    let minutes = seconds as u64 / 60;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match days {
        0 => format!("{hours}:{minutes:02}"),
        1 => format!("1 day {hours}:{minutes:02}"),
        _ => format!("{days} days {hours}:{minutes:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{bytes, duration};

    #[test]
    fn keeps_numbers_short() {
        let cases = [
            (0.0, "0 B"),
            (998.0, "998 B"),
            (1000.0, "1.0 KB"),
            (1536.0, "1.5 KB"),
            (150.0 * 1048576.0, "150 MB"),
            (1020.0 * 1048576.0, "1.0 GB"),
        ];
        for (value, text) in cases {
            assert_eq!(bytes(value), text);
        }
        assert_eq!(duration(3_700.0), "1:01");
        assert_eq!(duration(90_000.0), "1 day 1:00");
    }
}
