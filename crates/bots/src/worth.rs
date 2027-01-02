//! What cards are worth on their own, for drafting and for building decks. The board they
//! are judged on is up to the caller: an ordinary one tells what they do in most games.

use crate::rule_based::RuleBot;
use crate::value::Eval;
use rules_core::*;

/// What a card does, in the points that bots count in: a plain 2/2 creature is worth 3.5.
/// What it costs is not taken off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worth {
    /// The card in hand.
    pub object: ObjectId,
    pub points: f32,
}

impl RuleBot {
    /// What each nonland card in hand would do if it was cast now, with the best targets and
    /// modes. Cards that can't be cast now are left out.
    pub fn worth(&mut self, view: &PlayerView) -> Vec<Worth> {
        let db = self.db().clone();
        let e = self.eval(view, &db);
        let options = view.decision.iter().flat_map(|d| &d.options);
        let cast = options.filter_map(|o| match o {
            Choice::Cast(object) => Some((*object, self.casting(&e, o)?)),
            _ => None,
        });
        cast.map(|(object, points)| Worth { object, points }).collect()
    }
}

/// What a permanent does by itself as it enters, and how many abilities that are.
pub(crate) fn arrival(bot: &RuleBot, e: &Eval, def: &CardDef) -> (f32, usize) {
    let enters = def.abilities.iter().filter_map(|a| match &**a {
        Ability::Triggered(t) if t.when == Trigger::Enters(Filter::This) => Some(&t.body),
        _ => None,
    });
    let each: Vec<f32> = enters.map(|b| bot.free(e, b).max(0.0)).collect();
    (each.iter().sum(), each.len())
}
