//! Combat: attackers, blockers and combat damage (rules 508 to 510).

use crate::card::*;
use crate::chars::Pov;
use crate::damage::DamageSpec;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::requirements::{Ready, Wall};
use crate::tolls::Due;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attacker {
    pub id: ObjectId,
    pub defender: Target,
    /// The defending player, also after an attacked planeswalker left (rule 506.4c).
    pub defending: PlayerId,
    /// Who controlled what it attacks, if that is not a player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whose: Option<PlayerId>,
    pub blockers: Vec<ObjectId>,
    /// Stays true even if every blocker leaves (rule 509.1h).
    pub blocked: bool,
    /// Whether something required it to attack as it was declared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) had_to: bool,
    /// Everything that has blocked it, also what does not any more.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) blocked_by: Vec<ObjectId>,
    /// Attackers with the same number are a band (rule 702.22c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub attackers: Vec<Attacker>,
    /// Whether anything attacked, even if it is gone now (rule 508.8).
    pub attacked: bool,
    /// Who had first or double strike when the first damage step began.
    pub(crate) struck_first: Vec<ObjectId>,
    /// Players that creatures were declared to attack.
    #[serde(default)]
    pub(crate) attacked_players: Vec<PlayerId>,
    /// The total power of the declared attackers.
    #[serde(default)]
    pub(crate) attack_power: i32,
    /// From here on, attackers are blocked or unblocked creatures.
    #[serde(default)]
    pub(crate) blocks_declared: bool,
    /// What creatures attacked that are not attacking any more, and who was
    /// the defending player.
    #[serde(default)]
    pub(crate) former: Vec<(ObjectId, Target, PlayerId)>,
    /// The attacks of everything that left the battlefield, and those it was
    /// blocking, as they were just before that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) gone: Vec<Attacker>,
}

/// Damage being assigned; it is all dealt together at the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DamageTask {
    /// Attackers that have not been handled.
    attackers: Vec<ObjectId>,
    /// The split of the current attacker: blockers left, damage left, and
    /// whether each blocker must get lethal damage because of trample.
    split: Option<Split>,
    /// Blockers with several attackers, which divide their damage: the
    /// attackers and the damage that is left.
    blockers: Vec<(ObjectId, Vec<ObjectId>, u32)>,
    assigned: Vec<DamageSpec>,
    /// Those that can trample over the planeswalker they attack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    over_walkers: Vec<ObjectId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Split {
    /// `None` means the amount that tramples over has not been chosen yet.
    over: Option<u32>,
    blockers: Vec<ObjectId>,
    remaining: u32,
    /// Whether its controller was asked to treat it as not blocked.
    #[serde(default)]
    asked: bool,
}

impl Game {
    /// Before something leaves the battlefield: how it was fighting.
    pub(crate) fn remember_fight(&mut self, id: ObjectId) {
        if let Some(c) = &mut self.combat {
            let last = c.attackers.iter().filter(|a| a.id == id || a.blockers.contains(&id));
            c.gone.extend(last.cloned());
        }
    }

    /// Rule 506.4.
    pub(crate) fn remove_from_combat(&mut self, id: ObjectId) {
        self.stop_fighting(id);
        self.stop_being_attacked(id);
    }

    /// Whatever attacks this goes on attacking, but not this any more, even if
    /// it is back in the same combat (rule 506.4c).
    pub(crate) fn stop_being_attacked(&mut self, id: ObjectId) {
        let attackers = self.combat.iter_mut().flat_map(|c| &mut c.attackers);
        for a in attackers.filter(|a| a.defender == Target::Object(id)) {
            a.whose = None;
        }
    }

    pub(crate) fn stop_fighting(&mut self, id: ObjectId) {
        if let Some(c) = &mut self.combat {
            let fighters = |c: &Combat| c.attackers.iter().map(|a| 1 + a.blockers.len()).sum::<usize>();
            let before = fighters(c);
            let gone = c
                .attackers
                .iter()
                .filter(|a| a.id == id)
                .map(|a| (id, a.defender, a.defending));
            c.former.extend(gone);
            c.attackers.retain(|a| a.id != id);
            for a in &mut c.attackers {
                a.blockers.retain(|b| *b != id);
            }
            // Some things are only true of attacking or blocking creatures.
            self.dirty |= fighters(c) != before;
        }
    }

    /// See [`Effect::StopBlocking`].
    pub(crate) fn stop_blocking(&mut self, id: ObjectId) {
        if let Some(c) = &mut self.combat {
            for a in c.attackers.iter_mut().filter(|a| a.blocked_by == [id]) {
                a.blocked = false;
                a.blocked_by.clear();
            }
        }
        self.stop_fighting(id);
        self.dirty = true;
    }

    fn taps_to_attack(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        !c.has(&Keyword::Vigilance) && !c.restricted(Restriction::AttacksUntapped)
    }

    /// See [`Effect::SwapBlocks`].
    pub(crate) fn swap_blocks(&mut self, a: ObjectId, b: ObjectId) {
        let all = self.combat.iter().flat_map(|c| &c.attackers);
        let blockers = |id: ObjectId| all.clone().find(|x| x.id == id).map(|x| x.blockers.clone());
        if let (Some(of_a), Some(of_b)) = (blockers(a), blockers(b)) {
            let could = of_a.iter().all(|x| self.can_block(*x, b)) && of_b.iter().all(|x| self.can_block(*x, a));
            if !could {
                return;
            }
            let new = [(a, &of_a, &of_b), (b, &of_b, &of_a)].map(|(id, own, other)| {
                let stay = own.iter().filter(|x| other.contains(x));
                let come = other.iter().filter(|x| !own.contains(x));
                (id, stay.chain(come).copied().collect::<Vec<_>>())
            });
            for (id, blockers) in new {
                let all = self.combat.iter_mut().flat_map(|c| &mut c.attackers);
                for x in all.filter(|x| x.id == id) {
                    x.blocked_by.clone_from(&blockers);
                    x.blockers = blockers.clone();
                }
            }
            self.dirty = true;
            return;
        }
        let blocked = |id: ObjectId| -> Vec<ObjectId> {
            let its = all.clone().filter(|x| x.blockers.contains(&id));
            its.map(|x| x.id).collect()
        };
        let (by_a, by_b) = (blocked(a), blocked(b));
        let could = |id: ObjectId, what: &[ObjectId]| what.iter().all(|x| self.can_block(id, *x));
        if by_a.is_empty() || by_b.is_empty() || !could(a, &by_b) || !could(b, &by_a) {
            return;
        }
        // What they blocked stays blocked until they do the other way round.
        self.stop_fighting(a);
        self.stop_fighting(b);
        for (blocker, what) in [(a, by_b), (b, by_a)] {
            for attacker in what {
                self.become_blocked(&[attacker], Some(blocker));
            }
        }
    }

    /// See [`Effect::BlocksNow`].
    pub(crate) fn blocks_now(&mut self, blocker: ObjectId, attacker: ObjectId) {
        let Some(c) = &self.combat else { return };
        let attacks = |a: &Attacker| a.id == attacker && !a.blockers.contains(&blocker);
        if c.attackers.iter().any(attacks) && self.can_block(blocker, attacker) {
            self.become_blocked(&[attacker], Some(blocker));
        }
    }

    // ---- Attackers ----

    /// Whether it came under control of its controller too recently to attack
    /// everybody (rule 302.6).
    pub(crate) fn too_new(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        self.objects[&id].sick && !c.has(&Keyword::Haste) && !c.restricted(Restriction::AttacksWithHaste)
    }

    fn can_attack(&self, id: ObjectId) -> bool {
        let (o, c) = (&self.objects[&id], &self.cache[&id]);
        c.can_fight()
            && c.controller == self.active
            && !o.tapped
            && (!self.too_new(id) || c.combat.iter().any(|d| matches!(d.rule, CombatRule::HasteAgainst(_))))
            && (!self.defends(id)
                || c.combat
                    .iter()
                    .any(|d| matches!(d.rule, CombatRule::AttacksDespiteDefender(_))))
            && !c.restricted(Restriction::CantAttack)
    }

    /// It has defender and nothing lets it attack everybody.
    pub(crate) fn defends(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        c.has(&Keyword::Defender) && !c.restricted(Restriction::IgnoresDefender)
    }

    fn defenders(&self) -> Vec<Target> {
        let mut out: Vec<Target> = self
            .apnap()
            .into_iter()
            .filter(|p| *p != self.active)
            .map(Target::Player)
            .collect();
        for &id in &self.battlefield {
            let c = &self.cache[&id];
            let attackable = c.is(CardType::Planeswalker) || c.is(CardType::Battle);
            let whose = attackable.then(|| self.defending_player(Target::Object(id))).flatten();
            if whose.is_some_and(|p| p != self.active && !self.player(p).lost) {
                out.push(Target::Object(id));
            }
        }
        out
    }

    /// What has to be paid for all these attackers.
    fn all_attack_due(&self, attackers: &[Attacker]) -> Due {
        let one = |a: &Attacker| self.attack_due(a.id, a.defender);
        attackers.iter().map(one).fold(Due::default(), Due::and)
    }

    /// What this player has to pay for all these blocks.
    fn all_block_due(&self, p: PlayerId, attackers: &[&Attacker]) -> Due {
        let mut each: Vec<(ObjectId, Vec<ObjectId>)> = vec![];
        for a in attackers {
            for b in &a.blockers {
                match each.iter_mut().find(|x| x.0 == *b) {
                    Some(x) => x.1.push(a.id),
                    None => each.push((*b, vec![a.id])),
                }
            }
        }
        let mine = each
            .iter()
            .filter(|(b, _)| self.cache.get(b).is_some_and(|c| c.controller == p));
        mine.map(|(b, a)| self.block_due(*b, a)).fold(Due::default(), Due::and)
    }

    pub(crate) fn declare_attackers(&mut self, answer: Option<Choice>) {
        let chooser = self.decided_by(self.active, PlayerRule::AttacksChosenByYou);
        let done = answer == Some(Choice::Done);
        let defending = match &answer {
            Some(Choice::Attack { defender, .. }) => self.defending_player(*defender),
            _ => None,
        };
        if let (Some(Choice::Attack { attacker, defender }), Some(defending)) = (&answer, defending) {
            self.add_attacker(*attacker, *defender, defending);
        }
        if self.turn_start.able_to_attack.is_empty() {
            let all = self.defenders();
            let able = |id: &ObjectId| self.can_attack(*id) && all.iter().any(|d| self.may_attack(*id, *d));
            self.turn_start.able_to_attack = self.battlefield.iter().copied().filter(able).collect();
        }
        let mut options = if done { vec![] } else { self.attacks(chooser) };
        if chooser != self.active {
            let mut seen = vec![];
            options.retain(|o| match o {
                Choice::Attack { attacker, .. } if seen.contains(attacker) => false,
                Choice::Attack { attacker, .. } => {
                    seen.push(*attacker);
                    true
                }
                _ => true,
            });
        }
        if options.iter().any(|o| *o != Choice::Done) {
            let kind = DecisionKind::DeclareAttackers;
            return self.ask_for(chooser, self.active, kind, options, Task::Attackers);
        }
        if chooser != self.active {
            let all = self.combat.iter().flat_map(|c| &c.attackers).map(|a| a.id);
            return self.attack_whom(all.collect(), None);
        }
        self.form_bands(None);
    }

    /// Another player has chosen the creatures that attack, but not whom they
    /// attack, see [`PlayerRule::AttacksChosenByYou`].
    pub(crate) fn attack_whom(&mut self, mut left: Vec<ObjectId>, answer: Option<Choice>) {
        let chooser = self.decided_by(self.active, PlayerRule::AttacksChosenByYou);
        if let Some(Choice::Attack { defender, .. }) = answer {
            let (id, defending) = (left.remove(0), self.defending_player(defender));
            defending.into_iter().for_each(|p| self.add_attacker(id, defender, p));
        }
        while let Some(&id) = left.first() {
            let attackers = &mut self.combat.as_mut().unwrap().attackers;
            let Some(at) = attackers.iter().position(|a| a.id == id) else {
                left.remove(0);
                continue;
            };
            let was = attackers.remove(at);
            let mut options = self.attacks(chooser);
            options.retain(|o| matches!(o, Choice::Attack { attacker, .. } if *attacker == id));
            if options.len() > 1 {
                return self.ask(
                    self.active,
                    DecisionKind::DeclareAttackers,
                    options,
                    Task::AttackWhom(left),
                );
            }
            self.combat.as_mut().unwrap().attackers.push(was);
            left.remove(0);
        }
        self.form_bands(None);
    }

    /// How the declaration of attackers can go on.
    fn attacks(&self, chooser: PlayerId) -> Vec<Choice> {
        let attackers = self.combat.as_ref().map_or(vec![], |c| c.attackers.clone());
        let declared: Vec<ObjectId> = attackers.iter().map(|a| a.id).collect();
        let free: Vec<ObjectId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|id| !declared.contains(id) && self.can_attack(*id))
            .collect();
        if free.is_empty() {
            return vec![];
        }
        // Attackers are tapped before anything is paid.
        let taps = |id: &ObjectId| self.taps_to_attack(*id);
        let busy: Vec<ObjectId> = declared.iter().copied().filter(taps).collect();
        let mut defenders = self.defenders();
        defenders.retain(|d| self.room_to_attack(&attackers, *d));
        let so_far = self.all_attack_due(&attackers);
        let mut ready = vec![];
        for &attacker in &free {
            let mut busy = busy.clone();
            busy.extend(Some(attacker).filter(taps));
            let mut at = vec![];
            for &defender in defenders.iter().filter(|d| self.may_attack(attacker, **d)) {
                let due = self.attack_due(attacker, defender);
                let pays = !due.is_free();
                let willing = !pays || chooser == self.active;
                if willing && self.can_pay_due(self.active, &so_far.clone().and(due), &busy) {
                    at.push((defender, self.met_by_attack(attacker, defender, &attackers), pays));
                }
            }
            ready.push(Ready { id: attacker, at });
        }
        self.attack_options(&attackers, &ready)
    }

    /// Bands are formed as attackers are declared (rule 702.22c).
    pub(crate) fn form_bands(&mut self, answer: Option<Choice>) {
        let Some(c) = &mut self.combat else { return };
        if let Some(Choice::Band { creature, with }) = &answer {
            let new = 1 + c.attackers.iter().filter_map(|a| a.band).max().unwrap_or(0);
            let band = |a: &Attacker| (a.id == *with).then(|| a.band.unwrap_or(new));
            let band = c.attackers.iter().find_map(band);
            for a in c.attackers.iter_mut().filter(|a| a.id == *creature || a.id == *with) {
                a.band = band;
            }
        }
        let attackers = c.attackers.clone();
        if answer != Some(Choice::Done) {
            let options = self.bands_to_form(&attackers);
            if !options.is_empty() {
                let options = std::iter::once(Choice::Done).chain(options).collect();
                return self.ask(self.active, DecisionKind::FormBands, options, Task::Bands);
            }
        }
        for a in &attackers {
            if self.taps_to_attack(a.id) {
                self.tap_to(a.id, true);
            }
        }
        self.agenda.push(Task::AttackersDeclared);
        for a in attackers.iter().rev() {
            self.as_it_attacks(a.id);
        }
        self.collect(self.active, self.all_attack_due(&attackers));
    }

    /// Every attacker that is alone and can join another one or a band.
    fn bands_to_form(&self, attackers: &[Attacker]) -> Vec<Choice> {
        let mut out = vec![];
        for (i, a) in attackers.iter().enumerate().filter(|(_, a)| a.band.is_none()) {
            for (j, with) in attackers.iter().enumerate() {
                // Each band and each pair is offered once.
                let first = match with.band {
                    None => i > j,
                    band => attackers.iter().position(|x| x.band == band) == Some(j),
                };
                if !first || a.defender != with.defender {
                    continue;
                }
                let mates = attackers.iter().filter(|x| x.band.is_some() && x.band == with.band);
                let mut all: Vec<ObjectId> = mates.map(|x| x.id).collect();
                all.extend([a.id].into_iter().chain((!all.contains(&with.id)).then_some(with.id)));
                if self.is_a_band(&all) {
                    out.push(Choice::Band {
                        creature: a.id,
                        with: with.id,
                    });
                }
            }
        }
        out
    }

    /// Creatures with banding and at most one without it, or creatures that
    /// "band with" each other.
    fn is_a_band(&self, all: &[ObjectId]) -> bool {
        let with = all.iter().filter(|id| self.cache[id].has(&Keyword::Banding)).count();
        with > 0 && all.len() - with <= 1 || self.bands_with_others(all, all.len())
    }

    /// Whether one of these "bands with other" creatures of some kind, is one
    /// itself, and at least `n` of these are.
    fn bands_with_others(&self, all: &[ObjectId], n: usize) -> bool {
        all.iter().any(|id| {
            let c = &self.cache[id];
            c.keywords.iter().any(|k| {
                let Keyword::BandsWithOther(f) = k else { return false };
                let is = |x: &ObjectId| self.look().matches(*x, f, Pov::new(c.controller, *id));
                is(id) && all.iter().filter(|x| is(x)).count() >= n
            })
        })
    }

    /// Whether the player who controls these decides how something that fights
    /// with them divides its damage (rules 702.22j, 702.22k).
    fn divides_for_it(&self, these: &[ObjectId]) -> bool {
        these.iter().any(|id| self.cache[id].has(&Keyword::Banding)) || self.bands_with_others(these, 2)
    }

    /// What a creature does while it is declared as an attacker (rule 508.1g).
    fn as_it_attacks(&mut self, id: ObjectId) {
        let c = self.cache[&id].clone();
        for (i, a) in c.abilities.iter().enumerate().rev() {
            let Ability::AsAttacks(effects) = &**a else { continue };
            let ctx = EffectCtx {
                giver: c.giver(i),
                ability: Some(a.clone()),
                ..EffectCtx::new(id, c.controller)
            };
            let queue = effects.clone().into();
            self.agenda.push(Task::Effects { ctx, queue });
        }
    }

    /// Rule 701.43a.
    pub(crate) fn exert(&mut self, id: ObjectId, by: PlayerId) {
        if let Some(o) = self.objects.get_mut(&id).filter(|o| o.zone == Zone::Battlefield) {
            if !o.exerted_by.contains(&by) {
                o.exerted_by.push(by);
            }
            let word = "is exerted".into();
            self.emit(Event::Did {
                object: id,
                word,
                to: None,
            });
        }
    }

    /// The attacks that can be declared next, and whether these are enough.
    fn attack_options(&self, attackers: &[Attacker], ready: &[Ready]) -> Vec<Choice> {
        let each = |r: &Ready| -> Vec<(ObjectId, Target, u32)> { r.at.iter().map(|a| (r.id, a.0, a.1)).collect() };
        let each = ready.iter().flat_map(each);
        let attack = |(attacker, defender, _)| Choice::Attack { attacker, defender };
        let ids = attackers.iter().map(|a| a.id).chain(ready.iter().map(|r| r.id));
        if !self.attack_is_bound(ids) && self.attacks_with_one().is_empty() {
            return std::iter::once(Choice::Done).chain(each.map(attack)).collect();
        }
        if attackers.iter().any(|a| self.attacks_alone(a.id)) {
            return vec![Choice::Done];
        }
        let raid = self.raid(attackers, ready);
        let mut options: Vec<Choice> = raid.may_end().then_some(Choice::Done).into_iter().collect();
        for (i, r) in ready.iter().enumerate() {
            let fits = r.at.iter().filter(|a| self.fits_in(&raid, ready, i, (a.0, a.1)));
            options.extend(fits.map(|a| attack((r.id, a.0, a.1))));
        }
        options
    }

    pub(crate) fn attackers_declared(&mut self) {
        let Some(c) = &mut self.combat else { return };
        c.attacked = !c.attackers.is_empty();
        c.attacked_players = c.attackers.iter().filter_map(|a| a.defender.player()).collect();
        c.attacked_players.sort();
        c.attacked_players.dedup();
        let power = |a: &Attacker| self.cache.get(&a.id).map_or(0, |c| c.pow());
        c.attack_power = c.attackers.iter().map(power).add_up();
        self.dirty = true;
        let attackers = c.attackers.clone();
        if !attackers.is_empty() {
            self.emit(Event::AttackersDeclared {
                player: self.active,
                attackers: attackers.iter().map(|a| a.id).collect(),
            });
        }
        for a in attackers {
            self.emit(Event::Attacked {
                attacker: a.id,
                defender: a.defender,
            });
        }
    }

    /// What something attacks that enters now. Nothing if it does not attack.
    pub(crate) fn what_it_attacks(&self, a: &Attacking, ctx: &EffectCtx) -> Vec<Target> {
        match a {
            Attacking::No => vec![],
            Attacking::Any => self.defenders(),
            Attacking::Of(of) => self.attacks_of(of, ctx),
        }
    }

    /// Everything that can be attacked and that this describes.
    pub(crate) fn attacks_of(&self, of: &AttackOf, ctx: &EffectCtx) -> Vec<Target> {
        let mut all = self.defenders();
        match of {
            AttackOf::Blocking(s) => return self.look().objects(s, ctx).into_iter().map(Target::Object).collect(),
            AttackOf::Player(s) => {
                let players = self.look().players(s, ctx);
                all.retain(|t| t.player().is_some_and(|p| players.contains(&p)));
            }
            AttackOf::Permanent(s) => {
                let these = self.look().objects(s, ctx);
                all.retain(|t| t.object().is_some_and(|id| these.contains(&id)));
            }
            AttackOf::Near(s) => {
                let players = self.look().players(s, ctx);
                all.retain(|t| self.look().is_player_or_walker(*t));
                all.retain(|t| self.defending_player(*t).is_some_and(|p| players.contains(&p)));
            }
            AttackOf::Like(s) => {
                let like = self.look().objects(s, ctx);
                let of = |c: &Combat| {
                    let now = c.attackers.iter().map(|a| (a.id, a.defender));
                    let both = now
                        .chain(c.former.iter().map(|f| (f.0, f.1)))
                        .filter(|(id, _)| like.contains(id));
                    both.map(|(_, t)| t).collect::<Vec<_>>()
                };
                let same = self.combat.as_ref().map_or(vec![], of);
                all.retain(|t| same.contains(t));
            }
        }
        all
    }

    /// Something enters the battlefield attacking (rule 508.4). It was not
    /// declared as an attacker, so nothing triggers.
    pub(crate) fn enter_attacking(&mut self, id: ObjectId, what: &[Target]) {
        let fighting = matches!(
            self.step,
            Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        );
        let Some(c) = self.cache.get(&id).filter(|c| fighting && c.can_fight()) else {
            return;
        };
        if c.controller != self.active {
            return self.enter_blocking(id, c.controller, what);
        }
        let Some(defender) = self.defenders().into_iter().find(|t| what.contains(t)) else {
            return;
        };
        if let Some(defending) = self.defending_player(defender) {
            self.add_attacker(id, defender, defending);
        }
        if let Some(c) = &mut self.combat {
            c.attacked = true;
        }
    }

    /// Something enters the battlefield blocking one of these (rule 509.4).
    fn enter_blocking(&mut self, id: ObjectId, player: PlayerId, what: &[Target]) {
        let blocked = |a: &&Attacker| a.defending == player && what.contains(&Target::Object(a.id));
        let all = self
            .combat
            .iter()
            .filter(|c| c.blocks_declared)
            .flat_map(|c| &c.attackers);
        if let Some(attacker) = all.clone().find(blocked).map(|a| a.id) {
            self.become_blocked(&[attacker], Some(id));
        }
    }

    /// These attackers become blocked without a declaration, by an effect or by
    /// something that enters blocking, and so does the band of each of them
    /// (rules 509.3c, 702.22h, 702.22i).
    pub(crate) fn become_blocked(&mut self, these: &[ObjectId], by: Option<ObjectId>) {
        let Some(c) = &mut self.combat else { return };
        let bands = c.attackers.iter().filter(|a| these.contains(&a.id));
        let bands: Vec<u32> = bands.filter_map(|a| a.band).collect();
        let mut events = vec![];
        for a in &mut c.attackers {
            if !these.contains(&a.id) && !a.band.is_some_and(|b| bands.contains(&b)) {
                continue;
            }
            if let Some(blocker) = by {
                a.blockers.push(blocker);
                a.blocked_by.push(blocker);
                events.push(Event::Blocked {
                    blocker,
                    attacker: a.id,
                    first: false,
                    entered: true,
                });
            }
            if !std::mem::replace(&mut a.blocked, true) {
                events.push(Event::BecameBlocked { attacker: a.id });
            } else if by.is_some() {
                events.push(Event::BlockerAdded { attacker: a.id });
            }
        }
        self.dirty = true;
        for e in events {
            self.emit(e);
        }
    }

    /// A creature that is there already attacks one of these, which its
    /// controller chooses (rule 508.4).
    pub(crate) fn attacks_now(&mut self, id: ObjectId, what: &[Target], by: PlayerId) {
        let attacks = |c: &Combat| c.attackers.iter().any(|a| a.id == id);
        if self.combat.as_ref().is_some_and(attacks) || self.cache.get(&id).is_none_or(|c| !c.is(CardType::Creature)) {
            return;
        }
        let Some((first, defending)) = what.first().and_then(|t| Some((*t, self.defending_player(*t)?))) else {
            return;
        };
        self.add_attacker(id, first, defending);
        self.agenda.push(Task::JoinAttack(id, what.to_vec(), by));
    }

    /// What entered attacking can attack any of these, if there are several.
    pub(crate) fn join_attack(&mut self, id: ObjectId, what: Vec<Target>, by: PlayerId, answer: Option<Choice>) {
        let there = |c: &Combat| c.attackers.iter().any(|a| a.id == id);
        if !self.combat.as_ref().is_some_and(there) {
            return;
        }
        let Some(Choice::Attack { defender, .. }) = answer else {
            let mut defenders = self.defenders();
            defenders.retain(|t| what.contains(t));
            let now = self.combat.iter().flat_map(|c| &c.attackers).find(|a| a.id == id);
            let now = now.map(|a| a.defender);
            if let ([only], true) = (&defenders[..], now.is_some_and(|d| !defenders.contains(&d))) {
                // The player it came in against is gone.
                self.attack_instead(id, *only);
            } else if defenders.len() > 1 {
                let attack = |&defender: &Target| Choice::Attack { attacker: id, defender };
                let options = defenders.iter().map(attack).collect();
                let kind = DecisionKind::AttackWhat { attacker: id };
                self.ask(by, kind, options, Task::JoinAttack(id, what, by));
            }
            return;
        };
        if let Some(defending) = self.defending_player(defender) {
            if let Some(c) = &mut self.combat {
                c.attackers.retain(|a| a.id != id);
            }
            self.add_attacker(id, defender, defending);
        }
    }

    /// This player chooses for each of these attackers what it attacks from now
    /// on, whatever it could have attacked (rule 508.7).
    pub(crate) fn reselect(&mut self, p: PlayerId, mut ids: Vec<ObjectId>, players: bool, answer: Option<Choice>) {
        if let Some(Choice::Attack { attacker, defender }) = answer {
            self.attack_instead(attacker, defender);
            ids.retain(|id| *id != attacker);
        }
        let attacks = |id: &ObjectId| self.combat.iter().flat_map(|c| &c.attackers).any(|a| a.id == *id);
        ids.retain(attacks);
        let mut all = self.defenders();
        all.retain(|t| !players || matches!(t, Target::Player(_)));
        if let (Some(&attacker), true) = (ids.first(), all.len() > 1) {
            let options = all.into_iter().map(|defender| Choice::Attack { attacker, defender });
            let kind = DecisionKind::AttackWhat { attacker };
            self.ask(p, kind, options.collect(), Task::Reselect(p, ids, players));
        }
    }

    /// This attacker attacks that from now on. Nothing triggers.
    pub(crate) fn attack_instead(&mut self, attacker: ObjectId, defender: Target) {
        let defending = self.defending_player(defender);
        let whose = defender.object().and_then(|o| self.look().controller(o));
        let mut all = self.combat.iter_mut().flat_map(|c| &mut c.attackers);
        if let (Some(a), Some(defending)) = (all.find(|a| a.id == attacker), defending) {
            (a.defender, a.defending, a.whose) = (defender, defending, whose);
            self.dirty = true;
        }
    }

    fn add_attacker(&mut self, id: ObjectId, defender: Target, defending: PlayerId) {
        let whose = defender.object().and_then(|o| self.look().controller(o));
        let now = &self.cache[&id];
        let asks = |d: &crate::chars::CombatDuty| matches!(d.rule, CombatRule::Goaded | CombatRule::MustAttack(_));
        let had_to = now.restricted(Restriction::MustAttack) || now.combat.iter().any(asks);
        if let Some(c) = &mut self.combat {
            self.dirty = true;
            c.attackers.push(Attacker {
                id,
                defender,
                defending,
                whose,
                blockers: vec![],
                blocked: false,
                had_to,
                blocked_by: vec![],
                band: None,
            });
        }
    }

    // ---- Blockers ----

    pub(crate) fn defending_player(&self, t: Target) -> Option<PlayerId> {
        match t {
            Target::Player(p) => Some(p),
            Target::Object(o) => self.look().defending(t).filter(|_| self.cache.contains_key(&o)),
        }
    }

    /// "It can block Dragons as though it had reach."
    fn reaches(&self, blocker: ObjectId, attacker: ObjectId) -> bool {
        self.cache[&blocker].combat.iter().any(|d| match &d.rule {
            CombatRule::ReachAgainst(f) => self.look().matches(attacker, f, Pov::new(d.you, d.source)),
            _ => false,
        })
    }

    pub(crate) fn can_block(&self, blocker: ObjectId, attacker: ObjectId) -> bool {
        let (b, a) = (&self.cache[&blocker], &self.cache[&attacker]);
        b.can_fight()
            && (!self.objects[&blocker].tapped || b.restricted(Restriction::BlocksTapped))
            && !b.restricted(Restriction::CantBlock)
            && !a.restricted(Restriction::CantBeBlocked)
            && (!a.has(&Keyword::Flying)
                || b.has(&Keyword::Flying)
                || b.has(&Keyword::Reach)
                || self.reaches(blocker, attacker))
            && a.blocked_only_by.iter().all(|f| {
                let pov = Pov::new(a.controller, attacker);
                self.look().matches(blocker, f, pov)
            })
            && b.blocks_only.iter().all(|f| {
                let pov = Pov::new(b.controller, blocker);
                self.look().matches(attacker, f, pov)
            })
            && !self.protected(attacker, blocker)
            && self.may_block(blocker, attacker)
    }

    pub(crate) fn declare_blockers(&mut self, mut players: Vec<PlayerId>, answer: Option<Choice>) {
        if let (Some(Choice::Block { blocker, attacker }), Some(c)) = (&answer, &mut self.combat) {
            if let Some(a) = c.attackers.iter_mut().find(|a| a.id == *attacker) {
                a.blockers.push(*blocker);
                self.dirty = true;
            }
        }
        let mut done = answer == Some(Choice::Done);
        let attackers = self.combat.as_ref().map_or(vec![], |c| c.attackers.clone());
        while let Some(&p) = players.first() {
            let mine: Vec<&Attacker> = attackers.iter().filter(|a| a.defending == p).collect();
            if let Some(piles) = self.block_in_piles(p) {
                players.remove(0);
                self.agenda.push(Task::Blockers(players));
                return self.make_piles(piles, None);
            }
            if !std::mem::take(&mut done) {
                let chooser = match self.has_rule(p, &PlayerRule::BlocksChosenByAttacker) {
                    true => self.active,
                    false => self.decided_by(p, PlayerRule::BlocksChosenByYou),
                };
                let options = self.block_options(p, &mine, chooser == p);
                if options.iter().any(|o| *o != Choice::Done) {
                    let then = Task::Blockers(players);
                    return self.ask_for(chooser, p, DecisionKind::DeclareBlockers, options, then);
                }
            }
            players.remove(0);
            let due = self.all_block_due(p, &mine);
            if !due.is_free() {
                self.agenda.push(Task::Blockers(players));
                return self.collect(p, due);
            }
        }
        let mut events = vec![];
        if let Some(c) = &mut self.combat {
            c.blocks_declared = true;
            let declared = c.attackers.clone();
            let mut seen = vec![];
            for a in &mut c.attackers {
                // Who blocks one of a band blocks all of it (rule 702.22h).
                let mates = declared.iter().filter(|x| a.band.is_some() && x.band == a.band);
                for b in mates.flat_map(|x| &x.blockers) {
                    if !a.blockers.contains(b) {
                        a.blockers.push(*b);
                    }
                }
                if a.blockers.is_empty() {
                    events.push(Event::NotBlocked {
                        attacker: a.id,
                        defender: a.defender,
                    });
                    continue;
                }
                a.blocked = true;
                a.blocked_by = a.blockers.clone();
                self.dirty = true;
                events.extend(a.blockers.iter().map(|b| Event::Blocked {
                    blocker: *b,
                    attacker: a.id,
                    first: !seen.contains(b),
                    entered: false,
                }));
                seen.extend(a.blockers.iter().copied());
                events.push(Event::BecameBlocked { attacker: a.id });
            }
        }
        // Some creatures are stronger while they block.
        self.dirty = true;
        for e in events {
            self.emit(e);
        }
    }

    /// The blocks that this player can declare next, and whether these are
    /// enough.
    fn block_options(&self, p: PlayerId, attackers: &[&Attacker], pays: bool) -> Vec<Choice> {
        let here: Vec<&Attacker> = attackers
            .iter()
            .copied()
            .filter(|a| self.cache.contains_key(&a.id))
            .collect();
        let blocked_by = |id: ObjectId| {
            let its = here.iter().filter(|a| a.blockers.contains(&id));
            its.map(|a| a.id).collect::<Vec<_>>()
        };
        let mut able: Vec<(ObjectId, usize, Vec<ObjectId>)> = vec![];
        let mut dues: Vec<(ObjectId, ObjectId, Due)> = vec![];
        let room = self.room_to_block(p);
        let so_far = self.all_block_due(p, &here);
        for id in self.controlled_by(p) {
            let its = blocked_by(id);
            if its.is_empty() && room == 0 {
                continue;
            }
            let left = (1 + self.cache[&id].extra_blocks as usize).saturating_sub(its.len());
            let ok = |a: &&&Attacker| left > 0 && !a.blockers.contains(&id) && self.can_block(id, a.id);
            let paid = |a: &&&Attacker| {
                let due = self.more_block_due(id, &[a.id], &its);
                due.is_free() || pays && self.can_pay_due(p, &so_far.clone().and(due), &[])
            };
            let can: Vec<ObjectId> = here.iter().filter(ok).filter(paid).map(|a| a.id).collect();
            let due = can.iter().map(|a| (id, *a, self.more_block_due(id, &[*a], &its)));
            dues.extend(due.filter(|(.., due)| !due.is_free()));
            if !can.is_empty() {
                able.push((id, left, can));
            }
        }
        // An attacker with too few blockers has to get another one right away.
        let short = |a: &&&Attacker| !a.blockers.is_empty() && a.blockers.len() < self.blockers_needed(a.id).0;
        let unfinished = here.iter().find(short);
        let purse = self.payable_together(p, &so_far, dues.iter().map(|d| d.2.clone()).collect());
        // Whether enough others can join this one, and be paid for too.
        let joined = |id: ObjectId, a: &Attacker, others: usize| {
            let due = |x: ObjectId| dues.iter().find(|d| (d.0, d.1) == (x, a.id)).map(|d| d.2.clone());
            let more = able.iter().filter(|(x, _, can)| *x != id && can.contains(&a.id));
            let paid: Vec<Due> = more.clone().filter_map(|x| due(x.0)).collect();
            let free = more.count() - paid.len();
            let need = others.saturating_sub(free);
            need == 0 || {
                let now = so_far.clone().and(due(id).unwrap_or_default());
                self.payable_together(p, &now, paid) >= need
            }
        };
        let wall = self.wall(&here, &able, room, purse);
        let best = wall.as_ref().and_then(|w| w.free().best());
        let mut options = vec![];
        if unfinished.is_none() && wall.as_ref().is_none_or(|w| w.done().best() >= best) {
            options.push(Choice::Done);
        }
        for (k, a) in here.iter().enumerate() {
            let (min, max) = self.blockers_needed(a.id);
            let more = able.iter().filter(|(_, _, can)| can.contains(&a.id));
            // Those that block already don't count once more.
            let (again, new): (Vec<_>, Vec<_>) = more.partition(|x| !blocked_by(x.0).is_empty());
            let more = again.len() + new.len().min(room);
            let enough = a.blockers.len() + more >= min && a.blockers.len() < max && min <= max;
            if !enough || unfinished.is_some_and(|u| u.id != a.id) {
                continue;
            }
            for (i, (blocker, _, can)) in able.iter().enumerate() {
                let reaches = |w: &Wall| {
                    let then = w.with(i, k).best();
                    then.is_some() && then >= best
                };
                let others = min.saturating_sub(a.blockers.len() + 1);
                if can.contains(&a.id) && joined(*blocker, a, others) && wall.as_ref().is_none_or(reaches) {
                    options.push(Choice::Block {
                        blocker: *blocker,
                        attacker: a.id,
                    });
                }
            }
        }
        options
    }

    // ---- Damage ----

    fn fighters(&self) -> Vec<ObjectId> {
        let c = self.combat.iter().flat_map(|c| &c.attackers);
        c.flat_map(|a| std::iter::once(a.id).chain(a.blockers.iter().copied()))
            .collect()
    }

    pub(crate) fn strikes_first(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        c.has(&Keyword::FirstStrike) || c.has(&Keyword::DoubleStrike)
    }

    pub(crate) fn has_first_strikers(&self) -> bool {
        self.fighters().into_iter().any(|id| self.strikes_first(id))
    }

    pub(crate) fn start_combat_damage(&mut self, first: bool) {
        let mut dealing = self.fighters();
        if first {
            dealing.retain(|id| self.strikes_first(*id));
            self.combat.as_mut().unwrap().struck_first = dealing.clone();
        } else {
            // Rule 510.4: everyone who has not hit yet, and double strikers.
            let before = &self.combat.as_ref().unwrap().struck_first;
            dealing.retain(|id| !before.contains(id) || self.cache[id].has(&Keyword::DoubleStrike));
        }
        self.unmask(dealing.iter().copied());
        let mut task = DamageTask {
            attackers: vec![],
            split: None,
            blockers: vec![],
            assigned: vec![],
            over_walkers: vec![],
        };
        for a in &self.combat.as_ref().unwrap().attackers {
            if dealing.contains(&a.id) {
                task.attackers.push(a.id);
                let over = self.cache[&a.id].restricted(Restriction::TramplesOverPlaneswalkers);
                task.over_walkers.extend(over.then_some(a.id));
            }
            for &b in a.blockers.iter().filter(|b| dealing.contains(b)) {
                match task.blockers.iter_mut().find(|x| x.0 == b) {
                    Some(x) => x.1.push(a.id),
                    None => task.blockers.push((b, vec![a.id], self.combat_power(b))),
                }
            }
        }
        // What tramples over depends on what the others assign (rule 702.19b),
        // so attackers with trample come last.
        task.attackers.sort_by_key(|id| self.cache[id].has(&Keyword::Trample));
        self.agenda.push(Task::Damage(task));
    }

    pub(crate) fn combat_power(&self, id: ObjectId) -> u32 {
        self.cache[&id].combat_damage().max(0) as u32
    }

    fn hit(&self, source: ObjectId, target: Target, amount: u32) -> DamageSpec {
        DamageSpec {
            source,
            target,
            amount,
            combat: true,
            for_sure: false,
        }
    }

    /// Lethal damage for a blocker, counting what is already marked and
    /// assigned (rule 702.19b).
    pub(crate) fn lethal(&self, attacker: ObjectId, blocker: ObjectId, assigned: &[DamageSpec]) -> u32 {
        let c = &self.cache[&blocker];
        let already: u32 = self.objects[&blocker].damage
            + assigned
                .iter()
                .filter(|d| d.target == Target::Object(blocker))
                .map(|d| d.amount)
                .sum::<u32>();
        let need = (c.takes_to_die() - already as i32).max(0) as u32;
        if self.cache[&attacker].has(&Keyword::Deathtouch) {
            need.min(1)
        } else {
            need
        }
    }

    pub(crate) fn combat_damage(&mut self, mut t: DamageTask, answer: Option<Choice>) {
        let mut answer = match answer {
            Some(Choice::Number(n)) => Some(n),
            _ => None,
        };
        while let Some(&id) = t.attackers.first() {
            let a = self
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .iter()
                .find(|a| a.id == id)
                .unwrap()
                .clone();
            // An attacked permanent may have left (rule 506.4c).
            let defender = self.still_attacked(&a);
            let trample = self.cache[&id].has(&Keyword::Trample);
            // "You may assign its combat damage to a creature", or divide it.
            let c = &self.cache[&id];
            let divides = c.restricted(Restriction::DividesDamage);
            let special = divides || !a.blocked && c.restricted(Restriction::MayHitCreature);
            if special && !t.split.as_ref().is_some_and(|s| s.asked) {
                let mut s = t.split.take().unwrap_or_else(|| Split {
                    over: None,
                    blockers: self.controlled_by(a.defending).collect(),
                    remaining: self.combat_power(id),
                    asked: false,
                });
                s.blockers.retain(|b| self.cache[b].is_creature());
                let player = Target::Player(a.defending);
                let whole = s.remaining == self.combat_power(id);
                let next = s.blockers.first().copied().map(Target::Object);
                // All of it to the player, or as usual among the blockers.
                let to = next.or((a.blocked && whole).then_some(player));
                match (to, answer.take()) {
                    (Some(to), None) if s.remaining > 0 => {
                        let kind = DecisionKind::AssignDamage {
                            attacker: id,
                            to,
                            remaining: s.remaining,
                        };
                        let some = (1..s.remaining).filter(|_| divides && next.is_some());
                        let some = [0, s.remaining].into_iter().chain(some);
                        let options = some.map(Choice::Number).collect();
                        t.split = Some(s);
                        self.ask(self.active, kind, options, Task::Damage(t));
                        return;
                    }
                    (Some(to), Some(n)) => {
                        if n > 0 {
                            t.assigned.push(self.hit(id, to, n));
                            s.remaining -= n;
                        }
                        if next.is_some() {
                            s.blockers.remove(0);
                        } else if n == 0 {
                            (s.asked, s.blockers) = (true, a.blockers.clone());
                        }
                        t.split = Some(s);
                    }
                    _ => {
                        let rest = if whole {
                            defender
                        } else {
                            defender.filter(|_| !divides).or(Some(player))
                        };
                        if let (Some(d), true) = (rest, s.remaining > 0) {
                            t.assigned.push(self.hit(id, d, s.remaining));
                        }
                        t.attackers.remove(0);
                    }
                }
                continue;
            }
            if !a.blocked || (a.blockers.is_empty() && trample) || self.hits_as_unblocked(id) {
                if let Some(d) = defender {
                    t.assigned.push(self.hit(id, d, self.combat_power(id)));
                }
                t.attackers.remove(0);
                continue;
            }
            let mut s = t.split.take().unwrap_or(Split {
                over: None,
                blockers: a.blockers.clone(),
                remaining: self.combat_power(id),
                asked: false,
            });
            let through = self.cache[&id].restricted(Restriction::AsThoughUnblocked);
            if let (Some(d), true, false) = (defender, through && s.remaining > 0, s.asked) {
                match answer.take() {
                    None => {
                        let kind = DecisionKind::AssignDamage {
                            attacker: id,
                            to: d,
                            remaining: s.remaining,
                        };
                        let options = vec![Choice::Number(s.remaining), Choice::Number(0)];
                        t.split = Some(s);
                        self.ask(self.active, kind, options, Task::Damage(t));
                        return;
                    }
                    Some(0) => s.asked = true,
                    Some(n) => {
                        t.assigned.push(self.hit(id, d, n));
                        t.attackers.remove(0);
                        continue;
                    }
                }
            }
            if a.blockers.is_empty() {
                t.attackers.remove(0);
                continue;
            }
            // Against a band the defending player decides, among the blockers.
            let chooses = |p| self.has_rule(p, &PlayerRule::AssignsAttackersDamage);
            let defends = a.defender.player().is_some_and(chooses);
            let banded = self.divides_for_it(&a.blockers) || defends;
            let decides = if banded { a.defending } else { self.active };
            let Some(over) = s.over else {
                // First: how much goes over the blockers.
                let need: u32 = a.blockers.iter().map(|b| self.lethal(id, *b, &t.assigned)).sum();
                let most = if trample && defender.is_some() && !banded {
                    s.remaining.saturating_sub(need)
                } else {
                    0
                };
                match answer.take() {
                    None if most > 0 => {
                        let kind = DecisionKind::AssignDamage {
                            attacker: id,
                            to: defender.unwrap(),
                            remaining: s.remaining,
                        };
                        let options = (0..=most).rev().map(Choice::Number).collect();
                        t.split = Some(s);
                        self.ask(self.active, kind, options, Task::Damage(t));
                        return;
                    }
                    n => {
                        let n = n.unwrap_or(0);
                        if let (Some(d), true) = (defender, n > 0) {
                            t.assigned.push(self.hit(id, d, n));
                        }
                        s.remaining -= n;
                        s.over = Some(n);
                        t.split = Some(s);
                    }
                }
                continue;
            };
            let b = s.blockers[0];
            // If anything tramples over, every blocker needs lethal damage.
            let low = |b: ObjectId| if over > 0 { self.lethal(id, b, &t.assigned) } else { 0 };
            let n = if s.blockers.len() == 1 {
                s.remaining
            } else if let Some(n) = answer.take() {
                n
            } else {
                let others: u32 = s.blockers[1..].iter().map(|b| low(*b)).sum();
                let (min, max) = (low(b), s.remaining - others);
                if min == max {
                    min
                } else {
                    let kind = DecisionKind::AssignDamage {
                        attacker: id,
                        to: Target::Object(b),
                        remaining: s.remaining,
                    };
                    // Lethal damage is the usual choice, so it comes first.
                    let usual = self.lethal(id, b, &t.assigned).clamp(min, max);
                    let mut options = vec![Choice::Number(usual)];
                    options.extend((min..=max).filter(|n| *n != usual).map(Choice::Number));
                    t.split = Some(s);
                    self.ask(decides, kind, options, Task::Damage(t));
                    return;
                }
            };
            t.assigned.push(self.hit(id, Target::Object(b), n));
            s.remaining -= n;
            s.blockers.remove(0);
            if s.blockers.is_empty() {
                t.attackers.remove(0);
            } else {
                t.split = Some(s);
            }
        }
        // What is more than a planeswalker's loyalty can go to its controller.
        while let Some(&id) = t.over_walkers.first() {
            let attackers = self.combat.iter().flat_map(|c| &c.attackers);
            let player = attackers.filter(|a| a.id == id).map(|a| a.defending).next();
            let walker = |d: &DamageSpec| {
                let there = d.target.object().and_then(|o| Some((o, self.cache.get(&o)?)));
                let (o, _) = there.filter(|(_, c)| d.source == id && c.is(CardType::Planeswalker))?;
                let loyalty = self.objects[&o].counters.get(crate::types::counters::LOYALTY);
                let all = t.assigned.iter().filter(|x| x.target == d.target).map(|x| x.amount);
                let more = all.sum::<u32>().saturating_sub(loyalty.copied().unwrap_or(0));
                Some(more.min(d.amount))
            };
            let hit = t.assigned.iter().position(|d| walker(d).is_some_and(|n| n > 0));
            if let (Some(i), Some(p)) = (hit, player) {
                let Some(n) = answer.take() else {
                    let most = walker(&t.assigned[i]).unwrap();
                    let kind = DecisionKind::AssignDamage {
                        attacker: id,
                        to: Target::Player(p),
                        remaining: t.assigned[i].amount,
                    };
                    let options = (0..=most).rev().map(Choice::Number).collect();
                    self.ask(self.active, kind, options, Task::Damage(t));
                    return;
                };
                t.assigned[i].amount -= n;
                t.assigned.push(self.hit(id, Target::Player(p), n));
                t.assigned.retain(|d| d.amount > 0);
            }
            t.over_walkers.remove(0);
        }
        while let Some((b, blocked, left)) = t.blockers.first_mut() {
            let (b, a) = (*b, blocked[0]);
            let n = if blocked.len() == 1 || *left == 0 {
                *left
            } else if let Some(n) = answer.take() {
                n
            } else {
                let left = *left;
                let usual = self.lethal(b, a, &t.assigned).min(left);
                let kind = DecisionKind::AssignDamage {
                    attacker: b,
                    to: Target::Object(a),
                    remaining: left,
                };
                let mut options = vec![Choice::Number(usual)];
                options.extend((0..=left).filter(|n| *n != usual).map(Choice::Number));
                let fights = self.combat.iter().flat_map(|c| &c.attackers);
                let fights: Vec<ObjectId> = fights.filter(|x| x.blockers.contains(&b)).map(|x| x.id).collect();
                let decides = match self.divides_for_it(&fights) {
                    true => self.active,
                    false => self.cache[&b].controller,
                };
                self.ask(decides, kind, options, Task::Damage(t));
                return;
            };
            *left -= n;
            blocked.remove(0);
            if blocked.is_empty() {
                t.blockers.remove(0);
            }
            t.assigned.push(self.hit(b, Target::Object(a), n));
        }
        self.deal_damage(t.assigned);
    }
}
