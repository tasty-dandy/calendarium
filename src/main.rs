//! Command line interface.
//!
//! ```text
//! calendarium countries
//! calendarium compute 2024 France
//! calendarium compute 2024 France --region 67 --csv output.csv
//! calendarium show 2024-07-14 France
//! ```

use std::error::Error;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use calendarium::chrono::{Datelike, NaiveDate};
use calendarium::snapshot::{dedupe_events, RegionalEvent};
use calendarium::{registered_functions, Calendarium, DateKey, EventDate};
use clap::{Args, Parser, Subcommand};

type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;

/// Referential of computed dates (public holidays and observances).
#[derive(Parser)]
#[command(name = "calendarium", version, infer_long_args = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the available country configurations
    #[command(infer_long_args = true)]
    Countries {
        #[command(flatten)]
        source: Source,
    },
    /// Compute the dates of one or more years
    #[command(infer_long_args = true)]
    Compute(Compute),
    /// Show the festivities of one date
    #[command(infer_long_args = true)]
    Show(Show),
    /// List the computed-date functions usable as [NAME]
    #[command(infer_long_args = true)]
    Functions {
        #[command(flatten)]
        _source: Source,
    },
}

#[derive(Args)]
struct Source {
    /// Load configurations from DIR instead of the bundled referential
    #[arg(long, value_name = "DIR")]
    data: Option<PathBuf>,
    /// Load configurations from a TOC file (http(s) URL, file:// URI or local path)
    #[arg(long, value_name = "URI")]
    toc: Option<String>,
    /// Also load the unverified (not_checked) configurations
    #[arg(long)]
    all: bool,
}

#[derive(Args)]
struct Compute {
    /// First (Gregorian) year to compute
    year: i32,
    /// Countries to compute (default: all)
    country: Vec<String>,
    /// Number of years to compute
    #[arg(long, value_name = "N", default_value_t = 1)]
    years: u16,
    /// Restrict to one region key (default: merge all regions)
    #[arg(long)]
    region: Option<String>,
    /// Write a CSV file (same format as the original C# version)
    #[arg(long, value_name = "FILE")]
    csv: Option<PathBuf>,
    #[command(flatten)]
    source: Source,
}

#[derive(Args)]
struct Show {
    /// Date, format YYYY-MM-DD
    #[arg(value_parser = parse_date)]
    date: NaiveDate,
    /// Country name
    country: String,
    /// Region key (default: search all regions)
    #[arg(long)]
    region: Option<String>,
    #[command(flatten)]
    source: Source,
}

fn parse_date(text: &str) -> Result<NaiveDate, String> {
    let parts: Vec<&str> = text.split('-').collect();
    match parts[..] {
        [year, _, _] if year.len() == 4 => NaiveDate::parse_from_str(text, "%Y-%m-%d").ok(),
        _ => None,
    }
    .ok_or_else(|| "expected YYYY-MM-DD".to_owned())
}

impl Source {
    fn load(&self) -> calendarium::Result<Calendarium> {
        if let Some(toc) = &self.toc {
            Calendarium::from_toc(toc)
        } else if let Some(directory) = &self.data {
            Calendarium::from_directory(directory)
        } else if self.all {
            Calendarium::bundled_with_not_checked()
        } else {
            Calendarium::bundled()
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut out = BufWriter::new(io::stdout().lock());
    let result = run(cli.command, &mut out).and_then(|code| {
        out.flush()?;
        Ok(code)
    });
    match result {
        Ok(code) => code,
        // the reader (`| head`) has seen enough
        Err(error) if is_broken_pipe(&*error) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

fn is_broken_pipe(error: &(dyn Error + 'static)) -> bool {
    error
        .downcast_ref::<io::Error>()
        .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
}

fn run(command: Command, out: &mut impl Write) -> Result<ExitCode> {
    match command {
        Command::Countries { source } => countries(&source, out),
        Command::Compute(args) => compute(&args, out),
        Command::Show(args) => show(&args, out),
        Command::Functions { .. } => {
            for name in registered_functions() {
                writeln!(out, "[{name}]")?;
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn countries(source: &Source, out: &mut impl Write) -> Result<ExitCode> {
    let cal = source.load()?;
    for country in cal.countries() {
        write!(out, "{country}")?;
        if let Some(configuration) = cal.configuration(country) {
            if let Some(culture) = &configuration.culture {
                write!(out, "  culture={culture}")?;
            }
            match configuration.calendar.as_deref() {
                None | Some("Gregorian") => {}
                Some(calendar) => write!(out, "  calendar={calendar}")?,
            }
        }
        let regions = cal.regions(country);
        if !regions.is_empty() {
            write!(out, "  regions={}", regions.join(","))?;
        }
        writeln!(out)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn compute(args: &Compute, out: &mut impl Write) -> Result<ExitCode> {
    let cal = args.source.load()?;
    let countries = if args.country.is_empty() {
        cal.countries()
    } else {
        args.country.iter().map(String::as_str).collect()
    };

    let mut events: Vec<Arc<EventDate>> = Vec::new();
    let mut unpublished = Vec::new();
    for country in countries {
        for year in args.year..args.year.saturating_add(args.years.into()) {
            let dates = match &args.region {
                Some(region) => cal.get_dates(year, country, region, DateKey::Actual)?,
                None => cal.get_all_dates(year, country, DateKey::Actual)?,
            };
            events.extend(dates.into_values().flat_map(|identified| identified.events));
            unpublished.extend(unpublished_note(
                &cal,
                year,
                country,
                args.region.as_deref(),
            )?);
        }
    }
    for note in unpublished {
        eprintln!("{note}");
    }
    let rows = dedupe_events(&events);

    if let Some(path) = &args.csv {
        write_csv(path, &rows).map_err(|e| format!("{}: {e}", path.display()))?;
        writeln!(out, "{} dates written to {}", rows.len(), path.display())?;
        return Ok(ExitCode::SUCCESS);
    }

    for RegionalEvent { event, regions } in &rows {
        write!(out, "{}  {}", event.date, event.name)?;
        if event.is_shifted() {
            write!(out, "  observed {}", event.observed)?;
        }
        let free = match (event.free, event.optional) {
            (true, true) => "free, optional",
            (true, false) => "free",
            (false, _) => "worked",
        };
        write!(out, "  ({}, {free})", event.country)?;
        if !regions.is_empty() {
            write!(out, "  [{}]", regions.join(","))?;
        }
        writeln!(out)?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Warning about the festivities left out of a year, printed on the standard
/// error output so that the results stay the same.
fn unpublished_note(
    cal: &Calendarium,
    year: i32,
    country: &str,
    region: Option<&str>,
) -> calendarium::Result<Option<String>> {
    let missing = cal.get_unpublished(year, country, region)?;
    let names: Vec<&str> = missing.iter().map(|period| period.name.as_str()).collect();
    Ok((!names.is_empty()).then(|| {
        let names = names.join(", ");
        format!("warning: {country} {year}: date not published yet: {names}")
    }))
}

/// Same columns and formats as the `compute` command of the original C#
/// console.
fn write_csv(path: &Path, rows: &[RegionalEvent]) -> io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    let header = "Name;StartDate;EndDate;ObservedDate;Country;Culture;Free;Calendar";
    write!(file, "{header}\r\n")?;
    for RegionalEvent { event, .. } in rows {
        let day = |d: NaiveDate| d.format("%d/%m/%Y").to_string();
        let fields = [
            event.name.clone(),
            format!("{} 00:00:00", day(event.date)),
            event.date_end.map(day).unwrap_or_default(),
            day(event.observed),
            event.country.clone(),
            event.culture.clone().unwrap_or_default(),
            event.free.to_string(),
            event.calendar.to_string(),
        ];
        write!(file, "{}\r\n", fields.map(csv_field).join(";"))?;
    }
    file.flush()
}

fn csv_field(text: String) -> String {
    if text.contains([';', '"', '\r', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn show(args: &Show, out: &mut impl Write) -> Result<ExitCode> {
    let cal = args.source.load()?;
    let d = args.date;
    let events = |key| -> calendarium::Result<Vec<RegionalEvent>> {
        let identified = cal.get_date(d, &args.country, args.region.as_deref(), key)?;
        Ok(dedupe_events(
            &identified.map(|i| i.events).unwrap_or_default(),
        ))
    };
    let actual = events(DateKey::Actual)?;
    let mut shifted_in = events(DateKey::Observed)?;
    shifted_in.retain(|row| row.event.is_shifted());
    if let Some(note) = unpublished_note(&cal, d.year(), &args.country, args.region.as_deref())? {
        eprintln!("{note}");
    }

    if actual.is_empty() && shifted_in.is_empty() {
        writeln!(out, "{d}: no festivity for {}", args.country)?;
        return Ok(ExitCode::FAILURE);
    }

    let free = |event: &EventDate| {
        if event.is_mandatory_on(d) {
            "free"
        } else if event.is_free_on(d) {
            "free, optional"
        } else {
            "worked"
        }
    };
    let region = |regions: &[String]| match regions {
        [] => String::new(),
        regions => format!(" [{}]", regions.join(",")),
    };
    for RegionalEvent { event, regions } in &actual {
        let note = if event.is_shifted() {
            format!(", observed {}", event.observed)
        } else {
            String::new()
        };
        let (name, free, region) = (&event.name, free(event), region(regions));
        writeln!(out, "{d}: {name} ({free}{note}){region}")?;
    }
    for RegionalEvent { event, regions } in &shifted_in {
        let (name, free, region) = (&event.name, free(event), region(regions));
        let date = event.date;
        writeln!(
            out,
            "{d}: {name} observed ({free}, actual date {date}){region}"
        )?;
    }
    Ok(ExitCode::SUCCESS)
}
