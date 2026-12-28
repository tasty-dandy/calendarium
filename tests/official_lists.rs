//! Days off compared with the official lists written in `tests/official/`.
//!
//! One file per country, with the address of its source and lines such as
//!
//! ```text
//! 2026: 01-01 04-03 ~03-20 12-25?
//! 2026 [SCT]: 01-01 01-02
//! ```
//!
//! The days are the ones actually not worked (the observed dates). `~` marks a
//! lunar date, with a tolerance of one day; `?` a holiday that employers may
//! choose not to give. A line without a region is the country-level list.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use calendarium::{chrono::NaiveDate, Calendarium, DateKey};

/// A line of a file: its year, region and expected days.
struct List<'a> {
    year: i32,
    region: &'a str,
    days: Vec<Day>,
}

struct Day {
    date: NaiveDate,
    lunar: bool,
    optional: bool,
}

fn parse_line(line: &str) -> Option<List<'_>> {
    let (head, days) = line.split_once(": ")?;
    let (year, region) = match head.split_once(' ') {
        Some((year, region)) => (year, region.strip_prefix('[')?.strip_suffix(']')?),
        None => (head, ""),
    };
    let parse_day = |word: &str| {
        let text = word.trim_start_matches('~').trim_end_matches('?');
        Some(Day {
            date: format!("{year}-{text}").parse().ok()?,
            lunar: word.starts_with('~'),
            optional: word.ends_with('?'),
        })
    };
    Some(List {
        year: year.parse().ok()?,
        region,
        days: days
            .split_whitespace()
            .map(parse_day)
            .collect::<Option<_>>()?,
    })
}

/// Differences between a list and the computed days off.
fn compare(cal: &Calendarium, country: &str, list: &List) -> Vec<String> {
    let dates = cal.get_dates(list.year, country, list.region, DateKey::Observed);
    let mut computed: BTreeMap<NaiveDate, bool> = dates
        .unwrap()
        .into_values()
        .filter(|identified| identified.free())
        .map(|identified| (identified.date, !identified.mandatory()))
        .collect();
    let context = format!("{country} {} [{}]", list.year, list.region);
    let mut differences = Vec::new();
    for day in &list.days {
        let near = [Some(day.date), day.date.pred_opt(), day.date.succ_opt()];
        let found = near[..if day.lunar { 3 } else { 1 }]
            .iter()
            .flatten()
            .find_map(|date| computed.remove(date));
        match found {
            None => differences.push(format!("{context}: {} is missing", day.date)),
            Some(optional) if optional != day.optional => {
                differences.push(format!("{context}: {} optional: {optional}", day.date));
            }
            Some(_) => {}
        }
    }
    differences.extend((computed.keys()).map(|date| format!("{context}: {date} is not official")));
    differences
}

#[test]
fn days_off_match_the_official_lists() {
    let cal = Calendarium::bundled().unwrap();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/official");
    let mut differences = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let country = path.file_stem().unwrap().to_str().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# source: http"), "{country}: no source");

        let lines = text.lines().filter(|line| !line.starts_with('#'));
        let lists: Vec<List> = lines
            .map(|line| parse_line(line).unwrap_or_else(|| panic!("{country}: '{line}'")))
            .collect();
        assert!(!lists.is_empty(), "{country}: no list");
        if lists.iter().flat_map(|list| &list.days).any(|d| d.optional) {
            assert!(text.contains("# optional: "), "{country}: optional, why?");
        }
        let regions: BTreeSet<&str> = lists.iter().map(|list| list.region).collect();
        for region in cal.regions(country) {
            assert!(regions.contains(region), "{country}: no list for {region}");
        }
        differences.extend(lists.iter().flat_map(|list| compare(&cal, country, list)));
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
