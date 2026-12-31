//! State-based actions.

use crate::table::*;
use rules_core::*;
use serde_json::json;

/// S1, rule 104.4a: everybody losing at once is a draw.
#[test]
fn both_players_at_zero_is_a_draw() {
    let doom = instant(
        "Doom",
        &[],
        json!([{"lose_life": {"who": "each_player", "amount": 20}}]),
    );
    let mut t = game(vec![doom]).hand(A, &["Doom"]).start();
    t.cast_and_resolve(A, "Doom", &[]);
    assert_eq!(t.game.result(), Some(GameResult::Draw));
}

/// S2, rule 704.4: what happens in the middle of a resolution is not checked.
#[test]
fn zero_life_during_a_resolution_is_survived() {
    let dip = instant(
        "Dip",
        &[],
        json!([{"lose_life": {"amount": 25}}, {"gain_life": {"amount": 10}}]),
    );
    let mut t = game(vec![dip]).hand(A, &["Dip"]).start();
    t.cast_and_resolve(A, "Dip", &[]);
    assert_eq!(t.life(A), 5);
    assert_eq!(t.game.result(), None);
}

/// S3, rule 104.3c: draw what is there, then lose at the next check.
#[test]
fn drawing_from_an_empty_library_loses() {
    let study = instant("Study", &[], json!([{"draw": {"count": 2}}]));
    let mut t = game(vec![study]).hand(A, &["Study"]).library_size(A, 1).start();
    t.cast_and_resolve(A, "Study", &[]);
    let draws = t.log.iter().filter(|e| matches!(e, Event::Drew { .. })).count();
    assert_eq!(draws, 1);
    assert!(t.log.contains(&Event::PlayerLost {
        player: A,
        reason: LossReason::EmptyLibrary
    }));
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
}

fn change(name: &str, p: i32, t: i32) -> serde_json::Value {
    instant(
        name,
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [p, t]}]}}]),
    )
}

fn hurt(n: i32) -> serde_json::Value {
    instant(
        "Hurt",
        &[a_creature()],
        json!([{"damage": {"amount": n, "to": {"target": 0}}}]),
    )
}

/// S4, rule 704.5f: toughness 0 is not destruction, so indestructible does not help.
#[test]
fn indestructible_does_not_save_from_zero_toughness() {
    let golem = keywords(creature("Golem", 2, 2), &["indestructible"]);
    let mut t = game(vec![golem, change("Wither", -2, -2)])
        .field(B, &["Golem"])
        .hand(A, &["Wither"])
        .start();
    t.cast_and_resolve(A, "Wither", &[t.target("Golem")]);
    assert!(t.in_graveyard(B, "Golem"));
    assert!(!t.log.iter().any(|e| matches!(e, Event::Destroyed { .. })));
}

/// S5, rule 704.5g: damage stays, so losing toughness later destroys.
#[test]
fn marked_damage_and_lower_toughness_destroy() {
    let mut t = game(vec![creature("Ogre", 3, 3), hurt(2), change("Shrink", -1, -1)])
        .field(B, &["Ogre"])
        .hand(A, &["Hurt", "Shrink"])
        .start();
    let ogre = t.on_field("Ogre");
    t.cast_and_resolve(A, "Hurt", &[t.target("Ogre")]);
    assert!(t.lives("Ogre"));
    t.cast_and_resolve(A, "Shrink", &[t.target("Ogre")]);
    assert!(t.in_graveyard(B, "Ogre"));
    assert!(t.log.contains(&Event::Destroyed { object: ogre }));
}

/// S6 and S7, rules 704.5g and 514.2: a bonus in the same resolution saves a
/// creature, and in cleanup damage and bonus go away together.
#[test]
fn toughness_bonus_saves_and_wears_off_together_with_damage() {
    let brace = instant(
        "Brace",
        &[a_creature()],
        json!([
            {"damage": {"amount": 2, "to": {"target": 0}}},
            {"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, 2]}]}}
        ]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), brace])
        .field(A, &["Bear"])
        .hand(A, &["Brace"])
        .start();
    t.cast_and_resolve(A, "Brace", &[t.target("Bear")]);
    assert_eq!((t.pt("Bear"), t.object("Bear").damage), ((2, 4), 2));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.pt("Bear"), t.object("Bear").damage), ((2, 2), 0));
}

/// S8, rule 704.5j: the controller keeps one legendary permanent of their
/// choice. The other is neither destroyed nor sacrificed.
#[test]
fn legend_rule_lets_the_controller_choose() {
    let queen = with(creature("Queen", 2, 2), json!({"supertypes": ["legendary"]}));
    for keep in 0..2 {
        let mut t = game(vec![queen.clone()])
            .field(A, &["Queen"])
            .hand(A, &["Queen"])
            .start();
        t.cast_and_resolve(A, "Queen", &[]);
        assert_eq!((t.kind(), t.player_to_act()), (&DecisionKind::KeepLegend, A));
        let both = t.all_on_field("Queen");
        assert_eq!(both.len(), 2);
        t.submit(Choice::Object(both[keep]));
        assert_eq!(t.on_field("Queen"), both[keep]);
        assert!(t.in_graveyard(A, "Queen"));
        assert!(!t
            .log
            .iter()
            .any(|e| matches!(e, Event::Destroyed { .. } | Event::Sacrificed { .. })));
    }
}

/// S8b, rule 704.5j: each player may have one.
#[test]
fn legend_rule_counts_per_controller() {
    let queen = with(creature("Queen", 2, 2), json!({"supertypes": ["legendary"]}));
    let t = game(vec![queen]).field(A, &["Queen"]).field(B, &["Queen"]).start();
    assert_eq!(t.all_on_field("Queen").len(), 2);
}

/// S9, rules 704.5m and 704.5n: Equipment stays without its creature, an Aura does not.
#[test]
fn equipment_stays_and_aura_goes() {
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    );
    let blessing = card(
        "Blessing",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![creature("Bear", 2, 2), sword, blessing, kill])
        .field(A, &["Bear", "Sword"])
        .hand(A, &["Blessing", "Kill"])
        .start();
    let bear = t.on_field("Bear");
    t.activate(A, "Sword", &[Target::Object(bear)]);
    t.resolve_all();
    t.cast_and_resolve(A, "Blessing", &[Target::Object(bear)]);
    assert_eq!(t.object("Sword").attached_to, Some(bear));
    assert_eq!(t.object("Blessing").attached_to, Some(bear));
    t.cast_and_resolve(A, "Kill", &[Target::Object(bear)]);
    assert_eq!(t.object("Sword").attached_to, None);
    assert!(t.in_graveyard(A, "Blessing"));
}

/// S10, rule 704.5q: +1/+1 and -1/-1 counters cancel in pairs.
#[test]
fn opposite_counters_cancel() {
    let add = |name: &str, kind: &str, n: i32| {
        instant(
            name,
            &[a_creature()],
            json!([{"put_counters": {"on": {"target": 0}, "kind": kind, "count": n}}]),
        )
    };
    let mut t = game(vec![
        creature("Bear", 2, 2),
        add("Up", "+1/+1", 3),
        add("Down", "-1/-1", 1),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Up", "Down"])
    .start();
    t.cast_and_resolve(A, "Up", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Down", &[t.target("Bear")]);
    let counters = &t.object("Bear").counters;
    assert_eq!(counters.get("+1/+1"), Some(&2));
    assert_eq!(counters.get("-1/-1"), None);
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// Rule 704.3: state-based actions are checked after a mana ability too, before
/// the player gets priority again.
#[test]
fn a_mana_ability_that_kills() {
    let tomb = card(
        "Tomb",
        json!({"types": ["land"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [
            {"add_mana": {"mana": ["{C}{C}"]}},
            {"damage": {"amount": 2, "to": "you"}}
        ]}}}]}),
    );
    let mut t = game(vec![tomb]).field(A, &["Tomb"]).life(A, 2).start();
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { .. });
    let tap = t.options().iter().find(tap).cloned();
    t.submit(tap.unwrap());
    assert!(t.game.player(A).lost, "{:?}", t.kind());
}
