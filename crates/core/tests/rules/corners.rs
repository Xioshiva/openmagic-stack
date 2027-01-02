//! Rules that no other test names, found by going through the numbers.

use crate::table::*;
use rules_core::Target;
use serde_json::json;

/// Rule 205.4e: a legendary sorcery needs a legendary creature or planeswalker of the one
/// who casts it. A legendary artifact isn't enough, and neither is somebody else's legend.
#[test]
fn a_legendary_sorcery() {
    let legend = |name: &str, types| card(name, with(types, json!({"supertypes": ["legendary"]})));
    let creature_like = json!({"types": ["creature"], "power": 2, "toughness": 2});
    let word = json!({"types": ["sorcery"], "spell": {"effects": [{"gain_life": {"amount": 5}}]}});
    let cards = vec![
        legend("Word", word),
        legend("Ring", json!({"types": ["artifact"]})),
        legend("King", creature_like),
        legend("Sage", json!({"types": ["planeswalker"], "loyalty": 3})),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Ring"])
        .field(B, &["King"])
        .hand(A, &["Word", "King"])
        .start();
    assert!(!t.castable("Word"));
    t.cast_and_resolve(A, "King", &[]);
    t.cast_and_resolve(A, "Word", &[]);
    assert_eq!(t.life(A), 25);
    assert!(game(cards)
        .field(A, &["Sage"])
        .hand(A, &["Word"])
        .start()
        .castable("Word"));
}

/// Rules 113.6i and 614.12: what a permanent says about its own counters already counts as
/// it enters.
#[test]
fn counters_of_its_own() {
    let helper = json!({"static": {"affects": {"type": "creature"},
        "gives": [{"enters_with": {"counters": [["+1/+1", 2]]}}]}});
    let own = |change| json!({"abilities": [{"change_counters": with(json!({"on": "this"}), change)}]});
    let cards = vec![
        with(creature("Helper", 1, 1), json!({ "abilities": [helper] })),
        with(creature("Pure", 1, 1), own(json!({"times": 0}))),
        with(creature("Greedy", 1, 1), own(json!({"plus": 1, "kind": "+1/+1"}))),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Helper"])
        .hand(A, &["Pure", "Greedy", "Bear"])
        .start();
    for (name, size) in [("Pure", (1, 1)), ("Greedy", (4, 4)), ("Bear", (4, 4))] {
        t.cast_and_resolve(A, name, &[]);
        assert_eq!(t.pt(name), size, "{name}");
    }
}

/// Rule 704.5k: of several worlds only the newest stays, whoever controls them. If two came
/// at the same time, none of them is the newest.
#[test]
fn the_newest_world() {
    let world = |name: &str| card(name, json!({"types": ["enchantment"], "supertypes": ["world"]}));
    let cards = vec![world("Sea"), world("Sky"), world("Sand")];
    let mut t = game(cards.clone()).field(B, &["Sea"]).hand(A, &["Sky"]).start();
    assert!(t.lives("Sea"));
    t.cast_and_resolve(A, "Sky", &[]);
    assert!(t.lives("Sky") && t.in_graveyard(B, "Sea"));
    let t = game(cards).field(A, &["Sand"]).field(B, &["Sea"]).start();
    assert!(t.in_graveyard(A, "Sand") && t.in_graveyard(B, "Sea"));
}

/// Rules 110.2b and 800.4a: what a stolen spell becomes is by default of the one who cast it,
/// and goes back to them if the thief leaves the game. So does the spell itself.
#[test]
fn a_stolen_spell_goes_back() {
    let steal = json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]);
    let cards = vec![
        instant("Steal", &[json!({"spell": "any"})], steal),
        creature("Bear", 2, 2),
    ];
    for resolved in [true, false] {
        let g = game(cards.clone()).players(3).hand(A, &["Bear"]).hand(B, &["Steal"]);
        let mut t = g.start();
        t.cast(A, "Bear", &[]);
        let bear = Target::Object(t.game.stack()[0].id);
        t.give_priority(B);
        t.cast(B, "Steal", &[bear]);
        t.resolve();
        if resolved {
            t.resolve();
            assert_eq!(t.now("Bear").controller, B);
        }
        t.leave(B);
        t.resolve_all();
        assert_eq!(t.now("Bear").controller, A, "{resolved}");
    }
}

/// Rule 903.4f: without a commander there is no number of colours, so nobody can pay it.
#[test]
fn life_for_the_colours_of_nobody() {
    let draw = json!({"cost": ["tap", {"pay_life": "identity_colors"}], "do": {"effects": [{"draw": {}}]}});
    let room = card("Room", json!({"types": ["land"], "abilities": [{ "activated": draw }]}));
    let chief = with(
        creature("Chief", 2, 2),
        json!({"supertypes": ["legendary"], "cost": "{G}"}),
    );
    let t = game(vec![room.clone(), chief.clone()]).field(A, &["Room"]).start();
    assert!(t.activations("Room").is_empty());
    let g = game(vec![room, chief]).field(A, &["Room"]).commanders(A, &["Chief"]);
    let mut t = g.start();
    let life = t.life(A);
    t.activate(A, "Room", &[]);
    assert_eq!(t.life(A), life - 1);
}

/// Rules 701.24c and 701.24d: a library is shuffled also if there is nothing to shuffle
/// into it, or if it is somewhere else by now.
#[test]
fn shuffling_nothing() {
    let cards_in = |who: serde_json::Value| json!({"cards_in": {"zone": "graveyard", "who": who, "filter": "any"}});
    let cards = vec![
        watcher("Watcher", json!({"shuffles": "any"})),
        instant(
            "Everybody",
            &[],
            json!([{"shuffle_into_library": cards_in(json!("each_player"))}]),
        ),
        instant(
            "Mine",
            &[],
            json!([{"exile": "this"}, {"shuffle_into_library": cards_in(json!("you"))}]),
        ),
        with(
            creature("Returner", 1, 1),
            json!({"abilities": [trigger(json!({"dies": "this"}), json!([{"shuffle_into_library": "this"}]))]}),
        ),
        instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        instant("Purge", &[], json!([{"exile": cards_in(json!("each_player"))}])),
    ];
    let mut t = game(cards)
        .field(A, &["Watcher", "Returner"])
        .hand(A, &["Everybody", "Mine", "Kill", "Purge"])
        .start();
    t.cast_and_resolve(A, "Everybody", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "Mine", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.cast(A, "Kill", &[t.target("Returner")]);
    t.resolve();
    t.cast(A, "Purge", &[]);
    t.resolve_all();
    assert!(t.in_exile("Returner"));
    assert_eq!(t.life(A), 24);
}

/// Rule 701.60d: what is suspected already doesn't become suspected again, so it gets
/// nothing back that it has lost since.
#[test]
fn suspected_only_once() {
    let suspect = json!([{"modify": {"what": {"target": 0}, "until": "forever",
        "gives": [{"mark": "suspected"}, {"add_keyword": "menace"}]}}]);
    let blank = json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"], "until": "forever"}}]);
    let cards = vec![
        instant("Suspect", &[a_creature()], suspect),
        instant("Blank", &[a_creature()], blank),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .hand(A, &["Suspect", "Suspect", "Blank"])
        .start();
    let bear = t.target("Bear");
    for (name, menace) in [("Suspect", 1), ("Blank", 0), ("Suspect", 0)] {
        t.cast_and_resolve(A, name, &[bear]);
        assert_eq!(t.now("Bear").keywords.iter().count(), menace, "{name}");
    }
}

/// Rule 509.3e: "becomes blocked by two or more creatures" triggers as the blocks are
/// declared, or as an effect adds the second one. A third one is nothing new.
#[test]
fn blocked_by_one_more() {
    let add = json!([{"create_token": {"token": "Cat", "attacking": {"blocking": {"target": 0}}}}]);
    let cards = vec![
        watcher("Watcher", json!({"blocked_by_many": {"who": "any", "at_least": 2}})),
        creature("Bear", 2, 8),
        creature("Wall", 0, 8),
        creature("Fence", 0, 8),
        creature("Cat", 0, 1),
        instant("Help", &[a_creature()], add),
    ];
    for (blocks, lives) in [
        (&[("Wall", "Bear")][..], [20, 21, 21]),
        (&[("Wall", "Bear"), ("Fence", "Bear")], [21, 21, 21]),
    ] {
        let g = game(cards.clone())
            .field(A, &["Watcher", "Bear"])
            .field(B, &["Wall", "Fence"]);
        let mut t = g.hand(B, &["Help", "Help"]).start();
        t.attack(&["Bear"]);
        t.block(blocks);
        t.resolve_all();
        let bear = t.target("Bear");
        for (i, life) in lives.into_iter().enumerate() {
            if i > 0 {
                t.give_priority(B);
                t.cast(B, "Help", &[bear]);
                t.resolve_all();
            }
            assert_eq!(t.life(A), life, "{i} more than {}", blocks.len());
        }
    }
}
