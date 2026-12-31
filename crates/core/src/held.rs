//! Cards that are exiled until something leaves the battlefield (rule 610.3).

use crate::card::Sel;
use crate::effects::EffectCtx;
use crate::entering::{Arrival, Entering, Then};
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Held {
    /// As long as this is on the battlefield.
    by: ObjectId,
    pub card: ObjectId,
    /// Where it goes back to.
    to: Zone,
}

impl Game {
    pub(crate) fn exile_until_leaves(&mut self, what: &Sel, ctx: &EffectCtx) {
        if !self.cache.contains_key(&ctx.source) {
            self.set_last(vec![]);
            return self.set_moved(vec![]);
        }
        let ids = self.live(what, ctx);
        let from: Vec<Zone> = ids.iter().map(|id| self.objects[id].zone).collect();
        let new = self.move_and_remember(ids, |id| Move {
            by: Some(ctx.source),
            ..Move::new(id, Zone::Exile)
        });
        // Only permanents have more cards than one.
        let from = from.into_iter().chain(std::iter::repeat(Zone::Battlefield));
        for (to, card) in from.zip(new) {
            if let Some(card) = card.filter(|id| self.objects[id].zone == Zone::Exile) {
                let by = ctx.source;
                self.held.push(Held { by, card, to });
            }
        }
        if !self.battlefield.contains(&ctx.source) {
            self.let_go(ctx.source); // It exiled itself, too.
        }
    }

    /// Something left the battlefield. What it held comes back as soon as the
    /// current event is over.
    pub(crate) fn let_go(&mut self, by: ObjectId) {
        self.free_the_phased(by);
        let (free, held) = std::mem::take(&mut self.held).into_iter().partition(|h| h.by == by);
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
