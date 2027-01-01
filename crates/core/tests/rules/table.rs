//! A test table: players with chosen hands and battlefields, and
//! short commands to play. It only uses the public interface of the engine.

use rules_core::*;
use serde_json::{json, Value as Json};
use std::sync::Arc;

pub const A: PlayerId = PlayerId(0);
pub const B: PlayerId = PlayerId(1);
pub const C: PlayerId = PlayerId(2);
pub const D: PlayerId = PlayerId(3);

/// Fills up hands and libraries. A land without abilities.
const PEBBLE: &str = "Pebble";

// ---- Cards ----

/// A free permanent or spell from its JSON fields.
pub fn card(name: &str, fields: Json) -> Json {
    let mut c = json!({"name": name, "cost": "{0}"});
    c.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    c
}

pub fn creature(name: &str, power: i32, toughness: i32) -> Json {
    card(
        name,
        json!({"types": ["creature"], "power": power, "toughness": toughness}),
    )
}

/// Adds or replaces fields.
pub fn with(mut c: Json, fields: Json) -> Json {
    c.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    c
}

pub fn keywords(c: Json, list: &[&str]) -> Json {
    with(c, json!({ "keywords": list }))
}

/// A free instant with one entry in `targets` per kind.
pub fn instant(name: &str, targets: &[Json], effects: Json) -> Json {
    let targets: Vec<Json> = targets.iter().map(|t| json!({ "what": t })).collect();
    card(
        name,
        json!({"types": ["instant"], "spell": {"targets": targets, "effects": effects}}),
    )
}

pub fn a_creature() -> Json {
    json!({"permanent": {"type": "creature"}})
}

/// A triggered ability without targets.
pub fn trigger(when: Json, effects: Json) -> Json {
    json!({"triggered": {"when": when, "do": {"effects": effects}}})
}

/// An artifact that taps for mana.
pub fn mana_rock(name: &str, mana: &str) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": [mana]}}]}}}
        ]}),
    )
}

/// An enchantment whose controller gains 1 life each time this happens.
pub fn watcher(name: &str, when: Json) -> Json {
    let gain = trigger(when, json!([{"gain_life": {"amount": 1}}]));
    card(name, json!({"types": ["enchantment"], "abilities": [gain]}))
}

// ---- Setting up ----

pub struct Setup {
    cards: Vec<Json>,
    seats: Vec<SeatSetup>,
    config: GameConfig,
}

/// Starts describing a position. It begins in player A's first main phase of
/// turn 1, and nothing on the battlefield is summoning sick.
pub fn game(cards: Vec<Json>) -> Setup {
    let seat = SeatSetup {
        library: vec![PEBBLE.into(); 10],
        ..Default::default()
    };
    Setup {
        cards,
        seats: vec![seat; 2],
        config: GameConfig::default(),
    }
}

impl Setup {
    /// More than the usual two players.
    pub fn players(mut self, n: usize) -> Self {
        let seat = self.seats[1].clone();
        self.seats.resize(n, seat);
        self
    }
    /// Puts commanders into the command zone.
    pub fn commanders(mut self, p: PlayerId, names: &[&str]) -> Self {
        self.seat(p).commanders = names.iter().map(|n| n.to_string()).collect();
        self
    }
    /// Puts these on top of the library, the first one at the very top.
    pub fn on_top(mut self, p: PlayerId, names: &[&str]) -> Self {
        let library = &mut self.seat(p).library;
        library.splice(0..0, names.iter().map(|n| n.to_string()));
        self
    }
    pub fn seat(&mut self, p: PlayerId) -> &mut SeatSetup {
        &mut self.seats[p.0 as usize]
    }
    pub fn field(mut self, p: PlayerId, names: &[&str]) -> Self {
        self.seat(p).battlefield = names.iter().map(|n| n.to_string()).collect();
        self
    }
    pub fn hand(mut self, p: PlayerId, names: &[&str]) -> Self {
        self.seat(p).hand = names.iter().map(|n| n.to_string()).collect();
        self
    }
    pub fn library_size(mut self, p: PlayerId, n: usize) -> Self {
        self.seat(p).library = vec![PEBBLE.into(); n];
        self
    }
    pub fn life(mut self, p: PlayerId, n: i32) -> Self {
        self.seat(p).life = Some(n);
        self
    }

    /// Other numbers than usual.
    pub fn config(mut self, config: GameConfig) -> Self {
        self.config = config;
        self
    }

    pub fn db(&self) -> Arc<CardDb> {
        let mut db = CardDb::new();
        let pebble = json!({"name": PEBBLE, "types": ["land"]});
        for c in std::iter::once(&pebble).chain(&self.cards) {
            let def: CardDef = serde_json::from_value(c.clone()).unwrap_or_else(|e| panic!("{e}: {c}"));
            db.add(def).unwrap();
        }
        Arc::new(db)
    }

    pub fn start(self) -> Table {
        self.start_with(1)
    }
    /// With another seed, so that chance has other results.
    pub fn start_with(self, seed: u64) -> Table {
        let mut game = Game::from_position(self.db(), self.config, &self.seats, seed).unwrap();
        game.take_events();
        Table { game, log: vec![] }
    }
}

/// A whole game from its opening hands. Both decks are 40 lands without abilities.
pub fn game_from_the_start() -> Table {
    let deck = vec![(PEBBLE.to_string(), 40)];
    let config = GameConfig {
        first_player: Some(A),
        ..Default::default()
    };
    let game = Game::new(game(vec![]).db(), config, &[deck.clone(), deck], 1).unwrap();
    let mut t = Table { game, log: vec![] };
    t.submit(Choice::Keep);
    t.submit(Choice::Keep);
    t
}

// ---- Playing ----

#[derive(Clone)]
pub struct Table {
    pub game: Game,
    /// Everything that happened since the test began.
    pub log: Vec<Event>,
}

impl Table {
    pub fn kind(&self) -> &DecisionKind {
        &self.game.decision().expect("the game is over").kind
    }
    pub fn options(&self) -> &[Choice] {
        &self.game.decision().expect("the game is over").options
    }
    /// The player whose decision it is, even if somebody else makes it.
    pub fn player_to_act(&self) -> PlayerId {
        self.game.decision().expect("the game is over").whose()
    }
    /// Who makes the decision.
    pub fn asked_player(&self) -> PlayerId {
        self.game.decision().expect("the game is over").player
    }

    pub fn submit(&mut self, c: Choice) {
        match self.game.submit(&c) {
            Ok(events) => self.log.extend(events),
            Err(e) => panic!("{e}: {c:?}\nasked: {:?}", self.game.decision()),
        }
    }

    pub fn pass(&mut self) {
        self.submit(Choice::Pass);
    }

    pub fn has_priority(&self) -> bool {
        self.game.decision().is_some_and(|d| d.kind == DecisionKind::Priority)
    }

    /// Passes until `p` has priority, without letting anything resolve.
    pub fn give_priority(&mut self, p: PlayerId) {
        assert!(self.has_priority(), "asked: {:?}", self.game.decision());
        while self.player_to_act() != p {
            let step = self.game.step();
            let stack = self.game.stack().len();
            self.pass();
            assert!(
                self.has_priority() && self.game.step() == step && self.game.stack().len() == stack,
                "{p} cannot get priority here"
            );
        }
    }

    /// Announces a spell from hand and pays for it. It stays on the stack.
    pub fn cast(&mut self, p: PlayerId, name: &str, targets: &[Target]) {
        self.give_priority(p);
        let id = self.in_hand(p, name);
        self.submit(Choice::Cast(id));
        self.announce(targets);
    }

    /// Announces a commander from the command zone and pays for it.
    pub fn cast_commander(&mut self, p: PlayerId, name: &str) {
        self.give_priority(p);
        let id = self.in_command(p, name).expect("it is in the command zone");
        self.submit(Choice::Cast(id));
        self.announce(&[]);
    }

    /// The player gives up.
    pub fn leave(&mut self, p: PlayerId) {
        let events = self.game.concede(p).unwrap();
        self.log.extend(events);
    }

    /// What is being asked, by the name of the decision.
    pub fn asked(&self) -> String {
        match serde_json::to_value(self.kind()).unwrap() {
            Json::Object(o) => o.keys().next().unwrap().clone(),
            name => name.as_str().unwrap().into(),
        }
    }

    /// The options to activate `name`'s abilities, for the player with priority.
    pub fn activations(&self, name: &str) -> Vec<Choice> {
        self.activations_of(self.on_field(name))
    }
    pub fn activations_of(&self, id: ObjectId) -> Vec<Choice> {
        let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if *object == id);
        self.options().iter().filter(of).cloned().collect()
    }

    /// Activates the only usable non-mana ability of a permanent.
    pub fn activate(&mut self, p: PlayerId, name: &str, targets: &[Target]) {
        self.give_priority(p);
        let found = self.activations(name);
        assert_eq!(found.len(), 1, "usable abilities of {name}");
        self.submit(found[0].clone());
        self.announce(targets);
    }

    /// Answers target and payment questions until the spell or ability is on the stack.
    pub fn announce(&mut self, targets: &[Target]) {
        let mut targets = targets.iter();
        while let Some(d) = self.game.decision() {
            let c = match d.kind {
                DecisionKind::ChooseTarget { .. } => targets.next().map_or(Choice::Done, |t| Choice::Target(*t)),
                DecisionKind::PayMana { .. } => Choice::AutoPay,
                _ => break,
            };
            self.submit(c);
        }
        assert!(targets.next().is_none(), "too many targets given");
    }

    /// Answers with the first option until somebody has priority again.
    pub fn whatever(&mut self) {
        while !self.has_priority() {
            self.submit(self.options()[0].clone());
        }
    }

    /// The ways to cast this card right now, as (face, way).
    pub fn ways(&self, name: &str) -> Vec<(String, String)> {
        let view = self.game.view(self.player_to_act());
        let all = view.casting.iter().filter(|w| self.game.name(w.object) == name);
        all.map(|w| (self.face(w), w.by.clone())).collect()
    }
    fn face(&self, w: &CastOption) -> String {
        let card = self.game.object(w.object).unwrap().card;
        self.game.db().card(card.on_side(w.side)).name.clone()
    }

    /// Starts casting this face of a card from anywhere: `by` is "flashback"
    /// or another way, or empty.
    pub fn cast_by(&mut self, p: PlayerId, face: &str, by: &str) {
        self.cast_by_at(p, face, by, &[]);
    }

    /// The same with targets.
    pub fn cast_by_at(&mut self, p: PlayerId, face: &str, by: &str, targets: &[Target]) {
        self.give_priority(p);
        let view = self.game.view(p);
        let found = view.casting.iter().find(|w| w.by == by && self.face(w) == face);
        let w = found.unwrap_or_else(|| panic!("cannot cast {face} by {by:?}: {:?}", view.casting));
        let this = |c: &&Choice| match c {
            Choice::Cast(id) => (*id, 0) == (w.object, w.way),
            Choice::CastAs { object, way, .. } => (*object, *way) == (w.object, w.way),
            _ => false,
        };
        let choice = self.options().iter().find(this).unwrap().clone();
        self.submit(choice);
        self.announce(targets);
    }

    /// Whether this card can be cast now from anywhere, in any way.
    pub fn castable(&self, name: &str) -> bool {
        !self.ways(name).is_empty()
    }

    /// Passes until the top of the stack has left it.
    pub fn resolve(&mut self) {
        let top = self.game.stack().last().expect("the stack is empty").id;
        while self.has_priority() && self.game.stack().iter().any(|i| i.id == top) {
            self.pass();
        }
    }

    /// Resolves until the stack is empty. Triggers are ordered as they come.
    pub fn resolve_all(&mut self) {
        while self.game.decision().is_some() {
            if *self.kind() == DecisionKind::OrderTriggers {
                self.submit(self.options()[0].clone());
            } else if self.has_priority() && !self.game.stack().is_empty() {
                self.resolve();
            } else {
                break;
            }
        }
    }

    pub fn cast_and_resolve(&mut self, p: PlayerId, name: &str, targets: &[Target]) {
        self.cast(p, name, targets);
        self.resolve_all();
    }

    /// Does nothing in particular until `stop` says so or the game ends.
    pub fn until(&mut self, stop: impl Fn(&Table) -> bool) {
        for _ in 0..1000 {
            if self.game.decision().is_none() || stop(self) {
                return;
            }
            let c = match self.kind() {
                DecisionKind::Priority => Choice::Pass,
                DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers => Choice::Done,
                _ => self.options()[0].clone(),
            };
            self.submit(c);
        }
        panic!("never got there");
    }

    /// Goes to the next time somebody has priority in this step.
    pub fn to(&mut self, step: Step) {
        self.until(|t| t.game.step() == step && t.has_priority());
        assert_eq!(self.game.step(), step);
    }

    pub fn go_to_turn(&mut self, turn: u32, step: Step) {
        self.until(|t| t.game.turn() == turn && t.game.step() == step && t.has_priority());
        assert_eq!((self.game.turn(), self.game.step()), (turn, step));
    }

    pub fn go_to_attackers(&mut self) {
        self.until(|t| *t.kind() == DecisionKind::DeclareAttackers);
    }
    pub fn go_to_blockers(&mut self) {
        self.until(|t| *t.kind() == DecisionKind::DeclareBlockers);
    }

    /// Goes to the declare attackers step and attacks.
    pub fn attack_what(&mut self, defender: Target, names: &[&str]) {
        self.go_to_attackers();
        for n in names {
            let attacker = self.on_field(n);
            self.submit(Choice::Attack { attacker, defender });
        }
        if *self.kind() == DecisionKind::DeclareAttackers {
            self.submit(Choice::Done);
        }
    }
    /// Player A attacks player B.
    pub fn attack(&mut self, names: &[&str]) {
        self.attack_what(Target::Player(B), names);
    }

    /// Goes to the declare blockers step and makes these (blocker, attacker) blocks.
    pub fn block(&mut self, pairs: &[(&str, &str)]) {
        self.go_to_blockers();
        for (b, a) in pairs {
            let (blocker, attacker) = (self.on_field(b), self.on_field(a));
            self.submit(Choice::Block { blocker, attacker });
        }
        if *self.kind() == DecisionKind::DeclareBlockers {
            self.submit(Choice::Done);
        }
    }

    /// Answers a question that is not about priority.
    pub fn yes(&mut self) {
        self.submit(Choice::Yes);
    }
    pub fn no(&mut self) {
        self.submit(Choice::No);
    }

    /// Goes to the next choice of how to divide combat damage.
    pub fn go_to_damage_choice(&mut self) {
        self.until(|t| matches!(t.kind(), DecisionKind::AssignDamage { .. }));
    }

    /// The amounts offered right now for combat damage to `to`.
    pub fn damage_choices(&self, to: Target) -> Vec<u32> {
        match self.kind() {
            DecisionKind::AssignDamage { to: t, .. } if *t == to => {}
            k => panic!("asked {k:?}"),
        }
        let mut n: Vec<u32> = self.options().iter().filter_map(number).collect();
        n.sort();
        n
    }

    // ---- Looking ----

    fn find(&self, ids: &[ObjectId], name: &str) -> Vec<ObjectId> {
        ids.iter().copied().filter(|i| self.game.name(*i) == name).collect()
    }
    /// The only card with this name in the command zone.
    pub fn in_command(&self, p: PlayerId, name: &str) -> Option<ObjectId> {
        self.find(&self.game.player(p).command, name).first().copied()
    }
    pub fn holds(&self, p: PlayerId, name: &str) -> bool {
        !self.find(&self.game.player(p).hand, name).is_empty()
    }
    pub fn in_hand(&self, p: PlayerId, name: &str) -> ObjectId {
        let found = self.find(&self.game.player(p).hand, name);
        *found.first().unwrap_or_else(|| panic!("{p} has no {name} in hand"))
    }
    pub fn all_on_field(&self, name: &str) -> Vec<ObjectId> {
        self.find(self.game.battlefield(), name)
    }
    /// The only permanent with this name.
    pub fn on_field(&self, name: &str) -> ObjectId {
        let found = self.all_on_field(name);
        assert_eq!(found.len(), 1, "permanents named {name}");
        found[0]
    }
    pub fn target(&self, name: &str) -> Target {
        Target::Object(self.on_field(name))
    }
    pub fn lives(&self, name: &str) -> bool {
        !self.all_on_field(name).is_empty()
    }
    pub fn in_graveyard(&self, p: PlayerId, name: &str) -> bool {
        !self.find(&self.game.player(p).graveyard, name).is_empty()
    }
    pub fn in_exile(&self, name: &str) -> bool {
        !self.find(self.game.exile(), name).is_empty()
    }
    pub fn life(&self, p: PlayerId) -> i32 {
        self.game.player(p).life
    }
    pub fn hand_size(&self, p: PlayerId) -> usize {
        self.game.player(p).hand.len()
    }
    pub fn object(&self, name: &str) -> &Object {
        self.game.object(self.on_field(name)).unwrap()
    }
    pub fn now(&self, name: &str) -> &Characteristics {
        self.game.characteristics(self.on_field(name)).unwrap()
    }
    /// Power and toughness.
    pub fn pt(&self, name: &str) -> (i32, i32) {
        let c = self.now(name);
        (c.power.unwrap(), c.toughness.unwrap())
    }
    /// Steps begun since the test began.
    pub fn steps(&self) -> Vec<Step> {
        let step = |e: &Event| match e {
            Event::StepBegan { step } => Some(*step),
            _ => None,
        };
        self.log.iter().filter_map(step).collect()
    }
    /// Damage dealt by an object, in order.
    pub fn damage_by(&self, id: ObjectId) -> Vec<(Target, u32)> {
        let hit = |e: &Event| match e {
            Event::Damage { source, to, amount, .. } if *source == id => Some((*to, *amount)),
            _ => None,
        };
        self.log.iter().filter_map(hit).collect()
    }
}

fn number(c: &Choice) -> Option<u32> {
    match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    }
}
