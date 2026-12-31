//! A game in the middle of player 1's turn, for tests that play single cards.
#![allow(dead_code)]

use rules_core::*;
use serde_json::{json, Value as Json};
use std::collections::VecDeque;
use std::sync::Arc;

pub const ME: PlayerId = PlayerId(0);
pub const FOE: PlayerId = PlayerId(1);

/// An answer to a decision.
#[derive(Clone, Debug)]
pub enum A {
    /// A card, permanent or target of player 1 or player 2, by name.
    Mine(&'static str),
    Theirs(&'static str),
    Player(PlayerId),
    Yes,
    No,
    Done,
    Mode(usize),
    X(u32),
    /// A colour or a word.
    Say(&'static str),
}
pub use A::*;

pub struct Table {
    pub g: Game,
    pub answers: VecDeque<A>,
}

/// Player 1's first main phase. Both players have six of each basic land,
/// and permanents that were there since before the turn.
pub fn table_with(db: Arc<CardDb>, hand: &[&str], mine: &[&str], theirs: &[&str], graveyard: &[&str]) -> Table {
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let lands: Vec<&str> = basics.iter().flat_map(|b| [*b; 6]).collect();
    let zones = [
        vec![
            ("hand", hand.to_vec()),
            ("battlefield", [mine, &lands].concat()),
            ("graveyard", graveyard.to_vec()),
        ],
        vec![("battlefield", [theirs, &lands].concat())],
    ];
    let decks: Vec<Vec<(String, u32)>> = zones
        .iter()
        .map(|z| {
            let mut d: Vec<_> = z.iter().flat_map(|(_, c)| c).map(|c| (c.to_string(), 1)).collect();
            d.push(("Forest".into(), 20));
            d
        })
        .collect();
    let config = GameConfig {
        starting_hand: 0,
        first_player: Some(ME),
        ..Default::default()
    };
    let mut g = Game::new(db.clone(), config, &decks, 1).unwrap();
    while g.decision().unwrap().kind != DecisionKind::Priority {
        g.choose(0).unwrap();
    }
    // Set the table up in the saved form, during the upkeep.
    let mut save = serde_json::to_value(&g).unwrap();
    for (p, z) in zones.iter().enumerate() {
        for (zone, cards) in z {
            for name in cards {
                let library = save["players"][p]["library"].as_array_mut().unwrap();
                let at = library
                    .iter()
                    .position(|id| g.name(ObjectId(id.as_u64().unwrap() as u32)) == *name)
                    .unwrap();
                let id = library.remove(at);
                let o = &mut save["objects"][id.to_string()];
                o["zone"] = json!(zone);
                o["sick"] = json!(false);
                let list: &mut Json = match *zone {
                    "hand" | "graveyard" => &mut save["players"][p][*zone],
                    _ => &mut save["battlefield"],
                };
                list.as_array_mut().unwrap().push(id);
            }
        }
    }
    let mut g: Game = serde_json::from_value(save).unwrap();
    g.attach_db(db).unwrap();
    let mut t = Table {
        g,
        answers: VecDeque::new(),
    };
    t.until(Step::PrecombatMain);
    t
}

impl Table {
    pub fn find(&self, p: PlayerId, name: &str) -> ObjectId {
        *self
            .g
            .battlefield()
            .iter()
            .find(|id| self.g.controller(**id) == Some(p) && self.g.name(**id) == name)
            .unwrap_or_else(|| panic!("{p} has no {name}"))
    }
    pub fn count(&self, p: PlayerId, name: &str) -> usize {
        let on = self.g.battlefield().iter();
        on.filter(|id| self.g.controller(**id) == Some(p) && self.g.name(**id) == name)
            .count()
    }
    pub fn size(&self, p: PlayerId, name: &str) -> (i32, i32) {
        let c = self.g.characteristics(self.find(p, name)).unwrap();
        (c.pow(), c.tough())
    }
    pub fn has(&self, p: PlayerId, name: &str, k: Keyword) -> bool {
        self.g.characteristics(self.find(p, name)).unwrap().has(&k)
    }
    pub fn tapped(&self, p: PlayerId, name: &str) -> bool {
        self.g.object(self.find(p, name)).unwrap().tapped
    }
    pub fn life(&self) -> (i32, i32) {
        (self.g.player(ME).life, self.g.player(FOE).life)
    }
    pub fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    pub fn in_graveyard(&self, p: PlayerId, name: &str) -> bool {
        self.g.player(p).graveyard.iter().any(|id| self.g.name(*id) == name)
    }

    pub fn matches(&self, a: &A, c: &Choice) -> bool {
        let object = |p: PlayerId, n: &str| match c {
            Choice::Object(id) | Choice::Target(Target::Object(id)) => {
                let who = self.g.stack().iter().find(|i| i.id == *id).map(|i| i.controller);
                let who = who.or(self.g.controller(*id)).or(self.g.object(*id).map(|o| o.owner));
                who == Some(p) && self.g.name(*id) == n
            }
            _ => false,
        };
        match a {
            Mine(n) => object(ME, n),
            Theirs(n) => object(FOE, n),
            Player(p) => *c == Choice::Target(Target::Player(*p)),
            Yes => *c == Choice::Yes,
            No => *c == Choice::No,
            Done => *c == Choice::Done,
            Mode(m) => *c == Choice::Mode(*m),
            Say(w) => self.g.describe(c) == *w,
            X(n) => *c == Choice::Number(*n),
        }
    }

    /// Answers one decision that is not about priority.
    pub fn answer(&mut self) {
        let d = self.g.decision().unwrap().clone();
        let i = match d.kind {
            DecisionKind::PayMana { .. } | DecisionKind::OrderTriggers => 0,
            DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers => {
                d.options.iter().position(|c| *c == Choice::Done).unwrap()
            }
            _ => {
                let a = self
                    .answers
                    .pop_front()
                    .unwrap_or_else(|| panic!("no answer for {d:?}"));
                let found = d.options.iter().position(|c| self.matches(&a, c));
                found.unwrap_or_else(|| panic!("{a:?} is not possible in {d:?}"))
            }
        };
        self.g.choose(i).unwrap();
    }

    /// Plays on until the stack is empty and somebody has priority.
    pub fn resolve(&mut self) {
        while let Some(d) = self.g.decision() {
            match d.kind {
                DecisionKind::Priority if self.g.stack().is_empty() => break,
                DecisionKind::Priority => {
                    self.g.submit(&Choice::Pass).unwrap();
                }
                _ => self.answer(),
            }
        }
        assert!(self.answers.is_empty(), "unused answers: {:?}", self.answers);
    }

    /// Passes until the given step of this or a later turn begins.
    pub fn until(&mut self, step: Step) {
        self.advance(step, &[]);
    }
    pub fn advance(&mut self, step: Step, answers: &[A]) {
        self.answers.extend(answers.iter().cloned());
        while self.g.step() != step || self.g.decision().unwrap().kind != DecisionKind::Priority {
            match self.g.decision().unwrap().kind {
                DecisionKind::Priority => {
                    self.g.submit(&Choice::Pass).unwrap();
                }
                _ => self.answer(),
            }
        }
        self.resolve();
    }

    /// Whether `p` could cast the card now.
    pub fn castable(&self, name: &str) -> bool {
        let d = self.g.decision().unwrap();
        d.options
            .iter()
            .any(|c| matches!(c, Choice::Cast(id) if self.g.name(*id) == name))
    }

    /// Casts a card from the hand or graveyard without resolving it.
    pub fn start(&mut self, name: &str, answers: &[A]) {
        self.answers.extend(answers.iter().cloned());
        let d = self.g.decision().unwrap();
        let cast = |c: &&Choice| matches!(c, Choice::Cast(id) if self.g.name(*id) == name);
        let c = d
            .options
            .iter()
            .find(cast)
            .unwrap_or_else(|| panic!("cannot cast {name}"));
        self.g.submit(&c.clone()).unwrap();
        while self.g.decision().unwrap().kind != DecisionKind::Priority {
            self.answer();
        }
    }
    pub fn cast(&mut self, name: &str, answers: &[A]) {
        self.start(name, answers);
        self.resolve();
    }

    /// Casts this face of a card: `by` is "escape" or another way, or empty.
    pub fn cast_as(&mut self, face: &str, by: &str, answers: &[A]) {
        self.answers.extend(answers.iter().cloned());
        let view = self.g.view(self.g.decision().unwrap().player);
        let side = |w: &CastOption| self.g.object(w.object).unwrap().card.on_side(w.side);
        let found = view
            .casting
            .iter()
            .find(|w| w.by == by && self.g.db().card(side(w)).name == face);
        let w = found.unwrap_or_else(|| panic!("cannot cast {face} by {by:?}: {:?}", view.casting));
        let this = |c: &&Choice| match c {
            Choice::Cast(id) => (*id, 0) == (w.object, w.way),
            Choice::CastAs { object, way, .. } => (*object, *way) == (w.object, w.way),
            _ => false,
        };
        let choice = self.g.decision().unwrap().options.iter().find(this).unwrap().clone();
        self.g.submit(&choice).unwrap();
        self.resolve();
    }

    /// Whether the `ability`-th ability of my permanent could be activated now.
    pub fn can_activate(&self, name: &str, ability: usize) -> bool {
        let object = self.find(self.g.decision().unwrap().player, name);
        let options = &self.g.decision().unwrap().options;
        options.contains(&Choice::Activate { object, ability })
    }

    /// Activates the `ability`-th ability of a permanent and resolves it.
    pub fn activate(&mut self, name: &str, nth: usize, answers: &[A]) {
        self.answers.extend(answers.iter().cloned());
        let c = Choice::Activate {
            object: self.find(self.g.decision().unwrap().player, name),
            ability: nth,
        };
        self.g
            .submit(&c)
            .unwrap_or_else(|e| panic!("cannot activate {name}: {e}"));
        self.resolve();
    }

    /// Activates an ability of a card in my graveyard and resolves it.
    pub fn activate_in_graveyard(&mut self, name: &str, answers: &[A]) {
        self.answers.extend(answers.iter().cloned());
        let options = self.g.decision().unwrap().options.clone();
        let there = |id: ObjectId| self.g.player(ME).graveyard.contains(&id) && self.g.name(id) == name;
        let c = options
            .iter()
            .find(|c| matches!(c, Choice::Activate { object, .. } if there(*object)))
            .unwrap_or_else(|| panic!("cannot activate {name} in the graveyard"));
        self.g.submit(c).unwrap();
        self.resolve();
    }

    /// Attacks player 2 with these creatures and resolves attack triggers.
    pub fn attack(&mut self, names: &[&str]) {
        self.attack_with(names, &[]);
    }
    /// Attacks and answers what the attack triggers.
    pub fn attack_with(&mut self, names: &[&str], answers: &[A]) {
        self.until(Step::BeginCombat);
        self.answers.extend(answers.iter().cloned());
        while self.g.decision().unwrap().kind != DecisionKind::DeclareAttackers {
            self.g.submit(&Choice::Pass).unwrap();
        }
        for n in names {
            let c = Choice::Attack {
                attacker: self.find(ME, n),
                defender: Target::Player(FOE),
            };
            self.g.submit(&c).unwrap();
        }
        self.done();
    }

    /// Ends a declaration. The engine does so itself when nobody is left.
    pub fn done(&mut self) {
        let kind = &self.g.decision().unwrap().kind;
        if matches!(kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers) {
            self.g.submit(&Choice::Done).unwrap();
        }
        if self.g.decision().unwrap().kind == DecisionKind::OrderTriggers {
            self.g.choose(0).unwrap();
        }
        self.resolve();
    }

    pub fn block(&mut self, blocker: &str, attacker: &str) {
        while self.g.decision().unwrap().kind != DecisionKind::DeclareBlockers {
            self.g.submit(&Choice::Pass).unwrap();
        }
        let c = Choice::Block {
            blocker: self.find(FOE, blocker),
            attacker: self.find(ME, attacker),
        };
        self.g.submit(&c).unwrap();
        self.done();
    }
}
