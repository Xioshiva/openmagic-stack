//! Linked abilities of an object that has them from several cards (rule 607.5).

use crate::card::{Ability, CardDef};
use crate::effects::EffectCtx;
use crate::game::{Game, Object};
use crate::types::CardId;

fn says(card: &CardDef, a: &Ability) -> bool {
    card.abilities.iter().any(|x| **x == *a) || card.faces.iter().any(|f| says(f, a))
}

impl Game {
    /// The cards that this ability is printed on: the one that its source is or
    /// copies, or else every one in the game that has it. Nothing if nobody can tell.
    pub(crate) fn printed_on(&self, ctx: &EffectCtx) -> Vec<CardId> {
        let (Some(a), Some(o)) = (&ctx.ability, self.look().object(ctx.source)) else {
            return vec![];
        };
        let says = |id: &CardId| says(self.db.card(*id), a);
        let is = |o: &Object| o.copied().map_or(o.card, |c| c.card).front();
        let own = is(o);
        if says(&own) {
            return vec![own];
        }
        let mut all: Vec<CardId> = self.objects.values().flat_map(|o| [is(o), o.card.front()]).collect();
        all.sort();
        all.dedup();
        all.retain(says);
        all
    }

    /// Whether the ability in `ctx` can be about a card that an ability of these cards
    /// exiled: they have to be on the same one.
    pub(crate) fn is_linked(&self, exiled_through: &[CardId], ctx: Option<&EffectCtx>) -> bool {
        if exiled_through.is_empty() {
            return true;
        }
        let asks = ctx.map(|c| self.printed_on(c)).unwrap_or_default();
        asks.is_empty() || asks.iter().any(|c| exiled_through.contains(c))
    }
}
