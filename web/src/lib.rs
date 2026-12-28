//! Functions called by the static page of `site/`, compiled to WebAssembly.
//!
//! They exchange JSON strings; an error is thrown on the JavaScript side as a
//! string.

use std::sync::LazyLock;

use calendarium::chrono::{Datelike, NaiveDate};
use calendarium::{Calendarium, CountryConfiguration, DateKey, EventDate, IdentifiedDate, Period};
use serde_json::{json, Value};
use wasm_bindgen::prelude::wasm_bindgen;

type Result<T> = std::result::Result<T, String>;

static ENGINE: LazyLock<Calendarium> =
    LazyLock::new(|| Calendarium::bundled().expect("the embedded referential is tested"));

/// `[{country, culture, regions: [key]}]`
#[wasm_bindgen]
pub fn countries() -> String {
    let countries: Vec<Value> = ENGINE
        .countries()
        .into_iter()
        .map(|country| {
            json!({
                "country": country,
                "culture": ENGINE.configuration(country).and_then(|c| c.culture.as_deref()),
                "regions": ENGINE.regions(country),
            })
        })
        .collect();
    Value::from(countries).to_string()
}

/// Festivities of a year: `{events: [event], free: [date], optional: [date],
/// unpublished: [name]}`, where `free` lists the non-working days, `optional`
/// those of them that employers may choose not to give and `unpublished` the
/// festivities whose date is not known yet.
#[wasm_bindgen]
pub fn year(country: &str, region: &str, year: i32) -> Result<String> {
    let dates = |key| {
        ENGINE
            .get_dates(year, country, region, key)
            .map_err(|e| e.to_string())
    };
    let events: Vec<Value> = dates(DateKey::Actual)?
        .values()
        .flat_map(|identified| &identified.events)
        .map(|event| event_json(event))
        .collect();
    let observed = dates(DateKey::Observed)?;
    let free: Vec<&IdentifiedDate> = observed.values().filter(|i| i.free()).collect();
    let optional: Vec<String> = (free.iter().filter(|i| !i.mandatory()))
        .map(|i| i.date.to_string())
        .collect();
    let free: Vec<String> = free.iter().map(|i| i.date.to_string()).collect();
    let unpublished = unpublished(country, region, year)?;
    Ok(json!({
        "events": events,
        "free": free,
        "optional": optional,
        "unpublished": unpublished,
    })
    .to_string())
}

/// Festivities of an ISO date: `{free: bool, optional: bool, events: [event],
/// unpublished: [name]}`, including those observed that day but falling on another one;
/// `unpublished` is the one of the year.
#[wasm_bindgen]
pub fn day(country: &str, region: &str, date: &str) -> Result<String> {
    let date: NaiveDate = date.parse().map_err(|_| format!("invalid date '{date}'"))?;
    let get = |key| {
        ENGINE
            .get_date(date, country, Some(region), key)
            .map_err(|e| e.to_string())
    };
    let actual = get(DateKey::Actual)?;
    let observed = get(DateKey::Observed)?;
    let events_of = |identified: &Option<IdentifiedDate>| {
        identified
            .as_ref()
            .map(|i| i.events.clone())
            .unwrap_or_default()
    };
    let events: Vec<Value> = events_of(&actual)
        .iter()
        .chain(events_of(&observed).iter().filter(|e| e.is_shifted()))
        .map(|event| event_json(event))
        .collect();
    let free = observed.as_ref().is_some_and(IdentifiedDate::free);
    let optional = free && !observed.is_some_and(|identified| identified.mandatory());
    let unpublished = unpublished(country, region, date.year())?;
    Ok(json!({
        "free": free,
        "optional": optional,
        "events": events,
        "unpublished": unpublished,
    })
    .to_string())
}

fn unpublished(country: &str, region: &str, year: i32) -> Result<Vec<String>> {
    let periods = ENGINE
        .get_unpublished(year, country, Some(region))
        .map_err(|e| e.to_string())?;
    Ok(periods.into_iter().map(|period| period.name).collect())
}

/// ISO dates produced in a Gregorian year by a rule written in `calendar`.
#[wasm_bindgen]
pub fn rule(rule: &str, calendar: &str, year: i32) -> Result<String> {
    let configuration = CountryConfiguration {
        country: "rule".to_owned(),
        calendar: Some(calendar.to_owned()),
        periods: vec![Period {
            rule_date: rule.to_owned(),
            ..Period::default()
        }],
        ..CountryConfiguration::default()
    };
    let dates = Calendarium::new([configuration])
        .and_then(|cal| cal.get_dates(year, "rule", "", DateKey::Actual))
        .map_err(|e| e.to_string())?;
    let dates: Vec<String> = dates.keys().map(ToString::to_string).collect();
    Ok(json!(dates).to_string())
}

fn event_json(event: &EventDate) -> Value {
    json!({
        "name": event.name,
        "french": event.translation("French"),
        "date": event.date.to_string(),
        "observed": event.observed.to_string(),
        "free": event.free,
        "optional": event.optional,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: Result<String>) -> Value {
        serde_json::from_str(&json.unwrap()).unwrap()
    }

    #[test]
    fn lists_countries() {
        let countries = parse(Ok(countries()));
        let france = (countries.as_array().unwrap().iter())
            .find(|c| c["country"] == "France")
            .unwrap();
        assert_eq!(france["culture"], "fr-FR");
        assert_eq!(
            france["regions"],
            json!(["57", "67", "68", "971", "972", "973", "974", "976", "977", "978"])
        );
    }

    #[test]
    fn computes_a_year() {
        let national = parse(year("France", "", 2026));
        let regional = parse(year("France", "67", 2026));
        assert_eq!(national["events"].as_array().unwrap().len(), 13);
        assert_eq!(regional["events"].as_array().unwrap().len(), 15);
        assert!(year("France", "99", 2026).is_err());
    }

    #[test]
    fn follows_the_observed_day() {
        // Christmas 2027 is a Saturday, observed on Monday in the UK
        let actual = parse(day("United_Kingdom", "", "2027-12-25"));
        assert_eq!(actual["free"], false);
        let observed = parse(day("United_Kingdom", "", "2027-12-27"));
        assert_eq!(observed["free"], true);
        assert_eq!(observed["events"][0]["date"], "2027-12-25");
        let free = parse(year("United_Kingdom", "", 2027))["free"].clone();
        assert!(free.as_array().unwrap().contains(&json!("2027-12-27")));
        assert!(day("France", "", "2027-02-30").is_err());
    }

    #[test]
    fn tells_the_optional_days() {
        let macao = parse(year("Macao_S_A_R", "", 2026));
        assert_eq!(macao["free"].as_array().unwrap().len(), 20);
        assert_eq!(macao["optional"].as_array().unwrap().len(), 10);
        let christmas = parse(day("Macao_S_A_R", "", "2026-12-25"));
        assert_eq!(christmas["free"], true);
        assert_eq!(christmas["optional"], true);
        let new_year = parse(day("Macao_S_A_R", "", "2026-01-01"));
        assert_eq!(new_year["optional"], false);
        // only the 1st of May is mandatory, but in Alsace and Moselle
        let france = |region| parse(year("France", region, 2026));
        let counts =
            |region| ["free", "optional"].map(|k| france(region)[k].as_array().unwrap().len());
        assert_eq!(counts(""), [11, 10]);
        assert_eq!(counts("67"), [13, 0]);
    }

    #[test]
    fn tells_the_missing_dates() {
        let missing = |year_| parse(year("Singapore", "", year_))["unpublished"].clone();
        assert_eq!(missing(2027), json!([]));
        assert_eq!(missing(2028), json!(["Deepavali"]));
        let day = parse(day("Singapore", "", "2028-10-17"));
        assert_eq!(day["unpublished"], json!(["Deepavali"]));
    }

    #[test]
    fn evaluates_a_rule() {
        let easter_monday = parse(rule("[EASTER] + 1", "Gregorian", 2026));
        assert_eq!(easter_monday, json!(["2026-04-06"]));
        let new_year = parse(rule("1-1", "Chinese", 2026));
        assert_eq!(new_year, json!(["2026-02-17"]));
        assert!(rule("[NOPE]", "Gregorian", 2026).is_err());
    }
}
