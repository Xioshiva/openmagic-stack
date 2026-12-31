//! Costs and ways to cast, together with targets, copies, mana abilities and
//! players who leave.

use crate::commander::kill;
use crate::leaving::buried;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn spell(name: &str, fields: Json) -> Json {
    with(
        card(name, json!({"types": ["instant"], "spell": {"effects": gain(1)}})),
        fields,
    )
}
fn counterspell() -> Json {
    instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]))
}
fn echo() -> Json {
    instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": false}}]),
    )
}
fn top_of_stack(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
/// "Sacrifice a creature: add {B}{B}."
fn altar() -> Json {
    card(
        "Altar",
        json!({"types": ["artifact"], "abilities": [{"activated": {
            "cost": [{"sacrifice": {"what": {"type": "creature"}}}],
            "do": {"effects": [{"add_mana": {"mana": ["{B}{B}"]}}]}}}]}),
    )
}

/// Says yes to every question about paying more, and takes the first option of
/// everything else, until the spell is on the stack or taken back.
fn pay_for_everything(t: &mut Table) {
    for _ in 0..20 {
        match t.asked().as_str() {
            "priority" => return,
            "pay_extra" => t.yes(),
            _ => t.submit(t.options()[0].clone()),
        }
    }
    panic!("it never ends");
}

// ---- Choices that cannot be carried out ----

/// Rules 702.172a, 118.3: at least one mode has to be paid for, so without
/// enough mana for any of them the spell cannot be cast.
#[test]
#[ignore = "engine: offered without mana for any mode, and then the card is lost"]
fn spree_without_mana_for_a_mode() {
    let c = spell(
        "Heist",
        json!({"spell": {"choose": 2, "at_least": 1, "modes": [
            {"cost": "{1}", "effects": gain(1)}, {"cost": "{2}", "effects": gain(2)}
        ]}}),
    );
    let mut t = game(vec![c]).hand(A, &["Heist"]).start();
    if t.castable("Heist") {
        t.cast(A, "Heist", &[]);
        assert_eq!(t.asked(), "priority");
        assert!(t.holds(A, "Heist"), "at the latest now it is taken back (rule 734.1)");
    }
}

/// Rules 702.33g, 601.2c, 734.1: with kicker the spell needs a second target.
/// If there is none, it cannot be kicked, but nothing is lost by trying.
#[test]
#[ignore = "engine: the card is lost"]
fn a_kicked_spell_without_enough_targets() {
    let c = spell(
        "Split",
        json!({"kicker": "{0}", "spell": {
            "targets": [{"what": a_creature()},
                        {"what": a_creature(), "another": true,
                         "min": {"if": {"is": "kicked", "then": 1, "else": 0}},
                         "max": {"if": {"is": "kicked", "then": 1, "else": 0}}}],
            "effects": [{"destroy": {"target": 0}}, {"destroy": {"target": 1}}]}}),
    );
    let cards = || vec![c.clone(), creature("Bear", 2, 2), creature("Wolf", 3, 3)];
    let mut t = game(cards()).field(B, &["Bear", "Wolf"]).hand(A, &["Split"]).start();
    t.cast(A, "Split", &[]);
    pay_for_everything(&mut t);
    t.resolve_all();
    assert!(!t.lives("Bear") && !t.lives("Wolf"), "both with kicker");

    let mut t = game(cards()).field(B, &["Bear"]).hand(A, &["Split"]).start();
    t.cast(A, "Split", &[]);
    pay_for_everything(&mut t);
    let on_stack = t.game.stack().len();
    assert_eq!(t.holds(A, "Split"), on_stack == 0, "cast or taken back, but not lost");
    t.resolve_all();
    assert_eq!(t.lives("Bear"), on_stack == 0);
}

/// Rules 702.42a, 700.2a: entwine means choosing every mode, which is not
/// possible if one of them has no target.
#[test]
#[ignore = "engine: the card is lost"]
fn entwine_without_a_target_for_each_mode() {
    let c = spell(
        "Both",
        json!({"optional_costs": [{"name": "entwine", "cost": "{0}"}],
        "spell": {"choose": {"if": {"is": {"paid": "entwine"}, "then": 2, "else": 1}}, "modes": [
            {"effects": gain(5)},
            {"targets": [{"what": {"permanent": {"type": "planeswalker"}}}],
             "effects": [{"destroy": {"target": 0}}]}
        ]}}),
    );
    let mut t = game(vec![c]).hand(A, &["Both"]).start();
    t.cast(A, "Both", &[]);
    pay_for_everything(&mut t);
    let on_stack = t.game.stack().len();
    assert_eq!(t.holds(A, "Both"), on_stack == 0, "cast or taken back, but not lost");
    t.resolve_all();
    assert_eq!(t.life(A), if on_stack == 1 { 25 } else { 20 });
}

/// Rule 118.3: every part of the cost counts, so 5 life is not enough for
/// paying 3 twice. The whole life total can be paid.
#[test]
fn paying_life_twice() {
    let c = spell(
        "Blood",
        json!({"kicker": {"pay_life": 3}, "additional_costs": [{"pay_life": 3}],
               "spell": {"effects": [{"if": {"is": "kicked", "then": gain(10)}}]}}),
    );
    for (life, asked, left) in [(5, false, 2), (6, true, 0)] {
        let mut t = game(vec![c.clone()]).life(A, life).hand(A, &["Blood"]).start();
        t.cast(A, "Blood", &[]);
        assert_eq!(t.asked() == "pay_extra", asked, "with {life} life");
        if asked {
            t.yes();
            // State-based actions come before anybody gets priority (rule 704.3).
            assert!(t.game.decision().is_none(), "at 0 life the game is lost");
        }
        assert_eq!(t.life(A), left);
    }
}

// ---- Paying ----

/// Rules 601.2g, 601.2h: mana comes first, so a creature can give mana and be
/// sacrificed for the same spell.
#[test]
fn a_creature_gives_mana_and_is_sacrificed() {
    let elf = with(
        creature("Elf", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let c = spell(
        "Rite",
        json!({"cost": "{G}", "additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    let mut t = game(vec![elf.clone(), c]).field(A, &["Elf"]).hand(A, &["Rite"]).start();
    assert!(t.castable("Rite"));
    t.cast(A, "Rite", &[]);
    pay_for_everything(&mut t);
    assert_eq!((t.lives("Elf"), t.game.stack().len()), (false, 1));

    // But it cannot be tapped twice.
    let c = spell(
        "Drum",
        json!({"cost": "{G}", "additional_costs": [{"tap_others": {"what": {"type": "creature"}}}]}),
    );
    let t = game(vec![elf, c]).field(A, &["Elf"]).hand(A, &["Drum"]).start();
    assert!(!t.castable("Drum"));
}

/// Rule 605.3a: any mana ability can be used while an effect asks for a payment.
#[test]
#[ignore = "engine: only mana abilities without other costs count"]
fn an_altar_pays_while_something_resolves() {
    let tax = instant(
        "Tax",
        &[json!({"spell": "any"})],
        json!([{"counter_unless_pays": {"what": {"target": 0}, "cost": "{2}"}}]),
    );
    let mut t = game(vec![tax, altar(), creature("Bear", 2, 2), spell("Sip", json!({}))])
        .field(A, &["Altar", "Bear"])
        .hand(A, &["Sip"])
        .hand(B, &["Tax"])
        .start();
    t.cast(A, "Sip", &[]);
    t.cast(B, "Tax", &[top_of_stack(&t)]);
    t.resolve();
    assert_eq!(t.asked(), "pay_to_save", "there is a Bear for two mana");
    t.yes();
    pay_for_everything(&mut t);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Bear")), (21, false));
}

/// Rules 601.2i, 603.3: what triggers from paying the costs waits until the
/// spell is cast. It goes on the stack above the spell and resolves first.
#[test]
fn triggers_from_paying_go_above_the_spell() {
    let c = spell(
        "Rite",
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}],
               "spell": {"effects": [{"lose_life": {"amount": {"life_of": "you"}}}]}}),
    );
    let mut t = game(vec![
        c,
        watcher("Mourner", json!({"dies": {"type": "creature"}})),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Mourner", "Bear"])
    .hand(A, &["Rite"])
    .start();
    t.cast(A, "Rite", &[]);
    pay_for_everything(&mut t);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert_eq!((t.life(A), t.game.stack().len()), (21, 1));
}

/// Rules 601.2c, 601.2h, 608.2b: a creature can be the target and then be
/// sacrificed for the cost. The spell does not resolve.
#[test]
fn sacrificing_the_target() {
    let c = spell(
        "Fling",
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}],
               "spell": {"targets": [{"what": a_creature()}],
                         "effects": [{"destroy": {"target": 0}}, {"gain_life": {"amount": 5}}]}}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Fling"])
        .start();
    t.cast(A, "Fling", &[t.target("Bear")]);
    pay_for_everything(&mut t);
    assert!(!t.lives("Bear"));
    t.resolve_all();
    assert_eq!((t.life(A), t.in_graveyard(A, "Fling")), (20, true));
}

/// Rule 400.7j: an effect can find the card that was sacrificed for its cost in
/// the graveyard.
#[test]
#[ignore = "engine: \"paid\" does not find the card in the graveyard"]
fn returning_what_was_sacrificed() {
    let c = spell(
        "Rescue",
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}],
               "spell": {"effects": [{"put_onto_battlefield": {"what": "paid"}}]}}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Rescue"])
        .start();
    t.cast(A, "Rescue", &[]);
    pay_for_everything(&mut t);
    assert!(t.in_graveyard(A, "Bear"));
    t.resolve_all();
    assert!(t.lives("Bear"));
}

// ---- Other ways to cast ----

/// Rules 702.34a, 702.27a: a spell cast with flashback is exiled instead of
/// going anywhere else, whether it returns to the hand by buyback or by an effect.
#[test]
fn flashback_beats_every_other_way_home() {
    let c = spell(
        "Loop",
        json!({"flashback": "{0}", "optional_costs": [{"name": "buyback", "cost": "{0}"}]}),
    );
    let remand = instant(
        "Remand",
        &[json!({"spell": "any"})],
        json!([{"counter_into": {"what": {"target": 0}, "zone": "hand"}}]),
    );
    let bounce = instant(
        "Unsay",
        &[json!({"spell": "any"})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    for reply in ["", "Remand", "Unsay"] {
        let mut t = game(vec![c.clone(), remand.clone(), bounce.clone()])
            .hand(A, &["Loop"])
            .hand(B, &["Remand", "Unsay", "Remand", "Unsay"])
            .start();
        for (by, exiled) in [("", false), ("flashback", true)] {
            t.cast_by(A, "Loop", by);
            t.yes();
            let spell = top_of_stack(&t);
            if !reply.is_empty() {
                t.cast(B, reply, &[spell]);
            }
            t.resolve_all();
            assert_eq!((t.holds(A, "Loop"), t.in_exile("Loop")), (!exiled, exiled), "{reply}");
            if !exiled {
                // Once more without buyback, to get it into the graveyard.
                t.cast_by(A, "Loop", by);
                t.no();
                t.resolve_all();
            }
        }
    }
}

/// Rule 702.27a: buyback does nothing for a spell that is countered.
#[test]
fn buyback_of_a_countered_spell() {
    let c = spell("Loop", json!({"optional_costs": [{"name": "buyback", "cost": "{0}"}]}));
    let mut t = game(vec![c, counterspell()])
        .hand(A, &["Loop"])
        .hand(B, &["No"])
        .start();
    t.cast(A, "Loop", &[]);
    t.yes();
    let spell = top_of_stack(&t);
    t.cast_and_resolve(B, "No", &[spell]);
    assert!(t.in_graveyard(A, "Loop"));
}

/// Rules 118.9c, 118.9d, 107.3b: taxes and extra costs also count for another
/// way to cast. The mana value stays, with X as 0 if it was not paid for.
#[test]
fn another_cost_changes_nothing_else() {
    let c = spell(
        "Meteor",
        json!({"cost": "{X}{4}", "ways": [{"name": "omen", "cost": {"pay_life": 1}}],
               "additional_costs": [{"pay_life": 2}],
               "spell": {"effects": [{"gain_life": {"amount": "x"}}]}}),
    );
    let tax = card(
        "Tax",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "by": 1, "who": "any"}}]}),
    );
    let big = watcher("Big", json!({"casts_spell": {"what": {"mana_value_at_least": 4}}}));
    let mut t = game(vec![c, tax, big, mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock", "Tax", "Big"])
        .hand(A, &["Meteor"])
        .start();
    assert_eq!(t.ways("Meteor"), [("Meteor".to_string(), "omen".to_string())]);
    t.cast_by(A, "Meteor", "omen");
    assert_eq!(t.asked(), "priority", "there is no X to choose");
    assert_eq!(t.life(A), 17);
    assert_eq!(t.game.player(A).mana.total(), 2, "the tax was paid");
    t.resolve_all();
    assert_eq!(t.life(A), 18, "one for the mana value of 4");
}

/// Rules 107.3a, 202.3e: with X in the other cost, X is chosen. It counts for
/// the text, but not for the mana value, which only looks at the mana cost.
#[test]
fn x_only_in_another_cost() {
    let c = spell(
        "Bloom",
        json!({"cost": "{4}", "ways": [{"name": "flood", "cost": "{X}"}],
               "spell": {"effects": [{"gain_life": {"amount": "x"}}]}}),
    );
    let mut t = game(vec![
        c,
        watcher("Big", json!({"casts_spell": {"what": {"mana_value_at_least": 5}}})),
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Rock", "Big"])
    .hand(A, &["Bloom"])
    .start();
    t.cast_by(A, "Bloom", "flood");
    assert_eq!(t.asked(), "choose_x");
    assert_eq!(t.options().len(), 4);
    t.submit(Choice::Number(3));
    pay_for_everything(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// Rules 702.138b, 707.10, 607.2i: a copied spell escaped and was kicked like the
/// first one, also as a permanent. Something that only becomes a copy did not.
#[test]
fn what_a_copy_knows_about_the_casting() {
    let phoenix = with(
        creature("Phoenix", 2, 2),
        json!({"kicker": "{0}",
               "ways": [{"name": "escape", "from": "graveyard", "cost": "{0}"}],
               "abilities": [
                   {"enters_with": {"counters": [["+1/+1", 1]], "if": {"cast_as": "escape"}}},
                   {"enters_with": {"counters": [["+1/+1", 2]], "if": "kicked"}}]}),
    );
    let mirror = with(
        creature("Mirror", 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let mut t = game(vec![phoenix, mirror, echo(), kill()])
        .field(A, &["Phoenix"])
        .hand(A, &["Kill", "Echo", "Mirror"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Phoenix")]);
    t.cast_by(A, "Phoenix", "escape");
    t.yes();
    t.cast(A, "Echo", &[top_of_stack(&t)]);
    t.resolve_all();
    let birds = t.all_on_field("Phoenix");
    let power = |t: &Table, id: ObjectId| t.game.characteristics(id).unwrap().power.unwrap();
    assert_eq!(birds.iter().map(|b| power(&t, *b)).collect::<Vec<_>>(), [5, 5]);
    t.cast(A, "Mirror", &[]);
    t.resolve();
    t.submit(Choice::Object(birds[0]));
    let copy = *t.all_on_field("Phoenix").iter().find(|b| !birds.contains(b)).unwrap();
    assert_eq!(power(&t, copy), 2);
}

/// Rule 400.7: after it left and returned, a permanent does not remember how it
/// was cast. An evoked creature that is exiled and returned stays.
#[test]
fn an_evoked_creature_that_blinks() {
    let whale = with(
        creature("Whale", 5, 5),
        json!({"cost": "{6}", "ways": [{"name": "evoke", "cost": "{0}"}], "abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": {"cast_as": "evoke"},
                           "do": {"effects": [{"sacrifice_objects": "this"}]}}}
        ]}),
    );
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![whale, blink]).hand(A, &["Whale", "Blink"]).start();
    t.cast_by(A, "Whale", "evoke");
    t.resolve();
    assert_eq!(t.game.stack().len(), 1, "the sacrifice waits");
    t.cast(A, "Blink", &[t.target("Whale")]);
    t.resolve_all();
    assert!(t.lives("Whale"));
}

/// Rules 601.3, 903.8: a card that may be cast from the graveyard is cast from
/// there, and "cast from your hand" is not true for it.
#[test]
fn where_a_spell_was_cast_from() {
    let c = with(
        creature("Titan", 4, 4),
        json!({"abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": {"cast_from": "hand"}, "do": {"effects": gain(1)}}},
            {"triggered": {"when": {"enters": "this"}, "if": {"cast_from": "graveyard"}, "do": {"effects": gain(10)}}},
            {"triggered": {"when": {"enters": "this"}, "if": {"not": "was_cast"}, "do": {"effects": gain(100)}}}
        ]}),
    );
    let tomb = card(
        "Tomb",
        json!({"types": ["enchantment"], "abilities": [{"play_from": {"zone": "graveyard", "what": {"type": "creature"}}}]}),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![c, tomb, raise, kill()])
        .field(A, &["Tomb"])
        .hand(A, &["Titan", "Kill", "Kill", "Raise"])
        .start();
    t.cast_and_resolve(A, "Titan", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Kill", &[t.target("Titan")]);
    t.cast_by(A, "Titan", "");
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    t.cast_and_resolve(A, "Kill", &[t.target("Titan")]);
    t.cast_and_resolve(A, "Raise", &[buried(&t, A, "Titan")]);
    assert_eq!(t.life(A), 131);
}

// ---- Paying while something resolves ----

/// Rules 101.4, 800.4a: everybody is asked in turn order, and the next player is
/// still asked after one leaves instead of answering.
#[test]
fn a_player_leaves_instead_of_paying() {
    let demand = instant(
        "Demand",
        &[],
        json!([{"pay": {"who": "each_opponent", "cost": {"pay_life": 3},
                       "else": [{"gain_life": {"amount": 1}}]}}, {"gain_life": {"amount": 10}}]),
    );
    let mut t = game(vec![demand]).players(4).hand(A, &["Demand"]).start();
    t.cast(A, "Demand", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", B));
    t.yes();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", C));
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", D));
    t.no();
    assert_eq!((t.life(A), t.life(B), t.life(D)), (31, 17, 20));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("priority", A));
}

/// Rules 118.12a, 118.3: "sacrifice this unless you pay" when it is not there
/// any more, or belongs to somebody else by now.
#[test]
fn unless_you_pay_for_something_that_is_gone() {
    let beast = with(
        creature("Beast", 6, 6),
        json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": {"effects": [
            {"pay": {"cost": {"pay_life": 2}, "else": [{"sacrifice_objects": "this"}]}}]}}}]}),
    );
    let take = instant(
        "Take",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![beast, take]).hand(A, &["Beast"]).hand(B, &["Take"]).start();
    t.cast(A, "Beast", &[]);
    t.resolve();
    t.cast(B, "Take", &[t.target("Beast")]);
    t.resolve();
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", A));
    t.no();
    assert!(t.lives("Beast"), "A cannot sacrifice what B controls (rule 701.21a)");
    assert_eq!(t.now("Beast").controller, B);
}
