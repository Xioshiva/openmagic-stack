//! Decks and deck formats. A format says which decks are allowed and which
//! numbers a game starts with. Implement [`Format`] for your own, or fill in
//! [`DeckRules`], which is plain data.

use rules_core::{name_and_lights, CardDb, CardType, Color, GameConfig, Supertype};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

mod commanders;
mod deck;
mod import;
pub use deck::Deck;
pub use import::{import, Import};

pub trait Format {
    /// Short and stable, for saves and settings.
    fn id(&self) -> &str;
    /// For people.
    fn name(&self) -> &str;
    fn players(&self) -> RangeInclusive<usize>;
    fn config(&self) -> GameConfig;
    /// Everything wrong with the deck. Empty means it is allowed.
    fn check(&self, deck: &Deck, db: &CardDb) -> Vec<Problem>;
}

/// One reason why a deck is not allowed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// The card at fault, if it is a single one.
    pub card: Option<String>,
    pub message: String,
}

/// A format described by numbers and card lists. It can be written as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckRules {
    pub id: String,
    pub name: String,
    #[serde(default = "two")]
    pub min_players: usize,
    #[serde(default = "two")]
    pub max_players: usize,
    #[serde(default)]
    pub config: GameConfig,
    /// Every deck has a commander: a legendary creature whose colours limit
    /// the other cards (rule 903.5), or two that can partner. They count for
    /// `min_main` and `max_main`.
    #[serde(default)]
    pub commander: bool,
    #[serde(default)]
    pub min_main: u32,
    #[serde(default)]
    pub max_main: Option<u32>,
    #[serde(default)]
    pub max_sideboard: Option<u32>,
    /// Counted over main deck and sideboard together. Basic lands are exempt.
    #[serde(default)]
    pub max_copies: Option<u32>,
    /// If set, only these cards and basic lands are allowed.
    #[serde(default)]
    pub allowed: Option<Vec<String>>,
    #[serde(default)]
    pub banned: Vec<String>,
    /// Whether the sideboard can have conspiracies (rule 315). They don't count
    /// for its size, and some make the deck smaller.
    #[serde(default)]
    pub conspiracies: bool,
    /// How many cards an Attraction deck needs, if there is one (rule 718.2).
    /// They all have different names in formats with `max_copies`.
    #[serde(default)]
    pub min_attractions: u32,
    /// How many sheets of stickers a player needs who uses stickers. They are
    /// all different if this is more than one (rule 123.2a).
    #[serde(default)]
    pub min_stickers: usize,
    #[serde(default)]
    pub max_stickers: Option<usize>,
}
fn two() -> usize {
    2
}

impl DeckRules {
    /// Two players, at least 60 cards, a sideboard of up to 15 and up to four
    /// copies of a card (rule 100.2a, 100.4a).
    pub fn sixty_card() -> Self {
        DeckRules {
            id: "sixty_card".into(),
            name: "60 cards".into(),
            max_players: 2,
            min_main: 60,
            max_sideboard: Some(15),
            max_copies: Some(4),
            conspiracies: false,
            min_attractions: 10,
            min_stickers: 10,
            ..Self::open()
        }
    }

    /// Commander for two to six players: 100 cards with the commander, one copy
    /// of each and 40 life (rule 903).
    pub fn commander() -> Self {
        DeckRules {
            id: "commander".into(),
            name: "Commander".into(),
            max_players: 6,
            config: GameConfig::commander(),
            commander: true,
            min_main: 100,
            max_main: Some(100),
            max_sideboard: Some(0),
            max_copies: Some(1),
            conspiracies: false,
            min_attractions: 10,
            min_stickers: 10,
            ..Self::open()
        }
    }

    /// Decks from a draft or from sealed boosters: at least 40 cards, and
    /// everything else is the sideboard (rules 100.2b, 100.4b).
    pub fn limited() -> Self {
        DeckRules {
            id: "limited".into(),
            name: "Limited".into(),
            min_main: 40,
            min_attractions: 3,
            max_stickers: Some(3),
            ..Self::open()
        }
    }

    /// Any deck of known cards. For tests and experiments.
    pub fn open() -> Self {
        DeckRules {
            id: "open".into(),
            name: "Anything goes".into(),
            min_players: 2,
            max_players: 8,
            config: GameConfig::default(),
            commander: false,
            min_main: 0,
            max_main: None,
            max_sideboard: None,
            max_copies: None,
            allowed: None,
            banned: vec![],
            conspiracies: true,
            min_attractions: 0,
            min_stickers: 0,
            max_stickers: None,
        }
    }
}

impl DeckRules {
    fn check_stickers(&self, deck: &Deck, db: &CardDb, out: &mut Vec<Problem>) {
        let n = deck.stickers.len();
        let mut wrong = |card: Option<&String>, message: String| {
            let card = card.cloned();
            out.push(Problem { card, message });
        };
        if n > 0 && n < self.min_stickers {
            wrong(
                None,
                format!("{n} sheets of stickers, but at least {} are needed", self.min_stickers),
            );
        }
        if let Some(most) = self.max_stickers.filter(|most| n > *most) {
            wrong(None, format!("{n} sheets of stickers, at most {most} are allowed"));
        }
        for (i, name) in deck.stickers.iter().enumerate() {
            let known = db.find(name).and_then(|id| db.read(id).ok());
            if known.is_none_or(|c| c.stickers.is_none()) {
                wrong(Some(name), format!("{name} is not a sheet of stickers"));
            } else if self.min_stickers > 1 && deck.stickers[..i].contains(name) {
                wrong(Some(name), format!("the sheet {name} is there more than once"));
            } else if self.banned.contains(name) {
                wrong(Some(name), format!("{name} is banned"));
            }
        }
    }

    fn check_attractions(&self, deck: &Deck, db: &CardDb, out: &mut Vec<Problem>) {
        let n = Deck::count(&deck.attractions);
        if n > 0 && n < self.min_attractions as u64 {
            let message = format!(
                "the Attraction deck has {n} cards and needs at least {}",
                self.min_attractions
            );
            out.push(Problem { card: None, message });
        }
        let mut copies: BTreeMap<&str, u32> = BTreeMap::new();
        for (entry, n) in &deck.attractions {
            let (name, lights) = name_and_lights(entry);
            *copies.entry(name).or_default() += n;
            let known = db.find(name).and_then(|id| db.read(id).ok());
            let message = match (known, lights) {
                (None, _) => format!("{name} is not a known card"),
                (Some(c), _) if !c.is_attraction() => format!("{name} is not an Attraction"),
                (Some(c), Some(l)) if !c.lights.contains(&l) => {
                    format!("no {name} has just these numbers lit up: {l:?}")
                }
                _ if self.banned.iter().any(|b| b == name) => format!("{name} is banned"),
                _ => continue,
            };
            let card = Some(name.to_string());
            out.push(Problem { card, message });
        }
        for (name, n) in copies.into_iter().filter(|(_, n)| *n > 1 && self.max_copies.is_some()) {
            out.push(Problem {
                card: Some(name.to_string()),
                message: format!("{n} copies of {name}, at most 1 is allowed in an Attraction deck"),
            });
        }
    }
}

impl Format for DeckRules {
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn players(&self) -> RangeInclusive<usize> {
        self.min_players..=self.max_players
    }
    fn config(&self) -> GameConfig {
        GameConfig {
            min_deck: self.min_main,
            ..self.config.clone()
        }
    }

    fn check(&self, deck: &Deck, db: &CardDb) -> Vec<Problem> {
        let mut out = vec![];
        let mut whole = |message: String| out.push(Problem { card: None, message });
        let main = Deck::count(&deck.main) + deck.commanders.len() as u64;
        let read = |name: &String| db.read(db.find(name)?).ok();
        let is_plot = |name: &String| read(name).is_some_and(|c| c.is(CardType::Conspiracy));
        let mut side = Deck::count(&deck.sideboard);
        let mut min_main = self.min_main as u64;
        for (name, n) in deck.sideboard.iter().filter(|(name, _)| is_plot(name)) {
            side -= *n as u64;
            let begins = read(name).and_then(|c| c.beginning.as_ref());
            let less = begins.map_or(0, |b| b.smaller_deck as u64);
            min_main = min_main.saturating_sub(less * *n as u64);
        }
        if self.commander {
            match &deck.commanders[..] {
                [_] => {}
                [a, b] => {
                    // Unknown cards are reported below.
                    if let (Some(x), Some(y)) = (read(a), read(b)) {
                        if !commanders::can_lead_together(x, y) {
                            whole(format!("{a} and {b} cannot be commanders of the same deck"));
                        }
                    }
                }
                all => whole(format!("the deck has {} commanders and needs one", all.len())),
            }
        }
        if !self.commander && !deck.commanders.is_empty() && self.max_copies.is_some() {
            whole("this format has no commanders".into());
        }
        if main < min_main {
            whole(format!("the main deck has {main} cards and needs at least {min_main}"));
        }
        if let Some(max) = self.max_main.filter(|m| main > *m as u64) {
            whole(format!("the main deck has {main} cards and may have at most {max}"));
        }
        // A companion is not one of the 100 cards.
        let companion = || {
            deck.sideboard
                .iter()
                .filter_map(|(c, _)| read(c))
                .all(|c| c.companion.is_some())
        };
        let alone = side == 1 && self.commander && companion();
        if let Some(max) = self.max_sideboard.filter(|m| side > *m as u64 && !alone) {
            whole(format!("the sideboard has {side} cards and may have at most {max}"));
        }

        let mut copies: BTreeMap<&str, u64> = BTreeMap::new();
        for (name, n) in deck.main.iter().chain(&deck.sideboard) {
            *copies.entry(name).or_default() += *n as u64;
        }
        for name in &deck.commanders {
            *copies.entry(name).or_default() += 1;
        }
        let leaders: Vec<_> = deck.commanders.iter().filter_map(read).collect();
        let mut colors: BTreeSet<Color> = leaders.iter().flat_map(|c| c.color_identity()).collect();
        let limited = self.commander && !deck.commanders.is_empty();
        // A colour is chosen for some commanders before the game begins.
        let free = leaders.iter().filter(|c| c.color_as_commander).count();
        let used = deck.main.iter().filter_map(|(c, _)| read(c));
        let more: BTreeSet<Color> = used.flat_map(|c| c.color_identity()).collect();
        let more: Vec<Color> = more.difference(&colors).copied().collect();
        colors.extend(more.into_iter().take(free));
        for (name, n) in copies {
            let mut card = |message: String| {
                out.push(Problem {
                    card: Some(name.to_string()),
                    message,
                })
            };
            let def = match db.find(name).map(|id| db.read(id)) {
                Some(Ok(def)) => def,
                Some(Err(e)) => {
                    card(e);
                    continue;
                }
                None => {
                    card(format!("{name} is not a known card"));
                    continue;
                }
            };
            if def.token {
                card(format!("{name} is a token and cannot be in a deck"));
                continue;
            }
            if def.only_for_ante && !self.config.ante {
                card(format!("{name} is only for games that are played for ante"));
                continue;
            }
            if def.is_attraction() {
                card(format!("{name} belongs into the Attraction deck"));
                continue;
            }
            if def.is(CardType::Conspiracy) {
                if !self.conspiracies {
                    card(format!("{name} is a conspiracy, which this format does not have"));
                } else if deck.main.iter().any(|(c, _)| c == name) || deck.commanders.iter().any(|c| c == name) {
                    card(format!("{name} is a conspiracy and belongs into the sideboard"));
                }
                continue;
            }
            // Two of them were looked at together.
            let alone = self.commander && matches!(&deck.commanders[..], [c] if c == name);
            if alone && !commanders::can_lead(def) {
                card(format!("{name} is not a legendary creature and cannot be a commander"));
            }
            if limited && !def.color_identity().is_subset(&colors) {
                card(format!("{name} has a colour that the commander does not have"));
            }
            if self.banned.iter().any(|b| b == name) {
                card(format!("{name} is banned"));
            }
            if def.supertypes.contains(&Supertype::Basic) && def.types.contains(&CardType::Land) {
                continue;
            }
            if self.allowed.as_ref().is_some_and(|a| !a.iter().any(|c| c == name)) {
                card(format!("{name} is not part of this format"));
            }
            let max = self.max_copies.map(|m| commanders::own_limit(def).unwrap_or(m as u64));
            if let Some(max) = max.filter(|m| n > *m) {
                card(format!("{n} copies of {name}, at most {max} are allowed"));
            }
        }
        self.check_attractions(deck, db, &mut out);
        self.check_stickers(deck, db, &mut out);
        out
    }
}

/// The formats that ship with the engine.
pub fn builtin() -> Vec<DeckRules> {
    vec![
        DeckRules::sixty_card(),
        DeckRules::commander(),
        DeckRules::limited(),
        DeckRules::open(),
    ]
}
