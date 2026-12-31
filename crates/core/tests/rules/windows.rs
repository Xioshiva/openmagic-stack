//! "Cast this spell only ...", "any player may activate this ability" and mana
//! abilities that can be used "only as an instant".

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// `ability` uses `gain_life 1`.
fn font(more: Json) -> Json {
    let mut a = json!({"cost": [{"mana": "{0}"}], "do": {"effects": [{"gain_life": {"amount": 1}}]}});
    a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    card("Font", json!({"types": ["artifact"], "abilities": [{"activated": a}]}))
}
fn can_use(t: &mut Table, p: PlayerId) -> bool {
    t.give_priority(p);
    !t.activations("Font").is_empty()
}

/// "Cast this spell only during combat after blockers are declared" is a limit
/// for every way to cast it.
#[test]
fn cast_only_then() {
    let limit = json!({"cast_if": {"during": ["declare_blockers", "combat_damage"]}, "ways": [{"name": "free", "cost": "{0}"}]});
    let cards = vec![
        with(instant("Ambush", &[], json!([{"gain_life": {"amount": 1}}])), limit),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards).field(A, &["Bear"]).hand(A, &["Ambush"]).start();
    t.to(Step::PrecombatMain);
    assert_eq!(t.ways("Ambush"), []);
    t.attack(&["Bear"]);
    assert_eq!(t.ways("Ambush"), []);
    t.to(Step::DeclareBlockers);
    assert_eq!(t.ways("Ambush").len(), 2);
    t.to(Step::PostcombatMain);
    assert_eq!(t.ways("Ambush"), []);
}

/// The limit counts for effects that say "you may cast it", too.
#[test]
fn cast_only_then_from_exile() {
    let limited = with(
        creature("Angel", 4, 4),
        json!({"cast_if": {"at_least": [{"happened": {"casts_spell": {}}}, 2]}}),
    );
    let dig = instant(
        "Dig",
        &[],
        json!([{"exile": {"top_cards": {"count": 1}}}, {"cast": {"what": "last"}}]),
    );
    let mut t = game(vec![limited, dig])
        .on_top(A, &["Angel", "Angel"])
        .hand(A, &["Dig", "Dig"])
        .start();
    t.cast(A, "Dig", &[]);
    t.resolve();
    assert!(t.has_priority(), "it can't be cast");
    t.cast(A, "Dig", &[]);
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
}

/// Rule 602.1: "any player may activate this ability". The one who does it
/// pays, gets it and is "you".
#[test]
fn others_may_use_it() {
    for (by, who) in [("each_player", [true, true]), ("each_opponent", [false, true])] {
        let mut t = game(vec![font(json!({"by": by}))]).field(A, &["Font"]).start();
        t.to(Step::PrecombatMain);
        assert_eq!([can_use(&mut t, A), can_use(&mut t, B)], who, "{by}");
        t.activate(B, "Font", &[]);
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (20, 21));
    }
}

/// "... but only during their turn", and a cost that says {T}: tapping it is
/// not a question of whose creature it is (rule 602.5b).
#[test]
fn others_on_their_turn() {
    let more = json!({"by": "each_player", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}, "cost": ["tap"]});
    let mut t = game(vec![font(more)]).field(A, &["Font"]).start();
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!([can_use(&mut t, B), can_use(&mut t, A)], [true, false]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!([can_use(&mut t, A), can_use(&mut t, B)], [true, false]);
    t.go_to_turn(4, Step::Upkeep);
    t.activate(B, "Font", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Font").tapped), (21, true));
}

/// A mana ability that anybody may use pays for their spells.
#[test]
fn mana_for_everyone() {
    let well = json!({"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}, "by": "each_player"});
    let well = card(
        "Well",
        json!({"types": ["artifact"], "abilities": [{"activated": well}]}),
    );
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{1}", "keywords": ["flash"]}));
    let mut t = game(vec![well, bear]).field(A, &["Well"]).hand(B, &["Bear"]).start();
    t.to(Step::Upkeep);
    t.cast_and_resolve(B, "Bear", &[]);
    assert!(t.lives("Bear") && t.object("Well").tapped);
}

/// "Activate only as an instant": not while something is being paid for, but
/// it is still a mana ability that doesn't use the stack.
#[test]
fn mana_only_as_an_instant() {
    let diamond = |more: Json| {
        let mut a = json!({"cost": ["sacrifice_this"], "do": {"effects": [{"add_mana": {"mana": ["{C}{C}{C}"]}}]}});
        a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        card(
            "Diamond",
            json!({"types": ["artifact"], "abilities": [{"activated": a}]}),
        )
    };
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{3}", "keywords": ["flash"]}));
    for (more, at_once) in [(json!({}), true), (json!({"instant_speed": true}), false)] {
        let mut t = game(vec![diamond(more), bear.clone()])
            .field(A, &["Diamond"])
            .hand(A, &["Bear"])
            .start();
        t.to(Step::PrecombatMain);
        assert_eq!(t.castable("Bear"), at_once);
        if !at_once {
            let id = t.on_field("Diamond");
            let use_it = |c: &&Choice| match c {
                Choice::Activate { object, .. } | Choice::TapForMana { object, .. } => *object == id,
                _ => false,
            };
            let use_it = t.options().iter().find(use_it).unwrap().clone();
            t.submit(use_it);
            assert!(t.game.stack().is_empty());
        }
        t.cast_and_resolve(A, "Bear", &[]);
        assert!(t.lives("Bear") && !t.lives("Diamond"));
    }
}
