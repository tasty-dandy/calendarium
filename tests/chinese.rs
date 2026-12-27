mod common;

use calendarium::chinese::{
    december_solstice, gregorian_to_lunar, lunar_new_year, lunar_to_gregorian, qingming,
};
use calendarium::{Calendar, DateRule};
use common::date;

#[test]
fn chinese_new_year_anchors() {
    for (year, month, day) in [
        (2020, 1, 25),
        (2021, 2, 12),
        (2022, 2, 1),
        (2023, 1, 22),
        (2024, 2, 10),
        (2025, 1, 29),
        (2026, 2, 17),
        (2027, 2, 6),
    ] {
        assert_eq!(lunar_new_year(year, 8.0).unwrap(), date(year, month, day));
    }
}

#[test]
fn festival_anchors_utc8() {
    let to = |y, m, d| lunar_to_gregorian(y, m, d, 8.0).unwrap();
    assert_eq!(to(2024, 5, 5), date(2024, 6, 10)); // Dragon Boat
    assert_eq!(to(2025, 5, 5), date(2025, 5, 31));
    assert_eq!(to(2024, 8, 15), date(2024, 9, 17)); // Mid-Autumn
    assert_eq!(to(2025, 8, 15), date(2025, 10, 6));
    assert_eq!(to(2026, 8, 15), date(2026, 9, 25));
    assert_eq!(to(2025, 4, 8), date(2025, 5, 5)); // Buddha
    assert_eq!(to(2025, 4, 15), date(2025, 5, 12)); // Vesak
    assert_eq!(to(2025, 9, 9), date(2025, 10, 29)); // Chung Yeung

    // 2023 has a leap month 2, 2025 a leap month 6: regular masks must land
    // on the regular months
    assert_eq!(to(2023, 4, 8), date(2023, 5, 26));
    assert_eq!(to(2023, 1, 1), date(2023, 1, 22));
}

#[test]
fn invalid_lunar_dates() {
    assert!(lunar_to_gregorian(2024, 13, 1, 8.0).is_err());
    assert!(lunar_to_gregorian(2024, 1, 31, 8.0).is_err());
    assert!(lunar_to_gregorian(2024, 1, 0, 8.0).is_err());
}

#[test]
fn solar_terms() {
    assert_eq!(qingming(2024, 8.0).unwrap(), date(2024, 4, 4));
    assert_eq!(qingming(2025, 8.0).unwrap(), date(2025, 4, 4));
    assert_eq!(qingming(2026, 8.0).unwrap(), date(2026, 4, 5));
    assert_eq!(december_solstice(2024, 8.0).unwrap(), date(2024, 12, 21));
    assert_eq!(december_solstice(2025, 8.0).unwrap(), date(2025, 12, 21));
    assert_eq!(december_solstice(2026, 8.0).unwrap(), date(2026, 12, 22));
}

#[test]
fn national_meridians() {
    // Korea (UTC+9): Seollal and Chuseok
    assert_eq!(lunar_new_year(2025, 9.0).unwrap(), date(2025, 1, 29));
    assert_eq!(
        lunar_to_gregorian(2024, 8, 15, 9.0).unwrap(),
        date(2024, 9, 17)
    );
    // Vietnam (UTC+7): Tet 2007 famously fell a day before China's CNY
    assert_eq!(lunar_new_year(2007, 7.0).unwrap(), date(2007, 2, 17));
    assert_eq!(lunar_new_year(2007, 8.0).unwrap(), date(2007, 2, 18));
    // Hung Kings
    assert_eq!(
        lunar_to_gregorian(2025, 3, 10, 7.0).unwrap(),
        date(2025, 4, 7)
    );
}

#[test]
fn round_trip() {
    for year in (1995..2051).step_by(3) {
        let new_year = lunar_new_year(year, 8.0).unwrap();
        assert_eq!(gregorian_to_lunar(new_year, 8.0).unwrap(), (year, 1, 1));
        let mid_autumn = lunar_to_gregorian(year, 8, 15, 8.0).unwrap();
        assert_eq!(gregorian_to_lunar(mid_autumn, 8.0).unwrap(), (year, 8, 15));
    }
}

#[test]
fn calendars() {
    let chinese = Calendar::Chinese;
    assert_eq!(chinese.to_gregorian(2025, 1, 1).unwrap(), date(2025, 1, 29));
    assert_eq!(chinese.year_of(date(2025, 1, 15)).unwrap(), 2024); // before CNY 2025
    assert_eq!(chinese.year_of(date(2025, 12, 31)).unwrap(), 2025);
    assert_eq!(
        Calendar::KoreanLunisolar.to_gregorian(2025, 8, 15).unwrap(),
        date(2025, 10, 6)
    );
    assert_eq!(
        Calendar::VietnameseLunisolar
            .to_gregorian(2007, 1, 1)
            .unwrap(),
        date(2007, 2, 17)
    );
}

#[test]
fn masks_in_rules() {
    let eval = |rule| {
        DateRule::parse(rule)
            .unwrap()
            .evaluate(2025, Calendar::Chinese)
            .unwrap()
    };
    assert_eq!(eval("1-1"), [date(2025, 1, 29)]);
    assert_eq!(eval("(1-1) - 1"), [date(2025, 1, 28)]);
}
