//! Face-down cards: morph, disguise, manifest, cloak, and cards exiled face
//! down (rules 406.3, 708).

use crate::card::*;
use crate::chars::Characteristics;
use crate::copies::Copied;
use crate::decision::DecisionKind;
use crate::effects::{EffectCtx, Pick, PickThen};
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;

/// How a card came to be face down. That decides what it looks like and how it
/// can be turned face up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceDown {
    /// A 2/2 creature without anything else.
    Morph,
    /// It also has ward {2}.
    Disguise,
    /// Like morph. A creature card can be turned up for its mana cost.
    Manifest,
    /// Like disguise, and turned up like a manifested card.
    Cloak,
    /// Like morph, and it is turned face up right before it becomes tapped,
    /// assigns or deals damage or is dealt damage.
    Masked,
    /// In exile. It has no characteristics at all.
    Exiled,
    /// A conspiracy in the command zone, also without any (rule 315.5b).
    Agenda,
}

impl FaceDown {
    /// Stands for the card in views and events.
    pub fn card(self) -> CardId {
        CardId(
            CardId::BUILT_IN
                + match self {
                    FaceDown::Morph | FaceDown::Manifest | FaceDown::Masked => 0,
                    FaceDown::Disguise | FaceDown::Cloak => 1,
                    FaceDown::Exiled | FaceDown::Agenda => 2,
                },
        )
    }
    fn is_manifest(self) -> bool {
        matches!(self, FaceDown::Manifest | FaceDown::Cloak)
    }
}

impl CardDef {
    /// How the card can be cast face down, if it can (rules 702.37, 702.168).
    pub(crate) fn cast_face_down(&self) -> Option<(FaceDown, &'static str)> {
        self.keywords.iter().find_map(|k| match k {
            Keyword::Morph(_) => Some((FaceDown::Morph, "morph")),
            Keyword::Megamorph(_) => Some((FaceDown::Morph, "megamorph")),
            Keyword::Disguise(_) => Some((FaceDown::Disguise, "disguise")),
            _ => None,
        })
    }
}

impl Object {
    /// The card whose printed values this object would have face up.
    pub(crate) fn true_face(&self) -> CardId {
        self.copied().map_or(self.card.on_side(self.side), |c| c.card)
    }

    /// What it is now, if that is not just what a card says: a copy, or something
    /// face down that is no ordinary 2/2 creature.
    pub(crate) fn shown(&self) -> Option<&Arc<Copied>> {
        match self.face_down {
            Some(_) => self.looks.as_ref(),
            None => self.copied(),
        }
    }
}

impl Game {
    /// Whether this player may look at a face-down card (rules 406.3, 708.5).
    pub(crate) fn knows(&self, p: PlayerId, id: ObjectId) -> bool {
        let Some(o) = self.objects.get(&id) else {
            return self.knows_phased(p, id);
        };
        match (o.face_down, o.zone) {
            (None, _) => true,
            (_, Zone::Exile) => o.seen_by.contains(&p) || self.may_look_at(p, id),
            _ => o.seen_by.contains(&p) || self.look().controller(id) == Some(p) || self.may_look_at(p, id),
        }
    }

    /// Whether the card or a rule says so, such as "you may look at cards exiled
    /// with this".
    fn may_look_at(&self, p: PlayerId, id: ObjectId) -> bool {
        let o = &self.objects[&id];
        let with = o.exiled_by.filter(|_| o.seen_with).and_then(|x| self.objects.get(&x));
        if with.is_some_and(|x| x.zone == Zone::Battlefield && self.look().controller(x.id) == Some(p)) {
            return true;
        }
        self.look().rules_of(p).any(|r| match &r.rule {
            PlayerRule::MayLookAt(what) => self.look().matches(id, what, r.pov()),
            _ => false,
        })
    }

    /// Who may look at a card in exile once may go on (rule 406.3).
    pub(crate) fn note_seen(&mut self) {
        let by_rule = self.rules.iter().any(|r| matches!(r.rule, PlayerRule::MayLookAt(_)));
        if !by_rule && !self.exile.iter().any(|id| self.objects[id].seen_with) {
            return;
        }
        for id in self.exile.clone() {
            for p in 0..self.players.len() {
                let p = self.players[p].id;
                let o = &self.objects[&id];
                if o.face_down.is_some() && !o.seen_by.contains(&p) && self.may_look_at(p, id) {
                    self.objects.get_mut(&id).unwrap().seen_by.push(p);
                }
            }
        }
    }

    /// "This cost is reduced by {1} for each instant card in your graveyard."
    fn less_for_itself(&self, costs: &Costs, id: ObjectId, p: PlayerId) -> Costs {
        let ctx = EffectCtx::new(id, p);
        let mut less = 0;
        let mut out = costs.clone();
        out.0.retain(|c| match c {
            Cost::LessForIt(v) => {
                less += self.look().value(v, &ctx);
                false
            }
            _ => true,
        });
        out.cheaper(less)
    }

    /// The costs for which a face-down permanent can be turned up, and what
    /// happens then (rules 702.37e, 702.168d, 701.40b, 701.58b).
    pub(crate) fn turn_up_costs(&self, id: ObjectId) -> Vec<(Costs, Vec<Effect>)> {
        let o = &self.objects[&id];
        let Some(how) = o.face_down else { return vec![] };
        let turn = vec![Effect::TurnFaceUp(Sel::This)];
        let mut out = vec![];
        // "All morph costs cost {2} more."
        let less = |r: &PlayerRule| match r {
            PlayerRule::SpecialAction { name, less, .. } if name == "morph" => *less,
            _ => 0,
        };
        let p = self.cache.get(&id).map_or(o.owner, |c| c.controller);
        let less: i32 = self.look().rules_of(p).map(|r| less(&r.rule)).sum();
        let morph = |c: &Costs| c.cheaper(less);
        for k in &self.if_face_up(id).keywords {
            match k {
                Keyword::Morph(c) => out.push((morph(c), turn.clone())),
                Keyword::Disguise(c) => out.push((self.less_for_itself(c, id, p), turn.clone())),
                Keyword::Megamorph(c) => {
                    let grow = Effect::PutCounters {
                        on: Sel::This,
                        kind: counters::PLUS_ONE.into(),
                        count: Value::N(1),
                    };
                    out.push((morph(c), vec![grow, Effect::TurnFaceUp(Sel::This)]));
                }
                _ => {}
            }
        }
        // This is about the card, even if it is a copy of something else.
        let card = self.db.card(o.card.on_side(o.side));
        if let (true, true, Some(cost)) = (how.is_manifest(), card.is(CardType::Creature), &card.cost) {
            let cost = cost.clone().into();
            // For its morph cost it is the same.
            if out.iter().all(|(c, _)| *c != cost) {
                out.push((cost, turn));
            }
        }
        out
    }

    /// What a face-down permanent would be face up, so that it can have morph
    /// (rule 702.37e).
    fn if_face_up(&self, id: ObjectId) -> Arc<Characteristics> {
        let o = &self.objects[&id];
        let changes = |m: &Modification| m.touches_keywords();
        if !self.all_gives().any(changes) {
            return match o.copied() {
                Some(c) => c.base(&self.db).clone(),
                None => self.db.base(o.true_face()).clone(),
            };
        }
        let mut g = self.clone();
        g.objects.get_mut(&id).unwrap().face_down = None;
        g.compute_characteristics().remove(&id).unwrap()
    }

    pub(crate) fn stays_face_down(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        c.is_some_and(|c| c.restricted(Restriction::CantBeTurnedFaceUp))
    }

    /// An effect turns this up: a permanent, a card in exile or a conspiracy.
    pub(crate) fn turn_up_by_effect(&mut self, id: ObjectId, ctx: &EffectCtx) {
        let o = &self.objects[&id];
        let (zone, was) = (o.zone, o.face_down.is_some());
        if zone == Zone::Exile {
            self.objects.get_mut(&id).unwrap().face_down = None;
            self.dirty = true;
            return;
        }
        self.turn_face_up(id, if id == ctx.source { ctx.x } else { 0 });
        if zone == Zone::Battlefield && was && self.objects[&id].face_down.is_none() {
            self.emit(Event::PlayerDid {
                player: ctx.controller,
                word: "turns a permanent face up".into(),
                object: Some(id),
                amount: 0,
            });
        }
    }

    /// `x` is the X of its morph cost.
    pub(crate) fn turn_face_up(&mut self, id: ObjectId, x: u32) {
        let Some(o) = self.objects.get(&id).filter(|o| o.face_down.is_some()) else {
            return;
        };
        if self.stays_face_down(id) {
            return;
        }
        if o.face_down == Some(FaceDown::Agenda) {
            let card = o.true_face();
            self.objects.get_mut(&id).unwrap().face_down = None;
            self.dirty = true;
            self.refresh();
            return self.emit(Event::TurnedFaceUp { object: id, card });
        }
        let card = o.card.on_side(o.side);
        let permanent = self.db.card(card).is_permanent() && self.parts_can_turn_up(o);
        let controller = self.cache[&id].controller;
        if !permanent {
            // It is shown and stays face down (rule 701.40g).
            self.events.push(Event::Revealed {
                player: controller,
                object: id,
                card,
            });
            return;
        }
        self.new_timestamp(id); // Rule 613.7f.
        let o = self.objects.get_mut(&id).unwrap();
        (o.face_down, o.looks) = (None, None);
        for c in &mut o.made_of {
            (c.face_down, c.looks) = (None, None);
        }
        o.cast.x = x;
        self.put_together(id);
        let face = self.objects[&id].true_face();
        self.dirty = true;
        self.refresh();
        let ctx = EffectCtx {
            x,
            ..EffectCtx::new(id, controller)
        };
        let first = |a: &Ability| match a {
            Ability::AsTurnedFaceUp(effects) => effects.clone(),
            _ => vec![],
        };
        self.emit_after(Event::TurnedFaceUp { object: id, card: face }, ctx, first);
    }

    /// Tells everybody about this event once these effects of the permanent
    /// have happened: whatever it becomes by them can trigger (rule 708.11).
    pub(crate) fn emit_after(&mut self, ev: Event, ctx: EffectCtx, first: impl Fn(&Ability) -> Vec<Effect>) {
        let queue: VecDeque<Effect> = self.cache[&ctx.source]
            .abilities
            .iter()
            .flat_map(|a| first(a))
            .collect();
        if queue.is_empty() {
            self.emit(ev);
            return;
        }
        self.agenda.push(Task::Emit(ev));
        self.agenda.push(Task::Effects { ctx, queue });
    }

    /// These can't do or suffer anything as long as they wear a mask.
    pub(crate) fn unmask(&mut self, ids: impl IntoIterator<Item = ObjectId>) {
        for id in ids {
            let o = self.objects.get(&id);
            if o.is_some_and(|o| o.face_down == Some(FaceDown::Masked) && o.zone == Zone::Battlefield) {
                self.turn_face_up(id, 0);
            }
        }
    }

    /// Turns these permanents face down. Each is a 2/2 creature then, or what
    /// the effect says (rule 708.2).
    pub(crate) fn turn_these_down(&mut self, what: &Sel, looks: Vec<Modification>, ctx: &EffectCtx) {
        let all = self.on_battlefield(what, ctx);
        let looks = self.looks_face_down(looks, ctx);
        let turn = |g: &mut Game| all.iter().for_each(|id| g.turn_face_down(*id, looks.clone()));
        self.changing(&all, |o| o.face_down.is_some(), turn);
    }

    fn turn_face_down(&mut self, id: ObjectId, looks: Option<Arc<Copied>>) {
        let o = &self.objects[&id];
        if o.face_down.is_some() || self.stays_face_up(o) {
            return;
        }
        self.new_timestamp(id);
        let o = self.objects.get_mut(&id).unwrap();
        o.face_down = Some(FaceDown::Morph);
        for c in &mut o.made_of {
            (c.face_down, c.looks) = (Some(FaceDown::Morph), looks.clone());
        }
        o.looks = looks;
        self.dirty = true;
        self.refresh();
        self.emit(Event::TurnedFaceDown { object: id });
    }

    /// Puts cards onto the battlefield face down (rules 701.40, 701.58).
    pub(crate) fn manifest(
        &mut self,
        cards: Vec<ObjectId>,
        controller: PlayerId,
        how: FaceDown,
        tapped: bool,
    ) -> Vec<Target> {
        let put = |id| Move {
            tapped,
            controller: Some(controller),
            face_down: Some(how),
            ..Move::new(id, Zone::Battlefield)
        };
        // From a library they come one at a time (rules 701.40e, 701.58e).
        let (from_library, others): (Vec<ObjectId>, Vec<ObjectId>) =
            cards.iter().partition(|id| self.objects[id].zone == Zone::Library);
        let mut new = vec![];
        for id in from_library {
            new.extend(self.move_objects(vec![put(id)]));
        }
        if !others.is_empty() {
            new.extend(self.move_objects(others.into_iter().map(put).collect()));
        }
        new.into_iter().flatten().map(Target::Object).collect()
    }

    /// Mixes these face-down cards in exile. The objects stay the same, but
    /// which card is which of them is new.
    pub(crate) fn shuffle_pile(&mut self, pile: &[ObjectId]) {
        let mut cards: Vec<Object> = pile.iter().map(|id| self.objects[id].clone()).collect();
        self.rng.shuffle(&mut cards);
        for (id, o) in pile.iter().zip(cards) {
            if let Some(c) = o.commander {
                self.commanders[c as usize].object = *id;
            }
            self.objects.insert(*id, Object { id: *id, ..o });
        }
        self.dirty = true;
    }

    /// "It's a Forest land": what it is instead of a 2/2 creature.
    fn looks_face_down(&self, looks: Vec<Modification>, ctx: &EffectCtx) -> Option<Arc<Copied>> {
        let looks = self.settled(looks, ctx);
        (!looks.is_empty()).then(|| Arc::new(Copied::new(FaceDown::Morph.card(), looks)))
    }

    /// Whether this could enter face down like that.
    pub(crate) fn can_enter_face_down(&self, id: ObjectId, looks: &[Modification], ctx: &EffectCtx) -> bool {
        let looks = self.looks_face_down(looks.to_vec(), ctx);
        !self.cant_enter_face_down(id, FaceDown::Morph, looks.as_deref())
    }

    /// "Put it onto the battlefield face down." Any card can be, and one with morph
    /// can be turned up again (rule 708.3).
    pub(crate) fn put_face_down(
        &mut self,
        ids: Vec<ObjectId>,
        who: Option<PlayerId>,
        tapped: bool,
        looks: Vec<Modification>,
        ctx: &EffectCtx,
    ) {
        let looks = self.looks_face_down(looks, ctx);
        let put = |id| Move {
            controller: who,
            face_down: Some(FaceDown::Morph),
            looks: looks.clone(),
            tapped,
            ..Move::new(id, Zone::Battlefield)
        };
        self.move_and_remember(ids, put);
    }

    /// Looks at the top two cards, manifests one of them and puts the other
    /// into the graveyard (rule 701.62).
    pub(crate) fn manifest_dread(&mut self, p: PlayerId) {
        let cards: Vec<ObjectId> = self.player(p).library.iter().rev().take(2).copied().collect();
        if cards.is_empty() {
            self.set_last(vec![]);
            return;
        }
        let then = PickThen::ManifestDread { cards: cards.clone() };
        self.agenda.push(Task::Pick(Pick::new(
            p,
            DecisionKind::ChooseToManifest,
            cards,
            1,
            1,
            then,
        )));
    }
}
