//! Permanents on their way onto the battlefield. What has to be chosen for them
//! is chosen first, and then all of them enter together (rules 303.4f, 614.12,
//! 707.5).

use crate::card::*;
use crate::chars::*;
use crate::chosen::Chosen;
use crate::copies::Copied;
use crate::decision::*;
use crate::effects::{EffectCtx, Pick, PickThen};
use crate::event::Event;
use crate::face_down::FaceDown;
use crate::game::*;
use crate::layers::granted;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What was asked already.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Asked {
    Nothing,
    WhatToCopy,
    AsItEnters,
    Everything,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Arrival {
    /// The card or spell. New tokens wait in the command zone.
    pub object: ObjectId,
    pub controller: PlayerId,
    pub tapped: bool,
    pub side: u8,
    pub attach: Option<Target>,
    /// An Aura goes to one of these. If there are none, it is not limited.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<ObjectId>,
    pub copies: Option<Arc<Copied>>,
    pub chosen: Option<Arc<Chosen>>,
    /// On top of what its abilities say.
    pub counters: Vec<(String, u32)>,
    /// The same for a copy, see [`CopyWhat::with`], and what it copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<(Vec<EntersWith>, ObjectId)>,
    /// What was exiled to craft it (rule 702.167c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paid: Vec<ObjectId>,
    pub gives: Vec<(Vec<Modification>, Duration)>,
    /// How long it is a copy, if that ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Duration>,
    /// The card that it is melded with, see [`Move::melds`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub melds: Option<ObjectId>,
    /// It enters attacking one of these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attacks: Vec<Target>,
    /// Who puts it onto the battlefield, if that is not who will control it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PlayerId>,
    /// What has settled under whose control it enters, each once: itself or
    /// what gave it that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handed_over: Vec<ObjectId>,
    /// It goes there instead.
    pub instead: Option<Zone>,
    /// It stays where it is.
    pub stays: bool,
    pub asked: Asked,
    /// What it became a copy of on the way, one after the other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copied: Vec<ObjectId>,
    /// How many of its abilities about what to copy are done with.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub passed: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl Arrival {
    pub fn new(object: ObjectId, controller: PlayerId) -> Self {
        Arrival {
            object,
            controller,
            tapped: false,
            side: 0,
            attach: None,
            hosts: vec![],
            copies: None,
            chosen: None,
            counters: vec![],
            with: None,
            paid: vec![],
            gives: vec![],
            until: None,
            melds: None,
            attacks: vec![],
            by: None,
            handed_over: vec![],
            instead: None,
            stays: false,
            asked: Asked::Nothing,
            copied: vec![],
            passed: 0,
        }
    }
}

/// What happens once they are there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Then {
    #[default]
    Nothing,
    /// Nothing, and no other effect asked for it.
    Quietly,
    LandPlayed(PlayerId),
}

/// Tokens that an effect is about to create.
#[derive(Clone)]
pub(crate) struct TokenOrder {
    pub player: PlayerId,
    pub copied: Arc<Copied>,
    pub n: u32,
    pub tapped: bool,
    pub counters: Vec<(String, u32)>,
    pub attacks: Vec<Target>,
    pub attach: Option<ObjectId>,
    /// Which of several groups that are created together they belong to.
    pub group: usize,
}

/// So many of a kind are made at once at most, as every one of them takes
/// memory and time.
const MOST_TOKENS: u32 = 10_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Entering {
    pub all: Vec<Arrival>,
    pub then: Then,
}

impl Game {
    /// What is said about this object while it is on its way.
    pub(crate) fn arrival(&mut self, id: ObjectId) -> Option<&mut Arrival> {
        self.agenda.iter_mut().rev().find_map(|t| match t {
            Task::Enter(e) => e.all.iter_mut().find(|a| a.object == id),
            _ => None,
        })
    }

    /// Whether it is about to enter. What is chosen or moved meanwhile, as something
    /// else enters with it, can't be this one (rules 614.13a and b).
    pub(crate) fn is_arriving(&self, id: ObjectId) -> bool {
        self.agenda
            .iter()
            .any(|t| matches!(t, Task::Enter(e) if e.all.iter().any(|a| a.object == id)))
    }

    /// Puts cards onto the battlefield without casting them, all of them like
    /// this one.
    pub(crate) fn put_onto_battlefield(&mut self, ids: Vec<ObjectId>, who: Option<PlayerId>, how: &Arrival) {
        let permanent = |id: &ObjectId| self.db.card(self.objects[id].card.on_side(how.side)).is_permanent();
        let ids = ids.into_iter().filter(permanent);
        let all = ids.map(|id| {
            let controller = who.unwrap_or(self.objects[&id].owner);
            Arrival {
                object: id,
                controller,
                by: Some(how.controller).filter(|by| *by != controller),
                ..how.clone()
            }
        });
        self.enter(Entering {
            all: all.collect(),
            then: Then::Nothing,
        });
    }

    /// The same for Auras and Equipment that enter attached to something.
    pub(crate) fn put_attached(
        &mut self,
        ids: Vec<ObjectId>,
        who: Option<PlayerId>,
        host: Option<Target>,
        hosts: Vec<ObjectId>,
        how: &Arrival,
    ) {
        let arrival = |id: ObjectId| {
            let o = &self.objects[&id];
            let (card, controller) = (o.card.on_side(how.side), who.unwrap_or(o.owner));
            let def = self.db.card(card);
            let by = Some(how.controller).filter(|by| *by != controller);
            let holds = |h: ObjectId| self.cache[&h].is_creature() && !self.protected(h, id);
            let aura = def.is_aura();
            if aura && hosts.len() > 1 {
                let fits = |h: &ObjectId| self.can_enchant_as(id, card, controller, *h);
                return hosts.iter().any(fits).then(|| Arrival {
                    object: id,
                    controller,
                    by,
                    hosts: hosts.clone(),
                    ..how.clone()
                });
            }
            let attach = host.filter(|h| match (h, aura) {
                (Target::Object(h), true) => self.can_enchant_as(id, card, controller, *h),
                (Target::Player(p), _) => self.can_enchant_player(id, card, controller, *p),
                (Target::Object(h), false) => def.subtypes.iter().any(|s| s == "Equipment") && holds(*h),
            });
            // An Aura that can't enchant it stays where it is (rule 303.4g).
            (def.is_permanent() && (attach.is_some() || !aura)).then(|| Arrival {
                object: id,
                controller,
                by,
                attach,
                ..how.clone()
            })
        };
        let all = ids.into_iter().filter_map(arrival).collect();
        self.enter(Entering {
            all,
            then: Then::Nothing,
        });
    }

    /// Asks what has to be asked, and then puts them onto the battlefield.
    pub(crate) fn enter(&mut self, mut e: Entering) {
        e.all
            .retain(|a| self.objects.contains_key(&a.object) && !self.cant_enter(a.object));
        while let Some(i) = e.all.iter().position(|a| a.asked != Asked::Everything) {
            // Under whose control it enters comes first, also for what has
            // become a copy just now (rules 616.1b, 616.1c).
            if e.all[i].asked != Asked::AsItEnters {
                if let Some((by, who)) = self.enters_under(&e.all[i]) {
                    e.all[i].handed_over.push(by);
                    let (object, p) = (e.all[i].object, e.all[i].controller);
                    self.agenda.push(Task::Enter(e));
                    return self.hand_over(object, p, who, None);
                }
            }
            let a = &e.all[i];
            let tasks = match a.asked {
                Asked::Nothing => {
                    e.all[i].asked = Asked::WhatToCopy;
                    let found = self.what_to_copy(&e.all[i]);
                    found.map_or(vec![], |(passed, task)| {
                        e.all[i].passed = passed;
                        vec![task]
                    })
                }
                // What it copies may be something that can't enter.
                Asked::WhatToCopy if a.copies.is_some() && self.cant_enter_like_that(&e.all[i]) => {
                    let a = &mut e.all[i];
                    a.asked = Asked::Everything;
                    match self.objects[&a.object].zone {
                        Zone::Stack => a.instead = Some(Zone::Graveyard),
                        _ => a.stays = true,
                    }
                    vec![]
                }
                // What makes it a copy came before (rule 616.1c).
                Asked::WhatToCopy if self.exiled_unless_cast(a) => {
                    (e.all[i].instead, e.all[i].asked) = (Some(Zone::Exile), Asked::Everything);
                    vec![]
                }
                Asked::WhatToCopy if self.shuffled_instead(a) => {
                    (e.all[i].instead, e.all[i].asked) = (Some(Zone::Library), Asked::Everything);
                    vec![]
                }
                Asked::WhatToCopy => {
                    let a = &mut e.all[i];
                    a.asked = Asked::AsItEnters;
                    self.as_it_enters(&e.all[i])
                }
                _ => {
                    e.all[i].asked = Asked::Everything;
                    let host = self.what_to_enchant(&e.all[i]);
                    let a = &mut e.all[i];
                    match self.objects[&a.object].zone {
                        Zone::Stack if host == Host::Nowhere => a.instead = Some(Zone::Graveyard),
                        _ => a.stays = host == Host::Nowhere,
                    }
                    match host {
                        Host::Ask(task) => vec![*task],
                        _ => vec![],
                    }
                }
            };
            if !tasks.is_empty() {
                self.agenda.push(Task::Enter(e));
                self.agenda.extend(tasks.into_iter().rev());
                return;
            }
        }
        self.arrive(e);
    }

    /// Those who can get it, and what says so: "enters under the control of an
    /// opponent of your choice".
    fn enters_under(&mut self, a: &Arrival) -> Option<(ObjectId, Vec<PlayerId>)> {
        fn under(a: &Ability) -> Option<&Sel> {
            match a {
                Ability::EntersWith(how) => how.under.as_ref(),
                _ => None,
            }
        }
        let base = self.once_there(a, |a| under(a).is_some());
        let mut all = base.abilities.iter().enumerate();
        all.find_map(|(i, x)| {
            let who = under(x)?;
            let mut ctx = EffectCtx::new(a.object, a.controller);
            ctx.giver = base.giver(i);
            let by = ctx.giver.unwrap_or(a.object);
            let who = self.look().players(who, &ctx);
            (!who.is_empty() && !a.handed_over.contains(&by)).then_some((by, who))
        })
    }

    /// The player who would get it says who gets it.
    pub(crate) fn hand_over(&mut self, id: ObjectId, p: PlayerId, who: Vec<PlayerId>, answer: Option<Choice>) {
        let chosen = match (&who[..], answer) {
            (_, Some(Choice::Player(to))) => Some(to),
            ([only], _) => Some(*only),
            _ => None,
        };
        match (chosen, self.arrival(id)) {
            (Some(to), Some(a)) => a.controller = to,
            (Some(_), None) => {}
            (None, _) => {
                let kind = DecisionKind::Choose {
                    source: id,
                    topic: Topic::Player,
                    flips: vec![],
                };
                let options = who.iter().copied().map(Choice::Player).collect();
                self.ask(p, kind, options, Task::HandOver(id, p, who));
            }
        }
    }

    /// "If a creature would enter and it wasn't cast, exile it instead."
    fn exiled_unless_cast(&self, a: &Arrival) -> bool {
        let o = &self.objects[&a.object];
        let cast = o.zone == Zone::Stack && !o.token && o.cast.from.is_some();
        !cast && self.is_unwelcome(a.object, a.controller, &self.entering_base(a))
    }

    /// "If a creature would enter from exile, its owner shuffles it into their
    /// library instead."
    fn shuffled_instead(&self, a: &Arrival) -> bool {
        let o = &self.objects[&a.object];
        let from = match o.zone {
            Zone::Stack => o.cast.from,
            zone => Some(zone),
        };
        let chars = self.entering_base(a);
        let look = self.look_as(a.controller, a.object, &chars);
        let mut rules = self.look().rules_of(a.controller);
        rules.any(|r| match &r.rule {
            PlayerRule::ShuffledInsteadOfEntering { what, from: zones } => {
                from.is_some_and(|z| zones.contains(&z)) && look.matches(a.object, what, r.pov())
            }
            _ => false,
        })
    }

    /// Whether a rule for this player exiles this instead of letting it enter.
    pub(crate) fn is_unwelcome(&self, id: ObjectId, p: PlayerId, chars: &Characteristics) -> bool {
        let look = self.look_as(p, id, chars);
        let mut rules = self.look().rules_of(p);
        rules.any(|r| matches!(&r.rule, PlayerRule::ExiledUnlessCast(f) if look.matches(id, f, r.pov())))
    }

    /// "Creature cards in graveyards and libraries can't enter the battlefield."
    pub(crate) fn cant_enter(&self, id: ObjectId) -> bool {
        let o = &self.objects[&id];
        self.barred(id, &self.look(), |from| from.is_none_or(|f| f.contains(&o.zone)))
    }

    /// The same for one that enters face down. A card that is manifested or
    /// cloaked is a 2/2 creature card before it enters (rules 701.40a, 701.58a).
    /// "Lands can't enter" is about what it will be on the battlefield.
    pub(crate) fn cant_enter_face_down(&self, id: ObjectId, how: FaceDown, looks: Option<&Copied>) -> bool {
        let o = &self.objects[&id];
        let there = |f: Option<&Vec<Zone>>| f.is_some_and(|f| f.contains(&o.zone));
        let down = self.look_as(o.owner, id, self.face_down_base(how, looks));
        let by_card = match how {
            FaceDown::Manifest | FaceDown::Cloak => self.barred(id, &down, there),
            _ => self.barred(id, &self.look(), there),
        };
        by_card || self.barred(id, &down, |from| from.is_none())
    }

    fn barred(&self, id: ObjectId, look: &Look, there: impl Fn(Option<&Vec<Zone>>) -> bool) -> bool {
        self.any_rule(self.objects[&id].owner, |r| match &r.rule {
            PlayerRule::CantEnter { what, from } => there(from.as_ref()) && look.matches(id, what, r.pov()),
            _ => false,
        })
    }

    /// What a card is that enters face down.
    pub(crate) fn face_down_base<'a>(&'a self, how: FaceDown, looks: Option<&'a Copied>) -> &'a Characteristics {
        looks.map_or(self.db.base(how.card()), |l| l.base(&self.db))
    }

    /// The same for what it will be as a copy.
    fn cant_enter_like_that(&self, a: &Arrival) -> bool {
        let (o, chars) = (&self.objects[&a.object], self.entering_base(a));
        let look = self.look_as(a.controller, a.object, &chars);
        self.barred(a.object, &look, |from| from.is_none_or(|f| f.contains(&o.zone)))
    }

    /// The copiable values it will have.
    fn entering_base(&self, a: &Arrival) -> Arc<Characteristics> {
        let o = &self.objects[&a.object];
        match &a.copies {
            Some(c) => c.base(&self.db).clone(),
            None if o.zone == Zone::Stack || o.token => self.db.base_of(o).clone(),
            None => self.db.base(o.card.on_side(a.side)).clone(),
        }
    }

    /// What it would be on the battlefield. Only abilities that it has there
    /// ask something (rule 614.12).
    fn once_there(&mut self, a: &Arrival, asks: fn(&Ability) -> bool) -> Arc<Characteristics> {
        let mut base = self.entering_base(a);
        let loses = |(gives, _): &(Vec<Modification>, Duration)| gives.contains(&Modification::LoseAllAbilities);
        if a.gives.iter().any(loses) {
            Arc::make_mut(&mut base).abilities.clear();
            return base;
        }
        let given = |m: &Modification| granted(m).iter().any(|a| asks(a));
        if !base.abilities.iter().any(|a| asks(a) || takes_a_text(a)) && !self.all_gives().any(given) {
            return base;
        }
        self.surely_there(a, base)
    }

    /// The same with everything that other effects make of it.
    fn surely_there(&mut self, a: &Arrival, base: Arc<Characteristics>) -> Arc<Characteristics> {
        let now = self.objects[&a.object].clone();
        let o = self.objects.get_mut(&a.object).unwrap();
        if now.zone != Zone::Stack && !now.token {
            o.side = a.side;
        }
        o.zone = Zone::Battlefield;
        o.controller = a.controller;
        o.copies = a.copies.clone().or(o.copies.take());
        self.battlefield.push(a.object);
        let there = self.as_it_arrives(a.object).remove(&a.object);
        self.battlefield.pop();
        self.objects.insert(a.object, now);
        there.unwrap_or(base)
    }

    /// Whether this would be true for an object on its way if it entered as such a copy
    /// (rule 707.9f).
    pub(crate) fn would_be(&mut self, object: ObjectId, copies: Arc<Copied>, f: &Filter, you: PlayerId) -> bool {
        let Some(mut a) = self.arrival(object).cloned() else {
            return false;
        };
        a.copies = Some(copies);
        let base = self.entering_base(&a);
        let there = self.surely_there(&a, base);
        let it = Found {
            id: object,
            c: &there,
            o: &self.objects[&object],
            here: false,
        };
        self.look().fits(it, f, Pov::new(you, object))
    }

    /// The next question about what to copy, and how many abilities that
    /// answers.
    fn what_to_copy(&mut self, a: &Arrival) -> Option<(usize, Task)> {
        let base = self.once_there(a, asks_something);
        let look = self.look();
        let object = a.object;
        let who = |i: usize| EffectCtx {
            giver: base.given_by(i, &self.floating),
            ..EffectCtx::new(object, a.controller)
        };
        let all = base.abilities.iter().enumerate().filter_map(|(i, x)| match &**x {
            Ability::EntersAsCopy(c) => Some((i, x, c)),
            _ => None,
        });
        let holds = |i: usize, c: &CopyWhat| c.condition.as_ref().is_none_or(|c| look.condition(c, &who(i)));
        let mut all = all.enumerate().skip(a.passed);
        let (at, (index, ability, copy)) = all.find(|(_, (i, _, c))| holds(*i, c))?;
        let who = who(index);
        let pov = who.pov();
        let there = self.objects.values().filter(|o| o.zone == copy.from);
        let new = there.map(|o| o.id).filter(|id| !a.copied.contains(id));
        let from = new.filter(|id| look.matches(*id, &copy.of, pov));
        let ctx = EffectCtx {
            x: self.objects[&object].cast.x,
            ability: Some(ability.clone()),
            ..EffectCtx::new(object, a.controller)
        };
        let then = PickThen::EnterAsCopy {
            object,
            except: self.settled(copy.except.clone(), &ctx),
            unless: copy.unless.clone(),
            with: copy.with.clone(),
            until: copy.until.clone(),
            if_it: copy.if_it.clone(),
            when_you_do: copy.when_you_do.clone().map(Box::new),
        };
        let kind = DecisionKind::ChooseCopy { object };
        let mut from: Vec<ObjectId> = from.collect();
        // "As copies of the chosen creature": if that is gone, as it last was.
        if let (true, true, Filter::Is(s)) = (from.is_empty(), copy.always, &copy.of) {
            let known = |id: &ObjectId| !a.copied.contains(id) && look.object(*id).is_some();
            from = look.simple_objects(s, pov).into_iter().filter(known).collect();
        }
        let least = u32::from(copy.always && !from.is_empty());
        let task = Task::Pick(Pick::new(a.controller, kind, from, least, 1, then));
        Some((at + 1, task))
    }

    fn as_it_enters(&mut self, a: &Arrival) -> Vec<Task> {
        let base = self.once_there(a, asks_something);
        let o = &self.objects[&a.object];
        let tasks = base.abilities.iter().filter_map(|x| match &**x {
            Ability::AsEnters(effects) => Some(Task::Effects {
                ctx: EffectCtx {
                    x: o.cast.x,
                    cast: o.cast.clone(),
                    paid: o.cast.with.clone(),
                    ability: Some(x.clone()),
                    // For a Saga with read ahead (rule 715.3b).
                    amount: base.last_chapter().unwrap_or(0) as i32,
                    ..EffectCtx::new(a.object, a.controller)
                },
                queue: effects.clone().into(),
            }),
            _ => None,
        });
        tasks.collect()
    }

    /// The controller chooses what an Aura enchants that was not cast. Without
    /// a legal choice it stays where it is (rules 303.4f, 303.4g).
    fn what_to_enchant(&self, a: &Arrival) -> Host {
        let card = match &a.copies {
            Some(c) => c.card,
            None => {
                let o = &self.objects[&a.object];
                match o.zone == Zone::Stack || o.token {
                    true => o.face(),
                    false => o.card.on_side(a.side),
                }
            }
        };
        // "It's an Aura enchantment with enchant creature."
        let as_aura = |m: &Modification| match m {
            Modification::Enchants(f) => Some(f.clone()),
            _ => None,
        };
        let given = a.gives.iter().flat_map(|(gives, _)| gives).find_map(as_aura);
        // "Return it as a non-Aura enchantment."
        let no_aura = |m: &Modification| matches!(m, Modification::SetSubtypes(v) if !v.iter().any(|w| w == "Aura"));
        let not_now = a.gives.iter().flat_map(|(gives, _)| gives).any(no_aura);
        let aura = given.is_some() || self.db.card(card).is_aura() && !not_now;
        if a.attach.is_some() || a.instead.is_some() || !aura {
            return Host::Clear;
        }
        if self.db.card(card).enchant_player.is_some() {
            let mut players = self.apnap();
            players.retain(|p| self.can_enchant_player(a.object, card, a.controller, *p));
            let options: Vec<Choice> = players.into_iter().map(Choice::Player).collect();
            let aura = a.object;
            return match options.is_empty() {
                true => Host::Nowhere,
                false => Host::Ask(Box::new(Task::EnchantPlayer { aura, options })),
            };
        }
        let on = |t: &ObjectId| match &given {
            Some(f) => self.fits_on(a.object, f, a.controller, *t),
            None => self.can_enchant_as(a.object, card, a.controller, *t),
        };
        let cards = self.players.iter().flat_map(|p| &p.graveyard);
        let mut from: Vec<ObjectId> = self.battlefield.iter().chain(cards).copied().filter(on).collect();
        from.retain(|id| a.hosts.is_empty() || a.hosts.contains(id));
        if from.is_empty() {
            return Host::Nowhere;
        }
        let then = PickThen::AttachTo { aura: a.object };
        let kind = DecisionKind::AttachTo { aura: a.object };
        Host::Ask(Box::new(Task::Pick(Pick::new(a.controller, kind, from, 1, 1, then))))
    }

    pub(crate) fn enchant_player(&mut self, aura: ObjectId, options: Vec<Choice>, answer: Option<Choice>) {
        let Some(a) = self.arrival(aura) else { return };
        let only = || (options.len() == 1).then(|| options[0].clone());
        match answer.or_else(only) {
            Some(Choice::Player(p)) => a.attach = Some(Target::Player(p)),
            _ => {
                let player = a.controller;
                let kind = DecisionKind::AttachTo { aura };
                self.ask(player, kind, options.clone(), Task::EnchantPlayer { aura, options });
            }
        }
    }

    /// Whether it would enter with its back face up because it is a copy of something with
    /// daybound at night, but has an instant or sorcery there (rules 701.27j, 712.11b).
    fn has_no_back(&mut self, a: &Arrival) -> bool {
        let Some(copies) = a.copies.as_ref().filter(|_| self.time == Some(DayTime::Night)) else {
            return false;
        };
        let base = copies.base(&self.db).clone();
        let o = &self.objects[&a.object];
        let back = self.db.card(o.card.on_side(a.side).on_side(1));
        if !base.has(&Keyword::Daybound) || !self.double_faced(o) || back.is_permanent() {
            return false;
        }
        self.surely_there(a, base).has(&Keyword::Daybound)
    }

    fn arrive(&mut self, mut e: Entering) {
        for a in &mut e.all {
            if a.instead.is_none() && self.has_no_back(a) {
                match self.objects[&a.object].zone {
                    Zone::Stack => a.instead = Some(Zone::Graveyard),
                    _ => a.stays = true,
                }
            }
        }
        let (stay, all): (Vec<_>, Vec<_>) =
            (e.all.into_iter()).partition(|a| a.stays || a.instead.is_some() && self.is_new_token(a.object));
        for a in stay {
            if self.is_new_token(a.object) {
                self.objects.remove(&a.object);
            }
        }
        let from = all.first().map_or(Zone::Command, |a| self.objects[&a.object].zone);
        let after = self.and_after(&all);
        let new = match all.first() {
            Some(a) if self.is_new_token(a.object) => self.tokens_arrive(&all),
            _ => {
                let items: Vec<_> = all.iter().map(|a| self.off_stack(a.object)).collect();
                let moves = all.iter().map(|a| match a.instead {
                    Some(zone) => Move::new(a.object, zone),
                    None => Move {
                        controller: Some(a.controller),
                        tapped: a.tapped,
                        side: a.side,
                        attach: a.attach,
                        copies: a.copies.clone(),
                        chosen: a.chosen.clone(),
                        counters: a.counters.clone(),
                        with: a.with.clone(),
                        until: a.until.clone(),
                        melds: a.melds,
                        gives: a.gives.clone(),
                        attacks: a.attacks.clone(),
                        ..Move::new(a.object, Zone::Battlefield)
                    },
                });
                let new = self.move_objects(moves.collect());
                let back = all.iter().zip(&new).filter(|(a, _)| a.instead == Some(Zone::Library));
                let mut owners: Vec<PlayerId> = back
                    .filter_map(|(_, id)| Some(self.objects.get(id.as_ref()?)?.owner))
                    .collect();
                owners.sort_by_key(|p| p.0);
                owners.dedup();
                owners.into_iter().for_each(|p| self.shuffle(p));
                for (item, new) in items.iter().zip(&new) {
                    if item.is_some() {
                        self.after_entering(*new);
                    }
                }
                new
            }
        };
        let mut attacking = vec![];
        for (a, id) in all.iter().zip(&new) {
            let Some(id) = id.filter(|_| a.instead.is_none()) else {
                continue;
            };
            for x in &a.paid {
                let now = self.lki.get(x).and_then(|l| l.became).unwrap_or(*x);
                let crafted = self.objects.get_mut(&now).filter(|o| o.zone == Zone::Exile);
                crafted.into_iter().for_each(|o| o.exiled_by = Some(id));
            }
            if a.attacks.len() > 1 {
                attacking.push(Task::JoinAttack(id, a.attacks.clone(), self.active));
            }
        }
        if e.then != Then::Quietly {
            self.set_last(new.iter().flatten().map(|id| Target::Object(*id)).collect());
        }
        self.agenda.extend(attacking.into_iter().rev());
        for (at, mut ctx, queue) in after {
            ctx.that = new.get(at).copied().flatten();
            if ctx.that.is_some() {
                self.agenda.push(Task::Effects { ctx, queue });
            }
        }
        if let Then::LandPlayed(player) = e.then {
            let there = new.into_iter().flatten();
            there.for_each(|land| self.emit(Event::LandPlayed { player, land, from }));
        }
    }

    /// What happens right after some of these have entered, see
    /// [`Ability::AfterEntering`]: for which of them, and what.
    fn and_after(&self, all: &[Arrival]) -> Vec<(usize, EffectCtx, std::collections::VecDeque<Effect>)> {
        let mut out = vec![];
        for (src, c) in self.acting() {
            for a in &c.abilities {
                let Ability::AfterEntering {
                    what,
                    by,
                    condition,
                    effects,
                } = &**a
                else {
                    continue;
                };
                let ctx = EffectCtx {
                    ability: Some(a.clone()),
                    ..EffectCtx::new(src, c.controller)
                };
                for (i, x) in all.iter().enumerate() {
                    let who = x.by.unwrap_or(x.controller);
                    if x.instead.is_some() || self.is_new_token(x.object) || !by.is(who, c.controller) {
                        continue;
                    }
                    let ctx = EffectCtx {
                        that_player: Some(who),
                        ..ctx.clone()
                    };
                    let base = self.entering_base(x);
                    let fits = self
                        .look_as(x.controller, x.object, &base)
                        .matches(x.object, what, ctx.pov());
                    if fits && condition.as_ref().is_none_or(|c| self.look().condition(c, &ctx)) {
                        out.push((i, ctx, effects.clone().into()));
                    }
                }
            }
        }
        out
    }

    /// What the spell does that this permanent was, see [`Way::then`].
    fn after_entering(&mut self, new: Option<ObjectId>) {
        let Some(o) = new.and_then(|id| self.objects.get_mut(&id)) else {
            return;
        };
        let queue: std::collections::VecDeque<Effect> = std::mem::take(&mut o.cast.then).into();
        if !queue.is_empty() {
            let ctx = EffectCtx {
                x: o.cast.x,
                cast: o.cast.clone(),
                paid: o.cast.with.clone(),
                ..EffectCtx::new(o.id, o.controller)
            };
            self.agenda.push(Task::Effects { ctx, queue });
        }
    }

    // ---- Tokens ----

    fn is_new_token(&self, id: ObjectId) -> bool {
        let o = &self.objects[&id];
        o.token && o.zone == Zone::Command
    }

    /// What this effect creates, or nothing if it is another kind of effect.
    pub(crate) fn token_order(&self, e: &Effect, ctx: &EffectCtx) -> Option<Vec<TokenOrder>> {
        let look = self.look();
        let num = |v: &Value| look.value(v, ctx).max(0) as u32;
        let mut hosts = vec![None];
        let (each, n, who, tapped, counters, attacking) = match e {
            Effect::CreateTogether(all) => {
                let orders = all.iter().filter_map(|e| self.token_order(e, ctx));
                return Some(orders.flatten().collect());
            }
            Effect::CreateToken {
                token,
                count,
                who,
                tapped,
                attacking,
                counters,
                except,
                attached,
            } => {
                let mut except = self.settled(except.clone(), ctx);
                let card = self.db.find(token);
                // It is named after its types unless it has another name (rule 111.4).
                let unnamed = card.is_some_and(|c| self.db.card(c).name == self.db.card(c).subtypes.join(" "));
                let types = except.iter().find_map(|m| match m {
                    Modification::SetCreatureTypes(v) => Some(v.join(" ")),
                    _ => None,
                });
                except.extend(types.filter(|_| unnamed).map(Modification::SetName));
                if let (Some(to), Some(card)) = (attached, card) {
                    let to = look.objects(to, ctx).into_iter().map(Some);
                    hosts = to.collect();
                    if hosts.is_empty() && self.db.card(card).enchant.is_none() {
                        hosts = vec![None];
                    }
                }
                let card = card.map(|card| Arc::new(Copied::new(card, except)));
                let counters = counters.iter().map(|(k, v)| (k.clone(), num(v))).collect();
                (card.into_iter().collect(), count, who, *tapped, counters, attacking)
            }
            Effect::CreateCopy {
                of,
                counters,
                count,
                who,
                tapped,
                attacking,
                except,
                attached,
            } => {
                let except = self.settled(except.clone(), ctx);
                let of = look.objects(of, ctx).into_iter();
                let each: Vec<_> = of.filter_map(|id| self.copy_of(id, except.clone(), true)).collect();
                if let Some(to) = attached {
                    hosts = look.objects(to, ctx).into_iter().map(Some).collect();
                }
                let counters = counters.iter().map(|(k, v)| (k.clone(), num(v)));
                let counters: Vec<(String, u32)> = counters.collect();
                (each, count, who, *tapped, counters, attacking)
            }
            _ => return None,
        };
        let attacks = self.what_it_attacks(attacking, ctx);
        let who = look.players(who, ctx);
        let one = |player: PlayerId, copied: &Arc<Copied>, attach: Option<ObjectId>| TokenOrder {
            player,
            copied: copied.clone(),
            n: look.value(n, &ctx.whose(Target::Player(player))).max(0) as u32,
            tapped,
            counters: counters.clone(),
            attacks: attacks.clone(),
            attach,
            group: 0,
        };
        let mut all = vec![];
        for p in who {
            for c in &each {
                all.extend(hosts.iter().map(|h| one(p, c, *h)));
                // Only an Aura needs something to be attached to.
                if hosts.is_empty() && self.db.card(c.card).enchant.is_none() {
                    all.push(one(p, c, None));
                }
            }
        }
        Some(all)
    }

    /// All of these are created at the same time. With `then`, these effects
    /// happen for the tokens of each group afterwards.
    pub(crate) fn create_tokens(&mut self, groups: Vec<(Vec<TokenOrder>, EffectCtx)>, then: Vec<Effect>) {
        let mut all = vec![];
        let mut made: Vec<Vec<Target>> = vec![vec![]; groups.len()];
        let (orders, each): (Vec<_>, Vec<_>) = groups.into_iter().unzip();
        let of_group = |(group, orders): (usize, Vec<TokenOrder>)| {
            let own = move |o: TokenOrder| TokenOrder { group, ..o };
            orders.into_iter().map(own)
        };
        let orders = orders.into_iter().enumerate().flat_map(of_group).collect();
        for o in self.changed_tokens(orders) {
            for _ in 0..o.n.min(MOST_TOKENS) {
                let id = self.new_token(&o);
                let by = each[o.group].source;
                self.objects.get_mut(&id).unwrap().created_by = Some(by);
                let (card, aura) = (o.copied.card, self.db.card(o.copied.card).enchant.is_some());
                let fits = |h: &ObjectId| match aura {
                    true => self.can_enchant_as(id, card, o.player, *h),
                    false => self.cache.get(h).is_some_and(|c| c.is_creature()) && !self.protected(*h, id),
                };
                let attach = o.attach.filter(fits);
                if aura && o.attach.is_some() && attach.is_none() {
                    self.objects.remove(&id);
                    continue;
                }
                made[o.group].push(Target::Object(id));
                all.push(Arrival {
                    attach: attach.map(Target::Object),
                    tapped: o.tapped,
                    counters: o.counters.clone(),
                    attacks: o.attacks.clone(),
                    ..Arrival::new(id, o.player)
                });
            }
        }
        if then.is_empty() {
            let then = Then::Nothing;
            return self.enter(Entering { all, then });
        }
        self.set_last(made.concat());
        for (last, ctx) in made.into_iter().zip(each).rev() {
            let ctx = EffectCtx { last, ..ctx };
            let queue = then.clone().into();
            self.agenda.push(Task::Effects { ctx, queue });
        }
        let then = Then::Quietly;
        self.enter(Entering { all, then });
    }

    fn new_token(&mut self, o: &TokenOrder) -> ObjectId {
        let special = !o.copied.except.is_empty() || o.copied.one_face;
        let id = self.new_object(o.copied.card, o.player, Zone::Command);
        let new = self.objects.get_mut(&id).unwrap();
        new.token = true;
        new.copies = special.then(|| o.copied.clone());
        id
    }

    /// Asks who may create other tokens instead, before the first are there.
    pub(crate) fn before_tokens(&self, e: &Effect, ctx: &EffectCtx) -> Option<Task> {
        let tokens = |e: &Effect| {
            matches!(
                e,
                Effect::CreateToken { .. } | Effect::CreateCopy { .. } | Effect::CreateTogether(_)
            )
        };
        let (each, all) = match e {
            Effect::ForEach {
                of,
                effects,
                as_them,
                in_chosen_order: false,
                in_your_order: false,
                ..
            } if effects.first().is_some_and(tokens) => {
                let about = |t| match t {
                    Target::Object(id) => EffectCtx {
                        that: Some(id),
                        ..ctx.clone()
                    },
                    Target::Player(p) => EffectCtx {
                        that_player: Some(p),
                        controller: if *as_them { p } else { ctx.controller },
                        ..ctx.clone()
                    },
                };
                (
                    &effects[0],
                    self.look().select(of, ctx).into_iter().map(about).collect(),
                )
            }
            e if tokens(e) => (e, vec![ctx.clone()]),
            _ => return None,
        };
        let asks: Vec<(ObjectId, PlayerId, TokenChange)> = self.optional_tokens();
        if asks.is_empty() {
            return None;
        }
        let orders: Vec<TokenOrder> = all
            .iter()
            .filter_map(|ctx| self.token_order(each, ctx))
            .flatten()
            .collect();
        asks.into_iter().find_map(|(source, you, t)| {
            let known = self.tokens_chosen.iter().any(|(id, _)| *id == source);
            let by = orders.iter().find(|o| !known && o.n > 0 && t.who.is(o.player, you))?;
            let options = match t.may_be? {
                OtherTokens::OneOf(names) => names.into_iter().map(|n| Choice::Word(n.0)).collect(),
                OtherTokens::CopiesOf(s) => {
                    let all = self.on_battlefield(&s, &EffectCtx::new(source, you));
                    Vec::from_iter(all.into_iter().map(Choice::Object))
                }
            };
            let player = by.player;
            (!options.is_empty()).then_some(Task::OtherTokens {
                player,
                source,
                options,
            })
        })
    }

    fn optional_tokens(&self) -> Vec<(ObjectId, PlayerId, TokenChange)> {
        let mut all = vec![];
        for (id, c) in self.acting() {
            for a in &c.abilities {
                let Ability::ChangeTokens(t) = &**a else { continue };
                let holds = |c: &Condition| self.look().condition(c, &EffectCtx::new(id, self.actor(id).controller));
                if t.may_be.is_some() && t.condition.as_ref().is_none_or(holds) {
                    all.push((id, c.controller, t.clone()));
                }
            }
        }
        all
    }

    pub(crate) fn choose_tokens(
        &mut self,
        player: PlayerId,
        source: ObjectId,
        options: Vec<Choice>,
        answer: Option<Choice>,
    ) {
        if let Some(choice) = answer {
            return self.tokens_chosen.push((source, choice));
        }
        let kind = match options[0] {
            Choice::Object(_) => DecisionKind::ChooseCopy { object: source },
            _ => DecisionKind::Choose {
                source,
                topic: Topic::Word,
                flips: vec![],
            },
        };
        let all = options.iter().cloned().chain([Choice::Done]).collect();
        let task = Task::OtherTokens {
            player,
            source,
            options,
        };
        self.ask(player, kind, all, task)
    }

    /// Replacement effects for the tokens that are created together. Each one
    /// has its chance once. Whose tokens they are comes first (rule 616.1b), the
    /// rest in the order that gives the most tokens: more of them, then other
    /// ones instead, and twice as many at the end.
    fn changed_tokens(&mut self, mut orders: Vec<TokenOrder>) -> Vec<TokenOrder> {
        orders.retain(|o| o.n > 0);
        let mut open: Vec<(ObjectId, PlayerId, TokenChange)> = vec![];
        for (id, c) in self.acting() {
            for a in &c.abilities {
                let Ability::ChangeTokens(t) = &**a else { continue };
                let ctx = EffectCtx::new(id, c.controller);
                if t.condition.as_ref().is_none_or(|c| self.look().condition(c, &ctx)) {
                    open.push((id, c.controller, t.clone()));
                }
            }
        }
        open.sort_by_key(|(_, _, t)| (!t.yours, t.times > 1, !t.into.is_empty(), t.may_be.is_some()));
        while !orders.is_empty() {
            // For each of them, the tokens that it is about.
            let looks: Vec<ObjectId> = orders.iter().map(|o| self.new_token(o)).collect();
            let fits = |(id, you, t): &(ObjectId, PlayerId, TokenChange)| -> Vec<usize> {
                let look = self.look();
                let is = |i: &usize| {
                    t.who.is(orders[*i].player, *you) && look.matches(looks[*i], &t.what, Pov::new(*you, *id))
                };
                (0..orders.len()).filter(is).collect()
            };
            let next = open.iter().map(fits).position(|f| !f.is_empty());
            let found = next.map(|at| fits(&open[at]));
            for id in looks {
                self.objects.remove(&id);
            }
            let (Some(at), Some(which)) = (next, found) else { break };
            let (source, you, t) = open.remove(at);
            if t.yours {
                which.iter().for_each(|i| orders[*i].player = you);
            }
            if t.may_be.is_some() {
                let of = self.tokens_chosen.iter().find(|(id, _)| *id == source);
                let Some((_, choice)) = of.cloned() else { continue };
                for i in which {
                    let new = match &choice {
                        Choice::Object(id) => self.copy_of(*id, vec![], true).map(|copied| TokenOrder {
                            copied,
                            ..orders[i].clone()
                        }),
                        Choice::Word(name) => self.other_token(&orders[i], &TokenName(name.clone()), &t, orders[i].n),
                        _ => None,
                    };
                    if let Some(new) = new {
                        orders[i] = new;
                    }
                }
                continue;
            }
            for (nth, i) in which.iter().enumerate() {
                let o = &mut orders[*i];
                o.n = o.n.saturating_mul(t.times);
                // "Those tokens plus one more" is one more for all of them.
                let first = which[..nth].iter().all(|j| orders[*j].player != orders[*i].player);
                if first {
                    orders[*i].n += t.plus;
                }
                let o = orders[*i].clone();
                if first || t.as_many {
                    for token in &t.also {
                        let n = if t.as_many { o.n } else { 1 };
                        orders.extend(self.other_token(&o, token, &t, n));
                    }
                }
                if !t.into.is_empty() {
                    let new = t.into.iter().filter_map(|token| self.other_token(&o, token, &t, o.n));
                    let new: Vec<_> = new.collect();
                    orders.extend(new);
                    orders[*i].n = 0;
                }
            }
            orders.retain(|o| o.n > 0);
        }
        orders
    }

    /// The same order for tokens of another kind.
    fn other_token(&self, o: &TokenOrder, token: &TokenName, by: &TokenChange, n: u32) -> Option<TokenOrder> {
        let card = self.db.find(&token.0)?;
        Some(TokenOrder {
            copied: Arc::new(Copied::new(card, by.except.clone())),
            n,
            ..o.clone()
        })
    }

    fn tokens_arrive(&mut self, all: &[Arrival]) -> Vec<Option<ObjectId>> {
        let mut made: Vec<ObjectId> = vec![];
        for a in all {
            let o = self.objects.get_mut(&a.object).unwrap();
            o.zone = Zone::Battlefield;
            o.controller = a.controller;
            o.tapped = a.tapped;
            (o.attached_to, o.on_player) = apart(a.attach);
            o.chosen = a.chosen.clone();
            if a.copies.is_some() {
                o.copies = a.copies.clone();
            }
            self.battlefield.push(a.object);
            self.enters_with(a.object, &made, &a.counters, a.with.as_ref());
            made.push(a.object);
            self.note_doors(a.object);
        }
        self.dirty = true;
        self.refresh();
        for id in &made {
            if self.objects[id].attached_to.is_some() {
                self.fit(*id);
            }
        }
        self.refresh();
        for a in all.iter().filter(|a| !a.attacks.is_empty()) {
            self.enter_attacking(a.object, &a.attacks);
        }
        self.refresh();
        self.bless();
        let now = self.cache.clone();
        self.begin_batch();
        let mut arrived = vec![];
        for id in &made {
            let o = &self.objects[id];
            let (card, owner) = (o.face(), o.owner);
            let created = Event::TokenCreated {
                token: *id,
                card,
                controller: owner,
            };
            self.collect_triggers(&created, &now, false);
            self.events.push(created);
            let entered = Event::Moved {
                old: *id,
                new: Some(*id),
                card: Some(card),
                owner,
                from: Zone::Command,
                to: Zone::Battlefield,
                part: false,
            };
            self.collect_triggers(&entered, &now, false);
            self.collect_entered_counters(*id, &now);
            self.collect_entered_attached(*id, &now);
            arrived.push(entered);
        }
        // "The next time one or more creatures enter" is over once all are there.
        if self.waits_for_events() {
            arrived.iter().for_each(|ev| self.end_with(ev, None));
        }
        made.into_iter().map(Some).collect()
    }
}

/// Whether an ability asks its controller something as the permanent enters.
fn asks_something(a: &Ability) -> bool {
    matches!(a, Ability::AsEnters(_) | Ability::EntersAsCopy(_))
}

/// The permanent or the player that something is attached to.
pub(crate) fn apart(host: Option<Target>) -> (Option<ObjectId>, Option<PlayerId>) {
    (host.and_then(Target::object), host.and_then(Target::player))
}

#[derive(PartialEq)]
enum Host {
    /// Not an Aura, or it is settled.
    Clear,
    Nowhere,
    Ask(Box<Task>),
}

/// Whether it has the full text of another card, which may say how it enters.
pub(crate) fn takes_a_text(a: &Ability) -> bool {
    let takes = |m: &Modification| matches!(m, Modification::FullTextOf(_));
    matches!(a, Ability::Static(s) if s.gives.iter().any(takes))
}
