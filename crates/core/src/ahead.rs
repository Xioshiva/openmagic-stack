//! What a spell or ability would use for its mana, before anything is tapped.

use crate::decision::*;
use crate::event::Event;
use crate::game::*;
use crate::mana::{Gives, ManaCost};
use crate::payment::Bill;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// More questions than this before there is anything to pay, and it is not worth the time.
const MOST_QUESTIONS: usize = 200;

/// What [`Choice::AutoPay`] would do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoPayment {
    /// Everything that is tapped, sacrificed, exiled or used in another way for the mana, in
    /// this order. Empty if there is enough mana already.
    pub objects: Vec<ObjectId>,
    /// What is left to pay, such as "{2}{R}", with taxes and reductions.
    pub cost: String,
    /// Life that it costs as well.
    pub life: u32,
}

impl Game {
    /// What [`Choice::AutoPay`] would use if the player took this option now, or without one, if
    /// they went on with what they are announcing. Changes nothing.
    ///
    /// It is tried out on a copy, so it is what really happens, as long as the player answers the
    /// questions before the payment in the same way: with the smallest X, no extra costs, and the
    /// first target. Ask again after each of their answers. `None` if this is nothing to pay for,
    /// or if luck or somebody else has a say in it.
    pub fn payment_ahead(&self, option: Option<usize>) -> Option<AutoPayment> {
        let now = self.innermost();
        let player = now.decision()?.player;
        let mut g = now.clone();
        if let Some(index) = option {
            let pays = match now.decision()?.options.get(index)? {
                Choice::Cast(_) | Choice::CastAs { .. } | Choice::Activate { .. } | Choice::Special { .. } => true,
                Choice::Yes => matches!(
                    now.decision()?.kind,
                    DecisionKind::MayPay { .. } | DecisionKind::PayToSave { .. }
                ),
                _ => false,
            };
            if !pays {
                return None;
            }
            g.go_ahead(index)?;
        } else if g.snapshot.is_none() && !matches!(now.decision()?.kind, DecisionKind::PayMana { .. }) {
            return None;
        }
        for _ in 0..MOST_QUESTIONS {
            if g.rng != now.rng {
                return None;
            }
            let asked = g.decision().filter(|d| d.player == player);
            if let Some(DecisionKind::PayMana { cost, life }) = asked.map(|d| &d.kind) {
                return Some(AutoPayment {
                    objects: g.used_by_auto_pay()?,
                    cost: cost.clone(),
                    life: *life,
                });
            }
            if g.snapshot.is_none() {
                // It is cast, and cost no mana or what was there already.
                return Some(AutoPayment::default());
            }
            let next = cheapest(asked?);
            g.go_ahead(next)?;
        }
        None
    }

    /// `None` if it can't be paid for like this after all, so that it was taken back.
    fn go_ahead(&mut self, option: usize) -> Option<()> {
        let events = self.choose(option).ok()?;
        let back = |e: &Event| matches!(e, Event::ActionTakenBack { .. });
        (!events.iter().any(back)).then_some(())
    }

    /// The same for the payment that is asked for now.
    fn used_by_auto_pay(&self) -> Option<Vec<ObjectId>> {
        let (what, ctx, cost, mut r) = self.mana_asked()?;
        r.busy.extend(&self.helped);
        let bill = Bill::new(self.look(), ctx, what);
        let cost: ManaCost = self.with_life_for(&bill, cost);
        let (pay, uses) = self.payment(&bill, &cost, &r)?;
        let mut out: Vec<ObjectId> = vec![];
        for o in &uses {
            let with = match o.gives {
                Gives::Mana { with, .. } => with,
                Gives::Help(..) => None,
            };
            out.extend([o.object].into_iter().chain(with));
        }
        out.extend(self.to_delve(&bill, &r).into_iter().take(pay.delve as usize));
        // An object can have several abilities.
        let mut seen = std::collections::BTreeSet::new();
        out.retain(|id| seen.insert(*id));
        Some(out)
    }
}

/// The answer that makes a spell cost no more than it has to.
fn cheapest(d: &Decision) -> usize {
    let least = |c: &Choice| matches!(c, Choice::No | Choice::Done);
    let number = |c: &Choice| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    };
    let refuse = d.options.iter().position(least);
    refuse.unwrap_or_else(|| {
        let numbers = d.options.iter().enumerate();
        let numbers = numbers.filter_map(|(i, c)| Some((number(c)?, i)));
        numbers.min().map_or(0, |(_, i)| i)
    })
}
