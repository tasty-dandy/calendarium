#![cfg(feature = "cli")]

use std::fs;
use std::process::Command;

/// Run the CLI: `(exit code, stdout, stderr)`.
fn calendarium(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_calendarium"))
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn countries() {
    let (code, out, _) = calendarium(&["countries"]);
    assert_eq!(code, 0);
    assert!(out.contains("France  culture=fr-FR  regions=57,67,68,971,972,973,974,976,977,978\n"));
}

#[test]
fn compute_table() {
    let (code, out, _) = calendarium(&["compute", "2024", "France"]);
    assert_eq!(code, 0);
    assert!(out.contains("2024-07-14  Bastille Day  (France, free, optional)\n"));
    // regional day listed once, tagged with its regions
    assert_eq!(out.matches("Christmas 2nd Day").count(), 1);
    assert!(out.contains("[57,67,68]"));
}

#[test]
fn compute_csv() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("out.csv");
    let csv = target.to_str().unwrap();
    let (code, ..) = calendarium(&["compute", "2020", "France", "--region", "", "--csv", csv]);
    assert_eq!(code, 0);
    let text = fs::read_to_string(target).unwrap();
    let rows: Vec<&str> = text.split_terminator("\r\n").collect();
    assert_eq!(
        rows[0],
        "Name;StartDate;EndDate;ObservedDate;Country;Culture;Free;Calendar"
    );
    assert_eq!(rows.len(), 14); // header + 13 dates
    assert!(
        rows.contains(&"Bastille Day;14/07/2020 00:00:00;;14/07/2020;France;fr-FR;true;Gregorian")
    );
}

#[test]
fn csv_fields_are_quoted_when_needed() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("date_Testland.json"),
        r#"{"Country": "Testland", "Periods": [{"Name": "A \"big\"; day", "RuleDate": "1-1"}]}"#,
    )
    .unwrap();
    let target = directory.path().join("out.csv");
    let (data, csv) = (directory.path().to_str().unwrap(), target.to_str().unwrap());
    let (code, ..) = calendarium(&["compute", "2024", "--data", data, "--csv", csv]);
    assert_eq!(code, 0);
    let text = fs::read_to_string(target).unwrap();
    assert!(text.contains("\r\n\"A \"\"big\"\"; day\";01/01/2024"));
}

#[test]
fn show() {
    let (code, out, _) = calendarium(&["show", "2024-07-14", "France", "--region", ""]);
    assert_eq!(
        (code, out.as_str()),
        (0, "2024-07-14: Bastille Day (free, optional)\n")
    );
    // once, whatever the number of regions, unless they differ
    let (_, out, _) = calendarium(&["show", "2024-05-01", "France"]);
    assert_eq!(out, "2024-05-01: Labor Day (free)\n");
    let (_, out, _) = calendarium(&["show", "2024-07-14", "France"]);
    assert_eq!(
        out,
        "2024-07-14: Bastille Day (free) [57,67,68]\n\
         2024-07-14: Bastille Day (free, optional)\n"
    );
    let (_, out, _) = calendarium(&["show", "2024-12-26", "France"]);
    assert_eq!(out, "2024-12-26: Christmas 2nd Day (free) [57,67,68]\n");
    let (code, out, _) = calendarium(&["show", "2024-07-15", "France"]);
    assert_eq!(code, 1);
    assert_eq!(out, "2024-07-15: no festivity for France\n");
    assert_eq!(calendarium(&["show", "14/07/2024", "France"]).0, 2);
}

#[test]
fn show_observed_day() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("date_Testland.json"),
        r#"{
          "Country": "Testland",
          "Culture": "en-US",
          "Periods": [
            {
              "Name": "National Day",
              "RuleDate": "7-4",
              "RuleObserved": "? (SATURDAY | SUNDAY) : >> MONDAY",
              "Free": true
            }
          ]
        }"#,
    )
    .unwrap();
    let data = directory.path().to_str().unwrap();

    // 4 July 2021 (Sunday): festivity present but not the day off
    let (code, out, _) = calendarium(&["show", "2021-07-04", "Testland", "--data", data]);
    assert_eq!(code, 0);
    assert!(out.contains("National Day (worked, observed 2021-07-05)"));

    // 5 July 2021 (Monday): the observed, non-worked day
    let (code, out, _) = calendarium(&["show", "2021-07-05", "Testland", "--data", data]);
    assert_eq!(code, 0);
    assert!(out.contains("National Day observed (free, actual date 2021-07-04)"));
}

#[test]
fn functions() {
    let (code, out, _) = calendarium(&["functions"]);
    assert_eq!(code, 0);
    assert!(out.contains("[EASTER]\n") && out.contains("[PASSOVER]\n"));
}

#[test]
fn unknown_country() {
    let (code, _, err) = calendarium(&["compute", "2024", "Atlantis"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: unknown country 'Atlantis'"));
}

#[test]
fn warns_about_unpublished_dates() {
    let warning = "warning: Singapore 2028: date not published yet: Deepavali\n";
    let (code, out, err) = calendarium(&["compute", "2027", "Singapore", "--years", "2"]);
    assert_eq!((code, err.as_str()), (0, warning));
    assert!(!out.contains("warning"));
    let (_, _, err) = calendarium(&["show", "2028-08-09", "Singapore"]);
    assert_eq!(err, warning);
}
