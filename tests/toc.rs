mod common;

use std::path::Path;

use calendarium::{load_bundled, Calendarium, Error, Toc, DEFAULT_TOC_FULL_URL, DEFAULT_TOC_URL};
use common::{data_directory, date};

fn toc_path() -> String {
    let path = data_directory().join("toc.txt");
    path.to_str().unwrap().to_owned()
}

fn toc() -> Toc {
    Toc::load(&toc_path()).unwrap()
}

fn file_name(uri: &str) -> &str {
    Path::new(uri).file_name().unwrap().to_str().unwrap()
}

/// toc.txt must list exactly the verified configurations.
#[test]
fn in_sync_with_the_data_directory() {
    let listed: Vec<_> = toc()
        .entries
        .iter()
        .map(|e| {
            (
                e.country.clone(),
                e.culture.clone(),
                file_name(&e.uri).to_owned(),
            )
        })
        .collect();
    let mut expected: Vec<_> = load_bundled(false)
        .unwrap()
        .into_iter()
        .map(|c| {
            (
                c.country,
                c.culture.unwrap_or_default(),
                c.source_file.unwrap(),
            )
        })
        .collect();
    expected.sort();
    assert_eq!(listed, expected);
}

/// toc.full.txt lists the same countries with absolute GitHub URLs.
#[test]
fn full_toc_matches_relative_toc() {
    let base = DEFAULT_TOC_URL.strip_suffix("toc.txt").unwrap();
    assert_eq!(DEFAULT_TOC_FULL_URL, format!("{base}toc.full.txt"));

    let full = Toc::load(data_directory().join("toc.full.txt").to_str().unwrap()).unwrap();
    let relative = toc();
    assert_eq!(full.countries(), relative.countries());
    for (entry, relative) in full.entries.iter().zip(&relative.entries) {
        assert_eq!(entry.culture, relative.culture);
        assert_eq!(entry.uri, format!("{base}{}", file_name(&relative.uri)));
    }
}

#[test]
fn relative_uris_resolve_against_the_toc() {
    let toc = toc();
    let entry = toc.find("France").unwrap().unwrap();
    assert!(Path::new(&entry.uri).is_file());

    let toc = Toc::parse("X;xx;sub/date_X.json\n", "https://example.org/data/toc.txt").unwrap();
    assert_eq!(
        toc.entries[0].uri,
        "https://example.org/data/sub/date_X.json"
    );
    let toc = Toc::parse("X;xx;https://example.org/date_X.json\n", "/tmp/toc.txt").unwrap();
    assert_eq!(toc.entries[0].uri, "https://example.org/date_X.json");
}

#[cfg(unix)]
#[test]
fn file_uri() {
    let toc = Toc::load(&format!("file://{}", toc_path())).unwrap();
    assert_eq!(toc.load_country("Germany").unwrap().country, "Germany");
}

#[test]
fn find_by_country_or_culture() {
    let toc = toc();
    for key in ["france", "fr-FR", "FR-fr"] {
        assert_eq!(toc.find(key).unwrap().unwrap().country, "France");
    }
    assert!(toc.find("Atlantis").unwrap().is_none());
    assert!(matches!(
        toc.load_country("Atlantis"),
        Err(Error::TocKeyNotFound { .. })
    ));

    let toc = Toc::parse("A;xx;a.json\nB;xx;b.json\n", "toc.txt").unwrap();
    assert!(matches!(
        toc.find("xx"),
        Err(Error::AmbiguousCulture { .. })
    ));
}

#[test]
fn comments_and_errors() {
    let toc = Toc::parse("# comment\n\nX;xx;date_X.json\n", "toc.txt").unwrap();
    assert_eq!(toc.countries(), ["X"]);
    assert!(matches!(
        Toc::parse("# comment\nnot-a-toc-line\n", "toc.txt"),
        Err(Error::TocSyntax { line: 2, .. })
    ));
}

#[test]
fn engine_from_a_subset() {
    let toc = toc();
    let mut cal = Calendarium::new(toc.load_countries(["fr-FR", "Germany"]).unwrap()).unwrap();
    assert_eq!(cal.countries(), ["France", "Germany"]);
    assert!(cal.is_free(date(2025, 7, 14), "France", "").unwrap());

    cal.add_configuration(toc.load_country("Belgium").unwrap())
        .unwrap();
    assert_eq!(cal.countries(), ["Belgium", "France", "Germany"]);
    // Belgian National Day
    assert!(cal.is_free(date(2025, 7, 21), "Belgium", "").unwrap());
}

#[cfg(feature = "http")]
#[test]
fn over_http() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = request.next().unwrap().unwrap();
            // consume the headers before answering
            request
                .by_ref()
                .take_while(|line| line.as_ref().is_ok_and(|l| !l.is_empty()))
                .for_each(drop);
            let (status, body) = match first.split(' ').nth(1).unwrap() {
                "/data/toc.txt" => ("200 OK", "X;xx;date_X.json\nY;yy;date_Y.json\n"),
                "/data/date_X.json" => (
                    "200 OK",
                    r#"{"Country": "X", "Periods": [{"Name": "D", "RuleDate": "3-1", "Free": true}]}"#,
                ),
                _ => ("404 Not Found", ""),
            };
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
        }
    });

    let toc = Toc::load(&format!("http://{address}/data/toc.txt")).unwrap();
    assert_eq!(toc.countries(), ["X", "Y"]);
    let cal = Calendarium::new([toc.load_country("X").unwrap()]).unwrap();
    assert!(cal.is_free(date(2025, 3, 1), "X", "").unwrap());
    assert!(matches!(toc.load_country("Y"), Err(Error::Http { .. })));
}
