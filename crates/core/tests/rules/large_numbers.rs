//! What is doubled again and again stops growing at some point, and never
//! turns into something negative.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const MANY: i32 = 90_000_000;
const MOST: i32 = 100_000_000;

fn times(n: i32, v: Json) -> Json {
    json!({"times": [n, v]})
}

#[test]
fn life() {
    let feast = instant("Feast", &[], json!([{"gain_life": {"amount": MANY}}]));
    let famine = instant("Famine", &[], json!([{"lose_life": {"amount": MANY}}]));
    let mut t = game(vec![feast, famine]).hand(A, &["Feast", "Feast", "Famine"]).start();
    t.cast_and_resolve(A, "Feast", &[]);
    assert_eq!(t.life(A), MANY + 20);
    t.cast_and_resolve(A, "Feast", &[]);
    assert_eq!(t.life(A), MOST);
    t.cast_and_resolve(A, "Famine", &[]);
    assert_eq!(t.life(A), MOST - MANY);
}

/// Shock with many things that double damage.
#[test]
fn damage() {
    let furnace = card(
        "Furnace",
        json!({"types": ["enchantment"], "abilities": [{"change_damage": {"times": 2}}]}),
    );
    let shock = instant(
        "Shock",
        &[json!("any_target")],
        json!([{"damage": {"amount": 2, "to": {"target": 0}}}]),
    );
    for n in [3, 31, 40] {
        let mut t = game(vec![furnace.clone(), shock.clone(), creature("Wall", 0, 99)])
            .field(A, &vec!["Furnace"; n])
            .field(B, &["Wall"])
            .life(B, 100)
            .hand(A, &["Shock", "Shock"])
            .start();
        let wall = t.target("Wall");
        t.cast_and_resolve(A, "Shock", &[wall]);
        assert_eq!(t.lives("Wall"), n == 3);
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        assert_eq!(t.life(B), 100 - if n == 3 { 16 } else { MOST });
    }
}

#[test]
fn power_and_counters() {
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [times(1000, json!({"power_of": {"target": 0}})), 0]}]}}]),
    );
    let feed = instant(
        "Feed",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": MANY}}]),
    );
    let mut t = game(vec![grow, feed, creature("Ox", 3, 3), creature("Elk", 3, 3)])
        .field(A, &["Ox", "Elk"])
        .hand(A, &["Grow", "Grow", "Grow", "Grow", "Feed", "Feed"])
        .start();
    let (ox, elk) = (t.target("Ox"), t.target("Elk"));
    for _ in 0..4 {
        t.cast_and_resolve(A, "Grow", &[ox]);
    }
    assert_eq!(t.pt("Ox"), (MOST, 3));
    for _ in 0..2 {
        t.cast_and_resolve(A, "Feed", &[elk]);
    }
    assert_eq!(t.object("Elk").counters["+1/+1"], MOST as u32);
    t.attack(&["Ox"]);
    t.until(|_| false);
    assert_eq!(t.life(B), 20 - MOST);
}

/// Many of them together are more than a number has room for.
#[test]
fn added_up() {
    let all = json!({"each": {"type": "creature"}});
    let cheer = instant(
        "Cheer",
        &[],
        json!([{"modify": {"what": all, "gives": [{"add_pt": [MANY, 0]}], "until": "forever"}}]),
    );
    let feast = instant("Feast", &[], json!([{"gain_life": {"amount": {"power_of": all}}}]));
    let flood = instant("Flood", &[], json!([{"damage": {"amount": MANY, "to": all}}]));
    let flood = with(flood, json!({"keywords": ["lifelink"]}));
    for (spell, n) in [("Feast", 50), ("Flood", 24), ("Flood", 50)] {
        let mut t = game(vec![cheer.clone(), feast.clone(), flood.clone(), creature("Ox", 1, 1)])
            .field(A, &vec!["Ox"; n])
            .hand(A, &["Cheer", spell])
            .start();
        t.cast_and_resolve(A, "Cheer", &[]);
        t.cast_and_resolve(A, spell, &[]);
        assert_eq!(t.life(A), MOST, "{spell} {n}");
    }
}

/// There is an end to the mana in a pool as well, also to mana for one purpose.
#[test]
fn mana() {
    let burst = |name: &str, rule: Json| {
        instant(
            name,
            &[],
            json!([{"add_mana": {"mana": ["{C}"], "times": 1500, "rule": rule}}]),
        )
    };
    let plain = burst("Burst", json!(null));
    let only = burst("Brood", json!({"only": {"spell": {"type": "creature"}}}));
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{1000}"}));
    let rock = with(card("Rock", json!({"types": ["artifact"]})), json!({"cost": "{1000}"}));
    let mut t = game(vec![plain, only, bear, rock])
        .hand(A, &["Burst", "Brood", "Brood", "Bear", "Rock"])
        .start();
    t.cast_and_resolve(A, "Brood", &[]);
    assert!(t.castable("Bear") && !t.castable("Rock"));
    t.cast_and_resolve(A, "Burst", &[]);
    assert_eq!(t.game.player(A).mana.total(), 2000);
    assert!(!t.castable("Rock"));
    t.cast_and_resolve(A, "Brood", &[]);
    assert_eq!(t.game.player(A).mana.total(), 2000);
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.game.player(A).mana.total(), 1000);
}

/// Thousands of tokens at once, each of which looks at what was there before.
#[test]
fn tokens() {
    let token = with(creature("Rat", 1, 1), json!({"token": true}));
    let swarm = json!([{"create_token": {"token": "Rat", "count": times(50, json!({"count": {"type": "creature"}}))}}]);
    let swarm = instant("Swarm", &[], swarm);
    let mut t = game(vec![token, swarm, creature("Queen", 1, 1)])
        .field(A, &["Queen"])
        .hand(A, &["Swarm", "Swarm"])
        .start();
    for n in [50, 50 + 50 * 51] {
        t.cast_and_resolve(A, "Swarm", &[]);
        assert_eq!(t.all_on_field("Rat").len(), n);
    }
}
