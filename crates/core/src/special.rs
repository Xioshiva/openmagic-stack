//! Special actions: they do not use the stack and nobody can respond (rule 116).

use crate::card::*;
use crate::cast::Casting;
use crate::costs::least_x;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::elsewhere::own_cost;
use crate::game::*;
use crate::keywords::Moment;
use crate::mana::ManaCost;
use crate::pay::Paying;
use crate::payment::{Bill, Purpose};
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialAction {
    /// Turn a face-down permanent face up, or a conspiracy (rules 116.2b, 116.2j).
    TurnFaceUp,
    /// Exile a card from the hand face down, to cast it on a later turn for
    /// its foretell cost (rule 702.143).
    Foretell,
    /// Exile a card from the hand, to cast it for free on a later turn (rule 702.170).
    Plot,
    /// Exile a card from the hand with time counters, to cast it for free when
    /// they are gone (rule 702.62).
    Suspend,
    /// Pay the cost of a locked door of a Room (rule 709.5e).
    Unlock(Door),
    /// Pay to end what this did (rule 116.2d).
    EndEffect,
    /// Pay what something else asks for: "any player may pay {2} to ignore this
    /// until end of turn" (rule 116.2e).
    Offered,
    /// Pay {3} to put the companion into the hand (rule 702.139a).
    Companion,
    /// What a card in the hand offers any time its owner could mulligan. It is
    /// only an option then (rule 103.5b).
    AtMulligan,
}

/// A special action that a player could take.
struct Special {
    object: ObjectId,
    action: SpecialAction,
    cost: Costs,
    then: Vec<Effect>,
    /// What the effect that offers it knows.
    ctx: Option<EffectCtx>,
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
        let own = || EffectCtx::new(self.object, p);
        let mut ctx = self.ctx.clone().unwrap_or_else(own);
        ctx.controller = p;
        ctx.cast.costs_x = self.cost.mana().x > 0;
        ctx.cast.costs_c = self.cost.mana().asks_for_colorless();
        ctx
    }
}

impl Game {
    fn all_special_actions(&self, p: PlayerId) -> Vec<Special> {
        let mut out = vec![];
        for id in self.controlled_by(p).filter(|id| self.objects[id].face_down.is_some()) {
            if self.stays_face_down(id) {
                continue;
            }
            for (cost, then) in self.turn_up_costs(id) {
                out.push(Special {
                    object: id,
                    action: SpecialAction::TurnFaceUp,
                    cost,
                    then,
                    ctx: None,
                });
            }
        }
        for &object in &self.player(p).command {
            if self.objects[&object].face_down.is_some() {
                out.push(Special {
                    object,
                    action: SpecialAction::TurnFaceUp,
                    cost: Costs(vec![]),
                    then: vec![Effect::TurnFaceUp(Sel::This)],
                    ctx: None,
                });
            }
        }
        for f in self.floating.iter().filter(|f| f.controller == p) {
            if let Duration::UntilPaid(mana) = &f.until {
                // Each payment ends only one effect, whichever, as they are the same.
                if out
                    .iter()
                    .any(|s| s.object == f.source && s.action == SpecialAction::EndEffect)
                {
                    continue;
                }
                out.push(Special {
                    object: f.source,
                    action: SpecialAction::EndEffect,
                    cost: Costs(vec![Cost::Mana(mana.clone())]),
                    then: vec![Effect::End(Ending::PaidEffect)],
                    ctx: None,
                });
            }
        }
        for d in &self.delayed {
            let Some((_, cost)) = d.unless.as_ref().filter(|u| u.0 == p) else {
                continue;
            };
            let object = d.waiting.ctx.source;
            if out
                .iter()
                .any(|s| s.object == object && s.action == SpecialAction::EndEffect)
            {
                continue;
            }
            out.push(Special {
                object,
                action: SpecialAction::EndEffect,
                cost: cost.clone(),
                then: vec![Effect::End(Ending::PaidEffect)],
                ctx: None,
            });
        }
        for r in self.look().rules_of(p) {
            if let PlayerRule::MayDo { cost, effects } = &r.rule {
                out.push(Special {
                    object: r.source,
                    action: SpecialAction::Offered,
                    cost: cost.clone(),
                    then: effects.clone(),
                    ctx: Some(r.ctx()),
                });
            }
        }
        let companion = self.companion(p).filter(|_| self.sorcery_timing(p));
        out.extend(companion.map(|object| Special {
            object,
            action: SpecialAction::Companion,
            cost: Costs(vec![Cost::Mana(ManaCost::generic(3))]),
            then: vec![Effect::ReturnToHand(Sel::This)],
            ctx: None,
        }));
        let rooms = self.controlled_by(p).filter(|_| self.sorcery_timing(p));
        for (object, door) in rooms.flat_map(|id| self.doors(id, false).into_iter().map(move |d| (id, d))) {
            let card = self.objects[&object].true_face().on_side(door.side());
            let Some(mana) = &self.db.card(card).cost else { continue };
            out.push(Special {
                object,
                action: SpecialAction::Unlock(door),
                cost: Costs(vec![Cost::Mana(mana.clone())]),
                then: vec![Effect::ChangeDoor {
                    what: Sel::This,
                    how: DoorChange::Unlock,
                    door: Some(door),
                }],
                ctx: None,
            });
        }
        let anytime =
            |r: &PlayerRule| matches!(r, PlayerRule::SpecialAction { name, any_turn: true, .. } if name == "foretell");
        let anytime = self.look().rules_of(p).any(|r| anytime(&r.rule));
        for &id in &self.player(p).hand {
            let mana = self.db.card(self.objects[&id].card).cost.as_ref();
            for k in self.look().chars(id).iter().flat_map(|c| &c.keywords) {
                let Keyword::Named(k) = k else { continue };
                for s in &k.parts().special {
                    let now = match s.when {
                        Moment::CouldBeCast => self.could_begin(p, id),
                        Moment::YourTurn => self.active == p || anytime && s.action == SpecialAction::Foretell,
                        Moment::Sorcery => self.sorcery_timing(p),
                        Moment::Instant => true,
                    };
                    if let Some(cost) = own_cost(&s.cost.0, mana).filter(|_| now) {
                        out.push(Special {
                            object: id,
                            action: s.action,
                            cost: Costs(cost),
                            then: s.then.clone(),
                            ctx: None,
                        })
                    }
                }
            }
        }
        let top = self.player(p).library.last().copied();
        let nonland = |id: &ObjectId| self.look().chars(*id).is_some_and(|c| !c.is(CardType::Land));
        for id in top.into_iter().filter(nonland).filter(|_| self.sorcery_timing(p)) {
            let mana = self.db.card(self.objects[&id].card).cost.as_ref();
            let given = self.look().rules_of(p).filter_map(|r| match &r.rule {
                PlayerRule::PlotsFromLibrary(k) => Some(k.clone()),
                _ => None,
            });
            let given: Vec<Keyword> = given.collect();
            let own = self.look().chars(id).into_iter().flat_map(|c| c.keywords.clone());
            let own = own.filter(|_| !given.is_empty());
            let mut ways = vec![];
            for k in own.chain(given.clone()) {
                let Keyword::Named(k) = k else { continue };
                for s in k.parts().special.iter().filter(|s| s.action == SpecialAction::Plot) {
                    ways.extend(own_cost(&s.cost.0, mana).map(|cost| Special {
                        object: id,
                        action: s.action,
                        cost: Costs(cost),
                        then: s.then.clone(),
                        ctx: None,
                    }));
                }
            }
            // Its own cost or the other one: whichever is less.
            out.extend(ways.into_iter().min_by_key(|s| s.cost.mana().mana_value()));
        }
        for s in &mut out {
            let name = match s.action {
                SpecialAction::Foretell => "foretell",
                SpecialAction::Plot => "plot",
                SpecialAction::Unlock(_) => "unlock",
                _ => continue,
            };
            let less = |r: &PlayerRule| match r {
                PlayerRule::SpecialAction { name: n, less, .. } if n == name => *less,
                _ => 0,
            };
            let less: i32 = self.look().rules_of(p).map(|r| less(&r.rule)).sum();
            s.cost = s.cost.cheaper(less);
        }
        out
    }

    pub(crate) fn special_choices(&self, p: PlayerId) -> Vec<Choice> {
        let all = self.all_special_actions(p).into_iter();
        let payable = |s: &Special| {
            let ctx = s.ctx(p);
            let bill = Bill::new(self.look(), &ctx, Purpose::Action(s.action));
            self.payable(&bill, &s.cost.mana().with_x(least_x(&s.cost.0)), &s.cost.0, &[])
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
            dice: false,
            together: false,
        };
        let pay = Casting::payment(ctx, &s.cost, paying).agreed().for_action(s.action);
        self.agenda.push(Task::Cast(Box::new(pay)));
    }
}
