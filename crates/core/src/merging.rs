//! Permanents that are made of more than one card: melded ones (rules 701.42,
//! 713), and creatures that others merged with (rules 702.140, 731).

use crate::card::*;
use crate::chars::Characteristics;
use crate::copies::Copied;
use crate::decision::*;
use crate::effects::{EffectCtx, Pick, PickThen};
use crate::entering::{Arrival, Entering, Then};
use crate::event::Event;
use crate::face_down::FaceDown;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// One of the cards or tokens that a permanent is made of, as it was before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub card: CardId,
    pub side: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub token: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) copies: Option<Arc<Copied>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) face_down: Option<FaceDown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) looks: Option<Arc<Copied>>,
    /// Index into [`Game::commanders`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) commander: Option<u8>,
    /// The two cards behind a melded one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) melded: Vec<RealCard>,
}

/// A card and the commander that it is, if it is one.
pub(crate) type RealCard = (CardId, Option<u8>);

impl Component {
    fn face(&self) -> CardId {
        self.copies.as_ref().map_or(self.card.on_side(self.side), |c| c.card)
    }

    /// What it adds to a permanent that it is under (rule 702.140e).
    fn abilities(&self, g: &Game) -> Vec<Modification> {
        if self.face_down.is_some() {
            return vec![];
        }
        let def = g.db.card(self.face());
        let keywords = def.keywords.iter().cloned().map(Modification::AddKeyword);
        let mut out: Vec<_> = keywords.collect();
        out.extend(def.abilities.iter().cloned().map(Modification::AddAbility));
        let given = |m: &&Modification| matches!(m, Modification::AddKeyword(_) | Modification::AddAbility(_));
        out.extend(self.copies.iter().flat_map(|c| &c.except).filter(given).cloned());
        out
    }
}

impl Object {
    /// How many real cards it is, without tokens and copies of cards: more
    /// than one if it is a melded or merged permanent.
    pub fn cards(&self) -> usize {
        let cards = |c: &Component| if c.token { 0 } else { c.melded.len().max(1) };
        match self.made_of.is_empty() {
            true => (!self.token).into(),
            false => self.made_of.iter().map(cards).sum(),
        }
    }
    /// Everything that it is made of, from the top to the bottom.
    pub(crate) fn components(&self) -> Vec<Component> {
        if !self.made_of.is_empty() {
            return self.made_of.clone();
        }
        vec![Component {
            card: self.card,
            side: self.side,
            token: self.token,
            copies: self.copies.clone(),
            face_down: self.face_down,
            looks: self.looks.clone(),
            commander: self.commander,
            melded: vec![],
        }]
    }

    /// The cards that are left of it when it leaves the battlefield.
    pub(crate) fn real_cards(&self) -> Vec<RealCard> {
        let cards = |c: &Component| match &c.melded[..] {
            [] if c.token => vec![],
            [] => vec![(c.card, c.commander)],
            both => both.to_vec(),
        };
        self.made_of.iter().flat_map(cards).collect()
    }

    /// What everybody can see under the topmost part.
    pub(crate) fn below(&self) -> impl Iterator<Item = CardId> + '_ {
        let seen = |c: &Component| c.face_down.map_or(c.face(), FaceDown::card);
        self.made_of.iter().skip(1).map(seen)
    }

    /// The number of times that it has mutated.
    pub(crate) fn times_mutated(&self) -> i32 {
        self.made_of.len().saturating_sub(1) as i32
    }
}

impl Game {
    /// Gives a merged permanent the values of what is on top, and the
    /// abilities of everything (rules 702.140e, 731.2a).
    pub(crate) fn put_together(&mut self, id: ObjectId) {
        let o = &self.objects[&id];
        let [top, below @ ..] = &o.made_of[..] else { return };
        let mut copies = top.copies.clone();
        if !below.is_empty() {
            let mut all = top.copies.as_ref().map_or(vec![], |c| c.except.clone());
            all.extend(below.iter().flat_map(|c| c.abilities(self)));
            let card = top.face();
            let flips = self.db.card(card.front()).layout == Layout::Flip;
            let flipped = flips.then(|| Arc::new(Copied::new(card.on_side(1), all.clone())));
            let mut whole = Copied::new(card, all);
            whole.flipped = flipped;
            whole.one_face = top.copies.as_ref().is_some_and(|c| c.one_face);
            copies = Some(Arc::new(whole));
        }
        let top = top.clone();
        let commander = o.real_cards().iter().find_map(|c| c.1);
        let o = self.objects.get_mut(&id).unwrap();
        o.card = top.card;
        o.side = top.side;
        o.token = top.token;
        o.face_down = top.face_down;
        o.looks = top.looks;
        o.copies = copies;
        o.commander = commander;
        self.dirty = true;
    }

    // ---- Mutate ----

    /// What a mutating creature spell merges with, if it is one.
    pub(crate) fn mutates(&self, item: &StackItem) -> Option<ObjectId> {
        if !item.is_spell() || self.objects[&item.id].cast.way != "mutate" {
            return None;
        }
        item.targets().next()?.object()
    }

    /// Makes it an ordinary creature spell again (rule 702.140b).
    pub(crate) fn stop_mutating(&mut self, id: ObjectId) -> bool {
        let o = self.objects.get_mut(&id).unwrap();
        let did = o.cast.way == "mutate";
        if did {
            o.cast.way = String::new();
        }
        did
    }

    /// The controller of the spell chooses if it goes on top (rule 702.140c).
    pub(crate) fn ask_how_to_merge(&mut self, player: PlayerId, spell: ObjectId, with: ObjectId) {
        let kind = DecisionKind::MergeOnTop { spell, with };
        let options = vec![Choice::Yes, Choice::No];
        self.ask(player, kind, options, Task::Merge { player, spell, with });
    }

    /// The spell becomes a part of the creature, which stays the same object
    /// (rules 731.2b, 731.2c).
    pub(crate) fn merge(&mut self, spell: ObjectId, with: ObjectId, on_top: bool) {
        self.off_stack(spell);
        let Some((_, mut lki)) = self.last_known(spell) else {
            return;
        };
        lki.became = Some(with);
        lki.went = Some(Zone::Battlefield);
        self.lki.insert(spell, lki);
        let part = self.objects.remove(&spell).unwrap();
        self.move_stickers(part.stickers.clone(), with);
        let part = part.components();
        for (_, commander) in part.iter().map(|c| (c.card, c.commander)) {
            if let Some(c) = commander {
                self.commanders[c as usize].object = with;
            }
        }
        let host = self.objects.get_mut(&with).unwrap();
        let mut all = host.components();
        let at = if on_top { 0 } else { all.len() };
        all.splice(at..at, part);
        host.made_of = all;
        self.put_together(with);
        // Effects on the spell are about the creature now (rule 702.140f).
        for f in &mut self.floating {
            f.objects.iter_mut().filter(|x| **x == spell).for_each(|x| *x = with);
        }
        self.refresh();
        let word = "mutates".into();
        self.emit(Event::Did {
            object: with,
            word,
            to: None,
        });
    }

    // ---- Meld ----

    /// Melds these two cards if they belong together. Others stay where they
    /// are (rules 701.42b, 701.42c).
    pub(crate) fn meld(
        &mut self,
        cards: Vec<ObjectId>,
        into: &str,
        tapped: bool,
        attacks: Vec<Target>,
        ctx: &EffectCtx,
    ) {
        self.set_last(vec![]);
        let Some(card) = self.db.find(into) else { return };
        let mut missing = self.db.card(card).melds.clone();
        let mut pair = vec![];
        for id in cards {
            let o = &self.objects[&id];
            let name = self.db.card(o.card.front()).key().to_string();
            if let Some(i) = missing.iter().position(|n| *n == name).filter(|_| !o.token) {
                missing.remove(i);
                pair.push(id);
            }
        }
        let [one, other] = pair[..] else { return };
        if !missing.is_empty() {
            return;
        }
        let arrival = Arrival {
            tapped,
            attacks,
            copies: Some(Arc::new(Copied::new(card, vec![]))),
            melds: Some(other),
            ..Arrival::new(one, ctx.controller)
        };
        self.enter(Entering {
            all: vec![arrival],
            then: Then::Nothing,
        });
    }

    /// Whoever exiles a melded or merged permanent says in which order its cards came
    /// (rule 713.8b). Only what is about the last one that it exiled cares.
    pub(crate) fn which_half_came_last(&mut self, gone: &[ObjectId], ctx: &EffectCtx) {
        let whole = gone.iter().filter_map(|id| self.lki.get(id));
        let cards = whole.filter(|l| !l.others.is_empty()).map(|l| {
            let all = l.became.into_iter().chain(l.others.iter().copied());
            all.filter(|id| self.objects.get(id).is_some_and(|o| o.exiled_by == Some(ctx.source)))
        });
        let cards: Vec<Vec<ObjectId>> = cards.map(Iterator::collect).collect();
        let Some(cards) = cards.into_iter().find(|c| c.len() > 1) else {
            return;
        };
        let says = |c: &Characteristics| c.abilities.iter().any(|a| format!("{a:?}").contains("Newest("));
        if !self.look().chars(ctx.source).is_some_and(says) {
            return;
        }
        let kind = DecisionKind::LastExiled { source: ctx.source };
        let then = PickThen::CameLast;
        self.agenda
            .push(Task::Pick(Pick::new(ctx.controller, kind, cards, 1, 1, then)));
    }

    /// The other card stops being an object of its own as the two are melded.
    pub(crate) fn take_for_meld(&mut self, id: ObjectId, into: ObjectId) -> Option<RealCard> {
        let (_, mut lki) = self.last_known(id)?;
        lki.became = Some(into);
        lki.went = Some(Zone::Battlefield);
        self.lki.insert(id, lki);
        let o = self.objects.remove(&id)?;
        if let Some(list) = self.zone_list(o.zone, o.owner) {
            list.retain(|x| *x != id);
        }
        self.move_stickers(o.stickers, into);
        Some((o.card, o.commander))
    }

    // ---- Turning over ----

    /// Transforms every part that has another face (rule 731.2i).
    pub(crate) fn turn_components(&mut self, id: ObjectId) -> bool {
        let turns = |c: &Component| {
            let copies_one = c.token && c.copies.as_ref().is_some_and(|c| c.one_face);
            let back = c.card.on_side(1 - c.side.min(1));
            self.db.card(c.card.front()).layout == Layout::Transform && !copies_one && self.db.card(back).is_permanent()
        };
        let which: Vec<bool> = self.objects[&id].made_of.iter().map(turns).collect();
        if !which.contains(&true) {
            return false;
        }
        self.new_timestamp(id);
        let turned = self.new_id();
        let o = self.objects.get_mut(&id).unwrap();
        o.turned = turned;
        for (c, _) in o.made_of.iter_mut().zip(which).filter(|(_, turns)| *turns) {
            c.side = 1 - c.side.min(1);
            if let Some(x) = c.copies.as_ref().filter(|_| c.token) {
                c.copies = Some(Arc::new(Copied::new(x.card.on_side(c.side), x.except.clone())));
            }
        }
        self.put_together(id);
        true
    }

    /// Whether every face-down part can be turned up (rule 731.2g).
    pub(crate) fn parts_can_turn_up(&self, o: &Object) -> bool {
        let mut hidden = o.made_of.iter().filter(|c| c.face_down.is_some());
        hidden.all(|c| self.db.card(c.card.on_side(c.side)).is_permanent())
    }

    /// Whether a part has two faces, so that it can't be turned face down
    /// (rules 712.13, 713.7, 731.2j).
    pub(crate) fn stays_face_up(&self, o: &Object) -> bool {
        let fixed = |card: CardId| {
            let layout = self.db.card(card.front()).layout;
            matches!(layout, Layout::Transform | Layout::Modal | Layout::Melded) || self.in_a_meld_pair(card)
        };
        fixed(o.card) || o.made_of.iter().any(|c| fixed(c.card))
    }

    fn in_a_meld_pair(&self, card: CardId) -> bool {
        let name = self.db.card(card.front()).key();
        self.used
            .iter()
            .any(|c| self.db.card(*c).melds.iter().any(|n| n == name))
    }
}
