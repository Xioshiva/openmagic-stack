//! Cards that are flipped onto the table. Where they land depends on a hand in
//! the real world. Here the player aims at a permanent and chance does the
//! rest, which is a choice of this engine and not a rule.

use crate::card::Filter;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::Game;
use crate::types::*;

impl Game {
    /// Out of six times it once doesn't turn over completely, and once touches
    /// nothing. Else it lands on what was aimed at, on a neighbour of that, or
    /// on both. Neighbours are next to each other in the order in which their
    /// controller got them. What it touches is `last` then.
    pub(crate) fn flip_card(&mut self, at: Option<ObjectId>, what: &Filter, ctx: &EffectCtx) {
        let luck = self.rng.below(6);
        let side = self.rng.below(2);
        let controller = at.and_then(|id| self.look().controller(id));
        let of = |id: &&ObjectId| self.cache[*id].controller == controller.unwrap_or(ctx.controller);
        let row: Vec<ObjectId> = self.battlefield.iter().filter(of).copied().collect();
        let place = at.and_then(|id| row.iter().position(|x| *x == id));
        let neighbour = place.and_then(|i| row.get(if side == 0 { i.checked_sub(1)? } else { i + 1 }).copied());
        let mut touched: Vec<ObjectId> = match luck {
            0 | 1 => vec![],
            2 => neighbour.into_iter().collect(),
            3 => at.into_iter().chain(neighbour).collect(),
            _ => at.into_iter().collect(),
        };
        touched.retain(|id| *id != ctx.source && self.look().matches(*id, what, ctx.pov()));
        self.emit(Event::CardFlipped {
            player: ctx.controller,
            object: ctx.source,
            turned: luck != 0,
            touched: touched.clone(),
        });
        self.set_last(touched.into_iter().map(Target::Object).collect());
    }
}
