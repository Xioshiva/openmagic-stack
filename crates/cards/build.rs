//! Lists the files in `data/` and `decks/` so that adding one needs no code change.
use std::{env, fmt::Write, fs, path::Path};

/// A constant with the name and text of every file with this extension.
fn list(out: &mut String, doc: &str, name: &str, dir: &str, extension: &str, full_name: bool) {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join(dir);
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .collect();
    files.sort();
    let _ = writeln!(out, "/// {doc}\npub const {name}: &[(&str, &str)] = &[");
    for f in files {
        println!("cargo:rerun-if-changed={}", f.display());
        let label = if full_name { f.file_name() } else { f.file_stem() };
        let label = label.unwrap().to_str().unwrap();
        let _ = writeln!(out, "    ({label:?}, include_str!({:?})),", f.display().to_string());
    }
    *out += "];\n";
}

fn main() {
    let mut out = String::new();
    list(
        &mut out,
        "File name and content of every bundled set.",
        "SETS",
        "data",
        "json",
        true,
    );
    list(
        &mut out,
        "Name and text list of every ready-made deck. `rules-formats` reads the lists.",
        "DECKS",
        "decks",
        "txt",
        false,
    );
    out += "#[cfg(feature = \"magic\")]\n";
    list(
        &mut out,
        "Code and description of every set of real cards that can be drafted. `rules-draft` reads them.",
        "MAGIC_SETS",
        "data/magic/sets",
        "json",
        false,
    );
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("sets.rs"), out).unwrap();
}
