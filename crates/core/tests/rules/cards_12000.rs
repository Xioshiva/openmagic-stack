//! Rules that came with cards of middling popularity.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn rule(name: &str, rule: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": [rule]}}]}),
    )
}
fn hurt(n: i32, all: bool) -> Json {
    let whom = if all {
        json!("each_player")
    } else {
        json!({"target": 0})
    };
    let targets = if all { vec![] } else { vec![json!({"player": "any"})] };
    instant("Hurt", &targets, json!([{"damage": {"amount": n, "to": whom}}]))
}

#[test]
fn prime_numbers() {
    let all: Vec<i32> = (-3..60).filter(|n| is_prime(*n)).collect();
    assert_eq!(all, [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59]);
    let count = json!({"count": {"type": "artifact"}});
    let spell = instant(
        "Ask",
        &[],
        json!([{"if": {"is": {"prime": count}, "then": [{"gain_life": {"amount": 1}}]}}]),
    );
    for (n, life) in [(1, 20), (2, 21), (3, 21), (4, 20)] {
        let mut t = game(vec![mana_rock("Rock", "{C}"), spell.clone()])
            .field(B, &vec!["Rock"; n])
            .hand(A, &["Ask"])
            .start();
        t.cast_and_resolve(A, "Ask", &[]);
        assert_eq!(t.life(A), life, "{n}");
    }
}

/// From more than 7 to 7, and not at all from below. Losing life is no damage.
#[test]
fn damage_leaves_some_life() {
    let drain = instant(
        "Drain",
        &[json!({"player": "any"})],
        json!([{"lose_life": {"who": {"target": 0}, "amount": 2}}]),
    );
    for (before, after) in [(9, 7), (7, 7), (6, 1), (20, 15)] {
        let mut t = game(vec![
            rule("Shield", json!({"damage_leaves": 7})),
            hurt(5, false),
            drain.clone(),
        ])
        .field(A, &["Shield"])
        .hand(A, &["Hurt", "Drain"])
        .life(A, before)
        .start();
        t.cast_and_resolve(A, "Hurt", &[Target::Player(A)]);
        assert_eq!(t.life(A), after);
        t.cast_and_resolve(A, "Drain", &[Target::Player(A)]);
        assert_eq!(t.life(A), after - 2);
    }
}

fn saved(name: &str, life: i32) -> Json {
    rule(
        name,
        json!({"instead_of_losing": {"do": [{"exile": "this"}, {"set_life": {"who": "you", "to": life}}]}}),
    )
}

/// Both would lose, and only one of them has something to do instead.
#[test]
fn winning_instead_of_losing() {
    let mut t = game(vec![saved("Luck", 5), hurt(30, true)])
        .field(A, &["Luck"])
        .hand(B, &["Hurt"])
        .start();
    t.cast(B, "Hurt", &[]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// One of them for each time, and the player says which.
#[test]
fn several_ways_not_to_lose() {
    let mut t = game(vec![saved("Luck", 5), saved("More Luck", 9), hurt(30, false)])
        .field(A, &["Luck", "More Luck"])
        .hand(B, &["Hurt", "Hurt", "Hurt"])
        .start();
    t.cast(B, "Hurt", &[Target::Player(A)]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.asked_player()), ("instead_of_losing", A));
    let more = t.on_field("More Luck");
    t.submit(Choice::Object(more));
    assert_eq!((t.life(A), t.lives("Luck"), t.in_exile("More Luck")), (9, true, true));
    t.cast_and_resolve(B, "Hurt", &[Target::Player(A)]);
    assert_eq!((t.life(A), t.lives("Luck")), (5, false));
    t.cast(B, "Hurt", &[Target::Player(A)]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
}

/// An effect that says it, a library without cards, and only the next time.
#[test]
fn other_reasons_to_lose() {
    let doom = instant(
        "Doom",
        &[json!({"player": "any"})],
        json!([{"lose_game": {"target": 0}}, {"gain_life": {"amount": 1}}]),
    );
    let draw = instant("Draw", &[], json!([{"draw": {"count": 3}}]));
    let once = instant(
        "Saving",
        &[],
        json!([{"rules_for": {"rules": [{"instead_of_losing": {"once": true, "do": [{"set_life": {"who": "you", "to": 1}}]}}]}}]),
    );
    let mut t = game(vec![doom, draw, once])
        .hand(A, &["Saving", "Saving", "Doom", "Draw", "Doom"])
        .library_size(A, 1)
        .start();
    t.cast_and_resolve(A, "Saving", &[]);
    t.cast_and_resolve(A, "Doom", &[Target::Player(A)]);
    assert_eq!(t.life(A), 2);
    t.cast_and_resolve(A, "Saving", &[]);
    t.cast_and_resolve(A, "Draw", &[]);
    assert_eq!((t.life(A), t.game.result().is_none()), (1, true));
    t.cast(A, "Doom", &[Target::Player(A)]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
}

/// Whoever gives up is out, and who can't lose needs nothing instead.
#[test]
fn giving_up_and_not_losing() {
    let mut t = game(vec![saved("Luck", 5)]).field(A, &["Luck"]).start();
    t.leave(A);
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
    let mut t = game(vec![
        saved("Luck", 5),
        rule("Wall", json!("cant_lose")),
        hurt(30, false),
    ])
    .field(A, &["Luck", "Wall"])
    .hand(B, &["Hurt"])
    .start();
    t.cast_and_resolve(B, "Hurt", &[Target::Player(A)]);
    assert_eq!((t.life(A), t.lives("Luck")), (-10, true));
}

/// Neither in the untap step nor by effects, and not for a cost.
#[test]
fn never_untapped() {
    let lock = card(
        "Lock",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"type": "creature"}, "gives": [{"rule": "cant_become_untapped"}]}}]}),
    );
    let wake = instant("Wake", &[], json!([{"untap": {"each": {"type": "creature"}}}]));
    let bear = with(
        creature("Bear", 2, 2),
        json!({"abilities": [{"activated": {"cost": ["untap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    for lock_there in [true, false] {
        let field: &[&str] = if lock_there { &["Bear", "Lock"] } else { &["Bear"] };
        let mut t = game(vec![lock.clone(), wake.clone(), bear.clone()])
            .field(A, field)
            .hand(A, &["Wake"])
            .start();
        t.attack(&["Bear"]);
        t.to(Step::PostcombatMain);
        assert!(t.object("Bear").tapped);
        assert_eq!(t.activations("Bear").is_empty(), lock_there);
        t.cast_and_resolve(A, "Wake", &[]);
        assert_eq!(t.object("Bear").tapped, lock_there);
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.object("Bear").tapped, lock_there);
    }
}

/// Every land type but the five basic ones.
#[test]
fn nonbasic_land_types() {
    let pick = instant(
        "Pick",
        &[],
        json!([{"choose": {"what": "nonbasic_land_type"}}, {"destroy": {"each": {"all": [{"type": "land"}, {"chosen": "land_type"}]}}}]),
    );
    let gate = card("Gatehouse", json!({"types": ["land"], "subtypes": ["Gate"]}));
    let mut t = game(vec![pick, gate])
        .field(B, &["Gatehouse"])
        .hand(A, &["Pick"])
        .start();
    t.cast(A, "Pick", &[]);
    t.resolve();
    let words = t.options().to_vec();
    for basic in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        assert!(!words.contains(&Choice::Word(basic.into())));
    }
    for other in ["Gate", "Desert", "Cave", "Locus", "Urza's"] {
        assert!(words.contains(&Choice::Word(other.into())), "{other}");
    }
    t.submit(Choice::Word("Gate".into()));
    assert!(!t.lives("Gatehouse"));
}

/// Rule 400.7j: the source is found in exile or in a graveyard if its own cost
/// has put it there, and not if something else did.
#[test]
fn where_its_cost_has_put_it() {
    let back = |cost: &str| {
        with(
            creature("Bear", 2, 2),
            json!({"abilities": [{"activated": {"cost": [cost], "do": {"effects": [{"put_onto_battlefield": {"what": "this", "tapped": true}}]}}}]}),
        )
    };
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    for (cost, there) in [("exile_this", true), ("sacrifice_this", true), ("tap", false)] {
        let mut t = game(vec![back(cost), kill.clone()])
            .field(A, &["Bear"])
            .hand(A, &["Kill"])
            .start();
        let bear = t.target("Bear");
        t.activate(A, "Bear", &[]);
        if cost == "tap" {
            t.cast(A, "Kill", &[bear]);
        }
        t.resolve_all();
        assert_eq!(t.lives("Bear"), there, "{cost}");
    }
}

/// "Whenever a creature deals damage, ... it": the one that deals it.
#[test]
fn the_source_of_any_damage() {
    let watcher = trigger(
        json!({"deals_damage": {"source": {"type": "creature"}, "to": "anything"}}),
        json!([{"put_counters": {"on": "that", "kind": "+1/+1"}}]),
    );
    let watcher = card("Watcher", json!({"types": ["enchantment"], "abilities": [watcher]}));
    let mut t = game(vec![watcher, creature("Ox", 0, 9), creature("Bear", 2, 2)])
        .field(A, &["Watcher", "Bear"])
        .field(B, &["Ox"])
        .start();
    t.attack(&["Bear"]);
    t.block(&[("Ox", "Bear")]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((3, 3), (0, 9)));
}

/// What a rule gives to a land that is played counts as it enters.
#[test]
fn a_land_that_enters_tapped_because_of_the_way() {
    let way = rule(
        "Way",
        json!({"may_play": {"from": "graveyard", "what": {"type": "land"}, "gives": [
        {"enters_with": {"tapped": true, "counters": [["charge", 2]]}}]}}),
    );
    let field = card("Field", json!({"types": ["land"]}));
    let mut t = game(vec![way, field]).field(A, &["Way"]);
    t.seat(A).graveyard = vec!["Field".into()];
    let mut t = t.start();
    let land = t.game.player(A).graveyard[0];
    t.submit(Choice::PlayLand(land));
    let o = t.object("Field");
    assert_eq!((o.tapped, o.counters["charge"]), (true, 2));
}
