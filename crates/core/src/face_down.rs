//! Face-down cards: morph, disguise, manifest, cloak, and cards exiled face
//! down (rules 406.3, 708).

use crate::card::*;
use crate::chars::Characteristics;
use crate::decision::DecisionKind;
use crate::effects::{EffectCtx, Pick, PickThen};
use crate::event::Event;
use crate::game::*;
use crate::mana::ManaCost;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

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
    /// In exile. It has no characteristics at all.
    Exiled,
}

impl FaceDown {
    /// Stands for the card in views and events.
    pub fn card(self) -> CardId {
        CardId(
            CardId::HIDDEN
                + match self {
                    FaceDown::Morph | FaceDown::Manifest => 0,
                    FaceDown::Disguise | FaceDown::Cloak => 1,
                    FaceDown::Exiled => 2,
                },
        )
    }
    fn is_manifest(self) -> bool {
        matches!(self, FaceDown::Manifest | FaceDown::Cloak)
    }
}

/// What everybody sees instead of a face-down card.
pub(crate) fn hidden(id: CardId) -> &'static (Arc<CardDef>, Arc<Characteristics>) {
    static CELL: OnceLock<Vec<(Arc<CardDef>, Arc<Characteristics>)>> = OnceLock::new();
    let all = CELL.get_or_init(|| {
        let plain = CardDef {
            types: vec![CardType::Creature],
            colors: Some(vec![]),
            power: Some(2),
            toughness: Some(2),
            text: "Face down.".into(),
            ..CardDef::default()
        };
        let ward = CardDef {
            keywords: vec![Keyword::Ward(ManaCost::generic(2).into())],
            text: "Face down. Ward {2}.".into(),
            ..plain.clone()
        };
        let unknown = CardDef {
            text: "Face down.".into(),
            ..CardDef::default()
        };
        let ready = |d: CardDef| {
            let base = Characteristics::printed(&d);
            (Arc::new(d), Arc::new(base))
        };
        [plain, ward, unknown].into_iter().map(ready).collect()
    });
    &all[(id.front().0 - CardId::HIDDEN) as usize]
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
}

impl Game {
    /// Whether this player may look at a face-down card (rules 406.3, 708.5).
    pub(crate) fn knows(&self, p: PlayerId, id: ObjectId) -> bool {
        let Some(o) = self.objects.get(&id) else { return false };
        match (o.face_down, o.zone) {
            (None, _) => true,
            (_, Zone::Exile) => o.seen_by.contains(&p),
            _ => o.seen_by.contains(&p) || self.look().controller(id) == Some(p),
        }
    }

    /// The costs for which a face-down permanent can be turned up, and what
    /// happens then (rules 702.37e, 702.168d, 701.40b, 701.58b).
    pub(crate) fn turn_up_costs(&self, id: ObjectId) -> Vec<(Costs, Vec<Effect>)> {
        let o = &self.objects[&id];
        let Some(how) = o.face_down else { return vec![] };
        let turn = vec![Effect::TurnFaceUp(Sel::This)];
        let mut out = vec![];
        for k in &self.if_face_up(id).keywords {
            match k {
                Keyword::Morph(c) | Keyword::Disguise(c) => out.push((c.clone(), turn.clone())),
                Keyword::Megamorph(c) => {
                    let grow = Effect::PutCounters {
                        on: Sel::This,
                        kind: counters::PLUS_ONE.into(),
                        count: Value::N(1),
                    };
                    out.push((c.clone(), vec![grow, Effect::TurnFaceUp(Sel::This)]));
                }
                _ => {}
            }
        }
        // This is about the card, even if it is a copy of something else.
        let card = self.db.card(o.card.on_side(o.side));
        if let (true, true, Some(cost)) = (how.is_manifest(), card.is(CardType::Creature), &card.cost) {
            out.push((cost.clone().into(), turn));
        }
        out
    }

    /// What a face-down permanent would be face up, so that it can have morph
    /// (rule 702.37e).
    fn if_face_up(&self, id: ObjectId) -> Arc<Characteristics> {
        use Modification::*;
        let o = &self.objects[&id];
        let changes = |m: &Modification| matches!(m, LoseAllAbilities | RemoveKeyword(_) | AddKeyword(_));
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

    /// `x` is the X of its morph cost.
    pub(crate) fn turn_face_up(&mut self, id: ObjectId, x: u32) {
        let timestamp = self.tick(); // Rule 613.7g.
        let Some(o) = self.objects.get_mut(&id).filter(|o| o.face_down.is_some()) else {
            return;
        };
        let (face, card) = (o.true_face(), o.card.on_side(o.side));
        let controller = self.cache[&id].controller;
        if !self.db.card(card).is_permanent() {
            // It is shown and stays face down (rule 701.40g).
            self.events.push(Event::Revealed {
                player: controller,
                object: id,
                card,
            });
            return;
        }
        o.face_down = None;
        o.timestamp = timestamp;
        o.cast.x = x;
        self.dirty = true;
        self.refresh();
        let mut first = vec![];
        for a in &self.cache[&id].abilities {
            if let Ability::AsTurnedFaceUp(effects) = &**a {
                first.extend(effects.clone());
            }
        }
        let turned = Event::TurnedFaceUp { object: id, card: face };
        if first.is_empty() {
            self.emit(turned);
            return;
        }
        // Whatever it becomes now can trigger (rule 708.11).
        self.agenda.push(Task::Emit(turned));
        let ctx = EffectCtx {
            x,
            ..EffectCtx::new(id, controller)
        };
        let queue = first.into();
        self.agenda.push(Task::Effects { ctx, queue });
    }

    pub(crate) fn turn_face_down(&mut self, id: ObjectId) {
        let timestamp = self.tick();
        let o = &self.objects[&id];
        // Double-faced permanents stay as they are (rule 712.13).
        let two_faces = matches!(self.db.card(o.card.front()).layout, Layout::Transform | Layout::Modal);
        if o.face_down.is_some() || two_faces {
            return;
        }
        let o = self.objects.get_mut(&id).unwrap();
        o.face_down = Some(FaceDown::Morph);
        o.timestamp = timestamp;
        self.dirty = true;
        self.refresh();
        self.emit(Event::TurnedFaceDown { object: id });
    }

    /// Puts cards onto the battlefield face down (rules 701.40, 701.58).
    pub(crate) fn manifest(&mut self, cards: Vec<ObjectId>, controller: PlayerId, how: FaceDown) -> Vec<Target> {
        let put = |id| Move {
            controller: Some(controller),
            face_down: Some(how),
            ..Move::new(id, Zone::Battlefield)
        };
        let new = self.move_objects(cards.into_iter().map(put).collect());
        new.into_iter().flatten().map(Target::Object).collect()
    }

    /// Looks at the top two cards, manifests one of them and puts the other
    /// into the graveyard (rule 701.62).
    pub(crate) fn manifest_dread(&mut self, p: PlayerId) {
        let cards: Vec<ObjectId> = self.player(p).library.iter().rev().take(2).copied().collect();
        if cards.is_empty() {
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
