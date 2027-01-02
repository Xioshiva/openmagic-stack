//! Paying costs while something resolves (rules 118.12, 608.2f): "you may pay
//! {2}. If you do, ..." and "... unless that player pays".

use crate::card::*;
use crate::cast::Casting;
use crate::costs::uses_x;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// What a payment is about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Paying {
    /// The effect that asks for it.
    pub ctx: EffectCtx,
    pub then: Vec<Effect>,
    pub otherwise: Vec<Effect>,
    /// Something on the stack that is countered without the payment.
    pub save: Option<ObjectId>,
    /// It is for the dice that are being rolled.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dice: bool,
    /// Others decide as well, and then it all happens, see [`Payments`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub together: bool,
}

/// "Each opponent loses 3 life unless they discard a card": everybody decides,
/// in turn order, and then all of it happens at the same time (rule 101.4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Payments {
    pub pay: Vec<Casting>,
    pub dont: Vec<(PlayerId, Paying)>,
}

impl Game {
    /// Asks `player` to pay, before anything else that is waiting.
    pub(crate) fn offer_to_pay(&mut self, player: PlayerId, cost: &Costs, mut paying: Paying) {
        let fixed = self.x_is_known(&paying.ctx).then(|| cost.with_mana_x(paying.ctx.x));
        let cost = fixed.as_ref().unwrap_or(cost);
        let rest: Vec<Cost> = cost.rest().cloned().collect();
        if cost.mana().x > 0 || uses_x(&rest) {
            // From now on X is how much was paid.
            paying.ctx.x = 0;
        }
        let ctx = EffectCtx {
            controller: player,
            ..paying.ctx.clone()
        };
        self.agenda
            .push(Task::Cast(Box::new(Casting::payment(ctx, cost, paying))));
    }

    fn payments(&mut self) -> Option<&mut Payments> {
        self.agenda.iter_mut().rev().find_map(|t| match t {
            Task::Payments(all) => Some(all),
            _ => None,
        })
    }

    /// Waits for the others, who know about it.
    pub(crate) fn hold_payment(&mut self, c: Casting) {
        self.player_did(c.controller(), "will pay", 1);
        if let Some(all) = self.payments() {
            all.pay.push(c);
        }
    }

    /// Everybody has decided.
    pub(crate) fn pay_together(&mut self, mut all: Payments) {
        // What leaves does so at the same time.
        let (mut sacrificed, mut discarded) = (vec![], vec![]);
        for c in &mut all.pay {
            let p = c.controller();
            c.take_out(|cost, picked| match cost {
                Cost::Sacrifice { .. } => sacrificed.push((p, picked)),
                Cost::Discard { random: false, .. } => discarded.push((p, picked)),
                _ => {}
            });
        }
        if !sacrificed.is_empty() {
            self.sacrifice_together(sacrificed);
        }
        if !discarded.is_empty() {
            self.discard_together(discarded);
        }
        let mut paid = vec![];
        for c in all.pay {
            paid.extend(self.pay_the_rest(c));
        }
        // The same for all who don't pay happens to them at once, too.
        let players: Vec<Target> = all.dont.iter().map(|(p, _)| Target::Player(*p)).collect();
        if let [(player, first), _, ..] = &all.dont[..] {
            if let Some(effects) = for_all(&first.otherwise, &players) {
                let paying = Paying {
                    otherwise: effects,
                    ..first.clone()
                };
                all.dont = vec![(*player, paying)];
            }
        }
        let paid = paid.into_iter().map(|(p, paying, ctx)| (p, paying, Some(ctx)));
        let all: Vec<_> = paid.chain(all.dont.into_iter().map(|(p, x)| (p, x, None))).collect();
        for (player, paying, by) in all.into_iter().rev() {
            let paying = Paying {
                together: false,
                ..paying
            };
            self.settle_payment(player, paying, by);
        }
    }

    /// The spell or ability had an {X} of its own to pay, so this is what X is
    /// for everybody (rule 107.3a). Otherwise whoever pays chooses it.
    fn x_is_known(&self, ctx: &EffectCtx) -> bool {
        let printed = || {
            let source = self.look().object(ctx.source);
            let cost = source.and_then(|o| self.db.card(o.face()).cost.as_ref());
            ctx.ability.is_none() && cost.is_some_and(|c| c.x > 0)
        };
        // An ability can have it in any part of its cost.
        let announced = |a: &Ability| matches!(a, Ability::Activated(a) if a.mana_cost().x > 0 || uses_x(&a.cost));
        ctx.cast.costs_x && !ctx.is_trigger() || ctx.ability.as_deref().map_or_else(printed, announced)
    }

    pub(crate) fn payment_kind(&self, pay: Costs, p: &Paying) -> DecisionKind {
        let cost = pay.to_string();
        match p.save {
            Some(item) => DecisionKind::PayToSave { item, cost, pay },
            None => DecisionKind::MayPay {
                source: p.ctx.source,
                cost,
                pay,
                then: p.then.clone(),
                otherwise: p.otherwise.clone(),
                triggered: p.ctx.is_trigger(),
            },
        }
    }

    /// Goes on after the payment, or after it was not made. `by` is how it was paid.
    pub(crate) fn settle_payment(&mut self, player: PlayerId, p: Paying, by: Option<EffectCtx>) {
        if p.together {
            self.player_did(player, "won't pay", 1);
            if let Some(all) = self.payments() {
                all.dont.push((player, p));
            }
            return;
        }
        if let Some(item) = p.save {
            if by.is_none() {
                self.counter(item, None, &p.ctx);
            }
            return;
        }
        if p.dice {
            return self.dice_paid(by.is_some());
        }
        if by.is_some() {
            self.note_agreed(Some(player));
        }
        let effects = if by.is_some() { p.then } else { p.otherwise };
        let mut ctx = p.ctx;
        if let Some(by) = by {
            let spent = by.cast.spent_since(&ctx.cast);
            ctx.cast.payment = (spent.spent.total() > 0).then(|| Box::new(spent));
            (ctx.x, ctx.paid, ctx.last, ctx.removed) = (by.x, by.paid, by.last, by.removed);
            ctx.left |= by.left;
        }
        self.go_on_with(ctx, player, effects);
    }

    /// Runs effects after a choice of `player`. In them, "that player" is the
    /// one who chose, unless it is about "you".
    pub(crate) fn go_on_with(&mut self, mut ctx: EffectCtx, player: PlayerId, effects: Vec<Effect>) {
        if player == ctx.controller {
            if let Some(Task::Effects { ctx: rest, queue }) = self.agenda.last_mut() {
                if (rest.source, rest.item, rest.that_player) == (ctx.source, ctx.item, ctx.that_player) {
                    (rest.x, rest.paid, rest.last, rest.removed) = (ctx.x, ctx.paid, ctx.last, ctx.removed);
                    rest.left |= ctx.left;
                    rest.cast.payment = ctx.cast.payment;
                    for e in effects.into_iter().rev() {
                        queue.push_front(e);
                    }
                    return;
                }
            }
        } else {
            ctx.that_player = Some(player);
        }
        let queue = effects.into();
        self.agenda.push(Task::Effects { ctx, queue });
    }
}

/// The same effect for all of these players instead of "that player", if it
/// is one that they can have at the same time.
fn for_all(effects: &[Effect], players: &[Target]) -> Option<Vec<Effect>> {
    let [only] = effects else { return None };
    let mut e = only.clone();
    match &mut e {
        Effect::LoseLife {
            who,
            amount: Value::N(_),
        }
        | Effect::Sacrifice {
            who,
            count: Value::N(_),
            among: None,
            ..
        } if *who == Sel::ThatPlayer => *who = Sel::These(players.to_vec()),
        _ => return None,
    }
    Some(vec![e])
}
