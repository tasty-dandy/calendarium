//! Easter computation.

use chrono::NaiveDate;

use crate::calendars::{julian_to_gregorian, make_date};
use crate::error::Result;

/// Gregorian (western) Easter Sunday.
///
/// Meeus/Jones/Butcher Gregorian algorithm,
/// <https://en.wikipedia.org/wiki/Computus>
#[allow(clippy::many_single_char_names)]
pub fn easter_date(year: i32) -> Result<NaiveDate> {
    let y = i64::from(year);
    let a = y.rem_euclid(19);
    let b = y.div_euclid(100);
    let c = y.rem_euclid(100);
    let d = b.div_euclid(4);
    let e = b.rem_euclid(4);
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d - g + 15).rem_euclid(30);
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    make_date(y, n / 31, n % 31 + 1)
}

/// Orthodox (eastern) Easter Sunday, as a Gregorian calendar date.
///
/// Meeus Julian algorithm: the result is computed in the Julian calendar
/// and converted to the Gregorian calendar.
pub fn orthodox_easter_date(year: i32) -> Result<NaiveDate> {
    let y = i64::from(year);
    let a = y.rem_euclid(4);
    let b = y.rem_euclid(7);
    let c = y.rem_euclid(19);
    let d = (19 * c + 15) % 30;
    let e = (2 * a + 4 * b - d + 34) % 7;
    let n = d + e + 114;
    julian_to_gregorian(y, n / 31, n % 31 + 1)
}
