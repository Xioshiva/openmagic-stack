//! Auras that enchant players (rules 303.4, 702.5) with older rules: copies, stealing, blinking,
//! phasing, protection, changed targets and players who leave.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const C: PlayerId = PlayerId(2);

/// At the beginning of the enchanted player's upkeep they lose 1 life.
fn curse(who: &str) -> Json {
    let when = json!({"step_begins": {"step": "upkeep", "whose": "any"}});
    let ability = json!({"triggered": {"when": when, "while": {"turn_of": "enchanted_player"}, "do": {
        "effects": [{"lose_life": {"amount": 1, "who": "enchanted_player"}}]
    }}});
    let fields = json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura", "Curse"], "enchant_player": who, "abilities": [ability]});
    card("Hex", fields)
}
fn spell(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn on_it(name: &str, effect: Json) -> Json {
    spell(name, &[json!({"permanent": "any"})], json!([effect]))
}
fn enchants(t: &Table, name: &str) -> Vec<Option<PlayerId>> {
    let all = t.all_on_field(name).into_iter();
    all.map(|id| t.game.object(id).unwrap().on_player).collect()
}
fn choose(t: &mut Table, p: PlayerId) {
    let this = |c: &&Choice| matches!(c, Choice::Player(x) if *x == p);
    let c = t.options().iter().find(this).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{} {:?}", t.asked(), t.options())));
}

/// The copy that a spell makes is not cast, so its controller chooses a player for it, and
/// protection does not matter less for that (rules 303.4f, 303.4g).
#[test]
fn a_copy_of_a_curse() {
    let twin = on_it("Twin", json!({"create_copy": {"of": {"target": 0}}}));
    let mut t = game(vec![curse("any"), twin])
        .players(3)
        .hand(A, &["Hex"])
        .hand(B, &["Twin"])
        .start();
    t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
    let hex = t.target("Hex");
    t.cast(B, "Twin", &[hex]);
    t.resolve();
    assert_eq!(
        (t.asked().as_str(), t.player_to_act(), t.options().len()),
        ("attach_to", B, 3)
    );
    choose(&mut t, C);
    assert_eq!(enchants(&t, "Hex"), [Some(B), Some(C)]);
    t.go_to_turn(3, Step::Draw);
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20, 19, 19));
}

/// The copy of a spell that enchants a player keeps the target or gets a new one, and is a
/// token (rules 707.10, 707.10f).
#[test]
fn a_copy_of_the_spell() {
    let echo = spell(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![curse("any"), echo]).hand(A, &["Hex", "Echo"]).start();
    t.cast(A, "Hex", &[Target::Player(B)]);
    let on_stack = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[on_stack]);
    t.resolve();
    while !t.has_priority() {
        let new = Choice::Target(Target::Player(A));
        let c = if t.options().contains(&new) {
            new
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    let mut on = enchants(&t, "Hex");
    on.sort();
    assert_eq!(on, [Some(A), Some(B)]);
}

/// "Enchant opponent" is about an opponent of the one who controls it now (rule 303.4c).
#[test]
fn a_stolen_curse() {
    let steal = on_it(
        "Steal",
        json!({"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}),
    );
    for (who, stays) in [("any", true), ("opponent", false)] {
        for thief in [B, C] {
            let mut t = game(vec![curse(who), steal.clone()])
                .players(3)
                .hand(A, &["Hex"])
                .hand(thief, &["Steal"])
                .start();
            t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
            let hex = t.target("Hex");
            t.cast_and_resolve(thief, "Steal", &[hex]);
            assert_eq!(t.lives("Hex"), stays || thief == C, "{who} {thief}");
            assert_eq!(t.in_graveyard(A, "Hex"), !(stays || thief == C));
        }
    }
}

/// A Curse that comes back chooses again, but only a player that it can enchant. If there
/// is none it stays where it is (303.4g).
#[test]
fn a_curse_that_comes_back() {
    let blink = on_it("Blink", json!({"blink": {"target": 0}}));
    let blink = with(
        blink,
        json!({"spell": {"targets": [{"what": {"permanent": "any"}}], "effects": [{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]}}),
    );
    let ward = json!({"rules_for": {"who": "you", "rules": [{"protection": {"subtype": "Curse"}}]}});
    let ward = card("Ward", json!({"types": ["enchantment"], "abilities": [ward]}));
    for warded in [false, true] {
        let field: &[&str] = if warded { &["Ward"] } else { &[] };
        let mut t = game(vec![curse("opponent"), blink.clone(), ward.clone()])
            .players(3)
            .field(C, field)
            .hand(A, &["Hex", "Blink", "Blink"])
            .start();
        t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
        let hex = t.target("Hex");
        t.cast(A, "Blink", &[hex]);
        t.resolve();
        if !warded {
            assert_eq!(t.options().len(), 2);
            choose(&mut t, C);
        }
        assert_eq!(enchants(&t, "Hex"), [Some(if warded { B } else { C })]);
        if warded {
            // Now nobody is left.
            t.leave(B);
            assert!(!t.lives("Hex"));
        }
    }

    // Two players, and the only opponent is protected.
    let mut t = game(vec![curse("opponent"), with(ward, json!({"cost": "{0}"})), blink])
        .field(B, &["Ward"])
        .hand(A, &["Hex"])
        .start();
    t.give_priority(A);
    let hex = t.in_hand(A, "Hex");
    let target = |t: &Table| t.options().contains(&Choice::Cast(hex));
    assert!(!target(&t));
}

/// If the player has hexproof by the time the spell resolves, it does nothing and goes to
/// the graveyard (rule 608.3b).
#[test]
fn a_player_with_hexproof() {
    let veil = spell(
        "Veil",
        &[],
        json!([{"rules_for": {"who": "you", "rules": ["hexproof"]}}]),
    );
    let mut t = game(vec![curse("any"), veil])
        .hand(A, &["Hex", "Hex"])
        .hand(B, &["Veil"])
        .start();
    t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
    t.cast(A, "Hex", &[Target::Player(B)]);
    t.cast(B, "Veil", &[]);
    t.resolve_all();
    // The one that is there already stays: hexproof is only about targets.
    assert_eq!((enchants(&t, "Hex"), t.in_graveyard(A, "Hex")), (vec![Some(B)], true));
}

/// It phases out and in on the same player (702.26i). If that player has left meanwhile, it
/// goes to the graveyard.
#[test]
fn a_curse_phases_out() {
    let mist = on_it("Mist", json!({"phase_out": {"what": {"target": 0}}}));
    for left in [false, true] {
        let mut t = game(vec![curse("any"), mist.clone()])
            .players(3)
            .hand(A, &["Hex", "Mist"])
            .start();
        t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
        let hex = t.target("Hex");
        t.cast_and_resolve(A, "Mist", &[hex]);
        t.to(Step::End);
        if left {
            t.leave(B);
        }
        let back = if left { 3 } else { 4 };
        t.go_to_turn(back, Step::Upkeep);
        t.resolve_all();
        assert_eq!(t.lives("Hex"), !left);
        assert_eq!((t.in_graveyard(A, "Hex"), t.life(B)), (left, 20));
        if !left {
            assert_eq!(enchants(&t, "Hex"), [Some(B)]);
            t.go_to_turn(5, Step::Draw);
            assert_eq!(t.life(B), 19);
        }
    }
}

/// An Aura that is also a creature enchants nobody (303.4d), and "enchant creature" never
/// goes on a player or the other way round (303.4j).
#[test]
fn what_it_is_attached_to() {
    let gives = json!([{"add_type": "creature"}, {"set_pt": [2, 2]}]);
    let wake = on_it("Wake", json!({"modify": {"what": {"target": 0}, "gives": gives}}));
    let mut t = game(vec![curse("any"), wake]).hand(A, &["Hex", "Wake"]).start();
    t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
    let hex = t.target("Hex");
    t.cast_and_resolve(A, "Wake", &[hex]);
    assert!(t.in_graveyard(A, "Hex"));

    let coat = card(
        "Coat",
        json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}}),
    );
    let place = |name: &str, first: Target, to: Json, effect_target: Json| {
        let sling = spell(
            "Sling",
            &[json!({"permanent": "any"}), effect_target],
            json!([{"attach": {"what": {"target": 0}, "to": to}}]),
        );
        let mut t = game(vec![curse("any"), coat.clone(), sling, creature("Bear", 2, 2)])
            .field(B, &["Bear"])
            .hand(A, &["Hex", "Coat", "Sling"])
            .start();
        let bear = t.target("Bear");
        let first = if name == "Coat" { bear } else { first };
        t.cast_and_resolve(A, name, &[first]);
        let it = t.target(name);
        let second = if name == "Coat" { Target::Player(B) } else { bear };
        t.cast_and_resolve(A, "Sling", &[it, second]);
        let o = t.object(name);
        (o.attached_to.is_some(), o.on_player.is_some())
    };
    let b = Target::Player(B);
    let to = json!({"target": 1});
    assert_eq!(place("Coat", b, to.clone(), json!({"player": "any"})), (true, false));
    assert_eq!(place("Hex", b, to, a_creature()), (false, true));
}

/// Someone else becomes the target: only a player that this Aura can enchant.
#[test]
fn another_target() {
    let bend = spell(
        "Bend",
        &[json!({"spell": "any"})],
        json!([{"new_targets": {"target": 0}}]),
    );
    let mut t = game(vec![curse("opponent"), bend])
        .players(3)
        .hand(A, &["Hex"])
        .hand(B, &["Bend"])
        .start();
    t.cast(A, "Hex", &[Target::Player(B)]);
    let on_stack = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Bend", &[on_stack]);
    t.resolve();
    assert!(
        !t.options().contains(&Choice::Target(Target::Player(A))),
        "{:?}",
        t.options()
    );
    while !t.has_priority() {
        let new = Choice::Target(Target::Player(C));
        let c = if t.options().contains(&new) {
            new
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(enchants(&t, "Hex"), [Some(C)]);
}

/// When the enchanted player leaves, the Curse goes to the graveyard of its owner; when its
/// owner leaves, it is gone.
#[test]
fn somebody_leaves() {
    for who in [A, B, C] {
        let mut t = game(vec![curse("any")]).players(3).hand(A, &["Hex"]).start();
        t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
        t.go_to_turn(3, Step::PrecombatMain);
        t.leave(who);
        assert_eq!(t.lives("Hex"), who == C, "{who}");
        assert_eq!(t.in_graveyard(A, "Hex"), who == B);
    }
}

/// "Each Aura attached to a permanent" does not count it, and it is no part of what makes a
/// permanent "enchanted".
#[test]
fn it_is_on_no_permanent() {
    let count = json!({"count": {"all": [{"subtype": "Aura"}, {"attached_to": {"each": "any"}}]}});
    let look = spell("Look", &[], json!([{"gain_life": {"amount": count}}]));
    let coat = card(
        "Coat",
        json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}}),
    );
    let mut t = game(vec![curse("any"), look, coat, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Hex", "Look", "Coat"])
        .start();
    t.cast_and_resolve(A, "Hex", &[Target::Player(B)]);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Coat", &[bear]);
    t.cast_and_resolve(A, "Look", &[]);
    assert_eq!(t.life(A), 21);
}
