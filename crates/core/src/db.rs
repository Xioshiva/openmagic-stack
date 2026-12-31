//! The card database: definitions plus scripts for unusual cards.

use crate::card::*;
use crate::chars::Characteristics;
use crate::effects::EffectCtx;
use crate::game::Game;
use crate::types::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Native code for effects that the data format cannot express. A script reads
/// the game and returns ordinary effects, so it cannot break the rules and
/// saves and replays keep working. It must be deterministic.
pub type Script = Arc<dyn Fn(&Game, &EffectCtx) -> Vec<Effect> + Send + Sync>;

#[derive(Clone, Default)]
pub struct CardDb {
    cards: Vec<Arc<CardDef>>,
    base: Vec<Arc<Characteristics>>,
    by_name: BTreeMap<String, CardId>,
    scripts: BTreeMap<String, Script>,
}

impl CardDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, def: CardDef) -> Result<CardId, String> {
        def.validate()?;
        if self.by_name.contains_key(&def.name) {
            return Err(format!("{} is defined twice", def.name));
        }
        let id = CardId(self.cards.len() as u32);
        self.by_name.insert(def.name.clone(), id);
        self.base.push(Arc::new(Characteristics::printed(&def)));
        self.cards.push(Arc::new(def));
        Ok(id)
    }

    pub fn register_script(
        &mut self,
        name: &str,
        f: impl Fn(&Game, &EffectCtx) -> Vec<Effect> + Send + Sync + 'static,
    ) {
        self.scripts.insert(name.into(), Arc::new(f));
    }

    /// Checks that every token and script the cards mention exists. Call it
    /// after loading everything; [`Game::new`] does so too.
    pub fn check(&self) -> Result<(), String> {
        for c in &self.cards {
            let text = format!("{c:?}");
            for (marker, what) in [("CreateToken { token: \"", "token"), ("Script(\"", "script")] {
                for piece in text.split(marker).skip(1) {
                    let name = piece.split('"').next().unwrap_or("");
                    let ok = match what {
                        "token" => self.find(name).is_some_and(|id| self.card(id).token),
                        _ => self.scripts.contains_key(name),
                    };
                    if !ok {
                        return Err(format!("{} uses unknown {what} {name:?}", c.name));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn find(&self, name: &str) -> Option<CardId> {
        self.by_name.get(name).copied()
    }
    pub fn card(&self, id: CardId) -> &Arc<CardDef> {
        &self.cards[id.0 as usize]
    }
    pub(crate) fn base(&self, id: CardId) -> &Arc<Characteristics> {
        &self.base[id.0 as usize]
    }
    pub(crate) fn script(&self, name: &str) -> Option<&Script> {
        self.scripts.get(name)
    }
    pub fn iter(&self) -> impl Iterator<Item = (CardId, &Arc<CardDef>)> {
        self.cards.iter().enumerate().map(|(i, c)| (CardId(i as u32), c))
    }

    /// Identifies the card data, so a saved game is not opened with other cards.
    pub fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64; // FNV-1a
        for c in &self.cards {
            for b in format!("{c:?}").bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        h
    }
}

impl std::fmt::Debug for CardDb {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "CardDb({} cards)", self.cards.len())
    }
}
