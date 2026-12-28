//! The engine: compiles the rules of every loaded configuration, then
//! computes, with caching, the festivities of a (Gregorian) year for a
//! country and optional region.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};

use chrono::{Datelike, NaiveDate};

use crate::calendars::{add_days, check_year, make_date, Calendar};
use crate::error::{Error, Result};
use crate::functions::last_gazetted_year;
use crate::loader::{load_bundled, load_directory};
use crate::models::{CountryConfiguration, EventDate, IdentifiedDate, Period};
use crate::rules::{DateRule, ObservedRule};
use crate::toc::Toc;

/// Festivities indexed (and sorted) by date.
pub type DateMap = BTreeMap<NaiveDate, IdentifiedDate>;

/// Which date of the events indexes a [`DateMap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DateKey {
    /// The actual (legal) date of the festivity.
    #[default]
    Actual,
    /// The date the festivity is observed -- the non-working day of a free
    /// festivity.
    Observed,
}

#[derive(Debug)]
struct CompiledPeriod {
    period: Period,
    culture: Option<String>,
    calendar: Calendar,
    date_rule: DateRule,
    observed_rule: Option<ObservedRule>,
    duration_rule: Option<ObservedRule>,
}

/// Compiled periods of a `(country, region)`; the region is empty for the
/// country-level rule set.
type RuleSets = BTreeMap<(String, String), Vec<Arc<CompiledPeriod>>>;

/// Computes the identified dates of the loaded country configurations.
///
/// The engine is `Send + Sync`: queries take `&self` and share a cache.
///
/// ```
/// use calendarium::{chrono::NaiveDate, Calendarium, DateKey};
///
/// let cal = Calendarium::bundled()?;
/// let dates = cal.get_dates(2024, "France", "", DateKey::Actual)?;
/// let bastille = NaiveDate::from_ymd_opt(2024, 7, 14).unwrap();
/// assert_eq!(dates[&bastille].events[0].name, "Bastille Day");
/// # Ok::<(), calendarium::Error>(())
/// ```
#[derive(Debug, Default)]
pub struct Calendarium {
    configurations: Vec<CountryConfiguration>,
    defaults: BTreeMap<String, CountryConfiguration>,
    rules: RuleSets,
    cache: RwLock<HashMap<(i32, String, String), Arc<DateMap>>>,
}

impl Calendarium {
    // -- constructors ------------------------------------------------------

    /// Engine over the given configurations.
    pub fn new(configurations: impl IntoIterator<Item = CountryConfiguration>) -> Result<Self> {
        let (defaults, countries): (Vec<_>, Vec<_>) =
            configurations.into_iter().partition(|c| c.is_default);
        let mut engine = Calendarium {
            defaults: defaults
                .into_iter()
                .map(|c| (c.country.clone(), c))
                .collect(),
            ..Calendarium::default()
        };
        for configuration in &countries {
            let compiled = engine.compile_country(configuration)?;
            engine.rules.extend(compiled);
        }
        engine.configurations = countries;
        Ok(engine)
    }

    /// Engine over the verified referential embedded in the library.
    pub fn bundled() -> Result<Self> {
        Self::new(load_bundled(false)?)
    }

    /// Same as [`Calendarium::bundled`], plus the unverified configurations.
    pub fn bundled_with_not_checked() -> Result<Self> {
        Self::new(load_bundled(true)?)
    }

    /// Engine over the `date_*.json` files of a directory.
    pub fn from_directory(path: impl AsRef<Path>) -> Result<Self> {
        Self::new(load_directory(path, false)?)
    }

    /// Engine over every configuration listed in a TOC file: an
    /// `http(s)://` URL, a `file://` URI or a local path.
    ///
    /// To pick countries or change the timeout, go through [`Toc`].
    pub fn from_toc(source: &str) -> Result<Self> {
        Self::new(Toc::load(source)?.load_all()?)
    }

    /// Register (or replace) one configuration on a live engine. The engine
    /// is left unchanged when the configuration is invalid.
    pub fn add_configuration(&mut self, configuration: CountryConfiguration) -> Result<()> {
        let country = configuration.country.clone();
        if configuration.is_default {
            self.defaults.insert(country, configuration);
            return Ok(());
        }
        let compiled = self.compile_country(&configuration)?;
        self.rules.retain(|key, _| key.0 != country);
        self.rules.extend(compiled);
        self.cache
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|key, _| key.1 != country);
        self.configurations.retain(|c| c.country != country);
        self.configurations.push(configuration);
        Ok(())
    }

    // -- compilation -------------------------------------------------------

    fn compile_country(&self, configuration: &CountryConfiguration) -> Result<RuleSets> {
        let country = &configuration.country;
        let compile = |periods: &[Period]| {
            compile_periods(periods, configuration.culture.as_ref(), configuration, None)
        };

        let mut national = Vec::new();
        // shared defaults imported through the `Defaults` property
        let defaults = configuration.defaults.as_deref().unwrap_or_default();
        for name in defaults.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let shared = self
                .defaults
                .get(name)
                .ok_or_else(|| Error::UnknownDefault {
                    country: country.clone(),
                    name: name.to_owned(),
                    loaded: join_or_none(self.defaults.keys()),
                })?;
            let culture = shared.culture.as_ref().or(configuration.culture.as_ref());
            national.extend(compile_periods(
                &shared.periods,
                culture,
                configuration,
                Some(name),
            )?);
        }
        national.extend(compile(&configuration.periods)?);

        let mut rules = RuleSets::new();
        rules.insert((country.clone(), String::new()), national.clone());

        // regions: own periods, those copied with `From`, then the national ones
        // that the region does not redefine under the same name
        for region in &configuration.regions {
            let mut compiled = compile(&region.periods)?;
            if let Some(from) = &region.from_region {
                let source = configuration
                    .regions
                    .iter()
                    .rfind(|r| r.key == *from)
                    .ok_or_else(|| Error::UnknownRegionSource {
                        country: country.clone(),
                        region: region.key.clone(),
                        from: from.clone(),
                    })?;
                compiled.extend(compile(&source.periods)?);
            }
            let own: BTreeSet<String> = compiled.iter().map(|c| c.period.name.clone()).collect();
            let inherited = national.iter().filter(|c| !own.contains(&c.period.name));
            compiled.extend(inherited.cloned());
            rules.insert((country.clone(), region.key.clone()), compiled);
        }
        Ok(rules)
    }

    // -- queries -----------------------------------------------------------

    /// Registered country names, sorted.
    pub fn countries(&self) -> Vec<&str> {
        let names: BTreeSet<&str> = self.rules.keys().map(|(c, _)| c.as_str()).collect();
        names.into_iter().collect()
    }

    /// Region keys of a country, sorted (empty when it has none).
    pub fn regions(&self, country: &str) -> Vec<&str> {
        self.rules
            .keys()
            .filter(|(c, region)| c == country && !region.is_empty())
            .map(|(_, region)| region.as_str())
            .collect()
    }

    pub fn configuration(&self, country: &str) -> Option<&CountryConfiguration> {
        self.configurations.iter().find(|c| c.country == country)
    }

    /// Identified dates of a Gregorian year for a country.
    ///
    /// `region` selects a region rule set, which includes the country-level
    /// one; the empty string selects the country-level rule set alone.
    pub fn get_dates(
        &self,
        year: i32,
        country: &str,
        region: &str,
        key: DateKey,
    ) -> Result<DateMap> {
        match key {
            DateKey::Actual => Ok(DateMap::clone(&*self.build(year, country, region)?)),
            DateKey::Observed => self.observed(year, country, region),
        }
    }

    /// Identified dates of a year with every region of the country merged.
    pub fn get_all_dates(&self, year: i32, country: &str, key: DateKey) -> Result<DateMap> {
        let mut merged = DateMap::new();
        for region in self.rule_sets(country)? {
            for identified in self.get_dates(year, country, region, key)?.into_values() {
                merge_into(&mut merged, identified);
            }
        }
        Ok(merged)
    }

    /// Festivities on one date, if any. With `region` set to `None` every
    /// region of the country is searched.
    pub fn get_date(
        &self,
        d: NaiveDate,
        country: &str,
        region: Option<&str>,
        key: DateKey,
    ) -> Result<Option<IdentifiedDate>> {
        let mut dates = match region {
            Some(region) => self.get_dates(d.year(), country, region, key)?,
            None => self.get_all_dates(d.year(), country, key)?,
        };
        Ok(dates.remove(&d))
    }

    /// True when the date is a non-working day for the country.
    ///
    /// Follows the observed-date rule: a free festivity counts on its
    /// observed date (which is its actual date when nothing shifts it).
    /// Weekends themselves are not modelled here.
    pub fn is_free(&self, d: NaiveDate, country: &str, region: &str) -> Result<bool> {
        let dates = self.observed(d.year(), country, region)?;
        Ok(dates.get(&d).is_some_and(IdentifiedDate::free))
    }

    /// True when the date is a non-working day that every employer of the
    /// country must give: [`is_free`](Self::is_free) without the optional
    /// holidays.
    ///
    /// ```
    /// let cal = calendarium::Calendarium::bundled()?;
    /// let christmas = "2026-12-25".parse().unwrap();
    /// assert!(cal.is_free(christmas, "Macao_S_A_R", "")?);
    /// assert!(!cal.is_mandatory(christmas, "Macao_S_A_R", "")?);
    /// # Ok::<(), calendarium::Error>(())
    /// ```
    pub fn is_mandatory(&self, d: NaiveDate, country: &str, region: &str) -> Result<bool> {
        let dates = self.observed(d.year(), country, region)?;
        Ok(dates.get(&d).is_some_and(IdentifiedDate::mandatory))
    }

    /// Identified dates in the window `[start, start + count_days]`, for the
    /// given regions (none: the country-level rule set).
    pub fn get_next_dates(
        &self,
        start: NaiveDate,
        country: &str,
        count_days: u32,
        regions: &[&str],
    ) -> Result<DateMap> {
        let regions = if regions.is_empty() { &[""] } else { regions };
        let end = add_days(start, count_days.into())?;
        let mut result = DateMap::new();
        for region in regions {
            for year in start.year()..=end.year() {
                for (_, identified) in self.build(year, country, region)?.range(start..=end) {
                    merge_into(&mut result, identified.clone());
                }
            }
        }
        Ok(result)
    }

    /// Festivities of a year whose date is not known yet, which the other
    /// queries leave out.
    ///
    /// The date of some festivities is not computed but published by the
    /// authorities, year after year: see
    /// [`gazetted_coverage`](crate::gazetted_coverage). A festivity abolished
    /// before the last published year is not listed, nor are years before the
    /// first published one. With `region` set to `None` every region of the
    /// country is searched.
    ///
    /// ```
    /// let cal = calendarium::Calendarium::bundled()?;
    /// let missing = cal.get_unpublished(2028, "Singapore", None)?;
    /// assert_eq!(missing[0].name, "Deepavali");
    /// # Ok::<(), calendarium::Error>(())
    /// ```
    pub fn get_unpublished(
        &self,
        year: i32,
        country: &str,
        region: Option<&str>,
    ) -> Result<Vec<Period>> {
        check_year(year)?;
        let regions = match region {
            Some(region) => vec![region],
            None => self.rule_sets(country)?,
        };
        let mut result: Vec<Period> = Vec::new();
        for region in regions {
            for compiled in self.rules_of(country, region)? {
                if compiled.is_unpublished(year) && !result.contains(&compiled.period) {
                    result.push(compiled.period.clone());
                }
            }
        }
        Ok(result)
    }

    // -- internals ---------------------------------------------------------

    /// Region keys of the rule sets of a country, the country-level one (`""`)
    /// first.
    fn rule_sets(&self, country: &str) -> Result<Vec<&str>> {
        let regions: Vec<&str> = self
            .rules
            .keys()
            .filter(|(c, _)| c == country)
            .map(|(_, region)| region.as_str())
            .collect();
        if regions.is_empty() {
            return Err(Error::UnknownCountry {
                country: country.to_owned(),
                loaded: join_or_none(self.countries()),
            });
        }
        Ok(regions)
    }

    /// Compiled periods of a country and region.
    fn rules_of(&self, country: &str, region: &str) -> Result<&[Arc<CompiledPeriod>]> {
        let key = (country.to_owned(), region.to_owned());
        if let Some(rules) = self.rules.get(&key) {
            return Ok(rules);
        }
        self.rule_sets(country)?; // fails for an unknown country
        Err(Error::UnknownRegion {
            country: key.0,
            region: key.1,
            known: join_or_none(self.regions(country)),
        })
    }

    /// Events of a year indexed by observed date.
    ///
    /// An observed rule can shift a festivity into the next year (e.g. a 31
    /// December holiday observed the following Monday), so the adjacent years
    /// are scanned and the result is clipped to observed dates of `year`.
    fn observed(&self, year: i32, country: &str, region: &str) -> Result<DateMap> {
        check_year(year)?;
        let mut result = DateMap::new();
        for source_year in (year - 1).max(1)..=(year + 1).min(9999) {
            for identified in self.build(source_year, country, region)?.values() {
                for event in &identified.events {
                    if event.observed.year() == year {
                        result
                            .entry(event.observed)
                            .or_insert_with(|| IdentifiedDate::new(event.observed))
                            .events
                            .push(Arc::clone(event));
                    }
                }
            }
        }
        Ok(result)
    }

    /// Events of a year indexed by actual date, cached.
    fn build(&self, year: i32, country: &str, region: &str) -> Result<Arc<DateMap>> {
        check_year(year)?;
        let rules = self.rules_of(country, region)?;

        let key = (year, country.to_owned(), region.to_owned());
        let cached = self
            .cache
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(dates) = cached {
            return Ok(dates);
        }

        let mut dates = DateMap::new();
        for compiled in rules.iter().filter(|c| c.period.applies_to(year)) {
            compiled.apply(&mut dates, year, country, region)?;
        }
        let dates = Arc::new(dates);
        self.cache
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&dates));
        Ok(dates)
    }
}

impl CompiledPeriod {
    /// True when the festivity exists in `year` but its date is still to be
    /// published. Its `YearEnd` is the last year of the gazetted table; an
    /// earlier one means that it was abolished.
    fn is_unpublished(&self, year: i32) -> bool {
        let last = self.date_rule.function().and_then(last_gazetted_year);
        last.is_some_and(|last| {
            year > last
                && self.period.year_start.is_none_or(|start| year >= start)
                && self.period.year_end.is_none_or(|end| end >= last)
        })
    }

    /// Add the events of a Gregorian year to `result`.
    fn apply(&self, result: &mut DateMap, year: i32, country: &str, region: &str) -> Result<()> {
        let gregorian = self.calendar == Calendar::Gregorian;
        let calendar_years = if gregorian {
            year..=year
        } else {
            // every calendar year overlapping the Gregorian year
            self.calendar.year_of(make_date(year.into(), 1, 1)?)?
                ..=self.calendar.year_of(make_date(year.into(), 12, 31)?)?
        };

        for calendar_year in calendar_years {
            for date in self.date_rule.evaluate(calendar_year, self.calendar)? {
                if !gregorian && date.year() != year {
                    continue; // clip to the requested Gregorian year
                }
                let observed = match &self.observed_rule {
                    Some(rule) => rule.evaluate(date)?,
                    None => date,
                };
                let date_end = match &self.duration_rule {
                    Some(rule) => Some(rule.evaluate(date)?),
                    None => None,
                };
                result
                    .entry(date)
                    .or_insert_with(|| IdentifiedDate::new(date))
                    .events
                    .push(Arc::new(EventDate {
                        name: self.period.name.clone(),
                        date,
                        observed,
                        free: self.period.free,
                        optional: self.period.optional,
                        country: country.to_owned(),
                        region: region.to_owned(),
                        culture: self.culture.clone(),
                        calendar: self.calendar,
                        date_end,
                        translations: self.period.translations.clone(),
                        tags: self.period.tags.clone(),
                    }));
            }
        }
        Ok(())
    }
}

fn compile_periods(
    periods: &[Period],
    culture: Option<&String>,
    configuration: &CountryConfiguration,
    extra_tag: Option<&str>,
) -> Result<Vec<Arc<CompiledPeriod>>> {
    let observed_rule = |rule: &Option<String>| -> Result<Option<ObservedRule>> {
        let rule = rule.as_deref().filter(|r| !r.is_empty());
        rule.map(ObservedRule::parse).transpose()
    };
    periods
        .iter()
        .map(|period| {
            let mut period = period.clone();
            period.tags.extend(extra_tag.map(str::to_owned));
            Ok(Arc::new(CompiledPeriod {
                culture: culture.cloned(),
                calendar: configuration.period_calendar(&period)?,
                date_rule: DateRule::parse(&period.rule_date)?,
                observed_rule: observed_rule(&period.rule_observed)?,
                duration_rule: observed_rule(&period.rule_duration)?,
                period,
            }))
        })
        .collect()
}

fn merge_into(dates: &mut DateMap, identified: IdentifiedDate) {
    use std::collections::btree_map::Entry;
    match dates.entry(identified.date) {
        Entry::Vacant(entry) => {
            entry.insert(identified);
        }
        Entry::Occupied(mut entry) => entry.get_mut().merge(&identified),
    }
}

fn join_or_none(names: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let names: Vec<_> = names.into_iter().collect();
    if names.is_empty() {
        return "none".to_owned();
    }
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    names.join(", ")
}
