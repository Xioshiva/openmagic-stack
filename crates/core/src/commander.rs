//! Commanders (rule 903): the command zone, the extra cost and their damage.

use crate::card::*;
use crate::chars::Look;
use crate::chosen::Chosen;
use crate::db::CardDb;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// A commander is a card and stays one, whatever object it is at the moment
/// (rule 903.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Commander {
    pub card: CardId,
    pub owner: PlayerId,
    /// What it is now. Changes whenever it moves.
    pub object: ObjectId,
    /// How often it was cast from the command zone.
    pub casts: u32,
    /// Combat damage it dealt to each player so far.
    pub damage: Vec<u32>,
    /// The colour that its owner chose for it before the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<Color>,
    /// The object its owner was last asked about.
    asked: Option<ObjectId>,
    /// Where it was about to go instead of a graveyard. It waits in the command
    /// zone until its owner has chosen (rule 903.9b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bound_for: Option<BoundFor>,
}

impl Commander {
    /// One that has done nothing yet in a game for so many players.
    pub(crate) fn new(card: CardId, owner: PlayerId, object: ObjectId, players: usize) -> Self {
        Commander {
            card,
            owner,
            object,
            casts: 0,
            damage: vec![0; players],
            color: None,
            asked: None,
            bound_for: None,
        }
    }

    fn is_spell(&self, db: &CardDb) -> bool {
        let card = db.card(self.card);
        card.is(CardType::Instant) || card.is(CardType::Sorcery)
    }

    /// What was chosen for it stays chosen in every zone (rule 607.2p).
    pub(crate) fn chosen(&self) -> Option<Arc<Chosen>> {
        let colors = vec![self.color?];
        Some(Arc::new(Chosen {
            colors,
            ..Chosen::default()
        }))
    }
}

/// A hand or a place in a library.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct BoundFor {
    pub to: Zone,
    pub bottom: bool,
    pub shuffled: bool,
}

impl Look<'_> {
    /// The colours that are in the identity of none of this player's commanders.
    pub(crate) fn outside_identity(&self, p: PlayerId) -> Vec<Color> {
        let any = self.g.commanders.iter().any(|c| c.owner == p);
        let own = self.g.commander_colors(p);
        let all = Color::ALL.into_iter().filter(|_| any);
        all.filter(|x| !own.contains(x)).collect()
    }
}

impl Game {
    /// The colour identity of a player's commanders (rule 903.4).
    pub(crate) fn commander_colors(&self, p: PlayerId) -> BTreeSet<Color> {
        let mine = self.commanders.iter().filter(|c| c.owner == p);
        mine.flat_map(|c| self.db.card(c.card).color_identity().into_iter().chain(c.color))
            .collect()
    }

    /// Which commanders still need a colour, the next one last.
    pub(crate) fn colorless_commanders(&self) -> Vec<u8> {
        let asks = |c: &Commander| c.color.is_none() && self.db.card(c.card).color_as_commander;
        let all = self.apnap().into_iter().rev();
        let of = all.flat_map(|p| {
            let mine = (0..self.commanders.len()).filter(move |i| self.commanders[*i].owner == p);
            mine.rev().filter(|i| asks(&self.commanders[*i])).map(|i| i as u8)
        });
        of.collect()
    }

    /// Their owners choose a colour for them before the game begins. If the
    /// deck needs another one, it is one that the deck needs.
    pub(crate) fn color_commanders(&mut self, mut waiting: Vec<u8>, answer: Option<Choice>) {
        if let (Some(Choice::Color(color)), Some(i)) = (answer, waiting.last()) {
            let c = &mut self.commanders[*i as usize];
            c.color = Some(color);
            let object = c.object;
            self.objects.get_mut(&object).unwrap().chosen = c.chosen();
            self.dirty = true;
            waiting.pop();
        }
        let Some(&i) = waiting.last() else { return };
        let Commander { owner, object, .. } = self.commanders[i as usize];
        let own = self.commander_colors(owner);
        let of_deck = |o: &&Object| o.owner == owner && o.zone != Zone::Outside && o.commander.is_none();
        let deck = self.objects.values().filter(of_deck);
        let mut colors: BTreeSet<Color> = deck.flat_map(|o| self.db.card(o.card).color_identity()).collect();
        colors.retain(|c| !own.contains(c));
        if colors.is_empty() {
            colors.extend(Color::ALL);
        }
        let options = colors.into_iter().map(Choice::Color).collect();
        let kind = DecisionKind::Choose {
            source: object,
            topic: Topic::Color,
            flips: vec![],
        };
        self.ask(owner, kind, options, Task::CommanderColors(waiting));
    }

    /// Whether a card from outside the game fits the commanders of its owner and
    /// has another name than the cards that they have in the game, which are
    /// those of the deck (rule 903.11a).
    pub(crate) fn may_come_in(&self, o: &Object) -> bool {
        let colors = self.commander_colors(o.owner);
        let any = self.commanders.iter().any(|c| c.owner == o.owner);
        let card = self.db.card(o.card);
        let inside = |x: &&Object| x.owner == o.owner && !x.token && x.zone != Zone::Outside;
        // A conspiracy can't be brought into the game (rule 315.3).
        if card.is(CardType::Conspiracy) {
            return false;
        }
        !any || card.color_identity().is_subset(&colors)
            && !self
                .objects
                .values()
                .filter(inside)
                .any(|x| self.db.card(x.card).name == card.name)
    }

    pub(crate) fn add_commander(&mut self, owner: PlayerId, name: &str, players: usize) -> Result<(), String> {
        let card = self.db.find(name).ok_or_else(|| format!("unknown card {name:?}"))?;
        if self.db.card(card).token {
            return Err(format!("{name} is a token and cannot be a commander"));
        }
        let object = self.new_object(card, owner, Zone::Command);
        self.objects.get_mut(&object).unwrap().commander = Some(self.commanders.len() as u8);
        self.players[owner.0 as usize].command.push(object);
        self.commanders.push(Commander::new(card, owner, object, players));
        Ok(())
    }

    /// Generic mana to pay on top: {2} for each earlier time it was cast from
    /// the command zone (rule 903.8).
    pub(crate) fn commander_tax(&self, id: ObjectId) -> u32 {
        let c = self.objects.get(&id).and_then(|o| o.commander);
        c.map_or(0, |c| 2 * self.commanders[c as usize].casts)
    }

    /// Whether one commander has dealt this player too much combat damage.
    pub(crate) fn too_much_commander_damage(&self, p: PlayerId) -> bool {
        let enough = self.config.commander_damage;
        let most = self.commanders.iter().map(|c| c.damage[p.0 as usize]).max();
        enough > 0 && most.is_some_and(|n| n >= enough)
    }

    /// In the Oathbreaker format, a planeswalker leads the deck together with an
    /// instant or sorcery, its signature spell. That one is always on the stack
    /// or in the command zone.
    pub(crate) fn is_signature_spell(&self, id: ObjectId) -> bool {
        let commander = self.objects.get(&id).and_then(|o| o.commander);
        commander.is_some_and(|c| self.commanders[c as usize].is_spell(&self.db))
    }

    /// Whether its owner may cast it from the command zone: a commander always, and
    /// a signature spell while they control their planeswalker.
    pub(crate) fn commander_is_ready(&self, o: &Object) -> bool {
        let leads = |c: &&Commander| c.owner == o.owner && !c.is_spell(&self.db);
        let there = |c: &Commander| {
            let on_field = self.objects.get(&c.object).is_some_and(|x| x.zone == Zone::Battlefield);
            on_field && self.controller(c.object) == Some(o.owner)
        };
        o.commander.is_some() && (!self.is_signature_spell(o.id) || self.commanders.iter().filter(leads).any(there))
    }

    /// Rule 903.9a: commanders that have just been put into a graveyard or
    /// exile. Their owners are asked once. So are those of commanders that
    /// would have gone elsewhere instead of a graveyard.
    pub(crate) fn commanders_to_save(&mut self) -> Vec<Task> {
        let mut out = vec![];
        let order = self.apnap();
        let mut all: Vec<&mut Commander> = self.commanders.iter_mut().collect();
        all.sort_by_key(|c| order.iter().position(|p| *p == c.owner));
        for c in all {
            let Some(o) = self.objects.get(&c.object) else { continue };
            let held = c.bound_for.as_ref().filter(|_| o.zone == Zone::Command);
            if (held.is_some() || matches!(o.zone, Zone::Graveyard | Zone::Exile)) && c.asked != Some(o.id) {
                c.asked = Some(o.id);
                out.push(Task::CommandZone {
                    object: o.id,
                    to: held.map_or(o.zone, |b| b.to),
                    instead: false,
                });
            }
        }
        out
    }

    /// Rule 903.9b: a commander that this effect would put into a hand or
    /// library, if its owner has not been asked yet.
    pub(crate) fn commander_about_to_move(&self, e: &Effect, ctx: &EffectCtx) -> Option<(ObjectId, Zone)> {
        if self.commanders.is_empty() {
            return None;
        }
        let (what, to) = match e {
            Effect::ReturnToHand(s) => (s, Zone::Hand),
            Effect::PutOnLibrary { what, .. } | Effect::ShuffleIntoLibrary(what) => (what, Zone::Library),
            _ => return None,
        };
        let moving = self.live(what, ctx).into_iter().find(|id| self.may_go_home(*id, to));
        moving.map(|id| (id, to))
    }

    /// Whether this is a commander whose owner has not been asked yet.
    fn may_go_home(&self, id: ObjectId, to: Zone) -> bool {
        let asked = self.diverted.iter().any(|(d, _)| *d == id);
        let o = self.objects.get(&id);
        !asked && o.is_some_and(|o| o.commander.is_some() && o.zone != to)
    }

    /// The same for what is about to be paid.
    pub(crate) fn commander_in_costs(
        &self,
        source: ObjectId,
        costs: &[Cost],
        chosen: &[Vec<ObjectId>],
    ) -> Option<(ObjectId, Zone)> {
        if self.commanders.is_empty() {
            return None;
        }
        costs.iter().enumerate().find_map(|(i, c)| {
            let to = match c {
                Cost::Return { .. } | Cost::ReturnThis => Zone::Hand,
                Cost::Put { to, .. } if matches!(to, Zone::Hand | Zone::Library) => *to,
                Cost::ThisToBottom => Zone::Library,
                _ => return None,
            };
            let this = [source];
            let moving = match c {
                Cost::ReturnThis | Cost::ThisToBottom => &this[..],
                _ => chosen.get(i).map_or(&[][..], |c| c),
            };
            let id = moving.iter().copied().find(|id| self.may_go_home(*id, to))?;
            Some((id, to))
        })
    }

    pub(crate) fn command_zone(&mut self, object: ObjectId, to: Zone, instead: bool, answer: Option<Choice>) {
        let Some(o) = self.objects.get(&object) else { return };
        match answer {
            None => self.ask(
                o.owner,
                DecisionKind::CommandZone { object, to },
                vec![Choice::Yes, Choice::No],
                Task::CommandZone { object, to, instead },
            ),
            Some(c) if instead => self.diverted.push((object, c == Choice::Yes)),
            Some(c) if o.zone == Zone::Command => {
                let (owner, commander) = (o.owner, o.commander.unwrap() as usize);
                let bound = self.commanders[commander].bound_for.take();
                if let Some(b) = bound.filter(|_| c == Choice::No) {
                    let bottom = b.bottom;
                    self.move_objects(vec![Move {
                        bottom,
                        ..Move::new(object, b.to)
                    }]);
                    if b.shuffled {
                        self.shuffle(owner);
                    }
                }
            }
            Some(Choice::Yes) => {
                self.move_objects(vec![Move::new(object, Zone::Command)]);
            }
            Some(_) => {}
        }
    }
}
