//! Cards that are exiled until something leaves the battlefield (rule 610.3).

use crate::card::{Filter, Sel, Trigger};
use crate::effects::EffectCtx;
use crate::entering::{Arrival, Entering, Then};
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Held {
    /// As long as this is on the battlefield, or until something happens.
    pub by: ObjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<(Box<Trigger>, PlayerId)>,
    pub card: ObjectId,
    /// Where it goes back to.
    to: Zone,
}

impl Game {
    pub(crate) fn exile_until_leaves(&mut self, what: &Sel, ctx: &EffectCtx) {
        self.exile_until(what, None, ctx)
    }

    /// Without an event it is about the source leaving the battlefield.
    pub(crate) fn exile_until(&mut self, what: &Sel, until: Option<Trigger>, ctx: &EffectCtx) {
        // "Until target enchantment leaves the battlefield": that holds it then.
        let (by, until) = match until {
            Some(Trigger::Leaves(Filter::Is(s))) => (self.live(&s, ctx).first().copied(), None),
            until => (Some(ctx.source), until),
        };
        let by = by.filter(|by| until.is_some() || self.cache.contains_key(by));
        let Some(by) = by else {
            self.set_last(vec![]);
            return self.set_moved(vec![]);
        };
        let mut ids = self.live(what, ctx);
        ids.retain(|id| !self.spared_by_triggers(*id));
        let from: Vec<Zone> = ids.iter().map(|id| self.objects[id].zone).collect();
        let new = self.move_and_remember(ids, |id| Move {
            by: Some(ctx.source),
            ..Move::new(id, Zone::Exile)
        });
        // Only permanents have more cards than one.
        let from = from.into_iter().chain(std::iter::repeat(Zone::Battlefield));
        for (to, card) in from.zip(new) {
            if let Some(card) = card.filter(|id| self.objects[id].zone == Zone::Exile) {
                let until = until.clone().map(|t| (Box::new(t), ctx.controller));
                self.held.push(Held { by, until, card, to });
            }
        }
        if until.is_none() && !self.battlefield.contains(&by) {
            self.let_go(by); // It exiled itself, too.
        }
    }

    /// Something left the battlefield. What it held comes back as soon as the
    /// current event is over.
    pub(crate) fn let_go(&mut self, by: ObjectId) {
        self.free_the_phased(by);
        self.free_those(|h| h.by == by && h.until.is_none());
    }

    pub(crate) fn set_free(&mut self, cards: &[ObjectId]) {
        self.free_those(|h| cards.contains(&h.card));
    }

    fn free_those(&mut self, which: impl Fn(&Held) -> bool) {
        let (free, held) = std::mem::take(&mut self.held).into_iter().partition(which);
        self.held = held;
        self.returning.extend::<Vec<Held>>(free);
    }

    pub(crate) fn bring_back(&mut self) {
        let mut free = std::mem::take(&mut self.returning);
        free.retain(|h| self.objects.contains_key(&h.card));
        let (enter, others): (Vec<Held>, Vec<Held>) = free.into_iter().partition(|h| h.to == Zone::Battlefield);
        if !others.is_empty() {
            self.move_objects(others.iter().map(|h| Move::new(h.card, h.to)).collect());
        }
        let all: Vec<Arrival> = enter
            .iter()
            .map(|h| Arrival::new(h.card, self.objects[&h.card].owner))
            .collect();
        if !all.is_empty() {
            self.enter(Entering {
                all,
                then: Then::Quietly,
            });
        }
    }
}
