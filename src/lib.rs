//! Referential of computed dates (public holidays and observances).
//!
//! Every country is described by a JSON configuration file whose date rules
//! are written in a small DSL (`"12-25"`, `"[EASTER] + 39"`,
//! `"? (SATURDAY | SUNDAY) : >> MONDAY"`). The files are embedded in the
//! library.
//!
//! ```
//! use calendarium::{Calendarium, DateKey};
//!
//! let cal = Calendarium::bundled()?;
//! for (date, identified) in cal.get_dates(2024, "France", "", DateKey::Actual)? {
//!     for event in &identified.events {
//!         println!("{date} {} {} {}", event.name, event.observed, event.free);
//!     }
//! }
//! # Ok::<(), calendarium::Error>(())
//! ```

mod calendars;
pub mod chinese;
mod easter;
mod engine;
mod error;
mod functions;
mod loader;
mod models;
mod rules;
pub mod snapshot;
mod toc;

/// Re-exported because dates are part of the API.
pub use chrono;

pub use calendars::{julian_to_gregorian, Calendar};
pub use easter::{easter_date, orthodox_easter_date};
pub use engine::{Calendarium, DateKey, DateMap};
pub use error::{Error, Result};
pub use functions::{gazetted_coverage, register_function, registered_functions};
pub use loader::{load_bundled, load_directory, load_file, parse_configuration};
pub use models::{CountryConfiguration, EventDate, IdentifiedDate, Period, Region, Translation};
pub use rules::{DateRule, ObservedRule};
pub use toc::{Toc, TocEntry, DEFAULT_TOC_FULL_URL, DEFAULT_TOC_URL};

/// Compiles the examples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
