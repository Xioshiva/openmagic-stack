//! Card data. The engine does not care where definitions come from: implement
//! [`CardSource`] to load them from a file, a database or a web service.

use rules_core::{CardDb, CardDef};
use serde::de::IgnoredAny;
use serde::Deserialize;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

mod list;
#[cfg(feature = "magic")]
pub use list::name_list;
pub use list::{card_list, keyword_list};

/// Somewhere card definitions come from.
pub trait CardSource {
    fn load(&self) -> Result<Vec<CardDef>, String>;

    /// Adds the cards to a database.
    fn add_to(&self, db: &mut CardDb) -> Result<(), String> {
        for def in self.load()? {
            db.add(def)?;
        }
        Ok(())
    }
}

/// Definitions in a JSON text: a list of cards. See `docs/CARD_FORMAT.md`.
pub struct JsonCards<'a>(pub &'a str);

impl CardSource for JsonCards<'_> {
    fn load(&self) -> Result<Vec<CardDef>, String> {
        serde_json::from_str(self.0).map_err(|e| e.to_string())
    }
}

/// A large set: a text with one card per line, each in the format of
/// `docs/CARD_FORMAT.md`. Loading it only reads the names. A definition is read
/// when a game or a deck needs the card, so tens of thousands of cards cost
/// little time and memory.
#[derive(Clone)]
pub struct CardPack(Arc<Cow<'static, str>>);

impl CardPack {
    pub fn new(text: impl Into<Cow<'static, str>>) -> Self {
        CardPack(Arc::new(text.into()))
    }

    fn lines(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let mut at = 0;
        let ranges = self.0.split_inclusive('\n').map(move |l| {
            at += l.len();
            at - l.len()..at
        });
        ranges.filter(|r| !self.0[r.clone()].trim().is_empty())
    }
}

fn read<'a, T: Deserialize<'a>>(line: &'a str) -> Result<T, String> {
    serde_json::from_str(line.trim()).map_err(|e| e.to_string())
}

impl CardSource for CardPack {
    fn load(&self) -> Result<Vec<CardDef>, String> {
        let one = |(i, r): (usize, Range<usize>)| read(&self.0[r]).map_err(|e| format!("card {}: {e}", i + 1));
        self.lines().enumerate().map(one).collect()
    }

    fn add_to(&self, db: &mut CardDb) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Head {
            name: String,
            id: Option<String>,
            #[serde(default)]
            token: bool,
            rooms: Option<IgnoredAny>,
            stickers: Option<IgnoredAny>,
        }
        for (i, range) in self.lines().enumerate() {
            let head: Head = read(&self.0[range.clone()]).map_err(|e| format!("card {}: {e}", i + 1))?;
            if head.rooms.is_some() || head.stickers.is_some() {
                db.add(read(&self.0[range])?)?; // Dungeons and sheets have to be known.
                continue;
            }
            let pack = self.0.clone();
            let key = head.id.unwrap_or(head.name);
            db.add_later(&key, head.token, move || read(&pack[range.clone()]))?;
        }
        Ok(())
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
        s.add_to(&mut db)?;
    }
    Ok(db)
}

/// The starter set, ready to play.
pub fn starter_db() -> Arc<CardDb> {
    let db = build_db(&[&StarterSet]).expect("the starter set is valid");
    db.check().expect("the starter set is complete");
    Arc::new(db)
}

/// Real Magic cards, as far as the engine can play them, with their tokens.
/// Complete by itself: it has its own basic lands. `docs/MAGIC_CARDS.md` lists them.
#[cfg(feature = "magic")]
pub fn magic_cards() -> Vec<CardPack> {
    vec![
        CardPack::new(include_str!("../data/magic/tokens.jsonl")),
        CardPack::new(include_str!("../data/magic/cards.jsonl")),
        CardPack::new(include_str!("../data/magic/stickers.jsonl")),
        CardPack::new(include_str!("../data/magic/dungeons.jsonl")),
    ]
}

/// How many cards the pack was made from, supported or not.
#[cfg(feature = "magic")]
pub fn magic_total() -> usize {
    include_str!("../data/magic/total.txt")
        .trim()
        .parse()
        .expect("a number")
}

/// The formats of real cards, for `rules_formats::formats`. `tools/formats/update.py`
/// brings them up to date after a new set or an announcement of bans.
#[cfg(feature = "magic")]
pub const MAGIC_FORMATS: &str = include_str!("../data/magic/formats.json");

/// Which real cards belong to which of these formats.
#[cfg(feature = "magic")]
pub const MAGIC_POOLS: &str = include_str!("../data/magic/pools.txt");

/// Ready-made decks of real cards, for `rules_formats::ready_decks`. Each is legal in
/// at least one of these formats.
#[cfg(feature = "magic")]
pub const MAGIC_DECKS: &str = include_str!("../data/magic/decks.txt");

/// The real cards and the starter set together. Where both have a card, as
/// with basic lands, there is only one of it.
#[cfg(feature = "magic")]
pub fn full_db() -> Arc<CardDb> {
    let mut db = CardDb::new();
    for pack in magic_cards() {
        pack.add_to(&mut db).expect("the Magic pack is valid");
    }
    for def in StarterSet.load().expect("the starter set is valid") {
        if db.find(def.id.as_ref().unwrap_or(&def.name)).is_none() {
            db.add(def).expect("the starter set is valid");
        }
    }
    Arc::new(db)
}
