use std::path::PathBuf;

use chrono::NaiveDate;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while loading or evaluating a referential.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A rule string cannot be parsed.
    #[error("invalid rule '{rule}': {message}")]
    RuleSyntax { rule: String, message: String },

    /// A rule parses but makes no sense once evaluated (`"1 + 2"`).
    #[error("cannot evaluate rule '{rule}': {message}")]
    RuleEvaluation { rule: String, message: String },

    /// A date does not exist, or falls outside years 1..=9999.
    #[error("invalid date: {0}")]
    InvalidDate(String),

    /// A computed date is not defined for the requested year.
    #[error("{0}")]
    YearOutOfRange(String),

    /// The calendar is part of the configuration schema but not implemented.
    #[error("calendar '{0}' is not implemented")]
    UnsupportedCalendar(String),

    #[error("unknown calendar '{0}'")]
    UnknownCalendar(String),

    #[error("unknown country '{country}' (loaded: {loaded})")]
    UnknownCountry { country: String, loaded: String },

    #[error("unknown region '{region}' for {country} (regions: {known})")]
    UnknownRegion {
        country: String,
        region: String,
        known: String,
    },

    #[error("{country}: region '{region}' copies unknown region '{from}'")]
    UnknownRegionSource {
        country: String,
        region: String,
        from: String,
    },

    #[error("{country}: unknown default configuration '{name}' (loaded: {loaded})")]
    UnknownDefault {
        country: String,
        name: String,
        loaded: String,
    },

    /// A TOC line is not `country;culture;uri`.
    #[error("{location}:{line}: expected 'country;culture;uri', got '{text}'")]
    TocSyntax {
        location: String,
        line: usize,
        text: String,
    },

    #[error("'{key}' not found in TOC {toc} (countries: {countries})")]
    TocKeyNotFound {
        key: String,
        toc: String,
        countries: String,
    },

    #[error("culture '{culture}' is ambiguous in this TOC: {countries}")]
    AmbiguousCulture { culture: String, countries: String },

    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("{location}: {source}")]
    Json {
        location: String,
        source: serde_json::Error,
    },

    #[error("invalid URI '{0}'")]
    InvalidUri(String),

    /// An http(s) download failed (or the `http` feature is disabled).
    #[error("{uri}: {message}")]
    Http { uri: String, message: String },
}

impl Error {
    pub(crate) fn no_such_day(year: impl std::fmt::Display, month: i64, day: i64) -> Self {
        Error::InvalidDate(format!("{year}-{month}-{day}"))
    }

    pub(crate) fn beyond_range(d: NaiveDate, days: i64) -> Self {
        Error::InvalidDate(format!("{d} {days:+} days is outside years 1..=9999"))
    }
}
