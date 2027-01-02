//! Losing and leaving a game that may go on without the player (rules 104, 800.4).

use crate::card::*;
use crate::cast::Casting;
use crate::chars::FloatingEffect;
use crate::decision::*;
use crate::detours::EXILE;
use crate::effects::EffectCtx;
use crate::event::*;
use crate::game::*;
use crate::opening::Opening;
use crate::players::Ruled;
use crate::sba::Dying;
use crate::types::*;
use std::collections::VecDeque;

/// Whether it leaves the game with its owner. What is at stake stays (rule 800.4n).
fn goes_with(o: &Object, p: PlayerId) -> bool {
    o.owner == p && o.zone != Zone::Ante
}

impl Game {
    /// The player leaves the game (rule 104.3a). Works at any time, also while
    /// somebody has to decide something: whoever is still there is asked again,
    /// and what the player was in the middle of does not happen.
    ///
    /// During a subgame they only give up that one.
    pub fn concede(&mut self, player: PlayerId) -> Result<Vec<Event>, String> {
        if self.subgame.is_some() {
            return self.concede_subgame(player);
        }
        if self.result.is_some() || self.players.get(player.0 as usize).is_none_or(|p| p.lost) {
            return Err("that player is not in the game".into());
        }
        // Whoever has tapped something can't take that back any more.
        self.early = None;
        let snapshot = self.snapshot.take();
        if let Some(mut s) = snapshot {
            s.early = None;
            // Other things are possible then, and this is not the same number any more.
            let tried = self.history.get(s.history.len()).map(|i| *i as usize);
            let tried = s
                .pending
                .as_ref()
                .zip(tried)
                .and_then(|(d, i)| d.options.get(i).cloned());
            let tried = s.tried.take().or(tried);
            s.remove_player(player);
            // The snapshot was made when the acting player had priority.
            let acting = self.priority;
            if acting == player && s.result.is_none() {
                *self = *s;
                self.events.insert(0, Event::ActionTakenBack { player });
                return Ok(self.take_events());
            }
            s.tried = tried;
            self.snapshot = Some(s);
        }
        self.remove_player(player);
        if self.result.is_none() {
            if let Some(s) = &mut self.snapshot {
                s.events.clear();
            }
        }
        Ok(self.take_events())
    }

    /// Takes the player out and asks the open question again, if there still is one.
    fn remove_player(&mut self, player: PlayerId) {
        self.pending = None;
        self.lose(&[(player, LossReason::Conceded)]);
        self.advance(None);
    }

    /// Whether this player already passed since the last action.
    fn has_passed(&self, p: PlayerId) -> bool {
        let n = self.players.len();
        let before = (1..n).map(|i| self.seat_after(self.priority, n - i));
        let mut passed = before.filter(|q| !self.player(*q).lost).take(self.passes);
        passed.any(|q| q == p)
    }

    /// Takes out those who can do something instead of losing (rule 614.1a), and
    /// returns that as what comes next.
    pub(crate) fn saved(&self, losers: &mut Vec<(PlayerId, LossReason)>) -> Vec<Task> {
        let acts = |p| self.any_rule(p, |r| matches!(r.rule, PlayerRule::InsteadOfLosing(_)));
        let (saved, gone) = losers.iter().partition(|(p, _)| acts(*p));
        *losers = gone;
        let saved: Vec<(PlayerId, LossReason)> = saved;
        saved
            .into_iter()
            .map(|(p, reason)| Task::InsteadOfLosing(p, reason))
            .collect()
    }

    /// The player would lose. Several changes are up to them (rule 616.1).
    pub(crate) fn instead_of_losing(&mut self, p: PlayerId, reason: LossReason, answer: Option<Choice>) {
        let about = |r: &Ruled| match &r.rule {
            PlayerRule::InsteadOfLosing(i) => Some((r.clone(), i.clone())),
            _ => None,
        };
        let mut all: Vec<_> = self.look().rules_of(p).filter_map(about).collect();
        let options: Vec<Choice> = all.iter().map(|(r, _)| Choice::Object(r.source)).collect();
        let i = match answer {
            Some(c) => options.iter().position(|o| *o == c).unwrap_or(0),
            None if all.len() > 1 => {
                let instead = all.iter().map(|(_, i)| i.effects.clone()).collect();
                let kind = DecisionKind::InsteadOfLosing { instead };
                return self.ask(p, kind, options, Task::InsteadOfLosing(p, reason));
            }
            None if all.is_empty() => return self.lose(&[(p, reason)]),
            None => 0,
        };
        let (r, change) = all.swap_remove(i);
        if change.once {
            self.floating.retain(|f| Some(f.timestamp) != r.lasting);
            self.dirty = true;
        }
        let ctx = EffectCtx {
            that_player: Some(p),
            ..r.ctx()
        };
        let queue = change.effects.clone().into();
        // The creature that saves them has too much damage itself (rule 400.6).
        let dies = match self.is_dying(r.source) {
            Some(Dying::Destroyed) => self.ways_out(r.source, false).is_empty(),
            dies => dies.is_some(),
        };
        self.agenda
            .push(if dies && change.effects.contains(&Effect::Exile(Sel::This)) {
                Task::SlainAsWell { player: p, ctx, queue }
            } else {
                Task::Effects { ctx, queue }
            });
    }

    /// It can't be both exiled and put into a graveyard, so its controller says which
    /// (rule 400.6).
    pub(crate) fn slain_as_well(
        &mut self,
        player: PlayerId,
        ctx: EffectCtx,
        mut queue: VecDeque<Effect>,
        answer: Option<Choice>,
    ) {
        const DIES: &str = "put it into its owner's graveyard";
        let dies = Choice::Word(DIES.into());
        let Some(answer) = answer else {
            let kind = DecisionKind::InsteadOfGraveyard { object: ctx.source };
            let ways = vec![Choice::Word(EXILE.into()), dies];
            return self.ask(player, kind, ways, Task::SlainAsWell { player, ctx, queue });
        };
        if answer == dies {
            queue.retain(|e| *e != Effect::Exile(Sel::This));
        }
        self.agenda.push(Task::Effects { ctx, queue });
    }

    pub(crate) fn lose(&mut self, losers: &[(PlayerId, LossReason)]) {
        self.passes -= losers.iter().filter(|(p, _)| self.has_passed(*p)).count();
        // What triggers on it looks at the game with them in it.
        for (p, reason) in losers {
            self.emit(Event::PlayerLost {
                player: *p,
                reason: *reason,
            });
        }
        for (p, _) in losers {
            self.players[p.0 as usize].lost = true;
        }
        // Some abilities look at the opponents that are left.
        self.dirty = true;
        match self.living()[..] {
            [] => self.finish(GameResult::Draw),
            [w] => self.finish(GameResult::Won(w)),
            _ => losers.iter().for_each(|(p, _)| self.clear_away(*p)),
        }
    }

    /// Rule 800.4a: everything the player owns leaves with them.
    fn clear_away(&mut self, p: PlayerId) {
        let unplayed = self.unplayed(p);
        self.drop_tasks(p);
        self.dirty = true;
        self.refresh();
        self.show_agendas(&[p]);
        let owned = self.objects.values().filter(|o| goes_with(o, p));
        let owned: Vec<ObjectId> = owned.map(|o| o.id).collect();
        // Spells they gained control of go back.
        let taken = self
            .objects
            .values()
            .filter(|o| o.zone == Zone::Stack && o.controller == p);
        let taken = taken.filter_map(|o| Some((o.id, o.put_by.filter(|q| !self.player(*q).lost)?)));
        for (id, by_default) in taken.collect::<Vec<_>>() {
            self.take_from_stack(id, by_default);
        }
        // Spells they cast with cards of others go to exile, also unfinished ones.
        let on_stack = |o: &&Object| o.zone == Zone::Stack && o.owner != p && o.controller == p;
        let mut stray: Vec<ObjectId> = self.objects.values().filter(on_stack).map(|o| o.id).collect();
        self.stack
            .retain(|i| i.controller != p && !(i.is_spell() && owned.contains(&i.id)));
        self.waiting.retain(|w| w.controller != p);
        self.delayed.retain(|d| d.waiting.controller != p);
        self.permissions.retain(|x| x.player != p);
        self.masteries.retain(|m| m.of != p && m.by != p);
        // Effects that give them control end first. What is left was put onto
        // the battlefield under their control.
        self.floating
            .retain(|f| !(f.controller == p && f.gives.contains(&Modification::GainControl)));
        let theirs = |id: &&ObjectId| {
            let o = &self.objects[id];
            o.owner != p && o.controller == p && self.cache[id].controller == p
        };
        stray.extend(self.battlefield.iter().filter(theirs));
        self.phased_leave(p);
        for id in owned {
            self.remove_from_combat(id);
            self.let_go(id);
            let lki = self.last_known(id);
            self.lki.extend(lki);
            self.objects.remove(&id);
            self.battlefield.retain(|i| *i != id);
            self.exile.retain(|i| *i != id);
        }
        let pl = &mut self.players[p.0 as usize];
        pl.left_with = Some(unplayed);
        pl.library.clear();
        pl.hand.clear();
        pl.graveyard.clear();
        pl.command.clear();
        pl.outside.clear();
        self.dirty = true;
        self.refresh();
        self.move_objects(stray.into_iter().map(|id| Move::new(id, Zone::Exile)).collect());
        self.pass_titles_on(p);
        self.dirty = true;
        self.refresh();
    }

    /// Rule 800.4g: what a spell or ability of somebody else made the player
    /// choose, another player chooses. Its controller says who. Where everybody
    /// chooses something, the others just go on, and what a spell or ability of
    /// this player asked of others, nobody chooses any more.
    fn let_others_choose(&mut self, p: PlayerId) {
        let look = self.look();
        let gone = |o: &&Object| goes_with(o, p) || look.controller(o.id) == Some(p);
        let gone: Vec<ObjectId> = self.objects.values().filter(gone).map(|o| o.id).collect();
        // What is chosen is for the effects that come after it.
        let mut now = None;
        let mut each = false;
        let mut i = 0;
        while i < self.agenda.len() {
            let (player, by, source, alone) = match &self.agenda[i] {
                Task::Effects { ctx, .. } => {
                    now = Some(ctx.controller);
                    each = ctx.each;
                    i += 1;
                    continue;
                }
                Task::Select(s) => (s.player, Some(s.ctx.controller), s.ctx.source, !s.ctx.each),
                Task::Pile(x) => (x.player, now, x.source, !each),
                Task::Choosing(c) => {
                    let (player, source, alone) = (c.player, c.source, !(each || c.each));
                    let enters = self.arrival(source).map(|a| a.controller);
                    (player, enters.or(now), source, alone)
                }
                Task::InTheirPlace { by, source, .. } => (*by, Some(*by), *source, true),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let t = &mut self.agenda[i];
            let left = match t {
                _ if player != p => by != Some(p),
                _ if by == Some(p) || !alone => false,
                Task::Select(s) => s.without(p, &gone),
                Task::Pile(x) => x.without(&gone),
                _ => true,
            };
            match by {
                _ if !left => drop(self.agenda.remove(i)),
                Some(by) if player == p => {
                    let task = Box::new(std::mem::replace(t, Task::Priority));
                    *t = Task::InTheirPlace { by, source, task };
                    i += 1;
                }
                _ => i += 1,
            }
        }
    }

    /// Who makes the choice of a player who left. It was up to an opponent, so
    /// it goes to another one.
    pub(crate) fn in_their_place(
        &mut self,
        by: PlayerId,
        source: ObjectId,
        mut task: Box<Task>,
        answer: Option<Choice>,
    ) {
        let mut others = self.seats_from(by);
        others.retain(|q| *q != by);
        let other = match (answer, &others[..]) {
            (Some(Choice::Player(q)), _) => q,
            (_, [only]) => *only,
            _ => {
                let kind = DecisionKind::Choose {
                    source,
                    topic: Topic::Player,
                    flips: vec![],
                };
                let options = others.into_iter().map(Choice::Player).collect();
                return self.ask(by, kind, options, Task::InTheirPlace { by, source, task });
            }
        };
        match &mut *task {
            Task::Select(s) => s.player = other,
            Task::Pile(x) => x.player = other,
            Task::Choosing(c) => c.player = other,
            _ => {}
        }
        self.agenda.push(*task);
    }

    /// Removes what the player was doing or being asked from the agenda.
    fn drop_tasks(&mut self, p: PlayerId) {
        self.let_others_choose(p);
        let mut damage = false;
        for t in &mut self.agenda {
            let rest = match t {
                Task::Pick(x) if x.player == p => x.rest(),
                Task::Choosing(c) => {
                    c.options.retain(|o| *o != Choice::Player(p));
                    None
                }
                Task::HandOver(_, _, who) => {
                    who.retain(|q| *q != p);
                    None
                }
                Task::EnchantPlayer { options, .. } => {
                    options.retain(|o| *o != Choice::Player(p));
                    None
                }
                _ => None,
            };
            if let Some(rest) = rest {
                *t = rest;
            }
        }
        let gone = self.objects.values().filter(|o| goes_with(o, p));
        let gone: Vec<ObjectId> = gone.map(|o| o.id).collect();
        self.agenda.retain_mut(|t| match t {
            Task::Cast(c) => {
                c.without(p, &gone);
                c.controller() != p
            }
            Task::Payments(all) => {
                all.pay.retain(|c| c.controller() != p);
                all.dont.retain(|(q, _)| *q != p);
                let lack = |c: &mut Casting| c.chosen_among(&gone).is_some();
                let lack: Vec<Casting> = all.pay.extract_if(.., lack).collect();
                all.dont.extend(lack.into_iter().filter_map(Casting::unpaid));
                true
            }
            Task::May { player, ctx, .. } => *player != p && ctx.controller != p,
            Task::Effects { ctx, .. } | Task::ChooseMana { ctx, .. } => ctx.controller != p,
            Task::MixMana(m) => m.ctx.controller != p,
            Task::MayCast(o) => o.player != p,
            Task::Pick(x) => x.player != p,
            Task::Drawing(x) => x.player != p,
            Task::InsteadOfLosing(x, _) => *x != p,
            Task::SlainAsWell { player, .. } => *player != p,
            Task::OneByOne(x) => x.ctx.controller != p,
            Task::InYourOrder(x) => x.ctx.controller != p,
            Task::Choosing(c) => c.player != p && !c.options.is_empty(),
            Task::Rewording(r) => r.player != p,
            Task::Protector { player, .. } => *player != p,
            Task::Rolling(r) => r.leaves(p),
            Task::Flipping(f) => f.leaves(p),
            Task::Rerolling(t) => t.player != p,
            Task::Rolled(r) => r.player != p,
            Task::Select(s) => s.player != p,
            Task::Pile(x) => x.player != p,
            Task::Door(x) => x.player != p,
            Task::Proliferate(x) => x.player != p,
            Task::Taking(t) => t.player != p,
            Task::Sharing(s) => s.player != p,
            Task::OtherTokens { player, .. } => *player != p,
            Task::HandOver(_, q, _) | Task::Reselect(q, ..) | Task::JoinAttack(.., q) => *q != p,
            Task::DealDamage(e) => {
                e.ask_again();
                true
            }
            Task::Venture(v) => v.player != p,
            Task::BlockPiles(x) => x.player != p,
            Task::UseManaOf(q, _) => *q != p,
            Task::Enter(e) => {
                e.all.retain(|a| a.controller != p);
                true
            }
            Task::Shuffle(q) => *q != p,
            Task::NewTargets(t) => t.player != p,
            Task::Detour(open) => {
                open.retain(|(q, _)| *q != p);
                true
            }
            Task::WhichWay(open) => {
                open.retain(|w| w.player != p);
                true
            }
            Task::Merge { player, .. } => *player != p,
            Task::Blockers(players) => {
                players.retain(|q| *q != p);
                true
            }
            Task::Hands(h) => h.player != p,
            Task::Sticking(t) => t.player != p,
            Task::KeepStickers { owner, .. } => *owner != p,
            Task::OpenAttraction(player) | Task::Opened { player, .. } => *player != p,
            Task::CommanderColors(waiting) => {
                waiting.retain(|i| self.commanders[*i as usize].owner != p);
                true
            }
            Task::CircleColors(waiting) => {
                waiting.retain(|(q, _)| *q != p);
                true
            }
            Task::Companions(waiting) | Task::Conspiracies(waiting) => {
                waiting.retain(|q| *q != p);
                true
            }
            Task::Mulligans { waiting, again } => {
                waiting.retain(|q| *q != p);
                again.retain(|q| *q != p);
                true
            }
            Task::Voting(v) => v.leaves(p),
            Task::Opening(o) => {
                let waiting = o.waiting.iter().copied().filter(|q| *q != p).collect();
                if o.waiting.first() == Some(&p) {
                    *o = Opening::new(waiting);
                } else {
                    o.waiting = waiting;
                }
                true
            }
            Task::Damage(_) => {
                damage = true;
                false
            }
            _ => true,
        });
        if damage {
            // Assigned again, without the creatures that left.
            self.agenda.push(Task::AssignAgain);
        }
    }

    /// Rule 800.4m: effects that last until a turn of this player end when
    /// that turn would have begun.
    pub(crate) fn skip_turn_of(&mut self, p: PlayerId) {
        self.no_turn_to_phase_in(p);
        let turn = |d: &Duration| {
            matches!(
                d,
                Duration::YourNextTurn
                    | Duration::YourNextUpkeep
                    | Duration::EndOfYourNextUpkeep
                    | Duration::YourNextEndStep
                    | Duration::EndOfYourNextTurn
                    | Duration::EndOfCombatOnYourNextTurn
            )
        };
        let theirs = |d: &Duration| match d {
            Duration::NextTurnOf(s) | Duration::EndOfNextTurnOf(s) | Duration::UntapStepOf(s) | Duration::TurnOf(s) => {
                **s == Sel::These(vec![Target::Player(p)])
            }
            _ => false,
        };
        self.floating
            .retain(|f: &FloatingEffect| !(f.controller == p && turn(&f.until) || theirs(&f.until)));
        self.dirty = true;
    }

    /// Rule 800.4c: permanents that would come under the control of somebody
    /// who left the game are exiled.
    pub(crate) fn exile_what_nobody_controls(&mut self) -> bool {
        let gone = |id: &&ObjectId| self.player(self.cache[id].controller).lost;
        let ids: Vec<ObjectId> = self.battlefield.iter().filter(gone).copied().collect();
        let any = !ids.is_empty();
        self.move_objects(ids.into_iter().map(|id| Move::new(id, Zone::Exile)).collect());
        any
    }
}
