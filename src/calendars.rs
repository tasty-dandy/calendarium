//! Calendar systems and conversions to/from the (proleptic) Gregorian
//! calendar, implemented with well known arithmetic algorithms.
//!
//! All conversions go through the Julian day number (JDN). Integer divisions
//! are Euclidean on purpose: the formulas rely on floored division for the
//! dates that precede a calendar's epoch.

use std::fmt;
use std::str::FromStr;

use chrono::{Datelike, NaiveDate, TimeDelta};

use crate::chinese;
use crate::error::{Error, Result};

/// Years supported by the engine.
const YEARS: std::ops::RangeInclusive<i64> = 1..=9999;

/// Build a Gregorian date, restricted to years 1..=9999.
pub(crate) fn make_date(year: i64, month: i64, day: i64) -> Result<NaiveDate> {
    let build = || {
        if !YEARS.contains(&year) {
            return None;
        }
        NaiveDate::from_ymd_opt(
            year.try_into().ok()?,
            month.try_into().ok()?,
            day.try_into().ok()?,
        )
    };
    build().ok_or_else(|| Error::no_such_day(year, month, day))
}

/// Shift a date, restricted to years 1..=9999.
pub(crate) fn add_days(d: NaiveDate, days: i64) -> Result<NaiveDate> {
    TimeDelta::try_days(days)
        .and_then(|delta| d.checked_add_signed(delta))
        .filter(|shifted| YEARS.contains(&i64::from(shifted.year())))
        .ok_or_else(|| Error::beyond_range(d, days))
}

pub(crate) fn check_year(year: i32) -> Result<()> {
    if YEARS.contains(&i64::from(year)) {
        Ok(())
    } else {
        Err(Error::YearOutOfRange(format!(
            "year {year} is outside 1..=9999"
        )))
    }
}

// ---------------------------------------------------------------------------
// Julian day number helpers
// ---------------------------------------------------------------------------

pub(crate) fn gregorian_to_jdn(year: i64, month: i64, day: i64) -> i64 {
    let a = (14 - month).div_euclid(12);
    let y = year + 4800 - a;
    let m = month + 12 * a - 3;
    day + (153 * m + 2).div_euclid(5) + 365 * y + y.div_euclid(4) - y.div_euclid(100)
        + y.div_euclid(400)
        - 32045
}

fn date_to_jdn(d: NaiveDate) -> i64 {
    gregorian_to_jdn(d.year().into(), d.month().into(), d.day().into())
}

pub(crate) fn jdn_to_gregorian(jdn: i64) -> Result<NaiveDate> {
    let a = jdn + 32044;
    let b = (4 * a + 3).div_euclid(146097);
    let c = a - (146097 * b).div_euclid(4);
    let (year, month, day) = split_day_of_cycle(c);
    make_date(100 * b + year, month, day)
}

fn julian_to_jdn(year: i64, month: i64, day: i64) -> i64 {
    let a = (14 - month).div_euclid(12);
    let y = year + 4800 - a;
    let m = month + 12 * a - 3;
    day + (153 * m + 2).div_euclid(5) + 365 * y + y.div_euclid(4) - 32083
}

fn jdn_to_julian(jdn: i64) -> (i64, i64, i64) {
    split_day_of_cycle(jdn + 32082)
}

/// Year, month and day of the `c`-th day since 1 March 4801 BC, counting a
/// leap day every fourth year.
fn split_day_of_cycle(c: i64) -> (i64, i64, i64) {
    let d = (4 * c + 3).div_euclid(1461);
    let e = c - (1461 * d).div_euclid(4);
    let m = (5 * e + 2).div_euclid(153);
    let day = e - (153 * m + 2).div_euclid(5) + 1;
    let month = m + 3 - 12 * m.div_euclid(10);
    let year = d - 4800 + m.div_euclid(10);
    (year, month, day)
}

/// Convert a Julian-calendar date to the equivalent Gregorian date.
pub fn julian_to_gregorian(year: i64, month: i64, day: i64) -> Result<NaiveDate> {
    jdn_to_gregorian(julian_to_jdn(year, month, day))
}

// ---------------------------------------------------------------------------
// Tabular (civil) Islamic calendar
// ---------------------------------------------------------------------------

/// Civil epoch: 1 Muharram 1 AH = 16 July 622 (Julian).
const ISLAMIC_EPOCH_JDN: i64 = 1_948_440;

fn islamic_to_jdn(year: i64, month: i64, day: i64) -> i64 {
    day + 29 * (month - 1)
        + month.div_euclid(2)
        + 354 * (year - 1)
        + (3 + 11 * year).div_euclid(30)
        + ISLAMIC_EPOCH_JDN
        - 1
}

fn jdn_to_islamic(jdn: i64) -> (i64, i64, i64) {
    let year = (30 * (jdn - ISLAMIC_EPOCH_JDN) + 10646).div_euclid(10631);
    let month = (1..=12)
        .rev()
        .find(|&m| jdn >= islamic_to_jdn(year, m, 1))
        .unwrap_or(1);
    (year, month, jdn - islamic_to_jdn(year, month, 1) + 1)
}

// ---------------------------------------------------------------------------
// Hebrew calendar (arithmetic, Dershowitz & Reingold)
//
// Months are numbered in the biblical convention used by Calendrical
// Calculations: 1 = Nisan ... 7 = Tishri ... 12 = Adar (13 = Adar II in leap
// years).  The year begins on 1 Tishri.
// ---------------------------------------------------------------------------

/// 1 Tishri, A.M. 1 (7 October 3761 BCE, Julian).
const HEBREW_EPOCH_JDN: i64 = 347_998;

fn hebrew_leap_year(year: i64) -> bool {
    (7 * year + 1).rem_euclid(19) < 7
}

fn hebrew_months_in_year(year: i64) -> i64 {
    if hebrew_leap_year(year) {
        13
    } else {
        12
    }
}

fn hebrew_elapsed_days(year: i64) -> i64 {
    let months_elapsed = (235 * year - 234).div_euclid(19);
    let parts_elapsed = 12084 + 13753 * months_elapsed;
    let days = 29 * months_elapsed + parts_elapsed.div_euclid(25920);
    if (3 * (days + 1)).rem_euclid(7) < 3 {
        days + 1
    } else {
        days
    }
}

fn hebrew_new_year_delay(year: i64) -> i64 {
    let previous = hebrew_elapsed_days(year - 1);
    let current = hebrew_elapsed_days(year);
    let next = hebrew_elapsed_days(year + 1);
    if next - current == 356 {
        2
    } else if current - previous == 382 {
        1
    } else {
        0
    }
}

fn hebrew_new_year_jdn(year: i64) -> i64 {
    HEBREW_EPOCH_JDN + hebrew_elapsed_days(year) + hebrew_new_year_delay(year)
}

fn days_in_hebrew_year(year: i64) -> i64 {
    hebrew_new_year_jdn(year + 1) - hebrew_new_year_jdn(year)
}

fn last_day_of_hebrew_month(year: i64, month: i64) -> i64 {
    let short = match month {
        2 | 4 | 6 | 10 | 13 => true,
        12 => !hebrew_leap_year(year),
        8 => days_in_hebrew_year(year) % 10 != 5, // Heshvan
        9 => days_in_hebrew_year(year) % 10 == 3, // Kislev
        _ => false,
    };
    if short {
        29
    } else {
        30
    }
}

fn hebrew_to_jdn(year: i64, month: i64, day: i64) -> i64 {
    let length = |m| last_day_of_hebrew_month(year, m);
    let elapsed: i64 = if month < 7 {
        (7..=hebrew_months_in_year(year)).map(length).sum::<i64>()
            + (1..month).map(length).sum::<i64>()
    } else {
        (7..month).map(length).sum()
    };
    hebrew_new_year_jdn(year) + elapsed + day - 1
}

fn jdn_to_hebrew(jdn: i64) -> (i64, i64, i64) {
    let mut year = ((jdn - HEBREW_EPOCH_JDN) * 98496).div_euclid(35_975_351);
    while hebrew_new_year_jdn(year + 1) <= jdn {
        year += 1;
    }
    let mut month = if jdn < hebrew_to_jdn(year, 1, 1) {
        7
    } else {
        1
    };
    while jdn > hebrew_to_jdn(year, month, last_day_of_hebrew_month(year, month)) {
        month += 1;
    }
    (year, month, jdn - hebrew_to_jdn(year, month, 1) + 1)
}

// ---------------------------------------------------------------------------
// Arithmetic Persian (Jalaali) calendar -- jalaali-js algorithm
// ---------------------------------------------------------------------------

const JALAALI_BREAKS: [i64; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

/// First day of a Persian year.
struct JalaaliYear {
    /// The *previous* year was a leap year.
    follows_leap: bool,
    gregorian_year: i64,
    /// Day of March of 1 Farvardin.
    march: i64,
}

fn jalaali_year(jy: i64) -> Result<JalaaliYear> {
    if !(JALAALI_BREAKS[0]..JALAALI_BREAKS[19]).contains(&jy) {
        return Err(Error::YearOutOfRange(format!(
            "Persian year {jy} out of supported range"
        )));
    }

    let gy = jy + 621;
    let mut leap_j = -14;
    let mut jp = JALAALI_BREAKS[0];
    let mut jump = 0;
    for &jm in &JALAALI_BREAKS[1..] {
        jump = jm - jp;
        if jy < jm {
            break;
        }
        leap_j += jump / 33 * 8 + jump % 33 / 4;
        jp = jm;
    }
    let mut n = jy - jp;
    leap_j += n / 33 * 8 + (n % 33 + 3) / 4;
    if jump % 33 == 4 && jump - n == 4 {
        leap_j += 1;
    }
    let leap_g = gy / 4 - (gy / 100 + 1) * 3 / 4 - 150;
    if jump - n < 6 {
        n = n - jump + (jump + 4) / 33 * 33;
    }
    // years elapsed since the last leap year
    let since_leap = ((n + 1).rem_euclid(33) - 1).rem_euclid(4);
    Ok(JalaaliYear {
        follows_leap: since_leap == 1,
        gregorian_year: gy,
        march: 20 + leap_j - leap_g,
    })
}

fn jalaali_to_jdn(jy: i64, jm: i64, jd: i64) -> Result<i64> {
    let year = jalaali_year(jy)?;
    Ok(
        gregorian_to_jdn(year.gregorian_year, 3, year.march) + (jm - 1) * 31
            - jm.div_euclid(7) * (jm - 7)
            + jd
            - 1,
    )
}

fn jdn_to_jalaali(jdn: i64) -> Result<(i64, i64, i64)> {
    let gy = i64::from(jdn_to_gregorian(jdn)?.year());
    let jy = gy - 621;
    let year = jalaali_year(jy)?;
    let k = jdn - gregorian_to_jdn(gy, 3, year.march);
    Ok(match k {
        0..=185 => (jy, 1 + k / 31, k % 31 + 1),
        186.. => (jy, 7 + (k - 186) / 30, (k - 186) % 30 + 1),
        _ => {
            let k = k + 179 + i64::from(year.follows_leap);
            (jy - 1, 7 + k.div_euclid(30), k.rem_euclid(30) + 1)
        }
    })
}

// ---------------------------------------------------------------------------
// Calendars
// ---------------------------------------------------------------------------

/// A calendar system in which rules can be expressed.
///
/// Parsed case-insensitively from the names used by the configuration files;
/// `"Default"` and the empty string mean Gregorian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Calendar {
    #[default]
    Gregorian,
    Julian,
    /// Arithmetic Hebrew calendar. Months use the biblical numbering
    /// (1 = Nisan ... 7 = Tishri, 13 = Adar II in leap years), which is
    /// stable across leap years for the spring months.
    Hebrew,
    /// Tabular (civil) Islamic calendar.
    Hijri,
    /// Approximated by the tabular Islamic calendar: observed dates may
    /// differ by one day from the Saudi lookup tables.
    UmAlQura,
    /// Arithmetic Jalaali calendar.
    Persian,
    ThaiBuddhist,
    Taiwan,
    Korean,
    /// Astronomical lunisolar calendar at UTC+8 (see [`crate::chinese`]).
    /// The year is the lunar year beginning in that Gregorian year; months
    /// are the regular (non-leap) ones, 1..=12.
    Chinese,
    /// Same as [`Calendar::Chinese`] at UTC+9.
    KoreanLunisolar,
    /// Same as [`Calendar::Chinese`] at UTC+7.
    VietnameseLunisolar,
}

/// How a [`Calendar`] converts its dates.
enum System {
    /// Gregorian months and days, with an offset applied to the year.
    Offset(i64),
    Julian,
    Hebrew,
    Islamic,
    Persian,
    /// Chinese rules at the given UTC offset, in hours.
    Lunisolar(f64),
}

impl Calendar {
    fn system(self) -> System {
        match self {
            Calendar::Gregorian => System::Offset(0),
            Calendar::ThaiBuddhist => System::Offset(543),
            Calendar::Taiwan => System::Offset(-1911),
            Calendar::Korean => System::Offset(2333),
            Calendar::Julian => System::Julian,
            Calendar::Hebrew => System::Hebrew,
            Calendar::Hijri | Calendar::UmAlQura => System::Islamic,
            Calendar::Persian => System::Persian,
            Calendar::Chinese => System::Lunisolar(8.0),
            Calendar::KoreanLunisolar => System::Lunisolar(9.0),
            Calendar::VietnameseLunisolar => System::Lunisolar(7.0),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Calendar::Gregorian => "Gregorian",
            Calendar::Julian => "Julian",
            Calendar::Hebrew => "Hebrew",
            Calendar::Hijri => "Hijri",
            Calendar::UmAlQura => "UmAlQura",
            Calendar::Persian => "Persian",
            Calendar::ThaiBuddhist => "ThaiBuddhist",
            Calendar::Taiwan => "Taiwan",
            Calendar::Korean => "Korean",
            Calendar::Chinese => "Chinese",
            Calendar::KoreanLunisolar => "KoreanLunisolar",
            Calendar::VietnameseLunisolar => "VietnameseLunisolar",
        }
    }

    /// Gregorian date of a day of this calendar.
    pub fn to_gregorian(self, year: i32, month: u32, day: u32) -> Result<NaiveDate> {
        let (y, m, d) = (i64::from(year), i64::from(month), i64::from(day));
        match self.system() {
            System::Offset(offset) => make_date(y - offset, m, d),
            System::Julian => julian_to_gregorian(y, m, d),
            System::Hebrew => jdn_to_gregorian(hebrew_to_jdn(y, m, d)),
            System::Islamic => jdn_to_gregorian(islamic_to_jdn(y, m, d)),
            System::Persian => jdn_to_gregorian(jalaali_to_jdn(y, m, d)?),
            System::Lunisolar(tz) => chinese::lunar_to_gregorian(year, month, day, tz),
        }
    }

    /// `(year, month, day)` of a Gregorian date in this calendar.
    pub fn from_gregorian(self, d: NaiveDate) -> Result<(i32, u32, u32)> {
        let (year, month, day) = match self.system() {
            System::Offset(offset) => (
                i64::from(d.year()) + offset,
                i64::from(d.month()),
                i64::from(d.day()),
            ),
            System::Julian => jdn_to_julian(date_to_jdn(d)),
            System::Hebrew => jdn_to_hebrew(date_to_jdn(d)),
            System::Islamic => jdn_to_islamic(date_to_jdn(d)),
            System::Persian => jdn_to_jalaali(date_to_jdn(d))?,
            System::Lunisolar(tz) => return chinese::gregorian_to_lunar(d, tz),
        };
        match (year.try_into(), month.try_into(), day.try_into()) {
            (Ok(year), Ok(month), Ok(day)) => Ok((year, month, day)),
            _ => Err(Error::no_such_day(year, month, day)),
        }
    }

    /// Year of this calendar containing the Gregorian date `d`.
    pub fn year_of(self, d: NaiveDate) -> Result<i32> {
        self.from_gregorian(d).map(|(year, _, _)| year)
    }

    /// True when the dates of this calendar recur exactly once per Gregorian
    /// year (as opposed to lunar and lunisolar calendars).
    pub fn is_year_stable(self) -> bool {
        matches!(self.system(), System::Offset(_) | System::Julian)
    }
}

impl fmt::Display for Calendar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Calendar {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Ok(match name.trim().to_lowercase().as_str() {
            "" | "default" | "gregorian" => Calendar::Gregorian,
            "julian" => Calendar::Julian,
            "hebrew" => Calendar::Hebrew,
            "hijri" => Calendar::Hijri,
            "umalqura" => Calendar::UmAlQura,
            "persian" => Calendar::Persian,
            "thaibuddhist" => Calendar::ThaiBuddhist,
            "taiwan" => Calendar::Taiwan,
            "korean" => Calendar::Korean,
            "chinese" => Calendar::Chinese,
            "koreanlunisolar" => Calendar::KoreanLunisolar,
            "vietnameselunisolar" => Calendar::VietnameseLunisolar,
            // recognized by the configuration schema but not implemented
            "japanese" | "japaneselunisolar" | "taiwanlunisolar" => {
                return Err(Error::UnsupportedCalendar(name.to_owned()))
            }
            _ => return Err(Error::UnknownCalendar(name.to_owned())),
        })
    }
}
