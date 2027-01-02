//! Costs other than mana, optional costs, and paying while something resolves.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn sorcery(name: &str, fields: Json) -> Json {
    with(
        card(name, json!({"types": ["sorcery"], "spell": {"effects": gain(1)}})),
        fields,
    )
}
fn relic(name: &str, cost: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": cost, "do": {"effects": effects}}}]}),
    )
}

// ---- Optional costs ----

/// Rule 702.33: several kickers, each asked for and remembered by its name.
#[test]
fn several_optional_costs() {
    let c = sorcery(
        "Twin",
        json!({"optional_costs": [{"name": "red", "cost": "{1}"}, {"name": "blue", "cost": "{1}"}],
        "spell": {"effects": [
            {"if": {"is": {"paid": "red"}, "then": gain(10)}},
            {"if": {"is": {"paid": "blue"}, "then": gain(100)}}
        ]}}),
    );
    let mut t = game(vec![c, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Twin"])
        .start();
    t.cast(A, "Twin", &[]);
    assert_eq!(t.asked(), "pay_extra");
    t.no();
    t.yes();
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 120);
}

/// Rule 702.33d: multikicker is paid any number of times.
#[test]
fn a_repeated_optional_cost() {
    let c = sorcery(
        "Many",
        json!({"optional_costs": [{"name": "multikicker", "cost": "{1}", "repeat": true}],
               "spell": {"effects": [{"gain_life": {"amount": {"times_paid": "multikicker"}}}]}}),
    );
    let mut t = game(vec![c, mana_rock("Rock", "{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Many"])
        .start();
    t.cast(A, "Many", &[]);
    t.yes();
    t.yes();
    // Two mana, so there is no third question.
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

/// Rule 702.27: with buyback the card returns to its owner's hand as it resolves.
#[test]
fn buyback() {
    let c = sorcery(
        "Loop",
        json!({"optional_costs": [{"name": "buyback", "cost": {"pay_life": 3}}]}),
    );
    let mut t = game(vec![c]).hand(A, &["Loop"]).start();
    t.cast(A, "Loop", &[]);
    t.yes();
    t.resolve_all();
    assert_eq!(t.life(A), 18);
    assert!(t.holds(A, "Loop"));
    t.cast(A, "Loop", &[]);
    t.no();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Loop"));
}

/// Rule 702.120: escalate is paid for each mode after the first, also when the
/// spell itself is free.
#[test]
fn escalate() {
    let charm = sorcery(
        "Charm",
        json!({"spell": {"choose": 3, "at_least": 1, "escalate": "{1}", "modes": [
            {"effects": gain(1)}, {"effects": gain(10)}, {"effects": gain(100)}
        ]}}),
    );
    let mut t = game(vec![charm, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Charm", "Charm"])
        .start();
    t.cast(A, "Charm", &[]);
    t.submit(Choice::Mode(2));
    t.submit(Choice::Mode(0));
    // There is no mana for the third mode.
    assert!(matches!(t.kind(), DecisionKind::PayMana { cost, .. } if cost == "{1}"));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 121);
    t.cast(A, "Charm", &[]);
    t.submit(Choice::Mode(1));
    t.resolve_all();
    assert_eq!(t.life(A), 131);
}

/// Rule 702.42: entwine is an optional cost for choosing all modes. Rule
/// 700.2h: with spree every mode has a cost of its own.
#[test]
fn modes_and_their_costs() {
    let entwine = sorcery(
        "Both",
        json!({"optional_costs": [{"name": "entwine", "cost": "{1}"}],
               "spell": {"choose": {"if": {"is": {"paid": "entwine"}, "then": 2, "else": 1}},
                         "modes": [{"effects": gain(10)}, {"effects": gain(100)}]}}),
    );
    let spree = sorcery(
        "Heist",
        json!({"spell": {"choose": 3, "at_least": 1, "modes": [
            {"cost": "{1}", "effects": gain(1)}, {"cost": "{2}", "effects": gain(2)}, {"cost": "{5}", "effects": gain(5)}
        ]}}),
    );
    let mut t = game(vec![
        entwine,
        spree,
        mana_rock("Rock", "{C}"),
        mana_rock("Boulder", "{C}{C}{C}"),
    ])
    .field(A, &["Rock", "Boulder"])
    .hand(A, &["Both", "Heist"])
    .start();
    t.cast(A, "Heist", &[]);
    assert_eq!(
        t.options().len(),
        2,
        "the third mode is too expensive: {:?}",
        t.options()
    );
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(1));
    assert!(
        matches!(t.kind(), DecisionKind::PayMana { cost, .. } if cost == "{3}"),
        "{:?}",
        t.kind()
    );
    let boulder = t.on_field("Boulder");
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == boulder);
    let tap = t.options().iter().find(tap).unwrap().clone();
    t.submit(tap);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.cast(A, "Both", &[]);
    t.yes();
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 133);
}

// ---- Costs of spells and abilities ----

/// Rule 601.2b, 601.2h: the player chooses what to give up, and cannot use the
/// same card twice.
#[test]
fn giving_up_cards_as_a_cost() {
    let c = sorcery(
        "Pact",
        json!({"additional_costs": [
            {"discard": {"what": {"type": "creature"}}},
            {"exile": {"from": "hand"}},
            {"return": {"what": {"type": "land"}}}
        ]}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2), creature("Ogre", 3, 3)])
        .field(A, &["Pebble"])
        .hand(A, &["Pact", "Bear"])
        .start();
    assert!(!t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Cast(id) if t.game.name(*id) == "Pact")));
    let mut t2 = game(vec![
        sorcery("Pact", json!({"additional_costs": [
            {"discard": {"what": {"type": "creature"}}}, {"exile": {"from": "hand"}}, {"return": {"what": {"type": "land"}}}
        ]})),
        creature("Bear", 2, 2),
        creature("Ogre", 3, 3),
    ])
    .field(A, &["Pebble"])
    .hand(A, &["Pact", "Bear", "Ogre"])
    .start();
    t2.cast(A, "Pact", &[]);
    assert_eq!(t2.asked(), "discard");
    let bear = t2
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Object(o) if t2.game.name(*o) == "Bear"));
    let bear = bear.unwrap().clone();
    t2.submit(bear);
    t2.whatever();
    t2.resolve_all();
    assert_eq!(t2.life(A), 21);
    assert!(t2.in_graveyard(A, "Bear"));
    assert_eq!(t2.game.view(A).exile[0].now.name, "Ogre");
    assert!(t2.holds(A, "Pebble"));
    t.pass();
}

/// Rule 601.2b: "discard a card or pay 3 life" is chosen while casting.
#[test]
fn one_cost_or_another() {
    let c = sorcery(
        "Bargain",
        json!({"additional_costs": [{"one_of": [{"discard": {}}, {"pay_life": 3}]}]}),
    );
    let mut t = game(vec![c]).hand(A, &["Bargain", "Bargain"]).start();
    t.cast(A, "Bargain", &[]);
    assert_eq!(t.asked(), "choose_cost");
    t.submit(Choice::Mode(1));
    t.resolve_all();
    assert_eq!(t.life(A), 18);
    // The last card in hand cannot be discarded for itself.
    t.cast(A, "Bargain", &[]);
    assert_eq!(t.asked(), "priority", "{:?}", t.options());
    t.resolve_all();
    assert_eq!(t.life(A), 16);
}

/// Rules 107.3a, 118.3: X in a cost that is not mana.
#[test]
fn x_in_other_costs() {
    let relic = relic(
        "Altar",
        json!([{"sacrifice": {"what": {"type": "creature"}, "count": "x"}}]),
        json!([{"gain_life": {"amount": "x"}}]),
    );
    let mut t = game(vec![relic, creature("Bear", 2, 2)])
        .field(A, &["Altar", "Bear", "Bear", "Bear"])
        .start();
    t.activate(A, "Altar", &[]);
    assert_eq!(t.asked(), "choose_x");
    assert_eq!(t.options().len(), 4);
    t.submit(Choice::Number(2));
    while t.asked() == "sacrifice" {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    assert_eq!(t.all_on_field("Bear").len(), 1);
}

/// Rule 107.3a: the X that was announced for an ability is also what somebody else
/// has to pay as it resolves, whatever part of the cost it was in.
#[test]
fn x_of_an_ability_for_somebody_else() {
    let tax = json!([{"counter_unless_pays": {"what": {"target": 0}, "cost": "{X}"}}]);
    let cost = json!([{"sacrifice": {"what": {"type": "creature"}, "count": "x"}}]);
    let altar = card(
        "Altar",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": cost, "do": {"effects": tax, "targets": [{"what": {"spell": "any"}}]}}},
        ]}),
    );
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    for (rocks, saved) in [(2, true), (1, false)] {
        let cards = vec![
            altar.clone(),
            creature("Bear", 2, 2),
            bolt.clone(),
            mana_rock("Rock", "{C}"),
        ];
        let mut t = game(cards)
            .field(A, &["Altar", "Bear", "Bear", "Bear"])
            .field(B, &vec!["Rock"; rocks])
            .hand(B, &["Bolt"])
            .start();
        t.cast(B, "Bolt", &[Target::Player(A)]);
        t.give_priority(A);
        t.activate(A, "Altar", &[]);
        t.submit(Choice::Number(2));
        while t.asked() != "priority" {
            t.submit(t.options()[0].clone());
        }
        t.resolve();
        if saved {
            let question = t.game.question(t.game.decision().unwrap());
            assert_eq!(question, "Pay {2} so Bolt is not countered?");
            t.yes();
            t.submit(Choice::AutoPay);
        }
        t.resolve_all();
        assert_eq!(t.life(A), if saved { 17 } else { 20 });
    }
}

/// Rule 602.5a: tapping other creatures as a cost ignores summoning sickness,
/// the untap symbol does not.
#[test]
fn tapping_others_as_a_cost() {
    let drum = relic(
        "Drum",
        json!([{"tap_others": {"what": {"all": [{"type": "creature"}, {"controller": "you"}]}, "count": 2}}]),
        gain(3),
    );
    let mut t = game(vec![drum, creature("Bear", 2, 2)])
        .field(A, &["Drum", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Bear"])
        .start();
    assert!(t.activations("Drum").is_empty());
    let card = t.game.player(A).hand[0];
    t.submit(Choice::Cast(card));
    t.resolve_all();
    t.activate(A, "Drum", &[]);
    assert_eq!(t.asked(), "pay_with");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    assert!(t.activations("Drum").is_empty());
}

/// Rules 608.2h, 118.12: an effect can use what was paid.
#[test]
fn looking_back_at_what_was_paid() {
    let altar = relic(
        "Altar",
        json!([{"sacrifice": {"what": {"type": "creature"}}}]),
        json!([{"gain_life": {"amount": {"power_of": "paid"}}}]),
    );
    let mut t = game(vec![altar, creature("Ogre", 5, 3)])
        .field(A, &["Altar", "Ogre"])
        .start();
    t.activate(A, "Altar", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 25);
}

/// Rule 601.2f: a card can make itself cheaper.
#[test]
fn a_spell_that_costs_less() {
    let c = sorcery(
        "Rally",
        json!({"cost": "{3}", "abilities": [
            {"change_cost": {"spells": "this", "by": {"times": [-1, {"count": {"type": "creature"}}]}}}
        ]}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Rally"])
        .start();
    let option = t.game.view(A).casting[0].clone();
    assert!(option.mana.is_free());
    t.cast_and_resolve(A, "Rally", &[]);
    assert_eq!(t.life(A), 21);
}

// ---- Paying while something resolves ----

/// Rules 118.12a, 608.2f: "you may pay {1}. If you do, ..."
#[test]
fn may_pay_while_resolving() {
    let c = sorcery(
        "Offer",
        json!({"spell": {"effects": [{"pay": {"cost": "{1}", "then": gain(5), "else": gain(1)}}, {"draw": {}}]}}),
    );
    let mut t = game(vec![c, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Offer", "Offer"])
        .start();
    let hand = |t: &Table| t.game.player(A).hand.len();
    t.cast(A, "Offer", &[]);
    t.resolve();
    assert_eq!(t.asked(), "may_pay");
    t.yes();
    assert_eq!(t.asked(), "pay_mana");
    let before = hand(&t);
    t.submit(Choice::AutoPay);
    assert_eq!((t.life(A), hand(&t)), (25, before + 1));
    // Without mana there is nothing to ask.
    t.cast_and_resolve(A, "Offer", &[]);
    assert_eq!(t.life(A), 26);
}

/// Rule 118.12b: everybody decides, and "that player" is who was asked.
#[test]
fn others_pay_or_suffer() {
    let c = sorcery(
        "Tithe",
        json!({"spell": {"effects": [{"pay": {
            "who": "each_opponent", "cost": {"discard": {}},
            "else": [{"lose_life": {"who": "that_player", "amount": 4}}]
        }}]}}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2)])
        .players(3)
        .hand(A, &["Tithe"])
        .hand(B, &["Bear", "Bear"])
        .hand(C, &["Bear"])
        .start();
    t.cast(A, "Tithe", &[]);
    t.resolve();
    assert_eq!((t.asked(), t.player_to_act()), ("may_pay".into(), B));
    t.yes();
    assert_eq!(t.asked(), "discard");
    t.submit(t.options()[0].clone());
    assert_eq!((t.asked(), t.player_to_act()), ("may_pay".into(), C));
    t.no();
    assert_eq!((t.life(B), t.life(C)), (20, 16));
    assert!(t.in_graveyard(B, "Bear"));
}

/// Rule 118.12: a countering effect with a cost that is not mana, and ward the
/// same way (rule 702.21).
#[test]
fn paying_other_costs_to_save_a_spell() {
    let shy = with(creature("Shy", 2, 2), json!({"keywords": [{"ward": {"pay_life": 2}}]}));
    let ping = instant(
        "Ping",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let mut t = game(vec![shy, ping])
        .field(B, &["Shy"])
        .hand(A, &["Ping", "Ping"])
        .start();
    let shy = t.target("Shy");
    t.cast(A, "Ping", &[shy]);
    t.resolve();
    assert_eq!(t.asked(), "pay_to_save");
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(A), t.object("Shy").damage), (18, 1));
    t.cast(A, "Ping", &[shy]);
    t.resolve();
    t.no();
    t.resolve_all();
    assert_eq!((t.life(A), t.object("Shy").damage), (18, 1));
}

/// Rule 702.24: cumulative upkeep pays the whole cost once per counter.
#[test]
fn paying_several_times() {
    let c = card(
        "Glacier",
        json!({"types": ["enchantment"], "abilities": [
            {"triggered": {"when": {"step_begins": {"step": "upkeep", "whose": "you"}}, "do": {"effects": [
                {"put_counters": {"on": "this", "kind": "age"}},
                {"pay": {"cost": {"pay_life": 1}, "times": {"counters_on": {"on": "this", "kind": "age"}},
                         "else": [{"sacrifice_objects": "this"}]}}
            ]}}}
        ]}),
    );
    let mut t = game(vec![c]).field(A, &["Glacier"]).start();
    let pay = |t: &mut Table| {
        t.until(|t| t.asked() == "may_pay");
    };
    pay(&mut t);
    t.yes();
    assert_eq!(t.life(A), 19);
    pay(&mut t);
    t.yes();
    assert_eq!(t.life(A), 17);
    pay(&mut t);
    t.no();
    assert!(!t.lives("Glacier"));
}
