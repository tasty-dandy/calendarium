//! Maintenance tasks of the referential, run with `cargo xtask <task>`.
//!
//! They read the files of `data/countries/`, not the copy embedded in the
//! library.

mod names;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use calendarium::snapshot::snapshot_rows;
use calendarium::{gazetted_coverage, load_directory, Calendarium, CountryConfiguration};
use chrono::Datelike;
use clap::Parser;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const GOLDEN_YEARS: [i32; 3] = [2024, 2025, 2026];

/// Address of `data/countries/` on the repository's main branch.
const BASE_URL: &str =
    "https://raw.githubusercontent.com/tasty-dandy/calendarium/main/data/countries/";

/// Maintenance tasks of the referential.
#[derive(Parser)]
#[command(name = "cargo xtask")]
enum Task {
    /// Check that the gazetted tables still cover the near future
    ///
    /// The referential embeds hand-maintained tables of officially gazetted
    /// dates (Matariki, Deepavali, the Thai Bucha days). This task fails,
    /// listing what needs attention, when a table no longer covers next year.
    CheckGazettedTables,
    /// Print a country's rules and computed dates, for verification review
    ReviewCountry {
        country: String,
        #[arg(default_values_t = GOLDEN_YEARS)]
        years: Vec<i32>,
    },
    /// Regenerate the golden snapshot files under tests/golden/
    ///
    /// A golden file is the human-reviewed reference output of a country.
    /// After regenerating, review the diff against official sources before
    /// committing -- the review is what makes a country "verified".
    UpdateGolden {
        /// Countries to regenerate (default: refresh the existing files)
        countries: Vec<String>,
        /// Regenerate every country of the verified tier
        #[arg(long, conflicts_with = "countries")]
        all_checked: bool,
    },
    /// Write the names of data/names.csv in the country files
    ///
    /// Every festivity gets its name in the five languages of the glossary; a
    /// line with a country is the official name used there. The names in other
    /// languages, written in the country files, are kept.
    FillNames,
    /// Regenerate the TOCs of the verified countries
    ///
    /// Writes toc.txt (URIs relative to the TOC location) and toc.full.txt
    /// (absolute URLs pointing at this repository).
    UpdateToc,
    /// Build the static page of web/ into target/www/
    ///
    /// Requires the wasm32-unknown-unknown target and the wasm-bindgen CLI, in
    /// the version pinned by web/Cargo.toml.
    BuildSite,
}

fn main() -> ExitCode {
    let result = match Task::parse() {
        Task::CheckGazettedTables => return check_gazetted_tables(),
        Task::ReviewCountry { country, years } => review_country(&country, &years),
        Task::UpdateGolden {
            countries,
            all_checked,
        } => update_golden(countries, all_checked),
        Task::FillNames => names::fill(
            &root().join("data/names.csv"),
            &[data_directory(), data_directory().join("not_checked")],
        ),
        Task::UpdateToc => update_toc(),
        Task::BuildSite => build_site(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the repository")
}

fn data_directory() -> PathBuf {
    root().join("data/countries")
}

fn checked() -> Result<Vec<CountryConfiguration>> {
    Ok(load_directory(data_directory(), false)?)
}

/// Engine over the verified and unverified tiers.
fn engine() -> Result<Calendarium> {
    let mut configurations = checked()?;
    for extra in load_directory(data_directory().join("not_checked"), false)? {
        if configurations.iter().all(|c| c.country != extra.country) {
            configurations.push(extra);
        }
    }
    Ok(Calendarium::new(configurations)?)
}

fn check_gazetted_tables() -> ExitCode {
    // every table must cover next year: the margin that leaves time to extend
    // it before users ask for dates it cannot produce
    let horizon = chrono::Local::now().year() + 1;
    println!("Gazetted tables coverage (must reach {horizon}):");
    let mut stale = Vec::new();
    for (name, (first, last)) in gazetted_coverage() {
        let status = if last >= horizon { "OK" } else { "EXTEND" };
        println!("  [{name}] {first}-{last}  {status}");
        if last < horizon {
            stale.push((name, last));
        }
    }

    if stale.is_empty() {
        println!("All gazetted tables cover the horizon.");
        return ExitCode::SUCCESS;
    }

    println!("\nTables to extend with newly gazetted dates:");
    for (name, last) in stale {
        println!("  - [{name}] ends in {last}");
    }
    println!(
        "
How to extend:
  1. add the official dates to the table in src/functions.rs;
  2. raise the matching YearEnd bounds in the country files
     (a test enforces that they stay in sync);
  3. regenerate the goldens of the affected countries:
     cargo xtask update-golden New_Zealand Singapore Malaysia \\
         Trinidad_and_Tobago Thailand

Also worth a periodic look: the decree-based days that are not encoded
(China State Council arrangement, Thai Cabinet substitutes, Vietnam Tet
decree)."
    );
    ExitCode::FAILURE
}

fn review_country(country: &str, years: &[i32]) -> Result<()> {
    let cal = engine()?;
    let configuration = cal
        .configuration(country)
        .ok_or_else(|| format!("unknown country '{country}'"))?;

    println!(
        "# {}  culture={}  calendar={}  file={}",
        configuration.country,
        configuration.culture.as_deref().unwrap_or_default(),
        configuration.calendar.as_deref().unwrap_or("Default"),
        configuration.source_file.as_deref().unwrap_or_default(),
    );
    println!("## periods");
    for p in &configuration.periods {
        let free = if p.free { "free" } else { "WORKED" };
        print!("  {:42} {:28} {free}", p.name, p.rule_date);
        if p.optional {
            print!("  optional");
        }
        if let Some(calendar) = &p.calendar {
            print!("  cal={calendar}");
        }
        if let Some(rule) = &p.rule_observed {
            print!("  obs='{rule}'");
        }
        if p.year_start.is_some() || p.year_end.is_some() {
            let bound = |year: Option<i32>| year.map(|y| y.to_string()).unwrap_or_default();
            print!("  [{}..{}]", bound(p.year_start), bound(p.year_end));
        }
        println!();
    }
    println!("## computed");
    for row in snapshot_rows(&cal, country, years.iter().copied())? {
        println!("  {row}");
    }
    Ok(())
}

fn update_golden(mut countries: Vec<String>, all_checked: bool) -> Result<()> {
    let directory = root().join("tests/golden");
    let cal = engine()?;

    if all_checked {
        countries = checked()?.into_iter().map(|c| c.country).collect();
    } else if countries.is_empty() {
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "csv") {
                countries.extend(path.file_stem().map(|s| s.to_string_lossy().into_owned()));
            }
        }
        countries.sort();
    }

    let years = GOLDEN_YEARS.map(|y| y.to_string()).join(",");
    for country in countries {
        let mut lines = vec![
            "# Calendarium golden snapshot -- human-reviewed reference output".to_owned(),
            format!("# country: {country}"),
            format!("# years: {years}"),
            format!("# regenerate: cargo xtask update-golden {country}"),
            "date;name;observed;free;regions".to_owned(),
        ];
        lines.extend(snapshot_rows(&cal, &country, GOLDEN_YEARS)?);
        write_lines(&directory.join(format!("{country}.csv")), &lines)?;
    }
    Ok(())
}

fn update_toc() -> Result<()> {
    let mut configurations = checked()?;
    configurations.sort_by(|a, b| a.country.cmp(&b.country));

    let header = |note: &str| {
        vec![
            "# Calendarium table of contents -- verified country configurations.".to_owned(),
            "# Format: country;culture;uri".to_owned(),
            "# Regenerate with: cargo xtask update-toc".to_owned(),
            format!("# ({note})"),
        ]
    };
    let mut relative = header("relative URIs resolve against this file");
    let mut absolute = header("absolute URLs point at the repository's main branch");
    for configuration in &configurations {
        let country = &configuration.country;
        let culture = configuration.culture.as_deref().unwrap_or_default();
        let file = Path::new(configuration.source_file.as_deref().unwrap_or_default())
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        relative.push(format!("{country};{culture};{file}"));
        absolute.push(format!("{country};{culture};{BASE_URL}{file}"));
    }

    write_lines(&data_directory().join("toc.txt"), &relative)?;
    write_lines(&data_directory().join("toc.full.txt"), &absolute)
}

fn build_site() -> Result<()> {
    let target = root().join("target");
    let site = target.join("www");
    let web = "calendarium-web";

    run(Command::new(env!("CARGO"))
        .current_dir(root())
        .args(["build", "--locked", "--package", web, "--profile", "site"])
        .args(["--target", "wasm32-unknown-unknown", "--target-dir"])
        .arg(&target))?;

    if site.exists() {
        fs::remove_dir_all(&site)?;
    }
    fs::create_dir_all(&site)?;
    for entry in fs::read_dir(root().join("web/site"))? {
        let entry = entry?;
        fs::copy(entry.path(), site.join(entry.file_name()))?;
    }
    run(Command::new("wasm-bindgen")
        .args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(site.join("pkg"))
        .arg(target.join("wasm32-unknown-unknown/site/calendarium_web.wasm")))?;
    println!("wrote {}", site.display());
    Ok(())
}

fn run(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(|e| format!("{program}: {e}"))?;
    if !status.success() {
        return Err(format!("{program} failed: {status}").into());
    }
    Ok(())
}

fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    fs::write(path, lines.join("\n") + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    println!("wrote {}", path.strip_prefix(root())?.display());
    Ok(())
}
