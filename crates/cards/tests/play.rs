//! Plays the starter cards: scenarios that check what each card does, and
//! random games in which every card turns up.

use rules_cards::starter_db;
use rules_core::*;
use serde_json::{json, Value as Json};
use std::collections::{BTreeSet, VecDeque};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

/// An answer to a decision.
#[derive(Clone, Debug)]
enum A {
    /// A card, permanent or target of player 1 or player 2, by name.
    Mine(&'static str),
    Theirs(&'static str),
    Player(PlayerId),
    Yes,
    No,
    Done,
    Mode(usize),
    X(u32),
}
use A::*;

struct Table {
    g: Game,
    answers: VecDeque<A>,
}

/// Player 1's first main phase. Both players have six of each basic land,
/// and permanents that were there since before the turn.
fn table(hand: &[&str], mine: &[&str], theirs: &[&str]) -> Table {
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let lands: Vec<&str> = basics.iter().flat_map(|b| [*b; 6]).collect();
    let zones = [
        vec![("hand", hand.to_vec()), ("battlefield", [mine, &lands].concat())],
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
    let db = starter_db();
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
                    "hand" => &mut save["players"][p]["hand"],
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
    fn find(&self, p: PlayerId, name: &str) -> ObjectId {
        *self
            .g
            .battlefield()
            .iter()
            .find(|id| self.g.controller(**id) == Some(p) && self.g.name(**id) == name)
            .unwrap_or_else(|| panic!("{p} has no {name}"))
    }
    fn count(&self, p: PlayerId, name: &str) -> usize {
        let on = self.g.battlefield().iter();
        on.filter(|id| self.g.controller(**id) == Some(p) && self.g.name(**id) == name)
            .count()
    }
    fn size(&self, p: PlayerId, name: &str) -> (i32, i32) {
        let c = self.g.characteristics(self.find(p, name)).unwrap();
        (c.pow(), c.tough())
    }
    fn has(&self, p: PlayerId, name: &str, k: Keyword) -> bool {
        self.g.characteristics(self.find(p, name)).unwrap().has(&k)
    }
    fn tapped(&self, p: PlayerId, name: &str) -> bool {
        self.g.object(self.find(p, name)).unwrap().tapped
    }
    fn life(&self) -> (i32, i32) {
        (self.g.player(ME).life, self.g.player(FOE).life)
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn in_graveyard(&self, p: PlayerId, name: &str) -> bool {
        self.g.player(p).graveyard.iter().any(|id| self.g.name(*id) == name)
    }

    fn matches(&self, a: &A, c: &Choice) -> bool {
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
            X(n) => *c == Choice::Number(*n),
        }
    }

    /// Answers one decision that is not about priority.
    fn answer(&mut self) {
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
    fn resolve(&mut self) {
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
    fn until(&mut self, step: Step) {
        self.advance(step, &[]);
    }
    fn advance(&mut self, step: Step, answers: &[A]) {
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
    fn castable(&self, name: &str) -> bool {
        let d = self.g.decision().unwrap();
        d.options
            .iter()
            .any(|c| matches!(c, Choice::Cast(id) if self.g.name(*id) == name))
    }

    /// Casts a card from the hand or graveyard without resolving it.
    fn start(&mut self, name: &str, answers: &[A]) {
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
    fn cast(&mut self, name: &str, answers: &[A]) {
        self.start(name, answers);
        self.resolve();
    }

    /// Activates the `ability`-th ability of a permanent and resolves it.
    fn activate(&mut self, name: &str, nth: usize, answers: &[A]) {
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

    /// Attacks player 2 with these creatures and resolves attack triggers.
    fn attack(&mut self, names: &[&str]) {
        self.until(Step::BeginCombat);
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
    fn done(&mut self) {
        let kind = &self.g.decision().unwrap().kind;
        if matches!(kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers) {
            self.g.submit(&Choice::Done).unwrap();
        }
        if self.g.decision().unwrap().kind == DecisionKind::OrderTriggers {
            self.g.choose(0).unwrap();
        }
        self.resolve();
    }

    fn block(&mut self, blocker: &str, attacker: &str) {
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

const BEAR: &str = "Timber Bear"; // 2/2
const BOAR: &str = "Trampling Boar"; // 5/3 trample

#[test]
fn white_creatures() {
    let mut t = table(&["Iron Blade"], &["Rampart Keeper"], &[]);
    assert_eq!(t.size(ME, "Rampart Keeper"), (0, 4));
    t.cast("Iron Blade", &[]);
    assert_eq!(t.size(ME, "Rampart Keeper"), (2, 4));

    let mut t = table(&[], &["Lantern Seraph"], &[]);
    t.attack(&["Lantern Seraph"]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (22, 16));

    let mut t = table(&["Ember Bolt"], &[], &["Toll Warden"]);
    t.cast("Ember Bolt", &[Player(FOE)]);
    assert_eq!(t.life(), (20, 19));

    // Protection from black: Final Breath has no target.
    let t = table(&["Final Breath"], &[], &["Oathkept Paladin"]);
    assert!(!t.castable("Final Breath"));

    let mut t = table(&[], &["Hearthlight Priest", "Gilded Lancer"], &[]);
    t.attack(&["Hearthlight Priest", "Gilded Lancer"]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (22, 12));
}

#[test]
fn white_spells() {
    for (kicked, n) in [(No, 2), (Yes, 4)] {
        let mut t = table(&["Call the Militia"], &[], &[]);
        t.cast("Call the Militia", &[kicked]);
        assert_eq!(t.count(ME, "Soldier"), n);
        assert_eq!(t.size(ME, "Soldier"), (1, 1));
    }

    let mut t = table(&["Cast Beyond the Veil"], &[], &["Iron Blade"]);
    t.cast("Cast Beyond the Veil", &[Theirs("Iron Blade")]);
    assert_eq!(t.g.exile().len(), 1);

    let mut t = table(&["Hold the Causeway", "Radiant Judgment"], &[BEAR], &[BEAR]);
    t.cast("Hold the Causeway", &[]);
    assert_eq!((t.size(ME, BEAR), t.size(FOE, BEAR)), ((3, 3), (2, 2)));
    t.cast("Radiant Judgment", &[]);
    assert_eq!((t.count(ME, BEAR), t.count(FOE, BEAR)), (1, 0));

    let mut t = table(&["Sheltering Prayer", "Ember Bolt"], &[BEAR], &[]);
    t.cast("Sheltering Prayer", &[Mine(BEAR)]);
    t.cast("Ember Bolt", &[Mine(BEAR)]);
    assert_eq!(t.count(ME, BEAR), 1);

    let mut t = table(&["Final Breath", "Rouse the Fallen"], &[BEAR], &[]);
    t.cast("Final Breath", &[Mine(BEAR)]);
    t.cast("Rouse the Fallen", &[Mine(BEAR)]);
    assert_eq!(t.count(ME, BEAR), 1);
}

#[test]
fn white_permanents() {
    let mut t = table(&["Shackles of Truce"], &[], &[BEAR]);
    t.cast("Shackles of Truce", &[Theirs(BEAR)]);
    let c = t.g.characteristics(t.find(FOE, BEAR)).unwrap();
    assert!(c.restricted(Restriction::CantAttack) && c.restricted(Restriction::CantBlock));

    let mut t = table(&["Radiant Mantle"], &[BEAR], &[]);
    t.cast("Radiant Mantle", &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (4, 4));
    assert!(t.has(ME, BEAR, Keyword::Flying));

    let mut t = table(&["Drillmaster's Creed"], &[BEAR], &[]);
    t.cast("Drillmaster's Creed", &[]);
    t.advance(Step::BeginCombat, &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (3, 3));
}

#[test]
fn blue_creatures() {
    let mut t = table(&["Rimefrost Sprite"], &[], &[BEAR]);
    t.cast("Rimefrost Sprite", &[Theirs(BEAR)]);
    assert!(t.tapped(FOE, BEAR));

    let mut t = table(
        &["Archive Owl", "Ember Bolt"],
        &["Eager Archivist", "Tidepool Adept"],
        &[],
    );
    t.cast("Archive Owl", &[]);
    assert_eq!(t.hand(ME), 2);
    assert_eq!(t.size(ME, "Eager Archivist"), (2, 3));
    assert_eq!(t.size(ME, "Tidepool Adept"), (1, 3));
    t.cast("Ember Bolt", &[Player(FOE)]);
    assert_eq!(t.size(ME, "Tidepool Adept"), (2, 4));

    let mut t = table(&["Deny"], &["Undertow Stalker"], &[BEAR]);
    t.attack(&["Undertow Stalker"]);
    t.advance(Step::PostcombatMain, &[Mine("Deny")]);
    assert_eq!(t.life(), (20, 18));
    assert!(t.in_graveyard(ME, "Deny"));
    assert_eq!(t.hand(ME), 1);

    let t = table(&["Final Breath"], &[], &["Sunken Leviathan"]);
    assert!(!t.castable("Final Breath"));
}

#[test]
fn blue_spells() {
    let mut t = table(&["Pull of the Tide"], &[], &[BEAR]);
    t.cast("Pull of the Tide", &[Theirs(BEAR)]);
    assert_eq!(t.hand(FOE), 1);

    let mut t = table(&["Timber Bear", "Runic Interference"], &[], &[]);
    t.start("Timber Bear", &[]);
    // Its controller pays {3}.
    t.cast("Runic Interference", &[Mine(BEAR), Yes]);
    assert_eq!(t.count(ME, BEAR), 1);
    let mut t = table(&["Timber Bear", "Runic Interference"], &[], &[]);
    t.start("Timber Bear", &[]);
    t.cast("Runic Interference", &[Mine(BEAR), No]);
    assert_eq!(t.count(ME, BEAR), 0);

    let mut t = table(&["Inverted Reflection"], &[], &[BOAR]);
    t.cast("Inverted Reflection", &[Theirs(BOAR)]);
    assert_eq!((t.size(FOE, BOAR), t.hand(ME)), ((3, 5), 1));

    let mut t = table(&["Flood of Insight"], &[], &[]);
    t.cast("Flood of Insight", &[X(4)]);
    assert_eq!(t.hand(ME), 4);

    let mut t = table(&["Eroding Memory"], &[], &[]);
    t.cast("Eroding Memory", &[Player(FOE)]);
    t.cast("Eroding Memory", &[Player(FOE)]); // flashback
    assert_eq!(t.g.player(FOE).graveyard.len(), 8);
    assert_eq!(t.g.exile().len(), 1);

    let mut t = table(&["Twofold Lesson"; 2], &[], &[BEAR, BOAR]);
    t.cast("Twofold Lesson", &[Mode(0)]);
    assert_eq!(t.hand(ME), 3);
    t.cast("Twofold Lesson", &[Mode(2), Theirs(BEAR), Theirs(BOAR)]);
    assert!(t.tapped(FOE, BEAR) && t.tapped(FOE, BOAR));

    let mut t = table(&["Borrow an Hour"], &[], &[]);
    t.cast("Borrow an Hour", &[]);
    t.until(Step::Upkeep);
    assert_eq!((t.g.turn(), t.g.active_player()), (2, ME));
}

#[test]
fn blue_auras() {
    let mut t = table(&["Dreamless Frost"], &[], &[BEAR]);
    t.cast("Dreamless Frost", &[Theirs(BEAR)]);
    t.until(Step::Upkeep);
    assert_eq!(t.g.active_player(), FOE);
    assert!(t.tapped(FOE, BEAR));

    let mut t = table(&["Turned Allegiance"], &[], &[BEAR]);
    t.cast("Turned Allegiance", &[Theirs(BEAR)]);
    assert_eq!(t.count(ME, BEAR), 1);

    let mut t = table(&["Humbling Drizzle"], &[], &["Furnace Wyrm"]);
    t.cast("Humbling Drizzle", &[Theirs("Furnace Wyrm")]);
    assert_eq!(t.size(FOE, "Furnace Wyrm"), (1, 1));
    assert!(!t.has(FOE, "Furnace Wyrm", Keyword::Flying));
}

#[test]
fn black_creatures() {
    let mut t = table(&["Ember Bolt", "Pull of the Tide"], &["Gutter Vermin"], &[BEAR]);
    t.cast("Pull of the Tide", &[Theirs(BEAR)]);
    t.cast("Ember Bolt", &[Mine("Gutter Vermin")]); // The only card is discarded without asking.
    assert_eq!(t.hand(FOE), 0);

    let mut t = table(&["Final Breath", "Barrow Shepherd"], &[BEAR], &[]);
    t.cast("Final Breath", &[Mine(BEAR)]);
    t.cast("Barrow Shepherd", &[Mine(BEAR), Yes]);
    assert_eq!(t.hand(ME), 1);

    let mut t = table(&[], &["Dusk Shade"], &[]);
    t.activate("Dusk Shade", 0, &[]);
    t.activate("Dusk Shade", 0, &[]);
    assert_eq!(t.size(ME, "Dusk Shade"), (3, 4));

    let mut t = table(&["Pit Tyrant"], &[], &[]);
    t.cast("Pit Tyrant", &[]);
    t.until(Step::Upkeep);
    assert_eq!(t.life(), (20, 20)); // The opponent's upkeep.
    t.until(Step::Draw);
    t.until(Step::Upkeep);
    assert_eq!(t.life(), (18, 20));

    let mut t = table(&[], &["Blightfinger Witch"], &[BEAR]);
    t.activate("Blightfinger Witch", 0, &[Theirs(BEAR)]);
    assert_eq!(t.size(FOE, BEAR), (1, 1));

    let mut t = table(&["Radiant Judgment"], &["Soul Gaoler", BEAR], &[BEAR]);
    t.cast("Radiant Judgment", &[]);
    assert_eq!((t.g.exile().len(), t.g.player(ME).graveyard.len()), (1, 3));

    let mut t = table(&[], &["Altar Fanatic", BEAR], &[]);
    t.activate("Altar Fanatic", 0, &[Mine(BEAR), Done, Mine("Forest")]);
    assert_eq!(t.count(ME, BEAR), 0);
}

#[test]
fn black_spells() {
    let mut t = table(&["Vein Tax"], &[], &[]);
    t.cast("Vein Tax", &[]);
    assert_eq!((t.life(), t.hand(ME)), ((18, 20), 2));

    let mut t = table(&["Empty the Mind", "Deny", "Undertow Stalker"], &[], &[]);
    t.cast("Empty the Mind", &[Player(ME)]);
    assert_eq!(t.hand(ME), 0);

    let mut t = table(&["Grim Exchange"], &[BOAR], &[]);
    t.cast("Grim Exchange", &[Mine(BOAR)]);
    assert_eq!((t.count(ME, BOAR), t.hand(ME)), (0, 5));

    let mut t = table(&["Final Breath", "Raise from the Barrow"], &[], &[BOAR]);
    t.cast("Final Breath", &[Theirs(BOAR)]);
    t.cast("Raise from the Barrow", &[Theirs(BOAR)]);
    assert_eq!(t.count(ME, BOAR), 1);

    let mut t = table(&["A Life for a Life"], &[], &[BEAR, BOAR]);
    t.cast("A Life for a Life", &[Theirs(BEAR)]);
    assert_eq!((t.count(FOE, BEAR), t.count(FOE, BOAR)), (0, 1));

    let mut t = table(&["Creeping Pallor"], &[BEAR], &[BOAR]);
    t.cast("Creeping Pallor", &[X(2)]);
    assert_eq!((t.count(ME, BEAR), t.size(FOE, BOAR)), (0, (3, 1)));

    let mut t = table(&["Lingering Hex", "Ember Bolt"], &[], &[BOAR]);
    t.cast("Lingering Hex", &[Theirs(BOAR)]);
    assert_eq!(t.size(FOE, BOAR), (3, 2));
    // The Aura leaves with its creature and triggers.
    t.cast("Ember Bolt", &[Theirs(BOAR), Done]);
    assert!(t.in_graveyard(ME, "Lingering Hex"));
}

#[test]
fn red_creatures() {
    let mut t = table(&[], &["Cinder Apprentice"], &[]);
    t.activate("Cinder Apprentice", 0, &[Player(FOE)]);
    assert_eq!(t.life(), (20, 19));

    let mut t = table(&["Warcamp Drummer"], &["Rushing Raider"], &[]);
    t.cast("Warcamp Drummer", &[]);
    assert_eq!(t.count(ME, "Goblin"), 1);
    assert_eq!(t.size(ME, "Rushing Raider"), (2, 1));
    t.attack(&["Rushing Raider"]);
    assert_eq!(t.size(ME, "Rushing Raider"), (3, 1));

    let mut t = table(&[], &["Furnace Wyrm"], &[]);
    t.activate("Furnace Wyrm", 0, &[]);
    assert_eq!(t.size(ME, "Furnace Wyrm"), (6, 5));

    let mut t = table(&["Ember Bolt"], &["Spiteful Cinderling"], &[]);
    t.cast("Ember Bolt", &[Mine("Spiteful Cinderling")]);
    assert_eq!(t.life(), (20, 18));

    let mut t = table(&["Scrapyard Gremlin"], &[], &["Iron Blade"]);
    t.cast("Scrapyard Gremlin", &[Theirs("Iron Blade"), Yes]);
    assert_eq!(t.count(FOE, "Iron Blade"), 0);

    let mut t = table(&["Deny"], &["Kiln Gambler"], &[]);
    t.activate("Kiln Gambler", 0, &[Mine("Deny")]);
    assert!(t.in_graveyard(ME, "Deny"));
    assert_eq!(t.hand(ME), 1);

    // Slagfur Hound has to attack.
    let mut t = table(&["Slagfur Hound"], &[], &[]);
    t.cast("Slagfur Hound", &[]);
    t.until(Step::BeginCombat);
    while t.g.decision().unwrap().kind != DecisionKind::DeclareAttackers {
        t.g.submit(&Choice::Pass).unwrap();
    }
    assert!(!t.g.decision().unwrap().options.contains(&Choice::Done));
}

#[test]
fn red_spells() {
    let mut t = table(&["Coup by Firelight"], &[], &[BOAR]);
    t.cast("Coup by Firelight", &[Theirs(BOAR)]);
    t.attack(&[BOAR]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 15));
    t.until(Step::Upkeep);
    assert_eq!(t.count(FOE, BOAR), 1);

    let mut t = table(&["Shatter the Quarry"], &[], &[]);
    t.cast("Shatter the Quarry", &[Theirs("Island")]);
    assert_eq!(t.count(FOE, "Island"), 5);

    let mut t = table(&["Rain of Cinders"], &[BEAR], &["Mist Drake", BEAR]);
    t.cast("Rain of Cinders", &[]);
    assert_eq!(
        (t.count(ME, BEAR), t.count(FOE, BEAR), t.count(FOE, "Mist Drake")),
        (0, 0, 1)
    );

    for (kicked, left) in [(No, 1), (Yes, 0)] {
        let mut t = table(&["Lash of Sparks"], &[], &["Thornhide Rhino", BOAR]);
        t.cast("Lash of Sparks", &[kicked, Theirs(BOAR)]);
        assert_eq!(t.count(FOE, BOAR), left);
    }

    let mut t = table(&["Arsonist's Choice"], &[], &[BEAR]);
    t.cast("Arsonist's Choice", &[Mode(0), Mode(1), Theirs(BEAR), Player(FOE)]);
    assert_eq!((t.count(FOE, BEAR), t.life()), (0, (20, 18)));

    let mut t = table(&["Frenzied Rush"], &[BEAR], &[]);
    t.cast("Frenzied Rush", &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (4, 2));
    assert!(t.has(ME, BEAR, Keyword::Trample) && t.has(ME, BEAR, Keyword::FirstStrike));

    let mut t = table(&["Stoked Temper", BEAR], &[], &[]);
    t.cast(BEAR, &[]);
    t.cast("Stoked Temper", &[Mine(BEAR)]);
    t.attack(&[BEAR]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 16));

    let mut t = table(&["Banner of Embers"], &[BEAR, BOAR], &[]);
    t.cast("Banner of Embers", &[]);
    t.attack(&[BEAR, BOAR]);
    assert_eq!(t.life(), (20, 18));
}

#[test]
fn green_creatures() {
    let t = table(&["Pull of the Tide"], &["Thornhide Rhino"], &["Thornhide Rhino"]);
    assert!(!t.castable("Pull of the Tide"));

    let mut t = table(&["Many-Rooted Hydra"], &[], &[]);
    t.cast("Many-Rooted Hydra", &[X(1)]);
    assert_eq!(t.size(ME, "Many-Rooted Hydra"), (1, 1));

    let t = table(&[], &["Living Thicket"], &[]);
    assert_eq!(t.size(ME, "Living Thicket"), (6, 6));

    let mut t = table(&["Mossback Colossus", "Deny"], &[], &[]);
    t.start("Mossback Colossus", &[]);
    t.cast("Deny", &[Mine("Mossback Colossus")]);
    assert_eq!(t.count(ME, "Mossback Colossus"), 1);

    for (kicked, n) in [(No, 0), (Yes, 2)] {
        let mut t = table(&["Herd Caller"], &[], &[]);
        t.cast("Herd Caller", &[kicked]);
        assert_eq!(t.count(ME, "Beast"), n);
    }

    let mut t = table(&[], &["Packleader Wolf"], &[BOAR]);
    t.attack(&["Packleader Wolf"]);
    t.block(BOAR, "Packleader Wolf");
    assert_eq!(t.size(ME, "Packleader Wolf"), (5, 5));

    let mut t = table(&[BEAR], &["Glade Matriarch"], &[]);
    t.cast(BEAR, &[]);
    assert_eq!(t.hand(ME), 1);
}

#[test]
fn green_spells() {
    let mut t = table(&["Tend the Wilds"], &[], &[]);
    t.cast("Tend the Wilds", &[Mine("Forest")]);
    assert_eq!(t.count(ME, "Forest"), 7);

    let mut t = table(&["Territorial Clash"], &[BEAR], &[BEAR]);
    t.cast("Territorial Clash", &[Mine(BEAR), Theirs(BEAR)]);
    assert_eq!((t.size(ME, BEAR), t.count(FOE, BEAR)), ((3, 3), 0));

    let mut t = table(&["Blinding Pollen"], &[BOAR], &[]);
    t.cast("Blinding Pollen", &[]);
    t.attack(&[BOAR]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 20));

    let mut t = table(&["Unmake the Wrought"], &[], &["Iron Blade"]);
    t.cast("Unmake the Wrought", &[Theirs("Iron Blade")]);
    assert_eq!((t.count(FOE, "Iron Blade"), t.life()), (0, (20, 22)));

    let mut t = table(&["Season of Plenty"; 3], &[BEAR], &[]);
    t.cast("Season of Plenty", &[Mode(0)]);
    t.cast("Season of Plenty", &[Mode(1)]);
    t.cast("Season of Plenty", &[Mode(2), Mine(BEAR)]);
    assert_eq!((t.count(ME, "Seedling"), t.life().0, t.size(ME, BEAR)), (2, 25, (4, 4)));

    let mut t = table(&["Overgrown Strength"], &[BEAR], &[]);
    t.cast("Overgrown Strength", &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (5, 5));

    let mut t = table(&["Waking Meadow"], &[], &[]);
    t.cast("Waking Meadow", &[Mine("Plains")]);
    let awake = |id: &&ObjectId| t.g.characteristics(**id).unwrap().is_creature();
    let id = t.g.battlefield().iter().find(awake).unwrap();
    let c = t.g.characteristics(*id).unwrap();
    assert!(c.is(CardType::Land) && (c.pow(), c.tough()) == (3, 3));
}

#[test]
fn planeswalkers() {
    let loyalty = |t: &Table, n| t.g.object(t.find(ME, n)).unwrap().counters["loyalty"];

    let mut t = table(&["Mirelle, Dawn Marshal"], &[BEAR], &[]);
    t.cast("Mirelle, Dawn Marshal", &[]);
    t.activate("Mirelle, Dawn Marshal", 0, &[Mine(BEAR)]);
    assert_eq!((t.size(ME, BEAR), loyalty(&t, "Mirelle, Dawn Marshal")), ((4, 4), 5));
    let mut t = table(&["Mirelle, Dawn Marshal"], &[], &[]);
    t.cast("Mirelle, Dawn Marshal", &[]);
    t.activate("Mirelle, Dawn Marshal", 1, &[]);
    assert_eq!((t.count(ME, "Knight"), loyalty(&t, "Mirelle, Dawn Marshal")), (1, 2));

    let mut t = table(&["Orsolen, Tide Scholar"], &[], &[BEAR]);
    t.cast("Orsolen, Tide Scholar", &[]);
    t.activate("Orsolen, Tide Scholar", 1, &[Theirs(BEAR)]);
    assert_eq!((t.hand(FOE), loyalty(&t, "Orsolen, Tide Scholar")), (1, 1));

    let mut t = table(&["Vessarine, Grave Regent"], &[], &[BEAR]);
    t.cast("Vessarine, Grave Regent", &[]);
    t.activate("Vessarine, Grave Regent", 1, &[Theirs(BEAR)]);
    assert_eq!((t.count(FOE, BEAR), loyalty(&t, "Vessarine, Grave Regent")), (0, 1));

    let mut t = table(&["Dragha, Ash Tyrant"], &[], &[BEAR]);
    t.cast("Dragha, Ash Tyrant", &[]);
    t.activate("Dragha, Ash Tyrant", 0, &[]);
    assert_eq!((t.life(), loyalty(&t, "Dragha, Ash Tyrant")), ((20, 19), 5));

    let mut t = table(&["Yvane, Root Speaker"], &[], &[]);
    t.cast("Yvane, Root Speaker", &[]);
    t.activate("Yvane, Root Speaker", 1, &[]);
    assert_eq!(t.count(ME, "Beast"), 1);
}

/// Puts loyalty on a planeswalker through a saved game, then uses its last ability.
fn ultimate(name: &'static str, mine: &[&str], theirs: &[&str], first: &[(&str, &[A])]) -> Table {
    let mut hand: Vec<&str> = first.iter().map(|f| f.0).collect();
    hand.push(name);
    let mut t = table(&hand, mine, theirs);
    for (card, answers) in first {
        t.cast(card, answers);
    }
    t.cast(name, &[]);
    let id = t.find(ME, name);
    let mut save = serde_json::to_value(&t.g).unwrap();
    save["objects"][id.0.to_string()]["counters"]["loyalty"] = json!(9);
    // The options were worked out before, so ask again after a detour.
    t.g = serde_json::from_value(save).unwrap();
    t.g.attach_db(starter_db()).unwrap();
    t.until(Step::PostcombatMain);
    t.activate(name, 2, &[]);
    t
}

#[test]
fn planeswalker_ultimates() {
    let t = ultimate("Mirelle, Dawn Marshal", &[BEAR], &[BEAR], &[]);
    assert_eq!((t.size(ME, BEAR), t.size(FOE, BEAR)), ((4, 4), (2, 2)));
    let t = ultimate("Orsolen, Tide Scholar", &[], &[], &[]);
    assert_eq!(t.g.player(FOE).graveyard.len(), 15);
    let t = ultimate(
        "Vessarine, Grave Regent",
        &[BEAR],
        &[],
        &[("Final Breath", &[Mine(BEAR)])],
    );
    assert_eq!(t.count(ME, BEAR), 1);
    let t = ultimate("Dragha, Ash Tyrant", &[BEAR], &[BEAR], &[]);
    assert_eq!((t.count(ME, BEAR), t.count(FOE, BEAR), t.life()), (1, 0, (20, 13)));
    let t = ultimate("Yvane, Root Speaker", &[BEAR], &[], &[]);
    assert_eq!(t.size(ME, BEAR), (7, 7));
}

#[test]
fn multicolour() {
    let t = table(&[], &["Skyguard Tactician", "Mist Drake", BEAR], &[]);
    assert_eq!((t.size(ME, "Mist Drake"), t.size(ME, BEAR)), ((2, 3), (2, 2)));

    let mut t = table(&["Pull of the Tide", "Verdict of Ash"], &[], &[BEAR, BOAR]);
    t.cast("Pull of the Tide", &[Theirs(BEAR)]);
    t.cast("Verdict of Ash", &[Theirs(BOAR)]);
    assert_eq!((t.count(FOE, BOAR), t.hand(FOE)), (0, 0));

    let mut t = table(&["Wildroot Raider", BEAR], &[], &[]);
    t.cast("Wildroot Raider", &[]);
    assert!(!t.has(ME, "Wildroot Raider", Keyword::Haste));
    t.cast(BEAR, &[]);
    assert!(t.has(ME, "Wildroot Raider", Keyword::Haste));

    let mut t = table(&["Season of Plenty"], &["Sister Oriane, Lifekeeper"], &[]);
    t.cast("Season of Plenty", &[Mode(1)]);
    assert_eq!(t.size(ME, "Sister Oriane, Lifekeeper"), (3, 4));

    let mut t = table(&["Whispers Below the Weir"], &[], &[]);
    t.cast("Whispers Below the Weir", &[Mine("Forest"), Done]);
    assert_eq!((t.hand(ME), t.g.player(ME).graveyard.len()), (1, 2));
}

#[test]
fn artifacts() {
    let mut t = table(&["Prospector's Cache"], &[], &[]);
    t.cast("Prospector's Cache", &[]);
    assert_eq!(t.count(ME, "Treasure"), 2);

    let mut t = table(&[], &["Runed Tablet"], &[]);
    t.activate("Runed Tablet", 0, &[]);
    assert_eq!((t.hand(ME), t.life().0, t.count(ME, "Runed Tablet")), (1, 22, 0));

    let mut t = table(&["Coil of Embers"], &[], &[]);
    t.cast("Coil of Embers", &[]);
    t.activate("Coil of Embers", 1, &[Player(FOE)]);
    assert_eq!(t.life(), (20, 19));
    assert_eq!(t.g.object(t.find(ME, "Coil of Embers")).unwrap().counters["charge"], 2);

    // Deep Study costs {2}{U} with the Focus.
    let mut t = table(&["Deep Study"], &["Apprentice's Focus"], &[]);
    t.cast("Deep Study", &[Done, Mine("Forest")]);
    let tapped = t.g.battlefield().iter().filter(|i| t.g.object(**i).unwrap().tapped);
    assert_eq!(tapped.count(), 3);

    let mut t = table(&["Radiant Judgment"], &["Clockwork Hive"], &[]);
    t.cast("Radiant Judgment", &[]);
    assert_eq!(t.count(ME, "Thopter"), 2);
    assert!(t.has(ME, "Thopter", Keyword::Flying));

    let mut t = table(&[], &["Windrider Boots", "Oversized Cleaver", BEAR], &[]);
    t.equip("Windrider Boots", BEAR);
    t.equip("Oversized Cleaver", BEAR);
    assert_eq!(t.size(ME, BEAR), (6, 2));
    assert!(t.has(ME, BEAR, Keyword::Hexproof) && t.has(ME, BEAR, Keyword::Menace));
}

impl Table {
    fn equip(&mut self, what: &str, to: &'static str) {
        let id = self.find(ME, what);
        let is = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if *object == id);
        let c = self.g.decision().unwrap().options.iter().find(is).unwrap().clone();
        self.answers.push_back(Mine(to));
        self.g.submit(&c).unwrap();
        self.resolve();
    }
}

#[test]
fn lands() {
    let play = |t: &mut Table, name: &str| {
        let id = t.g.player(ME).hand[0];
        assert_eq!(t.g.name(id), name);
        t.g.submit(&Choice::PlayLand(id)).unwrap();
    };
    for (name, colors) in [
        ("Mistfield Causeway", ["{W}", "{U}"]),
        ("Gloomwater Fen", ["{U}", "{B}"]),
        ("Cinderbone Gorge", ["{B}", "{R}"]),
        ("Emberwood Pass", ["{R}", "{G}"]),
        ("Sunlit Orchard", ["{G}", "{W}"]),
        ("Candlewax Cloister", ["{W}", "{B}"]),
        ("Stormglass Spire", ["{U}", "{R}"]),
        ("Rotroot Hollow", ["{B}", "{G}"]),
        ("Bannerfall Mesa", ["{R}", "{W}"]),
        ("Kelpwood Shallows", ["{G}", "{U}"]),
    ] {
        let mut t = table(&[name], &[], &[]);
        play(&mut t, name);
        assert!(t.tapped(ME, name));
        let t = table(&[], &[name], &[]);
        let id = t.find(ME, name);
        let made: Vec<ManaPool> =
            t.g.decision()
                .unwrap()
                .options
                .iter()
                .filter_map(|c| match c {
                    Choice::TapForMana { object, mana, .. } if *object == id => Some(*mana),
                    _ => None,
                })
                .collect();
        assert_eq!(made, colors.map(|c| c.parse::<ManaCost>().unwrap().as_mana()));
    }

    let mut t = table(&[], &["Pilgrim's Waystation"], &[]);
    t.activate("Pilgrim's Waystation", 1, &[]);
    assert_eq!((t.hand(ME), t.count(ME, "Pilgrim's Waystation")), (2, 0));

    let mut t = table(&["Fallow Terrace"], &[], &[]);
    let id = t.g.player(ME).hand[0];
    let is = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if *object == id);
    let c = t.g.decision().unwrap().options.iter().find(is).unwrap().clone();
    t.g.submit(&c).unwrap();
    t.resolve();
    assert!(t.in_graveyard(ME, "Fallow Terrace"));
    assert_eq!(t.hand(ME), 1);
}

/// Every card is drawn, played and used by random players without getting stuck.
#[test]
fn random_games_with_every_card() {
    let db = starter_db();
    let cards: Vec<String> = db
        .iter()
        .filter(|(_, c)| !c.token && !c.supertypes.contains(&Supertype::Basic))
        .map(|(_, c)| c.name.clone())
        .collect();
    let (db, cards) = (&db, &cards);
    let some_games = |seeds: std::ops::Range<u64>| {
        let mut played = BTreeSet::new();
        for seed in seeds {
            let mut rng = Rng::new(seed);
            // Lands for everything are in play, so expensive cards get their turn too.
            let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(String::from);
            let seats: Vec<SeatSetup> = (0..2)
                .map(|seat| {
                    // Opening hands go through the whole set, so that every card turns up.
                    let at = (seed as usize * 2 + seat) * 7;
                    let hand = cards.iter().cycle().skip(at).take(7).cloned().collect();
                    let mut names = cards.clone();
                    rng.shuffle(&mut names);
                    SeatSetup {
                        hand,
                        library: names.split_off(names.len() - 40),
                        battlefield: basics.iter().chain(&basics).cloned().collect(),
                        ..Default::default()
                    }
                })
                .collect();
            let mut g = Game::from_position(db.clone(), GameConfig::default(), &seats, seed).unwrap();
            for _ in 0..60_000 {
                let Some(d) = g.decision() else { break };
                // Cards that have not been played yet go first.
                let fresh = |c: &Choice| matches!(c, Choice::Cast(id) if !played.contains(&g.name(*id)));
                let i = match d.options.iter().position(fresh) {
                    Some(i) => i,
                    None => rng.below(d.options.len()),
                };
                for e in g.choose(i).unwrap() {
                    if let Event::Moved {
                        card: Some(c),
                        to: Zone::Battlefield | Zone::Stack,
                        ..
                    } = e
                    {
                        played.insert(db.card(c).name.clone());
                    }
                }
            }
            assert!(g.result().is_some(), "seed {seed} did not finish");
        }
        played
    };
    let played: BTreeSet<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..4)
            .map(|i| s.spawn(move || some_games(i * 15..i * 15 + 15)))
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    let missing: Vec<_> = cards.iter().filter(|c| !played.contains(*c)).collect();
    assert!(missing.is_empty(), "never played: {missing:?}");
}

#[test]
fn delayed_effects() {
    let mut t = table(&["Stride Through Absence"], &[BEAR], &[]);
    t.cast("Stride Through Absence", &[Mine(BEAR)]);
    assert_eq!((t.count(ME, BEAR), t.g.exile().len()), (0, 1));
    t.until(Step::End);
    assert_eq!((t.count(ME, BEAR), t.g.exile().len()), (1, 0));

    let mut t = table(&["Debt to Tomorrow"], &[], &[]);
    t.cast("Debt to Tomorrow", &[]);
    assert_eq!(t.hand(ME), 2);
    t.until(Step::Upkeep); // The opponent's.
    assert_eq!(t.life(), (20, 20));
    t.until(Step::Draw);
    t.until(Step::Upkeep);
    assert_eq!((t.g.active_player(), t.life()), (ME, (17, 20)));
    t.until(Step::Draw);
    t.until(Step::Upkeep);
    t.until(Step::Draw);
    t.until(Step::Upkeep);
    assert_eq!((t.g.active_player(), t.life()), (ME, (17, 20))); // Only once.
}

#[test]
fn divided_damage() {
    let mut t = table(&["Scattered Embers"], &[], &[BEAR, BOAR]);
    t.cast("Scattered Embers", &[Theirs(BEAR), Player(FOE), Done, X(2)]);
    assert_eq!((t.count(FOE, BEAR), t.life()), (0, (20, 19)));

    let mut t = table(&["Quillback Ambusher"], &[], &["Dawn Recruit", "Venomous Asp"]);
    t.cast("Quillback Ambusher", &[Theirs("Dawn Recruit"), Theirs("Venomous Asp")]);
    assert_eq!((t.count(FOE, "Dawn Recruit"), t.count(FOE, "Venomous Asp")), (0, 0));
}

#[test]
fn copies() {
    let mut t = table(&["Faceless Wayfarer"], &[], &[BOAR]);
    t.cast("Faceless Wayfarer", &[Theirs(BOAR)]);
    assert_eq!(t.size(ME, BOAR), (5, 3));

    let mut t = table(&["Echoing Ranks"], &[BEAR], &[]);
    t.cast("Echoing Ranks", &[Mine(BEAR)]);
    assert_eq!(t.count(ME, BEAR), 3);

    let mut t = table(&["Flickering Double"], &["Rampart Keeper"], &[]);
    t.cast("Flickering Double", &[Mine("Rampart Keeper")]);
    assert_eq!(t.count(ME, "Rampart Keeper"), 2);
    let hasty = |t: &Table| {
        let on = t.g.battlefield().iter();
        on.filter(|i| t.g.characteristics(**i).unwrap().has(&Keyword::Haste))
            .count()
    };
    assert_eq!(hasty(&t), 1);
    t.until(Step::End);
    assert_eq!((t.count(ME, "Rampart Keeper"), hasty(&t)), (1, 0));
}

#[test]
fn regeneration() {
    for name in ["Bonewoven Knight", "Gravebound Troll"] {
        let mut t = table(&["Final Breath", "Final Breath"], &[name], &[]);
        t.activate(name, 0, &[]);
        t.cast("Final Breath", &[Mine(name)]);
        assert!(t.count(ME, name) == 1 && t.tapped(ME, name));
        t.cast("Final Breath", &[Mine(name)]);
        assert_eq!(t.count(ME, name), 0);
    }
}

#[test]
fn changed_damage() {
    let mut t = table(&["Crown of Wildfire", "Ember Bolt", "Ember Bolt"], &[], &[]);
    t.cast("Crown of Wildfire", &[]);
    t.cast("Ember Bolt", &[Player(FOE)]);
    t.cast("Ember Bolt", &[Player(ME)]);
    assert_eq!(t.life(), (18, 16));

    let mut t = table(
        &["Whetted Malice", "Territorial Clash"],
        &["Cinder Apprentice"],
        &[BOAR],
    );
    t.cast("Whetted Malice", &[]);
    // A 2/2 after the counter: 2 damage and 1 more kill a creature with toughness 3.
    t.cast("Territorial Clash", &[Mine("Cinder Apprentice"), Theirs(BOAR)]);
    assert_eq!(t.count(FOE, BOAR), 0);
}

#[test]
fn commanders_of_white_and_blue_pairs() {
    let mut t = table(&[], &["Aurelin, Warden of Winds", "Mist Drake"], &[]);
    t.attack(&["Aurelin, Warden of Winds", "Mist Drake"]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.hand(ME), 2);

    let mut t = table(&["Final Breath"], &["Corvane, the Drowned Oracle"], &[BOAR]);
    t.cast("Final Breath", &[Theirs(BOAR)]);
    t.activate("Corvane, the Drowned Oracle", 1, &[Theirs(BOAR)]);
    assert_eq!(t.count(ME, BOAR), 1);
    t.until(Step::Draw);
    t.until(Step::Upkeep);
    assert_eq!(t.g.active_player(), ME);
    assert_eq!(t.g.player(FOE).graveyard.len(), 2);

    let mut t = table(&["Radiant Judgment"], &["Ilvane, Candle of the Dead", BEAR, BOAR], &[]);
    t.cast("Radiant Judgment", &[]);
    assert_eq!(t.count(ME, "Spirit"), 2);

    let mut t = table(&["Ember Bolt"], &["Zephrine Voltweaver"], &[]);
    t.start("Ember Bolt", &[Player(FOE)]);
    // The trigger resolves first.
    t.g.submit(&Choice::Pass).unwrap();
    t.g.submit(&Choice::Pass).unwrap();
    assert_eq!(t.life(), (20, 19));
    t.answers.push_back(Mine("Ember Bolt"));
    let copy = Choice::Activate {
        object: t.find(ME, "Zephrine Voltweaver"),
        ability: 1,
    };
    t.g.submit(&copy).unwrap();
    while t.g.decision().unwrap().kind != DecisionKind::Priority {
        t.answer();
    }
    t.answers.push_back(Player(FOE)); // The copy keeps its target.
    t.resolve();
    assert_eq!(t.life(), (20, 15));

    let mut t = table(&[], &["Thessal, Reef Cultivator", BEAR], &[]);
    t.advance(Step::BeginCombat, &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (4, 4));
}

#[test]
fn other_commanders() {
    let mut t = table(&[], &["Kazrith, Ember Butcher", BEAR], &[]);
    t.activate("Kazrith, Ember Butcher", 1, &[Mine(BEAR)]);
    assert_eq!((t.size(ME, "Kazrith, Ember Butcher"), t.life()), ((4, 3), (20, 19)));

    let mut t = table(&[BOAR, BEAR], &["Hurda, Herald of Giants"], &[]);
    t.cast(BEAR, &[]);
    assert_eq!(t.life(), (20, 20));
    t.cast(BOAR, &[]);
    assert_eq!(t.life(), (20, 18));

    let mut t = table(&["Final Breath"], &["Ulgrath, Rot Gardener", BEAR], &[BOAR]);
    t.cast("Final Breath", &[Theirs(BOAR)]);
    assert_eq!(t.size(ME, "Ulgrath, Rot Gardener"), (4, 5));
    t.attack(&[BEAR]);
    t.until(Step::PostcombatMain);
    assert_eq!((t.life(), t.g.player(FOE).poison), ((20, 18), 1));

    let mut t = table(&[], &["Captain Halric, First to the Gate"], &[]);
    t.attack(&["Captain Halric, First to the Gate"]);
    t.until(Step::PostcombatMain);
    assert_eq!((t.count(ME, "Soldier"), t.life()), (1, (20, 16)));
    assert!(t.tapped(ME, "Soldier"));
}

#[test]
fn attack_costs_and_blocking() {
    // The attacker has 30 lands and pays {2}.
    let mut t = table(&[], &[BEAR], &["Tithe of Passage"]);
    t.attack(&[BEAR]);
    let tapped = t.g.battlefield().iter().filter(|i| t.g.object(**i).unwrap().tapped);
    assert_eq!(tapped.count(), 3);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 18));

    // Only fliers can block the Smuggler, and the Giant blocks two.
    let mut t = table(
        &[],
        &["Harborfog Smuggler", BEAR, "Dawn Recruit"],
        &["Shieldring Giant", "Mist Drake"],
    );
    t.attack(&["Harborfog Smuggler", BEAR, "Dawn Recruit"]);
    while t.g.decision().unwrap().kind != DecisionKind::DeclareBlockers {
        t.g.submit(&Choice::Pass).unwrap();
    }
    let block = |t: &Table, b, a| Choice::Block {
        blocker: t.find(FOE, b),
        attacker: t.find(ME, a),
    };
    let can = |t: &Table, c: Choice| t.g.decision().unwrap().options.contains(&c);
    assert!(!can(&t, block(&t, "Shieldring Giant", "Harborfog Smuggler")));
    assert!(can(&t, block(&t, "Mist Drake", "Harborfog Smuggler")));
    t.g.submit(&block(&t, "Shieldring Giant", BEAR)).unwrap();
    t.g.submit(&block(&t, "Shieldring Giant", "Dawn Recruit")).unwrap();
}

#[test]
fn more_tokens_and_life() {
    let mut t = table(&["Teeming Burrow", "Riot at the Gates"], &[], &[]);
    t.cast("Teeming Burrow", &[]);
    assert_eq!(t.count(ME, "Seedling"), 2);
    t.cast("Riot at the Gates", &[]);
    assert_eq!(t.count(ME, "Goblin"), 6);

    let mut t = table(&["Wellspring of Grace", "Chapel Bellringer"], &[BEAR], &[]);
    t.cast("Wellspring of Grace", &[]);
    t.cast("Chapel Bellringer", &[]);
    assert_eq!(t.life(), (24, 20));

    let mut t = table(&["Final Breath", "Mourner's Ledger"], &[BEAR], &[]);
    t.cast("Mourner's Ledger", &[]);
    t.cast("Final Breath", &[Mine(BEAR), Done]);
    assert_eq!(t.life(), (21, 20));
}

#[test]
fn poison_and_wither() {
    let mut t = table(&["Tainted Libation"], &["Festermaw Viper", "Sporeback Toad"], &[]);
    t.cast("Tainted Libation", &[]);
    assert_eq!((t.g.player(FOE).poison, t.hand(ME)), (2, 1));
    t.attack(&["Festermaw Viper", "Sporeback Toad"]);
    t.until(Step::PostcombatMain);
    assert_eq!((t.g.player(FOE).poison, t.life()), (4, (20, 18)));

    let mut t = table(&[], &["Blightblade Ghoul"], &["Shieldring Giant"]);
    t.attack(&["Blightblade Ghoul"]);
    t.block("Shieldring Giant", "Blightblade Ghoul");
    t.until(Step::PostcombatMain);
    assert_eq!(t.size(FOE, "Shieldring Giant"), (0, 3));
}

#[test]
fn spells_from_elsewhere() {
    let mut t = table(&["Reckless Prospecting"], &[], &[]);
    t.cast("Reckless Prospecting", &[]);
    assert_eq!(t.g.exile().len(), 2);
    let land = t.g.exile()[0];
    t.g.submit(&Choice::PlayLand(land)).unwrap();
    assert_eq!(t.g.exile().len(), 1);

    // Three known cards on top: a land stays, the others can be cast.
    let db = starter_db();
    let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let seats = [
        SeatSetup {
            hand: names(&["Unstable Rift"]),
            battlefield: names(&["Mountain"; 6]),
            library: names(&[BEAR, "Forest", BOAR, "Forest", "Forest"]),
            ..Default::default()
        },
        SeatSetup {
            library: names(&["Forest"; 5]),
            ..Default::default()
        },
    ];
    let mut t = Table {
        g: Game::from_position(db, GameConfig::default(), &seats, 1).unwrap(),
        answers: VecDeque::new(),
    };
    t.start("Unstable Rift", &[]);
    t.g.submit(&Choice::Pass).unwrap();
    t.g.submit(&Choice::Pass).unwrap();
    while matches!(t.g.decision().unwrap().kind, DecisionKind::MayCast { .. }) {
        t.g.choose(0).unwrap();
    }
    t.resolve();
    assert_eq!((t.count(ME, BEAR), t.count(ME, BOAR), t.g.exile().len()), (1, 1, 1));

    let mut t = table(&["Ember Bolt", "Misdirected Fate"], &[], &[]);
    t.start("Ember Bolt", &[Player(ME)]);
    t.cast("Misdirected Fate", &[Mine("Ember Bolt"), Player(FOE)]);
    assert_eq!(t.life(), (20, 18));
}

#[test]
fn when_you_do() {
    let mut t = table(&["Bargaining Fiend", "Bargaining Fiend"], &[BEAR], &[BOAR]);
    t.cast("Bargaining Fiend", &[Yes, Theirs(BOAR)]);
    assert_eq!((t.count(ME, BEAR), t.count(FOE, BOAR)), (0, 0));
    // Without another creature there is no offer.
    let mut t = table(&["Bargaining Fiend"], &[], &[BOAR]);
    t.cast("Bargaining Fiend", &[]);
    assert_eq!(t.count(FOE, BOAR), 1);
}

#[test]
fn more_sorceries_and_creatures() {
    let mut t = table(&["Humble the Mighty"], &[BEAR], &[BOAR]);
    t.cast("Humble the Mighty", &[]);
    assert_eq!((t.count(ME, BEAR), t.count(FOE, BOAR)), (1, 0));

    let mut t = table(&["Crashing Breakers"], &[BEAR], &[BOAR]);
    t.cast("Crashing Breakers", &[]);
    assert_eq!((t.hand(ME), t.hand(FOE)), (1, 1));

    let mut t = table(&["Night Without Stars"], &[BEAR], &[BOAR]);
    t.cast("Night Without Stars", &[]);
    assert_eq!((t.count(ME, BEAR), t.count(FOE, BOAR), t.life()), (0, 0, (18, 20)));

    let mut t = table(&["Molten Upheaval"], &["Shieldring Giant"], &[BOAR]);
    t.cast("Molten Upheaval", &[]);
    assert_eq!((t.count(ME, "Shieldring Giant"), t.count(FOE, BOAR)), (1, 0));

    let mut t = table(&["Deny"], &["Patient Cartographer"], &[]);
    t.activate("Patient Cartographer", 0, &[Mine("Deny")]);
    assert_eq!((t.hand(ME), t.in_graveyard(ME, "Deny")), (1, true));

    let mut t = table(&["Many Winding Paths"], &[], &[]);
    t.cast("Many Winding Paths", &[Mine("Forest"), Mine("Forest")]);
    assert_eq!(t.count(ME, "Forest"), 8);

    let mut t = table(&["Final Breath", "Moss-Hung Reclaimer"], &[BEAR], &[]);
    t.cast("Final Breath", &[Mine(BEAR)]);
    t.cast("Moss-Hung Reclaimer", &[Mine("Final Breath")]);
    assert_eq!(t.hand(ME), 1);
}

#[test]
fn more_artifacts() {
    let mut t = table(&["Pathlight Lantern"], &["Banner of Allies", BEAR], &[]);
    assert_eq!(t.size(ME, BEAR), (3, 2));
    t.cast("Pathlight Lantern", &[]);
    t.activate("Pathlight Lantern", 0, &[Mine("Forest")]);
    assert_eq!((t.count(ME, "Forest"), t.count(ME, "Pathlight Lantern")), (7, 0));

    let mut t = table(&["Tinplate Scout"], &["Scrying Basin"], &[]);
    t.cast("Tinplate Scout", &[Done]);
    t.activate("Scrying Basin", 0, &[Mine("Forest")]);

    // One permanent makes two mana.
    for (name, mana) in [("Twinstone Obelisk", "{C}{C}"), ("Canopy Elder", "{G}{G}")] {
        let t = table(&[], &[name], &[]);
        let made = t.g.decision().unwrap().options.iter().find_map(|c| match c {
            Choice::TapForMana { object, mana, .. } if *object == t.find(ME, name) => Some(*mana),
            _ => None,
        });
        assert_eq!(made.unwrap(), mana.parse::<ManaCost>().unwrap().as_mana());
    }
}
