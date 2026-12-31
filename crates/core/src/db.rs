//! The card database: definitions plus scripts for unusual cards.

use crate::card::*;
use crate::chars::Characteristics;
use crate::effects::EffectCtx;
use crate::game::Game;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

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
    ready: OnceLock<Result<Ready, String>>,
}

type Ready = (Arc<CardDef>, Arc<Characteristics>);

fn prepare(def: CardDef) -> Result<Ready, String> {
    def.validate()?;
    let base = Characteristics::printed(&def);
    Ok((Arc::new(def), Arc::new(base)))
}

impl Entry {
    fn ready(&self) -> Result<&Ready, String> {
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
}

impl CardDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, def: CardDef) -> Result<CardId, String> {
        let (key, token) = (def.key().to_string(), def.token);
        let ready = prepare(def)?;
        self.insert(Entry {
            key,
            token,
            load: None,
            ready: OnceLock::from(Ok(ready)),
        })
    }

    /// Adds a card whose definition is only read when it is needed. `key` is
    /// its [`CardDef::key`]. Mistakes in the definition show up in
    /// [`CardDb::check`] and when a game with the card starts.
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
            let text = format!("{:?}", entry.ready()?.0);
            let named = |marker: &'static str| text.split(marker).skip(1).map(|p| p.split('"').next().unwrap_or(""));
            for t in named("CreateToken { token: \"") {
                match self.find(t).filter(|t| self.is_token(*t)) {
                    Some(t) => todo.push(t),
                    None => return Err(format!("{} uses unknown token {t:?}", entry.key)),
                }
            }
            if let Some(s) = named("Script(\"").find(|s| !self.scripts.contains_key(*s)) {
                return Err(format!("{} uses unknown script {s:?}", entry.key));
            }
            out.push(id);
        }
        Ok(out)
    }

    /// Finds a card by its [`CardDef::key`], which is normally the name.
    pub fn find(&self, name: &str) -> Option<CardId> {
        self.by_name.get(name).copied()
    }

    /// Whether this is a token, without reading its definition.
    pub fn is_token(&self, id: CardId) -> bool {
        self.cards[id.index()].token
    }

    /// The definition, or what is wrong with it.
    pub fn read(&self, id: CardId) -> Result<&Arc<CardDef>, String> {
        self.cards[id.index()].ready().map(|r| &r.0)
    }
    /// The definition. Panics if it has a mistake, which cards of a running
    /// game never do. Use [`CardDb::read`] for others added with
    /// [`CardDb::add_later`].
    pub fn card(&self, id: CardId) -> &Arc<CardDef> {
        &self.ready(id).0
    }
    pub(crate) fn base(&self, id: CardId) -> &Arc<Characteristics> {
        &self.ready(id).1
    }
    fn ready(&self, id: CardId) -> &Ready {
        self.cards[id.index()].ready().unwrap_or_else(|e| panic!("{e}"))
    }
    pub(crate) fn script(&self, name: &str) -> Option<&Script> {
        self.scripts.get(name)
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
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

    /// Identifies the definitions of these cards, so a saved game is not
    /// opened with other ones.
    pub(crate) fn fingerprint(&self, cards: &[CardId]) -> u64 {
        use std::fmt::Write;
        struct Fnv(u64);
        impl Write for Fnv {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                for b in s.bytes() {
                    self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3);
                }
                Ok(())
            }
        }
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        for c in cards {
            let _ = write!(h, "{:?}", self.card(*c));
        }
        h.0
    }
}

impl std::fmt::Debug for CardDb {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "CardDb({} cards)", self.cards.len())
    }
}
