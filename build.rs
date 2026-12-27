//! Embeds the country files of `data/countries/` in the library.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("data/countries");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=data/countries");

    let mut code = String::new();
    embed(&mut code, "CHECKED", &root);
    embed(&mut code, "NOT_CHECKED", &root.join("not_checked"));

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("bundled.rs");
    fs::write(out, code).unwrap();
}

/// Emit `static NAME: &[(file name, content)]`, sorted by file name.
fn embed(code: &mut String, name: &str, directory: &Path) {
    let mut files: Vec<PathBuf> = fs::read_dir(directory)
        .unwrap_or_else(|e| panic!("{}: {e}", directory.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let file = path.file_name().unwrap().to_string_lossy();
            file.starts_with("date_") && file.ends_with(".json")
        })
        .collect();
    files.sort();

    writeln!(code, "static {name}: &[(&str, &str)] = &[").unwrap();
    for path in files {
        let file = path.file_name().unwrap().to_str().unwrap();
        let path = path.to_str().unwrap();
        writeln!(code, "    ({file:?}, include_str!({path:?})),").unwrap();
    }
    writeln!(code, "];").unwrap();
}
