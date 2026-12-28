//! Canonical snapshot of a country's computed dates.
//!
//! A snapshot is a sorted list of one-line records, stable across runs, used
//! to compare the engine's output against a human-reviewed reference (the
//! *golden* files under `tests/golden/`) and by the CLI table output.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::engine::{Calendarium, DateKey};
use crate::error::Result;
use crate::models::EventDate;

/// An event together with the regions it is specific to (none for a
/// country-wide event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionalEvent {
    pub event: Arc<EventDate>,
    pub regions: Vec<String>,
}

/// Group identical events found in several region rule sets, sorted by
/// country, date and name.
pub fn dedupe_events(events: &[Arc<EventDate>]) -> Vec<RegionalEvent> {
    let mut groups: BTreeMap<_, Vec<&Arc<EventDate>>> = BTreeMap::new();
    for event in events {
        let key = (
            &event.country,
            event.date,
            &event.name,
            event.observed,
            event.free,
            event.optional,
        );
        groups.entry(key).or_default().push(event);
    }
    groups
        .into_values()
        .map(|group| {
            let regions: BTreeSet<&String> = group.iter().map(|e| &e.region).collect();
            let national = regions.iter().any(|region| region.is_empty());
            RegionalEvent {
                event: Arc::clone(group[0]),
                regions: if national {
                    Vec::new()
                } else {
                    regions.into_iter().cloned().collect()
                },
            }
        })
        .collect()
}

/// `date;name;observed;free;regions` records for the given years.
///
/// `free` is `true`, `optional` (free, but not mandatory) or `false`.
///
/// Every region of the country is included; an event common to the whole
/// country appears once with an empty `regions` field, a region-specific
/// event once with its region keys joined by `|`.
pub fn snapshot_rows(
    cal: &Calendarium,
    country: &str,
    years: impl IntoIterator<Item = i32>,
) -> Result<Vec<String>> {
    let mut events = Vec::new();
    for year in years {
        for identified in cal
            .get_all_dates(year, country, DateKey::Actual)?
            .into_values()
        {
            events.extend(identified.events);
        }
    }
    Ok(dedupe_events(&events)
        .into_iter()
        .map(|RegionalEvent { event, regions }| {
            let free = match (event.free, event.optional) {
                (true, true) => "optional",
                (true, false) => "true",
                (false, _) => "false",
            };
            format!(
                "{};{};{};{};{}",
                event.date,
                event.name,
                event.observed,
                free,
                regions.join("|")
            )
        })
        .collect())
}
