//! Legal holidays of countries reviewed against their official list.
//!
//! Unlike the golden snapshots, these expectations are written by hand from
//! the law: they cannot be regenerated from the data.

mod common;

use calendarium::chrono::{Datelike, NaiveDate, Weekday};
use calendarium::{Calendarium, DateKey, Error};
use common::date;

fn cal() -> Calendarium {
    Calendarium::bundled().unwrap()
}

/// `(month, day)` of the legal holidays of a year.
fn free(country: &str, region: &str, year: i32) -> Vec<(u32, u32)> {
    cal()
        .get_dates(year, country, region, DateKey::Actual)
        .unwrap()
        .into_values()
        .filter(|identified| identified.free())
        .map(|identified| (identified.date.month(), identified.date.day()))
        .collect()
}

/// Legal holidays of a region which are not nationwide.
fn regional(country: &str, region: &str, year: i32) -> Vec<(u32, u32)> {
    let national = free(country, "", year);
    let mut days = free(country, region, year);
    assert!(national.iter().all(|day| days.contains(day)));
    days.retain(|day| !national.contains(day));
    days
}

#[test]
fn france() {
    let national = [
        (1, 1),
        (3, 29),
        (5, 1),
        (5, 6),
        (5, 8),
        (5, 17),
        (7, 14),
        (8, 15),
        (11, 1),
        (11, 11),
        (12, 25),
    ];
    assert_eq!(free("France", "", 2027), national);
    for region in ["57", "67", "68"] {
        assert_eq!(regional("France", region, 2027), [(3, 26), (12, 26)]);
    }
    for (region, day) in [
        ("971", (5, 27)),
        ("972", (5, 22)),
        ("973", (6, 10)),
        ("974", (12, 20)),
        ("976", (4, 27)),
        ("977", (10, 9)),
        ("978", (5, 28)),
    ] {
        assert_eq!(regional("France", region, 2027), [day], "{region}");
    }
    assert_eq!(regional("France", "978", 2017), [(5, 27)]);
    assert!(matches!(
        cal().get_dates(2027, "France", "99", DateKey::Actual),
        Err(Error::UnknownRegion { .. })
    ));
}

#[test]
fn germany() {
    let national = [
        (1, 1),
        (4, 3),
        (4, 6),
        (5, 1),
        (5, 14),
        (5, 25),
        (10, 3),
        (12, 25),
        (12, 26),
    ];
    assert_eq!(free("Germany", "", 2026), national);

    let (epiphany, women, corpus_christi) = ((1, 6), (3, 8), (6, 4));
    let (assumption, children, reformation) = ((8, 15), (9, 20), (10, 31));
    let (all_saints, repentance) = ((11, 1), (11, 18));
    let expected = [
        ("BB", vec![(4, 5), (5, 24), reformation]),
        ("BE", vec![women]),
        ("BW", vec![epiphany, corpus_christi, all_saints]),
        ("BY", vec![epiphany, corpus_christi, assumption, all_saints]),
        ("HB", vec![reformation]),
        ("HE", vec![corpus_christi]),
        ("HH", vec![reformation]),
        ("MV", vec![women, reformation]),
        ("NI", vec![reformation]),
        ("NW", vec![corpus_christi, all_saints]),
        ("RP", vec![corpus_christi, all_saints]),
        ("SH", vec![reformation]),
        ("SL", vec![corpus_christi, assumption, all_saints]),
        ("SN", vec![reformation, repentance]),
        ("ST", vec![epiphany, reformation]),
        ("TH", vec![children, reformation]),
    ];
    assert_eq!(cal().regions("Germany"), expected.each_ref().map(|e| e.0));
    for (land, days) in &expected {
        assert_eq!(regional("Germany", land, 2026), *days, "{land}");
    }
}

#[test]
fn germany_changes() {
    let is_free = |land, y, m, d| cal().is_free(date(y, m, d), "Germany", land).unwrap();
    assert!(!is_free("BE", 2018, 3, 8) && is_free("BE", 2019, 3, 8));
    assert!(!is_free("MV", 2022, 3, 8) && is_free("MV", 2023, 3, 8));
    assert!(!is_free("TH", 2018, 9, 20) && is_free("TH", 2019, 9, 20));
    for land in ["HB", "HH", "NI", "SH"] {
        assert!(!is_free(land, 2016, 10, 31) && is_free(land, 2018, 10, 31));
    }
    // nationwide, once only
    assert!(is_free("BY", 2017, 10, 31) && !is_free("BY", 2018, 10, 31));
    // Berlin, once only
    for (year, expected) in [(2019, false), (2020, true), (2024, false), (2025, true)] {
        assert_eq!(is_free("BE", year, 5, 8), expected, "{year}");
    }
    assert!(is_free("BE", 2028, 6, 17));
}

#[test]
fn national_lists() {
    let expected: [(&str, &[(u32, u32)]); 6] = [
        (
            "Belgium",
            &[
                (1, 1),
                (4, 6),
                (5, 1),
                (5, 14),
                (5, 25),
                (7, 21),
                (8, 15),
                (11, 1),
                (11, 11),
                (12, 25),
            ],
        ),
        (
            "Luxembourg",
            &[
                (1, 1),
                (4, 6),
                (5, 1),
                (5, 9),
                (5, 14),
                (5, 25),
                (6, 23),
                (8, 15),
                (11, 1),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Austria",
            &[
                (1, 1),
                (1, 6),
                (4, 6),
                (5, 1),
                (5, 14),
                (5, 25),
                (6, 4),
                (8, 15),
                (10, 26),
                (11, 1),
                (12, 8),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Italy",
            &[
                (1, 1),
                (1, 6),
                (4, 6),
                (4, 25),
                (5, 1),
                (6, 2),
                (8, 15),
                (10, 4),
                (11, 1),
                (12, 8),
                (12, 25),
                (12, 26),
            ],
        ),
        // the lists of Portugal and Poland name the Sundays of Easter (and
        // Pentecost in Poland)
        (
            "Portugal",
            &[
                (1, 1),
                (4, 3),
                (4, 5),
                (4, 25),
                (5, 1),
                (6, 4),
                (6, 10),
                (8, 15),
                (10, 5),
                (11, 1),
                (12, 1),
                (12, 8),
                (12, 25),
            ],
        ),
        (
            "Poland",
            &[
                (1, 1),
                (1, 6),
                (4, 5),
                (4, 6),
                (5, 1),
                (5, 3),
                (5, 24),
                (6, 4),
                (8, 15),
                (11, 1),
                (11, 11),
                (12, 24),
                (12, 25),
                (12, 26),
            ],
        ),
    ];
    for (country, days) in expected {
        assert_eq!(free(country, "", 2026), days, "{country}");
    }
}

#[test]
fn first_years() {
    for (country, first_year, day) in [
        ("Luxembourg", 2019, (5, 9)),
        ("Italy", 2026, (10, 4)),
        ("Poland", 2011, (1, 6)),
        ("Poland", 2025, (12, 24)),
    ] {
        assert!(!free(country, "", first_year - 1).contains(&day));
        assert!(free(country, "", first_year).contains(&day));
    }
}

#[test]
fn polish_carnival() {
    let cal = cal();
    for year in 2000..=2050 {
        let dates = cal.get_dates(year, "Poland", "", DateKey::Actual).unwrap();
        let find = |name: &str| -> NaiveDate {
            let events = dates.values().flat_map(|identified| &identified.events);
            events.into_iter().find(|e| e.name == name).unwrap().date
        };
        assert_eq!(find("Fat Thursday").weekday(), Weekday::Thu);
        assert_eq!(find("Shrove Tuesday").weekday(), Weekday::Tue);
        assert_eq!(
            find("Shrove Tuesday").succ_opt(),
            Some(find("Ash Wednesday"))
        );
    }
}

#[test]
fn second_batch() {
    let expected: [(&str, &[(u32, u32)]); 10] = [
        // 14 days set by the yearly decree
        (
            "Andorra",
            &[
                (1, 1),
                (1, 6),
                (2, 16),
                (3, 14),
                (4, 3),
                (4, 6),
                (5, 1),
                (5, 25),
                (8, 15),
                (9, 8),
                (11, 1),
                (12, 8),
                (12, 25),
                (12, 26),
            ],
        ),
        // 24 May, 6 September and 26 December fall on a weekend: their day
        // off is the next working day
        (
            "Bulgaria",
            &[
                (1, 1),
                (3, 3),
                (4, 10),
                (4, 11),
                (4, 12),
                (4, 13),
                (5, 1),
                (5, 6),
                (9, 22),
                (12, 24),
                (12, 25),
            ],
        ),
        (
            "Croatia",
            &[
                (1, 1),
                (1, 6),
                (4, 5),
                (4, 6),
                (5, 1),
                (5, 30),
                (6, 4),
                (6, 22),
                (8, 5),
                (8, 15),
                (11, 1),
                (11, 18),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Czechia",
            &[
                (1, 1),
                (4, 3),
                (4, 6),
                (5, 1),
                (5, 8),
                (7, 5),
                (7, 6),
                (9, 28),
                (10, 28),
                (11, 17),
                (12, 24),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Estonia",
            &[
                (1, 1),
                (2, 24),
                (4, 3),
                (4, 5),
                (5, 1),
                (5, 24),
                (6, 23),
                (6, 24),
                (8, 20),
                (12, 24),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Finland",
            &[
                (1, 1),
                (1, 6),
                (4, 3),
                (4, 5),
                (4, 6),
                (5, 1),
                (5, 14),
                (5, 24),
                (6, 20),
                (10, 31),
                (12, 6),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Latvia",
            &[
                (1, 1),
                (4, 3),
                (4, 5),
                (4, 6),
                (5, 1),
                (5, 4),
                (5, 10),
                (5, 24),
                (6, 23),
                (6, 24),
                (11, 18),
                (12, 24),
                (12, 25),
                (12, 26),
                (12, 31),
            ],
        ),
        (
            "Lithuania",
            &[
                (1, 1),
                (2, 16),
                (3, 11),
                (4, 5),
                (4, 6),
                (5, 1),
                (5, 3),
                (6, 7),
                (6, 24),
                (7, 6),
                (8, 15),
                (11, 1),
                (11, 2),
                (12, 24),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Slovakia",
            &[
                (1, 1),
                (1, 6),
                (4, 3),
                (4, 6),
                (5, 1),
                (7, 5),
                (8, 29),
                (11, 1),
                (12, 24),
                (12, 25),
                (12, 26),
            ],
        ),
        (
            "Sweden",
            &[
                (1, 1),
                (1, 6),
                (4, 3),
                (4, 5),
                (4, 6),
                (5, 1),
                (5, 14),
                (5, 24),
                (6, 6),
                (6, 20),
                (10, 31),
                (12, 25),
                (12, 26),
            ],
        ),
    ];
    for (country, days) in expected {
        assert_eq!(free(country, "", 2026), days, "{country}");
    }
}

/// `(year, month, day, free)`
type Changes = &'static [(i32, u32, u32, bool)];

/// Checks days off, whatever the festivity they come from.
fn check_changes(expected: &[(&str, Changes)]) {
    let cal = cal();
    for &(country, days) in expected {
        for &(y, m, d, free) in days {
            assert_eq!(
                cal.is_free(date(y, m, d), country, "").unwrap(),
                free,
                "{country} {y}-{m}-{d}"
            );
        }
    }
}

#[test]
fn second_batch_changes() {
    let expected: [(&str, Changes); 4] = [
        (
            "Croatia",
            &[
                (2019, 5, 30, false),
                (2019, 6, 25, true),
                (2019, 10, 8, true),
                (2019, 11, 18, false),
                (2020, 5, 30, true),
                (2020, 6, 25, false),
                (2020, 10, 8, false),
                (2020, 11, 18, true),
            ],
        ),
        (
            "Slovakia",
            &[
                (2023, 9, 1, true),
                (2024, 9, 1, false),
                (2024, 11, 17, true),
                (2025, 11, 17, false),
                (2027, 11, 17, false),
                (2025, 5, 8, true),
                (2026, 5, 8, false),
                (2027, 5, 8, true),
                (2025, 9, 15, true),
                (2026, 9, 15, false),
                (2027, 9, 15, true),
            ],
        ),
        (
            "Latvia",
            &[
                (2023, 5, 29, true),
                (2024, 5, 29, false),
                (2023, 7, 10, true),
                (2024, 7, 9, false),
            ],
        ),
        // days in lieu of a weekend, never on another holiday
        (
            "Bulgaria",
            &[
                (2021, 5, 4, true),
                (2022, 5, 4, false),
                (2027, 5, 4, true),
                (2021, 12, 27, true),
                (2021, 12, 28, true),
                (2021, 12, 29, false),
                (2022, 12, 27, true),
                (2022, 12, 28, true),
                (2022, 12, 29, false),
                (2023, 12, 27, true),
                (2023, 12, 28, false),
                (2026, 12, 28, true),
                (2026, 12, 29, false),
            ],
        ),
    ];
    check_changes(&expected);
}

/// Third batch: the days off of 2026, moved ones included.
#[test]
fn third_batch() {
    let expected: [(&str, &[(u32, u32)]); 10] = [
        (
            "Armenia",
            &[
                (1, 1),
                (1, 2),
                (1, 6),
                (1, 27),
                (1, 28),
                (3, 8),
                (4, 24),
                (5, 1),
                (5, 9),
                (5, 28),
                (7, 5),
                (9, 21),
                (12, 31),
            ],
        ),
        // 20 January is a day of mourning: it is not moved from a weekend. The two
        // days of Ramadan fall on Novruz, 28 May on the second day of Qurban
        (
            "Azerbaijan",
            &[
                (1, 1),
                (1, 2),
                (1, 20),
                (3, 9),
                (3, 20),
                (3, 23),
                (3, 24),
                (3, 25),
                (3, 26),
                (3, 27),
                (3, 30),
                (5, 11),
                (5, 27),
                (5, 28),
                (5, 29),
                (6, 15),
                (6, 26),
                (11, 9),
                (11, 10),
                (12, 31),
            ],
        ),
        // paid or not, the twelve days are holidays
        (
            "Costa_Rica",
            &[
                (1, 1),
                (4, 2),
                (4, 3),
                (4, 11),
                (5, 1),
                (7, 25),
                (8, 2),
                (8, 15),
                (8, 31),
                (9, 15),
                (12, 1),
                (12, 25),
            ],
        ),
        // 24 May falls on a Sunday
        (
            "Ecuador",
            &[
                (1, 1),
                (2, 16),
                (2, 17),
                (4, 3),
                (5, 1),
                (5, 25),
                (8, 10),
                (10, 9),
                (11, 2),
                (11, 3),
                (12, 25),
            ],
        ),
        // the 20 public holidays, ten of which bind private employers
        (
            "Macao_S_A_R",
            &[
                (1, 1),
                (2, 17),
                (2, 18),
                (2, 19),
                (4, 3),
                (4, 4),
                (4, 5),
                (5, 1),
                (5, 24),
                (6, 19),
                (9, 26),
                (10, 1),
                (10, 2),
                (10, 18),
                (11, 2),
                (12, 8),
                (12, 20),
                (12, 22),
                (12, 24),
                (12, 25),
            ],
        ),
        (
            "Malta",
            &[
                (1, 1),
                (2, 10),
                (3, 19),
                (3, 31),
                (4, 3),
                (5, 1),
                (6, 7),
                (6, 29),
                (8, 15),
                (9, 8),
                (9, 21),
                (12, 8),
                (12, 13),
                (12, 25),
            ],
        ),
        // 1 November falls on a Sunday
        (
            "Monaco",
            &[
                (1, 1),
                (1, 27),
                (4, 6),
                (5, 1),
                (5, 14),
                (5, 25),
                (6, 4),
                (8, 15),
                (11, 2),
                (11, 19),
                (12, 8),
                (12, 25),
            ],
        ),
        // 18 January was added two days too late to apply in 2026
        (
            "Nicaragua",
            &[
                (1, 1),
                (2, 2),
                (2, 21),
                (4, 2),
                (4, 3),
                (5, 1),
                (5, 30),
                (7, 19),
                (9, 14),
                (9, 15),
                (11, 8),
                (12, 8),
                (12, 25),
            ],
        ),
        (
            "Peru",
            &[
                (1, 1),
                (4, 2),
                (4, 3),
                (5, 1),
                (6, 7),
                (6, 29),
                (7, 23),
                (7, 28),
                (7, 29),
                (8, 6),
                (8, 30),
                (10, 8),
                (11, 1),
                (12, 8),
                (12, 9),
                (12, 25),
            ],
        ),
        (
            "Philippines",
            &[
                (1, 1),
                (2, 17),
                (3, 20),
                (4, 2),
                (4, 3),
                (4, 4),
                (4, 9),
                (5, 1),
                (5, 27),
                (6, 12),
                (8, 21),
                (8, 31),
                (11, 1),
                (11, 2),
                (11, 30),
                (12, 8),
                (12, 24),
                (12, 25),
                (12, 30),
                (12, 31),
            ],
        ),
    ];
    let cal = cal();
    for (country, days) in expected {
        let found: Vec<_> = date(2026, 1, 1)
            .iter_days()
            .take(365)
            .filter(|day| cal.is_free(*day, country, "").unwrap())
            .map(|day| (day.month(), day.day()))
            .collect();
        assert_eq!(found, days, "{country}");
    }
}

/// Ten of the public holidays of Macao bind private employers (labour law
/// 7/2008, article 44); the others are optional for them.
#[test]
fn macao_mandatory_holidays() {
    let cal = cal();
    let mandatory: Vec<_> = date(2026, 1, 1)
        .iter_days()
        .take(365)
        .filter(|day| cal.is_mandatory(*day, "Macao_S_A_R", "").unwrap())
        .map(|day| (day.month(), day.day()))
        .collect();
    let expected = [
        (1, 1),
        (2, 17),
        (2, 18),
        (2, 19),
        (4, 5),
        (5, 1),
        (9, 26),
        (10, 1),
        (10, 18),
        (12, 20),
    ];
    assert_eq!(mandatory, expected);
}

#[test]
fn third_batch_changes() {
    let expected: [(&str, Changes); 8] = [
        // days before Christmas, working days since the law of November 2021
        (
            "Armenia",
            &[
                (2021, 1, 3, true),
                (2021, 1, 4, true),
                (2021, 1, 5, true),
                (2021, 1, 7, true),
                (2022, 1, 3, false),
                (2022, 1, 4, false),
                (2022, 1, 5, false),
                (2022, 1, 7, false),
                (2025, 1, 27, false),
                (2026, 1, 27, true),
            ],
        ),
        // weekend days given back after the holiday, from the yearly calendars
        // of the ministry
        (
            "Azerbaijan",
            &[
                (2020, 3, 25, true),
                (2020, 3, 26, true),
                (2021, 1, 4, true),
                (2021, 3, 25, true),
                (2021, 3, 26, true),
                (2021, 6, 28, true),
                (2022, 1, 3, true),
                (2022, 1, 4, true),
                (2022, 3, 25, true),
                (2022, 3, 26, false),
                (2022, 5, 30, true),
                (2023, 1, 3, true),
                (2023, 1, 4, true),
                (2023, 3, 27, false),
                (2024, 1, 3, true),
                (2024, 1, 22, false),
                (2024, 3, 25, true),
                (2024, 3, 26, true),
                (2024, 6, 18, true),
                (2024, 6, 19, true),
                (2024, 11, 11, true),
                (2025, 3, 10, true),
                (2025, 3, 25, true),
                (2025, 3, 26, true),
                (2025, 3, 27, false),
                (2025, 6, 16, true),
                (2025, 11, 10, true),
                (2025, 11, 11, true),
                (2027, 1, 4, true),
                (2027, 3, 25, true),
                (2027, 3, 26, true),
                (2027, 5, 10, true),
                (2027, 6, 28, true),
                (2020, 11, 8, false),
                (2021, 11, 8, true),
            ],
        ),
        // days off moved by law 9875 from 2020 to 2024
        (
            "Costa_Rica",
            &[
                (2019, 10, 12, true),
                (2020, 10, 12, false),
                (2019, 12, 1, false),
                (2020, 7, 27, true),
                (2020, 8, 17, true),
                (2020, 9, 14, true),
                (2020, 11, 30, true),
                (2021, 5, 3, true),
                (2021, 7, 26, true),
                (2021, 9, 13, true),
                (2021, 11, 29, true),
                (2021, 8, 31, false),
                (2022, 9, 4, true),
                (2022, 9, 19, true),
                (2022, 12, 5, true),
                (2023, 4, 10, true),
                (2023, 7, 24, true),
                (2023, 8, 14, true),
                (2023, 9, 3, true),
                (2023, 12, 1, true),
                (2024, 4, 15, true),
                (2024, 7, 25, true),
                (2024, 8, 15, true),
                (2024, 8, 31, true),
                (2025, 4, 11, true),
                (2025, 12, 1, true),
            ],
        ),
        // one case of each transfer rule of the law of December 2016
        (
            "Ecuador",
            &[
                (2021, 5, 24, true),
                (2021, 8, 9, true),
                (2021, 8, 10, false),
                (2021, 12, 24, true),
                (2021, 12, 31, true),
                (2022, 8, 12, true),
                (2023, 1, 2, true),
                (2024, 5, 3, true),
                (2021, 11, 1, true),
                (2021, 11, 2, true),
                (2021, 11, 3, false),
                (2022, 11, 3, true),
                (2022, 11, 2, false),
                (2022, 11, 4, true),
                (2023, 11, 2, true),
                (2023, 11, 3, true),
                (2024, 11, 1, true),
                (2024, 11, 4, true),
                (2025, 11, 3, true),
                (2025, 11, 4, true),
                (2025, 11, 2, false),
                (2028, 11, 2, true),
                (2029, 11, 1, true),
                (2029, 11, 2, true),
                (2029, 11, 3, false),
            ],
        ),
        // a Sunday moves to the Monday, for the fixed dates only
        (
            "Monaco",
            &[
                (2027, 8, 16, true),
                (2022, 5, 2, true),
                (2022, 12, 26, true),
                (2023, 1, 2, true),
                (2023, 11, 20, true),
                (2024, 12, 9, true),
                (2022, 11, 1, true),
                (2028, 1, 28, false),
            ],
        ),
        (
            "Nicaragua",
            &[
                (2021, 5, 30, false),
                (2022, 5, 30, true),
                (2025, 2, 2, false),
                (2026, 1, 18, false),
                (2027, 1, 18, true),
            ],
        ),
        (
            "Peru",
            &[
                (2021, 8, 6, false),
                (2022, 8, 6, true),
                (2021, 12, 9, false),
                (2022, 12, 9, true),
                (2022, 7, 23, false),
                (2023, 7, 23, true),
                (2023, 6, 7, false),
                (2024, 6, 7, true),
            ],
        ),
        // the special days change with the yearly proclamation
        (
            "Philippines",
            &[
                (2020, 1, 25, true),
                (2023, 1, 22, false),
                (2024, 2, 10, true),
                (2027, 2, 6, true),
                (2022, 2, 25, true),
                (2023, 2, 24, true),
                (2024, 2, 25, false),
                (2026, 2, 25, false),
                (2023, 4, 10, true),
                (2023, 11, 27, true),
                (2023, 11, 30, false),
                (2024, 8, 23, true),
                (2024, 8, 21, false),
                (2025, 8, 21, true),
                (2020, 11, 2, true),
                (2021, 11, 2, false),
                (2022, 11, 2, false),
                (2023, 11, 2, true),
                (2024, 11, 2, true),
                (2025, 11, 2, false),
                (2027, 11, 2, true),
                (2022, 10, 31, true),
                (2024, 10, 31, false),
                (2025, 10, 31, true),
                (2020, 12, 24, true),
                (2022, 12, 24, false),
                (2023, 12, 24, false),
                (2024, 12, 24, true),
                (2020, 12, 31, true),
                (2021, 12, 31, false),
                (2022, 12, 31, false),
                (2023, 12, 31, true),
                (2023, 1, 2, true),
                (2022, 12, 26, true),
                (2023, 12, 26, true),
                (2024, 12, 26, false),
            ],
        ),
    ];
    check_changes(&expected);
}

/// Countries whose legal holidays were compared with their official list.
const REVIEWED: [&str; 28] = [
    "Andorra",
    "Armenia",
    "Austria",
    "Azerbaijan",
    "Belgium",
    "Bulgaria",
    "Costa_Rica",
    "Croatia",
    "Czechia",
    "Ecuador",
    "Estonia",
    "Finland",
    "France",
    "Germany",
    "Italy",
    "Latvia",
    "Lithuania",
    "Luxembourg",
    "Macao_S_A_R",
    "Malta",
    "Monaco",
    "Nicaragua",
    "Peru",
    "Philippines",
    "Poland",
    "Portugal",
    "Slovakia",
    "Sweden",
];

#[test]
fn reviewed_countries_name_their_source() {
    let configurations = calendarium::load_bundled(false).unwrap();
    for country in REVIEWED {
        let found = configurations.iter().find(|c| c.country == country);
        let url = found.unwrap().url.as_deref().unwrap_or_default();
        assert!(url.starts_with("https://"), "{country}: {url:?}");
    }
}
