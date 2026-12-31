//! Special actions: they do not use the stack and nobody can respond (rule 116).

use crate::card::*;
use crate::cast::Casting;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::elsewhere::own_cost;
use crate::game::*;
use crate::mana::{AnyMana, ManaCost};
use crate::pay::Paying;
use crate::payment::{Bill, Purpose};
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialAction {
    /// Turn a face-down permanent face up (rule 116.2b).
    TurnFaceUp,
    /// Exile a card from the hand face down, to cast it on a later turn for
    /// its foretell cost (rule 702.143).
    Foretell,
    /// Exile a card from the hand, to cast it for free on a later turn (rule 702.170).
    Plot,
}

/// A special action that a player could take.
struct Special {
    object: ObjectId,
    action: SpecialAction,
    cost: Costs,
    then: Vec<Effect>,
}

impl Special {
    fn choice(&self) -> Choice {
        Choice::Special {
            object: self.object,
            action: self.action,
            cost: self.cost.clone(),
        }
    }
    fn ctx(&self, p: PlayerId) -> EffectCtx {
        EffectCtx::new(self.object, p)
    }
}

/// Lets the player cast what was just exiled, but only on a later turn.
fn cast_later(by: &str, cost: Option<Costs>, at_sorcery_speed: bool) -> Effect {
    Effect::MayPlay {
        what: Sel::Last,
        who: Sel::You,
        until: Duration::Forever,
        free: cost.is_none(),
        cost,
        by: by.into(),
        later: true,
        at_sorcery_speed,
        only_cast: true,
        any_mana: AnyMana::No,
        exile_after: false,
    }
}

impl Game {
    fn all_special_actions(&self, p: PlayerId) -> Vec<Special> {
        let mut out = vec![];
        for id in self.controlled_by(p).filter(|id| self.objects[id].face_down.is_some()) {
            for (cost, then) in self.turn_up_costs(id) {
                out.push(Special {
                    object: id,
                    action: SpecialAction::TurnFaceUp,
                    cost,
                    then,
                });
            }
        }
        for &id in &self.player(p).hand {
            let mana = self.db.card(self.objects[&id].card).cost.as_ref();
            for k in self.look().chars(id).iter().flat_map(|c| &c.keywords) {
                match k {
                    Keyword::Foretell(cost) if self.active == p => out.push(Special {
                        object: id,
                        action: SpecialAction::Foretell,
                        cost: ManaCost::generic(2).into(),
                        then: vec![
                            Effect::ExileFaceDown {
                                what: Sel::This,
                                seen_by: Sel::You,
                            },
                            cast_later("foretell", Some(cost.clone()), false),
                        ],
                    }),
                    Keyword::Plot(cost) if self.sorcery_timing(p) => {
                        out.extend(own_cost(&cost.0, mana).map(|cost| Special {
                            object: id,
                            action: SpecialAction::Plot,
                            cost: Costs(cost),
                            then: vec![Effect::Exile(Sel::This), cast_later("plot", None, true)],
                        }))
                    }
                    _ => {}
                }
            }
        }
        out
    }

    pub(crate) fn special_choices(&self, p: PlayerId) -> Vec<Choice> {
        let all = self.all_special_actions(p).into_iter();
        let payable = |s: &Special| {
            let bill = Bill {
                look: self.look(),
                ctx: &s.ctx(p),
                what: Purpose::Other,
            };
            self.payable(&bill, &s.cost.mana().with_x(0), &s.cost.0, &[])
        };
        all.filter(payable).map(|s| s.choice()).collect()
    }

    pub(crate) fn begin_special(&mut self, p: PlayerId, choice: &Choice) {
        let all = self.all_special_actions(p).into_iter();
        let Some(s) = all.into_iter().find(|s| s.choice() == *choice) else {
            return;
        };
        let ctx = s.ctx(p);
        let paying = Paying {
            ctx: ctx.clone(),
            then: s.then,
            otherwise: vec![],
            save: None,
        };
        let pay = Casting::payment(ctx, &s.cost, paying).agreed();
        self.agenda.push(Task::Cast(Box::new(pay)));
    }
}
