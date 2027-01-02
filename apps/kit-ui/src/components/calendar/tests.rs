use super::{Month, format};

fn span(year: i32, month: i32) -> (String, String, i32) {
    let days = Month { year, month }.days();
    assert_eq!(days.len(), 42);
    (
        format(&days[0], "%F"),
        format(&days[41], "%F"),
        days[0].week_of_year(),
    )
}

#[test]
fn grid_starts_on_the_monday_before_the_month() {
    // The 1st is a Friday, in the last ISO week of the year before.
    assert_eq!(
        span(2027, 1),
        ("2026-12-28".into(), "2027-02-07".into(), 53)
    );
    // The 1st is a Monday.
    assert_eq!(span(2027, 2), ("2027-02-01".into(), "2027-03-14".into(), 5));
    // The 1st is a Sunday, and the month needs all six weeks.
    assert_eq!(
        span(2027, 8),
        ("2027-07-26".into(), "2027-09-05".into(), 30)
    );
    // Leap day.
    assert_eq!(span(2028, 2), ("2028-01-31".into(), "2028-03-12".into(), 5));
}

#[test]
fn shift_crosses_years_and_stops_at_the_ends() {
    let january = Month {
        year: 2027,
        month: 1,
    };
    assert_eq!(
        january.shift(-1),
        Month {
            year: 2026,
            month: 12
        }
    );
    assert_eq!(
        january.shift(12),
        Month {
            year: 2028,
            month: 1
        }
    );
    let first = january.shift(-100_000);
    assert_eq!(first, Month { year: 1, month: 1 });
    first.days();
    january.shift(200_000).days();
}
