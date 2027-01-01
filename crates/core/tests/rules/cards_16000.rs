//! Rules that cards from the 16,000th place on brought.

use crate::table::*;
use rules_core::*;
use serde_json::json;

/// Blockers get nothing of it: nobody can choose, and trample of its own doesn't
/// matter.
#[test]
fn nothing_for_the_blockers() {
    let order = instant(
        "Focus",
        &[],
        json!([{"rules_for": {"rules": [{"hits_as_unblocked": {"type": "creature"}}]}}]),
    );
    let cards = vec![order, creature("Wurm", 6, 4), creature("Bear", 2, 2)];
    for cast in [true, false] {
        let mut t = game(cards.clone())
            .field(A, &["Wurm"])
            .hand(A, &["Focus"])
            .field(B, &["Bear"])
            .start();
        if cast {
            t.cast_and_resolve(A, "Focus", &[]);
        }
        t.attack(&["Wurm"]);
        t.block(&[("Bear", "Wurm")]);
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), if cast { 14 } else { 20 });
        assert_eq!(t.in_graveyard(B, "Bear"), !cast);
        assert_eq!(t.object("Wurm").damage, 2);
    }
}

/// What was attacked is gone, so nothing is dealt at all (rule 506.4c), and
/// creatures of other players are as they were.
#[test]
fn hits_as_unblocked_is_about_their_own() {
    let rule = json!([{"rules_for": {"who": "you", "rules": [{"hits_as_unblocked": {"power_at_least": 3}}]}}]);
    let aura = card("Banner", json!({"types": ["enchantment"], "abilities": rule}));
    let mut t = game(vec![aura, creature("Wurm", 6, 4), creature("Bear", 2, 2)])
        .field(A, &["Wurm", "Bear"])
        .field(B, &["Banner", "Wurm", "Bear"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    let mine = |t: &Table, n: &str, p| {
        t.all_on_field(n)
            .into_iter()
            .find(|o| t.game.controller(*o) == Some(p))
            .unwrap()
    };
    let (wurm, bear) = (mine(&t, "Wurm", B), mine(&t, "Bear", B));
    t.go_to_attackers();
    for attacker in [wurm, bear] {
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(A),
        });
    }
    t.go_to_blockers();
    for (blocker, attacker) in [(mine(&t, "Wurm", A), wurm), (mine(&t, "Bear", A), bear)] {
        t.submit(Choice::Block { blocker, attacker });
    }
    t.to(Step::EndCombat);
    assert_eq!(t.life(A), 14);
    assert!(!t.in_graveyard(A, "Wurm") && t.in_graveyard(B, "Wurm"));
    assert!(t.in_graveyard(A, "Bear") && t.in_graveyard(B, "Bear"));
}

/// Only the symbols count, in whatever order, and no mana cost is no cost.
#[test]
fn kinds_of_mana_costs() {
    let counts = json!({"kinds": {"of": {"cards_in": {"zone": "graveyard", "who": "you", "filter": "any"}}, "what": "mana_cost"}});
    let heal = instant("Heal", &[], json!([{"gain_life": {"amount": counts}}]));
    let of = |name: &str, cost: &str| card(name, json!({"types": ["artifact"], "cost": cost}));
    let cards = vec![
        heal,
        of("One", "{1}{U}{R}"),
        of("Same", "{1}{R}{U}"),
        of("Hybrid", "{1}{U/R}"),
        of("Zero", "{0}"),
        of("X", "{X}"),
        card("Nothing", json!({"types": ["artifact"], "colors": [], "cost": null})),
    ];
    for (names, life) in [
        (vec!["One", "Same"], 1),
        (vec!["One", "Same", "Hybrid", "Nothing"], 2),
        (vec!["Zero", "X", "Nothing"], 2),
        (vec!["Nothing"], 0),
    ] {
        let mut s = game(cards.clone()).hand(A, &["Heal"]);
        s.seat(A).graveyard = names.iter().map(|n| n.to_string()).collect();
        let mut t = s.start();
        t.cast_and_resolve(A, "Heal", &[]);
        assert_eq!(t.life(A), 20 + life, "{names:?}");
    }
}

/// A trigger about crewing knows the Vehicle: not one that it did not crew, and
/// not itself.
#[test]
fn what_was_crewed() {
    let pilot = with(
        creature("Pilot", 2, 2),
        json!({"abilities": [trigger(
            json!({"does": {"what": "this", "word": "crews", "to": {"subtype": "Vehicle"}}}),
            json!([{"modify": {"what": "aimed", "gives": [{"add_pt": [1, 1]}]}}])
        )]}),
    );
    let car = |name: &str| {
        card(
            name,
            json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 4, "toughness": 4, "keywords": [{"crew": 1}]}),
        )
    };
    let mut t = game(vec![pilot, car("Car"), car("Truck")])
        .field(A, &["Pilot", "Car", "Truck"])
        .start();
    t.activate(A, "Car", &[]);
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert_eq!((t.pt("Car"), t.pt("Truck"), t.pt("Pilot")), ((5, 5), (4, 4), (2, 2)));
}

/// What did it is remembered for the turn: a spell or ability, and whose.
#[test]
fn who_caused_it_this_turn() {
    let past = |event: serde_json::Value| json!({"at_least": [{"happened": {"caused": {"by": "opponent", "event": event}}}, 1]});
    let asks = |event: serde_json::Value| json!([{"if": {"is": past(event), "then": [{"gain_life": {"amount": 1}}]}}]);
    let spell = json!([{"what": {"spell": "any"}}]);
    let permanent = json!([{"what": {"permanent": "any"}}]);
    let of = |name: &str, targets: &serde_json::Value, effects: serde_json::Value| {
        let body = json!({"effects": effects, "targets": targets});
        card(name, json!({"types": ["instant"], "spell": body}))
    };
    let cards = vec![
        of("Deny", &spell, json!([{"counter": {"target": 0}}])),
        of("Raze", &permanent, json!([{"destroy": {"target": 0}}])),
        instant(
            "Denied?",
            &[],
            asks(json!({"countered": {"all": [{"type": "creature"}, {"controller": "you"}]}})),
        ),
        instant(
            "Razed?",
            &[],
            asks(json!({"destroyed": {"all": [{"type": "creature"}, {"controller": "you"}]}})),
        ),
        creature("Bear", 2, 2),
        creature("Wurm", 6, 4),
    ];
    for who in [A, B] {
        let mut t = game(cards.clone())
            .field(A, &["Wurm"])
            .hand(A, &["Bear", "Deny", "Raze", "Denied?", "Razed?"])
            .hand(B, &["Deny", "Raze"])
            .start();
        t.cast(A, "Bear", &[]);
        let bear = t.game.stack().last().unwrap().id;
        t.cast_and_resolve(who, "Deny", &[Target::Object(bear)]);
        let wurm = t.target("Wurm");
        t.cast_and_resolve(who, "Raze", &[wurm]);
        assert!(t.in_graveyard(A, "Bear") && t.in_graveyard(A, "Wurm"));
        for (n, name) in ["Denied?", "Razed?"].into_iter().enumerate() {
            t.cast_and_resolve(A, name, &[]);
            assert_eq!(t.life(A), if who == B { 21 + n as i32 } else { 20 }, "{name}");
        }
    }
}

/// How much it was and whose is news, also where no object is part of it.
#[test]
fn later_whenever_somebody_gains_life() {
    let lose = json!([{"lose_life": {"who": "that_player", "amount": {"times": [2, "that_much"]}}}]);
    let cure = json!([{"later": {"when": {"gains_life": "any"}, "every": true, "until": "end_of_turn", "do": lose}}]);
    let cards = vec![
        instant("Cure", &[], cure),
        instant("Heal", &[], json!([{"gain_life": {"amount": 3}}])),
        instant(
            "Gift",
            &[],
            json!([{"gain_life": {"who": "each_opponent", "amount": 1}}]),
        ),
    ];
    let mut t = game(cards).hand(A, &["Cure", "Heal", "Gift", "Heal"]).start();
    for (name, mine, theirs) in [("Cure", 20, 20), ("Heal", 17, 20), ("Gift", 17, 19)] {
        t.cast_and_resolve(A, name, &[]);
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (mine, theirs), "{name}");
    }
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Heal", &[]);
    assert_eq!(t.life(A), 20);
}
