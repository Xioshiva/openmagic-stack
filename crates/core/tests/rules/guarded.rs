//! Shield, stun and finality counters, permanents that stay tapped and cards
//! that never reach the graveyard, mixed with older rules (122.1, 502.3, 614.6).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn put(name: &str, kind: &str, count: u32) -> Json {
    instant(
        name,
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": kind, "count": count}}]),
    )
}
fn on_target(name: &str, effect: &str) -> Json {
    instant(name, &[a_creature()], json!([{ effect: {"target": 0} }]))
}
fn gives(name: &str, gives: Json) -> Json {
    instant(
        name,
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": gives}}]),
    )
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// "If a card or token would be put into a graveyard from anywhere, exile it."
fn void() -> Json {
    enchantment("Void", json!([{"instead_of_graveyard": {"what": "any"}}]))
}
fn wrath() -> Json {
    instant("Wrath", &[], json!([{"destroy": {"each": "any"}}]))
}
fn counters(t: &Table, name: &str, kind: &str) -> u32 {
    t.object(name).counters.get(kind).copied().unwrap_or(0)
}

// ---- Shield counters ----

/// Rules 122.1c, 704.5g: only destruction by an effect is replaced. Damage that
/// was there before, on a creature that becomes smaller, still destroys it.
#[test]
fn a_shield_against_old_damage() {
    let hit = instant(
        "Hit",
        &[a_creature()],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    );
    let mut t = game(vec![
        hit,
        put("Shield", "shield", 1),
        gives("Shrink", json!([{"add_pt": [0, -1]}])),
        creature("Ox", 2, 4),
    ])
    .field(A, &["Ox"])
    .hand(A, &["Hit", "Shield", "Shrink"])
    .start();
    let ox = t.target("Ox");
    for spell in ["Hit", "Shield", "Shrink"] {
        t.cast_and_resolve(A, spell, &[ox]);
    }
    assert!(t.in_graveyard(A, "Ox"));
}

/// Rules 122.1c, 614.17, 702.12b: what cannot be destroyed keeps its counter,
/// and damage is prevented all the same.
#[test]
fn a_shield_on_something_indestructible() {
    let hit = instant(
        "Hit",
        &[a_creature()],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    );
    let god = keywords(creature("God", 2, 2), &["indestructible"]);
    let mut t = game(vec![hit, put("Shield", "shield", 1), on_target("Kill", "destroy"), god])
        .field(A, &["God"])
        .hand(A, &["Hit", "Shield", "Kill"])
        .start();
    let god = t.target("God");
    t.cast_and_resolve(A, "Shield", &[god]);
    t.cast_and_resolve(A, "Kill", &[god]);
    assert_eq!(counters(&t, "God", "shield"), 1);
    t.cast_and_resolve(A, "Hit", &[god]);
    assert_eq!((counters(&t, "God", "shield"), t.object("God").damage), (0, 0));
}

/// Rule 616.1: protection and the shield could both prevent the damage. The
/// controller can use the protection, which leaves the counter alone.
#[test]
fn a_shield_and_protection() {
    let storm = instant(
        "Storm",
        &[],
        json!([{"damage": {"to": {"each": {"type": "creature"}}, "amount": 1}}]),
    );
    let storm = with(storm, json!({"colors": ["R"]}));
    let knight = with(
        creature("Knight", 2, 2),
        json!({"keywords": [{"protection": {"color": "R"}}]}),
    );
    let mut t = game(vec![storm, put("Shield", "shield", 1), knight])
        .field(A, &["Knight"])
        .hand(A, &["Storm", "Shield"])
        .start();
    let knight = t.target("Knight");
    t.cast_and_resolve(A, "Shield", &[knight]);
    t.cast(A, "Storm", &[]);
    t.resolve();
    while t.asked() != "priority" {
        // Not the last one, which is the counter.
        let first = t.options()[0].clone();
        t.submit(first);
    }
    assert_eq!((counters(&t, "Knight", "shield"), t.object("Knight").damage), (1, 0));
}

/// Rule 615.12: against damage that cannot be prevented the counter is removed
/// all the same, and does not help.
#[test]
#[ignore = "engine: the counter stays"]
fn a_shield_against_damage_that_cannot_be_prevented() {
    let hit = instant(
        "Hit",
        &[a_creature()],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    );
    let rage = enchantment(
        "Rage",
        json!([{"rules_for": {"rules": [{"cant_prevent_damage": "any"}]}}]),
    );
    let mut t = game(vec![hit, rage, put("Shield", "shield", 1), creature("Ox", 2, 4)])
        .field(A, &["Ox", "Rage"])
        .hand(A, &["Hit", "Shield"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Shield", &[ox]);
    t.cast_and_resolve(A, "Hit", &[ox]);
    assert_eq!((t.object("Ox").damage, counters(&t, "Ox", "shield")), (3, 0));
}

/// Rules 122.1c, 510.4, 702.19b: each time damage is dealt costs a counter.
/// Trample does not care that the damage will be prevented.
#[test]
fn a_shield_in_combat() {
    let beast = keywords(creature("Beast", 5, 5), &["trample", "double_strike"]);
    for (shields, lives) in [(1, false), (2, true)] {
        let mut t = game(vec![
            beast.clone(),
            creature("Bear", 2, 2),
            put("Shield", "shield", shields),
        ])
        .field(A, &["Beast"])
        .field(B, &["Bear"])
        .hand(A, &["Shield"])
        .start();
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Shield", &[bear]);
        t.attack(&["Beast"]);
        t.block(&[("Bear", "Beast")]);
        for _ in 0..2 {
            t.go_to_damage_choice();
            if matches!(
                t.kind(),
                DecisionKind::AssignDamage {
                    to: Target::Player(_),
                    ..
                }
            ) {
                assert_eq!(
                    t.damage_choices(Target::Player(B)),
                    [0, 1, 2, 3],
                    "lethal damage is still 2"
                );
                t.submit(Choice::Number(3));
                continue;
            }
            t.submit(Choice::Number(2));
        }
        t.to(Step::PostcombatMain);
        assert_eq!((t.lives("Bear"), t.life(B)), (lives, 14));
    }
}

/// Rule 704.5j: the legend rule does not destroy.
#[test]
fn a_shield_and_the_legend_rule() {
    let queen = with(creature("Queen", 2, 2), json!({"supertypes": ["legendary"]}));
    let mut t = game(vec![queen, put("Shield", "shield", 1)])
        .field(A, &["Queen"])
        .hand(A, &["Queen", "Shield"])
        .start();
    let queen = t.target("Queen");
    t.cast_and_resolve(A, "Shield", &[queen]);
    t.cast(A, "Queen", &[]);
    t.resolve();
    // Keeps the new one.
    let new = *t.all_on_field("Queen").last().unwrap();
    t.submit(Choice::Object(new));
    assert_eq!((t.on_field("Queen"), counters(&t, "Queen", "shield")), (new, 0));
    assert!(t.in_graveyard(A, "Queen"));
}

// ---- Exile instead of the graveyard ----

/// Rules 122.1h, 603.6c, 702.93a: what is exiled does not come back by undying.
/// Rule 903.9a: a commander that is exiled can go to the command zone.
#[test]
fn a_finality_counter_on_a_commander() {
    let returns = trigger(
        json!({"dies": "this"}),
        json!([{"put_onto_battlefield": {"what": "this"}}]),
    );
    let ghost = with(
        creature("Ghost", 2, 2),
        json!({"supertypes": ["legendary"], "abilities": [returns]}),
    );
    let mut t = game(vec![ghost, put("End", "finality", 1), on_target("Kill", "destroy")])
        .commanders(A, &["Ghost"])
        .hand(A, &["End", "Kill"])
        .start();
    t.cast_commander(A, "Ghost");
    t.resolve();
    let ghost = t.target("Ghost");
    t.cast_and_resolve(A, "End", &[ghost]);
    t.cast(A, "Kill", &[ghost]);
    t.resolve();
    assert_eq!((t.in_exile("Ghost"), t.asked().as_str()), (true, "command_zone"));
    t.submit(Choice::Yes);
    assert!(t.in_command(A, "Ghost").is_some() && t.game.stack().is_empty());
}

/// Rules 614.6, 700.4: everything is destroyed at once, also what sends cards
/// into exile. It still counts for all of them, and nothing dies. The spell is
/// put into the graveyard later, when nothing stops it.
#[test]
fn the_void_is_destroyed_with_the_rest() {
    let grief = watcher("Grief", json!({"dies": "any"}));
    let mut t = game(vec![void(), wrath(), grief, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Void", "Grief"])
        .field(B, &["Bear"])
        .hand(A, &["Wrath"])
        .start();
    t.cast_and_resolve(A, "Wrath", &[]);
    t.resolve_all();
    assert_eq!((t.game.battlefield().len(), t.game.exile().len()), (0, 4));
    assert!(t.in_graveyard(A, "Wrath") && t.life(A) == 20);
}

/// Rules 614.6, 701.9c, 701.21a: discarding and sacrificing still happen, with
/// everything that waits for them, but nothing dies.
#[test]
fn discarding_and_sacrificing_into_the_void() {
    let bell = enchantment(
        "Bell",
        json!([
            trigger(json!({"discards": "you"}), json!([{"gain_life": {"amount": 1}}])),
            trigger(
                json!({"sacrifices": {"what": {"type": "creature"}}}),
                json!([{"gain_life": {"amount": 10}}])
            ),
            trigger(json!({"dies": "any"}), json!([{"gain_life": {"amount": 100}}])),
        ]),
    );
    let feast = instant(
        "Feast",
        &[],
        json!([{"sacrifice": {"what": {"type": "creature"}}}, {"discard": {"count": 1}}]),
    );
    let mut t = game(vec![void(), bell, feast, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Void", "Bell"])
        .hand(A, &["Feast", "Pebble"])
        .start();
    t.cast(A, "Feast", &[]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.game.exile().len()), (31, 3));
}

/// Rule 111.7: a token goes to the graveyard when only cards are exiled, so it
/// dies. With "card or token" it does not.
#[test]
fn tokens_and_the_void() {
    let line = enchantment("Line", json!([{"instead_of_graveyard": {"what": {"not": "token"}}}]));
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let kill = instant("Kill", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    for (name, life) in [("Line", 21), ("Void", 20)] {
        let grief = enchantment(
            "Grief",
            json!([trigger(
                json!({"dies": {"type": "creature"}}),
                json!([{"gain_life": {"amount": 1}}])
            )]),
        );
        let mut t = game(vec![
            void(),
            line.clone(),
            twin.clone(),
            kill.clone(),
            grief,
            creature("Bear", 2, 2),
        ])
        .field(A, &["Bear", name, "Grief"])
        .hand(A, &["Twin", "Kill"])
        .start();
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Twin", &[bear]);
        t.cast_and_resolve(A, "Kill", &[]);
        t.resolve_all();
        assert_eq!(
            (t.life(A), t.lives("Bear"), t.in_exile("Bear")),
            (life, false, true),
            "{name}"
        );
    }
}

/// "If this would be put into a graveyard from anywhere, shuffle it into its
/// owner's library instead."
fn giant() -> Json {
    with(
        creature("Giant", 9, 9),
        json!({"abilities": [{"instead_of_graveyard": {"what": "this", "to": "library"}}]}),
    )
}

/// Rules 113.6, 707.2: the ability counts that the permanent has at the end. A
/// copy has it, and the Giant without abilities has not.
#[test]
fn who_is_shuffled_away() {
    let mirror = with(
        creature("Mirror", 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = game(vec![
        giant(),
        mirror,
        twin,
        wrath(),
        gives("Hush", json!(["lose_all_abilities"])),
    ])
    .field(B, &["Giant"])
    .hand(A, &["Mirror", "Twin", "Hush", "Wrath"])
    .library_size(A, 5)
    .library_size(B, 5)
    .start();
    let giant = t.target("Giant");
    t.cast(A, "Mirror", &[]);
    t.resolve();
    t.submit(Choice::Object(giant.object().unwrap()));
    t.cast_and_resolve(A, "Twin", &[giant]);
    t.cast_and_resolve(A, "Hush", &[giant]);
    assert_eq!(t.all_on_field("Giant").len(), 3);
    t.cast_and_resolve(A, "Wrath", &[]);
    let size = |t: &Table, p| t.game.player(p).library.len();
    assert_eq!(
        (size(&t, A), size(&t, B)),
        (6, 5),
        "the Mirror, but neither the token nor the Giant"
    );
    assert!(t.in_graveyard(B, "Giant") && !t.in_graveyard(A, "Mirror"));
}

/// Rules 108.3, 400.3: a stolen one goes to the library of its owner.
#[test]
fn a_stolen_giant() {
    let mut t = game(vec![
        giant(),
        gives("Take", json!(["gain_control"])),
        on_target("Kill", "destroy"),
    ])
    .field(B, &["Giant"])
    .hand(A, &["Take", "Kill"])
    .library_size(A, 5)
    .library_size(B, 5)
    .start();
    let giant = t.target("Giant");
    t.cast_and_resolve(A, "Take", &[giant]);
    t.cast_and_resolve(A, "Kill", &[giant]);
    assert_eq!([A, B].map(|p| t.game.player(p).library.len()), [5, 6]);
}

// ---- Tapped for longer ----

/// Rules 122.1d, 502.3: while something else keeps it tapped, the stun counter
/// stays. In the untap steps of others it goes away like in its own.
#[test]
fn a_stunned_creature_and_other_rules() {
    let cards = vec![
        creature("Bear", 2, 2),
        on_target("Tap", "tap"),
        on_target("Hold", "stays_tapped"),
        put("Stun", "stun", 1),
        enchantment("Muse", json!([{"untaps_each_turn": {"controller": "you"}}])),
    ];
    let mut t = game(cards.clone())
        .field(B, &["Bear"])
        .hand(A, &["Tap", "Hold", "Stun"])
        .start();
    let bear = t.target("Bear");
    for spell in ["Tap", "Hold", "Stun"] {
        t.cast_and_resolve(A, spell, &[bear]);
    }
    let seen = [(2, 1, true), (4, 0, true), (6, 0, false)];
    for (turn, stun, tapped) in seen {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((counters(&t, "Bear", "stun"), t.object("Bear").tapped), (stun, tapped));
    }

    let mut t = game(cards)
        .field(A, &["Bear", "Muse"])
        .hand(A, &["Tap", "Stun"])
        .start();
    let bear = t.target("Bear");
    for spell in ["Tap", "Stun"] {
        t.cast_and_resolve(A, spell, &[bear]);
    }
    for (turn, stun, tapped) in [(2, 0, true), (3, 0, false)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((counters(&t, "Bear", "stun"), t.object("Bear").tapped), (stun, tapped));
    }
}

/// Rules 502.3, 611.2b: a thief that may stay tapped keeps what it took for as
/// long as it does.
#[test]
fn a_thief_that_stays_tapped() {
    let fox = with(
        creature("Fox", 1, 1),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "may_stay_tapped"}]}},
            {"activated": {"cost": ["tap"], "do": {"targets": [{"what": a_creature()}], "effects": [
                {"modify": {"what": {"target": 0}, "gives": ["gain_control"],
                    "until": {"while_this": {"all": [{"controller": "you"}, "tapped"]}}}}
            ]}}}
        ]}),
    );
    let mut t = game(vec![fox, creature("Bear", 2, 2)])
        .field(A, &["Fox"])
        .field(B, &["Bear"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Fox", &[bear]);
    t.resolve_all();
    let fox = t.on_field("Fox");
    for (stay, owner) in [(true, A), (false, B)] {
        t.until(|t| t.asked() == "leave_tapped");
        t.submit(if stay { Choice::Object(fox) } else { Choice::Done });
        t.until(|t| t.asked() == "priority");
        assert_eq!(t.now("Bear").controller, owner);
        t.to(Step::End);
    }
}

// ---- Abilities that cannot be activated ----

/// Rules 602.5, 605.1a, 702.51a, 702.122a: a creature whose abilities cannot be
/// activated can still be tapped for the costs of others, but gives no mana.
#[test]
fn an_arrested_creature() {
    let elf = with(
        creature("Elf", 2, 2),
        json!({"colors": ["G"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let cart = card(
        "Cart",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 5, "toughness": 5, "keywords": [{"crew": 2}]}),
    );
    let plain = with(instant("Plain", &[], json!([{"draw": {}}])), json!({"cost": "{G}"}));
    let help = with(plain.clone(), json!({"name": "Help", "keywords": ["convoke"]}));
    let arrest = gives("Arrest", json!([{"rule": "cant_activate"}]));
    for crew in [true, false] {
        let mut t = game(vec![
            elf.clone(),
            cart.clone(),
            plain.clone(),
            help.clone(),
            arrest.clone(),
        ])
        .field(A, &["Elf", "Cart"])
        .hand(A, &["Arrest", "Plain", "Help"])
        .start();
        let elf = t.target("Elf");
        assert!(t.castable("Plain") && t.castable("Help"));
        t.cast_and_resolve(A, "Arrest", &[elf]);
        assert!(!t.castable("Plain") && t.castable("Help"));
        if crew {
            t.activate(A, "Cart", &[]);
            t.whatever();
            t.resolve_all();
            assert!(t.now("Cart").is(CardType::Creature));
        } else {
            t.cast_and_resolve(A, "Help", &[]);
        }
        assert!(t.object("Elf").tapped);
    }
}
