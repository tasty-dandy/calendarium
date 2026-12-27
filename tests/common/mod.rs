#![allow(dead_code)]

use std::path::{Path, PathBuf};

use calendarium::chrono::{Datelike, NaiveDate, TimeDelta};

pub fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

/// Every `step`-th day of 2000..2030.
pub fn sample_days(step: i64) -> impl Iterator<Item = NaiveDate> {
    std::iter::successors(Some(date(2000, 1, 1)), move |d| {
        Some(*d + TimeDelta::days(step))
    })
    .take_while(|d| d.year() < 2030)
}

pub fn data_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/countries")
}
