//! Showing cards, and choosing among cards or permanents without targeting
//! them: "look at the top five cards of your library", "you choose a nonland
//! card from it", "return a land you control to its owner's hand".

use crate::card::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Choosing some of these, one at a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Selecting {
    pub player: PlayerId,
    ctx: EffectCtx,
    /// Everything it is chosen from, and what can still be chosen.
    all: Vec<ObjectId>,
    open: Vec<ObjectId>,
    picked: Vec<ObjectId>,
    min: u32,
    max: u32,
    limit: Option<PickLimit>,
    reveal: bool,
}

/// Two piles, of which one is chosen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Piles {
    pub player: PlayerId,
    source: ObjectId,
    piles: [Vec<ObjectId>; 2],
}

const PILES: [&str; 2] = ["the first pile", "the second pile"];

fn targets(ids: &[ObjectId]) -> Vec<Target> {
    ids.iter().copied().map(Target::Object).collect()
}

impl Game {
    /// Whether the player can't see this card by the rules of its zone.
    fn unseen(&self, p: PlayerId, id: ObjectId) -> bool {
        !self.shown.contains(&(p, id))
            && self.objects.get(&id).is_some_and(|o| match o.zone {
                Zone::Library => true,
                Zone::Hand | Zone::Outside => o.owner != p,
                _ => o.face_down.is_some() && !self.knows(p, id),
            })
    }

    /// The player sees these until the spell or ability is done.
    fn show(&mut self, p: PlayerId, ids: &[ObjectId]) -> bool {
        let new: Vec<_> = ids
            .iter()
            .filter(|id| self.unseen(p, **id))
            .map(|id| (p, *id))
            .collect();
        self.shown.extend(&new);
        !new.is_empty()
    }

    /// Shows the player cards, with nothing to decide but to go on.
    pub(crate) fn look_at(&mut self, s: &Sel, ctx: &EffectCtx) {
        let ids = self.look().objects(s, ctx);
        self.set_last(targets(&ids));
        self.note_picked(None);
        self.note_picked(Some(targets(&ids)));
        if self.show(ctx.controller, &ids) {
            let kind = DecisionKind::Look { source: ctx.source };
            self.ask(ctx.controller, kind, vec![Choice::Done], Task::Seen);
        }
    }

    /// Shows cards to everyone.
    pub(crate) fn reveal_all(&mut self, s: &Sel, ctx: &EffectCtx) {
        let ids = self.look().objects(s, ctx);
        self.reveal_these(&ids);
        self.set_last(targets(&ids));
        self.note_picked(None);
        self.note_picked(Some(targets(&ids)));
    }

    fn reveal_these(&mut self, ids: &[ObjectId]) {
        let players: Vec<PlayerId> = self.players.iter().map(|p| p.id).collect();
        for p in players {
            self.show(p, ids);
        }
        for id in ids {
            let Some(o) = self.objects.get(id) else { continue };
            if matches!(o.zone, Zone::Library | Zone::Hand | Zone::Outside) || o.face_down.is_some() {
                self.reveal(o.owner, *id);
            }
        }
    }

    /// See [`Effect::Pick`].
    pub(crate) fn begin_to_pick(&mut self, how: PickSome, ctx: &EffectCtx) {
        if !how.more {
            self.set_last(vec![]);
            self.note_picked(None);
        }
        self.set_rest(vec![]);
        for p in self.look().players(&how.who, ctx).into_iter().rev() {
            let ctx = ctx.about(&how.who, p);
            let look = self.look();
            let all: Vec<ObjectId> = look.objects(&how.from, &ctx);
            let all: Vec<ObjectId> = all.into_iter().filter(|id| self.objects.contains_key(id)).collect();
            let open: Vec<ObjectId> = all
                .iter()
                .copied()
                .filter(|id| look.matches(*id, &how.what, ctx.pov()))
                .collect();
            let n = look.value(&how.count, &ctx).max(0) as u32;
            let (min, max) = match &how {
                h if h.all => (u32::MAX, u32::MAX),
                h if h.any_number => (0, u32::MAX),
                h if h.up_to => (0, n),
                _ => (n, n),
            };
            let mut s = Selecting {
                player: p,
                ctx,
                all,
                open,
                picked: vec![],
                min,
                max,
                limit: how.limit.clone(),
                reveal: how.reveal,
            };
            if how.random {
                self.rng.shuffle(&mut s.open);
                s.picked = s.open.iter().copied().take(s.max as usize).collect();
                s.max = 0;
            }
            self.agenda.push(Task::Select(s));
        }
    }

    /// What can still be picked within the limit.
    fn pickable(&self, s: &Selecting) -> Vec<ObjectId> {
        let look = self.look();
        let of = |ids: Vec<ObjectId>| EffectCtx {
            last: targets(&ids),
            ..s.ctx.clone()
        };
        let mut open = s.open.clone();
        open.retain(|id| match &s.limit {
            None => true,
            Some(PickLimit::Total { of: what, at_most }) => {
                let all = s.picked.iter().chain([id]);
                let total: i32 = all.map(|id| look.greatest(&Sel::Last, *what, &of(vec![*id]))).sum();
                total <= look.value(at_most, &s.ctx)
            }
            Some(PickLimit::Different(what)) => {
                let mut others = s.picked.iter();
                others.all(|o| look.kinds(&Sel::Last, *what, &of(vec![*o, *id])) > 1)
            }
        });
        open
    }

    pub(crate) fn select_some(&mut self, mut s: Selecting, answer: Option<Choice>) {
        let first = answer.is_none();
        let mut done = false;
        match answer {
            Some(Choice::Object(id)) => {
                s.open.retain(|o| *o != id);
                s.picked.push(id);
            }
            Some(_) => done = true,
            None => {}
        }
        let left = s.max.saturating_sub(s.picked.len() as u32);
        let open = if done || left == 0 { vec![] } else { self.pickable(&s) };
        if s.limit.is_none() && s.picked.len() + open.len() <= s.min as usize {
            // No choice left.
            s.picked.extend(&open);
        } else if !open.is_empty() {
            self.show(s.player, &s.all.clone());
            let mut options: Vec<Choice> = open.iter().map(|o| Choice::Object(*o)).collect();
            if s.picked.len() as u32 >= s.min {
                options.push(Choice::Done);
            }
            let kind = DecisionKind::Pick {
                source: s.ctx.source,
                left: left.min(open.len() as u32),
                then: self.what_follows(),
            };
            return self.ask(s.player, kind, options, Task::Select(s));
        }
        // Whoever looks at cards sees them even if none of them can be chosen.
        if first && s.max > 0 && s.picked.is_empty() && self.show(s.player, &s.all.clone()) {
            let (player, kind) = (s.player, DecisionKind::Look { source: s.ctx.source });
            s.max = 0;
            return self.ask(player, kind, vec![Choice::Done], Task::Select(s));
        }
        if s.reveal {
            self.reveal_these(&s.picked);
        }
        let rest: Vec<ObjectId> = s.all.iter().copied().filter(|id| !s.picked.contains(id)).collect();
        self.add_last(targets(&s.picked));
        self.note_picked(Some(targets(&s.picked)));
        self.add_rest(targets(&rest));
    }

    /// What the resolving spell or ability does next.
    fn what_follows(&self) -> Vec<Effect> {
        let mut tasks = self.agenda.iter().rev();
        tasks
            .find_map(|t| match t {
                Task::Effects { queue, .. } => Some(queue.iter().cloned().collect()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// See [`Effect::ChoosePile`].
    pub(crate) fn choose_pile(&mut self, who: &Sel, ctx: &EffectCtx) {
        let Some(player) = self.look().players(who, ctx).first().copied() else {
            return;
        };
        let look = self.look();
        let piles = [look.objects(&Sel::Last, ctx), look.objects(&Sel::Rest, ctx)];
        self.agenda.push(Task::Pile(Piles {
            player,
            source: ctx.source,
            piles,
        }));
    }

    pub(crate) fn take_pile(&mut self, p: Piles, answer: Option<Choice>) {
        let Some(answer) = answer else {
            self.show(p.player, &p.piles.concat());
            let kind = DecisionKind::ChoosePile {
                source: p.source,
                piles: p.piles.clone(),
                then: self.what_follows(),
            };
            let options = PILES.map(|w| Choice::Word(w.into())).to_vec();
            return self.ask(p.player, kind, options, Task::Pile(p));
        };
        let [mut chosen, mut other] = p.piles;
        if answer == Choice::Word(PILES[1].into()) {
            std::mem::swap(&mut chosen, &mut other);
        }
        self.set_last(targets(&chosen));
        self.set_rest(targets(&other));
    }

    /// The owners of these cards discard them from their hands.
    pub(crate) fn discard_cards(&mut self, s: &Sel, ctx: &EffectCtx) {
        let mut ids = self.look().objects(s, ctx);
        ids.retain(|id| self.objects.get(id).is_some_and(|o| o.zone == Zone::Hand));
        let of = |p: PlayerId| {
            let mine = ids.iter().copied().filter(|id| self.objects[id].owner == p);
            (p, mine.collect::<Vec<ObjectId>>())
        };
        // The cards are other objects as soon as they are discarded.
        let each: Vec<_> = self.apnap().into_iter().map(of).collect();
        let mut new = vec![];
        for (p, mine) in each {
            if !mine.is_empty() {
                new.extend(self.discard(p, mine));
            }
        }
        self.set_last(new);
    }
}
