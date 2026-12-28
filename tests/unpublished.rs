//! Festivities whose official date is not published yet.

use calendarium::{gazetted_coverage, parse_configuration, Calendarium, DateKey, Error};

fn missing(cal: &Calendarium, year: i32, country: &str, region: Option<&str>) -> Vec<String> {
    let periods = cal.get_unpublished(year, country, region).unwrap();
    periods.into_iter().map(|period| period.name).collect()
}

#[test]
fn bundled_countries() {
    let cal = Calendarium::bundled().unwrap();
    assert_eq!(missing(&cal, 2028, "Singapore", Some("")), ["Deepavali"]);
    assert_eq!(missing(&cal, 2031, "New_Zealand", Some("")), ["Matariki"]);
    // including the day after Asarnha Bucha
    let thai = [
        "Makha Bucha",
        "Visakha Bucha",
        "Asarnha Bucha",
        "Khao Phansa",
    ];
    assert_eq!(missing(&cal, 2028, "Thailand", None), thai);

    assert!(missing(&cal, 2027, "Singapore", None).is_empty());
    assert!(missing(&cal, 2030, "New_Zealand", None).is_empty());
    assert!(missing(&cal, 2050, "France", None).is_empty());
    // abolished in 2024
    assert!(missing(&cal, 2028, "Denmark", None).is_empty());
}

#[test]
fn the_other_festivities_are_still_computed() {
    let cal = Calendarium::bundled().unwrap();
    let names = |year| -> Vec<String> {
        let dates = cal
            .get_dates(year, "Singapore", "", DateKey::Actual)
            .unwrap();
        let events = dates.into_values().flat_map(|identified| identified.events);
        events.map(|event| event.name.clone()).collect()
    };
    assert!(names(2027).contains(&"Deepavali".to_owned()));
    let later = names(2028);
    assert!(later.contains(&"National Day".to_owned()));
    assert!(!later.contains(&"Deepavali".to_owned()));
}

#[test]
fn every_gazetted_festivity_is_reported() {
    let cal = Calendarium::bundled().unwrap();
    let last = gazetted_coverage().values().map(|c| c.1).max().unwrap();
    let mut countries = cal.countries();
    countries.retain(|country| !missing(&cal, last + 1, country, None).is_empty());
    assert_eq!(
        countries,
        [
            "Malaysia",
            "New_Zealand",
            "Singapore",
            "Thailand",
            "Trinidad_and_Tobago"
        ]
    );
}

#[test]
fn abolished_or_future_festivities_and_regions() {
    let last = gazetted_coverage()["DEEPAVALI"].1;
    let json = format!(
        r#"{{ "Country": "X", "Periods": [
            {{ "Name": "abolished", "RuleDate": "[DEEPAVALI]", "YearEnd": {} }},
            {{ "Name": "future", "RuleDate": "[DEEPAVALI]", "YearStart": {} }},
            {{ "Name": "unbounded", "RuleDate": "([DEEPAVALI] - 1) << MONDAY" }}
        ], "Regions": [
            {{ "Key": "A", "Periods": [
                {{ "Name": "regional", "RuleDate": "[DEEPAVALI]", "YearEnd": {last} }} ] }},
            {{ "Key": "B", "Periods": [], "From": "A" }}
        ] }}"#,
        last - 1,
        last + 2,
    );
    let cal = Calendarium::new([parse_configuration(&json, None).unwrap()]).unwrap();
    assert_eq!(missing(&cal, last + 1, "X", Some("")), ["unbounded"]);
    assert_eq!(
        missing(&cal, last + 2, "X", Some("")),
        ["future", "unbounded"]
    );
    assert_eq!(
        missing(&cal, last + 1, "X", Some("B")),
        ["regional", "unbounded"]
    );
    // listed once, whatever the number of regions
    assert_eq!(
        missing(&cal, last + 1, "X", None),
        ["unbounded", "regional"]
    );
}

#[test]
fn same_errors_as_the_dates() {
    let cal = Calendarium::bundled().unwrap();
    for region in [None, Some("")] {
        let error = cal.get_unpublished(2028, "Atlantis", region).unwrap_err();
        assert!(matches!(error, Error::UnknownCountry { .. }));
    }
    let error = cal.get_unpublished(2028, "France", Some("99")).unwrap_err();
    assert!(matches!(error, Error::UnknownRegion { .. }));
    assert!(cal.get_unpublished(0, "France", None).is_err());
}
