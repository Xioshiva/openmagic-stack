//! Effects that make players use the mana abilities of what they control, and
//! that take the mana away from them.

use crate::card::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::{ManaFrom, ManaPool};
use crate::types::*;

impl Game {
    /// Each of these permanents, one after the other, if it has a mana ability
    /// that this player can activate.
    pub(crate) fn use_mana_of(&mut self, p: PlayerId, mut left: Vec<ObjectId>, answer: Option<Choice>) {
        let mut next = answer;
        while let Some(object) = left.first().copied() {
            let choice = next.take().or_else(|| {
                let options = self.mana_abilities_of(p, object);
                if options.len() < 2 {
                    return options.into_iter().next();
                }
                let kind = DecisionKind::UseManaAbility { object };
                self.ask(p, kind, options, Task::UseManaOf(p, left.clone()));
                None
            });
            if self.pending.is_some() {
                return;
            }
            left.remove(0);
            let Some(choice) = choice else { continue };
            self.agenda.push(Task::UseManaOf(p, left));
            match choice {
                Choice::Activate { object, ability } => self.begin_activate(p, object, ability),
                choice => {
                    let more = self.use_mana_ability(p, &choice);
                    self.agenda.extend(more);
                }
            }
            return;
        }
    }

    fn mana_abilities_of(&self, p: PlayerId, id: ObjectId) -> Vec<Choice> {
        let Some(c) = self.cache.get(&id) else { return vec![] };
        let simple = self.mana_choices(p).into_iter();
        let mut out: Vec<Choice> = simple
            .filter(|c| matches!(c, Choice::TapForMana { object, .. } if *object == id))
            .collect();
        let others = self.activatable(p, id).into_iter();
        let mana = |i: &usize| matches!(&*c.abilities[*i], Ability::Activated(a) if a.is_mana_ability());
        out.extend(
            others
                .filter(mana)
                .map(|ability| Choice::Activate { object: id, ability }),
        );
        out
    }

    /// The player loses their unspent mana. Returns what they lost, which is
    /// nothing if it becomes another type of mana instead.
    pub(crate) fn lose_all_mana(&mut self, p: PlayerId) -> ManaPool {
        let before = self.player(p).mana;
        self.lose_mana(p, |_| false, &[]);
        match self.player(p).mana.total() {
            0 => before,
            _ => ManaPool::default(),
        }
    }

    /// They lose their unspent mana, and the controller of the effect adds it.
    pub(crate) fn take_mana(&mut self, from: Vec<PlayerId>, ctx: &EffectCtx) {
        let mut all = ManaPool::default();
        for p in from {
            all.add(&self.lose_all_mana(p));
        }
        self.add_mana(ctx.controller, ctx.source, all, ManaFrom::default(), None);
    }
}
