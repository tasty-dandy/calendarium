mod common;

use calendarium::chrono::{Datelike, NaiveDate, Weekday};
use calendarium::{
    register_function, registered_functions, Calendar, DateRule, Error, ObservedRule,
};
use common::date;

fn dates(rule: &str, year: i32) -> Vec<NaiveDate> {
    DateRule::parse(rule)
        .unwrap()
        .evaluate(year, Calendar::Gregorian)
        .unwrap()
}

fn fails(rule: &str, year: i32) -> bool {
    DateRule::parse(rule)
        .unwrap()
        .evaluate(year, Calendar::Gregorian)
        .is_err()
}

fn observed(rule: &str, year: i32, month: u32, day: u32) -> NaiveDate {
    ObservedRule::parse(rule)
        .unwrap()
        .evaluate(date(year, month, day))
        .unwrap()
}

#[test]
fn mask() {
    assert_eq!(dates("12-25", 2020), [date(2020, 12, 25)]);
    assert_eq!(dates("04-1", 2021), [date(2021, 4, 1)]);
    let hijri = DateRule::parse("10-1").unwrap();
    assert_eq!(
        hijri.evaluate(1442, Calendar::Hijri).unwrap(),
        [date(2021, 5, 13)]
    );
}

#[test]
fn easter_functions() {
    assert_eq!(dates("[EASTER]", 2020), [date(2020, 4, 12)]);
    assert_eq!(dates("[easter]", 2020), [date(2020, 4, 12)]);
    assert_eq!(dates("[ORTHODOX_EASTER]", 2021), [date(2021, 5, 2)]);
}

#[test]
fn jewish_functions() {
    assert_eq!(dates("[PASSOVER]", 2024), [date(2024, 4, 23)]);
    assert_eq!(dates("[ROSH_HASHANAH]", 2019), [date(2019, 9, 30)]);
    assert_eq!(dates("[YOM_KIPPUR]", 2024), [date(2024, 10, 12)]);
    assert_eq!(dates("[HANUKKAH]", 2024), [date(2024, 12, 26)]);
}

#[test]
fn east_asian_functions() {
    assert_eq!(dates("[QINGMING]", 2025), [date(2025, 4, 4)]);
    assert_eq!(dates("[DONGZHI]", 2026), [date(2026, 12, 22)]);
    assert_eq!(dates("[VERNAL_EQUINOX_JAPAN]", 2024), [date(2024, 3, 20)]);
    assert_eq!(dates("[VERNAL_EQUINOX_JAPAN]", 2026), [date(2026, 3, 20)]);
    assert_eq!(dates("[AUTUMNAL_EQUINOX_JAPAN]", 2024), [date(2024, 9, 22)]);
    assert_eq!(dates("[AUTUMNAL_EQUINOX_JAPAN]", 2025), [date(2025, 9, 23)]);
    assert!(fails("[VERNAL_EQUINOX_JAPAN]", 1979));
}

#[test]
fn gazetted_functions() {
    assert_eq!(dates("[DEEPAVALI]", 2024), [date(2024, 10, 31)]);
    assert_eq!(dates("[DEEPAVALI]", 2025), [date(2025, 10, 20)]);
    assert_eq!(dates("[MATARIKI]", 2024), [date(2024, 6, 28)]);
    assert_eq!(dates("[MATARIKI]", 2025), [date(2025, 6, 20)]);
    assert_eq!(dates("[MATARIKI]", 2026), [date(2026, 7, 10)]);
    // 2023 and 2026 are Thai leap-month years
    assert_eq!(dates("[MAKHA_BUCHA]", 2024), [date(2024, 2, 24)]);
    assert_eq!(dates("[MAKHA_BUCHA]", 2025), [date(2025, 2, 12)]);
    assert_eq!(dates("[MAKHA_BUCHA]", 2026), [date(2026, 3, 3)]);
    assert_eq!(dates("[VISAKHA_BUCHA]", 2024), [date(2024, 5, 22)]);
    assert_eq!(dates("[VISAKHA_BUCHA]", 2025), [date(2025, 5, 11)]);
    assert_eq!(dates("[ASARNHA_BUCHA]", 2025), [date(2025, 7, 10)]);
    // Khao Phansa is the day after Asarnha Bucha
    assert_eq!(dates("([ASARNHA_BUCHA]) + 1", 2025), [date(2025, 7, 11)]);

    for name in ["DEEPAVALI", "MATARIKI", "VISAKHA_BUCHA"] {
        assert!(fails(&format!("[{name}]"), 2060));
    }
}

#[test]
fn june_solstice_chile() {
    // dates tabulated by law 21.357
    let days = [21, 21, 21, 20, 20, 21, 21, 20, 20, 21];
    for (year, day) in (2021..=2030).zip(days) {
        assert_eq!(dates("[JUNE_SOLSTICE_CHILE]", year), [date(year, 6, day)]);
    }
}

#[test]
fn offsets() {
    assert_eq!(dates("([EASTER]) + 39", 2020), [date(2020, 5, 21)]);
    assert_eq!(dates("([EASTER]) - 2", 2020), [date(2020, 4, 10)]);
    assert_eq!(dates("[EASTER] + 49", 2020), [date(2020, 5, 31)]);
    assert_eq!(dates("([EASTER]) - 51", 2020), [date(2020, 2, 21)]);
}

#[test]
fn weekday_shift() {
    // Wednesday before 23 November (German Day of Prayer and Repentance)
    let rule = "((11-23) - 1) << Wednesday";
    assert_eq!(dates(rule, 2020), [date(2020, 11, 18)]);
    assert_eq!(dates(rule, 2021), [date(2021, 11, 17)]);
    assert_eq!(dates(rule, 2022), [date(2022, 11, 16)]);
    // >> / << stay in place when already on the weekday
    assert_eq!(dates("(11-18) << WEDNESDAY", 2020), [date(2020, 11, 18)]);
    assert_eq!(dates("(11-18) >> WEDNESDAY", 2020), [date(2020, 11, 18)]);
}

#[test]
fn all_weekdays() {
    let mondays = dates("*MONDAY", 2020);
    assert_eq!(mondays.len(), 52);
    assert!(mondays
        .iter()
        .all(|d| d.weekday() == Weekday::Mon && d.year() == 2020));
}

#[test]
fn observed_weekend_to_monday() {
    let rule = "? (SATURDAY | SUNDAY) : >> MONDAY";
    assert_eq!(observed(rule, 2021, 1, 2), date(2021, 1, 4)); // saturday
    assert_eq!(observed(rule, 2021, 1, 3), date(2021, 1, 4)); // sunday
    assert_eq!(observed(rule, 2021, 1, 5), date(2021, 1, 5)); // tuesday, unchanged
}

#[test]
fn observed_other_conditions() {
    let rule = "? SUNDAY : >> MONDAY";
    assert_eq!(observed(rule, 2021, 1, 3), date(2021, 1, 4));
    assert_eq!(observed(rule, 2021, 1, 2), date(2021, 1, 2));
    let rule = "? (THURSDAY | FRIDAY) : >> SATURDAY";
    assert_eq!(observed(rule, 2021, 1, 1), date(2021, 1, 2));
    assert_eq!(observed("+ 2", 2021, 1, 1), date(2021, 1, 3)); // unconditional
}

#[test]
fn observed_multi_clause() {
    // US style: Saturday -> preceding Friday, Sunday -> Monday
    let rule = "? SATURDAY : << FRIDAY ; ? SUNDAY : >> MONDAY";
    assert_eq!(observed(rule, 2021, 7, 3), date(2021, 7, 2));
    assert_eq!(observed(rule, 2021, 7, 4), date(2021, 7, 5));
    assert_eq!(observed(rule, 2021, 7, 5), date(2021, 7, 5));
    // UK Boxing Day, skipping the substitute of Christmas Day
    let rule = "? SATURDAY : >> MONDAY ; ? SUNDAY : >> TUESDAY";
    assert_eq!(observed(rule, 2020, 12, 26), date(2020, 12, 28));
    assert_eq!(observed(rule, 2021, 12, 26), date(2021, 12, 28));
    assert_eq!(observed(rule, 2022, 12, 26), date(2022, 12, 26));
    // the first matching clause wins
    let rule = "? SUNDAY : >> MONDAY ; ? SUNDAY : >> TUESDAY";
    assert_eq!(observed(rule, 2021, 1, 3), date(2021, 1, 4));
}

#[test]
fn custom_function() {
    register_function("midwinter", |year| Ok(vec![date(year, 12, 24)]));
    assert!(registered_functions().contains(&"MIDWINTER".to_owned()));
    assert_eq!(dates("[MIDWINTER] - 1", 2024), [date(2024, 12, 23)]);
}

#[test]
fn syntax_errors() {
    let deep = "(".repeat(100_000);
    for rule in [
        "",
        "[UNKNOWN_FUNCTION]",
        "12-25 extra garbage ~~",
        "((12-25)",
        "12 > MONDAY",
        "99999999999-1",
        &deep,
    ] {
        assert!(
            matches!(DateRule::parse(rule), Err(Error::RuleSyntax { .. })),
            "{rule:.40}"
        );
    }
    for rule in ["? NOTADAY : >> MONDAY", "12-25", "? SUNDAY >> MONDAY"] {
        assert!(
            matches!(ObservedRule::parse(rule), Err(Error::RuleSyntax { .. })),
            "{rule}"
        );
    }
}

#[test]
fn meaningless_rules_are_evaluation_errors() {
    for rule in ["5", "MONDAY", "1 + 2", "(1-1) + MONDAY", "(1-1) >> 3"] {
        assert!(fails(rule, 2024), "{rule}");
    }
    assert!(fails("(12-31) + 1", 9999));
}
