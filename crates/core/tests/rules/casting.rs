//! Casting, activating and resolving.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}

fn fizzled(t: &Table) -> bool {
    t.log.iter().any(|e| matches!(e, Event::DidNotResolve { .. }))
}

/// C1, rule 608.2b: with every target illegal nothing of the spell happens.
#[test]
fn spell_without_legal_targets_does_nothing() {
    let sting = instant(
        "Sting",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}, {"gain_life": {"amount": 5}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), sting, kill()])
        .field(B, &["Bear"])
        .hand(A, &["Sting"])
        .hand(B, &["Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Sting", &[bear]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert!(fizzled(&t));
    assert_eq!(t.life(A), 20);
    assert!(t.in_graveyard(A, "Sting"));
}

/// C2, rule 608.2b: with one of two targets illegal the rest still happens.
#[test]
fn spell_with_one_legal_target_affects_only_that_one() {
    let fork = instant(
        "Fork",
        &[a_creature(), a_creature()],
        json!([
            {"damage": {"amount": 1, "to": {"target": 0}}},
            {"damage": {"amount": 1, "to": {"target": 1}}},
            {"gain_life": {"amount": 5}}
        ]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ogre", 3, 3), fork, kill()])
        .field(B, &["Bear", "Ogre"])
        .hand(A, &["Fork"])
        .hand(B, &["Kill"])
        .start();
    let (bear, ogre) = (t.target("Bear"), t.target("Ogre"));
    t.cast(A, "Fork", &[bear, ogre]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert!(!fizzled(&t));
    assert_eq!(t.object("Ogre").damage, 1);
    assert_eq!(t.life(A), 25);
    let hits = t.log.iter().filter(|e| matches!(e, Event::Damage { .. })).count();
    assert_eq!(hits, 1);
}

/// C3, rules 400.7 and 608.2b: a permanent that left and came back is a new
/// object, so the spell has lost its target.
#[test]
fn returned_permanent_is_not_the_old_target() {
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), blink, kill()])
        .field(B, &["Bear"])
        .hand(A, &["Kill"])
        .hand(B, &["Blink"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Kill", &[bear]);
    t.cast(B, "Blink", &[bear]);
    t.resolve_all();
    assert!(fizzled(&t));
    assert_ne!(t.target("Bear"), bear);
}

/// C4, rule 118.7a: a generic reduction never touches the coloured part.
#[test]
fn reduction_leaves_coloured_mana() {
    let helper = card(
        "Helper",
        json!({"types": ["artifact"], "abilities": [{"change_cost": {"spells": "any", "by": -3}}]}),
    );
    let ogre = with(creature("Ogre", 3, 3), json!({"cost": "{2}{R}"}));
    let start = |rock: &'static str| {
        game(vec![
            helper.clone(),
            ogre.clone(),
            mana_rock("Red Rock", "{R}"),
            mana_rock("Grey Rock", "{C}"),
        ])
        .field(A, &["Helper", rock])
        .hand(A, &["Ogre"])
        .start()
    };
    let mut t = start("Red Rock");
    t.cast_and_resolve(A, "Ogre", &[]);
    assert!(t.lives("Ogre"));
    assert!(t.object("Red Rock").tapped);

    let t = start("Grey Rock");
    assert!(!t.options().iter().any(|c| matches!(c, Choice::Cast(_))));
}

/// C6, rules 113.7a and 608.2h: an ability exists apart from its source and
/// uses what the source last looked like.
#[test]
fn ability_outlives_its_source() {
    let slinger = with(
        creature("Slinger", 3, 3),
        json!({"abilities": [{"activated": {"cost": [], "do": {
            "targets": [{"what": "any_target"}],
            "effects": [{"damage": {"amount": {"power_of": "this"}, "to": {"target": 0}}}]
        }}}]}),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 1]}]}}]),
    );
    let mut t = game(vec![slinger, grow, kill()])
        .field(A, &["Slinger"])
        .hand(A, &["Grow"])
        .hand(B, &["Kill"])
        .start();
    let slinger = t.target("Slinger");
    t.cast_and_resolve(A, "Grow", &[slinger]);
    t.activate(A, "Slinger", &[Target::Player(B)]);
    t.cast(B, "Kill", &[slinger]);
    t.resolve();
    assert!(!t.lives("Slinger"));
    t.resolve_all();
    assert_eq!(t.life(B), 16);
}

/// C7, rule 734.1: an unfinished spell can be taken back completely.
#[test]
fn unfinished_spell_is_reversed() {
    let blast = with(
        instant(
            "Blast",
            &[json!("any_target")],
            json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
        ),
        json!({"cost": "{R}{R}"}),
    );
    let mut t = game(vec![
        blast,
        mana_rock("Red Rock", "{R}"),
        mana_rock("Other Rock", "{R}"),
    ])
    .field(A, &["Red Rock", "Other Rock"])
    .hand(A, &["Blast"])
    .start();
    let before = (t.game.decision().cloned(), t.game.player(A).clone());
    let blast = t.game.player(A).hand[0];
    t.submit(Choice::Cast(blast));
    t.submit(Choice::Target(Target::Player(B)));
    let rock = t.options().iter().find(|c| matches!(c, Choice::TapForMana { .. }));
    t.submit(rock.expect("paying by hand is possible").clone());
    assert_eq!(t.game.player(A).mana.total(), 1);
    t.game.take_back().unwrap();
    assert_eq!((t.game.decision().cloned(), t.game.player(A).clone()), before);
    assert!(t.game.stack().is_empty());
    assert!(!t.object("Red Rock").tapped && !t.object("Other Rock").tapped);
}

/// C8, rule 605.1a: an ability that also draws a card is no mana ability.
#[test]
fn mana_and_a_card_uses_the_stack() {
    let egg = card(
        "Egg",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "do": {
            "effects": [{"add_mana": {"mana": ["{G}"]}}, {"draw": {}}]
        }}}]}),
    );
    let mut t = game(vec![egg]).field(A, &["Egg"]).start();
    let hand = t.hand_size(A);
    t.activate(A, "Egg", &[]);
    assert_eq!(t.game.stack().len(), 1);
    assert_eq!((t.game.player(A).mana.total(), t.hand_size(A)), (0, hand));
    t.resolve();
    assert_eq!((t.game.player(A).mana.total(), t.hand_size(A)), (1, hand + 1));
}

/// C9, rule 302.6: a creature that came this turn cannot pay {T} without haste.
#[test]
fn summoning_sick_creature_cannot_tap_for_a_cost() {
    let ability = json!([
        {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
    ]);
    let slow = with(creature("Slow", 1, 1), json!({ "abilities": ability }));
    let fast = with(
        creature("Fast", 1, 1),
        json!({"abilities": ability, "keywords": ["haste"]}),
    );
    let mut t = game(vec![slow, fast]).hand(A, &["Slow", "Fast"]).start();
    t.cast_and_resolve(A, "Slow", &[]);
    t.cast_and_resolve(A, "Fast", &[]);
    assert_eq!(t.activations("Slow"), []);
    assert_eq!(t.activations("Fast").len(), 1);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.activations("Slow").len(), 1);
}
