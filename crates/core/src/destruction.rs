//! Destroying permanents, and what is done instead: regeneration (rule 701.19),
//! shield counters (rule 122.1c) and umbra armor (rule 702.89).

use crate::card::{Ability, Effect, Keyword, Restriction};
use crate::chars::Pov;
use crate::decision::{Choice, DecisionKind};
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use std::collections::VecDeque;

const REGENERATE: &str = "regenerate it";
const SHIELD: &str = "remove a shield counter";

/// What is destroyed, and what happens instead of the rest.
type Fate = (Vec<ObjectId>, Vec<(ObjectId, Choice)>);

impl Game {
    fn is_sturdy(&self, id: ObjectId) -> bool {
        self.cache.get(&id).is_none_or(|c| c.has(&Keyword::Indestructible))
    }

    /// Everything that can happen instead of destroying it. Shield counters
    /// only work against effects.
    pub(crate) fn ways_out(&self, id: ObjectId, by_effect: bool) -> Vec<Choice> {
        let mut out = vec![];
        let c = &self.cache[&id];
        let shield = !self.objects[&id].regeneration.is_empty() || c.restricted(Restriction::AlwaysRegenerates);
        if shield && !c.restricted(Restriction::CantBeRegenerated) {
            out.push(Choice::Word(REGENERATE.into()));
        }
        if by_effect && self.has_counter(id, counters::SHIELD) {
            out.push(Choice::Word(SHIELD.into()));
        }
        let armor = |a: &&ObjectId| self.objects[a].attached_to == Some(id) && self.cache[a].has_named("umbra_armor");
        out.extend(self.battlefield.iter().filter(armor).map(|a| Choice::Object(*a)));
        let others = self
            .acting()
            .flat_map(|(s, c)| (0..c.abilities.len()).map(move |i| (s, i)));
        let others = others.filter(|(s, i)| self.spares(*s, *i, id).is_some());
        out.extend(others.map(|(source, index)| Choice::Replacement { source, index }));
        out
    }

    /// What this ability does instead of destroying it, if it is about that, and
    /// whether damage is removed.
    fn spares(&self, source: ObjectId, index: usize, id: ObjectId) -> Option<(bool, Task)> {
        let (_, c) = self.acting().find(|(s, _)| *s == source)?;
        let a = c.abilities.get(index)?;
        let Ability::InsteadOfDestroying { what, healed, effects } = &**a else {
            return None;
        };
        let fits = self.look().matches(id, what, Pov::new(c.controller, source));
        let ctx = EffectCtx {
            that: Some(id),
            ability: Some(a.clone()),
            ..EffectCtx::new(source, c.controller)
        };
        let queue = effects.clone().into();
        fits.then_some((*healed, Task::Effects { ctx, queue }))
    }

    /// What becomes of permanents that would be destroyed at the same time. If
    /// there is more than one way out for one of them, its controller has to
    /// choose first (rule 616.1), the active player before the others.
    fn fate(&self, ids: &[ObjectId], by_effect: bool) -> Result<Fate, (ObjectId, Vec<Choice>)> {
        let (mut gone, mut saved): Fate = (vec![], vec![]);
        let mut open = vec![];
        let mut todo: VecDeque<(ObjectId, bool)> = ids.iter().map(|id| (*id, by_effect)).collect();
        while let Some((id, by_effect)) = todo.pop_front() {
            if self.is_sturdy(id) || gone.contains(&id) || saved.iter().any(|(x, _)| *x == id) {
                continue;
            }
            let ways = self.ways_out(id, by_effect);
            let way = match &ways[..] {
                [] => {
                    gone.push(id);
                    continue;
                }
                [only] => only.clone(),
                _ => match self.ways_chosen.iter().find(|(x, w)| *x == id && ways.contains(w)) {
                    Some((_, way)) => way.clone(),
                    None => {
                        open.push((id, ways));
                        continue;
                    }
                },
            };
            if let Choice::Object(aura) = way {
                todo.push_back((aura, true));
            }
            saved.push((id, way));
        }
        let turn = |(id, _): &(ObjectId, Vec<Choice>)| {
            let p = self.look().controller(*id);
            self.apnap().iter().position(|x| Some(*x) == p)
        };
        match open.into_iter().min_by_key(turn) {
            Some(question) => Err(question),
            None => Ok((gone, saved)),
        }
    }

    /// Carries out what happens instead. Returns what is still destroyed, and what
    /// has to be done after that.
    pub(crate) fn rescue(&mut self, ids: &[ObjectId], by_effect: bool) -> (Vec<ObjectId>, Vec<Task>) {
        let fate = self.fate(ids, by_effect);
        self.ways_chosen.clear();
        // Somebody was asked before, if there was something to choose.
        let Ok((gone, saved)) = fate else {
            return (vec![], vec![]);
        };
        let mut next = vec![];
        for (id, way) in saved {
            match way {
                Choice::Word(w) if w == SHIELD => self.remove_counters(id, counters::SHIELD, 1),
                Choice::Word(_) => {
                    let o = self.objects.get_mut(&id).unwrap();
                    let by = (!o.regeneration.is_empty()).then(|| o.regeneration.remove(0));
                    o.heal();
                    self.emit(Event::Regenerated { object: id, by });
                    self.tap(id);
                    self.remove_from_combat(id);
                }
                Choice::Replacement { source, index } => {
                    let Some((healed, then)) = self.spares(source, index, id) else {
                        continue;
                    };
                    if healed {
                        self.objects.get_mut(&id).unwrap().heal();
                    }
                    next.push(then);
                }
                _ => self.objects.get_mut(&id).unwrap().heal(),
            }
        }
        (gone, next)
    }

    /// Destroys permanents at the same time. Returns their new objects.
    pub(crate) fn destroy(&mut self, ids: &[ObjectId]) -> Vec<Target> {
        let (ids, next) = self.rescue(ids, true);
        self.agenda.extend(next.into_iter().rev());
        for id in &ids {
            self.emit(Event::Destroyed { object: *id });
        }
        let new = self.move_objects(ids.into_iter().map(|id| Move::new(id, Zone::Graveyard)).collect());
        new.into_iter().flatten().map(Target::Object).collect()
    }

    /// What somebody has to choose before this effect destroys anything.
    pub(crate) fn before_destroying(&self, e: &Effect, ctx: &EffectCtx) -> Option<Task> {
        let Effect::Destroy(s) = e else {
            return self.before_tokens(e, ctx);
        };
        self.which_way_out(&self.on_battlefield(s, ctx), true)
    }

    pub(crate) fn which_way_out(&self, ids: &[ObjectId], by_effect: bool) -> Option<Task> {
        let (object, ways) = self.fate(ids, by_effect).err()?;
        Some(Task::WayOut { object, ways })
    }

    pub(crate) fn choose_way_out(&mut self, object: ObjectId, ways: Vec<Choice>, answer: Option<Choice>) {
        let Some(way) = answer else {
            let Some(p) = self.look().controller(object) else {
                return;
            };
            return self.ask(
                p,
                DecisionKind::SaveIt { object },
                ways.clone(),
                Task::WayOut { object, ways },
            );
        };
        self.ways_chosen.push((object, way));
    }
}
