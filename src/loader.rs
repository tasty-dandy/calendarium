//! Loading of country configuration files.
//!
//! Naming convention:
//!
//! * `date_<Country>.json` -- a country configuration;
//! * `date_<Name>.Default.json` -- a shared *default* configuration that
//!   countries can import through their `Defaults` property.
//!
//! The files may contain `//` and `/* */` comments and trailing commas (they
//! were parsed with Json.NET in the original project).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::models::CountryConfiguration;

/// `CHECKED` and `NOT_CHECKED`: `(file name, content)` of the embedded files.
mod bundled {
    include!(concat!(env!("OUT_DIR"), "/bundled.rs"));

    pub fn checked() -> &'static [(&'static str, &'static str)] {
        CHECKED
    }

    pub fn not_checked() -> &'static [(&'static str, &'static str)] {
        NOT_CHECKED
    }
}

/// Reduce the Json.NET tolerances (comments, trailing commas) to strict JSON.
fn to_strict_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // position in `out` of a comma only followed by whitespace so far
    let mut comma = None;
    let mut rest = text;

    while let Some(c) = rest.chars().next() {
        let length = match c {
            '"' => string_length(rest),
            '/' if rest.starts_with("//") => {
                rest = &rest[rest.find(['\r', '\n']).unwrap_or(rest.len())..];
                continue;
            }
            '/' if rest.starts_with("/*") => match rest[2..].find("*/") {
                Some(end) => {
                    rest = &rest[2 + end + 2..];
                    continue;
                }
                None => rest.len(), // unterminated: left for the JSON parser
            },
            _ => c.len_utf8(),
        };

        if matches!(c, '}' | ']') {
            if let Some(position) = comma {
                out.remove(position);
            }
        }
        if c == ',' {
            comma = Some(out.len());
        } else if !c.is_whitespace() {
            comma = None;
        }
        out.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    out
}

/// Byte length of the JSON string literal at the start of `text`.
fn string_length(text: &str) -> usize {
    let mut escaped = false;
    for (i, b) in text.bytes().enumerate().skip(1) {
        match b {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return i + 1,
            _ => {}
        }
    }
    text.len()
}

/// Parse one configuration document. `source` (path or URI) is kept in
/// [`CountryConfiguration::source_file`] and used in error messages.
pub fn parse_configuration(text: &str, source: Option<&str>) -> Result<CountryConfiguration> {
    let text = to_strict_json(text.trim_start_matches('\u{feff}'));
    // through `Value` so that a duplicated key is tolerated (last one wins)
    let mut configuration: CountryConfiguration = serde_json::from_str(&text)
        .and_then(serde_json::from_value::<CountryConfiguration>)
        .map_err(|error| Error::Json {
            location: source.unwrap_or("<text>").to_owned(),
            source: error,
        })?;
    configuration.source_file = source.map(str::to_owned);
    Ok(configuration)
}

fn parse_file(name: &str, text: &str, source: &str) -> Result<CountryConfiguration> {
    let mut configuration = parse_configuration(text, Some(source))?;
    configuration.is_default = name.to_lowercase().ends_with("default.json");
    Ok(configuration)
}

pub(crate) fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| io_error(path, error))
}

fn io_error(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

/// Load one `date_*.json` configuration file.
pub fn load_file(path: impl AsRef<Path>) -> Result<CountryConfiguration> {
    let path = path.as_ref();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    parse_file(&name, &read_text(path)?, &path.to_string_lossy())
}

/// Load every `date_*.json` file of a directory, sorted by path.
pub fn load_directory(
    path: impl AsRef<Path>,
    recursive: bool,
) -> Result<Vec<CountryConfiguration>> {
    let mut files = Vec::new();
    collect_files(path.as_ref(), recursive, &mut files)?;
    files.sort();
    files.iter().map(load_file).collect()
}

fn collect_files(directory: &Path, recursive: bool, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(directory).map_err(|e| io_error(directory, e))? {
        let entry = entry.map_err(|e| io_error(directory, e))?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // `file_type` does not follow links: no cycle while recursing
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            if recursive {
                collect_files(&path, recursive, files)?;
            }
        } else if name.starts_with("date_") && name.ends_with(".json") {
            files.push(path);
        }
    }
    Ok(())
}

/// Load the referential embedded in the library.
///
/// By default only the verified configurations are loaded. With
/// `include_not_checked` the unverified ones are added for the countries that
/// have no verified configuration.
pub fn load_bundled(include_not_checked: bool) -> Result<Vec<CountryConfiguration>> {
    let load = |files: &[(&str, &str)]| -> Result<Vec<_>> {
        files
            .iter()
            .map(|(name, text)| parse_file(name, text, name))
            .collect()
    };

    let mut configurations = load(bundled::checked())?;
    if include_not_checked {
        let mut known: HashSet<String> = configurations.iter().map(|c| c.country.clone()).collect();
        for extra in load(bundled::not_checked())? {
            if known.insert(extra.country.clone()) {
                configurations.push(extra);
            }
        }
    }
    Ok(configurations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_comments() {
        let text = r#"
        // leading comment
        {
          "Country": "X", /* block */
          "Url": "https://example.org/a//b",  // not a comment inside the string
          "Periods": [],
        }
        "#;
        let configuration = parse_configuration(text, None).unwrap();
        assert_eq!(configuration.country, "X");
        assert_eq!(
            configuration.url.as_deref(),
            Some("https://example.org/a//b")
        );
    }

    #[test]
    fn strips_trailing_commas() {
        assert_eq!(
            to_strict_json(r#"{"a": [1, 2,], "b": {"c": 1,},}"#),
            r#"{"a": [1, 2], "b": {"c": 1}}"#
        );
        assert_eq!(to_strict_json("[1, // one\n]"), "[1 \n]");
        assert_eq!(to_strict_json(r#"["\",]", 2]"#), r#"["\",]", 2]"#);
    }

    #[test]
    fn null_and_empty_mean_unset() {
        let text = r#"{"Country": "X", "Culture": "", "Calendar": "Default", "Regions": null,
            "Periods": [{"Name": "A", "RuleDate": "1-1", "RuleObserved": null, "Free": null,
                         "YearFrom": 2001, "Translations": [{"Name": "B"}]}]}"#;
        let configuration = parse_configuration(text, None).unwrap();
        assert_eq!(configuration.culture, None);
        assert_eq!(configuration.calendar, None);
        let period = &configuration.periods[0];
        assert_eq!(period.rule_observed, None);
        assert_eq!(period.year_start, Some(2001));
        assert!(!period.free);
        assert_eq!(period.translations[0].language, "Undefined");
    }
}
