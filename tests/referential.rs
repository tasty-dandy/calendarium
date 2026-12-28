//! Validation of every country configuration file, in layers:
//!
//! 1. **structure** -- metadata invariants (strict for the verified tier);
//! 2. **compilation** -- every rule parses, calendars resolve, region
//!    references exist;
//! 3. **evaluation** -- the file evaluates over `YEARS` without error and
//!    respects the engine invariants.
//!
//! Business correctness -- are these the *right* holidays? -- cannot be
//! asserted by code alone: it is covered by the golden snapshots.

mod common;

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use calendarium::chrono::Datelike;
use calendarium::{
    gazetted_coverage, load_bundled, load_directory, Calendarium, CountryConfiguration, DateKey,
    EventDate, Period,
};
use common::data_directory;

const YEARS: std::ops::RangeInclusive<i32> = 2000..=2030;

/// Every file of both tiers.
fn all() -> Vec<CountryConfiguration> {
    let mut configurations = checked();
    configurations.extend(load_directory(data_directory().join("not_checked"), false).unwrap());
    configurations
}

fn checked() -> Vec<CountryConfiguration> {
    load_directory(data_directory(), false).unwrap()
}

fn periods(configuration: &CountryConfiguration) -> impl Iterator<Item = &Period> {
    let regional = configuration.regions.iter().flat_map(|r| &r.periods);
    configuration.periods.iter().chain(regional)
}

/// Events of every rule set of a country, per year.
fn events_by_year(configuration: &CountryConfiguration) -> BTreeMap<i32, Vec<Arc<EventDate>>> {
    let country = &configuration.country;
    // compiles every rule and resolves calendars and regions
    let cal = Calendarium::new([configuration.clone()])
        .unwrap_or_else(|error| panic!("{country}: {error}"));
    YEARS
        .map(|year| {
            let dates = cal
                .get_all_dates(year, country, DateKey::Actual)
                .unwrap_or_else(|error| panic!("{country} {year}: {error}"));
            let events = dates.into_values().flat_map(|i| i.events).collect();
            (year, events)
        })
        .collect()
}

#[test]
fn embedded_data_is_the_directory() {
    let names = |configurations: Vec<CountryConfiguration>| -> Vec<String> {
        configurations.into_iter().map(|c| c.country).collect()
    };
    let embedded = names(load_bundled(false).unwrap());
    assert_eq!(embedded, names(checked()));
    assert!(embedded.len() > 100);
    assert_eq!(
        names(load_bundled(true).unwrap())
            .into_iter()
            .collect::<HashSet<_>>(),
        names(all()).into_iter().collect::<HashSet<_>>()
    );
}

#[test]
fn france_file() {
    let france = checked().into_iter().find(|c| c.country == "France");
    let france = france.unwrap();
    assert_eq!(france.culture.as_deref(), Some("fr-FR"));
    assert_eq!(france.periods.len(), 13);
    let keys: Vec<&str> = france.regions.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        ["57", "67", "68", "971", "972", "973", "974", "976", "977", "978"]
    );
    assert_eq!(france.regions[2].from_region.as_deref(), Some("67"));
}

#[test]
fn file_names_and_periods() {
    for configuration in all() {
        let country = &configuration.country;
        let file = configuration.source_file.as_deref().unwrap();
        let name = Path::new(file).file_name().unwrap().to_str().unwrap();
        assert_eq!(name, format!("date_{country}.json"));
        assert!(!configuration.periods.is_empty(), "{country}: no period");
    }
}

#[test]
fn checked_metadata_is_strict() {
    for configuration in checked() {
        let country = &configuration.country;
        assert!(configuration.culture.is_some(), "{country}: no Culture");
        for period in &configuration.periods {
            let name = &period.name;
            assert!(!name.trim().is_empty(), "{country}: period without a name");
            assert!(!period.rule_date.trim().is_empty(), "{country}/{name}");
            assert!(
                period.translations.iter().all(|t| !t.name.is_empty()),
                "{country}/{name}: translation without a name"
            );
            assert!(
                period.free || !period.optional,
                "{country}/{name}: optional but not free"
            );
            if let (Some(start), Some(end)) = (period.year_start, period.year_end) {
                assert!(start <= end, "{country}/{name}: {start} > {end}");
            }
        }
    }
}

/// A `[FUNCTION]` rule receives the calendar year, and the named functions
/// are defined for Gregorian years: the period's calendar must be year-stable.
/// Catches copy-paste mistakes such as a Gregorian country declared `UmAlQura`.
#[test]
fn function_rules_run_on_a_year_stable_calendar() {
    for configuration in all() {
        for period in periods(&configuration).filter(|p| p.rule_date.contains('[')) {
            let calendar = configuration.period_calendar(period).unwrap();
            assert!(
                calendar.is_year_stable(),
                "{}/{}: rule '{}' runs on the {calendar} calendar",
                configuration.country,
                period.name,
                period.rule_date
            );
        }
    }
}

/// A period computed from a gazetted table must be year-bounded to exactly
/// what the table covers: extending a table without raising the YearEnd bounds
/// would silently stop producing the holiday.
#[test]
fn gazetted_period_bounds_match_the_tables() {
    let coverage = gazetted_coverage();
    let mut found = 0;
    for configuration in checked() {
        for period in &configuration.periods {
            for (name, (first, last)) in &coverage {
                if period
                    .rule_date
                    .to_uppercase()
                    .contains(&format!("[{name}]"))
                {
                    found += 1;
                    let context = format!("{}/{}", configuration.country, period.name);
                    assert!(period.year_start >= Some(*first), "{context}: YearStart");
                    assert_eq!(period.year_end, Some(*last), "{context}: YearEnd");
                }
            }
        }
    }
    assert!(found >= 6); // NZ Matariki, SG/MY/TT Deepavali, TH Buchas
}

#[test]
fn regions_are_consistent() {
    for configuration in all() {
        let country = &configuration.country;
        let mut keys = HashSet::new();
        for region in &configuration.regions {
            assert!(keys.insert(&region.key), "{country}: duplicated region key");
        }
        for region in &configuration.regions {
            if let Some(from) = &region.from_region {
                assert!(keys.contains(from), "{country}: unknown region '{from}'");
                assert_ne!(from, &region.key, "{country}: region copies itself");
            }
        }
    }
}

/// Every rule set evaluates over the whole window, yields sane events, and has
/// no dead rule: a period on a year-stable calendar appears in every year it
/// applies to; the others may skip around the Gregorian year boundary, so they
/// are required at least once in every two-year window.
#[test]
fn evaluation_invariants() {
    for configuration in all() {
        let country = &configuration.country;
        let events = events_by_year(&configuration);

        for (year, events) in &events {
            for event in events {
                let context = format!("{country}/{} {year}", event.name);
                assert_eq!(event.date.year(), *year, "{context}");
                let shift = (event.observed - event.date).num_days().abs();
                assert!(shift <= 7, "{context}: observed {shift} days away");
                assert!(
                    event.date_end.is_none_or(|end| end >= event.date),
                    "{context}"
                );
            }
        }

        let produced =
            |period: &Period, year: i32| events[&year].iter().any(|e| e.name == period.name);
        for period in periods(&configuration) {
            let stable = configuration
                .period_calendar(period)
                .unwrap()
                .is_year_stable();
            let applicable: Vec<i32> = YEARS.filter(|y| period.applies_to(*y)).collect();
            for (index, &year) in applicable.iter().enumerate() {
                let next = applicable.get(index + 1).filter(|_| !stable);
                assert!(
                    produced(period, year) || next.is_some_and(|&y| produced(period, y)),
                    "{country}/{}: no event in {year}",
                    period.name
                );
            }
        }
    }
}
