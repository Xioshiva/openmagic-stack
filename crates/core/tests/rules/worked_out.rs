//! When a number is worked out and from where, effects on what has left, and
//! choices that are impossible (rules 601.3a, 608.2d, 608.2h, 611.2d, 614.12).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn sorcery(name: &str, effects: Json) -> Json {
    card(name, json!({"types": ["sorcery"], "spell": {"effects": effects}}))
}
fn counters(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("+1/+1").copied().unwrap_or(0)
}
fn bolt() -> Json {
    instant("Bolt", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}

// ---- Entering with counters ----

/// Rules 608.2h, 611.2d: X in "that creature enters with X additional counters" is
/// worked out when the ability resolves, from its own source.
#[test]
#[ignore = "engine: it counts later, and the counters of the creature instead of its own"]
fn enters_with_as_many_as_the_source_had() {
    let kettle = card(
        "Kettle",
        json!({"types": ["artifact"], "abilities": [
            {"enters_with": {"counters": [["brew", 3]]}},
            trigger(json!({"casts_spell": {"what": {"type": "creature"}}}), json!([
                {"modify": {"what": "that", "until": "forever", "gives": [
                    {"enters_with": {"counters": [["+1/+1", {"counters_on": {"on": "this", "kind": "brew"}}]]}}]}}])),
        ]}),
    );
    let smash = instant(
        "Smash",
        &[json!({"permanent": {"type": "artifact"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    for smashed in [false, true] {
        let mut t = game(vec![kettle.clone(), smash.clone(), creature("Bear", 2, 2)])
            .hand(A, &["Kettle", "Bear", "Smash"])
            .start();
        t.cast_and_resolve(A, "Kettle", &[]);
        t.cast(A, "Bear", &[]);
        t.resolve();
        if smashed {
            let kettle = t.target("Kettle");
            t.cast(A, "Smash", &[kettle]);
            t.resolve();
        }
        t.resolve_all();
        assert_eq!(t.pt("Bear"), (5, 5), "{smashed}");
    }
}

/// Rule 614.12: how it enters is worked out before it leaves the zone it comes from.
/// "If you return it from your graveyard directly to the battlefield, its first
/// ability counts itself."
#[test]
#[ignore = "engine: it is gone from the graveyard or exile when that is counted"]
fn it_counts_itself_where_it_comes_from() {
    let crowd = |zone: &str| {
        let there = json!({"cards_in": {"zone": zone, "who": "you", "filter": {"type": "creature"}}});
        with(
            creature("Crowd", 0, 0),
            json!({"abilities": [{"enters_with": {"counters": [["+1/+1", {"count_sel": there}]]}}]}),
        )
    };
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let mut s = game(vec![crowd("graveyard"), raise, creature("Bear", 2, 2)]).hand(A, &["Raise"]);
    s.seat(A).graveyard = vec!["Crowd".into(), "Bear".into()];
    let mut t = s.start();
    let id = t.game.player(A).graveyard[0];
    t.cast_and_resolve(A, "Raise", &[Target::Object(id)]);
    assert_eq!(counters(&t, "Crowd"), 2);

    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let anchored = with(crowd("exile"), json!({"toughness": 1}));
    let mut t = game(vec![anchored, blink])
        .field(A, &["Crowd"])
        .hand(A, &["Blink"])
        .start();
    let it = t.target("Crowd");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert_eq!(counters(&t, "Crowd"), 1);
}

/// From the hand or the stack it doesn't.
#[test]
fn it_does_not_count_itself_as_a_spell() {
    let there = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
    let crowd = with(
        creature("Crowd", 0, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", {"count_sel": there}]]}}]}),
    );
    let mut s = game(vec![crowd, creature("Bear", 2, 2)]).hand(A, &["Crowd"]);
    s.seat(A).graveyard = vec!["Bear".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Crowd", &[]);
    assert_eq!(counters(&t, "Crowd"), 1);
}

// ---- Convoke ----

/// Casts it and taps this creature for it.
fn convoke(t: &mut Table, name: &str, helper: &str) {
    t.give_priority(A);
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    let id = t.on_field(helper);
    let helps = |c: &&Choice| matches!(c, Choice::Help { object, .. } if *object == id);
    let c = t.options().iter().find(helps).cloned();
    t.submit(c.expect("it can help"));
    if t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}

/// Rule 702.51c: the creatures that were tapped for a spell convoked it, and those
/// that have left by then still did.
#[test]
#[ignore = "engine: it forgets who convoked once the cost is paid"]
fn creatures_that_convoked() {
    let host = costs(
        with(
            keywords(creature("Host", 2, 2), &["convoke"]),
            json!({"abilities": [
                {"enters_with": {"counters": [["+1/+1", {"count_sel": "convoked"}]]}},
                trigger(json!({"enters": "this"}), json!([{"put_counters": {"on": "convoked", "kind": "+1/+1"}}])),
            ]}),
        ),
        "{2}",
    );
    for shot in [false, true] {
        let mut t = game(vec![
            host.clone(),
            bolt(),
            mana_rock("Rock", "{C}"),
            creature("Bear", 2, 2),
            creature("Wolf", 2, 2),
        ])
        .field(A, &["Rock", "Bear", "Wolf"])
        .hand(A, &["Host", "Bolt"])
        .start();
        convoke(&mut t, "Host", "Bear");
        if shot {
            let bear = t.target("Bear");
            t.cast(A, "Bolt", &[bear]);
            t.resolve();
        }
        t.resolve_all();
        assert_eq!((counters(&t, "Host"), counters(&t, "Wolf")), (1, 0), "{shot}");
        if !shot {
            assert_eq!(counters(&t, "Bear"), 1);
        }
    }
}

// ---- What has left ----

/// Rule 701.50b: a permanent that has left connives all the same, and who controlled
/// it last draws and discards.
#[test]
fn a_creature_that_left_connives() {
    let agent = with(
        creature("Agent", 1, 1),
        json!({"abilities": [trigger(json!({"enters": "this"}), json!([{"action": {"connive": {}}}]))]}),
    );
    let mut t = game(vec![agent, bolt(), creature("Bear", 2, 2)])
        .hand(A, &["Agent", "Bear"])
        .hand(B, &["Bolt"])
        .start();
    t.cast(A, "Agent", &[]);
    t.resolve();
    let agent = t.target("Agent");
    t.cast(B, "Bolt", &[agent]);
    t.resolve();
    let cards = t.game.player(A).library.len();
    t.resolve();
    t.whatever();
    assert_eq!(t.game.player(A).library.len(), cards - 1);
    assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (1, 2));
}

// ---- Impossible choices ----

/// Rules 608.2d, 701.17b: nobody can choose to mill more cards than their library has.
#[test]
#[ignore = "engine: it lets them, and \"if you do\" is true then"]
fn nobody_may_mill_more_than_there_is() {
    let effects = json!([{"may": {"do": [{"mill": {"count": 3}}, {"gain_life": {"amount": 5}}]}}]);
    for (cards, can) in [(3, true), (2, false)] {
        let mut t = game(vec![sorcery("Dig", effects.clone())])
            .library_size(A, cards)
            .hand(A, &["Dig"])
            .start();
        t.cast(A, "Dig", &[]);
        t.resolve();
        assert_eq!(t.options().contains(&Choice::Yes), can, "{cards} cards");
    }
}

/// Rules 608.2d, 701.26a: only an untapped permanent can be tapped, so "its controller
/// may tap it. If they don't, ..." leaves no choice for a tapped one.
#[test]
#[ignore = "engine: it lets them, and nothing happens"]
fn nobody_may_tap_a_tapped_permanent() {
    let effects = json!([{"may": {"do": [{"tap": {"target": 0}}], "otherwise": [{"lose_life": {"amount": 2}}]}}]);
    let ask = instant("Ask", &[a_creature()], effects);
    let nap = instant("Nap", &[a_creature()], json!([{"tap": {"target": 0}}]));
    let mut t = game(vec![ask, nap, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Ask", "Nap"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Nap", &[bear]);
    t.cast(A, "Ask", &[bear]);
    t.resolve();
    assert!(!t.options().contains(&Choice::Yes));
    t.whatever();
    assert_eq!(t.life(A), 18);
}

/// Rule 601.3a: a spell with an X that would be forbidden for some numbers can be cast
/// with the others, and only with those (601.2e).
#[test]
#[ignore = "engine: it can be cast with every number"]
fn forbidden_for_some_numbers() {
    let law = card(
        "Law",
        json!({"types": ["enchantment"], "abilities": [
            {"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"not": {"odd": "mana_value"}}}}]}}]}),
    );
    let blast = card(
        "Blast",
        json!({"types": ["sorcery"], "cost": "{X}{C}",
            "spell": {"effects": [{"gain_life": {"amount": "x"}}]}}),
    );
    let mut t = game(vec![law, blast, mana_rock("Rock", "{C}")])
        .field(A, &["Law", "Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Blast"])
        .start();
    let id = t.in_hand(A, "Blast");
    t.submit(Choice::Cast(id));
    assert_eq!(*t.options(), [Choice::Number(0), Choice::Number(2)]);
}
