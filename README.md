# Calendarium

Referential of computed dates: public holidays and observances, driven by one
JSON configuration file per country whose date rules are written in a small
DSL.

Rust port of [gaelgael5/calendarium](https://github.com/gaelgael5/calendarium)
(Python), itself a port of
[Black-Beard-Sdk/Calendarium](https://github.com/Black-Beard-Sdk/Calendarium)
(C#). The JSON configuration format is **unchanged**: the per-country files
are reused as-is and embedded in the library, so the `calendarium` binary is
self-contained.

Try it in the browser: <https://tasty-dandy.github.io/calendarium/> (static
page in French, running the engine compiled to WebAssembly).

## Installation

Download the binary of your platform from the
[releases](https://github.com/tasty-dandy/calendarium/releases), or build it:

```bash
cargo install --git https://github.com/tasty-dandy/calendarium calendarium
```

As a library:

```toml
[dependencies]
calendarium = { git = "https://github.com/tasty-dandy/calendarium", default-features = false }
```

| Feature (default) | Enables |
|---|---|
| `cli` | the `calendarium` binary |
| `http` | loading TOCs and configurations over http(s) |

## Use by code

```rust
use calendarium::chrono::NaiveDate;
use calendarium::{Calendarium, DateKey};

fn main() -> calendarium::Result<()> {
    // engine over the embedded referential
    let cal = Calendarium::bundled()?;

    // all dates of a year for a country ("" = country-level rules)
    for (d, identified) in cal.get_dates(2024, "France", "", DateKey::Actual)? {
        for event in &identified.events {
            println!("{d} {} {} {}", event.name, event.observed, event.free);
        }
    }

    // a specific region (region rules include the country-level ones)
    cal.get_dates(2024, "France", "67", DateKey::Actual)?;

    // every region of the country merged
    cal.get_all_dates(2024, "France", DateKey::Actual)?;

    // one date
    let d = NaiveDate::from_ymd_opt(2024, 7, 14).unwrap();
    cal.get_date(d, "France", None, DateKey::Actual)?;
    assert!(cal.is_free(d, "France", "")?);

    // a sliding window of 60 days
    cal.get_next_dates(d, "France", 60, &[])?;

    // festivities left out because their date is not published yet
    for period in cal.get_unpublished(2028, "Singapore", None)? {
        println!("{} is missing", period.name); // Deepavali
    }

    // index by observed date instead of actual date
    cal.get_dates(2024, "France", "", DateKey::Observed)?;

    Ok(())
}
```

Custom configuration folders are supported with
`Calendarium::from_directory("path/to/countries")`.

## Loading countries from a TOC

Countries can also be loaded on demand from a **table of contents**: a small
text file listing `country;culture;uri`, one per line. Relative URIs resolve
against the TOC's own location, so the same file works over HTTP, from a
mirror, or from a local folder.

```rust,no_run
use calendarium::{Calendarium, Toc, DEFAULT_TOC_URL};

fn main() -> calendarium::Result<()> {
    // everything the TOC lists; a local path works the same way
    let cal = Calendarium::from_toc("https://my-mirror.example.org/countries/toc.txt")?;

    // or pick countries by name or culture code
    let toc = Toc::load(DEFAULT_TOC_URL)?;
    println!("{:?}", toc.countries());
    let mut cal = Calendarium::new(toc.load_countries(["fr-FR", "Germany"])?)?;

    // or add one to a live engine
    cal.add_configuration(toc.load_country("Belgium")?)?;
    Ok(())
}
```

From the command line: `calendarium countries --toc URI`,
`calendarium compute 2025 France --toc URI`.

The repository publishes the TOC in two equivalent flavours, regenerated with
`cargo xtask update-toc` whenever a country is added:

* `data/countries/toc.txt` (`DEFAULT_TOC_URL`) — relative URIs, resolved
  against the TOC location: serve or clone the folder anywhere and it keeps
  working as a self-contained set;
* `data/countries/toc.full.txt` (`DEFAULT_TOC_FULL_URL`) — absolute
  raw-GitHub URLs: copy this single file anywhere and its entries still point
  at this repository.

The referential is embedded in the library anyway — the TOC is for fetching
configurations newer than your build, or for serving your own curated set.

## Command line

```bash
# list the available country configurations
calendarium countries

# compute the dates of a year (table output)
calendarium compute 2024 France

# CSV output, same format as the original C# console
calendarium compute 2024 France --csv output.csv

# several years, one region only
calendarium compute 2024 France --years 2 --region 67

# festivities of one date
calendarium show 2024-07-14 France

# list the computed-date functions usable as [NAME] in rules
calendarium functions
```

Add `--all` to also load the unverified configurations (see
[Data tiers](#data-tiers)), or `--data DIR` to load your own folder.

Exit codes: `0` success, `1` no festivity on the date given to `show`, `2`
error.

## Configuration format

One JSON file per country, named `date_<Country>.json` (`//` comments and
trailing commas are tolerated, as with the original Json.NET loader):

```json
{
  "Country": "Poland",
  "Culture": "pl",
  "Calendar": "Gregorian",
  "Regions": [ { "Key": "", "Periods": [], "From": null } ],
  "Periods": [
    {
      "Name": "Fat Thursday",
      "RuleDate": "([EASTER]) - 52",
      "RuleObserved": null,
      "RuleDuration": null,
      "Free": false,
      "Translations": [
        { "Language": "English", "Name": "Fat Thursday" },
        { "Language": "French", "Name": "Jeudi gras" },
        { "Language": "Spanish", "Name": "Jueves Lardero" },
        { "Language": "German", "Name": "Fetter Donnerstag" },
        { "Language": "Italian", "Name": "Giovedì grasso" }
      ],
      "Tags": [],
      "YearStart": 2014
    }
  ]
}
```

* **Country** – key used to query the engine.
* **Calendar** – default calendar of the file; can be overridden per period.
* **Regions** – sub-country rule sets. A region inherits every country-level
  period, plus its own; one of the same `Name` replaces the country-level
  one. `From` additionally copies the periods of another
  region of the same country (France: regions `57` and `68` copy region `67`).
* **Periods** – the date rules:
  * **Name** – English name (by convention);
  * **RuleDate** – rule computing the date (see below);
  * **RuleObserved** – rule computing the *observed* date when it differs
    from the actual date (e.g. a holiday falling on a weekend);
  * **RuleDuration** – rule computing the end date of a multi-day festivity;
  * **Free** – whether the day is non-worked;
  * **Optional** – `true` for a free day that employers may choose not to
    give; when absent, a free day is mandatory;
  * **YearStart** / **YearEnd** – inclusive year bounds of the festivity
    (`YearFrom` is accepted as an alias of `YearStart`);
  * **Translations** – the name in English, French, Spanish, German and
    Italian, and possibly in the language of the country. The five come from
    `data/names.csv`, where a line with a country gives the official name used
    there: edit that file, then run `cargo xtask fill-names`;
  * **Tags**, **Culture** – metadata carried to the events.
* **Defaults** – comma-separated names of shared `date_<Name>.Default.json`
  configurations whose periods are imported (tagged with the default's name).

## Rules

A `RuleDate` is evaluated for a calendar year and produces one or more dates:

| Rule | Meaning |
|---|---|
| `"12-25"` | month 12, day 25, in the period's calendar |
| `"[EASTER]"` | a named computed date (see below) |
| `"([EASTER]) + 39"` | 39 days after Easter Sunday (Ascension) |
| `"([EASTER]) - 2"` | 2 days before Easter Sunday (Good Friday) |
| `"((11-23) - 1) << WEDNESDAY"` | first Wednesday on or before 22 November |
| `"(1-1) >> MONDAY"` | first Monday on or after 1 January |
| `"*MONDAY"` | every Monday of the year |

`>>` / `<<` move forward / backward to the given weekday and **stay in
place** when the date already falls on it.

A `RuleObserved` transforms a single date, usually behind a weekday
condition:

| Rule | Meaning |
|---|---|
| `"? (SATURDAY \| SUNDAY) : >> MONDAY"` | moved to next Monday when on a weekend |
| `"? SUNDAY : >> MONDAY"` | moved to next Monday when on a Sunday |
| `"? (FRIDAY \| SATURDAY) : >> SUNDAY"` | for Friday–Saturday weekends |

### Named computed dates

Available in any rule as `[NAME]`:

| Function | Computes |
|---|---|
| `[EASTER]` | Western Easter Sunday (Meeus/Jones/Butcher) |
| `[ORTHODOX_EASTER]` | Orthodox Easter Sunday (Julian computus, Gregorian date) |
| `[PASSOVER]` | Pesach I — 15 Nisan |
| `[ROSH_HASHANAH]` | 1 Tishri |
| `[YOM_KIPPUR]` | 10 Tishri |
| `[HANUKKAH]` | first day — 25 Kislev |
| `[VERNAL_EQUINOX_JAPAN]` | Shunbun no hi (official arithmetic formula, 1980–2099) |
| `[AUTUMNAL_EQUINOX_JAPAN]` | Shubun no hi (official arithmetic formula, 1980–2099) |
| `[MATARIKI]` | New Zealand gazetted Matariki dates (2022–2030) |
| `[JUNE_SOLSTICE_CHILE]` | Chilean Indigenous Peoples' Day (law 21.357 solstice dates) |
| `[QINGMING]` | Qingming festival — solar term at 15° (UTC+8) |
| `[DONGZHI]` | East Asian winter solstice festival (UTC+8) |
| `[DEEPAVALI]` | Gazetted Deepavali dates (2020–2027) |
| `[MAKHA_BUCHA]` / `[VISAKHA_BUCHA]` / `[ASARNHA_BUCHA]` | Thai Buddhist holidays, gazetted dates (2020–2027) |

The gazetted dates are published by the authorities year after year. After the
last known year the festivity is left out of the results, and
`Calendarium::get_unpublished` (a warning on the command line) tells which ones
are missing. The `YearEnd` of such a period is the last year of its table; an
earlier `YearEnd` means that the festivity was abolished.

The registry is extensible:

```rust
use calendarium::{chrono::NaiveDate, register_function};

register_function("MIDSUMMER", |year| {
    Ok(NaiveDate::from_ymd_opt(year, 6, 24).into_iter().collect())
});
```

## Calendars

Rules can be expressed in a non-Gregorian calendar (`"Calendar"` at file or
period level); results are always returned as Gregorian dates. Supported:

* `Gregorian` (and `Default`), `Julian`;
* `Hebrew` — arithmetic Hebrew calendar (months numbered 1 = Nisan,
  7 = Tishri, 13 = Adar II in leap years);
* `Hijri` and `UmAlQura` — tabular (civil) Islamic calendar, the same
  arithmetic family as .NET's `HijriCalendar`. For `UmAlQura` this
  approximates the Saudi lookup-table calendar: observed dates may differ by
  one day;
* `Chinese`, `KoreanLunisolar`, `VietnameseLunisolar` — astronomical
  Chinese lunisolar calendar (`calendarium::chinese`: Meeus new moons and
  solar terms, winter-solstice anchored months, no-zhōngqì leap months),
  computed at the national meridian (UTC+8 / UTC+9 / UTC+7) — which
  reproduces, for instance, Tết 2007 falling one day before the Chinese
  New Year;
* `Persian` — arithmetic Jalaali calendar;
* `ThaiBuddhist`, `Taiwan`, `Korean` — Gregorian with a year offset.

For a non-Gregorian period, the engine evaluates the rule for **every**
calendar year overlapping the requested Gregorian year and clips the results
to that year, so festivities near both ends of the Gregorian year are
produced exactly once.

## Observed day vs. public holiday

Each computed event carries both dates:

* `event.date` — the actual (legal) date of the festivity;
* `event.observed` — the date it is observed (`RuleObserved`), equal to
  `event.date` when no rule applies;
* `event.free` — whether the festivity grants a non-working day;
* `event.optional` — whether employers may choose not to give that day;
* `event.is_shifted()` — `true` when the two differ.

**Rule: the non-working day of a free festivity is its observed date.**
When nothing shifts the observance, observed and actual dates are the same
day and the distinction is invisible. When a `RuleObserved` shifts it (a
holiday falling on a weekend observed the following Monday), the actual date
keeps the identity of the festivity — name, translations, tags — but the day
off is the observed date. This matches the referential's documented intent
("the observed date is the free day") and the legal practice of the
countries using such rules.

Concretely:

* `event.is_free_on(d)` — `true` only when `d` is the event's observed date
  and the festivity is free;
* `identified.free()` and `Calendarium::is_free(d, country, region)` follow the same
  rule (a festivity shifted away from `d` does not make `d` free);
* `get_dates` / `get_date` with `DateKey::Observed` index
  events by observed day, including observances shifted in from an adjacent
  year (a 31 December holiday observed the following Monday appears in
  January of the next year);
* `event.is_mandatory_on(d)`, `identified.mandatory()` and
  `Calendarium::is_mandatory(d, country, region)` do the same without the
  optional holidays: in Macao, 20 public holidays are free, and 10 of them
  bind every employer;
* weekends themselves are not modelled: `is_free` only reflects
  festivity-driven days off.

## Data tiers

* `data/countries/` — 110 countries, each compared with an official source,
  named in the `Url` of its file, and pinned by a golden snapshot in
  `tests/golden/`. Their official lists are written by hand in
  `tests/official/<Country>.txt` or `tests/legal_holidays.rs`. Where a list
  says `# read: search`, the official site refuses automated reading: its text
  was seen through search results only, and the notes give the doubts left.
* `data/countries/not_checked/` — the configurations without an official
  source (currently Equatorial Guinea); they load only with
  `Calendarium::bundled_with_not_checked()` or the CLI flag `--all`.

Dates on the tabular Islamic calendar are tagged in the files: countries
following actual moon sighting can differ by one day.

## Validating the referential

Every country file is validated by the test suite, in layers:

1. **Structure** (`tests/referential.rs`) — for each of the ~110
   files: metadata (strict for the verified tier), region
   consistency, every rule parses, calendars resolve, and a `[FUNCTION]`
   rule must run on a year-stable calendar.
2. **Evaluation invariants** — every file is evaluated over 2000–2030:
   no error, dates clipped to the requested year, observed day within a
   week of the actual day, and no dead rule (each period produces its dates
   in every year it applies to; lunar-calendar periods may skip around the
   Gregorian year boundary and are checked over two-year windows).
3. **Official lists** (`tests/official/`, `tests/legal_holidays.rs`) — the
   days off, region by region, copied from the official sources, with the
   optional ones.
4. **Names** (`tests/names.rs`) — every festivity has its name in five
   languages, and every country its source.
5. **Golden snapshots** (`tests/golden/<Country>.csv`, `tests/golden.rs`)
   — the business truth. A golden file is the human-reviewed output of a
   country for pinned years; the suite recomputes and compares exactly.
   Code cannot know that Bastille Day is correct: the review of the golden
   diff against official sources is what certifies a country.

To (re)generate a golden file:

```bash
cargo xtask update-golden France          # one country
cargo xtask update-golden --all-checked   # the whole verified tier
```

**Promoting a country from `not_checked` to verified:**

1. review and fix its `date_<Country>.json` against official sources and
   write its official list in `tests/official/`;
2. move the file from `data/countries/not_checked/` to `data/countries/`;
3. generate its golden file (`cargo xtask update-golden`) and review every
   line of it — `cargo xtask review-country <Country>` prints the rules next
   to the computed dates;
4. regenerate the TOCs (`cargo xtask update-toc`);
5. commit everything — from then on, any change in its computed dates breaks CI.

The gazetted tables (Matariki, Deepavali, Thai Bucha days) must be extended by
hand as new dates are published: `cargo xtask check-gazetted-tables` fails when
one no longer covers next year. A monthly workflow runs it and opens an issue.

## Differences from the Python version

Computed dates and CLI output are the same, except for the optional holidays
and the region rule below. The API follows Rust conventions:

| Python | Rust |
|---|---|
| `Calendarium.bundled(include_not_checked=True)` | `Calendarium::bundled_with_not_checked()` |
| `key="date"` / `key="observed"` | `DateKey::Actual` / `DateKey::Observed` |
| `get_calendar("Hebrew")` | `"Hebrew".parse::<Calendar>()` or `Calendar::Hebrew` |
| `parse_date_rule(s)` / `parse_observed_rule(s)` | `DateRule::parse(s)` / `ObservedRule::parse(s)` |
| `Calendarium.from_toc(toc, countries=[...])` | `Calendarium::new(Toc::load(toc)?.load_countries([...])?)` |
| `loader.loads(text)` | `parse_configuration(text, source)` |
| exceptions | `calendarium::Error` |
| `scripts/*.py` | `cargo xtask <task>` |

* The country files are embedded in the binary: there is no
  `bundled_data_path()`.
* Every error of the CLI is reported as `error: ...` with exit code 2 (some
  were Python tracebacks).
* A region period replaces the country-level one of the same `Name`; the
  Python version keeps both, so a national holiday that a region does not give
  (Victoria Day in New Brunswick) stays free there.
* `add_configuration` leaves the engine unchanged when the configuration is
  invalid.

## Development

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

### Static page

The page lives in `web/`: `web/src/lib.rs` is the engine's WebAssembly
interface, `web/site/` the HTML, CSS and JavaScript. To build it into
`target/www/`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version 0.2.131  # same as web/Cargo.toml
cargo xtask build-site
```

Serve that folder over HTTP to try it (`file://` does not load WebAssembly).
`.github/workflows/pages.yml` publishes it on GitHub Pages at each push on the
`dev` branch.

## Delivery

* `dev`: each push publishes the static page (`pages.yml`);
* `main`: each push creates a GitHub release `v<version>-build.<n>` with the
  binaries for Linux and Windows, then macOS as soon as a runner is free
  (`package.yml`), and publishes the crate on crates.io if its version is new
  (`release.yml`).

## Releasing to crates.io

Bump `version` in `Cargo.toml` (and run `cargo check` to update `Cargo.lock`),
then deliver to `main`: `.github/workflows/release.yml` publishes the crate when
its version is not on crates.io yet, and does nothing otherwise. It can also be
run from the **Actions** tab on `main`.

The workflow uses the `CARGO_REGISTRY_TOKEN` secret of the GitHub environment
`crates-io` when there is one. Without it, it uses crates.io **trusted
publishing** (no stored token), registered in the settings of the crate with
repository `tasty-dandy/calendarium`, workflow `release.yml` and environment
`crates-io`.

## License

MIT — see [LICENSE](LICENSE).
