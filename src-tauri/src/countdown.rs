//! Countdowns (F12): a short list of `{label, date}` the menu bar counts down to.
//!
//! Dates are plain local calendar days (`YYYY-MM-DD`), validated strictly here — no chrono parsing
//! leniency, and leap years are checked by hand. The bar shows the nearest upcoming one (`12d`);
//! anything already past is dropped from the view.

use serde::{Deserialize, Serialize};

/// One countdown: a short label and the day it points at (`YYYY-MM-DD`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Countdown {
    pub label: String,
    pub date: String,
}

/// A leap year, Gregorian rules (every 4, except centuries, except every 400).
pub fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Days in `month` of `year`; `None` for a month outside 1-12.
pub fn days_in_month(year: i32, month: u32) -> Option<u32> {
    Some(match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => return None,
    })
}

/// Strict `YYYY-MM-DD`: exactly ten characters, digits and dashes in fixed places, a real month
/// and a day that exists — so `2029-02-29` (not a leap year) is rejected, not rolled to March.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let digits = |a: usize, z: usize| -> Option<u32> {
        b[a..z].iter().all(u8::is_ascii_digit).then(|| b[a..z].iter().fold(0u32, |n, d| n * 10 + u32::from(d - b'0')))
    };
    let (year, month, day) = (digits(0, 4)?, digits(5, 7)?, digits(8, 10)?);
    if day == 0 || day > days_in_month(year as i32, month)? {
        return None;
    }
    Some((year as i32, month, day))
}

/// Days since the Unix epoch for a proleptic Gregorian date (Howard Hinnant's `days_from_civil`).
/// Only differences matter here, so the epoch is arbitrary but fixed.
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = i64::from((month + 9) % 12); // March = 0
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// Whole days from `today` to `date` (negative once `date` is past). `None` for a bad date.
pub fn days_left(today: (i32, u32, u32), date: &str) -> Option<i64> {
    let (y, m, d) = parse_date(date)?;
    Some(days_from_civil(y, m, d) - days_from_civil(today.0, today.1, today.2))
}

/// The nearest countdown that has not passed, with its day count. Ties break toward the list order.
pub fn nearest(list: &[Countdown], today: (i32, u32, u32)) -> Option<(&Countdown, i64)> {
    list.iter().filter_map(|c| days_left(today, &c.date).filter(|d| *d >= 0).map(|d| (c, d))).min_by_key(|(_, d)| *d)
}

/// Every countdown with its day count, for the popover list: upcoming ones first (today, then the
/// soonest), and past ones after them, most recent first — so an old event never pushes the next
/// one down the list. A countdown with an unparseable date is skipped.
pub fn list_with_days(list: &[Countdown], today: (i32, u32, u32)) -> Vec<(Countdown, i64)> {
    let mut out: Vec<(Countdown, i64)> = list.iter().filter_map(|c| days_left(today, &c.date).map(|d| (c.clone(), d))).collect();
    out.sort_by_key(|(_, d)| if *d >= 0 { (0u8, *d) } else { (1u8, -*d) });
    out
}

/// What the bar shows for a day count: `12d`, and `today` on the day itself.
pub fn bar_text(days: i64) -> String {
    if days <= 0 {
        "today".into()
    } else {
        format!("{days}d")
    }
}

/// Today's local calendar date as `(year, month, day)`.
pub fn today() -> (i32, u32, u32) {
    use chrono::{Datelike, Local};
    let now = Local::now();
    (now.year(), now.month(), now.day())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real probes from this Mac (`date -j -f "%Y-%m-%d" ...`): the reference `date` tool rejects
    /// bad days and unknown months, and confirms 2024 is a leap year:
    /// ```text
    /// 2024-02-29 -> 2024-02-29
    /// 2023-02-29 -> 2023-03-01
    /// 2024-02-30 -> 2024-03-01
    /// 2026-12-31 -> 2026-12-31
    /// 2026-13-01 -> Failed conversion of ``2026-13-01'' using format ``%Y-%m-%d''
    /// 2026-00-10 -> Failed conversion of ``2026-00-10'' using format ``%Y-%m-%d''
    /// ```
    #[test]
    fn leap_years_are_checked_by_hand() {
        assert!(is_leap(2024) && is_leap(2028) && is_leap(2000) && is_leap(1600));
        assert!(!is_leap(2023) && !is_leap(1900) && !is_leap(2100));
        assert_eq!(days_in_month(2024, 2), Some(29));
        assert_eq!(days_in_month(2023, 2), Some(28));
        assert_eq!(days_in_month(1900, 2), Some(28));
        assert_eq!(days_in_month(2026, 4), Some(30));
        assert_eq!(days_in_month(2026, 13), None);
        assert_eq!(days_in_month(2026, 0), None);
    }

    #[test]
    fn strict_date_shape_and_ranges() {
        assert_eq!(parse_date("2024-02-29"), Some((2024, 2, 29)));
        assert_eq!(parse_date("2026-12-31"), Some((2026, 12, 31)));
        // Not a leap year, a 30th of February, month 0 and 13: all rejected, never rolled over.
        assert_eq!(parse_date("2023-02-29"), None);
        assert_eq!(parse_date("2024-02-30"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("2026-00-10"), None);
        assert_eq!(parse_date("2026-04-00"), None);
        // Shape: unpadded, trailing text, wrong separators, empty.
        assert_eq!(parse_date("2026-1-05"), None);
        assert_eq!(parse_date("2026-01-5"), None);
        assert_eq!(parse_date("2026/01/05"), None);
        assert_eq!(parse_date("2026-01-05 "), None);
        assert_eq!(parse_date(""), None);
    }

    #[test]
    fn days_left_counts_whole_days_from_today() {
        let today = (2026, 12, 17);
        assert_eq!(days_left(today, "2026-12-17"), Some(0));
        assert_eq!(days_left(today, "2026-12-29"), Some(12));
        assert_eq!(days_left(today, "2026-12-16"), Some(-1));
        // Across a month and a leap February.
        assert_eq!(days_left((2026, 1, 30), "2026-03-01"), Some(30));
        assert_eq!(days_left((2024, 2, 28), "2024-03-01"), Some(2));
        assert_eq!(days_left((2023, 2, 28), "2023-03-01"), Some(1));
        assert_eq!(days_left(today, "not-a-date"), None);
    }

    #[test]
    fn nearest_skips_past_ones_and_keeps_the_closest() {
        let list = vec![
            Countdown { label: "Old".into(), date: "2020-01-01".into() },
            Countdown { label: "Soon".into(), date: "2026-12-20".into() },
            Countdown { label: "Later".into(), date: "2027-01-01".into() },
            Countdown { label: "Today".into(), date: "2026-12-17".into() },
        ];
        let (c, d) = nearest(&list, (2026, 12, 17)).unwrap();
        assert_eq!((c.label.as_str(), d), ("Today", 0));
        assert_eq!(bar_text(d), "today");
        assert_eq!(bar_text(12), "12d");
        // A list wholly in the past has nothing to show.
        let past = vec![Countdown { label: "Gone".into(), date: "2020-01-01".into() }];
        assert!(nearest(&past, (2026, 12, 17)).is_none());
        assert!(nearest(&[], (2026, 12, 17)).is_none());
    }

    #[test]
    fn the_popover_list_is_nearest_first_and_keeps_past_ones() {
        let list = vec![
            Countdown { label: "Later".into(), date: "2027-01-01".into() },
            Countdown { label: "Gone".into(), date: "2020-01-01".into() },
            Countdown { label: "Soon".into(), date: "2026-12-20".into() },
            Countdown { label: "Bad".into(), date: "nope".into() },
        ];
        let l = list_with_days(&list, (2026, 12, 17));
        assert_eq!(
            l.iter().map(|(c, _)| c.label.as_str()).collect::<Vec<_>>(),
            ["Soon", "Later", "Gone"],
            "upcoming first, past after, bad dates skipped"
        );
        assert_eq!(l[0].1, 3);
        assert_eq!(bar_text(l[0].1), "3d");
        assert!(l[2].1 < 0, "a past countdown keeps a negative count for the popover");
        // Two past events: the more recent one comes first.
        let two_past = list_with_days(
            &[
                Countdown { label: "Old".into(), date: "2020-01-01".into() },
                Countdown { label: "Yesterday".into(), date: "2026-12-16".into() },
            ],
            (2026, 12, 17),
        );
        assert_eq!(two_past.iter().map(|(c, _)| c.label.as_str()).collect::<Vec<_>>(), ["Yesterday", "Old"]);
    }

    #[test]
    fn the_epoch_difference_matches_real_dates() {
        // 2026-12-17 (probed today) is 20804 days after 1970-01-01 — a fixed anchor for the maths.
        assert_eq!(days_from_civil(2026, 12, 17) - days_from_civil(1970, 1, 1), 20804);
        assert_eq!(days_from_civil(1970, 1, 1), 0);
    }
}
