//! Phasing (rule 702.26). A phased-out permanent keeps its id and everything
//! about it, but it is not among the objects of the game until it is back.

use crate::card::{Filter, Modification, PhaseOut, PlayerRule, Restriction, Trigger};
use crate::chars::{Characteristics, Look};
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Phased {
    pub object: Object,
    /// What it was as it phased out.
    pub chars: Arc<Characteristics>,
    /// It phases in before this player untaps.
    under: PlayerId,
    /// It was attached to this and only phases in together with it (rule
    /// 702.26g).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    with: Option<ObjectId>,
    /// It stays away until this leaves the battlefield, and not longer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<ObjectId>,
    /// It stays away until this happens, for an effect of this player and source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) until_event: Option<(Box<Trigger>, PlayerId, ObjectId)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    tapped: bool,
    /// Nothing keeps it away any more: what it waited for is gone, or the turn
    /// of a player who left would have begun (rule 702.26n).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    free: bool,
}

impl Game {
    /// The permanents that are phased out. They are nowhere else.
    pub fn phased_out(&self) -> impl Iterator<Item = &Object> {
        self.phased.iter().map(|x| &x.object)
    }

    /// Whether this player may look at the front of this phased-out permanent.
    pub(crate) fn knows_phased(&self, p: PlayerId, id: ObjectId) -> bool {
        let known = |x: &Phased| x.object.face_down.is_none() || x.under == p || x.object.seen_by.contains(&p);
        self.phased.iter().any(|x| x.object.id == id && known(x))
    }

    pub(crate) fn is_phased_out(&self, id: ObjectId) -> bool {
        self.phased.iter().any(|x| x.object.id == id)
    }

    /// These phase out, with everything attached to them.
    fn phase_out(&mut self, ids: &[ObjectId], until: Option<ObjectId>, tapped: bool) -> Vec<ObjectId> {
        self.refresh();
        let can = |id: &ObjectId| {
            let now = self.cache.get(id);
            now.is_some_and(|c| !c.restricted(Restriction::CantPhaseOut))
        };
        let host = |id: ObjectId| self.objects.get(&id).and_then(|o| o.attached_to);
        let ids: Vec<ObjectId> = ids.iter().copied().filter(can).collect();
        // What goes along anyway only does that (rule 702.26h).
        let along = |id: ObjectId| {
            let hosts = std::iter::successors(host(id), |h| host(*h));
            hosts.take(self.battlefield.len()).any(|h| ids.contains(&h))
        };
        let direct = ids.iter().filter(|id| !along(**id)).map(|id| (*id, None));
        let mut all: Vec<(ObjectId, Option<ObjectId>)> = vec![];
        direct.for_each(|x| {
            if !all.contains(&x) {
                all.push(x)
            }
        });
        let mut i = 0;
        while i < all.len() {
            let on = all[i].0;
            let there = self
                .battlefield
                .iter()
                .copied()
                .filter(|a| host(*a) == Some(on))
                .filter(can);
            let new: Vec<_> = there.filter(|a| all.iter().all(|x| x.0 != *a)).collect();
            all.extend(new.into_iter().map(|a| (a, Some(on))));
            i += 1;
        }
        // Abilities about it look back (rule 603.10b).
        self.begin_batch();
        for (object, _) in &all {
            self.emit(Event::Did {
                object: *object,
                word: "phases out".into(),
                to: None,
            });
        }
        let known: Vec<_> = all.iter().filter_map(|(id, _)| self.last_known(*id)).collect();
        for ((id, with), (_, lki)) in all.iter().zip(&known) {
            self.remove_from_combat(*id);
            let mut object = self.objects.remove(id).unwrap();
            // Not even if both of them go and come back together.
            (object.paired_with, object.paired_by) = (None, None);
            self.battlefield.retain(|x| x != id);
            self.phased.push(Phased {
                object,
                under: lki.chars.controller,
                chars: lki.chars.clone(),
                with: *with,
                until,
                until_event: None,
                tapped,
                free: false,
            });
        }
        self.lki.extend(known);
        self.dirty = true;
        ids
    }

    /// These phase in, with everything that phased out with them.
    fn phase_in(&mut self, ids: Vec<ObjectId>) {
        let mut ids = ids;
        let mut i = 0;
        while i < ids.len() {
            let with = self.phased.iter().filter(|x| x.with == Some(ids[i]));
            let with: Vec<ObjectId> = with.map(|x| x.object.id).collect();
            ids.extend(with);
            i += 1;
        }
        if ids.is_empty() {
            return;
        }
        let all = std::mem::take(&mut self.phased);
        let (back, stay): (Vec<Phased>, Vec<Phased>) = all.into_iter().partition(|x| ids.contains(&x.object.id));
        self.phased = stay;
        let mut prepared = vec![];
        for x in back {
            let (id, mut object) = (x.object.id, x.object);
            // The copy of its spell is gone (rule 723.3c).
            if object.prepared.take().is_some() {
                prepared.push((id, x.under));
            }
            self.copying |= object.becomes.is_some();
            object.tapped |= x.tapped;
            // What it was attached to may be gone (rule 702.26i).
            let there = |h: &ObjectId| ids.contains(h) || self.objects.contains_key(h);
            object.attached_to = object.attached_to.filter(there);
            self.lki.remove(&id);
            self.objects.insert(id, object);
            self.battlefield.push(id);
        }
        for (id, p) in prepared {
            self.copy_its_spell(id, p);
        }
        self.dirty = true;
        self.begin_batch();
        for object in ids {
            self.emit(Event::Did {
                object,
                word: "phases in".into(),
                to: None,
            });
        }
    }

    fn kept_out(&self, x: &Phased) -> bool {
        let id = x.object.id;
        let stays = Modification::Rule(Restriction::CantPhaseIn);
        self.has_rule(x.under, &PlayerRule::CantPhaseIn)
            || (self.floating.iter()).any(|f| f.objects.contains(&id) && f.gives.contains(&stays))
    }

    /// The first thing in each untap step (rules 502.1, 702.26a).
    pub(crate) fn phases_change(&mut self) {
        let p = self.active;
        self.refresh();
        let out = self.controlled_by(p).filter(|id| self.cache[id].has_named("phasing"));
        let out: Vec<ObjectId> = out.collect();
        let lost = |p: PlayerId| self.player(p).lost;
        let back = self.phased.iter().filter(|x| {
            let waits = x.until.is_some() || x.until_event.is_some();
            let turn = !waits && (x.under == p || x.free && lost(x.under));
            x.with.is_none() && turn && !self.kept_out(x)
        });
        let back = back.map(|x| x.object.id).collect();
        self.phase_out(&out, None, false);
        self.phase_in(back);
    }

    /// What waited for this to leave the battlefield is on its way back.
    pub(crate) fn free_the_phased(&mut self, by: ObjectId) {
        for x in &mut self.phased {
            if x.until == Some(by) {
                (x.until, x.free) = (None, true);
            }
        }
    }

    /// The same for those that wait for something to happen.
    pub(crate) fn event_frees(&mut self, over: &[ObjectId]) {
        for x in self.phased.iter_mut().filter(|x| over.contains(&x.object.id)) {
            (x.until_event, x.free) = (None, true);
        }
    }

    /// Whether something should phase in right now.
    pub(crate) fn phased_and_free(&self) -> bool {
        (self.phased.iter()).any(|x| x.free && !self.player(x.under).lost && x.with.is_none() && !self.kept_out(x))
    }

    pub(crate) fn phase_in_the_free(&mut self) {
        let free = self.phased.iter().filter(|x| x.free && !self.player(x.under).lost);
        let free = free.filter(|x| x.with.is_none() && !self.kept_out(x));
        let free = free.map(|x| x.object.id).collect();
        self.phase_in(free);
    }

    /// The turn of a player who left the game would have begun.
    pub(crate) fn no_turn_to_phase_in(&mut self, p: PlayerId) {
        let theirs = self.phased.iter_mut().filter(|x| x.under == p);
        theirs.for_each(|x| x.free = true);
    }

    /// Phased-out permanents leave with their owner (rule 702.26k).
    pub(crate) fn phased_leave(&mut self, owner: PlayerId) {
        self.phased.retain(|x| x.object.owner != owner);
        let there: Vec<ObjectId> = self.phased.iter().map(|x| x.object.id).collect();
        for x in &mut self.phased {
            // Without its host it comes back by itself.
            x.with = x.with.filter(|h| there.contains(h));
        }
    }

    pub(crate) fn effect_phase_out(&mut self, how: &PhaseOut, ctx: &EffectCtx) {
        // "Until this leaves the battlefield" is over already (rule 611.2b).
        let gone = how.until_this_leaves && !self.cache.contains_key(&ctx.source);
        let ids = match gone {
            true => vec![],
            false => self.live(&how.what, ctx),
        };
        let back = match &how.back {
            Some(f) => self.phased_matching(f, ctx),
            None => vec![],
        };
        let out = self.phase_out(&ids, how.until_this_leaves.then_some(ctx.source), how.tapped);
        if let Some(t) = &how.until {
            for x in self.phased.iter_mut().filter(|x| out.contains(&x.object.id)) {
                x.until_event = Some((t.clone(), ctx.controller, ctx.source));
            }
        }
        self.phase_in(back);
        self.set_last(out.into_iter().map(Target::Object).collect());
    }

    /// Phased-out permanents that would match if they were there.
    fn phased_matching(&mut self, f: &Filter, ctx: &EffectCtx) -> Vec<ObjectId> {
        let all: Vec<ObjectId> = (self.phased.iter())
            .filter(|x| x.with.is_none() && !self.kept_out(x))
            .map(|x| x.object.id)
            .collect();
        let phased = self.phased.clone();
        for x in phased {
            self.battlefield.push(x.object.id);
            self.objects.insert(x.object.id, x.object);
        }
        let map = self.compute_characteristics();
        let look = Look {
            map: &map,
            ..self.look()
        };
        let found = all.into_iter().filter(|id| look.matches(*id, f, ctx.pov())).collect();
        for x in &self.phased {
            self.objects.remove(&x.object.id);
            self.battlefield.retain(|id| *id != x.object.id);
        }
        found
    }
}
