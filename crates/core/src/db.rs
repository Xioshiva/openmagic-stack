//! The card database: definitions plus scripts for unusual cards.

use crate::card::*;
use crate::chars::{keyword_abilities, Characteristics};
use crate::effects::EffectCtx;
use crate::game::{Game, Object};
use crate::glossary::glossary;
use crate::keywords::NamedKeyword;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};

/// Native code for effects that the data format cannot express. A script reads
/// the game and returns ordinary effects, so it cannot break the rules and
/// saves and replays keep working. It must be deterministic.
pub type Script = Arc<dyn Fn(&Game, &EffectCtx) -> Vec<Effect> + Send + Sync>;

type Loader = Arc<dyn Fn() -> Result<CardDef, String> + Send + Sync>;

/// A card definition, read when it is first needed.
#[derive(Clone)]
struct Entry {
    key: String,
    token: bool,
    load: Option<Loader>,
    ready: OnceLock<Result<Sides, String>>,
}

/// A definition for every side, starting with the card itself.
pub type Sides = Vec<(Arc<CardDef>, Arc<Characteristics>)>;

fn prepare(def: CardDef) -> Result<Sides, String> {
    def.validate()?;
    let mut sides = vec![def];
    sides.extend(sides[0].faces.clone());
    let (card, faces) = sides.split_first_mut().unwrap();
    match card.layout {
        Layout::Split | Layout::Fuse | Layout::Aftermath => join_halves(card, faces),
        Layout::Room => {
            join_doors(card, faces);
            let locked = CardDef {
                types: card.types.clone(),
                subtypes: card.subtypes.clone(),
                supertypes: card.supertypes.clone(),
                colors: Some(vec![]),
                ..Default::default()
            };
            sides.push(locked);
        }
        // The flipped half has the same cost, and so the same colours (rule 710.1c).
        Layout::Flip => faces[0].cost = card.cost.clone(),
        Layout::Prototype => {
            let small = &faces[0];
            faces[0] = CardDef {
                cost: small.cost.clone(),
                colors: small.colors.clone(),
                power: small.power,
                toughness: small.toughness,
                layout: Layout::Normal,
                faces: vec![],
                ..card.clone()
            };
        }
        _ => {}
    }
    let bestow = |k: &Keyword| matches!(k, Keyword::Named(k) if k.name == "bestow");
    if sides[0].layout == Layout::Normal && sides[0].keywords.iter().any(bestow) {
        let aura = bestowed(&sides[0]);
        sides.push(aura);
    }
    let turns = sides[0].layout == Layout::Transform;
    for d in &mut sides {
        write_out(d);
    }
    let mut out: Sides = vec![];
    for d in sides {
        let mut base = Characteristics::printed(&d);
        if turns && !out.is_empty() {
            base.mana_value = out[0].1.mana_value; // Rule 712.8c.
        }
        out.push((Arc::new(d), Arc::new(base)));
    }
    Ok(out)
}

/// What the card is if it is cast for its bestow cost (rule 702.103b).
fn bestowed(card: &CardDef) -> CardDef {
    CardDef {
        types: vec![CardType::Enchantment],
        subtypes: vec!["Aura".into()],
        power: None,
        toughness: None,
        enchant: Some(Filter::Type(CardType::Creature)),
        ..card.clone()
    }
}

/// Turns the short forms of kicker and flashback into the general ones, and
/// writes down what keywords say about casting the card.
fn write_out(d: &mut CardDef) {
    if let Some(cost) = d.flashback.take() {
        let k = NamedKeyword::new("flashback", None, Some(cost), None).expect("it is in the table");
        d.keywords.push(Keyword::Named(Box::new(k)));
    }
    for k in &d.keywords {
        if let Keyword::Named(k) = k {
            d.optional_costs.extend(k.parts().optional_costs.iter().cloned());
            d.ways.extend(k.parts().ways.iter().cloned());
        }
    }
    if let Some(cost) = d.kicker.take() {
        let kicker = OptionalCost {
            name: "kicker".into(),
            cost,
            repeat: false,
            any_number: false,
        };
        d.optional_costs.insert(0, kicker);
    }
}

/// The same for a Room with both doors unlocked.
fn join_doors(card: &mut CardDef, doors: &mut [CardDef]) {
    let which = [Door::Left, Door::Right];
    for (d, door) in doors.iter_mut().zip(which) {
        for a in &mut d.abilities {
            if let Ability::Triggered(t) = Arc::make_mut(a) {
                t.when.belongs_to(door);
            }
        }
        card.abilities.extend(d.abilities.iter().cloned());
        card.keywords.extend(d.keywords.iter().cloned());
        if let Some(c) = &d.colors {
            card.colors.get_or_insert_default().extend(c);
        }
    }
    if card.text.is_empty() {
        let all: Vec<&str> = doors.iter().map(|d| &*d.text).collect();
        card.text = all.join(" // ");
    }
    card.types = doors[0].types.clone();
    card.subtypes = doors[0].subtypes.clone();
    card.supertypes = doors[0].supertypes.clone();
    card.cost = doors.iter().filter_map(|h| h.cost.clone()).reduce(|a, b| a.plus(&b));
}

/// Outside the stack, a split card has the characteristics of both halves
/// (rule 709.4). That is also what a fused spell has.
fn join_halves(card: &mut CardDef, halves: &mut [CardDef]) {
    let all = |f: &dyn Fn(&CardDef) -> Vec<String>| -> Vec<String> { halves.iter().flat_map(f).collect() };
    if card.text.is_empty() {
        card.text = all(&|h| vec![h.text.clone()]).join(" // ");
    }
    card.subtypes = all(&|h| h.subtypes.clone());
    card.cost = halves.iter().filter_map(|h| h.cost.clone()).reduce(|a, b| a.plus(&b));
    for h in halves.iter() {
        card.types.extend(
            h.types
                .iter()
                .filter(|t| !card.types.contains(t))
                .copied()
                .collect::<Vec<_>>(),
        );
        card.additional_costs.extend(h.additional_costs.clone());
        if let Some(c) = &h.colors {
            card.colors.get_or_insert_default().extend(c);
        }
    }
    let modes: Vec<Mode> = halves
        .iter()
        .filter_map(|h| {
            let b = h.spell.as_ref()?;
            Some(Mode {
                text: h.name.clone(),
                targets: b.targets.clone(),
                effects: b.effects.clone(),
                cost: None,
                worth: 1,
            })
        })
        .collect();
    card.spell = Some(Body {
        choose: Value::N(modes.len() as i32),
        modes,
        ..Body::default()
    });
    if card.layout == Layout::Aftermath {
        halves[1].ways.push(Way {
            name: "aftermath".into(),
            cost: None,
            plus: None,
            from: Some(Zone::Graveyard),
            condition: None,
            side: 0,
            spell: None,
            flash: false,
            exile_after: true,
            then: vec![],
        });
    }
}

impl Entry {
    fn ready(&self) -> Result<&Sides, String> {
        let load = || match &self.load {
            Some(f) => f().and_then(prepare),
            None => Err("has no definition".into()),
        };
        let r = self.ready.get_or_init(load).as_ref();
        r.map_err(|e| format!("{}: {e}", self.key))
    }
}

/// All cards that can be played with. It can hold every card there is:
/// [`CardDb::add_later`] reads definitions only when a game needs them.
#[derive(Clone, Default)]
pub struct CardDb {
    cards: Vec<Entry>,
    by_name: BTreeMap<String, CardId>,
    scripts: BTreeMap<String, Script>,
    dungeons: Vec<CardId>,
    sheets: Vec<CardId>,
    /// See [`CardDb::names_like`].
    names: Arc<Mutex<BTreeMap<String, Arc<Vec<String>>>>>,
}

/// A number for what is written to it, the same on every platform.
pub(crate) struct Fnv(pub u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl std::fmt::Write for Fnv {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for b in s.bytes() {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
        Ok(())
    }
}

impl CardDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, def: CardDef) -> Result<CardId, String> {
        let (key, token) = (def.key().to_string(), def.token);
        let (dungeon, sheet) = (def.is(CardType::Dungeon), def.stickers.is_some());
        let ready = prepare(def)?;
        let id = self.insert(Entry {
            key,
            token,
            load: None,
            ready: OnceLock::from(Ok(ready)),
        })?;
        self.dungeons.extend(dungeon.then_some(id));
        self.sheets.extend(sheet.then_some(id));
        Ok(id)
    }

    /// Adds a card whose definition is only read when it is needed. `key` is
    /// its [`CardDef::key`]. Mistakes in the definition show up in
    /// [`CardDb::check`] and when a game with the card starts. Dungeons need
    /// [`CardDb::add`], for nobody asks for them by name. Sheets of stickers
    /// need it to be in [`CardDb::sheets`].
    pub fn add_later(
        &mut self,
        key: &str,
        token: bool,
        load: impl Fn() -> Result<CardDef, String> + Send + Sync + 'static,
    ) -> Result<CardId, String> {
        self.insert(Entry {
            key: key.into(),
            token,
            load: Some(Arc::new(load)),
            ready: OnceLock::new(),
        })
    }

    fn insert(&mut self, e: Entry) -> Result<CardId, String> {
        let id = CardId(self.cards.len() as u32);
        if self.by_name.contains_key(&e.key) {
            return Err(format!("{} is defined twice", e.key));
        }
        self.by_name.insert(e.key.clone(), id);
        self.cards.push(e);
        Ok(id)
    }

    pub fn register_script(
        &mut self,
        name: &str,
        f: impl Fn(&Game, &EffectCtx) -> Vec<Effect> + Send + Sync + 'static,
    ) {
        self.scripts.insert(name.into(), Arc::new(f));
    }

    /// Reads every card and checks that the tokens and scripts they mention
    /// exist. Games check the cards they use by themselves.
    pub fn check(&self) -> Result<(), String> {
        let all: Vec<CardId> = (0..self.cards.len()).map(|i| CardId(i as u32)).collect();
        self.with_tokens(&all).map(|_| ())
    }

    /// These cards and all tokens they can create, in a fixed order.
    pub(crate) fn with_tokens(&self, cards: &[CardId]) -> Result<Vec<CardId>, String> {
        let mut seen = BTreeSet::new();
        let mut out: Vec<CardId> = vec![];
        let mut todo: Vec<CardId> = cards.iter().rev().copied().collect();
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let entry = &self.cards[id.index()];
            let text = format!("{:?}", entry.ready()?[0].0);
            let named = |marker: &'static str| text.split(marker).skip(1).map(|p| p.split('"').next().unwrap_or(""));
            for t in named("CreateToken { token: \"").chain(named("TokenName(\"")) {
                // Some tokens are like a card with that name (rule 111.11).
                match self.find(t) {
                    Some(t) => todo.push(t),
                    None => return Err(format!("{} uses unknown token {t:?}", entry.key)),
                }
            }
            for t in named("into: \"") {
                match self
                    .find(t)
                    .filter(|t| self.read(*t).is_ok_and(|d| d.layout == Layout::Melded))
                {
                    Some(t) => todo.push(t),
                    None => return Err(format!("{} melds into {t:?}, which is not known", entry.key)),
                }
            }
            if text.contains("Venture {") || text.contains("Initiative") {
                todo.extend(self.dungeons.iter().rev());
            }
            if let Some(s) = named("Script(\"").find(|s| !self.scripts.contains_key(*s)) {
                return Err(format!("{} uses unknown script {s:?}", entry.key));
            }
            out.push(id);
        }
        Ok(out)
    }

    /// Finds a card by its [`CardDef::key`], which is normally the name. For
    /// cards with two names, `Front // Back` works like `Front` alone.
    pub fn find(&self, name: &str) -> Option<CardId> {
        let front = || self.by_name.get(name.split_once(" // ")?.0);
        self.by_name.get(name).or_else(front).copied()
    }

    /// The [`CardDef::key`] of a card, without reading its definition.
    pub fn name(&self, id: CardId) -> &str {
        &self.cards[id.index()].key
    }

    /// Whether this is a token, without reading its definition.
    pub fn is_token(&self, id: CardId) -> bool {
        self.cards[id.index()].token
    }

    /// The definition, or what is wrong with it.
    pub fn read(&self, id: CardId) -> Result<&Arc<CardDef>, String> {
        let sides = self.cards[id.index()].ready()?;
        Ok(&sides[(id.side() as usize).min(sides.len() - 1)].0)
    }
    /// The definition. Panics if it has a mistake, which cards of a running
    /// game never do. Use [`CardDb::read`] for others added with
    /// [`CardDb::add_later`].
    pub fn card(&self, id: CardId) -> &Arc<CardDef> {
        &self.side(id).0
    }
    /// Whether this is the name of a nonlegendary creature card.
    pub(crate) fn is_common(&self, name: &str) -> bool {
        let card = self.find(name).map(|id| self.card(id));
        card.is_some_and(|c| c.is(CardType::Creature) && !c.supertypes.contains(&Supertype::Legendary))
    }
    /// Whether they have a name in common (rule 201.2a).
    pub(crate) fn share_a_name(&self, a: &Characteristics, b: &Characteristics) -> bool {
        let names = |c: &Characteristics| -> Vec<String> {
            let all = c.name.split(" // ").filter(|n| !n.is_empty());
            all.map(String::from).collect()
        };
        let (x, y) = (names(a), names(b));
        x.iter().any(|n| y.contains(n))
            || a.every_creature_name && b.every_creature_name
            || a.every_creature_name && y.iter().any(|n| self.is_common(n))
            || b.every_creature_name && x.iter().any(|n| self.is_common(n))
    }
    /// What this side of the card says. The card itself has the whole text, in
    /// which the other sides come after their names.
    pub(crate) fn text(&self, id: CardId) -> &str {
        let (card, whole) = (self.card(id), &self.card(id.front()).text);
        if id.side() == 0 {
            return whole;
        }
        let mut parts = whole.split(" // ");
        let own = parts.find_map(|s| s.strip_prefix(&*card.name)?.strip_prefix(": "));
        own.unwrap_or(&card.text)
    }
    /// What this side says, without its name and without the other sides. Cards
    /// that are two halves at once have nothing of their own.
    fn side_text(&self, id: CardId) -> Option<&str> {
        let card = self.card(id);
        match (id.side(), &card.layout) {
            (0, l) if l.is_joined() => None,
            (0, _) => {
                let first = self.text(id).split(" // ").next()?;
                let named = first.strip_prefix(&*card.name).and_then(|t| t.strip_prefix(": "));
                Some(named.unwrap_or(first))
            }
            _ => Some(self.text(id)),
        }
    }
    /// What is said about a spell, unless it is two halves at once.
    pub(crate) fn spell_text(&self, id: CardId) -> Option<&str> {
        self.side_text(id)
    }
    /// The same card, once for each half if it is both at once.
    fn halves(&self, id: CardId) -> Vec<CardId> {
        match id.side() == 0 && self.card(id).layout.is_joined() {
            true => vec![id.on_side(1), id.on_side(2)],
            false => vec![id],
        }
    }
    /// The part of the text that is about one ability that this side gives to
    /// something else: what it says in quotes.
    pub(crate) fn given_text(&self, id: CardId, ability: &Ability) -> Option<String> {
        self.halves(id).into_iter().find_map(|id| {
            let mut card = serde_json::to_value(&**self.card(id)).ok()?;
            card.as_object_mut()?.remove("faces");
            gift(self.side_text(id)?, &card, ability)
        })
    }
    /// The part of the text that is about one ability of this side. Each of them
    /// has its own sentence, and they come last.
    pub(crate) fn own_text(&self, id: CardId, ability: &Ability) -> Option<String> {
        let halves = self.halves(id);
        if halves.len() > 1 {
            return halves.into_iter().find_map(|half| self.own_text(half, ability));
        }
        let card = self.card(id);
        if let Some(text) = keyword_text(&card.keywords, ability) {
            return Some(text);
        }
        let at = card.abilities.iter().position(|a| **a == *ability)?;
        let text = self.side_text(id)?;
        let all = sentences(text);
        // What a basic land type stands for is after them.
        let is_basic = |t: &String| BASIC_LAND_TYPES.iter().any(|b| b.0 == *t);
        let lands = usize::from(card.is(CardType::Land) && card.subtypes.iter().any(is_basic));
        let more = all.len().checked_sub(card.abilities.len() + lands)?;
        let before = [
            card.colors.as_ref().is_some_and(|c| c.is_empty()),
            !card.keywords.is_empty(),
            card.enchant.is_some(),
            card.enchant_card.is_some(),
            card.enchant_player.is_some(),
            card.companion.is_some(),
            card.only_for_ante,
            card.beginning.is_some(),
            !card.lights.is_empty(),
            card.cast_if.is_some(),
            !card.additional_costs.is_empty(),
            card.spell.is_some(),
        ];
        let most = before.iter().filter(|x| **x).count() + card.optional_costs.len() + card.ways.len();
        match (more <= most, &card.abilities[..]) {
            (true, _) => Some(all[more + at].into()),
            (false, [_]) if most + lands == 0 => Some(text.into()),
            _ => None,
        }
    }
    pub(crate) fn base(&self, id: CardId) -> &Arc<Characteristics> {
        &self.side(id).1
    }
    /// Whether this card has two faces that a permanent can turn to (rule 712.1).
    pub(crate) fn is_double_faced(&self, id: CardId) -> bool {
        let card = self.card(id.front());
        matches!(card.layout, Layout::Transform | Layout::Modal) && !card.faces.is_empty()
    }
    /// Whether this is a side that a card only has while it is bestowed. It is
    /// not one of its faces.
    pub(crate) fn is_bestowed(&self, id: CardId) -> bool {
        let card = self.card(id.front());
        card.layout == Layout::Normal && id.side() as usize > card.faces.len()
    }
    /// The copiable values of an object (rule 707.2).
    pub(crate) fn base_of<'a>(&'a self, o: &'a Object) -> &'a Arc<Characteristics> {
        match o.shown() {
            Some(c) => c.base(self),
            None => self.base(o.face()),
        }
    }
    fn side(&self, id: CardId) -> &(Arc<CardDef>, Arc<Characteristics>) {
        if id.is_built_in() {
            return crate::builtin::card(id);
        }
        let sides = self.cards[id.index()].ready().unwrap_or_else(|e| panic!("{e}"));
        &sides[(id.side() as usize).min(sides.len() - 1)]
    }
    pub(crate) fn script(&self, name: &str) -> Option<&Script> {
        self.scripts.get(name)
    }

    /// Sheets of stickers that players can bring along (rule 123).
    pub fn sheets(&self) -> &[CardId] {
        &self.sheets
    }

    /// Dungeons that players can venture into (rule 309).
    pub fn dungeons(&self) -> &[CardId] {
        &self.dungeons
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
    /// A card and its other faces, each with what it is outside a game, such as its
    /// colours and its mana value. Unlike [`CardDb::read`], this keeps nothing that it
    /// reads, so it can go through thousands of cards.
    pub fn faces(&self, id: CardId) -> Result<Sides, String> {
        let entry = &self.cards[id.index()];
        let mut sides = match (entry.ready.get(), &entry.load) {
            (None, Some(load)) => {
                let read = load().and_then(prepare);
                read.map_err(|e| format!("{}: {e}", entry.key))?
            }
            _ => entry.ready()?.clone(),
        };
        // Behind them are forms that no face shows, such as a Room with both doors locked.
        sides.truncate(1 + sides[0].0.faces.len());
        Ok(sides)
    }
    /// All keys in order, without reading the definitions.
    pub fn names(&self) -> impl Iterator<Item = (CardId, &str)> {
        self.cards.iter().enumerate().map(|(i, c)| (CardId(i as u32), &*c.key))
    }
    /// Every definition. Reads them all, so prefer [`CardDb::names`] or
    /// [`CardDb::find`] with a large database.
    pub fn iter(&self) -> impl Iterator<Item = (CardId, &Arc<CardDef>)> {
        (0..self.cards.len()).map(|i| {
            let id = CardId(i as u32);
            (id, self.card(id))
        })
    }

    /// The names of all cards that a player could name (rule 201.4), in order.
    /// Definitions that no game needs are read once and not kept.
    pub(crate) fn names_like(&self, f: &Filter) -> Arc<Vec<String>> {
        let key = format!("{f:?}");
        if let Some(found) = self.names.lock().unwrap().get(&key) {
            return found.clone();
        }
        let mut out = BTreeSet::new();
        for e in &self.cards {
            let mut note = |d: &CardDef| {
                // Tokens have no name to choose, but melded permanents do (rule 713.9).
                if e.token && d.layout != Layout::Melded {
                    return;
                }
                // Of a split card only one half can be named (rule 201.4b).
                let whole = d.name.contains(" // ");
                if !d.name.is_empty() && !whole && !d.types.is_empty() && could_match(d, f) {
                    out.insert(d.name.clone());
                }
            };
            match (e.ready.get(), &e.load) {
                (Some(Ok(sides)), _) => sides.iter().for_each(|s| note(&s.0)),
                (None, Some(load)) => {
                    if let Ok(d) = load() {
                        d.faces.iter().chain([&d]).for_each(note);
                    }
                }
                _ => {}
            }
        }
        let out = Arc::new(out.into_iter().collect::<Vec<_>>());
        self.names.lock().unwrap().insert(key, out.clone());
        out
    }

    /// Whether this is true for any side of these cards.
    pub(crate) fn any_side(&self, cards: &[CardId], test: impl Fn(&CardDef) -> bool) -> bool {
        let sides = |c: &CardId| self.cards[c.index()].ready().unwrap_or_else(|e| panic!("{e}"));
        cards.iter().any(|c| sides(c).iter().any(|s| test(&s.0)))
    }

    /// Identifies the definitions of these cards, so a saved game is not
    /// opened with other ones.
    pub(crate) fn fingerprint(&self, cards: &[CardId]) -> u64 {
        use std::fmt::Write;
        let mut h = Fnv::default();
        for c in cards {
            let _ = write!(h, "{:?}", self.card(*c));
        }
        h.0
    }
}

/// The sentences of a text. Those of a quoted ability belong together.
pub(crate) fn sentences(text: &str) -> Vec<&str> {
    let (mut out, mut from, mut quoted) = (vec![], 0, false);
    for (i, c) in text.char_indices() {
        quoted ^= c == '"';
        let starts = |s: &str| s.starts_with(|c: char| c.is_uppercase() || c.is_numeric() || "{+-−[(?".contains(c));
        let ends = |s: &str| s.ends_with('.') || s.ends_with(".\"");
        if c == ' ' && !quoted && ends(&text[..i]) && starts(&text[i + 1..]) {
            out.push(&text[from..i]);
            from = i + 1;
        }
    }
    out.push(&text[from..]);
    out
}

/// The words for each of so many modes: "choose 1: destroy target land; or draw 1".
pub(crate) fn mode_texts(text: &str, modes: usize) -> Option<Vec<&str>> {
    let all = text.match_indices("hoose").filter_map(|(i, word)| {
        let rest = &text[i + word.len()..];
        let rest = rest.strip_prefix('s').unwrap_or(rest).strip_prefix(' ')?;
        let (how_many, rest) = rest.split_once(": ")?;
        // "Choose 1 of these, then if that happened: " is something else.
        let other = [", then", ". ", "; "].iter().any(|w| how_many.contains(w));
        if other || !how_many.starts_with(|c: char| c.is_numeric() || c == 'X') {
            return None;
        }
        let said = sentences(rest)[0];
        let parts: Vec<&str> = said.strip_suffix('.').unwrap_or(said).split("; or ").collect();
        Some(parts).filter(|p| p.len() == modes)
    });
    { all }.next()
}

/// What one of these keywords means, if the ability comes from it.
pub(crate) fn keyword_text(keywords: &[Keyword], ability: &Ability) -> Option<String> {
    let has = |k: &&Keyword| keyword_abilities(k).iter().any(|a| **a == *ability);
    let name = keywords.iter().find(has)?.name().replace('_', " ");
    let term = glossary().iter().find(|t| t.name == name)?;
    Some(format!("{name} ({})", term.text))
}

/// The words in this text for an ability that `from` gives to something else.
/// They are in quotes after "has", in the order of the definition.
pub(crate) fn gift(text: &str, from: &serde_json::Value, ability: &Ability) -> Option<String> {
    fn find<'a>(v: &'a serde_json::Value, out: &mut Vec<&'a serde_json::Value>) {
        use serde_json::Value::*;
        match v {
            Object(all) => all.iter().for_each(|(k, v)| {
                out.extend((k == "add_ability").then_some(v));
                find(v, out);
            }),
            Array(all) => all.iter().for_each(|v| find(v, out)),
            _ => {}
        }
    }
    let (mut gifts, mut words, mut open) = (vec![], vec![], vec![]);
    find(from, &mut gifts);
    for (i, _) in text.match_indices('"') {
        let before = text[..i].chars().next_back().unwrap_or(' ');
        if " ([".contains(before) && !text[i + 1..].starts_with(' ') {
            open.push((words.len(), i));
            words.push((text[..i].ends_with("has "), ""));
        } else if let Some((at, from)) = open.pop() {
            words[at].1 = &text[from + 1..i];
        }
    }
    words.retain(|(given, _)| *given);
    if gifts.len() != words.len() {
        return None;
    }
    let wanted = serde_json::to_value(ability).ok()?;
    // What was chosen or counted as it was given is settled in its effects.
    let same_start = |a: &serde_json::Value| {
        let start = |v: &serde_json::Value| {
            let (kind, v) = v.as_object()?.iter().next()?;
            Some((kind.clone(), v.get("when").or(v.get("cost"))?.clone()))
        };
        start(a).is_some() && start(a) == start(&wanted)
    };
    let alike: Vec<usize> = (0..gifts.len()).filter(|i| same_start(gifts[*i])).collect();
    let only = alike.first().filter(|_| alike.len() == 1).copied();
    let at = gifts.iter().position(|g| **g == wanted).or(only)?;
    Some(words[at].1.into())
}

/// Whether a card with this definition could match, going by its types.
fn could_match(d: &CardDef, f: &Filter) -> bool {
    match f {
        Filter::Type(t) => d.types.contains(t),
        Filter::Supertype(t) => d.supertypes.contains(t),
        Filter::All(v) => v.iter().all(|f| could_match(d, f)),
        Filter::AnyOf(v) => v.iter().any(|f| could_match(d, f)),
        Filter::Not(f) => !could_match(d, f),
        _ => true,
    }
}

impl std::fmt::Debug for CardDb {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "CardDb({} cards)", self.cards.len())
    }
}
