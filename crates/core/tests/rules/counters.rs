//! Counters with rules of their own (rule 122.1), permanents that stay tapped,
//! and cards that go to exile instead of somewhere else.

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
fn counters_on(t: &Table, name: &str, kind: &str) -> u32 {
    t.object(name).counters.get(kind).copied().unwrap_or(0)
}

/// Rule 122.1d: a stun counter goes away instead of the permanent untapping,
/// in the untap step and by effects.
#[test]
fn stun_counters() {
    let cards = vec![
        creature("Bear", 2, 2),
        put("Stun", "stun", 3),
        on_target("Tap", "tap"),
        on_target("Untap", "untap"),
    ];
    let mut t = game(cards)
        .field(B, &["Bear"])
        .hand(A, &["Stun", "Tap", "Untap"])
        .start();
    t.cast_and_resolve(A, "Stun", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Tap", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Untap", &[t.target("Bear")]);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (true, 2));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (true, 1));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (true, 0));
    t.go_to_turn(6, Step::Upkeep);
    assert!(!t.object("Bear").tapped);
}

/// Rule 122.1d: an untapped permanent keeps its stun counters.
#[test]
fn stun_counters_on_untapped_permanents() {
    let mut t = game(vec![creature("Bear", 2, 2), put("Stun", "stun", 1)])
        .field(B, &["Bear"])
        .hand(A, &["Stun"])
        .start();
    t.cast_and_resolve(A, "Stun", &[t.target("Bear")]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (false, 1));
}

/// Rule 122.1c: a shield counter stops destruction by effects and damage. One
/// is enough for everything that is dealt at the same time.
#[test]
fn shield_counters() {
    let cards = vec![
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
        creature("Cow", 3, 3),
        put("Shield", "shield", 2),
        on_target("Kill", "destroy"),
        instant(
            "Shrink",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, -2]}]}}]),
        ),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .field(B, &["Ox", "Cow"])
        .hand(A, &["Shield", "Kill", "Shrink"])
        .start();
    t.cast_and_resolve(A, "Shield", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    assert_eq!(counters_on(&t, "Bear", "shield"), 1);
    t.attack(&["Bear"]);
    t.block(&[("Ox", "Bear"), ("Cow", "Bear")]);
    t.to(Step::EndCombat);
    assert_eq!((counters_on(&t, "Bear", "shield"), t.object("Bear").damage), (0, 0));

    // Rule 704.5f does not destroy.
    let shield = put("Shield", "shield", 1);
    let shrink = instant(
        "Shrink",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, -2]}]}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), shield, shrink])
        .field(A, &["Bear"])
        .hand(A, &["Shield", "Shrink"])
        .start();
    t.cast_and_resolve(A, "Shield", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Shrink", &[t.target("Bear")]);
    assert!(t.in_graveyard(A, "Bear"));
}

/// Rule 122.1h: a finality counter exiles what would go to the graveyard, so
/// nothing died. It does not matter for other zones.
#[test]
fn finality_counters() {
    let cards = || {
        vec![
            creature("Bear", 2, 2),
            watcher("Grief", json!({"dies": "any"})),
            put("End", "finality", 1),
            on_target("Kill", "destroy"),
            on_target("Bounce", "return_to_hand"),
        ]
    };
    for (spell, exiled, hand) in [("Kill", true, 0), ("Bounce", false, 1)] {
        let mut t = game(cards())
            .field(A, &["Bear", "Grief"])
            .hand(A, &["End", spell])
            .start();
        t.cast_and_resolve(A, "End", &[t.target("Bear")]);
        t.cast_and_resolve(A, spell, &[t.target("Bear")]);
        t.resolve_all();
        assert_eq!((t.in_exile("Bear"), t.hand_size(A), t.life(A)), (exiled, hand, 20));
    }
}

/// Rule 502.3: "doesn't untap during its controller's next untap step" is over
/// after that step, whether or not the permanent was tapped then.
#[test]
fn staying_tapped_once() {
    let freeze = || {
        instant(
            "Freeze",
            &[a_creature()],
            json!([{"tap": {"target": 0}}, {"stays_tapped": {"target": 0}}]),
        )
    };
    let mut t = game(vec![creature("Bear", 2, 2), freeze(), on_target("Untap", "untap")])
        .field(B, &["Bear"])
        .hand(A, &["Freeze", "Freeze", "Untap"])
        .start();
    // Twice in the same turn is not longer than once.
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.object("Bear").tapped);
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.object("Bear").tapped);
    t.go_to_turn(4, Step::Upkeep);
    assert!(!t.object("Bear").tapped);

    let mut t = game(vec![
        creature("Bear", 2, 2),
        freeze(),
        on_target("Untap", "untap"),
        on_target("Tap", "tap"),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Freeze", "Untap", "Tap"])
    .start();
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Untap", &[t.target("Bear")]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Tap", &[t.target("Bear")]);
    t.go_to_turn(4, Step::Upkeep);
    assert!(!t.object("Bear").tapped);
}

/// Rule 502.3: some permanents may stay tapped if their controller wants, and
/// some untap in the untap steps of others too.
#[test]
fn other_untap_steps() {
    let lazy = with(
        creature("Sloth", 2, 2),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "may_stay_tapped"}]}},
            {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
        ]}),
    );
    let rock = card(
        "Rock",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
        ]}),
    );
    let mut t = game(vec![lazy.clone(), rock.clone()])
        .field(A, &["Sloth", "Rock"])
        .start();
    t.activate(A, "Sloth", &[]);
    t.resolve_all();
    t.activate(A, "Rock", &[]);
    t.resolve_all();
    t.until(|t| t.asked() == "leave_tapped");
    let sloth = t.on_field("Sloth");
    assert_eq!(t.options(), [Choice::Object(sloth), Choice::Done]);
    t.submit(Choice::Object(sloth));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(["Sloth", "Rock"].map(|n| t.object(n).tapped), [true, false]);
    t.until(|t| t.asked() == "leave_tapped");
    t.submit(Choice::Done);
    assert!(!t.object("Sloth").tapped);

    let muse = with(
        creature("Muse", 1, 1),
        json!({"abilities": [{"untaps_each_turn": {"all": [{"type": "artifact"}, {"controller": "you"}]}}]}),
    );
    let mut t = game(vec![muse, rock]).field(A, &["Muse", "Rock"]).start();
    t.activate(A, "Rock", &[]);
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.object("Rock").tapped);
}

/// Rule 614.6: "a creature dealt damage this way" is only one that was dealt
/// damage, and the replacement lasts for the turn.
#[test]
fn exiled_instead_of_dying_this_turn() {
    let burn = instant(
        "Burn",
        &[],
        json!([
            {"damage": {"amount": 2, "to": {"each": {"type": "creature"}}}},
            {"modify": {"what": "damaged", "gives": [{"rule": "exiled_instead_of_dying"}]}}
        ]),
    );
    let cards = vec![
        creature("Bear", 2, 2),
        creature("Ox", 4, 4),
        keywords(creature("Cat", 4, 4), &[]),
        put("Shield", "shield", 1),
        on_target("Kill", "destroy"),
        burn,
    ];
    let mut t = game(cards)
        .field(B, &["Bear", "Ox", "Cat"])
        .hand(A, &["Shield", "Burn", "Kill", "Kill"])
        .start();
    t.cast_and_resolve(A, "Shield", &[t.target("Cat")]);
    t.cast_and_resolve(A, "Burn", &[]);
    assert!(t.in_exile("Bear"));
    t.cast_and_resolve(A, "Kill", &[t.target("Ox")]);
    assert!(t.in_exile("Ox"));
    // Its damage was prevented.
    t.cast_and_resolve(A, "Kill", &[t.target("Cat")]);
    assert!(t.in_graveyard(B, "Cat"));
}

/// Rule 702.84a: "if it would leave the battlefield, exile it instead".
#[test]
fn exiled_instead_of_leaving() {
    let bind = instant(
        "Bind",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"rule": "exiled_instead_of_leaving"}], "until": "forever"}}]),
    );
    for way in ["destroy", "return_to_hand", "shuffle_into_library"] {
        let mut t = game(vec![creature("Bear", 2, 2), bind.clone(), on_target("Spell", way)])
            .field(A, &["Bear"])
            .hand(A, &["Bind", "Spell"])
            .start();
        t.cast_and_resolve(A, "Bind", &[t.target("Bear")]);
        t.cast_and_resolve(A, "Spell", &[t.target("Bear")]);
        assert!(t.in_exile("Bear"), "{way}");
    }
}

/// Rules 614.6, 113.6: cards that never go to the graveyard, from anywhere.
#[test]
fn instead_of_the_graveyard() {
    // The ability of the card itself works in the hand and on the battlefield.
    let giant = with(
        creature("Giant", 9, 9),
        json!({"abilities": [{"instead_of_graveyard": {"what": "this", "to": "library"}}]}),
    );
    let forget = instant("Forget", &[], json!([{"discard": {"count": 1}}]));
    let mut t = game(vec![giant.clone(), forget, on_target("Kill", "destroy")])
        .field(A, &["Giant"])
        .hand(A, &["Kill"])
        .library_size(A, 5)
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Giant")]);
    assert_eq!(
        (t.game.player(A).library.len(), t.game.player(A).graveyard.len()),
        (6, 1)
    );
    let forget = instant("Forget", &[], json!([{"discard": {"count": 1}}]));
    let mut t = game(vec![giant, forget])
        .hand(A, &["Forget", "Giant"])
        .library_size(A, 5)
        .start();
    t.cast_and_resolve(A, "Forget", &[]);
    assert_eq!(
        (t.game.player(A).library.len(), t.game.player(A).graveyard.len()),
        (6, 1)
    );

    // Cards of opponents are exiled, also spells that are done.
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [
            {"instead_of_graveyard": {"what": {"owner": "opponent"}}}
        ]}),
    );
    let mill = instant("Mill", &[], json!([{"mill": {"count": 2, "who": "each_player"}}]));
    let mut t = game(vec![void, mill]).field(A, &["Void"]).hand(B, &["Mill"]).start();
    t.cast_and_resolve(B, "Mill", &[]);
    assert_eq!(
        (t.game.player(A).graveyard.len(), t.game.player(B).graveyard.len()),
        (2, 0)
    );
    assert_eq!(t.game.exile().len(), 3);
}

/// Rule 614.6: a spell cast from the graveyard that is exiled only instead of
/// going back there.
#[test]
fn spells_exiled_instead_of_the_graveyard() {
    let shock = instant("Shock", &[], json!([{"damage": {"amount": 2, "to": "each_opponent"}}]));
    let again = |effects: Json| {
        instant(
            "Again",
            &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
            effects,
        )
    };
    let now = again(json!([{"cast": {"what": {"target": 0}}}, {"exile_after": "last"}]));
    let later = again(json!([{"may_play": {"what": {"target": 0}, "exile_after": true}}]));
    for (again, now) in [(now, true), (later, false)] {
        let mut t = game(vec![shock.clone(), again]).hand(A, &["Shock", "Again"]).start();
        t.cast_and_resolve(A, "Shock", &[]);
        let card = Target::Object(t.game.player(A).graveyard[0]);
        t.cast(A, "Again", &[card]);
        if now {
            t.until(|t| t.asked() == "may_cast");
            let first = t.options()[0].clone();
            t.submit(first);
        } else {
            t.resolve_all();
            t.cast_by(A, "Shock", "");
        }
        t.resolve_all();
        assert_eq!(
            (t.life(B), t.in_exile("Shock"), t.in_graveyard(A, "Again")),
            (16, true, true)
        );
    }
}

/// Rule 614.1c: a permanent that enters with counters never was without them.
/// One that enters as a copy of something has them as well.
#[test]
fn entering_with_counters() {
    let mimic = with(
        creature("Mimic", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let back = |what: Json| {
        json!([
            {"mill": {"count": 1}},
            {"put_onto_battlefield": {"what": what, "tapped": true, "counters": [["+1/+1", 2], ["flying", 1]]}}
        ])
    };
    for (name, size) in [("Wisp", (2, 2)), ("Mimic", (4, 4))] {
        let from = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
        let cards = vec![
            creature("Wisp", 0, 0),
            creature("Bear", 2, 2),
            mimic.clone(),
            instant("Back", &[], back(from)),
        ];
        let mut t = game(cards)
            .field(B, &["Bear"])
            .on_top(A, &[name])
            .hand(A, &["Back"])
            .start();
        t.cast(A, "Back", &[]);
        t.until(|t| t.asked() == "choose_copy" || t.game.stack().is_empty());
        if name == "Mimic" {
            t.submit(Choice::Object(t.on_field("Bear")));
        }
        let new = *t.game.battlefield().last().unwrap();
        let now = t.game.characteristics(new).unwrap();
        assert_eq!(
            (now.pow(), now.tough(), now.has(&Keyword::Flying)),
            (size.0, size.1, true),
            "{name}"
        );
        assert!(t.game.object(new).unwrap().tapped);
    }
}

/// Rule 602.5: abilities that can't be activated, with and without mana abilities.
#[test]
fn abilities_that_cannot_be_activated() {
    let rod = |rule: &str| {
        card(
            "Rod",
            json!({"types": ["enchantment"], "abilities": [
                {"static": {"affects": {"type": "artifact"}, "gives": [{"rule": rule}]}}
            ]}),
        )
    };
    let engine = with(
        mana_rock("Engine", "{C}"),
        json!({"abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}},
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
        ]}),
    );
    for (rule, mana) in [("cant_activate", false), ("cant_activate_but_mana", true)] {
        let mut t = game(vec![rod(rule), engine.clone()])
            .field(A, &["Rod", "Engine"])
            .start();
        t.give_priority(A);
        let id = t.on_field("Engine");
        let taps = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
        assert_eq!(t.options().iter().any(taps), mana);
        assert_eq!(t.activations("Engine"), vec![]);
    }
}
