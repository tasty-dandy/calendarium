//! The engine output must match the human-reviewed snapshots.
//!
//! Each `tests/golden/<Country>.csv` is the reference output of a country for
//! the years pinned in its header. A failure here means either a regression in
//! the engine, or an intentional change to the referential: in the second case
//! regenerate with `cargo xtask update-golden <Country>` and have the diff
//! reviewed against official sources.

use std::fs;
use std::path::Path;

use calendarium::snapshot::snapshot_rows;
use calendarium::Calendarium;

#[test]
fn golden_snapshots() {
    let cal = Calendarium::bundled_with_not_checked().unwrap();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut countries = Vec::new();
    let mut failures = Vec::new();

    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let country = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let text = fs::read_to_string(&path).unwrap();
        let years: Vec<i32> = text
            .lines()
            .find_map(|line| line.strip_prefix("# years:"))
            .unwrap_or_else(|| panic!("{country}: missing '# years:' header"))
            .split(',')
            .map(|year| year.trim().parse().unwrap())
            .collect();
        let expected: Vec<&str> = text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("date;"))
            .collect();

        let computed = snapshot_rows(&cal, &country, years).unwrap();
        if computed != expected {
            let missing: Vec<_> = expected
                .iter()
                .filter(|row| !computed.iter().any(|c| c == *row))
                .collect();
            let unexpected: Vec<_> = computed
                .iter()
                .filter(|row| !expected.contains(&row.as_str()))
                .collect();
            failures.push(format!(
                "{country}\n  missing rows: {missing:?}\n  unexpected rows: {unexpected:?}"
            ));
        }
        countries.push(country);
    }

    assert!(
        failures.is_empty(),
        "countries diverging from their golden snapshot:\n{}",
        failures.join("\n")
    );
    // every country of the referential is pinned
    countries.sort();
    assert_eq!(countries, cal.countries());
}
