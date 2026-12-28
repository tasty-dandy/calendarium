//! Astronomical Chinese lunisolar calendar.
//!
//! Months begin on the day of the astronomical new moon in local standard
//! time; the month containing the December solstice is month 11; in a leap
//! suì (the solstice-to-solstice span containing 13 month starts) the leap
//! month is the first one that contains no major solar term (zhōngqì).
//!
//! The computation is parameterized by a fixed UTC offset, which is what
//! distinguishes the national calendars built on the same rules:
//!
//! * `8.0` -- China, Hong Kong, Macao, Singapore, Malaysia;
//! * `9.0` -- Korea;
//! * `7.0` -- Vietnam. Tet occasionally differs from the Chinese New Year
//!   (e.g. 2007: 17 vs 18 February), which this module reproduces.
//!
//! New moon instants follow Meeus, *Astronomical Algorithms*, ch. 49, and
//! the apparent solar longitude ch. 25 (low-precision series); both are
//! accurate to well under a minute, far below the day resolution needed.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use chrono::{Datelike, NaiveDate};

use crate::calendars::{add_days, check_year, gregorian_to_jdn, jdn_to_gregorian};
use crate::error::{Error, Result};

/// TT - UT1, Espenak/Meeus polynomial for 2005-2050 (fine nearby).
fn delta_t_seconds(year: f64) -> f64 {
    let t = year - 2000.0;
    62.92 + 0.32217 * t + 0.005589 * t * t
}

/// Calendar date of a TT instant at the given fixed UTC offset.
fn jde_to_local_date(jde: f64, tz_hours: f64) -> Result<NaiveDate> {
    let year = 2000.0 + (jde - 2451545.0) / 365.25;
    let jd_ut = jde - delta_t_seconds(year) / 86400.0;
    let local = jd_ut + tz_hours / 24.0;
    jdn_to_gregorian((local + 0.5).floor() as i64)
}

// ---------------------------------------------------------------------------
// New moons (Meeus ch. 49)
// ---------------------------------------------------------------------------

/// Instant (TT) of the `k`-th new moon since January 2000.
#[rustfmt::skip]
fn new_moon_jde(k: i64) -> f64 {
    let k = k as f64;
    let t = k / 1236.85;
    let (t2, t3, t4) = (t * t, t.powi(3), t.powi(4));

    let mut jde = 2451550.09766 + 29.530588861 * k
        + 0.00015437 * t2 - 0.000000150 * t3 + 0.00000000073 * t4;

    let e = 1.0 - 0.002516 * t - 0.0000074 * t2;
    let m = (2.5534 + 29.10535670 * k - 0.0000014 * t2 - 0.00000011 * t3).to_radians();
    let mp = (201.5643 + 385.81693528 * k + 0.0107582 * t2
        + 0.00001238 * t3 - 0.000000058 * t4).to_radians();
    let f = (160.7108 + 390.67050284 * k - 0.0016118 * t2
        - 0.00000227 * t3 + 0.000000011 * t4).to_radians();
    let om = (124.7746 - 1.56375588 * k + 0.0020672 * t2 + 0.00000215 * t3).to_radians();

    jde += -0.40720 * mp.sin()
        + 0.17241 * e * m.sin()
        + 0.01608 * (2.0 * mp).sin()
        + 0.01039 * (2.0 * f).sin()
        + 0.00739 * e * (mp - m).sin()
        - 0.00514 * e * (mp + m).sin()
        + 0.00208 * e * e * (2.0 * m).sin()
        - 0.00111 * (mp - 2.0 * f).sin()
        - 0.00057 * (mp + 2.0 * f).sin()
        + 0.00056 * e * (2.0 * mp + m).sin()
        - 0.00042 * (3.0 * mp).sin()
        + 0.00042 * e * (m + 2.0 * f).sin()
        + 0.00038 * e * (m - 2.0 * f).sin()
        - 0.00024 * e * (2.0 * mp - m).sin()
        - 0.00017 * om.sin()
        - 0.00007 * (mp + 2.0 * m).sin()
        + 0.00004 * (2.0 * mp - 2.0 * f).sin()
        + 0.00004 * (3.0 * m).sin()
        + 0.00003 * (mp + m - 2.0 * f).sin()
        + 0.00003 * (2.0 * mp + 2.0 * f).sin()
        - 0.00003 * (mp + m + 2.0 * f).sin()
        + 0.00003 * (mp - m + 2.0 * f).sin()
        - 0.00002 * (mp - m - 2.0 * f).sin()
        - 0.00002 * (3.0 * mp + m).sin()
        + 0.00002 * (4.0 * mp).sin();

    // planetary corrections: (angle in degrees, coefficient)
    let corrections = [
        (299.77 + 0.107408 * k - 0.009173 * t2, 0.000325),
        (251.88 + 0.016321 * k, 0.000165),
        (251.83 + 26.651886 * k, 0.000164),
        (349.42 + 36.412478 * k, 0.000126),
        (84.66 + 18.206239 * k, 0.000110),
        (141.74 + 53.303771 * k, 0.000062),
        (207.14 + 2.453732 * k, 0.000060),
        (154.84 + 7.306860 * k, 0.000056),
        (34.52 + 27.261239 * k, 0.000047),
        (207.19 + 0.121824 * k, 0.000042),
        (291.34 + 1.844379 * k, 0.000040),
        (161.72 + 24.198154 * k, 0.000037),
        (239.56 + 25.513099 * k, 0.000035),
        (331.55 + 3.592518 * k, 0.000023),
    ];
    for (angle, coefficient) in corrections {
        jde += coefficient * angle.to_radians().sin();
    }

    jde
}

fn new_moon_date(k: i64, tz_hours: f64) -> Result<NaiveDate> {
    jde_to_local_date(new_moon_jde(k), tz_hours)
}

/// Index of the last new moon on or before `d` (local date).
fn new_moon_on_or_before(d: NaiveDate, tz_hours: f64) -> Result<i64> {
    let approx = f64::from(d.year()) + f64::from(d.ordinal0()) / 365.25;
    let mut k = ((approx - 2000.0) * 12.3685).floor() as i64;
    while new_moon_date(k + 1, tz_hours)? <= d {
        k += 1;
    }
    while new_moon_date(k, tz_hours)? > d {
        k -= 1;
    }
    Ok(k)
}

// ---------------------------------------------------------------------------
// Apparent solar longitude and solar terms (Meeus ch. 25)
// ---------------------------------------------------------------------------

/// Apparent longitude of the sun, in degrees.
fn sun_apparent_longitude(jde: f64) -> f64 {
    let t = (jde - 2451545.0) / 36525.0;
    let l0 = 280.46646 + 36000.76983 * t + 0.0003032 * t * t;
    let m = (357.52911 + 35999.05029 * t - 0.0001537 * t * t).to_radians();
    let c = (1.914602 - 0.004817 * t - 0.000014 * t * t) * m.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * m).sin()
        + 0.000289 * (3.0 * m).sin();
    let om = (125.04 - 1934.136 * t).to_radians();
    (l0 + c - 0.00569 - 0.00478 * om.sin()).rem_euclid(360.0)
}

/// TT instant near `guess` when the sun reaches `longitude`.
fn solar_term_jde(longitude: f64, guess: f64) -> f64 {
    let mut jde = guess;
    for _ in 0..6 {
        let diff = (longitude - sun_apparent_longitude(jde) + 180.0).rem_euclid(360.0) - 180.0;
        jde += diff / 0.98565; // mean solar motion, degrees per day
    }
    jde
}

/// Local date in `year` when the sun reaches `longitude` degrees.
///
/// The guess assumes the term named by its longitude in the usual solar
/// year (e.g. 15 = Qingming in April, 270 = December solstice).
pub fn solar_term_date(year: i32, longitude: f64, tz_hours: f64) -> Result<NaiveDate> {
    // day-of-year estimate: sun at 280 deg around 1 January
    let day_of_year = (longitude - 280.0).rem_euclid(360.0) / 0.98565;
    let guess = gregorian_to_jdn(year.into(), 1, 1) as f64 + day_of_year;
    jde_to_local_date(solar_term_jde(longitude, guess), tz_hours)
}

/// Qingming festival: the solar term at 15 degrees (early April).
pub fn qingming(year: i32, tz_hours: f64) -> Result<NaiveDate> {
    solar_term_date(year, 15.0, tz_hours)
}

/// Local date of the December solstice (Dongzhi).
pub fn december_solstice(year: i32, tz_hours: f64) -> Result<NaiveDate> {
    solar_term_date(year, 270.0, tz_hours)
}

// ---------------------------------------------------------------------------
// Month assembly
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Month {
    /// 1..=12; a leap month keeps the number of the month it follows.
    number: u32,
    is_leap: bool,
    start: NaiveDate,
}

type SuiCache = Mutex<HashMap<(i32, u64), Arc<[Month]>>>;

/// Months of the suì ending at the December solstice of `gyear`: from month
/// 11 of lunar year `gyear - 1` through month 10 of lunar year `gyear`.
fn sui_months(gyear: i32, tz_hours: f64) -> Result<Arc<[Month]>> {
    static CACHE: LazyLock<SuiCache> = LazyLock::new(Mutex::default);
    let cache = || CACHE.lock().unwrap_or_else(PoisonError::into_inner);

    let key = (gyear, tz_hours.to_bits());
    if let Some(months) = cache().get(&key) {
        return Ok(Arc::clone(months));
    }
    let months: Arc<[Month]> = compute_sui_months(gyear, tz_hours)?.into();
    cache().insert(key, Arc::clone(&months));
    Ok(months)
}

fn compute_sui_months(gyear: i32, tz_hours: f64) -> Result<Vec<Month>> {
    check_year(gyear)?;
    let first = new_moon_on_or_before(december_solstice(gyear - 1, tz_hours)?, tz_hours)?;
    let last = new_moon_on_or_before(december_solstice(gyear, tz_hours)?, tz_hours)?;

    let starts = (first..=last)
        .map(|k| new_moon_date(k, tz_hours))
        .collect::<Result<Vec<_>>>()?;
    let is_leap_sui = starts.len() - 1 == 13;

    // major solar terms (zhongqi) of the sui: 270, 300, ..., 270 degrees
    let base = solar_term_jde(270.0, gregorian_to_jdn(i64::from(gyear) - 1, 12, 21) as f64);
    let zhongqi = (0..13)
        .map(|i| {
            let longitude = (270.0 + 30.0 * f64::from(i)) % 360.0;
            let guess = base + f64::from(i) * 30.44;
            jde_to_local_date(solar_term_jde(longitude, guess), tz_hours)
        })
        .collect::<Result<Vec<_>>>()?;

    let mut months: Vec<Month> = Vec::with_capacity(13);
    let mut number = 11;
    let mut leap_used = false;
    for (i, span) in starts.windows(2).enumerate() {
        let (start, end) = (span[0], span[1]);
        let has_zhongqi = zhongqi.iter().any(|z| (start..end).contains(z));
        let is_leap = i > 0 && is_leap_sui && !leap_used && !has_zhongqi;
        if is_leap {
            leap_used = true;
        } else if i > 0 {
            number = number % 12 + 1;
        }
        months.push(Month {
            number,
            is_leap,
            start,
        });
    }
    Ok(months)
}

/// All months of lunar year `lyear` (1..=12 plus leaps), each with its
/// exclusive end date.
fn year_months(lyear: i32, tz_hours: f64) -> Result<Vec<(Month, NaiveDate)>> {
    check_year(lyear)?;
    let current = sui_months(lyear, tz_hours)?;
    let next = sui_months(lyear + 1, tz_hours)?;

    let months: Vec<Month> = (current.iter().filter(|m| m.number < 11))
        .chain(next.iter().filter(|m| m.number >= 11))
        .copied()
        .collect();
    let end = match (next.iter().find(|m| m.number == 1), months.last()) {
        (Some(new_year), _) => new_year.start,
        (None, Some(last)) => add_days(last.start, 30)?,
        (None, None) => return Err(not_located("months", lyear)),
    };

    let ends = months.iter().skip(1).map(|m| m.start).chain([end]);
    Ok(months.iter().copied().zip(ends).collect())
}

fn not_located(what: impl std::fmt::Display, lyear: i32) -> Error {
    Error::InvalidDate(format!("{what} not found in lunar year {lyear}"))
}

/// Local date of lunar month 1 day 1 of the lunar year `gyear`.
pub fn lunar_new_year(gyear: i32, tz_hours: f64) -> Result<NaiveDate> {
    sui_months(gyear, tz_hours)?
        .iter()
        .find(|m| m.number == 1 && !m.is_leap)
        .map(|m| m.start)
        .ok_or_else(|| not_located("month 1", gyear))
}

/// Gregorian date of a (regular) lunar month/day of lunar year `lyear`.
pub fn lunar_to_gregorian(lyear: i32, month: u32, day: u32, tz_hours: f64) -> Result<NaiveDate> {
    if !(1..=12).contains(&month) {
        return Err(Error::InvalidDate(format!(
            "lunar month must be 1..12, got {month}"
        )));
    }
    let months = year_months(lyear, tz_hours)?;
    let (found, end) = months
        .iter()
        .find(|(m, _)| m.number == month && !m.is_leap)
        .ok_or_else(|| not_located(format_args!("month {month}"), lyear))?;
    let length = (*end - found.start).num_days();
    if !(1..=length).contains(&i64::from(day)) {
        return Err(Error::InvalidDate(format!(
            "lunar {lyear}-{month} has {length} days, got day {day}"
        )));
    }
    add_days(found.start, i64::from(day) - 1)
}

/// (lunar year, month, day) containing `d` (leap months keep their regular
/// month number).
pub fn gregorian_to_lunar(d: NaiveDate, tz_hours: f64) -> Result<(i32, u32, u32)> {
    let lyear = if d >= lunar_new_year(d.year(), tz_hours)? {
        d.year()
    } else {
        d.year() - 1
    };
    year_months(lyear, tz_hours)?
        .iter()
        .find(|(month, end)| (month.start..*end).contains(&d))
        .map(|(month, _)| {
            let day = (d - month.start).num_days() as u32 + 1;
            (lyear, month.number, day)
        })
        .ok_or_else(|| not_located(d, lyear))
}
