//! "If this would be put into a graveyard, … instead" (rule 614.1a): which
//! effect applies where several could, and what is somebody's choice.
//!
//! Something can go to a graveyard in the middle of almost everything, and
//! nothing can wait there for an answer. So while somebody could have to decide
//! something, the game as it was before each task is kept. If the task comes to
//! such an object, the game goes back, asks, and does the task again with the
//! answers:
//!
//! - "you may put it on top of its owner's library instead";
//! - several effects want to put it somewhere else, and its controller, or its
//!   owner if it has none, chooses which one applies (rule 616.1).

use crate::card::{Ability, CardDef, Filter, LibraryEnd, PlayerRule, Restriction};
use crate::chars::Pov;
use crate::decision::{Choice, DecisionKind};
use crate::effects::EffectCtx;
use crate::game::{Game, Task};
use crate::players::Ruled;
use crate::types::{counters, ObjectId, PlayerId, Zone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What [`Choice::Word`] says where nothing on the battlefield does it.
pub(crate) const EXILE: &str = "exile it";
const BOTTOM: &str = "put it on the bottom of its owner's library";

/// The game before a task, and the task itself.
pub(crate) type Before = Box<(Game, Task, Option<Choice>)>;

/// Where something goes instead of a graveyard, and what sends it there.
pub(crate) struct Detour {
    pub to: Zone,
    pub by: Option<ObjectId>,
    pub counters: BTreeMap<String, u32>,
    pub at: Option<LibraryEnd>,
    /// What else that effect does.
    pub then: Option<Task>,
}

/// Somebody has to choose what happens to this object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Ways {
    pub player: PlayerId,
    object: ObjectId,
    options: Vec<Choice>,
}

impl Detour {
    fn to(to: Zone) -> Detour {
        Detour {
            to,
            by: None,
            counters: BTreeMap::new(),
            at: None,
            then: None,
        }
    }
}

/// Whether something in it is about such an effect.
pub(crate) fn asks_where(card: &CardDef) -> bool {
    let text = format!("{card:?}");
    text.contains("InsteadOfGraveyard") || text.contains("InsteadOfDying")
}

/// Whether it has such an ability itself, which works in every zone (rule 113.6).
pub(crate) fn goes_its_own_way(card: &CardDef) -> bool {
    card.abilities.iter().any(|a| is_about_itself(a))
}

fn is_about_itself(a: &Ability) -> bool {
    matches!(
        a,
        Ability::InsteadOfGraveyard {
            what: Filter::This,
            discarded: false,
            ..
        }
    )
}

impl Game {
    /// Keeps the game as it is, if somebody may have to decide something in the
    /// middle of this task.
    pub(crate) fn before(&self, task: &Task, answer: &Option<Choice>) -> Option<Before> {
        if !self.asks_where {
            return None;
        }
        let mut effects = 0;
        for a in self.acting().flat_map(|(_, c)| &c.abilities) {
            effects += match &**a {
                Ability::InsteadOfGraveyard { discarded: true, .. } => 0,
                Ability::InsteadOfGraveyard { may: true, .. } => 2,
                Ability::InsteadOfGraveyard { .. }
                | Ability::InsteadOfDying { .. }
                | Ability::ExileInsteadOfDying(_) => 1,
                _ => 0,
            };
        }
        let marked = |id: &ObjectId| self.is_marked_for_exile(*id);
        let ruled = |r: &Ruled| matches!(r.rule, PlayerRule::ExiledInsteadOfGraveyard(_));
        let more = || self.goes_its_own_way || self.rules.iter().any(ruled) || self.battlefield.iter().any(marked);
        let asks = effects > 1 || effects == 1 && more();
        asks.then(|| Box::new((self.clone(), task.clone(), answer.clone())))
    }

    /// After the task: goes back if something has to be decided first.
    pub(crate) fn go_back(&mut self, before: Option<Before>) {
        let open = std::mem::take(&mut self.undecided);
        let torn = std::mem::take(&mut self.torn);
        let Some(before) = before else { return };
        if open.is_empty() && torn.is_empty() {
            if !matches!(before.1, Task::Detour(_) | Task::WhichWay(_)) {
                self.detours.clear();
                self.detours_chosen.clear();
            }
            return;
        }
        let (game, task, answer) = *before;
        *self = game;
        self.agenda.push(Task::Again(Box::new((task, answer))));
        if !torn.is_empty() {
            self.agenda.push(Task::WhichWay(torn));
        }
        if !open.is_empty() {
            self.agenda.push(Task::Detour(open));
        }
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

    pub(crate) fn ask_which_way(&mut self, mut open: Vec<Ways>, answer: Option<Choice>) {
        if let Some(a) = answer {
            self.detours_chosen.push((open.remove(0).object, a));
        }
        if let Some(w) = open.first().cloned() {
            let kind = DecisionKind::InsteadOfGraveyard { object: w.object };
            self.ask(w.player, kind, w.options, Task::WhichWay(open));
        }
    }

    /// Whether this permanent is exiled "if it would leave the battlefield".
    fn cant_leave(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        c.is_some_and(|c| c.restricted(Restriction::ExiledInsteadOfLeaving))
    }

    /// The same if it goes to this zone, which is not a graveyard.
    pub(crate) fn cant_go_anywhere_else(&self, id: ObjectId, to: Zone) -> bool {
        !matches!(to, Zone::Battlefield | Zone::Graveyard) && self.cant_leave(id)
    }

    /// Whether this permanent is exiled "if it would die", whatever said that.
    fn is_marked_for_exile(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        let dying = c.is_some_and(|c| c.restricted(Restriction::ExiledInsteadOfDying));
        dying || c.is_some() && (self.has_counter(id, counters::FINALITY) || self.cant_leave(id))
    }

    /// Where something goes that would be put into a graveyard from anywhere.
    /// Its controller chooses if several effects could apply (rule 616.1).
    pub(crate) fn instead_of_graveyard(&mut self, id: ObjectId) -> Detour {
        let mut ways = self.ways_elsewhere(id);
        let chosen = self.detours_chosen.iter().find(|(x, _)| *x == id);
        // Who put it on top of a library has decided already.
        let at = ways.iter().position(|(w, way)| match chosen {
            Some((_, chosen)) => w == chosen,
            None => way.at == Some(LibraryEnd::Top) && self.goes_elsewhere(id),
        });
        if let (None, None, Some(o)) = (at, chosen, self.objects.get(&id)) {
            let mut options: Vec<Choice> = vec![];
            for (i, (w, way)) in ways.iter().enumerate() {
                let same = ways[..i].iter().any(|(x, other)| x == w || self.same_way(way, other));
                options.extend((!same).then(|| w.clone()));
            }
            if options.len() > 1 {
                let player = self.look().controller(id).unwrap_or(o.owner);
                let object = id;
                self.torn.push(Ways {
                    player,
                    object,
                    options,
                });
            }
        }
        if ways.is_empty() {
            return Detour::to(Zone::Graveyard);
        }
        let (_, way) = ways.swap_remove(at.unwrap_or(0));
        if self.cant_go_anywhere_else(id, way.to) {
            return Detour {
                then: way.then,
                ..Detour::to(Zone::Exile)
            };
        }
        way
    }

    /// Whether nobody could tell which of these effects it was.
    fn same_way(&self, a: &Detour, b: &Detour) -> bool {
        let remembers = |d: &Detour| {
            let c = d.by.and_then(|by| self.cache.get(&by).or_else(|| self.beyond.get(&by)));
            c.is_some_and(|c| {
                let text = format!("{:?}", c.abilities);
                text.contains("ExiledWith") || text.contains("from: Some(Exile)")
            })
        };
        let plain = |d: &Detour| d.then.is_none() && !remembers(d);
        plain(a) && plain(b) && (a.to, a.at, &a.counters) == (b.to, b.at, &b.counters)
    }

    /// Everything that can happen to an object instead of being put into a
    /// graveyard.
    fn ways_elsewhere(&self, id: ObjectId) -> Vec<(Choice, Detour)> {
        let Some(o) = self.objects.get(&id) else {
            return vec![];
        };
        let look = self.look();
        let word = |w: &str| Choice::Word(w.into());
        let mut out = vec![];
        if o.zone == Zone::Battlefield && self.is_marked_for_exile(id) {
            out.push((word(EXILE), Detour::to(Zone::Exile)));
        }
        if o.zone == Zone::Stack && o.cast.exile_if_buried {
            let by = o.cast.exiler;
            out.push((
                word(EXILE),
                Detour {
                    by,
                    ..Detour::to(Zone::Exile)
                },
            ));
        }
        if o.zone == Zone::Stack && o.cast.bottom_after {
            let at = Some(LibraryEnd::Bottom);
            out.push((
                word(BOTTOM),
                Detour {
                    at,
                    ..Detour::to(Zone::Library)
                },
            ));
        }
        let mut add = |a: &Arc<Ability>, index: usize, pov: Pov| {
            let source = pov.source.unwrap_or(id);
            let way = self.way_of(a, id, pov);
            out.extend(way.map(|way| (Choice::Replacement { source, index }, way)));
        };
        // What it says about itself works in every zone (rule 113.6), and the rest only on
        // the battlefield.
        let own = look.chars(id).map_or(&[][..], |c| &c.abilities);
        let works = |a: &Ability| o.zone == Zone::Battlefield || is_about_itself(a);
        for (i, a) in own.iter().enumerate().filter(|(_, a)| works(a)) {
            add(a, i, Pov::new(look.controller(id).unwrap_or(o.owner), id));
        }
        for (src, c) in self.acting().filter(|(src, _)| *src != id) {
            for (i, a) in c.abilities.iter().enumerate() {
                add(a, i, Pov::new(c.controller, src));
            }
        }
        let exiled =
            |r: &Ruled| matches!(&r.rule, PlayerRule::ExiledInsteadOfGraveyard(f) if look.matches(id, f, r.pov()));
        if look.rules_of(o.owner).any(exiled) {
            out.push((word(EXILE), Detour::to(Zone::Exile)));
        }
        out
    }

    /// Where this ability sends the object, if it is about that.
    fn way_of(&self, a: &Arc<Ability>, id: ObjectId, pov: Pov) -> Option<Detour> {
        let o = self.objects.get(&id)?;
        let look = self.look();
        // Any permanent can die (rule 700.4).
        let dies = o.zone == Zone::Battlefield;
        let fits = |what: &Filter| look.matches(id, what, pov);
        let then = |effects: &Vec<_>| {
            let ctx = EffectCtx {
                that: Some(id),
                did: true,
                follow: true,
                ability: Some(a.clone()),
                ..EffectCtx::new(pov.source.unwrap_or(id), pov.you)
            };
            let queue = effects.clone().into();
            (!effects.is_empty()).then_some(Task::Effects { ctx, queue })
        };
        let by = pov.source;
        match &**a {
            Ability::ExileInsteadOfDying(f) if dies && fits(f) => Some(Detour {
                by,
                ..Detour::to(Zone::Exile)
            }),
            Ability::InsteadOfDying { what, effects } if dies && fits(what) => Some(Detour {
                by,
                then: then(effects),
                ..Detour::to(Zone::Exile)
            }),
            Ability::InsteadOfGraveyard {
                what,
                to,
                counters,
                discarded: false,
                dying,
                at,
                may,
                then: effects,
                ..
            } if (!may || self.goes_elsewhere(id))
                && (!dying || dies && look.chars(id).is_some_and(|c| c.is_creature()))
                && fits(what) =>
            {
                Some(Detour {
                    to: *to,
                    by: by.filter(|by| *by != id),
                    counters: counters.clone(),
                    at: *at,
                    then: then(effects),
                })
            }
            _ => None,
        }
    }
}
