//! What the rules keep track of for players and for the game: the monarch and
//! the initiative (rules 726, 727), dungeons (309, 701.49), the Ring (701.54),
//! speed (702.179), the city's blessing (702.131), and day and night (732).
//!
//! Abilities that come with these are in `builtin.json`. The game puts them
//! into the command zone, where they work like an emblem. Dungeons are cards
//! with `rooms`.

use crate::builtin;
use crate::card::*;
use crate::chars::Characteristics;
use crate::decision::*;
use crate::effects::{Pick, PickThen};
use crate::event::Event;
use crate::game::*;
use crate::history::Past;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What the rules remember about a player beside life and counters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<Title>,
    /// From 0 to 4, which is the maximum.
    pub speed: u32,
    /// How often the Ring tempted this player.
    pub temptations: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring_bearer: Option<ObjectId>,
    /// The dungeon card in the command zone and the room with the marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dungeon: Option<(ObjectId, usize)>,
    /// Dungeons that were completed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub completed: Vec<CardId>,
}

pub(crate) fn is_ordinary(s: &Status) -> bool {
    *s == Status::default()
}

/// A player who ventures into a dungeon and picks a room or a dungeon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Venturing {
    pub player: PlayerId,
    /// Only a dungeon of this kind can be entered.
    pub into: Option<String>,
}

pub(crate) const MAX_SPEED: u32 = 4;

impl Player {
    pub fn has_title(&self, t: Title) -> bool {
        self.status.titles.contains(&t)
    }
}

impl Game {
    pub(crate) fn titles_now(&self) -> Vec<(PlayerId, Title)> {
        let of = |p: &Player| p.status.titles.iter().map(|t| (p.id, *t)).collect::<Vec<_>>();
        self.players.iter().flat_map(of).collect()
    }

    fn status(&mut self, p: PlayerId) -> &mut Status {
        self.dirty = true;
        &mut self.players[p.0 as usize].status
    }

    // ---- Abilities that the rules bring along ----

    fn rule_card(&self, p: PlayerId, card: CardId) -> Option<ObjectId> {
        let all = self.player(p).command.iter().copied();
        all.into_iter().find(|id| self.objects[id].card == card)
    }

    /// Unless it is there already.
    pub(crate) fn add_rule_card(&mut self, p: PlayerId, card: CardId) {
        if self.rule_card(p, card).is_none() {
            self.make_emblem(p, card, vec![], String::new());
        }
    }

    pub(crate) fn leave_command_zone(&mut self, id: ObjectId) {
        let lki = self.last_known(id);
        self.lki.extend(lki);
        if let Some(o) = self.objects.remove(&id) {
            self.players[o.owner.0 as usize].command.retain(|i| *i != id);
        }
        self.dirty = true;
    }

    // ---- Monarch, initiative, the city's blessing ----

    pub(crate) fn gain_title(&mut self, p: PlayerId, title: Title) {
        let has = self.player(p).has_title(title);
        // Taking the initiative again still leads into the dungeon (rule 727.2).
        let never = self.has_rule(p, &PlayerRule::CantGainTitle(title));
        if self.player(p).lost || never || has && title != Title::Initiative {
            return;
        }
        let card = match title {
            Title::Monarch => Some(builtin::MONARCH),
            Title::Initiative => Some(builtin::INITIATIVE),
            Title::CitysBlessing | Title::EnduringStory => None,
        };
        if !has {
            if let Some(card) = card {
                self.lose_title(title, card);
                self.add_rule_card(p, card);
            }
            self.status(p).titles.push(title);
        }
        self.refresh();
        self.emit(Event::TitleGained { player: p, title });
    }

    /// Only one player has it at a time.
    fn lose_title(&mut self, title: Title, card: CardId) {
        for i in 0..self.players.len() {
            let p = PlayerId(i as u8);
            if self.player(p).has_title(title) {
                self.status(p).titles.retain(|t| *t != title);
                let there = self.rule_card(p, card);
                there.into_iter().for_each(|id| self.leave_command_zone(id));
            }
        }
    }

    /// When the player leaves the game, the active player gets them, or the
    /// next one in turn order (rules 726.4, 727.4).
    pub(crate) fn pass_titles_on(&mut self, left: PlayerId) {
        let titles = std::mem::take(&mut self.status(left).titles);
        *self.status(left) = Status::default();
        let heir = match self.player(self.active).lost {
            true => self.next_player(self.active),
            false => self.active,
        };
        for t in titles.into_iter().filter(|t| !t.for_good()) {
            self.gain_title(heir, t);
        }
    }

    // ---- The Ring ----

    /// Rule 701.54a: the emblem gets better, and then the player chooses a
    /// Ring-bearer.
    pub(crate) fn tempt(&mut self, p: PlayerId) {
        if self.player(p).lost {
            return;
        }
        self.status(p).temptations += 1;
        let level = self.player(p).status.temptations.min(4) - 1;
        let before = (0..4).find_map(|n| self.rule_card(p, builtin::ring(n)));
        match before.and_then(|id| self.objects.get_mut(&id)) {
            Some(o) => o.card = builtin::ring(level),
            None => self.add_rule_card(p, builtin::ring(0)),
        }
        self.refresh();
        let creatures = self.controlled_by(p).filter(|id| self.cache[id].is_creature());
        let creatures: Vec<ObjectId> = creatures.collect();
        if creatures.is_empty() {
            return self.tempted(p, None);
        }
        let kind = DecisionKind::RingBearer;
        self.agenda
            .push(Task::Pick(Pick::new(p, kind, creatures, 1, 1, PickThen::RingBearer)));
    }

    pub(crate) fn tempted(&mut self, player: PlayerId, bearer: Option<ObjectId>) {
        if bearer.is_some() {
            self.status(player).ring_bearer = bearer;
            self.refresh();
        }
        self.emit(Event::RingTempted { player, bearer });
    }

    // ---- Dungeons ----

    pub(crate) fn rooms(&self, dungeon: ObjectId) -> &[Room] {
        &self.db.card(self.objects[&dungeon].card).rooms
    }

    /// Rule 701.49. The marker moves on, or the player begins a new dungeon.
    pub(crate) fn venture(&mut self, v: Venturing, answer: Option<Choice>) {
        let p = v.player;
        let so_far = |e: &&Arc<Past>| matches!(e.event, Event::Ventured { player, .. } if player == p);
        let limits = self.look().rules_of(p).filter_map(|r| match r.rule {
            PlayerRule::VentureLimit(n) => Some(n as usize),
            _ => None,
        });
        let full = limits
            .min()
            .is_some_and(|n| self.this_turn.iter().filter(so_far).count() >= n);
        if self.player(p).lost || full && answer.is_none() {
            return;
        }
        if let Some((id, room)) = self.player(p).status.dungeon {
            if self.rooms(id)[room].next.is_empty() {
                self.complete_dungeon(p);
            }
        }
        let at = self.player(p).status.dungeon;
        let options: Vec<String> = match at {
            Some((id, room)) => {
                let rooms = self.rooms(id);
                rooms[room].next.iter().map(|i| rooms[*i].name.clone()).collect()
            }
            None => {
                let all = self.db.dungeons().iter().map(|id| self.db.card(*id));
                let fits = |d: &&Arc<CardDef>| d.subtypes == v.into.as_slice();
                all.filter(fits).map(|d| d.name.clone()).collect()
            }
        };
        let at_most_one = options.len() < 2;
        let picked = match answer {
            Some(Choice::Word(w)) => Some(w),
            _ if at_most_one => options.first().cloned(),
            _ => {
                let kind = DecisionKind::Venture { enter: at.is_none() };
                let options = options.into_iter().map(Choice::Word).collect();
                return self.ask(p, kind, options, Task::Venture(v));
            }
        };
        let Some(name) = picked else { return };
        let (dungeon, room) = match at {
            Some((id, _)) => {
                let found = self.rooms(id).iter().position(|r| r.name == name);
                (id, found.expect("it was offered"))
            }
            None => {
                let card = self.db.find(&name).expect("it was offered");
                let id = self.new_object(card, p, Zone::Command);
                self.players[p.0 as usize].command.push(id);
                (id, 0)
            }
        };
        self.status(p).dungeon = Some((dungeon, room));
        self.refresh();
        self.emit(Event::Ventured {
            player: p,
            dungeon,
            room,
        });
    }

    fn complete_dungeon(&mut self, player: PlayerId) {
        let Some((id, _)) = self.status(player).dungeon.take() else {
            return;
        };
        let card = self.objects[&id].card;
        self.leave_command_zone(id);
        self.status(player).completed.push(card);
        self.refresh();
        self.emit(Event::DungeonCompleted { player, card });
    }

    // ---- Speed ----

    pub(crate) fn speed_up(&mut self, player: PlayerId) {
        if self.player(player).lost || self.player(player).status.speed >= MAX_SPEED {
            return;
        }
        self.status(player).speed += 1;
        self.add_rule_card(player, builtin::SPEED);
        self.refresh();
        let speed = self.player(player).status.speed;
        self.emit(Event::SpeedChanged { player, speed });
    }

    pub(crate) fn slow_down(&mut self, player: PlayerId) {
        if self.player(player).lost || self.player(player).status.speed <= 1 {
            return;
        }
        self.status(player).speed -= 1;
        self.refresh();
        let speed = self.player(player).status.speed;
        self.emit(Event::SpeedChanged { player, speed });
    }

    // ---- Day and night ----

    pub(crate) fn set_time(&mut self, now: DayTime) {
        let was = self.time;
        if was == Some(now) {
            return;
        }
        self.time = Some(now);
        self.dirty = true;
        self.refresh();
        self.begin_batch();
        self.emit(Event::TimeChanged { now, was });
        self.follow_the_sun();
    }

    /// Permanents with daybound or nightbound turn over (rule 702.145).
    fn follow_the_sun(&mut self) {
        let wrong = match self.time {
            Some(DayTime::Day) => (Keyword::Nightbound, 1),
            Some(DayTime::Night) => (Keyword::Daybound, 0),
            None => return,
        };
        let turns = |id: &ObjectId| self.objects[id].side == wrong.1 && self.cache[id].has(&wrong.0);
        let all: Vec<ObjectId> = self.battlefield.iter().copied().filter(turns).collect();
        all.into_iter().for_each(|id| self.transform(id));
    }

    /// Rule 732.2a: whether it changes depends on what was cast in the turn before.
    pub(crate) fn time_goes_by(&mut self) {
        match (self.time, self.cast_last_turn) {
            (Some(DayTime::Day), 0) if self.turn > 1 => self.set_time(DayTime::Night),
            (Some(DayTime::Night), 2..) => self.set_time(DayTime::Day),
            _ => {}
        }
    }

    // ---- All the time ----

    /// What follows from the permanents that are there. Not a state-based
    /// action in the rules, but nothing can happen in between.
    pub(crate) fn keep_statuses(&mut self) {
        for i in 0..self.players.len() {
            let p = PlayerId(i as u8);
            if self.player(p).lost {
                continue;
            }
            let bearer = self.player(p).status.ring_bearer;
            let theirs = |id: &ObjectId| self.cache.get(id).is_some_and(|c| c.controller == p);
            if bearer.is_some_and(|id| !theirs(&id)) {
                self.status(p).ring_bearer = None;
                self.refresh();
            }
            let has = |g: &Game, k: Keyword| g.controlled_by(p).any(|id| g.cache[&id].has(&k));
            if self.player(p).status.speed == 0 && has(self, Keyword::StartYourEngines) {
                self.speed_up(p);
            }
        }
        self.bless();
        self.keep_time();
        self.forget_sectors();
    }

    /// Whoever controls ten permanents gets the city's blessing, any time, and
    /// whoever controls three historic ones an enduring story. Nothing triggers
    /// before that (rules 702.131b, 702.131d).
    pub(crate) fn bless(&mut self) {
        let historic = |c: &Characteristics| {
            c.types.contains(&CardType::Artifact)
                || c.supertypes.contains(&Supertype::Legendary)
                || c.subtypes.contains("Saga")
        };
        let ways = [
            (Keyword::Ascend, 10, Title::CitysBlessing),
            (Keyword::Storied, 3, Title::EnduringStory),
        ];
        if !self
            .cache
            .values()
            .any(|c| ways.iter().any(|(keyword, ..)| c.has(keyword)))
        {
            return;
        }
        for (i, (keyword, number, title)) in (0..self.players.len()).flat_map(|i| ways.iter().map(move |w| (i, w))) {
            let p = PlayerId(i as u8);
            if self.player(p).lost || self.player(p).has_title(*title) {
                continue;
            }
            let mine = || self.controlled_by(p).map(|id| &self.cache[&id]);
            let counts = mine().filter(|c| *title == Title::CitysBlessing || historic(c));
            if mine().any(|c| c.has(keyword)) && counts.count() >= *number {
                self.gain_title(p, *title);
            }
        }
    }

    /// Day or night begins with the first permanent that needs it, and what is
    /// on the wrong side turns over. This too happens any time (rules 702.145c,
    /// 702.145d, 702.145f, 702.145g).
    pub(crate) fn keep_time(&mut self) {
        if self.time.is_none() {
            let bound = |k: Keyword| self.cache.values().any(|c| c.has(&k));
            if bound(Keyword::Daybound) {
                self.set_time(DayTime::Day);
            } else if bound(Keyword::Nightbound) {
                self.set_time(DayTime::Night);
            }
        }
        self.follow_the_sun();
    }

    /// Rule 704.5t: a dungeon is completed once its last room has done what it does.
    pub(crate) fn finish_dungeons(&mut self) -> bool {
        let mut any = false;
        for i in 0..self.players.len() {
            let p = PlayerId(i as u8);
            let Some((id, room)) = self.player(p).status.dungeon else {
                continue;
            };
            let busy = self.waiting.iter().any(|w| w.ctx.source == id) || self.stack.iter().any(|i| i.source == id);
            if self.rooms(id)[room].next.is_empty() && !busy {
                self.complete_dungeon(p);
                any = true;
            }
        }
        any
    }
}
