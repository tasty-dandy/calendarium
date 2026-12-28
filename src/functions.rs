//! Registry of the named computed dates (`[EASTER]`, `[PASSOVER]`, ...).
//!
//! Each function takes the (Gregorian) year and returns a list of dates.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use chrono::NaiveDate;

use crate::calendars::{check_year, jdn_to_gregorian, make_date, Calendar};
use crate::chinese::{december_solstice, qingming};
use crate::easter::{easter_date, orthodox_easter_date};
use crate::error::{Error, Result};

type Function = Arc<dyn Fn(i32) -> Result<Vec<NaiveDate>> + Send + Sync>;

/// `(year, month, day)` of officially gazetted dates, in year order.
type Table = &'static [(i32, u32, u32)];

/// Public holiday dates of Matariki (New Zealand, te Pire mo te Hararei
/// Tumatanui o te Kahui o Matariki 2022).
const MATARIKI: Table = &[
    (2022, 6, 24),
    (2023, 7, 14),
    (2024, 6, 28),
    (2025, 6, 20),
    (2026, 7, 10),
    (2027, 6, 25),
    (2028, 7, 14),
    (2029, 7, 6),
    (2030, 6, 21),
];

/// Singapore/Malaysia official calendars.
const DEEPAVALI: Table = &[
    (2020, 11, 14),
    (2021, 11, 4),
    (2022, 10, 24),
    (2023, 11, 12),
    (2024, 10, 31),
    (2025, 10, 20),
    (2026, 11, 8),
    (2027, 10, 28),
];

// Thai Buddhist holidays follow the Thai lunar calendar (whose month
// numbering and intercalation differ from the Chinese calendar) and are
// gazetted by the Cabinet.
const MAKHA_BUCHA: Table = &[
    (2020, 2, 8),
    (2021, 2, 26),
    (2022, 2, 16),
    (2023, 3, 6),
    (2024, 2, 24),
    (2025, 2, 12),
    (2026, 3, 3),
    (2027, 2, 21),
];
const VISAKHA_BUCHA: Table = &[
    (2020, 5, 6),
    (2021, 5, 26),
    (2022, 5, 15),
    (2023, 6, 3),
    (2024, 5, 22),
    (2025, 5, 11),
    (2026, 5, 31),
    (2027, 5, 20),
];
const ASARNHA_BUCHA: Table = &[
    (2020, 7, 5),
    (2021, 7, 24),
    (2022, 7, 13),
    (2023, 8, 1),
    (2024, 7, 20),
    (2025, 7, 10),
    (2026, 7, 29),
    (2027, 7, 18),
];

const GAZETTED: [(&str, Table); 5] = [
    ("ASARNHA_BUCHA", ASARNHA_BUCHA),
    ("DEEPAVALI", DEEPAVALI),
    ("MAKHA_BUCHA", MAKHA_BUCHA),
    ("MATARIKI", MATARIKI),
    ("VISAKHA_BUCHA", VISAKHA_BUCHA),
];

fn coverage(table: Table) -> (i32, i32) {
    (table[0].0, table[table.len() - 1].0)
}

/// Last year of a gazetted table, `None` for the other functions.
pub(crate) fn last_gazetted_year(name: &str) -> Option<i32> {
    let (_, table) = GAZETTED.iter().find(|(gazetted, _)| *gazetted == name)?;
    Some(coverage(table).1)
}

fn gazetted(name: &str, table: Table, year: i32) -> Result<NaiveDate> {
    let &(_, month, day) = table.iter().find(|entry| entry.0 == year).ok_or_else(|| {
        let (first, last) = coverage(table);
        Error::YearOutOfRange(format!(
            "{name} gazetted table covers {first}-{last}, not {year}"
        ))
    })?;
    make_date(year.into(), month.into(), day.into())
}

/// Date of the Hebrew year that is `offset` years ahead of `year`.
fn hebrew(year: i32, offset: i32, month: u32, day: u32) -> Result<NaiveDate> {
    check_year(year)?;
    Calendar::Hebrew.to_gregorian(year + offset, month, day)
}

/// Official arithmetic formula of the Japanese equinoxes, valid 1980-2099.
fn equinox_japan(year: i32, month: i64, base: f64) -> Result<NaiveDate> {
    if !(1980..=2099).contains(&year) {
        return Err(Error::YearOutOfRange(format!(
            "Japanese equinox formula is valid for 1980-2099, not {year}"
        )));
    }
    let n = year - 1980;
    let day = base + 0.242194 * f64::from(n) - f64::from(n / 4);
    make_date(year.into(), month, day as i64)
}

/// National Day of Indigenous Peoples (Chile, law 21.357): the June solstice
/// as a continental-Chile (UTC-4) calendar date.
///
/// Mean-solstice approximation from Meeus, *Astronomical Algorithms* ch. 27
/// (accurate to ~15 minutes); 2021 follows the date fixed by the law.
fn june_solstice_chile(year: i32) -> Result<NaiveDate> {
    if year == 2021 {
        return make_date(2021, 6, 21);
    }
    let y = (f64::from(year) - 2000.0) / 1000.0;
    let jde = 2451716.56767 + 365241.62603 * y + 0.00325 * y.powi(2) + 0.00888 * y.powi(3)
        - 0.00030 * y.powi(4);
    let local = jde - 4.0 / 24.0; // continental Chile is UTC-4 in June (no DST)
    jdn_to_gregorian((local + 0.5) as i64)
}

static FUNCTIONS: LazyLock<RwLock<BTreeMap<String, Function>>> = LazyLock::new(|| {
    let mut functions = BTreeMap::<String, Function>::new();
    let mut add = |name: &str, function: fn(i32) -> Result<NaiveDate>| {
        let function = move |year| Ok(vec![function(year)?]);
        functions.insert(name.to_owned(), Arc::new(function));
    };
    add("EASTER", easter_date);
    add("ORTHODOX_EASTER", orthodox_easter_date);
    // Pesach I: 15 Nisan of the Hebrew year overlapping the given spring
    add("PASSOVER", |year| hebrew(year, 3760, 1, 15));
    // 1 Tishri of the Hebrew year beginning in the given Gregorian year
    add("ROSH_HASHANAH", |year| hebrew(year, 3761, 7, 1));
    add("YOM_KIPPUR", |year| hebrew(year, 3761, 7, 10));
    // first day of Hanukkah: 25 Kislev
    add("HANUKKAH", |year| hebrew(year, 3761, 9, 25));
    add("VERNAL_EQUINOX_JAPAN", |year| {
        equinox_japan(year, 3, 20.8431)
    });
    add("AUTUMNAL_EQUINOX_JAPAN", |year| {
        equinox_japan(year, 9, 23.2488)
    });
    add("JUNE_SOLSTICE_CHILE", june_solstice_chile);
    add("QINGMING", |year| qingming(year, 8.0));
    add("DONGZHI", |year| december_solstice(year, 8.0));

    for (name, table) in GAZETTED {
        let function = move |year| Ok(vec![gazetted(name, table, year)?]);
        functions.insert(name.to_owned(), Arc::new(function));
    }
    RwLock::new(functions)
});

fn lookup(name: &str) -> Option<Function> {
    let functions = FUNCTIONS.read().unwrap_or_else(PoisonError::into_inner);
    functions.get(name).cloned()
}

pub(crate) fn is_registered(name: &str) -> bool {
    lookup(name).is_some()
}

pub(crate) fn call(name: &str, year: i32) -> Result<Vec<NaiveDate>> {
    // rules are only compiled when their functions exist, and functions are
    // never unregistered
    let function = lookup(name).expect("function checked by the rule parser");
    function(year)
}

/// Register (or override) a named computed date usable as `[NAME]` in every
/// rule compiled afterwards.
///
/// ```
/// use calendarium::{chrono::NaiveDate, register_function, Calendar, DateRule};
///
/// register_function("MIDSUMMER", |year| {
///     Ok(NaiveDate::from_ymd_opt(year, 6, 24).into_iter().collect())
/// });
/// let eve = DateRule::parse("[MIDSUMMER] - 1")?;
/// assert_eq!(eve.evaluate(2024, Calendar::Gregorian)?[0].to_string(), "2024-06-23");
/// # Ok::<(), calendarium::Error>(())
/// ```
pub fn register_function<F>(name: &str, function: F)
where
    F: Fn(i32) -> Result<Vec<NaiveDate>> + Send + Sync + 'static,
{
    FUNCTIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_uppercase(), Arc::new(function));
}

/// Names usable as `[NAME]` in rules, sorted.
pub fn registered_functions() -> Vec<String> {
    let functions = FUNCTIONS.read().unwrap_or_else(PoisonError::into_inner);
    functions.keys().cloned().collect()
}

/// Year coverage of the gazetted tables: `{function: (first, last)}`.
///
/// These tables come from official gazettes and must be extended by hand as
/// new dates are published; `cargo xtask check-gazetted-tables` monitors them.
pub fn gazetted_coverage() -> BTreeMap<&'static str, (i32, i32)> {
    GAZETTED
        .iter()
        .map(|&(name, table)| (name, coverage(table)))
        .collect()
}
