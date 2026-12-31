//! What creatures must do in combat if able, and what they can't do together:
//! goad, "attacks if able", "must be blocked", "can't attack alone".

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A creature with rules for itself.
fn bound(name: &str, gives: Json) -> Json {
    with(
        creature(name, 2, 2),
        json!({"abilities": [{"static": {"affects": "this", "gives": gives}}]}),
    )
}

/// An instant that gives something to its target.
fn order(name: &str, gives: Json) -> Json {
    let until = json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": "your_next_turn"}}]);
    instant(name, &[a_creature()], until)
}

/// Who the creatures with this name may attack now.
fn prey(t: &Table, name: &str) -> Vec<Target> {
    let of = t.on_field(name);
    let what = |c: &Choice| match c {
        Choice::Attack { attacker, defender } if *attacker == of => Some(*defender),
        _ => None,
    };
    t.options().iter().filter_map(what).collect()
}

/// The blocks that are offered, by name.
fn blocks(t: &Table) -> Vec<(String, String)> {
    let name = |id: &ObjectId| t.game.name(*id).to_string();
    let block = |c: &Choice| match c {
        Choice::Block { blocker, attacker } => Some((name(blocker), name(attacker))),
        _ => None,
    };
    let mut all: Vec<_> = t.options().iter().filter_map(block).collect();
    all.sort();
    all
}

fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
    all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn may_stop(t: &Table) -> bool {
    t.options().contains(&Choice::Done)
}

/// Rule 701.15b: a goaded creature attacks if able, and somebody else if able.
#[test]
fn goaded_creatures_attack_somebody_else() {
    let mut t = game(vec![
        creature("Ogre", 3, 3),
        order("Taunt", json!([{"combat": "goaded"}])),
    ])
    .players(3)
    .field(A, &["Ogre"])
    .hand(B, &["Taunt"])
    .start();
    t.cast_and_resolve(B, "Taunt", &[t.target("Ogre")]);
    assert!(t.now("Ogre").is_goaded());
    t.go_to_attackers();
    assert!(!may_stop(&t));
    assert_eq!(prey(&t, "Ogre"), [Target::Player(C)]);
}

/// Rule 701.15b: with only two players it attacks whoever goaded it.
#[test]
fn goaded_creatures_attack_the_only_opponent() {
    let mut t = game(vec![
        creature("Ogre", 3, 3),
        order("Taunt", json!([{"combat": "goaded"}])),
    ])
    .field(A, &["Ogre"])
    .hand(B, &["Taunt"])
    .start();
    t.cast_and_resolve(B, "Taunt", &[t.target("Ogre")]);
    t.go_to_attackers();
    assert!(!may_stop(&t));
    assert_eq!(prey(&t, "Ogre"), [Target::Player(B)]);
}

/// Rule 511.3: "until end of combat" ends with the combat phase.
#[test]
fn until_end_of_combat() {
    let grow = json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [2, 0]}], "until": "end_of_combat"}}]);
    let mut t = game(vec![creature("Ogre", 3, 3), instant("Grow", &[a_creature()], grow)])
        .field(A, &["Ogre"])
        .hand(A, &["Grow"])
        .start();
    t.attack(&["Ogre"]);
    t.cast_and_resolve(A, "Grow", &[t.target("Ogre")]);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.pt("Ogre")), (15, (5, 3)));
    t.to(Step::PostcombatMain);
    assert_eq!(t.pt("Ogre"), (3, 3));
}

/// Rule 701.15a: it ends as the next turn of whoever goaded it begins.
#[test]
fn goading_ends() {
    let mut t = game(vec![
        creature("Ogre", 3, 3),
        order("Taunt", json!([{"combat": "goaded"}])),
    ])
    .field(A, &["Ogre"])
    .hand(B, &["Taunt"])
    .start();
    t.cast_and_resolve(B, "Taunt", &[t.target("Ogre")]);
    t.attack(&["Ogre"]);
    t.to(Step::PostcombatMain);
    assert!(t.now("Ogre").is_goaded());
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.now("Ogre").is_goaded());
}

/// Rules 701.15c and 701.15d: several players can goad a creature, but each of
/// them only once.
#[test]
fn goaded_by_several_players() {
    let taunt = |n| order(n, json!([{"combat": "goaded"}]));
    let mut t = game(vec![
        creature("Ogre", 3, 3),
        taunt("Taunt"),
        taunt("Jeer"),
        taunt("Boo"),
    ])
    .players(4)
    .field(A, &["Ogre"])
    .hand(B, &["Taunt", "Jeer"])
    .hand(C, &["Boo"])
    .start();
    t.cast_and_resolve(B, "Taunt", &[t.target("Ogre")]);
    t.cast_and_resolve(B, "Jeer", &[t.target("Ogre")]);
    assert_eq!(t.now("Ogre").combat.len(), 1);
    t.cast_and_resolve(C, "Boo", &[t.target("Ogre")]);
    t.go_to_attackers();
    assert_eq!(prey(&t, "Ogre"), [Target::Player(D)]);
}

/// Rule 508.1d: a creature that has to attack one player attacks that player,
/// also if another effect only wants it to attack.
#[test]
fn has_to_attack_a_player() {
    let lure = order("Dare", json!([{"combat": {"must_attack": {"player": "you"}}}]));
    let mut t = game(vec![creature("Ogre", 3, 3), lure])
        .players(3)
        .field(A, &["Ogre"])
        .hand(C, &["Dare"])
        .start();
    t.cast_and_resolve(C, "Dare", &[t.target("Ogre")]);
    t.go_to_attackers();
    assert!(!may_stop(&t));
    assert_eq!(prey(&t, "Ogre"), [Target::Player(C)]);
}

/// Rule 508.1d: goaded by one player and told to attack them by another effect.
/// Both have one requirement more for somebody, so any attack is as good.
#[test]
fn equal_requirements_leave_a_choice() {
    let lure = order("Dare", json!([{"combat": {"must_attack": {"player": "you"}}}]));
    let taunt = order("Taunt", json!([{"combat": "goaded"}]));
    let mut t = game(vec![creature("Ogre", 3, 3), lure, taunt])
        .players(3)
        .field(A, &["Ogre"])
        .hand(C, &["Dare", "Taunt"])
        .start();
    t.cast_and_resolve(C, "Dare", &[t.target("Ogre")]);
    t.cast_and_resolve(C, "Taunt", &[t.target("Ogre")]);
    t.go_to_attackers();
    assert_eq!(prey(&t, "Ogre"), [Target::Player(B), Target::Player(C)]);
    assert!(!may_stop(&t));
}

/// Rule 508.1d: nobody has to pay to attack.
#[test]
fn nobody_pays_because_of_goad() {
    let moat = card(
        "Toll",
        json!({"types": ["enchantment"], "abilities": [{"attack_cost": {"cost": "{2}"}}]}),
    );
    let mut t = game(vec![
        creature("Ogre", 3, 3),
        order("Taunt", json!([{"combat": "goaded"}])),
        moat,
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Ogre", "Rock"])
    .field(B, &["Toll"])
    .hand(B, &["Taunt"])
    .start();
    t.cast_and_resolve(B, "Taunt", &[t.target("Ogre")]);
    t.go_to_attackers();
    assert!(may_stop(&t));
    assert_eq!(prey(&t, "Ogre"), [Target::Player(B)]);
}

/// "Can't attack unless defending player controls an Island" and "can't attack
/// its owner" look at each player who could be attacked.
#[test]
fn attacks_only_some_players() {
    let island = json!({"at_least": [
        {"count_sel": {"cards_in": {"zone": "battlefield", "who": "that_player", "filter": {"subtype": "Island"}}}}, 1
    ]});
    let serpent = bound("Serpent", json!([{"combat": {"attacks_only_if": island}}]));
    let traitor = bound(
        "Traitor",
        json!([{"combat": {"cant_attack": {"near": {"owner_of": "this"}}}}]),
    );
    let isle = card("Isle", json!({"types": ["land"], "subtypes": ["Island"]}));
    let mut t = game(vec![serpent, traitor, isle])
        .players(3)
        .field(A, &["Serpent", "Traitor"])
        .field(C, &["Isle"])
        .start();
    t.go_to_attackers();
    assert_eq!(prey(&t, "Serpent"), [Target::Player(C)]);
    assert_eq!(prey(&t, "Traitor").len(), 2);
}

/// Rule 508.1c: a creature that can't attack alone needs another attacker.
#[test]
fn cannot_attack_alone() {
    let cards = vec![
        bound("Pup", json!([{"combat": {"attacks_only_with": {}}}])),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards.clone()).field(A, &["Pup"]).start();
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
    let mut t = game(cards).field(A, &["Pup", "Bear"]).start();
    t.go_to_attackers();
    let pup = Choice::Attack {
        attacker: t.on_field("Pup"),
        defender: Target::Player(B),
    };
    t.submit(pup);
    // Now the other one has to come along.
    assert!(!may_stop(&t));
    let bear = t.on_field("Bear");
    assert_eq!(t.options().len(), 1);
    t.submit(Choice::Attack {
        attacker: bear,
        defender: Target::Player(B),
    });
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 16);
}

/// Rule 508.1d: a goaded creature that can't attack alone makes another one
/// attack, because that meets more requirements.
#[test]
fn company_for_a_goaded_creature() {
    let pup = bound(
        "Pup",
        json!([{"combat": {"attacks_only_with": {}}}, {"rule": "must_attack"}]),
    );
    let mut t = game(vec![pup, creature("Bear", 2, 2)])
        .field(A, &["Pup", "Bear"])
        .start();
    t.go_to_attackers();
    assert!(!may_stop(&t));
    t.attack(&["Bear", "Pup"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 16);
}

/// "Can only attack alone": no other creature attacks with it. If others have
/// to attack, the larger number of requirements counts.
#[test]
fn attacks_only_alone() {
    let loner = bound("Loner", json!([{"combat": "attacks_only_alone"}]));
    let wild = |n| bound(n, json!([{"rule": "must_attack"}]));
    let cards = vec![loner, creature("Bear", 2, 2), wild("Boar"), wild("Bull")];
    let mut t = game(cards.clone()).field(A, &["Loner", "Bear"]).start();
    t.go_to_attackers();
    let loner = t.on_field("Loner");
    t.submit(Choice::Attack {
        attacker: loner,
        defender: Target::Player(B),
    });
    assert_ne!(*t.kind(), DecisionKind::DeclareAttackers);
    let mut t = game(cards.clone()).field(A, &["Loner", "Bear"]).start();
    t.go_to_attackers();
    let bear = t.on_field("Bear");
    t.submit(Choice::Attack {
        attacker: bear,
        defender: Target::Player(B),
    });
    assert_ne!(*t.kind(), DecisionKind::DeclareAttackers);
    let mut t = game(cards).field(A, &["Loner", "Boar", "Bull"]).start();
    t.go_to_attackers();
    assert!(prey(&t, "Loner").is_empty() && !prey(&t, "Bull").is_empty());
}

/// "Can attack as though it didn't have defender."
#[test]
fn defenders_that_attack() {
    let free = order("Unchain", json!([{"rule": "ignores_defender"}]));
    let mut t = game(vec![keywords(creature("Wall", 3, 3), &["defender"]), free])
        .field(A, &["Wall"])
        .hand(A, &["Unchain"])
        .start();
    t.cast_and_resolve(A, "Unchain", &[t.target("Wall")]);
    t.attack(&["Wall"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// "All creatures able to block it do so", rule 509.1c.
#[test]
fn everybody_blocks_the_lure() {
    let lure = bound("Bait", json!([{"combat": {"lures": "any"}}]));
    let mut t = game(vec![
        lure,
        creature("Bear", 2, 2),
        creature("Left", 1, 1),
        creature("Right", 1, 1),
        bound("Coward", json!([{"rule": "cant_block"}])),
    ])
    .field(A, &["Bait", "Bear"])
    .field(B, &["Left", "Right", "Coward"])
    .start();
    t.attack(&["Bait", "Bear"]);
    t.go_to_blockers();
    assert!(!may_stop(&t));
    assert_eq!(blocks(&t), pairs(&[("Left", "Bait"), ("Right", "Bait")]));
    t.block(&[("Left", "Bait"), ("Right", "Bait")]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

/// Rule 509.1c: one creature between two lures can choose, but one that can
/// block two creatures blocks both.
#[test]
fn two_lures() {
    let lure = |n| bound(n, json!([{"combat": {"lures": "any"}}]));
    let cards = vec![
        lure("Bait"),
        lure("Decoy"),
        creature("Guard", 1, 1),
        bound("Twin", json!([{"block_more": 1}])),
    ];
    let mut t = game(cards)
        .field(A, &["Bait", "Decoy"])
        .field(B, &["Guard", "Twin"])
        .start();
    t.attack(&["Bait", "Decoy"]);
    t.go_to_blockers();
    assert_eq!(blocks(&t).len(), 4);
    let (guard, twin, bait) = (t.on_field("Guard"), t.on_field("Twin"), t.on_field("Bait"));
    for blocker in [guard, twin] {
        t.submit(Choice::Block {
            blocker,
            attacker: bait,
        });
    }
    assert!(!may_stop(&t));
    assert_eq!(blocks(&t), pairs(&[("Twin", "Decoy")]));
}

/// "Must be blocked if able" needs one blocker, and with menace two.
#[test]
fn must_be_blocked() {
    let cards = |menace: bool| {
        let k: &[&str] = if menace { &["menace"] } else { &[] };
        vec![
            keywords(bound("Bully", json!([{"combat": {"must_be_blocked": "any"}}])), k),
            creature("Left", 1, 1),
            creature("Right", 1, 1),
        ]
    };
    let mut t = game(cards(false))
        .field(A, &["Bully"])
        .field(B, &["Left", "Right"])
        .start();
    t.attack(&["Bully"]);
    t.go_to_blockers();
    assert!(!may_stop(&t));
    let (left, bully) = (t.on_field("Left"), t.on_field("Bully"));
    t.submit(Choice::Block {
        blocker: left,
        attacker: bully,
    });
    assert!(may_stop(&t));
    let mut t = game(cards(true))
        .field(A, &["Bully"])
        .field(B, &["Left", "Right"])
        .start();
    t.attack(&["Bully"]);
    t.go_to_blockers();
    assert!(!may_stop(&t));
    t.block(&[("Left", "Bully"), ("Right", "Bully")]);
    // A single creature can't block it, so nothing has to.
    let mut t = game(cards(true)).field(A, &["Bully"]).field(B, &["Left"]).start();
    t.attack(&["Bully"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

/// "Must be blocked by a Goblin if able."
#[test]
fn must_be_blocked_by_someone() {
    let goblin = json!({"subtype": "Goblin"});
    let mut t = game(vec![
        bound("Bully", json!([{"combat": {"must_be_blocked": goblin}}])),
        creature("Bear", 2, 2),
        with(creature("Gob", 1, 1), json!({"subtypes": ["Goblin"]})),
    ])
    .field(A, &["Bully"])
    .field(B, &["Bear", "Gob"])
    .start();
    t.attack(&["Bully"]);
    t.go_to_blockers();
    let (bear, bully) = (t.on_field("Bear"), t.on_field("Bully"));
    // The other one can block it too.
    t.submit(Choice::Block {
        blocker: bear,
        attacker: bully,
    });
    assert!(!may_stop(&t));
    assert_eq!(blocks(&t), pairs(&[("Gob", "Bully")]));
}

/// "Target creature blocks this creature if able", and "target creature can't
/// block target creature".
#[test]
fn told_whom_to_block() {
    let two = |name: &str, rule: &str| {
        let gives = json!([{"combat": {rule: {"target": 1}}}]);
        instant(
            name,
            &[a_creature(), a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": gives}}]),
        )
    };
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Guard", 1, 1),
        two("Challenge", "must_block"),
        two("Distract", "cant_block"),
    ])
    .field(A, &["Bear", "Wolf"])
    .field(B, &["Guard"])
    .hand(A, &["Challenge", "Distract"])
    .start();
    let (bear, guard) = (t.target("Bear"), t.target("Guard"));
    t.cast_and_resolve(A, "Challenge", &[guard, bear]);
    t.attack(&["Bear", "Wolf"]);
    t.go_to_blockers();
    assert_eq!(blocks(&t), pairs(&[("Guard", "Bear")]));
    assert!(!may_stop(&t));
    // Another game in which it can't block that one.
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Guard", 1, 1),
        two("Distract", "cant_block"),
    ])
    .field(A, &["Bear", "Wolf"])
    .field(B, &["Guard"])
    .hand(A, &["Distract"])
    .start();
    t.cast_and_resolve(A, "Distract", &[t.target("Guard"), t.target("Wolf")]);
    t.attack(&["Bear", "Wolf"]);
    t.go_to_blockers();
    assert_eq!(blocks(&t), pairs(&[("Guard", "Bear")]));
    assert!(may_stop(&t));
}

/// "Blocks each combat if able": any attacker will do.
#[test]
fn has_to_block_something() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        keywords(creature("Bird", 2, 2), &["flying"]),
        bound("Guard", json!([{"rule": "must_block"}])),
    ])
    .field(A, &["Bear", "Bird"])
    .field(B, &["Guard"])
    .start();
    t.attack(&["Bear", "Bird"]);
    t.go_to_blockers();
    assert!(!may_stop(&t));
    assert_eq!(blocks(&t), pairs(&[("Guard", "Bear")]));
}

/// "Can't be blocked by more than one creature" and "can't be blocked except
/// by three or more creatures".
#[test]
fn how_many_can_block() {
    let cards = vec![
        bound("Fox", json!([{"combat": {"max_blockers": 1}}])),
        bound("Mob", json!([{"combat": {"min_blockers": 3}}])),
        creature("One", 1, 1),
        creature("Two", 1, 1),
        creature("Three", 1, 1),
    ];
    let mut t = game(cards.clone()).field(A, &["Fox"]).field(B, &["One", "Two"]).start();
    t.attack(&["Fox"]);
    t.go_to_blockers();
    let (one, fox) = (t.on_field("One"), t.on_field("Fox"));
    t.submit(Choice::Block {
        blocker: one,
        attacker: fox,
    });
    assert_ne!(*t.kind(), DecisionKind::DeclareBlockers);
    let mut t = game(cards.clone()).field(A, &["Mob"]).field(B, &["One", "Two"]).start();
    t.attack(&["Mob"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    let mut t = game(cards)
        .field(A, &["Mob"])
        .field(B, &["One", "Two", "Three"])
        .start();
    t.attack(&["Mob"]);
    t.go_to_blockers();
    assert!(may_stop(&t));
    let mob = t.on_field("Mob");
    for name in ["One", "Two", "Three"] {
        let blocker = t.on_field(name);
        t.submit(Choice::Block { blocker, attacker: mob });
        // It is not enough before the third one.
        assert!(name == "Three" || !may_stop(&t));
    }
}

/// "Can't block alone."
#[test]
fn cannot_block_alone() {
    let cards = vec![
        creature("Bear", 2, 2),
        bound("Pup", json!([{"combat": {"blocks_only_with": {}}}])),
        creature("Guard", 1, 1),
    ];
    let mut t = game(cards.clone()).field(A, &["Bear"]).field(B, &["Pup"]).start();
    t.attack(&["Bear"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    let mut t = game(cards).field(A, &["Bear"]).field(B, &["Pup", "Guard"]).start();
    t.attack(&["Bear"]);
    t.go_to_blockers();
    let (pup, bear) = (t.on_field("Pup"), t.on_field("Bear"));
    t.submit(Choice::Block {
        blocker: pup,
        attacker: bear,
    });
    assert!(!may_stop(&t));
    assert_eq!(blocks(&t), pairs(&[("Guard", "Bear")]));
}

/// "You may have it assign its combat damage as though it weren't blocked."
#[test]
fn damage_past_the_blockers() {
    let cards = vec![
        bound("Wurm", json!([{"rule": "as_though_unblocked"}])),
        creature("Bear", 2, 2),
    ];
    for (n, life) in [(2, 18), (0, 20)] {
        let mut t = game(cards.clone()).field(A, &["Wurm"]).field(B, &["Bear"]).start();
        t.attack(&["Wurm"]);
        t.block(&[("Bear", "Wurm")]);
        t.go_to_damage_choice();
        assert_eq!(t.damage_choices(Target::Player(B)), [0, 2]);
        t.submit(Choice::Number(n));
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), life);
        assert_eq!(t.in_graveyard(B, "Bear"), n == 0);
    }
}

/// "Crews Vehicles as though its power were 2 greater" does not change its
/// power for anything else.
#[test]
fn strong_at_the_wheel() {
    let pilot = bound("Pilot", json!([{"crew_power": 2}]));
    let car = card(
        "Car",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 4, "toughness": 4, "keywords": [{"crew": 4}]}),
    );
    let mut t = game(vec![pilot, car, creature("Bear", 2, 2)])
        .field(A, &["Pilot", "Car", "Bear"])
        .start();
    assert_eq!(t.pt("Pilot"), (2, 2));
    t.activate(A, "Car", &[]);
    let pilot = t.on_field("Pilot");
    t.submit(Choice::Object(pilot));
    if t.options().contains(&Choice::Done) {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert!(t.now("Car").is_creature());
    assert!(!t.object("Bear").tapped);
}
