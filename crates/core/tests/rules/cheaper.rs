//! What is sacrificed or tapped for a spell makes it cheaper: emerge and
//! harmonize (rules 702.119, 702.180). Then encore and ripple (702.141, 702.60).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn has(c: Json, keyword: Json) -> Json {
    with(c, json!({ "keywords": [keyword] }))
}
fn rock() -> Json {
    mana_rock("Rock", "{C}")
}
/// Its emerge cost is 6, and it costs 8.
fn crab() -> Json {
    has(
        costs(creature("Crab", 5, 5), "{8}"),
        json!({"emerge": [{"mana": "{6}"}]}),
    )
}
fn bear(cost: &str) -> Json {
    costs(creature("Bear", 2, 2), cost)
}
fn song() -> Json {
    let s = instant("Song", &[], json!([{"gain_life": {"amount": 1}}]));
    has(costs(s, "{9}"), json!({"harmonize": [{"mana": "{4}"}]}))
}
fn picks(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Object(o) => t.game.name(*o),
        _ => "-".into(),
    };
    t.options().iter().map(name).collect()
}
fn first(t: &mut Table) {
    t.submit(t.options()[0].clone());
}
/// Pays the mana, and says how much it was.
fn pay(t: &mut Table) -> String {
    let DecisionKind::PayMana { cost, .. } = t.kind().clone() else {
        panic!("{:?}", t.kind())
    };
    t.submit(Choice::AutoPay);
    cost
}

/// Only creatures that make it cheap enough can be picked.
#[test]
fn emerge() {
    let mut t = game(vec![
        crab(),
        bear("{2}"),
        costs(creature("Giant", 1, 1), "{3}"),
        creature("Imp", 1, 1),
        rock(),
    ])
    .field(A, &["Bear", "Giant", "Imp", "Rock", "Rock", "Rock", "Rock"])
    .hand(A, &["Crab"])
    .start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert_eq!(t.ways("Crab").len(), 1);
    t.cast_by(A, "Crab", "emerge");
    assert_eq!(picks(&t), ["Bear", "Giant"]);
    t.submit(Choice::Object(t.on_field("Giant")));
    assert_eq!(pay(&mut t), "{3}");
    assert!(t.in_graveyard(A, "Giant"));
    t.resolve();
    assert!(t.lives("Crab") && t.lives("Bear"));
    assert_eq!(t.object("Crab").cast.with.len(), 1);
}

/// Rule 601.2h: a creature can add mana and be sacrificed then, and one that
/// has to be sacrificed for mana cannot do both.
#[test]
fn emerge_with_a_creature_that_adds_mana() {
    let taps = json!([{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]);
    let goes =
        json!([{"activated": {"cost": ["sacrifice_this"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]);
    let elf = with(costs(creature("Elf", 1, 1), "{2}"), json!({ "abilities": taps }));
    let spawn = with(costs(creature("Spawn", 1, 1), "{2}"), json!({ "abilities": goes }));
    for (name, works) in [("Elf", true), ("Spawn", false)] {
        let mut t = game(vec![crab(), elf.clone(), spawn.clone(), rock()])
            .field(A, &[name, "Rock", "Rock", "Rock"])
            .hand(A, &["Crab"])
            .start();
        t.go_to_turn(3, Step::PrecombatMain);
        t.give_priority(A);
        assert_eq!(t.castable("Crab"), works, "{name}");
    }
}

/// Coloured mana has to be paid anyway, and what is left over is lost.
#[test]
fn only_generic_mana() {
    let crab = has(creature("Crab", 5, 5), json!({"emerge": [{"mana": "{1}{U}"}]}));
    let mut t = game(vec![costs(crab, "{8}"), bear("{5}"), mana_rock("Pearl", "{U}")])
        .field(A, &["Bear", "Pearl", "Pearl"])
        .hand(A, &["Crab"])
        .start();
    t.cast_by(A, "Crab", "emerge");
    first(&mut t);
    assert_eq!(pay(&mut t), "{U}");
}

/// Rule 118.7: what adds to the cost counts first, and "costs at least" last.
#[test]
fn other_changes() {
    let tax = card(
        "Tax",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "by": 1}}]}),
    );
    let ball = card(
        "Ball",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "at_least": 3}}]}),
    );
    for (field, cost) in [("Tax", "{1}"), ("Ball", "{3}")] {
        let mut t = game(vec![crab(), bear("{6}"), tax.clone(), ball.clone(), rock()])
            .field(A, &["Bear", field, "Rock", "Rock", "Rock"])
            .hand(A, &["Crab"])
            .start();
        t.cast_by(A, "Crab", "emerge");
        assert_eq!(picks(&t), ["Bear"]);
        first(&mut t);
        assert_eq!(pay(&mut t), cost);
    }
}

/// Two mana are not enough if three have to be paid.
#[test]
fn at_least_three() {
    let ball = card(
        "Ball",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "at_least": 3}}]}),
    );
    let mut t = game(vec![crab(), bear("{6}"), ball, rock()])
        .field(A, &["Bear", "Ball", "Rock", "Rock"])
        .hand(A, &["Crab"])
        .start();
    t.give_priority(A);
    assert!(!t.castable("Crab"));
}

/// Rule 702.119b: another permanent instead of a creature.
#[test]
fn emerge_from() {
    let k = json!({"emerge_from": {"cost": [{"mana": "{5}"}], "filter": {"type": "artifact"}}});
    let crab = has(costs(creature("Crab", 5, 5), "{8}"), k);
    let mut t = game(vec![crab, bear("{6}"), costs(rock(), "{4}")])
        .field(A, &["Bear", "Rock", "Rock"])
        .hand(A, &["Crab"])
        .start();
    t.cast_by(A, "Crab", "emerge");
    assert_eq!(picks(&t), ["Rock", "Rock"]);
    first(&mut t);
    assert_eq!(pay(&mut t), "{1}");
}

/// Rule 702.180a: with or without a creature, and then it is exiled.
#[test]
fn harmonize() {
    let cards = vec![song(), bear("{0}"), creature("Wall", 0, 4), rock()];
    let mut s = game(cards).field(A, &["Bear", "Wall", "Rock", "Rock", "Rock", "Rock"]);
    s.seat(A).graveyard = vec!["Song".into(), "Song".into()];
    let mut t = s.start();
    t.give_priority(A);
    let names = [("Song", "harmonize"); 4].map(|(a, b)| (a.to_string(), b.to_string()));
    assert_eq!(t.ways("Song"), names);
    // Two rocks are left for the second one, which needs the bear.
    t.cast_by(A, "Song", "harmonize");
    t.resolve_all();
    assert!(t.in_exile("Song"));
    assert!(!t.object("Bear").tapped);
    t.give_priority(A);
    assert!(!t.castable("Song"));
}

/// The creature may be sick, but it must not be tapped.
#[test]
fn harmonize_with_a_creature() {
    let mut s = game(vec![song(), bear("{0}"), rock()]).field(A, &["Rock", "Rock"]);
    s.seat(A).graveyard = vec!["Song".into()];
    s.seat(A).hand = vec!["Bear".into()];
    let mut t = s.start();
    t.give_priority(A);
    assert!(!t.castable("Song"));
    t.cast_and_resolve(A, "Bear", &[]);
    t.give_priority(A);
    t.cast_by(A, "Song", "harmonize");
    first(&mut t);
    assert_eq!(pay(&mut t), "{2}");
    assert!(t.object("Bear").tapped);
    t.resolve_all();
    assert!(t.in_exile("Song"));
}

/// Rule 107.1b: negative power takes nothing off.
#[test]
fn harmonize_with_negative_power() {
    let mut s = game(vec![song(), creature("Slug", -1, 2), rock()]).field(A, &["Slug", "Rock", "Rock", "Rock", "Rock"]);
    s.seat(A).graveyard = vec!["Song".into()];
    let mut t = s.start();
    t.give_priority(A);
    let with = t
        .options()
        .iter()
        .rfind(|c| matches!(c, Choice::CastAs { .. }))
        .unwrap()
        .clone();
    t.submit(with);
    if t.asked() == "pay_with" {
        first(&mut t);
    }
    assert_eq!(pay(&mut t), "{4}");
}

/// Rule 702.141a: one token for each opponent, and each has to attack them.
#[test]
fn encore() {
    let ghost = has(creature("Ghost", 1, 1), json!({"encore": [{"mana": "{1}"}]}));
    let mut s = game(vec![ghost, rock()]).players(3).field(A, &["Rock"]);
    s.seat(A).graveyard = vec!["Ghost".into()];
    let mut t = s.start();
    t.give_priority(A);
    let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == "Ghost");
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
    t.whatever();
    assert!(t.in_exile("Ghost"));
    t.resolve_all();
    let tokens = t.all_on_field("Ghost");
    assert_eq!(tokens.len(), 2);
    t.go_to_attackers();
    t.whatever();
    t.until(|t| t.life(B) + t.life(C) < 40);
    assert_eq!((t.life(B), t.life(C)), (19, 19));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Ghost"));
}

/// Rule 702.60a: the ones that were found are cast, and the rest goes down.
#[test]
fn ripple() {
    let surge = has(
        instant("Surge", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"ripple": 4}),
    );
    let mut t = game(vec![costs(surge, "{1}"), bear("{0}"), rock()])
        .field(A, &["Rock"])
        .hand(A, &["Surge"])
        .library_size(A, 0)
        .on_top(A, &["Bear", "Surge", "Rock"])
        .start();
    t.cast(A, "Surge", &[]);
    t.pass();
    t.pass();
    t.yes();
    assert_eq!(t.asked(), "may_cast");
    let c = t.options()[0].clone();
    t.submit(c);
    t.until(|t| t.life(A) == 22);
    let left: Vec<String> = t.game.player(A).library.iter().map(|c| t.game.name(*c)).collect();
    assert_eq!(left.len(), 2, "{left:?}");
}
