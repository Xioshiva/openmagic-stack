//! Becoming a target of some spells only, entering untapped or as something
//! else, and being put into a graveyard from anywhere.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// Taps an artifact to do something to a target.
fn tool(name: &str, target: Json, effects: Json) -> Json {
    let ability = json!({"activated": {"cost": ["tap"], "do": {"targets": [{"what": target}], "effects": effects}}});
    card(name, json!({"types": ["artifact"], "abilities": [ability]}))
}

/// "The target of a spell" is not that of an ability, and "whenever a player or
/// permanent" counts both.
#[test]
fn what_aims_and_at_whom() {
    let spell = json!({"not": {"any_of": ["activated_ability", "triggered_ability"]}});
    let ping = json!([{"damage": {"amount": 0, "to": {"target": 0}}}]);
    let t = game(vec![
        with(
            creature("Bear", 2, 2),
            json!({"abilities": [
                trigger(json!({"becomes_target": {"what": "this", "by": "any", "of": spell}}), json!([{"gain_life": {"amount": 1}}])),
                trigger(json!({"becomes_target": {"what": "this", "by": "any"}}), json!([{"gain_life": {"amount": 10}}])),
            ]}),
        ),
        enchantment(
            "Eye",
            json!([trigger(
                json!({"becomes_target": {"what": {"type": "creature"}, "by": "any", "player": "you"}}),
                json!([{"gain_life": {"amount": 100}}])
            )]),
        ),
        instant("Poke", &[a_creature()], ping.clone()),
        instant("Prod", &[json!({"player": "any"})], ping.clone()),
        tool("Wand", a_creature(), ping),
    ]);
    let mut t = t
        .field(A, &["Bear", "Eye", "Wand"])
        .hand(A, &["Poke", "Prod", "Prod"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Poke", &[bear]);
    assert_eq!(t.life(A), 131);
    t.activate(A, "Wand", &[bear]);
    t.resolve_all();
    assert_eq!(t.life(A), 241);
    t.cast_and_resolve(A, "Prod", &[Target::Player(A)]);
    assert_eq!(t.life(A), 341);
    t.cast_and_resolve(A, "Prod", &[Target::Player(B)]);
    assert_eq!(t.life(A), 341);
}

/// What became the target, and no spells or cards elsewhere.
#[test]
fn what_became_the_target() {
    let when = json!({"becomes_target": {"what": {"type": "creature"}, "by": "any"}});
    let t = game(vec![
        creature("Bear", 2, 2),
        creature("Elf", 1, 1),
        enchantment("Curse", json!([trigger(when, json!([{"destroy": "aimed"}]))])),
        instant("Both", &[a_creature(), a_creature()], json!([])),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
        instant(
            "Dig",
            &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
            json!([{"return_to_hand": {"target": 0}}]),
        ),
    ]);
    let mut t = t
        .field(A, &["Bear", "Elf", "Curse"])
        .hand(A, &["Both", "Bear", "No", "Dig"])
        .start();
    let both = [t.target("Bear"), t.target("Elf")];
    t.cast(A, "Both", &both);
    t.resolve_all();
    assert!(!t.lives("Bear") && !t.lives("Elf"));
    t.cast(A, "Bear", &[]);
    let bear = t.game.stack().last().unwrap().id;
    t.cast(A, "No", &[Target::Object(bear)]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    let bear = t.game.player(A).graveyard[0];
    t.cast(A, "Dig", &[Target::Object(bear)]);
    assert_eq!(t.game.stack().len(), 1);
}

/// Rule 611.2e: "It's an Angel in addition to its other types" is true when it
/// enters, and lasts.
#[test]
fn it_enters_as_something_else() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        watcher("Choir", json!({"enters": {"subtype": "Angel"}})),
        instant(
            "Rise",
            &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
            json!([{"put_onto_battlefield": {"what": {"target": 0}, "yours": true,
                "gives": [{"add_subtype": "Angel"}, {"add_keyword": "flying"}]}}]),
        ),
        instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
    ])
    .field(A, &["Choir"])
    .field(B, &["Bear"])
    .hand(A, &["Kill", "Rise"])
    .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    let bear = t.game.player(B).graveyard[0];
    t.cast_and_resolve(A, "Rise", &[Target::Object(bear)]);
    assert_eq!(t.life(A), 21);
    t.go_to_turn(3, Step::Upkeep);
    let now = t.now("Bear");
    assert_eq!(now.controller, A);
    assert!(now.subtypes.contains("Angel") && now.has(&Keyword::Flying));
}

/// "Lands you control enter untapped", whatever would make them enter tapped.
#[test]
fn entering_untapped() {
    let slow = card(
        "Slow Land",
        json!({"types": ["land"], "abilities": [{"enters_with": {"tapped": true}}]}),
    );
    let rock = card(
        "Slow Rock",
        json!({"types": ["artifact"], "abilities": [{"enters_with": {"tapped": true}}]}),
    );
    let map = enchantment(
        "Map",
        json!([{"static": {"affects": {"all": [{"type": "land"}, {"controller": "you"}]},
            "gives": [{"enters_with": {"untapped": true}}]}}]),
    );
    let mut t = game(vec![slow, rock, map])
        .field(A, &["Map"])
        .hand(A, &["Slow Land", "Slow Rock"])
        .start();
    let land = t.in_hand(A, "Slow Land");
    t.submit(Choice::PlayLand(land));
    t.cast_and_resolve(A, "Slow Rock", &[]);
    assert!(!t.object("Slow Land").tapped && t.object("Slow Rock").tapped);
}

/// Rule 603.6c: "put into a graveyard from anywhere" is about the card in the
/// graveyard, so it triggers there, wherever the card came from.
#[test]
fn into_the_graveyard_from_anywhere() {
    let rises = json!([
        {"triggered": {"from": "graveyard", "when": {"moves": {"what": "this", "to": "graveyard"}},
            "do": {"effects": [{"shuffle_into_library": "this"}]}}},
        {"triggered": {"from": "graveyard", "when": {"moves": {"what": {"type": "creature"}, "to": "graveyard"}},
            "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
    ]);
    let god = with(creature("God", 9, 9), json!({ "abilities": rises }));
    let cards = || {
        vec![
            god.clone(),
            creature("Bear", 2, 2),
            instant("Mill", &[], json!([{"mill": {"count": 1}}])),
            instant("Rot", &[], json!([{"discard": {}}])),
            instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        ]
    };
    for (how, field, hand, top) in [
        ("Mill", &[][..], &["Mill"][..], &["God"][..]),
        ("Rot", &[], &["Rot", "God"], &[]),
        ("Kill", &["God"], &["Kill"], &[]),
    ] {
        let mut t = game(cards()).field(A, field).hand(A, hand).on_top(A, top).start();
        let target = field.iter().map(|x| t.target(x)).collect::<Vec<_>>();
        t.cast(A, how, &target);
        t.resolve();
        assert!(t.in_graveyard(A, "God"), "{how}");
        // The other ability does not see the card itself arrive.
        assert_eq!(t.game.stack().len(), 1, "{how}");
        t.resolve_all();
        assert!(!t.in_graveyard(A, "God"), "{how}");
        assert_eq!(t.life(A), 20);
    }
}

/// Rules 603.6c, 603.10a: what triggers on cards put into a graveyard "from
/// anywhere" has to be there afterwards. "Dies" looks back instead.
#[test]
fn leaving_with_what_goes_to_the_graveyard() {
    let gains = |when: Json| {
        json!({"abilities": [{"triggered": {"when": when, "one_or_more": true,
            "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]})
    };
    let creature_card = json!({"all": [{"type": "creature"}, {"not": "token"}]});
    let anywhere = with(
        creature("Scholar", 1, 1),
        gains(json!({"moves": {"what": creature_card, "to": "graveyard"}})),
    );
    let dying = with(creature("Mourner", 1, 1), gains(json!({"dies": {"type": "creature"}})));
    let kill = |f: Json| json!([{"destroy": {"each": f}}]);
    let cards = vec![
        anywhere,
        dying,
        creature("Bear", 2, 2),
        instant("Wrath", &[], kill(json!({"type": "creature"}))),
        instant("Weed", &[], kill(json!({"power_at_least": 2}))),
    ];
    for (watcher, spell, gained) in [
        ("Scholar", "Weed", 1),
        ("Scholar", "Wrath", 0),
        ("Mourner", "Weed", 1),
        ("Mourner", "Wrath", 1),
    ] {
        let mut t = game(cards.clone())
            .field(A, &[watcher, "Bear"])
            .hand(A, &[spell])
            .start();
        t.cast_and_resolve(A, spell, &[]);
        assert_eq!(t.life(A), 20 + gained, "{watcher}, {spell}");
    }
}

/// "If a card would be put into your graveyard from anywhere this turn, exile
/// that card instead", but not the tokens and nothing of other players.
#[test]
fn exiled_instead_of_the_graveyard() {
    let will = instant(
        "Will",
        &[],
        json!([{"rules_for": {"rules": [{"exiled_instead_of_graveyard": {"not": "token"}}]}}]),
    );
    let all = instant("Sweep", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![
        will,
        all,
        creature("Bear", 2, 2),
        creature("Elf", 1, 1),
        watcher("Grave", json!({"dies": "any"})),
    ])
    .field(A, &["Bear", "Grave"])
    .field(B, &["Elf"])
    .hand(A, &["Will", "Sweep"])
    .start();
    t.cast_and_resolve(A, "Will", &[]);
    assert!(t.in_exile("Will"));
    t.cast_and_resolve(A, "Sweep", &[]);
    assert!(t.in_exile("Bear") && t.in_exile("Sweep") && t.in_graveyard(B, "Elf"));
    assert_eq!(t.life(A), 21);
    assert!(t.game.player(A).graveyard.is_empty());
}
