//! Copies of permanents, spells and abilities, and new targets for what is on
//! the stack (rules 707, 115.7).

use crate::card::*;
use crate::cast::CastInfo;
use crate::chars::{Characteristics, FloatingEffect};
use crate::db::CardDb;
use crate::decision::*;
use crate::doors::copied_rooms;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::layers::{added, fixed_numbers, is_defining, subtypes_last};
use crate::targets::TargetSet;
use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// Copiable values that an object has instead of its own (rule 707.2).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Copied {
    pub card: CardId,
    /// "Except it has haste": copies of this have it too (rule 707.9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Modification>,
    /// A token of something that only copied a double-faced permanent does not
    /// have the other face (rule 707.8a).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_face: bool,
    /// The numbers that are lit up on an Attraction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<u8>,
    /// For flip cards: what it is once it is flipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) flipped: Option<Arc<Copied>>,
    /// For Rooms: what it is with these doors unlocked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rooms: Vec<Arc<Copied>>,
    #[serde(skip)]
    base: OnceLock<Arc<Characteristics>>,
}

impl PartialEq for Copied {
    fn eq(&self, o: &Self) -> bool {
        let same = self.card == o.card && self.except == o.except;
        same && self.one_face == o.one_face && self.lights == o.lights
    }
}

impl Copied {
    pub(crate) fn new(card: CardId, except: Vec<Modification>) -> Self {
        Copied {
            card,
            except,
            one_face: false,
            lights: vec![],
            flipped: None,
            rooms: vec![],
            base: OnceLock::new(),
        }
    }

    /// The same with these exceptions on top.
    fn with(&self, more: &[Modification]) -> Self {
        let and = |c: &Arc<Copied>| Arc::new(c.with(more));
        Copied {
            except: self.except.iter().chain(more).cloned().collect(),
            flipped: self.flipped.as_ref().map(and),
            rooms: self.rooms.iter().map(and).collect(),
            base: OnceLock::new(),
            ..self.clone()
        }
    }

    /// Whether the exceptions set one of the things that these define.
    fn sets(&self, defined: &[Modification]) -> bool {
        use Modification::*;
        let sets = |e: &Modification, d: &Modification| {
            matches!(
                (e, d),
                (SetPt(..), DefinePt(..)) | (SetCreatureTypes(_), EveryCreatureType) | (SetColors(_), SetColors(_))
            )
        };
        self.except.iter().any(|e| defined.iter().any(|d| sets(e, d)))
    }

    pub(crate) fn base<'a>(&'a self, db: &'a CardDb) -> &'a Arc<Characteristics> {
        if self.except.is_empty() {
            return db.base(self.card);
        }
        self.base.get_or_init(|| {
            let mut c = (**db.base(self.card)).clone();
            // What an exception sets is not defined by an ability (rule 707.9d).
            c.abilities
                .retain(|a| !matches!(&**a, Ability::Static(s) if is_defining(s) && self.sets(&s.gives)));
            for m in subtypes_last(self.except.iter()) {
                c.modify(m, PlayerId(0), fixed_numbers(m));
            }
            Arc::new(c)
        })
    }
}

impl Object {
    /// The copy effect that counts: the latest one (rule 613.2a). Whether it is
    /// flipped belongs to the permanent, not to what it copies (rule 110.5c).
    pub(crate) fn copied(&self) -> Option<&Arc<Copied>> {
        let copied = self.becomes.as_ref().or(self.copies.as_ref())?;
        let room = copied.rooms.get(self.doors as usize);
        let other = copied.flipped.as_ref().filter(|_| self.flipped);
        room.or(other).or(Some(copied))
    }
}

/// No mana was spent on a copy (rule 707.10), and it was not cast: from nowhere,
/// and nothing was true "as you cast this spell".
fn not_cast(c: &mut CastInfo) {
    c.no_mana();
    c.gained.clear();
    c.from = None;
    c.off_time = false;
    c.as_cast.clear();
    c.counted_as_cast.clear();
}

impl Game {
    /// Whether it has another face that it can turn over to.
    pub(crate) fn double_faced(&self, o: &Object) -> bool {
        let copies_one = o.token && o.copies.as_ref().is_some_and(|c| c.one_face);
        let layout = self.db.card(o.card.front()).layout;
        matches!(layout, Layout::Transform | Layout::Modal) && !copies_one
    }

    /// What a copy of this object is (rule 707.2). A copy of a face-down card
    /// is a face-up creature without a name (rule 707.2b), and being flipped is
    /// not copied (rule 710.2).
    pub(crate) fn copy_of(&self, id: ObjectId, except: Vec<Modification>, token: bool) -> Option<Arc<Copied>> {
        let look = self.look();
        let o = look.object(id)?;
        let mut all = match o.shown() {
            // What was noted about it is not copied: "if this creature was embalmed".
            Some(c) => {
                let noted = |m: &&Modification| matches!(m, Modification::Mark(_));
                c.except.iter().filter(|m| !noted(m)).cloned().collect()
            }
            None => vec![],
        };
        let mut card = o.face();
        if o.zone == Zone::Battlefield && self.db.is_bestowed(card) {
            card = card.front(); // That it is an Aura is not copied.
        }
        let layout = self.db.card(card.front()).layout;
        // Only a token gets both faces, and with them the mana value of the
        // front (rules 202.3b, 707.8a).
        let two = matches!(layout, Layout::Transform | Layout::Modal);
        let one_face = two && !(token && self.double_faced(o));
        // Neither does a copy of a melded permanent have its mana value (rule 713.5c).
        // The back of a modal card has a mana cost of its own.
        if one_face && card.side() > 0 && layout == Layout::Transform || layout == Layout::Melded {
            all.push(Modification::NoManaCost);
        }
        all.extend(except);
        Some(Arc::new(match layout {
            Layout::Flip => Copied {
                flipped: Some(Arc::new(Copied::new(card.on_side(1), all.clone()))),
                ..Copied::new(card.front(), all)
            },
            // Which doors are unlocked is not copied.
            Layout::Room if o.zone != Zone::Stack => Copied {
                rooms: copied_rooms(card.front(), &all),
                ..Copied::new(card.front(), all)
            },
            _ => Copied {
                one_face: one_face && token,
                lights: o.lights().to_vec(),
                ..Copied::new(card, all)
            },
        }))
    }

    /// Modifications as they begin: with their numbers (rule 611.2d), and with
    /// the ability that they are a part of instead of "this ability".
    pub(crate) fn settled(&self, gives: Vec<Modification>, ctx: &EffectCtx) -> Vec<Modification> {
        let look = self.look();
        let gives: Vec<Modification> = gives.into_iter().map(|m| self.settled_host(m, ctx)).collect();
        let gives = gives.iter().flat_map(|m| look.settled_choice(m, ctx.pov()));
        let gives: Vec<Modification> = gives.map(|m| m.into_owned()).collect();
        let fix = |v: &Value| Value::N(look.value(v, ctx));
        let settle = |m| match m {
            Modification::AddPt(p, t) => {
                let is = |c: &Condition| look.condition(c, ctx);
                let fix = |v: &Value| Value::N(added(v, &|v| look.value(v, ctx), &is));
                Some(Modification::AddPt(fix(&p), fix(&t)))
            }
            Modification::SetPt(p, t) => Some(Modification::SetPt(p.as_ref().map(fix), t.as_ref().map(fix))),
            Modification::StartingLoyalty(n) => Some(Modification::StartingLoyalty(fix(&n))),
            Modification::ThisAbility => ctx.ability.clone().map(Modification::AddAbility),
            Modification::LoseThisAbility => ctx.ability.clone().map(Modification::LoseAbility),
            Modification::Combat(rule) => Some(Modification::Combat(look.settled_duty(rule, ctx))),
            Modification::EntersWith(mut how) => {
                how.counters.iter_mut().for_each(|(_, n)| *n = fix(n));
                Some(Modification::EntersWith(how))
            }
            m => Some(m),
        };
        gives.into_iter().filter_map(settle).collect()
    }

    /// "Enchant creature put onto the battlefield with this" is about that one,
    /// and "except by creatures in that pile" about those that are in it now.
    fn settled_host(&self, m: Modification, ctx: &EffectCtx) -> Modification {
        match m {
            Modification::Enchants(Filter::All(v)) => {
                let these = |f| self.settled_these(f, ctx);
                Modification::Enchants(Filter::All(v.into_iter().map(these).collect()))
            }
            Modification::BlockedOnlyBy(f) => Modification::BlockedOnlyBy(self.settled_these(f, ctx)),
            Modification::BlocksOnly(f) => Modification::BlocksOnly(self.settled_these(f, ctx)),
            Modification::AddAbility(a) => Modification::AddAbility(self.settled_now(a, ctx)),
            m => m,
        }
    }

    /// The same ability with what [`Sel::Now`] stands for.
    pub(crate) fn settled_now(&self, a: Arc<Ability>, ctx: &EffectCtx) -> Arc<Ability> {
        fn fix(json: Json, now: &dyn Fn(Sel) -> Sel) -> Json {
            match json {
                Json::Array(all) => all.into_iter().map(|x| fix(x, now)).collect(),
                Json::Object(mut all) => match all.remove("now").map(serde_json::from_value) {
                    Some(Ok(s)) => serde_json::to_value(now(s)).unwrap_or_default(),
                    _ => Json::Object(all.into_iter().map(|(k, x)| (k, fix(x, now))).collect()),
                },
                json => json,
            }
        }
        let Ok(json) = serde_json::to_value(&*a) else { return a };
        if !json.to_string().contains(r#"{"now":"#) {
            return a;
        }
        let now = |s: Sel| Sel::These(self.look().select(&s, ctx));
        serde_json::from_value(fix(json, &now)).map_or(a, Arc::new)
    }

    fn settled_these(&self, f: Filter, ctx: &EffectCtx) -> Filter {
        let all = |v: Vec<Filter>| v.into_iter().map(|f| self.settled_these(f, ctx)).collect();
        match f {
            Filter::Is(s) if *s != Sel::This => Filter::Is(Box::new(Sel::These(self.look().select(&s, ctx)))),
            Filter::All(v) => Filter::All(all(v)),
            Filter::AnyOf(v) => Filter::AnyOf(all(v)),
            Filter::Not(f) => Filter::Not(Box::new(self.settled_these(*f, ctx))),
            f => f,
        }
    }

    /// Sets something that others can copy, of a permanent or of something that
    /// is on its way.
    pub(crate) fn set_copiable(&mut self, id: ObjectId, gives: Vec<Modification>) {
        let Some(o) = self.objects.get(&id) else { return };
        let (own, at_all) = (o.copies.clone(), o.zone == Zone::Battlefield);
        let (card, there) = (o.card, o.zone == Zone::Stack || o.token || at_all);
        let face = o.face();
        let more = |c: Option<Arc<Copied>>, card: CardId| match c {
            Some(c) => c.with(&gives),
            None => Copied::new(card, gives.clone()),
        };
        if let Some(a) = self.arrival(id) {
            let card = if there { face } else { card.on_side(a.side) };
            a.copies = Some(Arc::new(more(a.copies.take().or(own), card)));
        } else if at_all {
            self.objects.get_mut(&id).unwrap().copies = Some(Arc::new(more(own, face)));
            self.dirty = true;
        }
    }

    pub(crate) fn become_copy(&mut self, what: Vec<ObjectId>, copied: Arc<Copied>, until: Duration, ctx: &EffectCtx) {
        let until = self.settled_until(until, ctx);
        if what.is_empty() || !self.begins(&until, ctx) {
            return;
        }
        let card = copied.card;
        let timestamp = self.tick();
        self.floating.push(FloatingEffect {
            timestamp,
            source: ctx.source,
            controller: ctx.controller,
            objects: what.clone(),
            matching: None,
            gives: vec![Modification::Become(copied)],
            players: vec![],
            rules: vec![],
            ctx: None,
            until,
            since: self.turn,
        });
        self.dirty = true;
        self.refresh();
        for object in what {
            self.emit(Event::BecameCopy { object, card });
        }
    }

    /// "Enchanted creature is a copy of the chosen creature": since when, which
    /// one, and what it is a copy of.
    fn noted_copies(&self) -> Vec<(u64, ObjectId, Arc<Copied>)> {
        let says = |a: &Arc<Ability>| match &**a {
            Ability::Static(s) => s.affects == Filter::Host && s.gives.contains(&Modification::BecomeNoted),
            _ => false,
        };
        let one = |id: &ObjectId| {
            let o = &self.objects[id];
            let copy = o.chosen.as_ref()?.copy.clone()?;
            let acts = self.db.base_of(o).abilities.iter().any(says);
            acts.then_some((o.timestamp, o.attached_to?, copy))
        };
        self.battlefield.iter().filter_map(one).collect()
    }

    /// Which permanents are copies because of an effect now.
    fn copies_now(&self) -> BTreeMap<ObjectId, Arc<Copied>> {
        let mut all = self.noted_copies();
        for f in &self.floating {
            for g in &f.gives {
                if let Modification::Become(c) = g {
                    all.extend(f.objects.iter().map(|id| (f.timestamp, *id, c.clone())));
                }
            }
        }
        all.sort_by_key(|x| x.0);
        all.into_iter().map(|(_, id, c)| (id, c)).collect()
    }

    /// Notes at them what they are copies of.
    pub(crate) fn note_copies(&mut self) {
        let now = self.copies_now();
        if now.is_empty() && !self.copying {
            return;
        }
        self.copying = !now.is_empty();
        for id in &self.battlefield {
            let o = self.objects.get_mut(id).unwrap();
            if o.becomes.as_ref() != now.get(id) {
                o.becomes = now.get(id).cloned();
            }
        }
    }

    /// Whether that is up to date.
    pub(crate) fn copies_are_noted(&self) -> bool {
        let now = self.copies_now();
        let mut all = self.battlefield.iter().map(|id| &self.objects[id]);
        all.all(|o| o.becomes.as_ref() == now.get(&o.id))
    }
}

/// What happens to each target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Change {
    No,
    /// The player may choose another one.
    May,
    /// Every one has to become another one, of these if there is a list, or
    /// none of them changes (rule 115.7a).
    Must(Option<Vec<Target>>),
    /// The same with only one of them (rule 115.7b).
    One(Option<Vec<Target>>),
    /// Each one becomes any legal one at random, which can be the same again.
    Random(Option<Vec<Target>>),
}

/// Goes through the targets of something on the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Retarget {
    item: ObjectId,
    pub player: PlayerId,
    /// The target it is at: part, entry and position.
    part: usize,
    slot: usize,
    n: usize,
    change: Change,
    /// What became a target of it.
    told: Vec<Target>,
    is_copy: bool,
    /// Whether one of them is another one now.
    #[serde(default)]
    changed: bool,
}

impl Retarget {
    pub fn new(item: ObjectId, player: PlayerId, change: Change, is_copy: bool) -> Self {
        Retarget {
            item,
            player,
            part: 0,
            slot: 0,
            n: 0,
            change,
            told: vec![],
            is_copy,
            changed: false,
        }
    }
}

/// Looks for other targets for everything at once.
struct Search<'a> {
    set: TargetSet<'a>,
    old: &'a [Vec<Target>],
    only: Option<&'a [Target]>,
}

impl Search<'_> {
    /// What the next one, which belongs to this entry, can be. It gives up
    /// looking ahead after some `steps`.
    fn open(&self, chosen: &mut Vec<Vec<Target>>, slot: usize, steps: &mut u32) -> Vec<Target> {
        let mut new = self.set.legal(slot, chosen).into_owned();
        new.retain(|x| self.goes(chosen, slot, *x));
        new.retain(|x| {
            chosen[slot].push(*x);
            let ok = self.rest(chosen, slot, steps);
            chosen[slot].pop();
            ok
        });
        new
    }

    fn goes(&self, chosen: &[Vec<Target>], slot: usize, x: Target) -> bool {
        let old = self.old[slot][chosen[slot].len()];
        x != old && self.only.is_none_or(|o| o.contains(&x)) && self.set.goes(slot, x, chosen)
    }

    /// Whether everything after these can change.
    fn rest(&self, chosen: &mut Vec<Vec<Target>>, from: usize, steps: &mut u32) -> bool {
        let Some(slot) = (from..self.old.len()).find(|s| chosen[*s].len() < self.old[*s].len()) else {
            return true;
        };
        if *steps == 0 {
            return true;
        }
        *steps -= 1;
        let new = self.set.legal(slot, chosen).into_owned();
        new.into_iter().any(|x| {
            self.goes(chosen, slot, x) && {
                chosen[slot].push(x);
                let ok = self.rest(chosen, slot, steps);
                chosen[slot].pop();
                ok
            }
        })
    }
}

impl Game {
    /// What this one target can become while the others stay.
    fn one_changes(&self, at: usize, t: &Retarget) -> Vec<Target> {
        let item = &self.stack[at];
        let part = &item.parts[t.part];
        let old = part.targets[t.slot][t.n];
        // As if it had not been chosen yet.
        let mut chosen = part.targets.clone();
        chosen[t.slot].remove(t.n);
        let all = TargetSet::new(self.look(), &item.ctx, &part.specs);
        let mut new = all.legal(t.slot, &chosen).into_owned();
        new.retain(|x| *x != old && all.goes(t.slot, *x, &chosen));
        if part.specs[t.slot].apart {
            let others = item.parts.iter().enumerate().filter(|(i, _)| *i != t.part);
            let others = Vec::from_iter(others.flat_map(|(_, p)| p.targets.iter().flatten()));
            new.retain(|x| !others.contains(&x));
        }
        if let Change::One(Some(only)) = &t.change {
            new.retain(|x| only.contains(x));
        }
        new
    }

    /// Whether the target that it is at is not legal next to those before it,
    /// if this is what they are.
    fn clashes(&self, at: usize, t: &Retarget, targets: &[Vec<Target>]) -> bool {
        let item = &self.stack[at];
        let set = TargetSet::new(self.look(), &item.ctx, &item.parts[t.part].specs);
        let mut before = targets[..t.slot].to_vec();
        before.push(targets[t.slot][..t.n].to_vec());
        before.resize(targets.len(), vec![]);
        let this = targets[t.slot][t.n];
        !set.goes(t.slot, this, &before) || set.is_left_out(t.slot, this, &before)
    }

    /// What it can become so that those after it stay legal or can change as
    /// well (rule 115.7d).
    fn new_ones(&self, at: usize, t: &Retarget) -> Vec<Target> {
        let targets = &self.stack[at].parts[t.part].targets;
        let mut new = self.one_changes(at, t);
        new.retain(|x| {
            let mut then = targets.clone();
            then[t.slot][t.n] = *x;
            let later = |slot: usize| (0..then[slot].len()).map(move |n| (slot, n));
            let mut later = (0..then.len()).flat_map(later).filter(|x| *x > (t.slot, t.n));
            later.all(|(slot, n)| {
                let next = Retarget { slot, n, ..t.clone() };
                !self.clashes(at, &next, &then) || self.clashes(at, &next, targets) || {
                    let old = then[slot][n];
                    self.legal_after(at, &next, &then).into_iter().any(|x| x != old)
                }
            })
        });
        new
    }

    /// What the target that it is at could be next to those before it.
    fn legal_after(&self, at: usize, t: &Retarget, targets: &[Vec<Target>]) -> Vec<Target> {
        let item = &self.stack[at];
        let set = TargetSet::new(self.look(), &item.ctx, &item.parts[t.part].specs);
        let mut others = targets.to_vec();
        others[t.slot].remove(t.n);
        let mut all = set.legal(t.slot, &others).into_owned();
        all.retain(|x| set.goes(t.slot, *x, &others));
        all
    }

    /// Whether one of the targets after this can change.
    fn more_can_change(&self, at: usize, t: &Retarget) -> bool {
        let parts = self.stack[at].parts.iter().enumerate();
        let all = parts.flat_map(|(part, p)| {
            let slots = p.targets.iter().enumerate();
            slots.flat_map(move |(slot, s)| (0..s.len()).map(move |n| (part, slot, n)))
        });
        let mut later = all.filter(|x| *x > (t.part, t.slot, t.n));
        later.any(|(part, slot, n)| {
            let next = Retarget {
                part,
                slot,
                n,
                ..t.clone()
            };
            !self.one_changes(at, &next).is_empty()
        })
    }

    /// Whoever gains control of something on the stack is "you" for it.
    pub(crate) fn take_from_stack(&mut self, id: ObjectId, player: PlayerId) {
        let Some(i) = self.stack.iter_mut().find(|i| i.id == id) else {
            return;
        };
        (i.controller, i.ctx.controller) = (player, player);
        if let Some(o) = self.objects.get_mut(&id) {
            let by_default = o.put_by.unwrap_or(o.controller);
            o.put_by = (by_default != player).then_some(by_default);
            o.controller = player;
        }
        self.dirty = true;
    }

    /// Two players get what the other one controls of these (rule 701.12b).
    /// Without all of them, or if nobody would get anything new, nothing
    /// happens.
    pub(crate) fn exchange_control(&mut self, all: &[Sel], ctx: &EffectCtx) {
        let look = self.look();
        let there = |id: &ObjectId| {
            let zone = look.object(*id).map(|o| o.zone);
            zone.is_none_or(|z| matches!(z, Zone::Battlefield | Zone::Stack))
        };
        let live = |s: &Sel| self.live(s, ctx).into_iter().filter(there).collect();
        let ids: Vec<Vec<ObjectId>> = all.iter().map(live).collect();
        let mut both = ids.iter().flatten().map(|id| (*id, look.controller(*id)));
        let both: Option<Vec<(ObjectId, PlayerId)>> = both.by_ref().map(|(id, p)| Some((id, p?))).collect();
        let both = both.filter(|_| ids.iter().all(|x| !x.is_empty())).unwrap_or_default();
        let mut players: Vec<PlayerId> = both.iter().map(|x| x.1).collect();
        players.sort();
        players.dedup();
        let kept = |x: &(ObjectId, PlayerId)| {
            self.cache
                .get(&x.0)
                .is_some_and(|c| c.restricted(Restriction::KeepsController))
        };
        let done = match players[..] {
            _ if both.iter().any(kept) => vec![],
            [a, b] => both.iter().map(|(id, p)| (*id, if *p == a { b } else { a })).collect(),
            _ => vec![],
        };
        for (id, controller) in &done {
            let ctx = EffectCtx {
                controller: *controller,
                ..ctx.clone()
            };
            self.modify(
                vec![*id],
                None,
                vec![Modification::GainControl],
                Duration::Forever,
                &ctx,
            );
        }
        self.set_last(done.into_iter().map(|(id, _)| Target::Object(id)).collect());
    }

    /// Puts a copy on top of the stack. It has the same choices as the original
    /// and is controlled by `player`. It is not cast. The original may have
    /// left the stack already (rule 608.2h). Of a permanent spell it becomes a
    /// token once it resolves (rule 608.3f).
    /// "This spell can't be copied", or an ability that is called so.
    fn cant_be_copied(&self, item: &StackItem) -> bool {
        let rule = Modification::Rule(Restriction::CantBeCopied);
        let itself = |a: &Arc<Ability>| matches!(&**a, Ability::Static(s) if s.affects == Filter::This && s.gives.contains(&rule));
        let look = self.look();
        let spell = look.chars(item.id).filter(|_| item.is_spell());
        spell.is_some_and(|c| c.restricted(Restriction::CantBeCopied) || c.abilities.iter().any(itself))
            || item.ctx.ability.as_ref().is_some_and(|a| a.is_called("uncopyable"))
    }

    pub(crate) fn copy_on_stack(
        &mut self,
        of: ObjectId,
        player: PlayerId,
        except: &[Modification],
    ) -> Option<ObjectId> {
        let mut copy = self.stack.iter().chain(&self.past).find(|i| i.id == of)?.clone();
        // Effects that changed the text of the spell are not copied.
        for (p, old) in copy.parts.iter_mut().zip(copy.printed.take().into_iter().flatten()) {
            (p.specs, p.effects) = (old.specs, old.effects);
        }
        if self.cant_be_copied(&copy) {
            return None;
        }
        let id = if copy.is_spell() {
            let old = self.look().object(of)?.clone();
            let copies = match except {
                [] => old.copies,
                _ => self.copy_of(of, except.to_vec(), true),
            };
            let id = self.new_object(old.card.on_side(old.side), player, Zone::Stack);
            let o = self.objects.get_mut(&id).unwrap();
            o.token = true;
            o.copies = copies;
            o.face_down = old.face_down;
            o.cast = old.cast;
            not_cast(&mut o.cast);
            not_cast(&mut copy.ctx.cast);
            copy.source = id;
            copy.ctx.source = id;
            // Something may say what spells are like.
            self.dirty = true;
            id
        } else {
            self.new_id()
        };
        copy.id = id;
        copy.controller = player;
        copy.ctx.item = id;
        copy.ctx.controller = player;
        self.stack.push(copy);
        // Effects on all spells are for the copy, too.
        self.dirty = true;
        self.emit(Event::StackCopied { player, item: id, of });
        Some(id)
    }

    /// Exiles a spell and keeps what was chosen for it. Nothing comes back of
    /// what is no card.
    pub(crate) fn exile_spell(&mut self, id: ObjectId, counters: Vec<(String, u32)>) -> Option<ObjectId> {
        let item = self.stack.iter().find(|i| i.id == id && i.is_spell())?.clone();
        let (cast, face_down) = (self.objects[&id].cast.clone(), self.objects[&id].face_down);
        let looks = face_down.and_then(|_| self.copy_of(id, vec![], false));
        self.off_stack(id);
        let to = Move {
            counters,
            ..Move::new(id, Zone::Exile)
        };
        let new = self.move_objects(vec![to])[0]?;
        let o = self.objects.get_mut(&new).filter(|o| o.zone == Zone::Exile)?;
        o.was_spell = Some(Box::new((item, cast)));
        o.looks = looks;
        Some(new)
    }

    /// Puts it onto the stack as a copy of the spell that it was. If that was
    /// face down, it is a face-up creature without a name now (rule 707.2b).
    pub(crate) fn resume_spell(&mut self, id: ObjectId) -> Option<ObjectId> {
        let old = self.objects.get_mut(&id).filter(|o| o.zone == Zone::Exile)?;
        let (mut item, mut cast) = *old.was_spell.take()?;
        let copies = old.looks.take();
        let (side, player) = (self.look().object(item.id).map_or(0, |o| o.side), item.controller);
        let to = Move {
            controller: Some(player),
            side,
            ..Move::new(id, Zone::Stack)
        };
        let new = self.move_objects(vec![to])[0]?;
        for c in [&mut cast, &mut item.ctx.cast] {
            not_cast(c);
        }
        let o = self.objects.get_mut(&new).unwrap();
        (o.cast, o.copies) = (cast, copies);
        for (p, old) in item.parts.iter_mut().zip(item.printed.take().into_iter().flatten()) {
            (p.specs, p.effects) = (old.specs, old.effects);
        }
        (item.id, item.source) = (new, new);
        (item.ctx.source, item.ctx.item) = (new, new);
        self.stack.push(item);
        self.dirty = true;
        Some(new)
    }

    /// Everything that it targets is `t` now.
    pub(crate) fn aim_all_at(&mut self, item: ObjectId, t: Target) {
        let Some(i) = self.stack.iter_mut().find(|i| i.id == item) else {
            return;
        };
        for part in &mut i.parts {
            part.targets.iter_mut().flatten().for_each(|x| *x = t);
            part.divided.iter_mut().flatten().for_each(|x| x.0 = t);
        }
    }

    /// The other targets that this one can become, so that the rest can change
    /// as well. Everything before it did already.
    fn all_change(&self, at: usize, t: &Retarget, only: Option<&[Target]>) -> Vec<Target> {
        let item = &self.stack[at];
        let part = &item.parts[t.part];
        let set = TargetSet::new(self.look(), &item.ctx, &part.specs);
        let mut chosen = part.targets[..t.slot].to_vec();
        chosen.push(part.targets[t.slot][..t.n].to_vec());
        chosen.resize(part.targets.len(), vec![]);
        let search = Search {
            set,
            old: &part.targets,
            only,
        };
        search.open(&mut chosen, t.slot, &mut 5_000)
    }

    /// Whether all targets can become other ones.
    fn can_change_all(&self, at: usize, only: Option<&[Target]>) -> bool {
        let parts = self.stack[at].parts.iter().enumerate();
        let mut parts = parts.filter_map(|(part, p)| Some((part, p.targets.iter().position(|s| !s.is_empty())?)));
        parts.all(|(part, slot)| {
            let first = Retarget {
                part,
                slot,
                ..Retarget::new(ObjectId(0), PlayerId(0), Change::May, false)
            };
            !self.all_change(at, &first, only).is_empty()
        })
    }

    pub(crate) fn new_targets(&mut self, mut t: Retarget, mut answer: Option<Choice>) {
        if let (Change::Must(only), None, (0, 0, 0)) = (&t.change, &answer, (t.part, t.slot, t.n)) {
            let at = self.stack.iter().position(|i| i.id == t.item);
            if !at.is_some_and(|at| self.can_change_all(at, only.as_deref())) {
                return;
            }
        }
        while let Some(at) = self.stack.iter().position(|i| i.id == t.item) {
            let item = &self.stack[at];
            let Some(part) = item.parts.get(t.part) else { break };
            let Some(slot) = part.targets.get(t.slot) else {
                (t.part, t.slot, t.n) = (t.part + 1, 0, 0);
                continue;
            };
            let Some(&old) = slot.get(t.n) else {
                (t.slot, t.n) = (t.slot + 1, 0);
                continue;
            };
            let new = match answer.take() {
                Some(Choice::Target(new)) => new,
                _ if t.change == Change::No => old,
                _ if matches!(t.change, Change::Random(_)) => {
                    let Change::Random(only) = &t.change else {
                        unreachable!()
                    };
                    let mut all = self.new_ones(at, &t);
                    all.extend((!self.clashes(at, &t, &part.targets)).then_some(old));
                    all.retain(|x| only.as_ref().is_none_or(|only| only.contains(x)));
                    match all.len() {
                        0 => old,
                        n => all[self.rng.below(n)],
                    }
                }
                _ => {
                    let new = match &t.change {
                        Change::Must(only) => self.all_change(at, &t, only.as_deref()),
                        Change::May => self.new_ones(at, &t),
                        _ => self.one_changes(at, &t),
                    };
                    let keep = match &t.change {
                        Change::Must(_) => new.is_empty(),
                        Change::One(_) => new.is_empty() || self.more_can_change(at, &t),
                        Change::May if t.changed => new.is_empty() || !self.clashes(at, &t, &part.targets),
                        _ => true,
                    };
                    let mut options = Vec::from_iter(keep.then_some(Choice::Target(old)));
                    options.extend(new.into_iter().map(Choice::Target));
                    if options.len() > 1 {
                        let kind = DecisionKind::NewTarget { item: t.item, old };
                        self.ask(t.player, kind, options, Task::NewTargets(t));
                        return;
                    }
                    match options[..] {
                        [Choice::Target(only)] => only,
                        _ => old,
                    }
                }
            };
            t.changed |= new != old;
            if (new != old || t.is_copy) && !t.told.contains(&new) {
                t.told.push(new);
            }
            let part = &mut self.stack[at].parts[t.part];
            part.targets[t.slot][t.n] = new;
            if let Some(share) = part.divided[t.slot].get_mut(t.n) {
                share.0 = new;
            }
            t.n += 1;
            if new != old && matches!(t.change, Change::One(_)) {
                break;
            }
        }
        let Some(by) = self.stack.iter().find(|i| i.id == t.item).map(|i| i.controller) else {
            return;
        };
        for target in t.told {
            self.emit(Event::BecameTarget {
                target,
                item: t.item,
                by,
            });
        }
    }
}
