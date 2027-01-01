//! Vietnamese lunar calendar, after Hồ Ngọc Đức's algorithm for UTC+7:
//! <https://www.xemamlich.uhm.vn/calrules.html>

use std::f64::consts::PI;

/// The years where the algorithm agrees with the author's precise tables for
/// every month. Vietnam used other rules before 1968, and from 2054 on some
/// months would start a day off.
const YEARS: std::ops::RangeInclusive<i32> = 1968..=2053;

const TIME_ZONE: f64 = 7.0 / 24.0;
/// Mean length of a lunar month, and the new moon it is counted from.
const MONTH: f64 = 29.530588853;
const EPOCH: f64 = 2415021.076998695;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lunar {
    pub day: i32,
    pub month: i32,
    /// An extra month that repeats the number of the one before it.
    pub leap: bool,
}

/// The lunar date of a Gregorian (year, month, day).
pub fn from_solar((year, month, day): (i32, i32, i32)) -> Option<Lunar> {
    if !YEARS.contains(&year) {
        return None;
    }
    let date = julian_day(year, month, day);
    let k = ((f64::from(date) - EPOCH) / MONTH).floor() as i32;
    let mut start = new_moon(k + 1);
    if start > date {
        start = new_moon(k);
    }
    // The eleventh months, which hold the winter solstice, around the date.
    let mut before = month_11(year);
    let after;
    if before >= start {
        after = before;
        before = month_11(year - 1);
    } else {
        after = month_11(year + 1);
    }
    let index = (start - before) / 29;
    let leap = (after - before > 365).then(|| leap_offset(before));
    let number = match leap {
        Some(leap) if index >= leap => index + 10,
        _ => index + 11,
    };
    Some(Lunar {
        day: date - start + 1,
        month: (number - 1) % 12 + 1,
        leap: leap == Some(index),
    })
}

fn julian_day(year: i32, month: i32, day: i32) -> i32 {
    let a = (14 - month) / 12;
    let y = year + 4800 - a;
    let m = month + 12 * a - 3;
    day + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045
}

/// The day of the `k`th new moon since 1 January 1900.
fn new_moon(k: i32) -> i32 {
    let k = f64::from(k);
    let t = k / 1236.85;
    let (t2, t3) = (t * t, t * t * t);
    let sin = |degrees: f64| degrees.to_radians().sin();
    let mean = 2415020.75933 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3
        + 0.00033 * sin(166.56 + 132.87 * t - 0.009173 * t2);
    // Mean anomaly of the sun and of the moon, and the moon's latitude.
    let sun = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let moon = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3;
    let correction = (0.1734 - 0.000393 * t) * sin(sun) + 0.0021 * sin(2.0 * sun)
        - 0.4068 * sin(moon)
        + 0.0161 * sin(2.0 * moon)
        - 0.0004 * sin(3.0 * moon)
        + 0.0104 * sin(2.0 * f)
        - 0.0051 * sin(sun + moon)
        - 0.0074 * sin(sun - moon)
        + 0.0004 * sin(2.0 * f + sun)
        - 0.0004 * sin(2.0 * f - sun)
        - 0.0006 * sin(2.0 * f + moon)
        + 0.0010 * sin(2.0 * f - moon)
        + 0.0005 * sin(2.0 * moon + sun);
    let delta_t = -0.000278 + 0.000265 * t + 0.000262 * t2;
    (mean + correction - delta_t + 0.5 + TIME_ZONE).floor() as i32
}

/// Which twelfth of its yearly path the sun is in when the day starts, from 0
/// at the March equinox.
fn sun_segment(day: i32) -> i32 {
    let t = (f64::from(day) - 2451545.5 - TIME_ZONE) / 36525.0;
    let t2 = t * t;
    let anomaly = (357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2).to_radians();
    let longitude = 280.46645
        + 36000.76983 * t
        + 0.0003032 * t2
        + (1.914600 - 0.004817 * t - 0.000014 * t2) * anomaly.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * anomaly).sin()
        + 0.000290 * (3.0 * anomaly).sin();
    (longitude.to_radians().rem_euclid(2.0 * PI) / PI * 6.0).floor() as i32
}

/// The first day of the lunar month with the winter solstice of `year`.
fn month_11(year: i32) -> i32 {
    let days = julian_day(year, 12, 31) - 2415021;
    let k = (f64::from(days) / MONTH).floor() as i32;
    let start = new_moon(k);
    if sun_segment(start) >= 9 {
        new_moon(k - 1)
    } else {
        start
    }
}

/// How many months after the eleventh month at `start` the leap month comes:
/// the first in which the sun does not enter a new segment.
fn leap_offset(start: i32) -> i32 {
    let k = ((f64::from(start) - EPOCH) / MONTH + 0.5).floor() as i32;
    let segment = |index| sun_segment(new_moon(k + index));
    (1..13)
        .find(|&index| segment(index) == segment(index + 1))
        .unwrap_or(13)
}

#[cfg(test)]
mod tests {
    use super::from_solar;

    fn lunar(year: i32, month: i32, day: i32) -> (i32, i32, bool) {
        let lunar = from_solar((year, month, day)).unwrap();
        (lunar.day, lunar.month, lunar.leap)
    }

    #[test]
    fn finds_the_new_year() {
        // 1985 and 2007 differ from the Chinese calendar.
        for (year, month, day) in [
            (1968, 1, 29),
            (1985, 1, 21),
            (2007, 2, 17),
            (2024, 2, 10),
            (2025, 1, 29),
            (2026, 2, 17),
            (2027, 2, 6),
            (2030, 2, 2),
        ] {
            assert_eq!(lunar(year, month, day), (1, 1, false), "{year}");
            assert_eq!(lunar(year, month, day - 1).1, 12, "{year}");
        }
    }

    #[test]
    fn finds_leap_months() {
        assert_eq!(lunar(2004, 3, 20), (30, 2, false));
        assert_eq!(lunar(2004, 3, 21), (1, 2, true));
        assert_eq!(lunar(2004, 4, 19), (1, 3, false));
        assert_eq!(lunar(2025, 7, 25), (1, 6, true));
        assert_eq!(lunar(2033, 12, 22), (1, 11, true));
    }

    #[test]
    fn stays_in_the_checked_years() {
        assert!(from_solar((1967, 12, 31)).is_none());
        assert!(from_solar((1968, 1, 1)).is_some());
        assert!(from_solar((2053, 12, 31)).is_some());
        assert!(from_solar((2054, 1, 1)).is_none());
    }
}
