//! State-based actions.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value};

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

fn ring() -> Value {
    json!({"name": "Ring", "types": ["enchantment"], "cost": "{0}", "abilities": [
        {"triggered": {"when": {"enters": "this"}, "do": {
            "effects": [{"exile": {"target": 0}}],
            "targets": [{"what": {"permanent": {"all": [{"not": {"type": "land"}}, "other"]}}}]}}},
        {"triggered": {"when": {"leaves": "this"}, "do": {"effects": [{"put_onto_battlefield": {
            "what": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}}}]}}}]})
}

/// Rule 104.4b: three of these exile each other for ever, and nobody can do
/// anything about it but pass.
#[test]
fn passing_for_ever_is_a_draw() {
    let mut t = game(vec![ring()]).hand(A, &["Ring", "Ring", "Ring"]).start();
    for draw in [false, false, true] {
        assert_eq!(t.game.result(), None);
        t.cast(A, "Ring", &[]);
        for _ in 0..2000 {
            let Some(d) = t.game.decision() else { break };
            if d.kind == DecisionKind::Priority && t.game.stack().is_empty() {
                break;
            }
            let pass = d.options.iter().position(|c| *c == Choice::Pass).unwrap_or(0);
            t.game.choose(pass).unwrap();
        }
        assert_eq!(t.game.result().is_some(), draw);
    }
    assert_eq!(t.game.result(), Some(GameResult::Draw));
}

/// The same when there is one more token each time, or only more life.
#[test]
fn growing_for_ever_is_a_draw() {
    let more = |name: &str, when: Value, does: &Value| {
        json!({"name": name, "types": ["enchantment"], "cost": "{0}", "abilities": [
            {"triggered": {"when": when, "do": {"effects": [does]}}}]})
    };
    let rat = json!({"create_token": {"token": "Rat"}});
    let life = json!({"gain_life": {"amount": 1}});
    let cards = vec![
        more("Nest", json!({"enters": {"type": "creature"}}), &rat),
        more("Well", json!({"gains_life": "you"}), &life),
        instant("Litter", &[], json!([rat])),
        instant("Sip", &[], json!([life])),
        with(creature("Rat", 1, 1), json!({"token": true})),
    ];
    for (field, spell) in [("Nest", "Litter"), ("Well", "Sip")] {
        let mut t = game(cards.clone()).field(A, &[field]).hand(A, &[spell]).start();
        t.cast(A, spell, &[]);
        for _ in 0..20_000 {
            let Some(d) = t.game.decision() else { break };
            let pass = d.options.iter().position(|c| *c == Choice::Pass).unwrap();
            t.game.choose(pass).unwrap();
        }
        assert_eq!(t.game.result(), Some(GameResult::Draw), "{field}");
    }
}

/// What gets on, however slowly, is no endless loop. It is one if the player who has
/// less and less life can't lose.
#[test]
fn passing_for_long_is_not() {
    let drain = json!({"name": "Drain", "types": ["enchantment"], "cost": "{0}", "abilities": [
        {"triggered": {"when": {"gains_life": "you"}, "do": {"effects": [
            {"lose_life": {"who": "each_opponent", "amount": 1}}, {"gain_life": {"amount": 1}}]}}}]});
    let sip = instant("Sip", &[], json!([{"gain_life": {"amount": 1}}]));
    let angel = json!({"name": "Angel", "types": ["enchantment"], "cost": "{0}",
        "abilities": [{"rules_for": {"rules": ["cant_lose"]}}]});
    for (theirs, end) in [(&[][..], GameResult::Won(A)), (&["Angel"], GameResult::Draw)] {
        let mut t = game(vec![drain.clone(), sip.clone(), angel.clone()])
            .field(A, &["Drain"])
            .field(B, theirs)
            .hand(A, &["Sip"])
            .life(B, 900)
            .start();
        t.cast(A, "Sip", &[]);
        for _ in 0..50_000 {
            let Some(d) = t.game.decision() else { break };
            let pass = d.options.iter().position(|c| *c == Choice::Pass).unwrap();
            t.game.choose(pass).unwrap();
        }
        assert_eq!(t.game.result(), Some(end));
    }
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

fn change(name: &str, p: i32, t: i32) -> Value {
    instant(
        name,
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [p, t]}]}}]),
    )
}

fn hurt(n: i32) -> Value {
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
