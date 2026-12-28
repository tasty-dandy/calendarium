//! Names of the festivities in five languages, and sources of the countries.

use std::collections::{BTreeSet, HashMap};

use calendarium::{load_bundled, CountryConfiguration, Period};

const LANGUAGES: [&str; 5] = ["English", "French", "Spanish", "German", "Italian"];

/// The languages a country file may use besides the five.
const OTHER_LANGUAGES: [&str; 11] = [
    "Danish",
    "Dutch",
    "Finnish",
    "Hungarian",
    "Latvian",
    "Lithuanian",
    "Norwegian",
    "Portuguese",
    "Romanian",
    "Swedish",
    "Catalan",
];

fn periods(country: &CountryConfiguration) -> impl Iterator<Item = &Period> {
    let regions = country.regions.iter().flat_map(|region| &region.periods);
    country.periods.iter().chain(regions)
}

#[test]
fn every_country_names_its_source() {
    let without: Vec<String> = load_bundled(false)
        .unwrap()
        .into_iter()
        .filter(|c| !c.url.as_deref().unwrap_or_default().starts_with("http"))
        .map(|c| c.country)
        .collect();
    assert!(without.is_empty(), "no Url: {without:?}");
}

#[test]
fn every_festivity_has_its_name_in_five_languages() {
    let mut problems = BTreeSet::new();
    for country in load_bundled(true).unwrap() {
        for period in periods(&country) {
            let mut seen = BTreeSet::new();
            for translation in &period.translations {
                let language = translation.language.as_str();
                let context = format!("{}, {}: {language}", country.country, period.name);
                if !LANGUAGES.contains(&language) && !OTHER_LANGUAGES.contains(&language) {
                    problems.insert(format!("{context} is unknown"));
                }
                if !seen.insert(language) {
                    problems.insert(format!("{context} is given twice"));
                }
                if translation.name.trim().is_empty() {
                    problems.insert(format!("{context} is empty"));
                }
            }
            for language in LANGUAGES.iter().filter(|l| !seen.contains(*l)) {
                let context = format!("{}, {}", country.country, period.name);
                problems.insert(format!("{context}: {language} is missing"));
            }
        }
    }
    let problems: Vec<String> = problems.into_iter().collect();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// `cargo xtask fill-names` has been run after the last change.
#[test]
fn names_are_those_of_the_glossary() {
    let mut glossary = HashMap::new();
    let mut lines = include_str!("../data/names.csv").lines();
    let expected_header = format!("Country;Name;{}", LANGUAGES.join(";"));
    assert_eq!(lines.next(), Some(expected_header.as_str()));
    for line in lines {
        let row: Vec<&str> = line.split(';').collect();
        assert_eq!(row.len(), 7, "{line}");
        glossary.insert((row[0], row[1]), row[2..].to_vec());
    }

    let mut used = BTreeSet::new();
    let configurations = load_bundled(true).unwrap();
    for country in &configurations {
        for period in periods(country) {
            let own = (country.country.as_str(), period.name.as_str());
            let shared = ("", period.name.as_str());
            let key = if glossary.contains_key(&own) {
                own
            } else {
                shared
            };
            let names = glossary.get(&key).unwrap_or_else(|| panic!("{own:?}"));
            used.insert(key);
            for (language, name) in LANGUAGES.iter().zip(names) {
                let found = period.translations.iter().find(|t| t.language == *language);
                assert_eq!(found.map(|t| t.name.as_str()), Some(*name), "{own:?}");
            }
        }
    }
    let unused: Vec<_> = glossary
        .keys()
        .filter(|key| !key.0.is_empty() && !used.contains(*key))
        .collect();
    assert!(unused.is_empty(), "lines without a festivity: {unused:?}");
}

#[test]
fn official_names_win_in_their_own_country() {
    let configurations = load_bundled(false).unwrap();
    let name = |country: &str, period: &str, language: &str| {
        let country = configurations.iter().find(|c| c.country == country);
        let period = periods(country.unwrap())
            .find(|p| p.name == period)
            .unwrap();
        let found = period.translations.iter().find(|t| t.language == language);
        found.unwrap().name.clone()
    };
    assert_eq!(name("France", "Bastille Day", "French"), "14 Juillet");
    assert_eq!(name("France", "Labor Day", "French"), "Fête du Travail");
    assert_eq!(name("Chile", "Labour Day", "French"), "Fête du Travail");
    assert_eq!(
        name("Austria", "National Day", "German"),
        "Nationalfeiertag"
    );
    assert_eq!(name("Switzerland", "National Day", "German"), "Bundesfeier");
    assert_eq!(name("Norway", "Good Friday", "Norwegian"), "Langfredag");
}
