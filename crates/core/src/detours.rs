//! "If this would be put into a graveyard, you may put it on top of its owner's
//! library instead": somebody decides that before anything moves (rule 616.1).
//!
//! Something can go to a graveyard in the middle of almost everything, and
//! nothing can wait there for an answer. So while there is such an ability, the
//! game as it was before each task is kept. If the task comes to such a
//! permanent, the game goes back, asks, and does the task again with the answers.

use crate::card::{Ability, CardDef, Filter};
use crate::decision::{Choice, DecisionKind};
use crate::game::{Game, Task};
use crate::types::{ObjectId, PlayerId, Zone};

/// The game before a task, and the task itself.
pub(crate) type Before = Box<(Game, Task, Option<Choice>)>;

/// Whether something in it is about such an ability.
pub(crate) fn asks_where(card: &CardDef) -> bool {
    let text = format!("{card:?}");
    text.contains("InsteadOfGraveyard") && text.contains("may: true")
}

impl Game {
    /// Keeps the game as it is, if somebody may have to decide something in the
    /// middle of this task.
    pub(crate) fn before(&self, task: &Task, answer: &Option<Choice>) -> Option<Before> {
        if !self.asks_where {
            return None;
        }
        let mut all = self.acting().flat_map(|(_, c)| &c.abilities);
        let may = |a: &Ability| matches!(a, Ability::InsteadOfGraveyard { may: true, .. });
        let asks = all.any(|a| may(a));
        asks.then(|| Box::new((self.clone(), task.clone(), answer.clone())))
    }

    /// After the task: goes back if something has to be decided first.
    pub(crate) fn go_back(&mut self, before: Option<Before>) {
        let open = std::mem::take(&mut self.undecided);
        let Some(before) = before else { return };
        if open.is_empty() {
            if !matches!(before.1, Task::Detour(_)) {
                self.detours.clear();
            }
            return;
        }
        let (game, task, answer) = *before;
        *self = game;
        self.agenda.push(Task::Again(Box::new((task, answer))));
        self.agenda.push(Task::Detour(open));
    }

    /// Whether its controller may put this permanent somewhere else, and hasn't
    /// decided it yet.
    pub(crate) fn note_undecided(&mut self, id: ObjectId) {
        let decided = self.detours.iter().any(|(x, _)| *x == id) || self.undecided.iter().any(|(_, x)| *x == id);
        let there = self.objects.get(&id).is_some_and(|o| o.zone == Zone::Battlefield);
        let Some(c) = self.cache.get(&id).filter(|_| there && !decided) else {
            return;
        };
        let may = |a: &Ability| {
            matches!(
                a,
                Ability::InsteadOfGraveyard {
                    what: Filter::This,
                    may: true,
                    ..
                }
            )
        };
        if c.abilities.iter().any(|a| may(a)) {
            self.undecided.push((c.controller, id));
        }
    }

    /// Whether its controller decided to put it somewhere else.
    pub(crate) fn goes_elsewhere(&self, id: ObjectId) -> bool {
        self.detours.contains(&(id, true))
    }

    pub(crate) fn ask_where(&mut self, mut open: Vec<(PlayerId, ObjectId)>, answer: Option<Choice>) {
        if let Some(a) = answer {
            let (_, id) = open.remove(0);
            self.detours.push((id, a == Choice::Yes));
        }
        if let Some((p, object)) = open.first().copied() {
            let kind = DecisionKind::OntoLibrary { object };
            self.ask(p, kind, vec![Choice::Yes, Choice::No], Task::Detour(open));
        }
    }
}
