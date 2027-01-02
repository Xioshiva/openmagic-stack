//! Decks and deck formats. A format says which decks are allowed and which
//! numbers a game starts with. Implement [`Format`] for your own, or fill in
//! [`DeckRules`], which is plain data.

use rules_core::{name_and_lights, CardDb, CardDef, CardType, Color, GameConfig, Supertype};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

mod commanders;
mod deck;
mod import;
mod pools;
mod search;
mod sideboarding;
pub use commanders::Leaders;
pub use deck::Deck;
pub use import::{import, Import};
pub use pools::Pools;
pub use search::{CardIndex, CardSearch, ColorMatch, FoundCard, FoundCards};

/// Shared between threads, for a match keeps its format.
pub trait Format: Send + Sync {
    /// Short and stable, for saves and settings.
    fn id(&self) -> &str;
    /// For people.
    fn name(&self) -> &str;
    fn players(&self) -> RangeInclusive<usize>;
    fn config(&self) -> GameConfig;
    /// Everything wrong with the deck. Empty means it is allowed.
    fn check(&self, deck: &Deck, db: &CardDb) -> Vec<Problem>;

    /// Whether there are matches of several games, with sideboarding between them.
    fn has_matches(&self) -> bool {
        true
    }
    /// Cards of which players can take as many as they like when they sideboard.
    fn free_cards(&self) -> &[String] {
        &[]
    }
    /// Everything wrong with the deck that somebody wants to play in the next game of a
    /// match. Main deck and sideboard together stay the same cards as in the
    /// `registered` deck, and the new deck has to be allowed as well.
    fn check_sideboarding(&self, registered: &Deck, changed: &Deck, db: &CardDb) -> Vec<Problem> {
        let mut out = sideboarding::exchanged(registered, changed, self.free_cards(), db);
        out.extend(self.check(changed, db));
        out
    }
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
    /// Every deck has a commander whose colours limit the other cards (rule
    /// 903.5), or two that can lead it together. They count for `min_main` and
    /// `max_main`.
    #[serde(default)]
    pub commander: bool,
    /// Which cards can be commanders.
    #[serde(default)]
    pub leaders: Leaders,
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
    /// If set, only the cards of this pool are allowed, which is one of `pools`.
    #[serde(default)]
    pub pool: Option<String>,
    /// Not part of the JSON, see [`formats`].
    #[serde(skip)]
    pub pools: Option<Pools>,
    #[serde(default)]
    pub banned: Vec<String>,
    /// Of these, main deck and sideboard together can only have one copy.
    #[serde(default)]
    pub restricted: Vec<String>,
    /// These can be in a deck, but not beside it as the companion.
    #[serde(default)]
    pub banned_companions: Vec<String>,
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
    /// Of these, players can take as many as they like when they sideboard between the
    /// games of a match, as basic lands in Limited.
    #[serde(default)]
    pub free_cards: Vec<String>,
}
fn two() -> usize {
    2
}

impl DeckRules {
    /// At least 60 cards, a sideboard of up to 15 and up to four copies of a card
    /// (rule 100.2a, 100.4a), for two to six players.
    pub fn sixty_card() -> Self {
        DeckRules {
            id: "sixty_card".into(),
            name: "Casual, 60 cards".into(),
            max_players: 6,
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
            max_players: 6,
            min_main: 40,
            min_attractions: 3,
            max_stickers: Some(3),
            free_cards: ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .map(String::from)
                .into(),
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
            leaders: Leaders::Commander,
            min_main: 0,
            max_main: None,
            max_sideboard: None,
            max_copies: None,
            allowed: None,
            pool: None,
            pools: None,
            banned: vec![],
            restricted: vec![],
            banned_companions: vec![],
            conspiracies: true,
            min_attractions: 0,
            min_stickers: 0,
            max_stickers: None,
            free_cards: vec![],
        }
    }
}

impl DeckRules {
    /// The decks of a text that this format allows, as name and list. If it allows any
    /// deck, those with a commander are left out, for its numbers are not made for them.
    pub fn ready_decks<'a>(&self, text: &'a str, db: &CardDb) -> Vec<(&'a str, &'a str)> {
        let fits = |list: &str| {
            let deck: Deck = list.parse().ok()?;
            let led = !deck.commanders.is_empty();
            Some(led == self.commander && self.check(&deck, db).is_empty())
        };
        let mut decks = ready_decks(text);
        decks.retain(|(_, list)| fits(list) == Some(true));
        decks
    }

    fn in_pool(&self, pool: &str, card: &str) -> Option<bool> {
        self.pools.as_ref()?.has(pool, card)
    }

    /// Whether decks can have this card, as far as that doesn't depend on their other
    /// cards.
    pub fn allows(&self, card: &CardDef) -> bool {
        self.admits(card.key(), Place::of(card))
    }

    fn admits(&self, name: &str, place: Place) -> bool {
        let listed = |list: &[String]| list.iter().any(|c| c == name);
        let has_place = match place {
            Place::Anywhere | Place::BasicLand | Place::Attractions => true,
            Place::Conspiracies => self.conspiracies,
            Place::Ante => self.config.ante,
            Place::Nowhere => false,
        };
        has_place
            && !listed(&self.banned)
            && (self.pool.as_ref()).is_none_or(|p| self.in_pool(p, name) != Some(false))
            && (self.allowed.as_ref()).is_none_or(|a| place == Place::BasicLand || listed(a))
    }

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
    /// Commander and its variants have no sideboards (rule 903.5f), so they are played
    /// one game at a time.
    fn has_matches(&self) -> bool {
        !self.commander
    }
    fn free_cards(&self) -> &[String] {
        &self.free_cards
    }

    fn check(&self, deck: &Deck, db: &CardDb) -> Vec<Problem> {
        let deck = &deck.with_short_names(db);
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
        let signed = self.leaders == Leaders::Oathbreaker;
        if self.commander {
            match &deck.commanders[..] {
                [_] if !signed => {}
                [a, b] => {
                    // Unknown cards are reported below.
                    if let (Some(x), Some(y)) = (read(a), read(b)) {
                        if !self.leaders.can_lead_together(x, y) {
                            whole(match signed {
                                true => format!("{a} and {b} are not a planeswalker and an instant or sorcery"),
                                false => format!("{a} and {b} cannot be commanders of the same deck"),
                            });
                        }
                    }
                }
                _ if signed => whole(
                    "the deck needs a planeswalker that leads it and an instant or sorcery as its signature spell"
                        .into(),
                ),
                [] => whole("the deck needs a commander".into()),
                all => whole(format!("the deck has {} commanders and needs one", all.len())),
            }
        }
        let any_deck = self.max_copies.is_none() && self.min_main == 0;
        if !self.commander && !deck.commanders.is_empty() && !any_deck {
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
        if let Some(name) = self.pool.as_ref().filter(|p| self.in_pool(p, "").is_none()) {
            whole(format!("the cards of {name:?} are not loaded"));
        }

        let mut copies: BTreeMap<&str, u64> = BTreeMap::new();
        for (name, n) in deck.main.iter().chain(&deck.sideboard) {
            *copies.entry(name).or_default() += *n as u64;
        }
        for name in &deck.commanders {
            *copies.entry(name).or_default() += 1;
        }
        let leaders = deck.commanders.iter().filter_map(read);
        let leaders: Vec<_> = leaders.filter(|c| !signed || !commanders::is_spell(c)).collect();
        let mut colors: BTreeSet<Color> = leaders.iter().flat_map(|c| c.color_identity()).collect();
        let limited = self.commander && !deck.commanders.is_empty();
        // A colour is chosen for some commanders before the game begins.
        let free = leaders.iter().filter(|c| c.color_as_commander).count();
        let used = deck.main.iter().filter_map(|(c, _)| read(c));
        let more: BTreeSet<Color> = used.flat_map(|c| c.color_identity()).collect();
        let more: Vec<Color> = more.difference(&colors).copied().collect();
        colors.extend(more.into_iter().take(free));
        // Without colours, a Brawl deck has basic lands of one type (rule 903.12e).
        let basic = |c: &&CardDef| c.supertypes.contains(&Supertype::Basic) && c.types.contains(&CardType::Land);
        let mut lands = deck.main.iter().filter_map(|(c, _)| read(c)).filter(|c| basic(&&***c));
        let chosen = (self.leaders == Leaders::Brawl && colors.is_empty())
            .then(|| lands.find_map(|c| Some(c.color_identity()).filter(|c| !c.is_empty())))
            .flatten();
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
            if alone && !signed && !self.leaders.can_lead(def) {
                card(match self.leaders {
                    Leaders::Brawl => {
                        format!("{name} is not a legendary creature or planeswalker and cannot be a commander")
                    }
                    _ => format!("{name} is not a legendary creature and cannot be a commander"),
                });
            }
            let fits = def.color_identity().is_subset(&colors)
                || basic(&&**def) && chosen.as_ref().is_some_and(|c| def.color_identity() == *c);
            if limited && !fits {
                card(format!("{name} has a colour that the commander does not have"));
            }
            if self.banned.iter().any(|b| b == name) {
                card(format!("{name} is banned"));
            } else if self.pool.as_ref().is_some_and(|p| self.in_pool(p, name) == Some(false)) {
                card(format!("{name} is not part of this format"));
            }
            let beside = deck.sideboard.iter().any(|(c, _)| c == name);
            if beside && self.commander && self.banned_companions.iter().any(|b| b == name) {
                card(format!("{name} is banned as a companion"));
            }
            if basic(&&**def) {
                continue;
            }
            if self.allowed.as_ref().is_some_and(|a| !a.iter().any(|c| c == name)) {
                card(format!("{name} is not part of this format"));
            }
            if n > 1 && self.restricted.iter().any(|r| r == name) {
                card(format!("{n} copies of {name}, which is restricted to 1"));
                continue;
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

/// Where a deck can have a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Anywhere,
    /// The same, and short lists of allowed cards don't matter for it.
    BasicLand,
    Conspiracies,
    Attractions,
    /// Only in games that are played for ante.
    Ante,
    Nowhere,
}

impl Place {
    fn of(card: &CardDef) -> Place {
        match card {
            c if c.token => Place::Nowhere,
            c if c.only_for_ante => Place::Ante,
            c if c.is_attraction() => Place::Attractions,
            c if c.is(CardType::Conspiracy) => Place::Conspiracies,
            c if c.is(CardType::Land) && c.supertypes.contains(&Supertype::Basic) => Place::BasicLand,
            _ => Place::Anywhere,
        }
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

/// Formats from a JSON list of [`DeckRules`], with a text for their card pools (see
/// [`Pools`]), followed by those that ship with the engine. Where both have the same
/// id, the one from the list counts.
///
/// With the real cards: `formats(rules_cards::MAGIC_FORMATS, rules_cards::MAGIC_POOLS)`.
pub fn formats(list: &str, pools: impl Into<Cow<'static, str>>) -> Result<Vec<DeckRules>, String> {
    let mut all: Vec<DeckRules> = serde_json::from_str(list).map_err(|e| e.to_string())?;
    let pools = Pools::new(pools)?;
    for f in &mut all {
        if let Some(pool) = f.pool.as_ref().filter(|p| pools.has(p, "").is_none()) {
            return Err(format!("{} needs the unknown card pool {pool:?}", f.name));
        }
        f.pools = Some(pools.clone());
    }
    let more: Vec<_> = builtin()
        .into_iter()
        .filter(|b| all.iter().all(|f| f.id != b.id))
        .collect();
    all.extend(more);
    Ok(all)
}

/// Ready-made decks from one text: a line `== Name` before each list. See
/// [`DeckRules::ready_decks`] for those of one format.
pub fn ready_decks(text: &str) -> Vec<(&str, &str)> {
    let parts = text.split("\n== ").map(|p| p.strip_prefix("== ").unwrap_or(p));
    let decks = parts.filter_map(|p| p.split_once('\n'));
    decks.map(|(name, list)| (name.trim(), list.trim())).collect()
}
