//! Cards that are cast in another way or at another time: rebound, split
//! second, madness, suspend and bestow (rule 702).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn song(name: &str, keywords: Json) -> Json {
    with(
        instant(name, &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{2}", "keywords": keywords}),
    )
}
fn free(c: Json) -> Json {
    with(c, json!({"cost": "{0}"}))
}
fn special(t: &Table) -> Option<Choice> {
    let is = |c: &&Choice| matches!(c, Choice::Special { .. });
    t.options().iter().find(is).cloned()
}
fn discarder() -> Json {
    instant("Waste", &[], json!([{"discard": {"count": 1}}]))
}

/// Rule 702.88a.
#[test]
fn rebound() {
    let mut t = game(vec![song("Song", json!(["rebound"])), mana_rock("Rock", "{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Song"])
        .library_size(A, 9)
        .library_size(B, 9)
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    assert!(t.in_exile("Song"));
    assert_eq!(t.life(A), 21);
    // Not in the upkeep of the other player.
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.life(A), 21);
    t.until(|t| t.asked() == "may_cast");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    // This time it was not cast from the hand.
    assert!(t.in_graveyard(A, "Song"));
}

/// Rule 702.61: only mana abilities and what triggers.
#[test]
fn split_second() {
    let mana = json!([{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}{C}"]}}]}}},
                      {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 5}}]}}}]);
    let rock = card("Rock", json!({"types": ["artifact"], "abilities": mana}));
    let when = json!({"casts_spell": {"who": "any"}});
    let mut t = game(vec![
        free(song("Fast", json!(["split_second"]))),
        free(song("Song", json!([]))),
        rock,
        watcher("Watcher", when),
    ])
    .field(B, &["Rock", "Watcher"])
    .hand(A, &["Fast", "Song"])
    .hand(B, &["Song"])
    .start();
    t.cast(A, "Fast", &[]);
    // The trigger is above it, and is resolved as usual.
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert_eq!((t.life(B), t.game.stack().len()), (21, 1));
    t.give_priority(B);
    assert!(!t.castable("Song"));
    assert!(t.activations("Rock").is_empty());
    assert!(t.options().iter().any(|c| matches!(c, Choice::TapForMana { .. })));
    t.resolve_all();
    t.cast(A, "Song", &[]);
    t.resolve();
    t.give_priority(B);
    assert!(t.castable("Song"));
    assert_eq!(t.activations("Rock").len(), 1);
}

/// Rule 702.35: the card goes to exile, and is discarded nevertheless.
#[test]
fn madness() {
    let start = || {
        game(vec![
            song("Song", json!([{"madness": "{1}"}])),
            discarder(),
            mana_rock("Rock", "{C}"),
            watcher("Watcher", json!({"discards_one": {"who": "you", "what": "any"}})),
        ])
        .field(A, &["Rock", "Watcher"])
        .hand(A, &["Waste", "Song"])
        .start()
    };
    let mut t = start();
    t.cast(A, "Waste", &[]);
    t.resolve();
    assert!(t.in_exile("Song"));
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    // The song and the one who saw the discarding.
    assert_eq!(t.life(A), 22);
    assert!(t.in_graveyard(A, "Song"));
    // Who does not cast it puts it into the graveyard.
    let mut t = start();
    t.cast(A, "Waste", &[]);
    t.until(|t| t.asked() == "may_cast");
    t.no();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Song"));
    assert_eq!(t.life(A), 21);
}

/// Something else that puts it into the graveyard has nothing to do with it.
#[test]
fn madness_is_about_discarding() {
    let mut t = game(vec![
        song("Song", json!([{"madness": "{1}"}])),
        instant("Mill", &[], json!([{"mill": {"count": 1}}])),
    ])
    .library_size(A, 5)
    .on_top(A, &["Song"])
    .hand(A, &["Mill"])
    .start();
    t.cast_and_resolve(A, "Mill", &[]);
    assert!(t.in_graveyard(A, "Song"));
}

/// Rule 702.62: it is cast for free when the last counter goes, and has haste.
#[test]
fn suspend() {
    let slow = with(
        creature("Slow", 3, 3),
        json!({"cost": "{7}", "keywords": [{"suspend": {"number": 2, "cost": "{1}"}}]}),
    );
    let mut t = game(vec![slow, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Slow"])
        .library_size(A, 9)
        .library_size(B, 9)
        .start();
    // Only when it could be cast, so not in the upkeep.
    t.to(Step::PrecombatMain);
    t.give_priority(A);
    let it = special(&t).unwrap();
    t.submit(it);
    t.whatever();
    assert!(t.in_exile("Slow"));
    let time = |t: &Table| t.game.object(t.game.exile()[0]).unwrap().counters["time"];
    assert_eq!(time(&t), 2);
    t.go_to_turn(3, Step::Draw);
    assert_eq!(time(&t), 1);
    t.until(|t| t.asked() == "may_cast");
    assert_eq!(t.game.turn(), 5);
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(t.lives("Slow") && t.now("Slow").has(&Keyword::Haste));
}

/// A card without a mana cost can be suspended; and it stays in exile if it is not cast.
#[test]
fn suspend_without_a_mana_cost() {
    let vision = with(
        instant("Vision", &[], json!([{"draw": {"count": 3}}])),
        json!({"cost": null, "types": ["sorcery"], "colors": ["U"], "keywords": [{"suspend": {"number": 1, "cost": "{1}"}}]}),
    );
    let mut t = game(vec![vision, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Vision"])
        .library_size(A, 9)
        .library_size(B, 9)
        .start();
    t.to(Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Vision"));
    let it = special(&t).unwrap();
    t.submit(it);
    t.whatever();
    t.until(|t| t.asked() == "may_cast");
    t.no();
    t.resolve_all();
    assert!(t.in_exile("Vision"));
}

fn satyr() -> Json {
    let grow = json!({"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}});
    with(
        creature("Satyr", 2, 2),
        json!({"types": ["enchantment", "creature"], "cost": "{1}", "keywords": [{"bestow": "{2}"}],
               "abilities": [grow]}),
    )
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn bestowing() -> Table {
    let copy = instant(
        "Copy",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    game(vec![
        satyr(),
        creature("Bear", 2, 2),
        kill(),
        copy,
        mana_rock("Rock", "{C}{C}"),
    ])
    .field(A, &["Bear", "Rock"])
    .hand(A, &["Satyr", "Copy"])
    .hand(B, &["Kill"])
    .start()
}

/// Rule 702.103: an Aura, until what it enchants is gone.
#[test]
fn bestow() {
    let mut t = bestowing();
    let bear = t.target("Bear");
    t.give_priority(A);
    assert_eq!(t.ways("Satyr").len(), 2);
    t.cast_by_at(A, "Satyr", "bestow", &[bear]);
    let spell = t.game.stack()[0].id;
    assert!(t.game.characteristics(spell).unwrap().subtypes.contains("Aura"));
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 4));
    assert!(!t.now("Satyr").is_creature() && t.now("Satyr").subtypes.contains("Aura"));
    // A copy of it is not bestowed.
    let it = t.target("Satyr");
    t.cast_and_resolve(A, "Copy", &[it]);
    let all = t.all_on_field("Satyr");
    let creatures = |t: &Table| {
        let is = |id: &&ObjectId| t.game.characteristics(**id).unwrap().is_creature();
        all.iter().filter(is).count()
    };
    assert_eq!((all.len(), creatures(&t)), (2, 1));
    t.cast_and_resolve(B, "Kill", &[bear]);
    assert_eq!(creatures(&t), 2);
}

/// Rule 702.103e: without its target it resolves as a creature.
#[test]
fn bestow_without_its_target() {
    let mut t = bestowing();
    let bear = t.target("Bear");
    t.give_priority(A);
    t.cast_by_at(A, "Satyr", "bestow", &[bear]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert!(!t.lives("Bear"));
    assert_eq!(t.pt("Satyr"), (2, 2));
    assert!(t.now("Satyr").is_creature());
}
