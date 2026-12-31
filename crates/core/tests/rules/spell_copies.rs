//! Copies of permanent spells, copies aimed at something else and changed
//! targets (rules 115.7, 608.3f, 707.10).

use crate::commander::legend;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Copies a spell as `with` says.
fn echo(more: Json) -> Json {
    let mut copy = json!({"what": {"target": 0}, "new_targets": false});
    copy.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    instant("Echo", &[json!({"spell": "any"})], json!([{"copy_spell": copy}]))
}
fn grow() -> Json {
    let pump = json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [3, 3]}]}}]);
    instant("Grow", &[a_creature()], pump)
}
/// The latest spell or, if there is none, ability.
fn top(t: &Table) -> Target {
    let all = t.game.stack();
    let spell = all.iter().rfind(|i| i.is_spell());
    Target::Object(spell.or(all.last()).unwrap().id)
}
/// Gets a counter each time this happens.
fn watch(name: &str, when: Json) -> Json {
    let count = trigger(when, json!([{"put_counters": {"on": "this", "kind": "seen"}}]));
    card(name, json!({"types": ["artifact"], "abilities": [count]}))
}
fn power(t: &Table, name: &str) -> i32 {
    t.pt(name).0
}

/// Rule 608.3f: the copy becomes a token. It enters, but it is neither cast nor
/// created.
#[test]
fn a_copied_creature_spell() {
    let bear = with(
        creature("Bear", 2, 2),
        json!({"abilities": [
            trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 1}}])),
            {"triggered": {"when": {"enters": "this"}, "if": "was_cast", "do": {"effects": [{"gain_life": {"amount": 10}}]}}}
        ]}),
    );
    let mut t = game(vec![
        bear,
        echo(json!({})),
        watch("Mint", json!({"creates": {}})),
        watch("Critic", json!({"casts_spell": {}})),
    ])
    .field(A, &["Mint", "Critic"])
    .hand(A, &["Bear", "Echo"])
    .start();
    t.cast(A, "Bear", &[]);
    let spell = top(&t);
    t.cast(A, "Echo", &[spell]);
    t.resolve_all();
    let bears = t.all_on_field("Bear");
    let tokens = bears.iter().filter(|id| t.game.object(**id).unwrap().token);
    assert_eq!((bears.len(), tokens.count()), (2, 1));
    assert_eq!(t.life(A), 20 + 1 + 1 + 10);
    let seen = |name: &str| t.object(name).counters.values().sum::<u32>();
    assert_eq!((seen("Mint"), seen("Critic")), (0, 2));
}

/// Rule 707.9: "except the copy isn't legendary" stays true for the token.
#[test]
fn a_copy_with_exceptions() {
    for (except, left) in [
        (json!([]), 1),
        (
            json!([{"remove_supertype": "legendary"}, {"set_pt": [1, 1]}, {"add_subtype": "Spirit"}]),
            2,
        ),
    ] {
        let mut t = game(vec![legend("Queen", 4, 4), echo(json!({"except": except}))])
            .hand(A, &["Queen", "Echo"])
            .start();
        t.cast(A, "Queen", &[]);
        let spell = top(&t);
        t.cast(A, "Echo", &[spell]);
        t.resolve();
        t.resolve();
        t.whatever();
        t.resolve_all();
        t.whatever();
        let all = t.all_on_field("Queen");
        assert_eq!(all.len(), left);
        if left == 2 {
            let token = all.iter().find(|id| t.game.object(**id).unwrap().token).unwrap();
            let c = t.game.characteristics(*token).unwrap();
            assert!((c.power, c.toughness) == (Some(1), Some(1)) && c.is_a("Spirit"));
        }
    }
}

/// What the text gives to the copy stays with the token (rule 400.7a).
#[test]
fn the_copy_gains_haste() {
    let hurry = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([
            {"copy_spell": {"what": {"target": 0}, "new_targets": false}},
            {"modify": {"what": "last", "gives": [{"add_keyword": "haste"}], "until": "forever"}}
        ]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), hurry])
        .hand(A, &["Bear", "Echo"])
        .start();
    t.cast(A, "Bear", &[]);
    let spell = top(&t);
    t.cast(A, "Echo", &[spell]);
    t.resolve_all();
    for id in t.all_on_field("Bear") {
        let o = t.game.object(id).unwrap();
        let hasty = t.game.characteristics(id).unwrap().has(&Keyword::Haste);
        assert_eq!(hasty, o.token);
    }
}

/// One that copies for each other creature that the spell could target.
fn leader() -> Json {
    let own = json!({"all": ["other", {"type": "creature"}, {"controller": "you"}]});
    with(
        creature("Leader", 1, 1),
        json!({"abilities": [trigger(
            json!({"casts_spell": {"what": {"targets_only": {"permanent": "this"}}}}),
            json!([{"copy_spell": {"what": "that", "aimed_at": {"each": own}, "new_targets": false}}])
        )]}),
    )
}

#[test]
fn a_copy_for_each_other_creature() {
    let slug = keywords(creature("Slug", 1, 1), &["shroud"]);
    let mut t = game(vec![
        leader(),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        slug,
        grow(),
    ])
    .field(A, &["Leader", "Bear", "Slug"])
    .field(B, &["Ox"])
    .hand(A, &["Grow", "Grow"])
    .start();
    let it = t.target("Leader");
    t.cast(A, "Grow", &[it]);
    t.resolve_all();
    let powers = ["Leader", "Bear", "Slug", "Ox"].map(|n| power(&t, n));
    assert_eq!(
        powers,
        [4, 5, 1, 2],
        "not the one with shroud, nor that of the opponent"
    );
    let other = t.target("Bear");
    t.cast(A, "Grow", &[other]);
    t.resolve_all();
    assert_eq!(["Leader", "Bear"].map(|n| power(&t, n)), [4, 8]);
}

/// With several targets that are all the same creature it is still the only one.
#[test]
fn targets_it_twice() {
    let twice = instant(
        "Twice",
        &[a_creature(), a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 0]}]}},
            {"modify": {"what": {"target": 1}, "gives": [{"add_pt": [2, 0]}]}}
        ]),
    );
    for both in [true, false] {
        let mut t = game(vec![leader(), creature("Bear", 2, 2), twice.clone()])
            .field(A, &["Leader", "Bear"])
            .hand(A, &["Twice"])
            .start();
        let (it, bear) = (t.target("Leader"), t.target("Bear"));
        t.cast(A, "Twice", &[it, if both { it } else { bear }]);
        t.resolve_all();
        let powers = ["Leader", "Bear"].map(|n| power(&t, n));
        assert_eq!(powers, if both { [4, 5] } else { [2, 4] });
    }
}

fn redirect(what: Json, more: Json) -> Json {
    let mut e = json!({"of": {"target": 0}});
    e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    instant("Redirect", &[what], json!([{"change_targets": e}]))
}

/// Rule 115.7a: the target has to change if it can, and only to a legal one.
#[test]
fn a_changed_target() {
    let single = json!({"spell": "single_target"});
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        grow(),
        redirect(single.clone(), json!({})),
    ])
    .field(A, &["Bear"])
    .field(B, &["Ox"])
    .hand(A, &["Grow", "Grow"])
    .hand(B, &["Redirect", "Redirect"])
    .start();
    let bear = t.target("Bear");
    t.cast(A, "Grow", &[bear]);
    let spell = top(&t);
    t.cast(B, "Redirect", &[spell]);
    t.resolve_all();
    assert_eq!(
        ["Bear", "Ox"].map(|n| power(&t, n)),
        [2, 5],
        "nobody is asked, there is only one other"
    );
}

#[test]
fn nothing_else_to_change_to() {
    let single = json!({"spell": "single_target"});
    let mut t = game(vec![creature("Bear", 2, 2), grow(), redirect(single, json!({}))])
        .field(A, &["Bear"])
        .hand(A, &["Grow"])
        .hand(B, &["Redirect"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Grow", &[bear]);
    let spell = top(&t);
    t.cast(B, "Redirect", &[spell]);
    t.resolve_all();
    assert_eq!(power(&t, "Bear"), 5);
}

/// Two targets are not a single one, even if they are the same creature.
#[test]
fn a_single_target() {
    let twice = instant("Twice", &[a_creature(), a_creature()], json!([]));
    let single = json!({"spell": "single_target"});
    let mut t = game(vec![creature("Bear", 2, 2), twice, grow(), redirect(single, json!({}))])
        .field(A, &["Bear"])
        .hand(A, &["Grow", "Twice", "Redirect"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Twice", &[bear, bear]);
    assert!(!t.castable("Redirect"));
    t.cast(A, "Grow", &[bear]);
    assert!(t.castable("Redirect"));
}

/// "Change the target to this creature", and "the new target must be a player".
#[test]
fn only_to_these() {
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    );
    let mirror = json!({"to": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}});
    let players = json!({"only": {"player": "any"}});
    for (how, bear, life) in [(mirror, false, 20), (players, true, 17)] {
        let spell = json!({"spell": {"targets_only": {"player": "any"}}});
        let mut t = game(vec![
            creature("Bear", 2, 2),
            creature("Ox", 1, 9),
            bolt.clone(),
            redirect(spell, how),
        ])
        .field(A, &["Ox"])
        .field(B, &["Bear"])
        .hand(A, &["Bolt"])
        .hand(B, &["Redirect"])
        .start();
        t.cast(A, "Bolt", &[Target::Player(B)]);
        let spell = top(&t);
        t.cast(B, "Redirect", &[spell]);
        t.resolve_all();
        assert_eq!((t.lives("Bear"), t.life(A), t.life(B)), (bear, life, 20));
    }
}

/// Only triggered abilities, and only those that you control.
#[test]
fn a_triggered_ability() {
    let own = json!({"ability": {"all": ["triggered_ability", {"controller": "you"}]}});
    let again = instant("Again", &[own], json!([{"copy_spell": {"what": {"target": 0}}}]));
    let bell = |name: &str| {
        with(
            card(name, json!({"types": ["artifact"]})),
            json!({"abilities": [
                trigger(json!({"casts_spell": {"what": {"type": "creature"}}}), json!([{"gain_life": {"amount": 1}}])),
                {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 5}}]}}}
            ]}),
        )
    };
    let mut t = game(vec![bell("Bell"), again.clone(), creature("Bear", 2, 2)])
        .field(A, &["Bell"])
        .hand(A, &["Bear", "Again"])
        .start();
    t.activate(A, "Bell", &[]);
    assert!(!t.castable("Again"), "an activated ability");
    t.resolve_all();
    t.cast(A, "Bear", &[]);
    let it = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(A, "Again", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 5 + 2);
    let mut t = game(vec![bell("Bell"), again, creature("Bear", 2, 2)])
        .field(A, &["Bell"])
        .hand(A, &["Bear"])
        .hand(B, &["Again"])
        .start();
    t.cast(A, "Bear", &[]);
    t.give_priority(B);
    assert!(!t.castable("Again"), "somebody else's");
}

/// "Whenever you copy a spell" is not about casting one, nor about abilities.
#[test]
fn whenever_you_copy_a_spell() {
    let bell = with(
        card("Bell", json!({"types": ["artifact"]})),
        json!({"abilities": [trigger(json!({"casts_spell": {"what": {"type": "creature"}}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let again = instant(
        "Again",
        &[json!({"ability": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![
        watch("Critic", json!({"copies_spell": {}})),
        bell,
        echo(json!({"count": 2})),
        again,
        creature("Bear", 2, 2),
    ])
    .field(A, &["Critic", "Bell"])
    .hand(A, &["Bear", "Echo", "Again"])
    .start();
    let seen = |t: &Table| t.object("Critic").counters.values().sum::<u32>();
    t.cast(A, "Bear", &[]);
    let it = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(A, "Again", &[it]);
    t.resolve();
    assert_eq!(seen(&t), 0);
    t.resolve();
    t.resolve();
    let spell = top(&t);
    t.cast(A, "Echo", &[spell]);
    t.resolve_all();
    assert_eq!((seen(&t), t.all_on_field("Bear").len()), (2, 3));
}
