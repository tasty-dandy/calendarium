//! Data model of the referential.
//!
//! The JSON schema is the one of the original C# project (PascalCase keys):
//! a missing key, `null` and an empty string all mean "not set".

use std::collections::HashSet;
use std::sync::Arc;

use chrono::NaiveDate;
use serde::{Deserialize, Deserializer};

use crate::calendars::Calendar;

/// A translated name of a period.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Translation {
    #[serde(default = "undefined", deserialize_with = "language")]
    pub language: String,
    #[serde(default, deserialize_with = "or_default")]
    pub name: String,
}

/// A computed date rule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "RawPeriod")]
pub struct Period {
    pub name: String,
    /// Rule computing the date, see [`DateRule`](crate::DateRule).
    pub rule_date: String,
    /// Rule computing the observed date, see
    /// [`ObservedRule`](crate::ObservedRule).
    pub rule_observed: Option<String>,
    /// Rule computing the end date of a multi-day festivity.
    pub rule_duration: Option<String>,
    pub free: bool,
    /// Public holiday that employers may choose not to give. Only meaningful
    /// for a `free` period; a free period is mandatory by default.
    pub optional: bool,
    /// Calendar name; `None` inherits the calendar of the country.
    pub calendar: Option<String>,
    pub translations: Vec<Translation>,
    pub tags: Vec<String>,
    /// First year of the festivity (inclusive).
    pub year_start: Option<i32>,
    /// Last year of the festivity (inclusive).
    pub year_end: Option<i32>,
}

impl Period {
    /// True when the festivity exists in `year`.
    pub fn applies_to(&self, year: i32) -> bool {
        self.year_start.is_none_or(|start| year >= start)
            && self.year_end.is_none_or(|end| year <= end)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawPeriod {
    name: String,
    rule_date: String,
    #[serde(default, deserialize_with = "non_empty")]
    rule_observed: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    rule_duration: Option<String>,
    #[serde(default, deserialize_with = "or_default")]
    free: bool,
    #[serde(default, deserialize_with = "or_default")]
    optional: bool,
    #[serde(default, deserialize_with = "calendar_name")]
    calendar: Option<String>,
    #[serde(default, deserialize_with = "or_default")]
    translations: Vec<Translation>,
    #[serde(default, deserialize_with = "or_default")]
    tags: Vec<String>,
    year_start: Option<i32>,
    // the original schema documented "YearFrom", its C# model used
    // "YearStart": data files contain both
    year_from: Option<i32>,
    year_end: Option<i32>,
}

impl From<RawPeriod> for Period {
    fn from(raw: RawPeriod) -> Self {
        Period {
            name: raw.name,
            rule_date: raw.rule_date,
            rule_observed: raw.rule_observed,
            rule_duration: raw.rule_duration,
            free: raw.free,
            optional: raw.optional,
            calendar: raw.calendar,
            translations: raw.translations,
            tags: raw.tags,
            year_start: raw.year_start.or(raw.year_from),
            year_end: raw.year_end,
        }
    }
}

/// A sub-country rule set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Region {
    #[serde(default, deserialize_with = "or_default")]
    pub key: String,
    #[serde(default, deserialize_with = "or_default")]
    pub periods: Vec<Period>,
    /// Key of another region of the country whose periods are copied.
    #[serde(default, rename = "From", deserialize_with = "non_empty")]
    pub from_region: Option<String>,
}

/// A country (or shared *default*) configuration file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CountryConfiguration {
    pub country: String,
    #[serde(default, deserialize_with = "non_empty")]
    pub culture: Option<String>,
    /// Calendar name; `None` means Gregorian.
    #[serde(default, deserialize_with = "calendar_name")]
    pub calendar: Option<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub periods: Vec<Period>,
    #[serde(default, deserialize_with = "or_default")]
    pub regions: Vec<Region>,
    /// Comma-separated names of shared default configurations.
    #[serde(default, deserialize_with = "non_empty")]
    pub defaults: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    pub url: Option<String>,
    /// True for `*.Default.json` files.
    #[serde(skip)]
    pub is_default: bool,
    /// Path or URI the configuration was read from.
    #[serde(skip)]
    pub source_file: Option<String>,
}

impl CountryConfiguration {
    /// Calendar in which the rules of a period are expressed: its own one, or
    /// the default calendar of the file.
    pub fn period_calendar(&self, period: &Period) -> crate::Result<Calendar> {
        let named =
            |name: &Option<String>| name.clone().filter(|n| !n.is_empty() && n != "Default");
        named(&period.calendar)
            .or_else(|| named(&self.calendar))
            .unwrap_or_default()
            .parse()
    }
}

fn undefined() -> String {
    "Undefined".to_owned()
}

fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

fn non_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.filter(|text| !text.is_empty()))
}

fn calendar_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(non_empty(deserializer)?.filter(|name| name != "Default"))
}

fn language<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(non_empty(deserializer)?.unwrap_or_else(undefined))
}

/// One computed festivity on a given date.
///
/// `date` is the actual (legal) date of the festivity; `observed` is the date
/// it is observed when a `RuleObserved` shifts it (for instance a holiday
/// falling on a weekend observed the following Monday). When no rule applies,
/// both are equal.
///
/// `free` qualifies the festivity; the day actually non-worked is the
/// **observed** date. When the observance is shifted, the actual date keeps
/// the identity of the festivity but does not count as a day off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDate {
    pub name: String,
    pub date: NaiveDate,
    pub observed: NaiveDate,
    pub free: bool,
    /// True for a public holiday that employers may choose not to give.
    pub optional: bool,
    pub country: String,
    /// Empty for the country-level rule set.
    pub region: String,
    pub culture: Option<String>,
    /// Calendar in which the rule is expressed.
    pub calendar: Calendar,
    pub date_end: Option<NaiveDate>,
    pub translations: Vec<Translation>,
    pub tags: Vec<String>,
}

impl EventDate {
    /// True when the observed date differs from the actual date.
    pub fn is_shifted(&self) -> bool {
        self.observed != self.date
    }

    /// True when this event makes `d` a non-working day: a free festivity is
    /// non-worked on its observed date only.
    pub fn is_free_on(&self, d: NaiveDate) -> bool {
        self.free && self.observed == d
    }

    /// True when this event makes `d` a non-working day that every employer
    /// must give: like [`is_free_on`](Self::is_free_on), without the optional
    /// holidays.
    pub fn is_mandatory_on(&self, d: NaiveDate) -> bool {
        self.is_free_on(d) && !self.optional
    }

    /// Name of the festivity in a language (case-insensitive).
    pub fn translation(&self, language: &str) -> Option<&str> {
        let language = language.to_lowercase();
        self.translations
            .iter()
            .find(|t| t.language.to_lowercase() == language)
            .map(|t| t.name.as_str())
    }

    fn identity(&self) -> (&str, &str, &str, NaiveDate, NaiveDate) {
        (
            &self.name,
            &self.country,
            &self.region,
            self.date,
            self.observed,
        )
    }
}

/// All festivities attached to one calendar date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifiedDate {
    pub date: NaiveDate,
    pub events: Vec<Arc<EventDate>>,
}

impl IdentifiedDate {
    pub fn new(date: NaiveDate) -> Self {
        IdentifiedDate {
            date,
            events: Vec::new(),
        }
    }

    /// True when at least one event makes this day a non-working day.
    ///
    /// Follows the observed-date rule: a free festivity whose observance is
    /// shifted away from this date does not make this date free.
    pub fn free(&self) -> bool {
        self.events.iter().any(|e| e.is_free_on(self.date))
    }

    /// True when at least one event makes this day a non-working day that
    /// every employer must give.
    pub fn mandatory(&self) -> bool {
        self.events.iter().any(|e| e.is_mandatory_on(self.date))
    }

    /// Add the events of `other` that are not already present.
    pub fn merge(&mut self, other: &IdentifiedDate) {
        let mut known: HashSet<_> = self.events.iter().map(|e| e.identity()).collect();
        let new: Vec<_> = other
            .events
            .iter()
            .filter(|e| known.insert(e.identity()))
            .cloned()
            .collect();
        self.events.extend(new);
    }
}
