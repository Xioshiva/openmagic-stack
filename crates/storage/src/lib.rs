//! Keeps named texts, such as saves, replays and decks. The engine never
//! needs this; it is here so that programs can swap where things are kept.
//!
//! Entries live in collections: `("decks", "My first deck")`. Any name works
//! in every storage.

use serde::{de::DeserializeOwned, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

/// Suggested collection names.
pub const DECKS: &str = "decks";
pub const SAVES: &str = "saves";
pub const REPLAYS: &str = "replays";

pub trait Storage {
    /// Creates or replaces an entry.
    fn save(&mut self, collection: &str, name: &str, text: &str) -> Result<(), String>;
    /// `None` if there is no such entry.
    fn load(&self, collection: &str, name: &str) -> Result<Option<String>, String>;
    /// Names in alphabetical order. An unknown collection is empty.
    fn list(&self, collection: &str) -> Result<Vec<String>, String>;
    /// Whether there was something to delete.
    fn delete(&mut self, collection: &str, name: &str) -> Result<bool, String>;
}

/// Saves anything serde can write, as JSON.
pub fn save_json<T: Serialize>(s: &mut dyn Storage, collection: &str, name: &str, value: &T) -> Result<(), String> {
    s.save(
        collection,
        name,
        &serde_json::to_string(value).map_err(|e| e.to_string())?,
    )
}

pub fn load_json<T: DeserializeOwned>(s: &dyn Storage, collection: &str, name: &str) -> Result<Option<T>, String> {
    let Some(text) = s.load(collection, name)? else {
        return Ok(None);
    };
    let value = serde_json::from_str(&text).map_err(|e| format!("{collection}/{name}: {e}"))?;
    Ok(Some(value))
}

/// Forgets everything when dropped.
#[derive(Clone, Debug, Default)]
pub struct MemoryStorage(BTreeMap<String, BTreeMap<String, String>>);

impl Storage for MemoryStorage {
    fn save(&mut self, collection: &str, name: &str, text: &str) -> Result<(), String> {
        self.0
            .entry(collection.into())
            .or_default()
            .insert(name.into(), text.into());
        Ok(())
    }
    fn load(&self, collection: &str, name: &str) -> Result<Option<String>, String> {
        Ok(self.0.get(collection).and_then(|c| c.get(name)).cloned())
    }
    fn list(&self, collection: &str) -> Result<Vec<String>, String> {
        Ok(self
            .0
            .get(collection)
            .into_iter()
            .flat_map(|c| c.keys().cloned())
            .collect())
    }
    fn delete(&mut self, collection: &str, name: &str) -> Result<bool, String> {
        Ok(self.0.get_mut(collection).is_some_and(|c| c.remove(name).is_some()))
    }
}

/// One folder per collection and one `.json` file per entry.
#[derive(Clone, Debug)]
pub struct FileStorage {
    root: PathBuf,
}

const ENDING: &str = ".json";

impl FileStorage {
    /// The folder is created when something is saved.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        FileStorage { root: root.into() }
    }

    fn path(&self, collection: &str, name: &str) -> PathBuf {
        self.root.join(encode(collection)).join(encode(name) + ENDING)
    }
}

impl Storage for FileStorage {
    fn save(&mut self, collection: &str, name: &str, text: &str) -> Result<(), String> {
        let path = self.path(collection, name);
        // Write next to it and rename, so a crash cannot leave half a file.
        let temp = path.with_extension("tmp");
        let write = || {
            fs::create_dir_all(path.parent().unwrap())?;
            let mut f = fs::File::create(&temp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            fs::rename(&temp, &path)
        };
        write().map_err(|e| format!("{}: {e}", path.display()))
    }

    fn load(&self, collection: &str, name: &str) -> Result<Option<String>, String> {
        let path = self.path(collection, name);
        match fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    fn list(&self, collection: &str) -> Result<Vec<String>, String> {
        let dir = self.root.join(encode(collection));
        let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(fail(e)),
        };
        let mut names = vec![];
        for e in entries {
            let file = e.map_err(fail)?.file_name();
            names.extend(file.to_str().and_then(|f| f.strip_suffix(ENDING)).and_then(decode));
        }
        names.sort();
        Ok(names)
    }

    fn delete(&mut self, collection: &str, name: &str) -> Result<bool, String> {
        let path = self.path(collection, name);
        match fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
}

/// Makes a file name that is safe on every system and never leaves the folder.
/// Lowercase letters, digits and `-` stay, everything else becomes `%XX`.
/// Capitals too, because some systems treat `A` and `a` as the same file. The
/// `_` in front avoids reserved names such as `con`.
fn encode(name: &str) -> String {
    let mut out = String::from("_");
    for b in name.bytes() {
        match b {
            b'a'..=b'z' | b'0'..=b'9' | b'-' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02x}")),
        }
    }
    out
}

fn decode(file: &str) -> Option<String> {
    let mut rest = file.strip_prefix('_')?.bytes();
    let mut out = vec![];
    while let Some(b) = rest.next() {
        out.push(match b {
            b'%' => {
                let hex = [rest.next()?, rest.next()?];
                u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?
            }
            b => b,
        });
    }
    String::from_utf8(out).ok()
}
