//! A game within a game (rule 730). It is a whole `Game` of its own, and as
//! long as it is played the outer one only passes questions and answers on.
//!
//! Object numbers are never used in both, so that a name can be looked up
//! wherever something is. What is simplified: cards of the main game other
//! than the sideboard can't be brought into it, and nobody reveals a companion
//! or puts anything at stake.

use crate::attractions::Attraction;
use crate::card::Effect;
use crate::commander::{BoundFor, Commander};
use crate::effects::EffectCtx;
use crate::event::*;
use crate::game::*;
use crate::types::*;

impl Game {
    /// The game that is played right now: this one, or the innermost subgame.
    pub fn innermost(&self) -> &Game {
        self.subgame.as_ref().map_or(self, |g| g.innermost())
    }

    /// Everybody plays with their library as their deck (rule 730.2).
    pub(crate) fn begin_subgame(&mut self) {
        let config = GameConfig {
            first_player: None,
            ante: false,
            ..self.config.clone()
        };
        let mut g = Game::blank(self.db.clone(), config, self.used.clone(), self.rng.next_u64());
        g.next_id = self.next_id;
        for pl in &self.players {
            g.players.push(Player {
                lost: pl.lost,
                endless: pl.endless.clone(),
                attractions: pl.attractions.clone(),
                sheets: pl.sheets.clone(),
                ..Player::new(pl.id, g.config.starting_life)
            });
            if pl.lost {
                continue;
            }
            for (zone, ids) in [(Zone::Library, &pl.library), (Zone::Outside, &pl.outside)] {
                for id in ids.iter().filter(|id| pl.companion != Some(**id)) {
                    let new = g.new_object(self.objects[id].card.front(), pl.id, zone);
                    g.zone_list(zone, pl.id).unwrap().push(new);
                    self.take_commander_along(*id, &mut g, new);
                }
            }
            for id in pl.command.iter().filter(|id| self.objects[id].commander.is_some()) {
                let new = g.new_object(self.objects[id].card.front(), pl.id, Zone::Command);
                g.players[pl.id.0 as usize].command.push(new);
                self.take_commander_along(*id, &mut g, new);
            }
        }
        let players = self.living();
        let first = players[self.rng.below(players.len())];
        (g.active, g.regular, g.first) = (first, first, first);
        self.events.push(Event::SubgameBegan);
        g.events.push(Event::GameStarted { first });
        g.agenda.push(Task::Deal);
        g.advance(None);
        (self.snapshot, self.early) = (None, None);
        self.subgame = Some(Box::new(g));
        self.look_into_subgame();
    }

    /// Rule 728: a new game with the same players and cards begins at once.
    /// What is exiled and in `leaving` stays there.
    pub(crate) fn restart(&mut self, by: PlayerId, leaving: Vec<ObjectId>, then: Vec<Effect>) {
        let config = GameConfig {
            first_player: Some(by),
            ..self.config.clone()
        };
        let mut g = Game::blank(self.db.clone(), config, self.used.clone(), self.rng.next_u64());
        g.next_id = self.next_id;
        for pl in &self.players {
            g.players.push(Player {
                lost: pl.lost,
                endless: pl.endless.clone(),
                attractions: pl.attractions.clone(),
                sheets: pl.sheets.clone(),
                drafted: pl.drafted.clone(),
                left_with: pl.left_with.clone(),
                ..Player::new(pl.id, g.config.starting_life)
            });
        }
        let mut left = vec![];
        for o in self.objects.values().filter(|o| !self.players[o.owner.0 as usize].lost) {
            let p = o.owner;
            if self.is_attraction_card(o) {
                let lights = o.lights.clone();
                g.players[p.0 as usize]
                    .attractions
                    .push(Attraction { card: o.card, lights });
                continue;
            }
            let cards = match o.real_cards() {
                cards if !cards.is_empty() => cards,
                _ if o.token || o.card.is_built_in() => continue,
                _ => vec![(o.card.front(), o.commander)],
            };
            for (card, commander) in cards {
                let zone = match o.zone {
                    Zone::Exile if leaving.contains(&o.id) => Zone::Exile,
                    _ if commander.is_some() => Zone::Command,
                    Zone::Outside => Zone::Outside,
                    _ if self.db.card(card).is(CardType::Conspiracy) => Zone::Command,
                    _ => Zone::Library,
                };
                let new = g.new_object(card, p, zone);
                g.zone_list(zone, p).unwrap().push(new);
                if let Some(c) = commander {
                    self.make_commander_again(c, &mut g, new);
                }
                if zone == Zone::Exile {
                    left.push(new);
                }
            }
        }
        (g.active, g.regular, g.first) = (by, by, by);
        if !then.is_empty() {
            let ctx = EffectCtx {
                those: left,
                did: true,
                ..EffectCtx::new(ObjectId(0), by)
            };
            let queue = then.into();
            g.after_restart = Some(Box::new(Task::Effects { ctx, queue }));
        }
        g.events = std::mem::take(&mut self.events);
        g.events.push(Event::GameRestarted { by });
        g.events.push(Event::GameStarted { first: by });
        g.history = std::mem::take(&mut self.history);
        g.agenda.push(Task::Deal);
        *self = g;
    }

    /// The card of a commander is one in the subgame as well.
    fn take_commander_along(&self, old: ObjectId, g: &mut Game, new: ObjectId) {
        if let Some(c) = self.objects[&old].commander {
            self.make_commander_again(c, g, new);
        }
    }

    fn make_commander_again(&self, c: u8, g: &mut Game, new: ObjectId) {
        let c = &self.commanders[c as usize];
        let o = g.objects.get_mut(&new).unwrap();
        o.commander = Some(g.commanders.len() as u8);
        o.chosen = c.chosen();
        let mut same = Commander::new(c.card, c.owner, new, self.players.len());
        same.color = c.color;
        g.commanders.push(same);
    }

    /// Whoever is asked there is asked here. Once it is over, this game goes on.
    fn look_into_subgame(&mut self) {
        let Some(g) = &mut self.subgame else { return };
        let events = g.take_events();
        let over = |e: &Event| matches!(e, Event::GameOver { .. });
        self.events.extend(events.into_iter().filter(|e| !over(e)));
        self.pending = g.pending.clone();
        // Also when something there was taken back.
        self.next_id = g.next_id;
        if g.result.is_some() {
            self.end_subgame();
        }
    }

    pub(crate) fn choose_in_subgame(&mut self, index: usize) -> Result<Vec<Event>, String> {
        let g = self.subgame.as_mut().expect("there is one");
        let events = g.choose(index)?;
        self.history.push(index as u32);
        Ok(self.after_subgame_events(events))
    }

    fn after_subgame_events(&mut self, events: Vec<Event>) -> Vec<Event> {
        let g = self.subgame.as_mut().expect("there is one");
        g.events.splice(0..0, events);
        self.look_into_subgame();
        self.advance(None);
        self.take_events()
    }

    pub(crate) fn take_back_in_subgame(&mut self) -> Result<Vec<Event>, String> {
        let g = self.subgame.as_mut().expect("there is one");
        let before = g.history.len();
        let events = g.take_back()?;
        let undone = before - g.history.len();
        self.history.truncate(self.history.len() - undone);
        Ok(self.after_subgame_events(events))
    }

    pub(crate) fn concede_subgame(&mut self, player: PlayerId) -> Result<Vec<Event>, String> {
        let g = self.subgame.as_mut().expect("there is one");
        let events = g.concede(player)?;
        Ok(self.after_subgame_events(events))
    }

    /// All cards go back into the libraries (rule 730.5), and commanders that
    /// are in the command zone stay there (rule 730.5c). `last` is who didn't win.
    fn end_subgame(&mut self) {
        let g = self.subgame.take().expect("there is one");
        self.pending = None;
        let winner = match g.result {
            Some(GameResult::Won(p)) => Some(p),
            _ => None,
        };
        let players = self.living();
        // Who lost it while others went on took everything with them. Those
        // cards are still here, where they were before.
        let left = |p: &PlayerId| !g.objects.values().any(|o| o.owner == *p);
        for &p in players.iter().filter(|p| !left(p)) {
            for id in std::mem::take(&mut self.players[p.0 as usize].library) {
                self.objects.remove(&id);
            }
            let attractions = &mut self.players[p.0 as usize].attractions;
            self.rng.shuffle(attractions);
            // What was brought into the subgame isn't outside any more.
            let mut left: Vec<CardId> = g.player(p).outside.iter().map(|id| g.objects[id].card).collect();
            for id in self.player(p).outside.clone() {
                let card = self.objects[&id].card.front();
                let at = left.iter().position(|c| c.front() == card);
                match at {
                    Some(i) => drop(left.swap_remove(i)),
                    None if self.player(p).companion == Some(id) => {}
                    None => {
                        self.objects.remove(&id);
                        self.players[p.0 as usize].outside.retain(|x| *x != id);
                    }
                }
            }
        }
        // The commanders of this game, by their number in the other one.
        let mut numbers: Vec<usize> = vec![];
        for c in &g.commanders {
            let same = |(i, x): &(usize, &Commander)| x.card == c.card && x.owner == c.owner && !numbers.contains(i);
            let it = self.commanders.iter().enumerate().find(same);
            numbers.push(it.expect("it was one before").0);
        }
        let phased = g.phased.iter().map(|x| &x.object);
        let mut asks = vec![];
        for o in g.objects.values().chain(phased) {
            if o.zone == Zone::Outside || o.copy_of_a_card() || g.is_attraction_card(o) {
                continue;
            }
            let cards = match &o.made_of[..] {
                [] if o.token || o.card.is_built_in() => vec![],
                [] => vec![(o.card, o.commander)],
                _ => o.real_cards(),
            };
            for (card, commander) in cards {
                let commander = commander.map(|c| numbers[c as usize]);
                if o.zone == Zone::Command && commander.is_none() {
                    continue;
                }
                let Some(i) = commander else {
                    let id = self.new_object(card.front(), o.owner, Zone::Library);
                    self.players[o.owner.0 as usize].library.push(id);
                    continue;
                };
                // It would go to the library, or wait for its owner's choice.
                let old = self.commanders[i].object;
                self.players[o.owner.0 as usize].command.retain(|x| *x != old);
                self.objects.remove(&old);
                let id = self.new_object(card.front(), o.owner, Zone::Command);
                self.players[o.owner.0 as usize].command.push(id);
                let new = self.objects.get_mut(&id).unwrap();
                new.commander = Some(i as u8);
                new.chosen = self.commanders[i].chosen();
                self.commanders[i].object = id;
                if o.zone != Zone::Command {
                    self.commanders[i].bound_for = Some(BoundFor {
                        to: Zone::Library,
                        bottom: false,
                        shuffled: true,
                    });
                    asks.push(Task::CommandZone {
                        object: id,
                        to: Zone::Library,
                        instead: false,
                    });
                }
            }
        }
        self.dirty = true;
        players.iter().for_each(|p| self.shuffle(*p));
        self.events.push(Event::SubgameEnded { winner });
        let others = players.into_iter().filter(|p| Some(*p) != winner);
        self.set_last(others.map(Target::Player).collect());
        self.agenda.extend(asks);
    }
}
