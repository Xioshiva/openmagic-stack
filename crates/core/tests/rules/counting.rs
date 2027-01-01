//! Values and filters that compare, and events that only some cards look at.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: Json) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn each(filter: Json) -> Json {
    json!({"each": {"all": [filter, {"controller": "you"}]}})
}
fn when(name: &str, when: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [trigger(when, effects)]}),
    )
}

#[test]
fn different_ones_and_the_greatest() {
    let creatures = || each(json!({"type": "creature"}));
    let kinds = |of: Json, what: &str| json!({"kinds": {"of": of, "what": what}});
    let grave = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": "any"}});
    for (n, value) in [
        (2, kinds(creatures(), "power")),
        (2, kinds(creatures(), "name")),
        (1, kinds(creatures(), "card_type")),
        (3, kinds(grave, "card_type")),
        (0, kinds(creatures(), "color")),
        (4, json!({"greatest": {"of": creatures(), "what": "power"}})),
        (5, json!({"greatest": {"of": creatures(), "what": "toughness"}})),
        (
            0,
            json!({"greatest": {"of": each(json!({"type": "battle"})), "what": "power"}}),
        ),
    ] {
        let golem = with(creature("Golem", 1, 1), json!({"types": ["artifact", "creature"]}));
        let mill = instant("Mill", &[], json!([{"mill": {"count": 1}}]));
        let count = instant("Count", &[], gain(value.clone()));
        let cards = vec![golem, mill, count, creature("Ox", 1, 5), creature("Cow", 4, 4)];
        let mut t = game(cards)
            .field(A, &["Ox", "Ox", "Cow"])
            .on_top(A, &["Golem"])
            .hand(A, &["Mill", "Count"])
            .start();
        t.cast_and_resolve(A, "Mill", &[]);
        t.cast_and_resolve(A, "Count", &[]);
        assert_eq!(t.life(A), 20 + n, "{value}");
    }
}

/// Rule 700.5: symbols in mana costs, each hybrid symbol once.
#[test]
fn devotion() {
    let priest = with(creature("Priest", 1, 1), json!({"cost": "{1}{B}{B}{B/R}{G}"}));
    let pray = |name: &str, colors: Json| instant(name, &[], gain(json!({"devotion": colors})));
    let cards = vec![priest, pray("One", json!(["B"])), pray("Two", json!(["B", "R"]))];
    let mut t = game(cards)
        .field(A, &["Priest"])
        .field(B, &["Priest"])
        .hand(A, &["One", "Two"])
        .start();
    t.cast_and_resolve(A, "One", &[]);
    assert_eq!(t.life(A), 23);
    t.cast_and_resolve(A, "Two", &[]);
    assert_eq!(t.life(A), 26);
}

/// "Your devotion to each color is increased by one": what depends on it is
/// larger at once, and smaller again when that ends.
#[test]
fn more_devotion_counts_at_once() {
    let herd = json!({"devotion": ["B"]});
    let priest = json!({"cost": "{B}{B}", "abilities": [
        {"static": {"affects": "this", "gives": [{"define_pt": [2, herd]}]}}]});
    let altar = json!({"types": ["artifact"], "abilities": [{"rules_for": {"rules": [{"more_devotion": 1}]}}]});
    let crush = instant(
        "Crush",
        &[json!({"permanent": {"type": "artifact"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let cards = vec![with(creature("Priest", 0, 0), priest), card("Altar", altar), crush];
    let mut t = game(cards).field(A, &["Priest"]).hand(A, &["Altar", "Crush"]).start();
    assert_eq!(t.pt("Priest"), (2, 2));
    t.cast_and_resolve(A, "Altar", &[]);
    assert_eq!(t.pt("Priest"), (2, 3));
    let altar = t.target("Altar");
    t.cast_and_resolve(A, "Crush", &[altar]);
    assert_eq!(t.pt("Priest"), (2, 2));
}

/// Each opponent is looked at on their own.
#[test]
fn one_player_has_to_fit() {
    let low = json!({"any_player": ["each_opponent", {"not": {"at_least": [{"life_of": "that_player"}, 11]}}]});
    let more = json!({"any_player": ["each_opponent", {"at_least": [
        {"count_sel": {"cards_in": {"zone": "battlefield", "who": "that_player", "filter": {"type": "creature"}}}},
        {"plus": [{"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}, 1]}]}]});
    let ask = |name: &str, is: &Json| instant(name, &[], json!([{"if": {"is": is, "then": gain(json!(1))}}]));
    let cards = || vec![ask("Low", &low), ask("More", &more), creature("Ox", 2, 2)];
    for (life, field, gained) in [(10, vec!["Ox"], 1), (11, vec!["Ox", "Ox"], 1), (11, vec!["Ox"], 0)] {
        let mut t = game(cards())
            .players(3)
            .life(C, life)
            .field(A, &["Ox"])
            .field(B, &["Ox"])
            .field(C, &field)
            .hand(A, &["Low", "More"])
            .start();
        t.cast_and_resolve(A, "Low", &[]);
        t.cast_and_resolve(A, "More", &[]);
        assert_eq!(t.life(A), 20 + gained);
    }
}

#[test]
fn equipped_or_with_counters() {
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    );
    let armed = json!({"has_attached": {"subtype": "Equipment"}});
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "charge"}}]),
    );
    let count = |name: &str, f: Json| instant(name, &[], gain(json!({ "count": f })));
    let cards = vec![
        sword,
        grow,
        count("Armed", armed),
        count("Grown", json!("has_counters")),
        creature("Ox", 1, 1),
    ];
    let mut t = game(cards)
        .field(A, &["Sword", "Ox"])
        .hand(A, &["Armed", "Grown", "Armed", "Grown", "Grow"])
        .start();
    t.cast_and_resolve(A, "Armed", &[]);
    t.cast_and_resolve(A, "Grown", &[]);
    assert_eq!(t.life(A), 20);
    let ox = t.target("Ox");
    t.activate(A, "Sword", &[ox]);
    t.resolve_all();
    t.cast_and_resolve(A, "Grow", &[ox]);
    t.cast_and_resolve(A, "Armed", &[]);
    t.cast_and_resolve(A, "Grown", &[]);
    assert_eq!(t.life(A), 22);
}

/// Filters compare with other objects and with X.
#[test]
fn filters_can_use_values() {
    let weaker = json!({"all": [{"type": "creature"}, {"power_at_most": {"plus": [{"power_of": "this"}, -1]}}]});
    let lord = with(
        creature("Lord", 3, 3),
        json!({"abilities": [trigger(json!({"enters": weaker}), gain(json!(1)))]}),
    );
    let small = json!({"permanent": {"mana_value_at_most": "x"}});
    let shrink = with(
        instant("Shrink", &[small], json!([{"destroy": {"target": 0}}])),
        json!({"cost": "{X}"}),
    );
    let cost = |c: Json, cost: &str| with(c, json!({ "cost": cost }));
    let cards = vec![
        lord,
        shrink,
        cost(creature("Ox", 2, 2), "{2}"),
        cost(creature("Cow", 3, 3), "{3}"),
        mana_rock("Rock", "{C}{C}"),
    ];
    let mut t = game(cards)
        .field(A, &["Lord", "Rock", "Rock", "Rock"])
        .field(B, &["Ox", "Cow"])
        .hand(A, &["Ox", "Shrink"])
        .start();
    t.cast_and_resolve(A, "Ox", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    // With X = 2, the bigger one cannot be a target.
    let cow = t.target("Cow");
    let shrink = t.game.player(A).hand.iter().find(|c| t.game.name(**c) == "Shrink");
    t.submit(Choice::Cast(*shrink.unwrap()));
    t.submit(Choice::Number(2));
    assert!(!t.options().contains(&Choice::Target(cow)));
}

/// Rule 602.5b.
#[test]
fn abilities_can_be_used_up() {
    let shrine = |limit: Json| {
        let mut a = json!({"cost": [], "do": {"effects": gain(json!(1))}});
        a.as_object_mut().unwrap().extend(limit.as_object().unwrap().clone());
        card(
            "Shrine",
            json!({"types": ["artifact"], "abilities": [{"activated": a}]}),
        )
    };
    for (limit, now, later) in [
        (json!({"times_per_turn": 2}), 2, 2),
        (json!({"only_once": true}), 1, 0),
        (json!({"once_per_turn": true}), 1, 1),
    ] {
        let mut t = game(vec![shrine(limit)]).field(A, &["Shrine"]).start();
        for uses in [now, later] {
            t.give_priority(A);
            for _ in 0..uses {
                t.activate(A, "Shrine", &[]);
                t.resolve_all();
                t.give_priority(A);
            }
            assert_eq!(t.activations("Shrine").len(), 0);
            t.go_to_turn(3, Step::PrecombatMain);
        }
    }
}

/// Rule 702.29c: "when you cycle this card" works where the card ends up.
#[test]
fn cycling_is_seen() {
    let drake = with(
        creature("Drake", 2, 2),
        json!({"keywords": [{"cycling": "{0}"}],
        "abilities": [{"triggered": {"when": {"cycles": {"what": "this"}}, "from": "graveyard", "do": {"effects": gain(json!(1))}}}]}),
    );
    let cards = vec![
        drake,
        when("Slide", json!({"cycles": {"who": "any"}}), gain(json!(10))),
        when(
            "Rot",
            json!({"discards_one": {"what": {"type": "creature"}}}),
            gain(json!(100)),
        ),
        instant("Drop", &[], json!([{"discard": {"count": 9}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Slide", "Rot"])
        .hand(A, &["Drake", "Drop", "Drop"])
        .start();
    let cycle = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .cloned();
    t.submit(cycle.unwrap());
    t.resolve_all();
    assert_eq!(t.life(A), 131);
    t.cast_and_resolve(A, "Drop", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 131);
}

/// "When you cycle this card, destroy up to X target artifacts": it knows the
/// X that was paid for cycling.
#[test]
fn cycling_for_x() {
    let mammoth = with(
        creature("Mammoth", 9, 7),
        json!({"keywords": [{"cycling": "{X}"}],
        "abilities": [{"triggered": {"when": {"cycles": {"what": "this"}}, "from": "graveyard", "do": {"effects": gain(json!("x"))}}}]}),
    );
    let mut t = game(vec![mammoth, mana_rock("Rock", "{C}")])
        .field(A, &["Rock", "Rock", "Rock"])
        .hand(A, &["Mammoth"])
        .start();
    let cycle = |c: &&Choice| matches!(c, Choice::Activate { .. });
    let cycle = t.options().iter().find(cycle).cloned();
    t.submit(cycle.unwrap());
    t.submit(Choice::Number(2));
    t.until(|t| matches!(t.kind(), DecisionKind::Priority));
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

#[test]
fn playing_a_land_is_not_the_same_as_putting_one_down() {
    let cards = vec![
        when("Farm", json!({"plays_land": {}}), gain(json!(1))),
        card("Field", json!({"types": ["land"]})),
        instant(
            "Plow",
            &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "land"}}})],
            json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
        ),
        instant("Mill", &[], json!([{"mill": {"count": 1}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Farm"])
        .hand(A, &["Field", "Plow", "Mill"])
        .start();
    let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
    t.submit(land.unwrap());
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Mill", &[]);
    let land = Target::Object(t.game.player(A).graveyard[0]);
    t.cast_and_resolve(A, "Plow", &[land]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

#[test]
fn who_is_attacked_and_who_is_hurt() {
    let you = |more: Json| {
        let mut d = json!({"source": "any", "to": "you"});
        d.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({ "deals_damage": d })
    };
    let cards = vec![
        when(
            "Moat",
            json!({"attacks_player": {"what": "any", "whom": "you"}}),
            gain(json!(10)),
        ),
        when("Hurt", you(json!({"noncombat_only": true})), gain(json!(100))),
        when("Hit", you(json!({"combat_only": true})), gain(json!(1000))),
        instant(
            "Zap",
            &[json!({"player": "any"})],
            json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
        ),
        creature("Ox", 2, 2),
    ];
    let mut t = game(cards)
        .players(3)
        .field(B, &["Moat", "Hurt", "Hit"])
        .field(A, &["Ox", "Ox"])
        .hand(A, &["Zap", "Zap"])
        .start();
    for p in [B, C] {
        t.cast_and_resolve(A, "Zap", &[Target::Player(p)]);
        t.resolve_all();
    }
    assert_eq!(t.life(B), 119);
    t.go_to_attackers();
    let mut list = t.options().to_vec();
    list.retain(|c| matches!(c, Choice::Attack { .. }));
    let Choice::Attack { attacker: first, .. } = list[0] else {
        unreachable!()
    };
    let other = list.iter().find_map(|c| match c {
        Choice::Attack { attacker, .. } if *attacker != first => Some(*attacker),
        _ => None,
    });
    for (attacker, p) in [(first, B), (other.unwrap(), C)] {
        let defender = Target::Player(p);
        t.submit(Choice::Attack { attacker, defender });
    }
    t.to(Step::PostcombatMain);
    t.resolve_all();
    assert_eq!(t.life(B), 119 + 10 - 2 + 1000);
}

/// A countered spell can go somewhere else than to the graveyard.
#[test]
fn countering_into_another_zone() {
    for zone in ["exile", "hand", "library"] {
        let no = instant(
            "No",
            &[json!({"spell": "any"})],
            json!([{"counter_into": {"what": {"target": 0}, "zone": zone}}]),
        );
        let mut t = game(vec![no, creature("Ox", 2, 2)])
            .hand(A, &["Ox"])
            .hand(B, &["No"])
            .start();
        let library = t.game.player(A).library.len();
        t.cast(A, "Ox", &[]);
        let ox = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(B, "No", &[ox]);
        assert!(!t.in_graveyard(A, "Ox"));
        assert_eq!(t.holds(A, "Ox"), zone == "hand");
        assert_eq!(t.game.player(A).library.len() > library, zone == "library");
    }
}
