mod common;

use std::collections::BTreeSet;

use calendarium::chrono::{Datelike, NaiveDate};
use calendarium::{
    Calendar, Calendarium, CountryConfiguration, DateKey, DateMap, Error, Period, Region,
};
use common::date;

use DateKey::{Actual, Observed};

fn cal() -> Calendarium {
    Calendarium::bundled().unwrap()
}

fn days(dates: &DateMap) -> BTreeSet<NaiveDate> {
    dates.keys().copied().collect()
}

fn has(dates: &DateMap, d: NaiveDate, name: &str) -> bool {
    dates
        .get(&d)
        .is_some_and(|i| i.events.iter().any(|e| e.name == name))
}

#[test]
fn france_matches_original_readme() {
    // values published in the original project's README, but Good Friday: it
    // is a holiday in Alsace-Moselle only
    let cal = cal();
    let dates = cal.get_dates(2020, "France", "", Actual).unwrap();
    let expected = [
        (1, 1, "New Year's Day"),
        (4, 12, "Easter Sunday"),
        (4, 13, "Easter Monday"),
        (5, 1, "Labor Day"),
        (5, 8, "Victory Day"),
        (5, 21, "Ascension"),
        (5, 31, "Pentecost"),
        (6, 1, "Pentecost Monday"),
        (7, 14, "Bastille Day"),
        (8, 15, "Assumption"),
        (11, 1, "All Saints' Day"),
        (11, 11, "Armistice Day 1918"),
        (12, 25, "Christmas Day"),
    ];
    assert_eq!(dates.len(), expected.len());
    for (month, day, name) in expected {
        assert!(has(&dates, date(2020, month, day), name), "{name}");
    }

    let dates = cal.get_dates(2021, "France", "", Actual).unwrap();
    for (month, day, name) in [
        (1, 1, "New Year's Day"),
        (4, 4, "Easter Sunday"),
        (4, 5, "Easter Monday"),
        (5, 8, "Victory Day"),
        (5, 13, "Ascension"),
        (5, 23, "Pentecost"),
        (5, 24, "Pentecost Monday"),
        (7, 14, "Bastille Day"),
    ] {
        assert!(has(&dates, date(2021, month, day), name), "{name}");
    }
}

#[test]
fn event_fields() {
    let dates = cal().get_dates(2021, "France", "", Actual).unwrap();
    let event = &dates[&date(2021, 7, 14)].events[0];
    assert_eq!(event.name, "Bastille Day");
    assert!(event.free);
    assert_eq!(event.culture.as_deref(), Some("fr-FR"));
    assert_eq!(event.country, "France");
    assert_eq!(event.region, "");
    assert_eq!(event.calendar, Calendar::Gregorian);
    assert_eq!(event.observed, event.date);
    assert!(!event.is_shifted());
}

#[test]
fn translations() {
    let dates = cal().get_dates(2021, "France", "67", Actual).unwrap();
    let event = dates[&date(2021, 12, 26)]
        .events
        .iter()
        .find(|e| e.name == "Christmas 2nd Day")
        .unwrap();
    assert_eq!(event.translation("french"), Some("Saint-Étienne"));
    assert_eq!(
        event.translation("german"),
        Some("Zweiter Weihnachtsfeiertag")
    );
    assert_eq!(event.translation("latin"), None);
}

#[test]
fn regions() {
    let cal = cal();
    let national = days(&cal.get_dates(2021, "France", "", Actual).unwrap());
    let r67 = cal.get_dates(2021, "France", "67", Actual).unwrap();
    // region rules include the country-level ones
    assert!(national.is_subset(&days(&r67)));
    let extra: Vec<_> = days(&r67).difference(&national).copied().collect();
    assert_eq!(extra, [date(2021, 4, 2), date(2021, 12, 26)]);
    // region 68 has no own periods but copies region 67 through `From`
    let r68 = cal.get_dates(2021, "France", "68", Actual).unwrap();
    assert_eq!(days(&r67), days(&r68));

    let merged = cal.get_all_dates(2021, "France", Actual).unwrap();
    assert!(days(&r67).is_subset(&days(&merged)));
    assert!(merged.contains_key(&date(2021, 5, 22))); // region 972
    let regions: Vec<_> = merged[&date(2021, 12, 26)]
        .events
        .iter()
        .map(|e| e.region.as_str())
        .collect();
    assert_eq!(regions, ["57", "67", "68"]);
}

#[test]
fn get_date() {
    let cal = cal();
    let get = |d, region| cal.get_date(d, "France", region, Actual).unwrap();
    assert_eq!(get(date(2021, 12, 26), None).unwrap().events.len(), 3);
    assert!(get(date(2021, 12, 26), Some("")).is_none());
    assert!(get(date(2021, 3, 2), None).is_none());
}

#[test]
fn is_free() {
    let cal = cal();
    let free = |month, day, region| {
        cal.is_free(date(2021, month, day), "France", region)
            .unwrap()
    };
    assert!(free(7, 14, ""));
    assert!(!free(7, 15, ""));
    assert!(!free(12, 26, ""));
    assert!(free(12, 26, "67"));
}

#[test]
fn next_dates_across_years() {
    let window = cal()
        .get_next_dates(date(2020, 12, 1), "France", 60, &[])
        .unwrap();
    assert_eq!(
        days(&window).into_iter().collect::<Vec<_>>(),
        [date(2020, 12, 25), date(2021, 1, 1)]
    );
    let window = cal()
        .get_next_dates(date(2020, 12, 1), "France", 60, &["67", "68"])
        .unwrap();
    assert_eq!(window[&date(2020, 12, 26)].events.len(), 2);
}

#[test]
fn islamic_dates_within_gregorian_year() {
    // Hijri rules must cover the whole Gregorian year (two hijri years)
    let dates = cal().get_dates(2021, "Saudi_Arabia", "", Actual).unwrap();
    assert!(dates.contains_key(&date(2021, 5, 13))); // Eid al-Fitr (1 Shawwal 1442)
    assert!(dates.contains_key(&date(2021, 7, 20))); // Eid al-Adha (10 Dhu al-Hijjah 1442)
    assert!(dates.contains_key(&date(2021, 9, 23))); // National Day (Gregorian period)
    assert!(dates.keys().all(|d| d.year() == 2021));
}

#[test]
fn unknown_country_region_and_year() {
    let cal = cal();
    assert!(matches!(
        cal.get_dates(2021, "Atlantis", "", Actual),
        Err(Error::UnknownCountry { .. })
    ));
    assert!(matches!(
        cal.get_dates(2021, "France", "99", Actual),
        Err(Error::UnknownRegion { .. })
    ));
    for year in [i32::MIN, 0, 10_000, i32::MAX] {
        for key in [Actual, Observed] {
            assert!(matches!(
                cal.get_dates(year, "France", "", key),
                Err(Error::YearOutOfRange(_))
            ));
        }
    }
}

fn period(name: &str, rule_date: &str) -> Period {
    Period {
        name: name.to_owned(),
        rule_date: rule_date.to_owned(),
        free: true,
        ..Period::default()
    }
}

fn country(periods: Vec<Period>) -> CountryConfiguration {
    CountryConfiguration {
        country: "Testland".to_owned(),
        periods,
        ..CountryConfiguration::default()
    }
}

fn testland() -> Calendarium {
    let to_monday = |name, rule| Period {
        rule_observed: Some("? (SATURDAY | SUNDAY) : >> MONDAY".to_owned()),
        ..period(name, rule)
    };
    Calendarium::new([country(vec![
        to_monday("National Day", "7-4"),
        to_monday("Year End", "12-31"),
    ])])
    .unwrap()
}

#[test]
fn free_follows_observed_date() {
    let cal = testland();
    let (sunday, monday) = (date(2021, 7, 4), date(2021, 7, 5));

    let by_date = cal.get_dates(2021, "Testland", "", Actual).unwrap();
    let event = &by_date[&sunday].events[0];
    assert_eq!(event.observed, monday);
    assert!(event.is_shifted());
    // the festivity grants a day off, but not on its actual date
    assert!(event.free && !event.is_free_on(sunday) && event.is_free_on(monday));
    assert!(!by_date[&sunday].free());

    let by_observed = cal.get_dates(2021, "Testland", "", Observed).unwrap();
    assert!(by_observed[&monday].free());
    assert!(!by_observed.contains_key(&sunday));

    assert!(!cal.is_free(sunday, "Testland", "").unwrap());
    assert!(cal.is_free(monday, "Testland", "").unwrap());

    // 4 July 2022 is a Monday: nothing shifts, both views agree
    let d = date(2022, 7, 4);
    assert!(cal.is_free(d, "Testland", "").unwrap());
    assert!(cal.get_dates(2022, "Testland", "", Actual).unwrap()[&d].free());
}

#[test]
fn observed_shift_across_year_boundary() {
    let cal = testland();
    // 31 December 2022 is a Saturday -> observed Monday 2 January 2023
    let (actual, observed) = (date(2022, 12, 31), date(2023, 1, 2));
    assert!(!cal.is_free(actual, "Testland", "").unwrap());
    assert!(cal.is_free(observed, "Testland", "").unwrap());

    let dates = cal.get_dates(2023, "Testland", "", Observed).unwrap();
    assert_eq!(dates[&observed].events[0].date, actual);
    let dates = cal.get_dates(2022, "Testland", "", Observed).unwrap();
    assert!(!dates.contains_key(&actual));

    let identified = cal.get_date(observed, "Testland", None, Observed).unwrap();
    assert!(identified.unwrap().free());
}

#[test]
fn year_bounds_are_inclusive() {
    let cal = Calendarium::new([country(vec![Period {
        year_start: Some(2014),
        year_end: Some(2020),
        ..period("Recent Day", "3-1")
    }])])
    .unwrap();
    for (year, exists) in [(2013, false), (2014, true), (2020, true), (2021, false)] {
        let dates = cal.get_dates(year, "Testland", "", Actual).unwrap();
        assert_eq!(dates.contains_key(&date(year, 3, 1)), exists, "{year}");
    }
}

#[test]
fn shared_defaults() {
    let shared = CountryConfiguration {
        country: "Common".to_owned(),
        culture: Some("en".to_owned()),
        is_default: true,
        ..country(vec![period("New Year", "1-1")])
    };
    let user = CountryConfiguration {
        defaults: Some("Common, ".to_owned()),
        ..country(vec![period("National Day", "7-4")])
    };
    let cal = Calendarium::new([user.clone(), shared]).unwrap();
    assert_eq!(cal.countries(), ["Testland"]);
    let dates = cal.get_dates(2024, "Testland", "", Actual).unwrap();
    let event = &dates[&date(2024, 1, 1)].events[0];
    assert_eq!(event.tags, ["Common"]);
    assert_eq!(event.culture.as_deref(), Some("en"));
    assert!(dates[&date(2024, 7, 4)].events[0].tags.is_empty());

    assert!(matches!(
        Calendarium::new([user]),
        Err(Error::UnknownDefault { .. })
    ));
}

#[test]
fn invalid_configuration_leaves_the_engine_unchanged() {
    let mut cal = testland();
    let broken = CountryConfiguration {
        regions: vec![Region {
            key: "A".to_owned(),
            from_region: Some("B".to_owned()),
            ..Region::default()
        }],
        ..country(Vec::new())
    };
    assert!(matches!(
        cal.add_configuration(broken),
        Err(Error::UnknownRegionSource { .. })
    ));
    assert!(cal.is_free(date(2022, 7, 4), "Testland", "").unwrap());
}

#[test]
fn replacing_a_configuration_drops_its_cache() {
    let mut cal = testland();
    assert!(cal.is_free(date(2022, 7, 4), "Testland", "").unwrap());
    cal.add_configuration(country(vec![period("Other Day", "8-1")]))
        .unwrap();
    assert!(!cal.is_free(date(2022, 7, 4), "Testland", "").unwrap());
    assert!(cal.is_free(date(2022, 8, 1), "Testland", "").unwrap());
}
