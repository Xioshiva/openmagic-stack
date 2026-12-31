//! Card data. The engine does not care where definitions come from: implement
//! [`CardSource`] to load them from a file, a database or a web service.

use rules_core::{CardDb, CardDef};
use std::sync::Arc;

mod list;
pub use list::card_list;

/// Somewhere card definitions come from.
pub trait CardSource {
    fn load(&self) -> Result<Vec<CardDef>, String>;
}

/// Definitions in a JSON text: a list of cards. See `docs/CARD_FORMAT.md`.
pub struct JsonCards<'a>(pub &'a str);

impl CardSource for JsonCards<'_> {
    fn load(&self) -> Result<Vec<CardDef>, String> {
        serde_json::from_str(self.0).map_err(|e| e.to_string())
    }
}

include!(concat!(env!("OUT_DIR"), "/sets.rs"));

/// The starter set that ships with the engine: every JSON file in `data/`.
pub struct StarterSet;

impl CardSource for StarterSet {
    fn load(&self) -> Result<Vec<CardDef>, String> {
        let mut all = vec![];
        for (file, text) in SETS {
            all.extend(JsonCards(text).load().map_err(|e| format!("{file}: {e}"))?);
        }
        Ok(all)
    }
}

/// Builds a database from any number of sources.
pub fn build_db(sources: &[&dyn CardSource]) -> Result<CardDb, String> {
    let mut db = CardDb::new();
    for s in sources {
        for def in s.load()? {
            db.add(def)?;
        }
    }
    Ok(db)
}

/// The starter set, ready to play.
pub fn starter_db() -> Arc<CardDb> {
    let db = build_db(&[&StarterSet]).expect("the starter set is valid");
    db.check().expect("the starter set is complete");
    Arc::new(db)
}
