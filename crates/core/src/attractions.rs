//! Attractions (rule 718): a deck of their own in the command zone, the die that
//! decides which of them are visited (rule 701.52), and where their cards go.

use crate::card::{CardDef, Dice, Effect, Sel, Value};
use crate::effects::EffectCtx;
use crate::entering::Arrival;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// What players do with them, for `{"does": {"who": "you", "word": ...}}`.
pub(crate) const OPENS: &str = "opens an Attraction";
const VISITS: &str = "visits an Attraction";

/// A card in an Attraction deck. Cards with the same name can have different
/// numbers lit up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Attraction {
    pub card: CardId,
    pub lights: Vec<u8>,
}

/// "Name" or "Name (2, 6)" with the numbers that are lit up.
pub fn name_and_lights(entry: &str) -> (&str, Option<Vec<u8>>) {
    let split = entry.strip_suffix(')').and_then(|rest| rest.rsplit_once(" ("));
    let read = |(name, list): (&'_ str, &str)| {
        let numbers = list.split([',', ' ']).filter(|n| !n.is_empty());
        let numbers: Option<Vec<u8>> = numbers.map(|n| n.parse().ok()).collect();
        Some((name.len(), numbers?))
    };
    match split.and_then(read) {
        Some((end, lights)) => (&entry[..end], Some(lights)),
        None => (entry, None),
    }
}

impl CardDef {
    /// Whether this is a card that belongs into an Attraction deck.
    pub fn is_attraction(&self) -> bool {
        self.subtypes.iter().any(|s| s == "Attraction")
    }
}

impl Game {
    /// Puts together an Attraction deck. Without numbers in the entry it is any
    /// of the versions of that card.
    pub(crate) fn attraction_deck(&mut self, entries: &[String]) -> Result<Vec<Attraction>, String> {
        let mut deck = vec![];
        for entry in entries {
            let (name, lights) = name_and_lights(entry);
            let card = self.db.find(name).ok_or_else(|| format!("unknown card {name:?}"))?;
            let def = self.db.card(card).clone();
            if !def.is_attraction() {
                return Err(format!("{name} is not an Attraction"));
            }
            let lights = match lights {
                Some(l) if def.lights.contains(&l) => l,
                Some(l) => return Err(format!("no {name} has just the numbers {l:?} lit up")),
                None => def.lights[self.rng.below(def.lights.len())].clone(),
            };
            deck.push(Attraction { card, lights });
        }
        Ok(deck)
    }

    /// Whether this is one of the cards that never go to a hand, a library or a
    /// graveyard (rule 718.6).
    pub(crate) fn is_attraction_card(&self, o: &Object) -> bool {
        !o.token && !o.card.is_built_in() && self.db.card(o.card).is_attraction()
    }

    /// Rule 701.51b: the top card of the deck enters under this player's control.
    pub(crate) fn open_attraction(&mut self, p: PlayerId) {
        let Some(top) = self.players[p.0 as usize].attractions.pop() else {
            return;
        };
        let id = self.new_object(top.card, p, Zone::Command);
        self.objects.get_mut(&id).unwrap().lights = top.lights;
        self.players[p.0 as usize].command.push(id);
        self.agenda.push(Task::Opened { player: p, card: id });
        self.put_onto_battlefield(vec![id], Some(p), &Arrival::new(id, p));
    }

    /// "Whenever you open an Attraction" needs it to be there (rule 701.51c).
    pub(crate) fn opened(&mut self, player: PlayerId, card: ObjectId) {
        let new = self.lki.get(&card).and_then(|l| l.became);
        let there = |id: &ObjectId| self.battlefield.contains(id);
        if let Some(id) = new.filter(there) {
            self.did_with(player, OPENS, id, 1);
        }
    }

    fn did_with(&mut self, player: PlayerId, word: &str, object: ObjectId, amount: u32) {
        self.emit(Event::PlayerDid {
            player,
            word: word.into(),
            object: Some(object),
            amount,
        });
    }

    fn attractions(&self, p: PlayerId) -> impl Iterator<Item = ObjectId> + '_ {
        self.controlled_by(p)
            .filter(|id| self.cache[id].subtypes.contains("Attraction"))
    }

    /// The first thing in a precombat main phase, after Sagas went on (rule 703.4g).
    pub(crate) fn time_to_visit(&mut self, p: PlayerId) {
        self.refresh();
        let Some(source) = self.attractions(p).next() else {
            return;
        };
        let dice = Dice {
            visit: true,
            ..Dice::new(Value::N(6))
        };
        let roll = Effect::RollDice { who: Sel::You, dice };
        self.agenda.push(Task::Effects {
            ctx: EffectCtx::new(source, p),
            queue: [roll].into(),
        });
    }

    /// Every Attraction with this number lit up is visited (rule 701.52a).
    pub(crate) fn visit(&mut self, p: PlayerId, result: u32) {
        let lit = |id: &ObjectId| self.objects[id].lights().iter().any(|n| *n as u32 == result);
        let visited: Vec<ObjectId> = self.attractions(p).filter(lit).collect();
        for id in visited {
            self.did_with(p, VISITS, id, result);
        }
    }
}

impl Object {
    /// The numbers that are lit up. A copy of an Attraction has those of the original.
    pub fn lights(&self) -> &[u8] {
        match self.copied() {
            Some(c) => &c.lights,
            None => &self.lights,
        }
    }
}
