//! Abilities that trigger because something is true, and not because something
//! happens (rule 603.8): "when you control no Islands, sacrifice this creature".

use crate::card::{Ability, CardDef, Trigger};
use crate::chars::Pov;
use crate::effects::EffectCtx;
use crate::game::{Game, Task};
use crate::triggers::Waiting;
use crate::types::ObjectId;

/// Whether a card has such an ability, or gives one.
pub(crate) fn watches_states(card: &CardDef) -> bool {
    let watches = |a: &Ability| matches!(a, Ability::Triggered(t) if matches!(t.when, Trigger::State(_)));
    card.all_abilities().any(|a| watches(a))
}

impl Game {
    /// Lets those trigger that are about something that is true now. Each one
    /// waits until it has left the stack before it triggers again.
    pub(crate) fn check_states(&mut self) {
        if !self.watches_states {
            return;
        }
        let look = self.look();
        let mut found = vec![];
        for (id, c) in self.cache.iter() {
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::Triggered(t) = &**a else { continue };
                let Trigger::State(state) = &t.when else { continue };
                let mut ctx = EffectCtx {
                    ability: Some(a.clone()),
                    giver: c.giver(i),
                    ..EffectCtx::new(*id, c.controller)
                };
                if let Some(o) = self.objects.get(id) {
                    (ctx.x, ctx.cast) = (o.cast.x, o.cast.clone());
                }
                let same = |x: &EffectCtx| x.source == *id && x.ability.as_ref() == Some(a);
                let resolving = self.resolving.as_ref().is_some_and(|(s, x)| s == id && x == a);
                // On its way to the stack, while its targets are chosen for example.
                let coming = |t: &Task| matches!(t, Task::Cast(c) if same(&c.ctx));
                let busy = resolving
                    || self.waiting.iter().any(|w| same(&w.ctx))
                    || self.stack.iter().any(|x| same(&x.ctx))
                    || self.agenda.iter().any(coming);
                let now = |c: &Option<_>| c.as_ref().is_none_or(|c| look.condition(c, &ctx));
                if !busy && look.condition(state, &ctx) && now(&t.condition) && now(&t.only_while) {
                    let waiting = Waiting {
                        controller: c.controller,
                        ability: a.clone(),
                        ctx,
                    };
                    found.extend(std::iter::repeat_n(waiting, 1 + self.more_times(*id)));
                }
            }
        }
        self.waiting.extend(found);
    }

    /// How many more times whatever this permanent has triggers.
    fn more_times(&self, id: ObjectId) -> usize {
        let look = self.look();
        let all = self
            .cache
            .iter()
            .flat_map(|(at, c)| c.abilities.iter().map(move |a| (*at, c, a)));
        let again = all.filter(|(at, c, a)| match &***a {
            Ability::TriggersAgain {
                of,
                by: None,
                condition,
            } => {
                let holds = |x| look.condition(x, &EffectCtx::new(*at, c.controller));
                look.matches(id, of, Pov::new(c.controller, *at)) && condition.as_ref().is_none_or(holds)
            }
            _ => false,
        });
        again.count()
    }
}
