//! Names of the festivities in five languages, from `data/names.csv`.
//!
//! The country files carry comments and a hand-made layout: they are edited
//! in place, only the `Translations` arrays are rewritten.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::Result;

/// `(country, name)` to the `(language, translation)` pairs; the country is
/// empty for the names shared by all the countries.
struct Glossary {
    names: HashMap<(String, String), Vec<(String, String)>>,
}

impl Glossary {
    fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut lines = text.lines().map(|line| line.split(';').collect::<Vec<_>>());
        let header = lines.next().ok_or("empty glossary")?;
        let mut names = HashMap::new();
        for row in lines {
            if row.len() != header.len() || row[1..].contains(&"") {
                return Err(format!("incomplete line in the glossary: {}", row.join(";")).into());
            }
            let translations = header[2..]
                .iter()
                .zip(&row[2..])
                .map(|(language, name)| (language.to_string(), name.to_string()))
                .collect();
            let key = (row[0].to_owned(), row[1].to_owned());
            if names.insert(key, translations).is_some() {
                return Err(format!("duplicate name in the glossary: {}", row[1]).into());
            }
        }
        Ok(Self { names })
    }

    /// Translations of a name: those of the country, or the shared ones.
    fn get(&self, country: &str, name: &str) -> Option<&Vec<(String, String)>> {
        [country, ""]
            .iter()
            .find_map(|c| self.names.get(&(c.to_string(), name.to_owned())))
    }
}

/// Rewrite the translations of every `date_*.json` file of `directories`.
pub fn fill(glossary: &Path, directories: &[PathBuf]) -> Result<()> {
    let glossary = Glossary::load(glossary)?;
    let mut missing = Vec::new();
    for entry in directories
        .iter()
        .map(fs::read_dir)
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
    {
        let path = entry?.path();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if !(file.starts_with("date_") && file.ends_with(".json")) {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        let filled =
            fill_text(&text, &glossary, &mut missing).map_err(|e| format!("{file}: {e}"))?;
        if filled != text {
            fs::write(&path, filled)?;
            println!("wrote {file}");
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    missing.sort();
    missing.dedup();
    Err(format!(
        "names to add to data/names.csv:\n  {}",
        missing.join("\n  ")
    )
    .into())
}

fn fill_text(text: &str, glossary: &Glossary, missing: &mut Vec<String>) -> Result<String> {
    let root = Parser { text, at: 0 }.value()?;
    let country = match root.get("Country") {
        Some(node) => node.string(text)?,
        None => String::new(),
    };
    let mut edits = Vec::new();
    let regions = root.get("Regions").map_or(&[][..], Node::items);
    for owner in std::iter::once(&root).chain(regions) {
        for period in owner.get("Periods").map_or(&[][..], Node::items) {
            let Some(name) = period.get("Name") else {
                continue;
            };
            let english = name.string(text)?;
            match glossary.get(&country, &english) {
                Some(names) => edits.push(translations_edit(text, period, name, names)?),
                None => missing.push(format!("{english} ({country})")),
            }
        }
    }

    let mut out = text.to_owned();
    edits.sort_by_key(|(range, _): &(Range<usize>, String)| std::cmp::Reverse(range.start));
    for (range, replacement) in edits {
        out.replace_range(range, &replacement);
    }
    Ok(out)
}

/// Replacement of the `Translations` array of a period, or its insertion
/// after the name.
fn translations_edit(
    text: &str,
    period: &Node,
    name: &Node,
    names: &[(String, String)],
) -> Result<(Range<usize>, String)> {
    let current = period.get("Translations");
    let mut all = Vec::new();
    for node in current.map_or(&[][..], Node::items) {
        let part = |key| node.get(key).ok_or("incomplete translation")?.string(text);
        let language = part("Language")?;
        // the other languages, written by hand in the country file, stay first
        if names.iter().all(|(known, _)| *known != language) {
            all.push((language, part("Name")?));
        }
    }
    all.extend_from_slice(names);

    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = text[..name.range.start].rfind('\n').map_or(0, |at| at + 1);
    let indent: String = text[line..]
        .chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .collect();
    let step = if indent.contains('\t') { "\t" } else { "  " };
    let entries: Vec<String> = all
        .iter()
        .map(|(language, name)| {
            let quoted = |s: &str| serde_json::Value::from(s).to_string();
            format!(
                "{indent}{step}{{ \"Language\": {}, \"Name\": {} }}",
                quoted(language),
                quoted(name)
            )
        })
        .collect();
    let separator = format!(",{newline}");
    let array = format!(
        "[{newline}{}{newline}{indent}]",
        entries.join(separator.as_str())
    );
    Ok(match current {
        Some(node) => (node.range.clone(), array),
        None => {
            let end = name.range.end;
            let inserted = format!(",{newline}{indent}\"Translations\": {array}");
            (end..end, inserted)
        }
    })
}

/// A JSON value and its place in the text.
struct Node {
    range: Range<usize>,
    kind: Kind,
}

enum Kind {
    Object(Vec<(String, Node)>),
    Array(Vec<Node>),
    Scalar,
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match &self.kind {
            Kind::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn items(&self) -> &[Node] {
        match &self.kind {
            Kind::Array(items) => items,
            _ => &[],
        }
    }

    fn string(&self, text: &str) -> Result<String> {
        Ok(serde_json::from_str(&text[self.range.clone()])?)
    }
}

/// JSON with comments and trailing commas, as accepted by the loader.
struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// Next significant character, after the spaces, comments and `extra`.
    fn peek(&mut self, extra: &[char]) -> Result<char> {
        loop {
            let rest = self.rest();
            let c = rest.chars().next().ok_or("unexpected end of file")?;
            self.at += if rest.starts_with("//") {
                rest.find('\n').unwrap_or(rest.len())
            } else if rest.starts_with("/*") {
                rest.find("*/").ok_or("unterminated comment")? + 2
            } else if c.is_whitespace() || c == '\u{feff}' || extra.contains(&c) {
                c.len_utf8()
            } else {
                return Ok(c);
            };
        }
    }

    fn value(&mut self) -> Result<Node> {
        let first = self.peek(&[])?;
        let start = self.at;
        let kind = match first {
            '{' => {
                self.at += 1;
                let mut entries = Vec::new();
                while self.peek(&[','])? != '}' {
                    let key = self.value()?.string(self.text)?;
                    self.peek(&[':'])?;
                    entries.push((key, self.value()?));
                }
                self.at += 1;
                Kind::Object(entries)
            }
            '[' => {
                self.at += 1;
                let mut items = Vec::new();
                while self.peek(&[','])? != ']' {
                    items.push(self.value()?);
                }
                self.at += 1;
                Kind::Array(items)
            }
            '"' => {
                let mut escaped = true; // the opening quote
                let length = self.rest().char_indices().find_map(|(at, c)| {
                    let closing = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    closing.then_some(at + 1)
                });
                self.at += length.ok_or("unterminated string")?;
                Kind::Scalar
            }
            _ => {
                let end = |c: char| c.is_whitespace() || ",]}/".contains(c);
                let length = self.rest().find(end).unwrap_or(self.rest().len());
                if length == 0 {
                    return Err(format!("unexpected '{first}' at byte {start}").into());
                }
                self.at += length;
                Kind::Scalar
            }
        };
        Ok(Node {
            range: start..self.at,
            kind,
        })
    }
}
