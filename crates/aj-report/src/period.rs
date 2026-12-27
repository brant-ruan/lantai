//! Report periods: ISO weeks, calendar months, quarters and their keys, dates and titles. Pure
//! logic.

use anyhow::{bail, Context, Result};
use chrono::{Datelike, Duration, IsoWeek, NaiveDate, Weekday};

/// An ISO week (Monday to Sunday), keyed like `2026-W47`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Week {
    monday: NaiveDate,
}

impl Week {
    /// The week a date falls in.
    pub fn containing(date: NaiveDate) -> Self {
        let iso: IsoWeek = date.iso_week();
        Self {
            monday: NaiveDate::from_isoywd_opt(iso.year(), iso.week(), Weekday::Mon)
                .expect("an ISO week always has a Monday"),
        }
    }

    /// Parse `2026-W47` (also `2026-w47` and `2026W47`).
    pub fn parse(key: &str) -> Result<Self> {
        let k = key.trim().to_ascii_uppercase();
        let (year, week) = k
            .split_once('W')
            .with_context(|| format!("a week looks like 2026-W47, got {key}"))?;
        let year: i32 = year
            .trim_end_matches('-')
            .parse()
            .with_context(|| format!("a week looks like 2026-W47, got {key}"))?;
        let week: u32 = week
            .parse()
            .with_context(|| format!("a week looks like 2026-W47, got {key}"))?;
        let monday = NaiveDate::from_isoywd_opt(year, week, Weekday::Mon)
            .with_context(|| format!("{key} is not a week of {year}"))?;
        Ok(Self { monday })
    }

    pub fn key(&self) -> String {
        let iso = self.monday.iso_week();
        format!("{}-W{:02}", iso.year(), iso.week())
    }

    pub fn monday(&self) -> NaiveDate {
        self.monday
    }

    pub fn sunday(&self) -> NaiveDate {
        self.monday + Duration::days(6)
    }

    /// The seven dates, Monday first.
    pub fn dates(&self) -> Vec<NaiveDate> {
        (0..7).map(|i| self.monday + Duration::days(i)).collect()
    }

    /// The canonical report title: `# 2026-W47 · 11-16 ~ 11-22`.
    pub fn title(&self) -> String {
        format!(
            "# {} \u{00b7} {} ~ {}",
            self.key(),
            self.monday.format("%m-%d"),
            self.sunday().format("%m-%d")
        )
    }
}

/// A calendar month, keyed like `2026-11`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month {
    year: i32,
    month: u32,
}

impl Month {
    /// The calendar month a date falls in.
    pub fn containing(date: NaiveDate) -> Self {
        Self {
            year: date.year(),
            month: date.month(),
        }
    }

    /// Parse `2026-11` (accepts single-digit months like `2026-5` as well).
    pub fn parse(key: &str) -> Result<Self> {
        let k = key.trim();
        let (year_str, month_str) = k
            .split_once('-')
            .with_context(|| format!("a month looks like 2026-11, got {key}"))?;
        if year_str.len() != 4
            || !year_str.bytes().all(|b| b.is_ascii_digit())
            || !(1..=2).contains(&month_str.len())
            || !month_str.bytes().all(|b| b.is_ascii_digit())
        {
            bail!("a month looks like 2026-11, got {key}");
        }
        let year: i32 = year_str
            .parse()
            .with_context(|| format!("a month looks like 2026-11, got {key}"))?;
        let month: u32 = month_str
            .parse()
            .with_context(|| format!("a month looks like 2026-11, got {key}"))?;
        if NaiveDate::from_ymd_opt(year, month, 1).is_none() {
            bail!("{key} is not a valid month");
        }
        Ok(Self { year, month })
    }

    pub fn key(&self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    /// The month's number, 1 to 12.
    pub fn number(&self) -> u32 {
        self.month
    }

    pub fn first_day(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, 1).expect("Month always holds a valid month")
    }

    pub fn last_day(&self) -> NaiveDate {
        let (next_year, next_month) = if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        };
        NaiveDate::from_ymd_opt(next_year, next_month, 1).expect("next month is always valid")
            - Duration::days(1)
    }

    /// Every ISO week touching the month, including partial weeks.
    pub fn weeks(&self) -> Vec<Week> {
        let mut weeks: Vec<_> = self.dates().into_iter().map(Week::containing).collect();
        weeks.dedup();
        weeks
    }

    pub fn contains_week(&self, week: Week) -> bool {
        week.monday() >= self.first_day() && week.sunday() <= self.last_day()
    }

    /// The quarter this month belongs to.
    pub fn quarter(&self) -> Quarter {
        Quarter {
            year: self.year,
            quarter: (self.month - 1) / 3 + 1,
        }
    }

    pub fn dates(&self) -> Vec<NaiveDate> {
        let last = self.last_day();
        self.first_day()
            .iter_days()
            .take_while(|d| *d <= last)
            .collect()
    }

    /// The canonical report title: `# 2026-11 · W44 ~ W49`.
    pub fn title(&self) -> String {
        let weeks = self.weeks();
        let first = weeks.first().expect("a month spans at least four weeks");
        let last = weeks.last().expect("a month spans at least four weeks");
        format!(
            "# {} \u{00b7} W{:02} ~ W{:02}",
            self.key(),
            first.monday().iso_week().week(),
            last.monday().iso_week().week(),
        )
    }
}

/// A calendar quarter, keyed like `2026-Q4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quarter {
    year: i32,
    quarter: u32,
}

impl Quarter {
    pub fn containing(date: NaiveDate) -> Self {
        Month::containing(date).quarter()
    }

    /// Parse `2026-Q4` (also `2026-q4` and `2026Q4`).
    pub fn parse(key: &str) -> Result<Self> {
        let k = key.trim().to_ascii_uppercase();
        let err = || format!("a quarter looks like 2026-Q4, got {key}");
        let (year, quarter) = k.split_once('Q').with_context(err)?;
        let year = year.strip_suffix('-').unwrap_or(year);
        if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) || quarter.len() != 1 {
            bail!(err());
        }
        let year: i32 = year.parse().with_context(err)?;
        let quarter: u32 = quarter.parse().with_context(err)?;
        if !(1..=4).contains(&quarter) {
            bail!("{key} is not a quarter: quarters are Q1 to Q4");
        }
        Ok(Self { year, quarter })
    }

    pub fn key(&self) -> String {
        format!("{:04}-Q{}", self.year, self.quarter)
    }

    /// Its three months, in order.
    pub fn months(&self) -> [Month; 3] {
        let first = (self.quarter - 1) * 3 + 1;
        [0, 1, 2].map(|i| Month {
            year: self.year,
            month: first + i,
        })
    }

    pub fn first_day(&self) -> NaiveDate {
        self.months()[0].first_day()
    }

    pub fn last_day(&self) -> NaiveDate {
        self.months()[2].last_day()
    }

    /// The dates covered by the three calendar months.
    pub fn dates(&self) -> Vec<NaiveDate> {
        self.months().iter().flat_map(Month::dates).collect()
    }

    /// The canonical report title: `# 2026-Q4 · 2026-10 ~ 2026-12`.
    pub fn title(&self) -> String {
        let [first, _, last] = self.months();
        format!("# {} \u{00b7} {} ~ {}", self.key(), first.key(), last.key())
    }
}

/// A calendar year, keyed like `2026`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Year {
    year: i32,
}

impl Year {
    pub fn new(year: i32) -> Self {
        Self { year }
    }

    /// Parse `2026`.
    pub fn parse(key: &str) -> Result<Self> {
        let k = key.trim();
        if k.len() != 4 || !k.bytes().all(|b| b.is_ascii_digit()) {
            bail!("a year looks like 2026, got {key}");
        }
        Ok(Self {
            year: k
                .parse()
                .with_context(|| format!("a year looks like 2026, got {key}"))?,
        })
    }

    pub fn key(&self) -> String {
        format!("{:04}", self.year)
    }

    pub fn number(&self) -> i32 {
        self.year
    }

    /// January to December.
    pub fn months(&self) -> Vec<Month> {
        (1..=12)
            .map(|month| Month {
                year: self.year,
                month,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_parse_format_and_span_monday_to_sunday() {
        let w = Week::parse("2026-w47").unwrap();
        assert_eq!(w.key(), "2026-W47");
        assert_eq!(w.monday().to_string(), "2026-11-16");
        assert_eq!(w.dates().len(), 7);
        assert_eq!(w.title(), "# 2026-W47 \u{00b7} 11-16 ~ 11-22");
        assert_eq!(Week::containing("2026-11-22".parse().unwrap()), w);
        assert_eq!(
            Week::containing("2026-11-23".parse().unwrap()).key(),
            "2026-W48"
        );
        // The ISO year can differ from the calendar year at the edges.
        assert_eq!(
            Week::containing("2027-01-01".parse().unwrap()).key(),
            "2026-W53"
        );
        assert_eq!(Week::parse("2026W05").unwrap().key(), "2026-W05");
        assert!(Week::parse("2026-11-16").is_err());
        assert!(Week::parse("2026-W60").is_err());
    }

    #[test]
    fn months_parse_span_intersecting_weeks_and_format_title() {
        let m = Month::parse("2026-11").unwrap();
        assert_eq!(m.key(), "2026-11");
        assert_eq!(m.first_day().to_string(), "2026-11-01");
        assert_eq!(m.last_day().to_string(), "2026-11-30");
        assert_eq!(Month::parse("2026-5").unwrap().key(), "2026-05");
        assert_eq!(
            Month::parse("2026-12").unwrap().last_day().to_string(),
            "2026-12-31"
        );
        assert_eq!(
            Month::parse("2024-02").unwrap().last_day().to_string(),
            "2024-02-29"
        );

        let week_keys: Vec<String> = m.weeks().iter().map(|w| w.key()).collect();
        assert_eq!(
            week_keys,
            ["2026-W44", "2026-W45", "2026-W46", "2026-W47", "2026-W48", "2026-W49"]
        );
        assert_eq!(m.title(), "# 2026-11 \u{00b7} W44 ~ W49");

        assert_eq!(m.dates().len(), 30);
        assert_eq!(Month::parse("2024-02").unwrap().dates().len(), 29);
        assert!(Month::parse("2026-13").is_err());
        assert!(Month::parse("2026-00").is_err());
        assert!(Month::parse("2026-W47").is_err());
        assert!(Month::parse("2026-11-16").is_err());
    }

    #[test]
    fn quarters_parse_hold_three_months_and_format_title() {
        let q = Quarter::parse("2026-q4").unwrap();
        assert_eq!(q.key(), "2026-Q4");
        assert_eq!(Quarter::parse("2026Q1").unwrap().key(), "2026-Q1");
        let months: Vec<String> = q.months().iter().map(Month::key).collect();
        assert_eq!(months, ["2026-10", "2026-11", "2026-12"]);
        assert_eq!(q.first_day().to_string(), "2026-10-01");
        assert_eq!(q.last_day().to_string(), "2026-12-31");
        assert_eq!(q.title(), "# 2026-Q4 \u{00b7} 2026-10 ~ 2026-12");
        assert_eq!(Month::parse("2026-03").unwrap().quarter().key(), "2026-Q1");
        assert_eq!(Month::parse("2026-04").unwrap().quarter().key(), "2026-Q2");

        let dates = q.dates();
        assert_eq!(dates.first().unwrap().to_string(), "2026-10-01");
        assert_eq!(dates.last().unwrap().to_string(), "2026-12-31");
        assert_eq!(Quarter::containing("2026-10-01".parse().unwrap()), q);
        assert_eq!(Quarter::containing("2026-12-31".parse().unwrap()), q);
        assert_eq!(
            Quarter::containing("2027-01-01".parse().unwrap()).key(),
            "2027-Q1"
        );

        assert!(Quarter::parse("2026-Q5").is_err());
        assert!(Quarter::parse("2026-Q0").is_err());
        assert!(Quarter::parse("2026-11").is_err());
        assert!(Quarter::parse("26-Q1").is_err());
    }
}
