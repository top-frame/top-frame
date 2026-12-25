//! The monthly data plan: how much of it is used, when it starts again, and a warning at 80% and at the limit.
//!
//! It counts what this Mac moved while Top Frame ran, everything or only on metered networks (a phone's hotspot
//! and the Wi-Fi names marked as metered). What the phone itself uses is not in it, and the texts say so. The
//! day totals come from `history::Usage`; everything here is date arithmetic on them.

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const GB: u64 = 1 << 30;
/// Days a pace needs before it says something: the first day or two are anything but typical.
const PACE_DAYS: i64 = 3;

/// Traffic per local day (`YYYY-MM-DD`): all of it, and the part on metered networks.
pub type DayBytes = BTreeMap<String, (u64, u64)>;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct DataPlan {
    /// GB per month. 0 = no plan.
    pub gb: u32,
    /// Day of the month the plan starts again; in a shorter month its last day.
    pub reset_day: u8,
    /// Count only phone hotspots and the Wi-Fi networks marked as metered.
    pub only_metered: bool,
}

impl Default for DataPlan {
    fn default() -> Self {
        Self { gb: 0, reset_day: 1, only_metered: false }
    }
}

impl DataPlan {
    pub fn sanitize(&mut self) {
        self.gb = self.gb.min(100_000);
        self.reset_day = self.reset_day.clamp(1, 31);
    }
}

/// The plan as it stands today, for the dashboard and `topframe status`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub used: u64,
    pub limit: u64,
    /// First day of this month of the plan, and the day the next one starts.
    pub from: String,
    pub resets: String,
    pub days_left: u32,
    /// First day that was counted, when that is later than `from`: `used` is then not the whole month.
    pub since: Option<String>,
    /// Bytes at the end of the month if it goes on as on the days so far. `None` in the first days.
    pub pace: Option<u64>,
    pub only_metered: bool,
    /// 0, 80 or 100: the highest mark passed.
    pub level: u8,
}

/// A limit is set in whole GB and reads that way.
pub fn whole_gb(bytes: u64) -> String {
    format!("{} GB", bytes / GB)
}

/// The `day` of a month, or its last day where it has fewer.
fn day_in(year: i32, month: u32, day: u32) -> Option<NaiveDate> {
    (1..=day).rev().find_map(|d| NaiveDate::from_ymd_opt(year, month, d))
}

/// The month of the plan `today` is in: its first day, and the first day of the next.
fn period(today: NaiveDate, reset_day: u8) -> Option<(NaiveDate, NaiveDate)> {
    let at = |months: i32| {
        let m = today.year() * 12 + today.month0() as i32 + months;
        day_in(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, u32::from(reset_day))
    };
    let this = at(0)?;
    Some(if today >= this { (this, at(1)?) } else { (at(-1)?, this) })
}

/// `None` without a plan. Today is the day `usage` last counted for.
pub fn report(plan: DataPlan, usage: &crate::history::Usage) -> Option<Report> {
    if plan.gb == 0 {
        return None;
    }
    let (days, today) = (&usage.plan_days, usage.date.as_str());
    let now = today.parse::<NaiveDate>().ok()?;
    let (from, resets) = period(now, plan.reset_day)?;
    let (from_s, resets_s) = (from.to_string(), resets.to_string());
    let part = |(all, metered): &(u64, u64)| if plan.only_metered { *metered } else { *all };
    let limit = u64::from(plan.gb) * GB;
    let known = if plan.only_metered { Some(&usage.metered_since) } else { days.keys().next() };
    let first = known.filter(|d| **d > from_s).cloned();
    let used: u64 = days.range(first.clone().unwrap_or_else(|| from_s.clone())..resets_s.clone()).map(|(_, b)| part(b)).sum();
    let start = first.as_deref().and_then(|d| d.parse().ok()).unwrap_or(from);
    let (full_days, left) = ((now - start).num_days(), (resets - now).num_days().max(1));
    let today_used = days.get(today).map_or(0, part);
    let pace = (full_days >= PACE_DAYS).then(|| {
        let before = used.saturating_sub(today_used);
        let daily = before / full_days as u64;
        before + today_used.max(daily) + daily * (left as u64 - 1)
    });
    let level = match used {
        u if u >= limit => 100,
        u if u >= limit / 5 * 4 => 80,
        _ => 0,
    };
    Some(Report {
        used,
        limit,
        from: from_s,
        resets: resets_s,
        days_left: left as u32,
        since: first,
        pace,
        only_metered: plan.only_metered,
        level,
    })
}

/// Drops days no month of a plan can still reach.
pub fn prune(days: &mut DayBytes, today: &str) {
    let Some(oldest) = today.parse::<NaiveDate>().ok().and_then(|d| d.checked_sub_days(Days::new(62))) else { return };
    let oldest = oldest.to_string();
    days.retain(|d, _| *d >= oldest);
}

/// Which mark was already told, kept in a file so a restart does not tell it again.
#[derive(Default)]
pub struct Told {
    path: PathBuf,
    /// First day of the month it was told for, and the mark.
    last: (String, u8),
}

impl Told {
    pub fn at(path: &Path) -> Self {
        let last = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self { path: path.to_path_buf(), last }
    }

    /// The title and text to show now, once per mark and month. A raised limit arms the marks above again.
    pub fn check(&mut self, r: &Report) -> Option<(String, String)> {
        let told = if self.last.0 == r.from { self.last.1 } else { 0 };
        if self.last.0 == r.from && told == r.level || self.last.0 != r.from && r.level == 0 {
            return None;
        }
        self.last = (r.from.clone(), r.level);
        if let Ok(text) = serde_json::to_string(&self.last) {
            if let Err(e) = crate::history::replace_file(&self.path.with_extension("json.tmp"), &self.path, text.as_bytes()) {
                eprintln!("data plan: could not save {}: {e}", self.path.display());
            }
        }
        (r.level > told).then(|| {
            let title = if r.level == 100 { "Data plan used up" } else { "80% of your data plan is used" };
            let days =
                if r.days_left == 1 { "It starts again tomorrow".into() } else { format!("It starts again in {} days", r.days_left) };
            (title.into(), format!("This Mac used {} of {}. {days}.", crate::fmt::gb(r.used), whole_gb(r.limit)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn plan(gb: u32, reset_day: u8) -> DataPlan {
        DataPlan { gb, reset_day, only_metered: false }
    }

    /// `n` days from `from` with this many GB each, a quarter of it metered.
    fn days(from: &str, n: u64, gb: u64) -> DayBytes {
        (0..n).map(|i| ((d(from) + Days::new(i)).to_string(), (gb * GB, gb * GB / 4))).collect()
    }

    fn on(plan: DataPlan, days: DayBytes, today: &str) -> Option<Report> {
        report(plan, &crate::history::Usage { date: today.into(), plan_days: days, ..Default::default() })
    }

    #[test]
    fn a_month_of_the_plan_starts_on_its_day() {
        let p = |today: &str, day| period(d(today), day).map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(p("2026-12-25", 1), is("2026-12-01", "2027-01-01"));
        assert_eq!(p("2026-12-25", 25), is("2026-12-25", "2027-01-25"), "the day itself is the first of the new month");
        assert_eq!(p("2027-01-10", 15), is("2026-12-15", "2027-01-15"));
        assert_eq!(p("2027-02-10", 31), is("2027-01-31", "2027-02-28"), "February has no 31st");
        assert_eq!(p("2027-02-28", 31), is("2027-02-28", "2027-03-31"));
        assert_eq!(p("2028-02-29", 30), is("2028-02-29", "2028-03-30"), "a leap year");
        assert_eq!(p("2027-03-30", 31), is("2027-02-28", "2027-03-31"));
    }

    #[test]
    fn only_the_days_of_this_month_count() {
        let days = days("2026-11-20", 36, 2);
        assert_eq!(on(DataPlan::default(), days.clone(), "2026-12-25"), None, "no plan, no numbers");
        let r = on(plan(100, 15), days.clone(), "2026-12-25").unwrap();
        assert_eq!((r.used, r.limit, r.days_left), (22 * GB, 100 * GB, 21));
        assert_eq!((r.from.as_str(), r.resets.as_str(), r.since, r.level), ("2026-12-15", "2027-01-15", None, 0));
        let only = DataPlan { only_metered: true, ..plan(100, 15) };
        assert_eq!(on(only, days.clone(), "2026-12-25").unwrap().used, 11 * 2 * GB / 4);
        // Chosen on the 20th: what came before may have been metered or not, so it is left out, and said.
        let usage =
            crate::history::Usage { date: "2026-12-25".into(), plan_days: days, metered_since: "2026-12-20".into(), ..Default::default() };
        let late = report(only, &usage).unwrap();
        assert_eq!((late.used, late.since.as_deref()), (6 * 2 * GB / 4, Some("2026-12-20")));
    }

    #[test]
    fn the_pace_comes_from_whole_days_and_waits_for_three() {
        let r = |n, today| on(plan(100, 1), days("2026-12-01", n, 2), today).unwrap();
        assert_eq!(r(3, "2026-12-03").pace, None);
        assert_eq!(r(4, "2026-12-04").pace, Some(62 * GB), "31 days of 2 GB");
        // Counting began in the middle of the month: the days before are unknown, not empty.
        let late = on(plan(100, 1), days("2026-12-20", 6, 2), "2026-12-25").unwrap();
        assert_eq!(late.since.as_deref(), Some("2026-12-20"));
        assert_eq!(late.pace, Some(24 * GB), "12 days from the 20th to the 31st");
        let last = on(plan(100, 1), days("2026-12-01", 31, 2), "2026-12-31").unwrap();
        assert_eq!((last.days_left, last.pace), (1, Some(62 * GB)));
    }

    #[test]
    fn marks_at_eighty_and_at_the_limit() {
        let level = |gb| on(plan(10, 1), days("2026-12-01", 1, gb), "2026-12-01").unwrap().level;
        assert_eq!([level(7), level(8), level(9), level(10), level(50)], [0, 80, 80, 100, 100]);
    }

    #[test]
    fn each_mark_is_told_once_a_month_also_after_a_restart() {
        let path = std::env::temp_dir().join(format!("topframe-plan-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let at = |from: &str, level, used: u64| Report {
            from: from.into(),
            level,
            used: used * GB,
            limit: 10 * GB,
            days_left: 6,
            ..Report::default()
        };
        let mut told = Told::at(&path);
        assert_eq!(told.check(&at("2026-12-01", 0, 1)), None);
        let (title, body) = told.check(&at("2026-12-01", 80, 8)).unwrap();
        assert_eq!(title, "80% of your data plan is used");
        assert_eq!(body, "This Mac used 8.0 GB of 10 GB. It starts again in 6 days.");
        assert_eq!(told.check(&at("2026-12-01", 80, 9)), None);
        let mut told = Told::at(&path);
        assert_eq!(told.check(&at("2026-12-01", 80, 9)), None, "a restart does not repeat it");
        assert!(told.check(&at("2026-12-01", 100, 10)).unwrap().0.contains("used up"));
        assert_eq!(told.check(&at("2026-12-01", 0, 10)), None, "a raised limit is no news");
        assert!(told.check(&at("2026-12-01", 80, 80)).is_some(), "but its own marks count again");
        assert_eq!(told.check(&at("2027-01-01", 0, 0)), None);
        assert!(told.check(&at("2027-01-01", 100, 10)).is_some(), "a new month starts over");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn old_days_go_and_a_full_month_stays() {
        let mut all = days("2026-09-01", 116, 1);
        prune(&mut all, "2026-12-25");
        assert_eq!(all.keys().next().map(String::as_str), Some("2026-10-24"));
        let mut plan = DataPlan { gb: 9_999_999, reset_day: 0, only_metered: true };
        plan.sanitize();
        assert_eq!(plan, DataPlan { gb: 100_000, reset_day: 1, only_metered: true });
    }
}
