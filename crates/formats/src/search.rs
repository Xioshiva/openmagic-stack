//! Finds cards by their name, types, text, colours and cost, for card lists and
//! deck builders.

use crate::import::key;
use crate::{DeckRules, Leaders, Place};
use rules_core::{CardDb, CardDef, CardId, Color, Layout, Sides};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What to look for. A card has to fit everything that is filled in, so the
/// default finds all cards. Capitals, accents and the kind of quotes don't matter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardSearch {
    /// Each of these words has to be in the name, the types or the text. In quotes
    /// they have to stand together. Cards with all of them in the name come first.
    pub words: String,
    /// The same for the name alone.
    pub name: String,
    /// The same for the text alone. It is the engine's own wording, not what is
    /// printed on the card. Outside quotes, common words of printed cards are
    /// understood: "draw two cards" finds "draw 2".
    pub text: String,
    /// One face of the card has all of these types, such as `legendary`, `creature` and
    /// `goblin`.
    pub types: Vec<String>,
    /// Nothing here means every colour, an empty list only colourless cards.
    pub colors: Option<Vec<Color>>,
    pub color_match: ColorMatch,
    /// A commander with these colours can have the card in its deck (rule 903.4).
    pub identity: Option<Vec<Color>>,
    pub min_mana_value: u32,
    pub max_mana_value: Option<u32>,
    /// The id of a format whose decks can have the card.
    pub format: Option<String>,
    /// Only cards that can lead a deck, in this format or else in Commander.
    pub leader: bool,
    /// How many cards to leave out at the start, to show one page after the other.
    pub skip: usize,
    /// How many cards to give at most.
    pub limit: usize,
}

impl Default for CardSearch {
    fn default() -> Self {
        CardSearch {
            words: String::new(),
            name: String::new(),
            text: String::new(),
            types: vec![],
            colors: None,
            color_match: ColorMatch::All,
            identity: None,
            min_mana_value: 0,
            max_mana_value: None,
            format: None,
            leader: false,
            skip: 0,
            limit: 50,
        }
    }
}

/// How the colours of a card compare with those of a [`CardSearch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMatch {
    /// It has all of them, and maybe others.
    #[default]
    All,
    /// It has at least one of them.
    Any,
    /// It has no others. Colourless cards fit as well.
    Only,
    /// It has these and no others.
    Exactly,
}

/// One page of what was found.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundCards {
    /// How many cards fit, on all pages together.
    pub total: usize,
    /// Those that fit best first, and otherwise by name.
    pub cards: Vec<FoundCard>,
}

/// A card as a list shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundCard {
    /// As decks and [`CardDb::find`] take it.
    pub name: String,
    /// Such as `{2}{R}`. For a card with two costs, both with ` // ` between them.
    pub cost: String,
    /// Such as `Legendary Creature - Goblin Warrior`, again with the other face.
    pub types: String,
    /// `3/3`, `loyalty 4`, `defense 5` or nothing.
    pub stats: String,
    /// What it does, in the engine's own words.
    pub text: String,
    pub colors: Vec<Color>,
    /// The colours that a commander needs to have this card in its deck. Of a
    /// commander, those that its deck can have (rule 903.4).
    pub identity: Vec<Color>,
    pub mana_value: u32,
}

/// All cards of a database, prepared for searching. Tokens are not in it, and
/// neither are cards whose definition has a mistake.
///
/// Every definition has to be read once for that. With all Magic cards this takes
/// about a second, which [`CardIndex::read`] can spread out.
pub struct CardIndex {
    db: Arc<CardDb>,
    cards: Vec<Known>,
    /// The others, the next one last.
    left: Vec<(String, CardId)>,
}

/// What a search needs to know about a card.
struct Known {
    id: CardId,
    /// All texts are as [`key`] writes them.
    name: String,
    /// Each type stands between two bars, and each face between two slashes.
    types: String,
    text: String,
    colors: u8,
    identity: u8,
    mana_value: u32,
    place: Place,
    leads: Vec<Leaders>,
}

impl CardIndex {
    /// Only sorts the names. See [`CardIndex::read`].
    pub fn new(db: Arc<CardDb>) -> Self {
        let cards = db.names().filter(|(id, _)| !db.is_token(*id));
        let mut left: Vec<_> = cards.map(|(id, name)| (key(name), id)).collect();
        // Names that begin with a number or a sign come after those with a letter.
        left.sort_by_cached_key(|(name, id)| (!name.starts_with(char::is_alphabetic), name.clone(), *id));
        left.reverse();
        CardIndex {
            db,
            cards: vec![],
            left,
        }
    }

    /// Reads up to this many more cards and returns how many are left then. A search
    /// reads whatever is left by itself. This is for programs that must not stand
    /// still meanwhile: they can call it again and again before the first search.
    pub fn read(&mut self, cards: usize) -> usize {
        let keep = self.left.len().saturating_sub(cards);
        for (name, id) in self.left.split_off(keep).into_iter().rev() {
            self.cards.extend(Known::new(&self.db, id, name));
        }
        keep
    }

    /// One page of the cards that fit. `formats` are those that `search.format` can
    /// name.
    pub fn find(&mut self, search: &CardSearch, formats: &[DeckRules]) -> Result<FoundCards, String> {
        let format = match &search.format {
            Some(id) => {
                let found = formats.iter().find(|f| f.id == *id);
                Some(found.ok_or_else(|| format!("unknown format {id:?}"))?)
            }
            None => None,
        };
        let leaders = match format {
            Some(f) => f.commander.then_some(f.leaders),
            None => Some(Leaders::Commander),
        };
        self.read(usize::MAX);
        let types: Vec<String> = search.types.iter().map(|t| format!("|{}|", key(t))).collect();
        let (words, name, text) = (words(&search.words), words(&search.name), words(&search.text));
        let whole = key(&format!("{} {}", search.words, search.name));
        let colors = search.colors.as_ref().map(mask);
        let identity = search.identity.as_ref().map(mask);
        let fits = |c: &&Known| {
            let has = |word: &String| c.name.contains(word) || begins(&c.types, word) || says(&c.text, word);
            c.mana_value >= search.min_mana_value
                && search.max_mana_value.is_none_or(|max| c.mana_value <= max)
                && colors.is_none_or(|want| search.color_match.fits(c.colors, want))
                && identity.is_none_or(|all| c.identity & !all == 0)
                && c.types.split('/').any(|face| types.iter().all(|t| face.contains(t)))
                && (!search.leader || leaders.is_some_and(|l| c.leads.contains(&l)))
                && name.iter().all(|word| c.name.contains(word))
                && text.iter().all(|word| says(&c.text, word))
                && words.iter().all(has)
                && format.is_none_or(|f| f.admits(self.db.name(c.id), c.place))
        };
        let mut found: Vec<(u8, &Known)> = self
            .cards
            .iter()
            .filter(fits)
            .map(|c| (c.rank(&whole, &words, &name), c))
            .collect();
        // They are sorted by name already.
        found.sort_by_key(|f| f.0);
        let page = found.iter().skip(search.skip).take(search.limit);
        Ok(FoundCards {
            total: found.len(),
            cards: page.map(|(_, c)| self.show(c.id)).collect::<Result<_, _>>()?,
        })
    }

    fn show(&self, id: CardId) -> Result<FoundCard, String> {
        let faces = self.db.faces(id)?;
        let (card, outside) = &faces[0];
        let each = |f: &dyn Fn(&CardDef) -> String| {
            let parts = own_faces(&faces).map(f).filter(|s| !s.is_empty());
            parts.collect::<Vec<_>>().join(" // ")
        };
        Ok(FoundCard {
            name: self.db.name(id).to_string(),
            // The other half of a flip card has the cost of the first one.
            cost: match card.layout {
                Layout::Flip => card.cost.as_ref().map(|c| c.to_string()).unwrap_or_default(),
                _ => each(&|c| c.cost.as_ref().map(|c| c.to_string()).unwrap_or_default()),
            },
            types: match card.layout {
                Layout::Prototype => card.type_line(),
                _ => each(&CardDef::type_line),
            },
            stats: card.stats(),
            text: card.text.clone(),
            colors: outside.colors.iter().copied().collect(),
            identity: card.color_identity().into_iter().collect(),
            mana_value: outside.mana_value,
        })
    }
}

/// What is printed on the card. Of one with two halves, the first of the faces is
/// both of them together.
fn own_faces(faces: &Sides) -> impl Iterator<Item = &CardDef> {
    let halves = [Layout::Split, Layout::Fuse, Layout::Aftermath, Layout::Room];
    let skip = usize::from(halves.contains(&faces[0].0.layout));
    faces[skip..].iter().map(|f| &*f.0)
}

impl Known {
    fn new(db: &CardDb, id: CardId, name: String) -> Option<Known> {
        let faces = db.faces(id).ok()?;
        let (card, outside) = &faces[0];
        let mut types = String::new();
        for f in own_faces(&faces) {
            types += "/|";
            let words = f.supertypes.iter().map(|t| format!("{t:?}"));
            let words = words.chain(f.types.iter().map(|t| format!("{t:?}")));
            for t in words.chain(f.subtypes.iter().cloned()) {
                types += &key(&t);
                types.push('|');
            }
        }
        let all = [Leaders::Commander, Leaders::Brawl, Leaders::Oathbreaker];
        Some(Known {
            id,
            name,
            types,
            text: key(&card.text),
            colors: mask(&outside.colors),
            identity: mask(&card.color_identity()),
            mana_value: outside.mana_value,
            place: Place::of(card),
            leads: all.into_iter().filter(|l| l.can_come_first(card)).collect(),
        })
    }

    /// How well the name fits, the best is 0.
    fn rank(&self, whole: &str, words: &[String], name: &[String]) -> u8 {
        let mut all = words.iter().chain(name);
        match () {
            _ if whole.is_empty() || self.name == whole => 0,
            _ if self.name.starts_with(whole) => 1,
            _ if all.clone().all(|word| begins(&self.name, word)) => 2,
            _ if all.all(|word| self.name.contains(word)) => 3,
            _ => 4,
        }
    }
}

impl ColorMatch {
    fn fits(self, has: u8, want: u8) -> bool {
        match self {
            _ if want == 0 => has == 0,
            ColorMatch::All => has & want == want,
            ColorMatch::Any => has & want != 0,
            ColorMatch::Only => has & !want == 0,
            ColorMatch::Exactly => has == want,
        }
    }
}

fn mask<'a>(colors: impl IntoIterator<Item = &'a Color>) -> u8 {
    colors.into_iter().fold(0, |m, c| m | 1 << *c as u8)
}

/// The words of a search. What stands in quotes is one of them.
fn words(text: &str) -> Vec<String> {
    let text = key(text);
    let mut out = vec![];
    for (i, part) in text.split('"').enumerate() {
        match i % 2 {
            0 => {
                let bare = part
                    .split_whitespace()
                    .map(|w| w.trim_matches([',', '.', ':', ';', '(', ')']));
                out.extend(bare.map(String::from));
            }
            _ => out.push(part.trim().to_string()),
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Whether a word in the text begins like this. "Elf" is not in "itself".
fn begins(text: &str, word: &str) -> bool {
    let inside = |at: usize| text[..at].chars().next_back().is_some_and(char::is_alphanumeric);
    text.match_indices(word).any(|(at, _)| !inside(at))
}

/// Words of printed cards, and how the engine's own texts put it. Those without
/// anything are not needed there.
const OTHER_WORDS: &[(&str, &[&str])] = &[
    ("a", &[""]),
    ("an", &[""]),
    ("the", &[""]),
    ("of", &[""]),
    ("all", &["every", "each"]),
    ("each", &["every"]),
    ("from", &["in"]),
    ("your", &["you", "owner"]),
    ("another", &["other"]),
    ("whenever", &["when"]),
    ("battlefield", &["enters"]),
    ("deal", &["damage"]),
    ("deals", &["damage"]),
    ("card", &["draw", "discard", "mill"]),
    ("cards", &["draw", "discard", "mill"]),
    ("additional", &["extra"]),
    ("{t}", &["tap"]),
    ("one", &["1"]),
    ("two", &["2"]),
    ("three", &["3"]),
    ("four", &["4"]),
    ("five", &["5"]),
    ("six", &["6"]),
    ("seven", &["7"]),
];

/// Whether a text has a word, or what it says instead.
fn says(text: &str, word: &str) -> bool {
    // "Draws" and "draw", "creatures" and "creature".
    let one = word.strip_suffix('s').filter(|w| w.len() > 2);
    let others = OTHER_WORDS.iter().find(|o| o.0 == word).map_or(&[][..], |o| o.1);
    begins(text, word) || one.is_some_and(|w| begins(text, w)) || others.iter().any(|w| begins(text, w))
}
