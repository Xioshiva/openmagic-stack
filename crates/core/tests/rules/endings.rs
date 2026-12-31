//! Effects that end the turn or the combat phase, effects that a player can pay
//! to end, detain and provoke.

use super::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}

fn on(name: &str, when: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [trigger(when, effects)]}),
    )
}

/// "End the turn."
fn halt() -> Json {
    instant("Halt", &[], json!([{"end": "turn"}]))
}

fn bolt() -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    )
}

/// Gains 100 life at the beginning of each end step.
fn bell() -> Json {
    on(
        "Bell",
        json!({"step_begins": {"step": "end", "whose": "any"}}),
        json!([gain(100)]),
    )
}

fn names(t: &Table, ids: &[ObjectId]) -> Vec<String> {
    let mut all: Vec<String> = ids.iter().map(|id| t.game.name(*id)).collect();
    all.sort();
    all
}

/// Rules 725.1b, 725.1d, 725.1e: everything on the stack is exiled, with the spell itself, and
/// the game goes on with the cleanup step.
#[test]
fn the_turn_ends() {
    let mut t = game(vec![halt(), bolt(), bell(), creature("Bear", 2, 4)])
        .field(A, &["Bell", "Bear"])
        .hand(
            A,
            &[
                "Bolt", "Bolt", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble",
            ],
        )
        .hand(B, &["Halt"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Bolt", &[bear]);
    assert_eq!(t.object("Bear").damage, 3);
    t.cast(A, "Bolt", &[Target::Player(B)]);
    t.cast(B, "Halt", &[]);
    t.resolve();
    assert_eq!((t.game.step(), t.asked().as_str()), (Step::Cleanup, "discard"));
    assert!(t.game.stack().is_empty());
    assert_eq!(names(&t, t.game.exile()), ["Bolt", "Halt"]);
    t.until(|t| t.has_priority());
    assert_eq!((t.game.turn(), t.game.active_player()), (2, B));
    assert_eq!((t.life(A), t.life(B), t.object("Bear").damage), (20, 20, 0));
    assert_eq!(t.game.player(A).hand.len(), 7);
}

/// The rest of the spell still happens, and "your next end step" is one of a later turn.
#[test]
fn it_goes_on_to_its_end() {
    let glory = instant(
        "Glory",
        &[],
        json!([{"end": "turn"}, gain(3), {"later": {"when": {"step_begins": {"step": "end"}}, "do": [gain(10)]}}]),
    );
    let mut t = game(vec![glory]).hand(A, &["Glory"]).start();
    t.cast_and_resolve(A, "Glory", &[]);
    assert_eq!((t.life(A), t.game.turn()), (23, 2));
    t.go_to_turn(3, Step::PostcombatMain);
    assert_eq!(t.life(A), 23);
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.life(A), 33);
}

/// Rules 725.1a, 725.1f: what triggered before is gone. What triggers while the turn ends goes
/// on the stack in the cleanup step, and then there is another one.
#[test]
fn triggers_before_and_after() {
    let halt = instant("Halt", &[], json!([gain(1), {"end": "turn"}]));
    let joy = on(
        "Joy",
        json!({"gains_life": "you"}),
        json!([{"damage": {"to": "each_opponent", "amount": 5}}]),
    );
    let void = on(
        "Void",
        json!({"moves": {"what": "any", "to": "exile"}}),
        json!([{"draw": {}}]),
    );
    let mut t = game(vec![halt, joy, void])
        .field(A, &["Joy", "Void"])
        .hand(A, &["Halt"])
        .start();
    let cards = t.game.player(A).hand.len();
    t.cast(A, "Halt", &[]);
    t.resolve();
    assert_eq!((t.game.step(), t.game.stack().len()), (Step::Cleanup, 1));
    assert!(t.has_priority());
    t.resolve_all();
    assert_eq!((t.game.step(), t.game.player(A).hand.len()), (Step::Cleanup, cards));
    t.pass();
    t.pass();
    assert_eq!((t.game.turn(), t.life(A), t.life(B)), (2, 21, 20));
}

/// Rule 725.1c: state-based actions are checked before the turn ends.
#[test]
fn what_has_to_die_dies() {
    let last = instant(
        "Last",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-3, -3]}]}}, {"end": "turn"}]),
    );
    let mut t = game(vec![last, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Last"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Last", &[bear]);
    assert!(t.in_graveyard(B, "Bear"));
    assert_eq!(t.game.turn(), 2);
}

/// "End the combat phase" (rule 725.2). Nothing is dealt, and the second main phase follows.
#[test]
fn the_combat_ends() {
    let peace = instant("Peace", &[], json!([{"end": "combat"}]));
    let rage = instant(
        "Rage",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 1]}], "until": "end_of_combat"}}]),
    );
    let mut t = game(vec![peace, rage, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Peace", "Rage", "Peace"])
        .start();
    // Outside of combat it does nothing.
    t.cast_and_resolve(A, "Peace", &[]);
    assert_eq!(t.game.step(), Step::PrecombatMain);
    assert!(t.in_graveyard(A, "Peace"));
    t.attack(&["Bear"]);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Rage", &[bear]);
    assert_eq!(t.pt("Bear"), (3, 3));
    t.cast_and_resolve(A, "Peace", &[]);
    assert_eq!((t.game.step(), t.game.turn(), t.life(B)), (Step::PostcombatMain, 1, 20));
    assert_eq!((t.pt("Bear"), names(&t, t.game.exile()).len()), ((2, 2), 1));
    assert!(t.game.combat().is_none());
}

/// "The player whose turn it is may end the turn."
#[test]
fn whose_turn_it_is() {
    let who = json!({"players_who": ["each_player", {"turn_of": "whom"}]});
    let ask = instant("Ask", &[], json!([{"may": {"who": who, "do": [{"end": "turn"}]}}]));
    let mut t = game(vec![ask]).hand(B, &["Ask", "Ask"]).start();
    t.cast(B, "Ask", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
    t.no();
    assert_eq!(t.game.turn(), 1);
    t.cast(B, "Ask", &[]);
    t.resolve();
    t.yes();
    t.until(|t| t.has_priority());
    assert_eq!(t.game.turn(), 2);
}

// ---- Licids ----

/// "{0}, {T}: This loses this ability and becomes an Aura enchantment with enchant creature.
/// Attach it to target creature. You may pay {1} to end this effect."
fn licid() -> Json {
    let gives = json!(["lose_this_ability", {"set_types": ["enchantment"]}, {"add_subtype": "Aura"}, {"enchants": {"type": "creature"}}]);
    let turn = json!({"cost": [{"mana": "{0}"}, "tap"], "do": {
        "targets": [{"what": a_creature()}],
        "effects": [
            {"modify": {"what": "this", "gives": gives, "until": {"until_paid": "{1}"}}},
            {"attach": {"what": "this", "to": {"target": 0}}}
        ]
    }});
    with(
        creature("Leech", 1, 1),
        json!({"abilities": [
            {"activated": turn},
            {"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}}
        ]}),
    )
}

fn end_it(t: &Table) -> Option<Choice> {
    let special = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::EndEffect,
                ..
            }
        )
    };
    t.options().iter().find(special).cloned()
}

/// It is an Aura until its controller pays, which nobody can respond to (rule 116.2d).
#[test]
fn a_licid() {
    let mut t = game(vec![licid(), creature("Bear", 2, 2), mana_rock("Rock", "{C}"), bolt()])
        .field(A, &["Leech", "Bear", "Rock"])
        .hand(B, &["Bolt"])
        .start();
    let bear = t.target("Bear");
    assert_eq!(end_it(&t), None);
    t.activate(A, "Leech", &[bear]);
    t.resolve_all();
    let it = t.now("Leech");
    assert!(!it.is_creature() && it.subtypes.contains("Aura") && it.abilities.len() == 1);
    assert_eq!((t.object("Leech").attached_to, t.pt("Bear")), (bear.object(), (4, 4)));
    let end = end_it(&t).expect("it can be ended");
    assert!(t.game.describe(&end).starts_with("End the effect of Leech"));
    t.submit(end);
    t.until(|t| t.has_priority());
    assert!(t.game.stack().is_empty());
    assert_eq!(
        (t.object("Leech").attached_to, t.pt("Leech"), t.pt("Bear")),
        (None, (1, 1), (2, 2))
    );
    assert_eq!((t.now("Leech").abilities.len(), end_it(&t)), (2, None));
}

/// Without its creature it goes to the graveyard, like any Aura.
#[test]
fn a_licid_alone() {
    let mut t = game(vec![licid(), creature("Bear", 2, 2), bolt()])
        .field(A, &["Leech", "Bear"])
        .hand(B, &["Bolt", "Bolt"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Leech", &[bear]);
    t.resolve_all();
    t.cast_and_resolve(B, "Bolt", &[bear]);
    assert!(t.lives("Bear"));
    t.cast_and_resolve(B, "Bolt", &[bear]);
    assert!(!t.lives("Bear") && t.in_graveyard(A, "Leech"));
}

// ---- Detain ----

/// Rule 701.35: until our next turn it can't attack, block or use its activated abilities.
#[test]
fn detained() {
    let pinger = with(
        creature("Pinger", 1, 1),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [gain(1)]}}}]}),
    );
    let arrest = instant(
        "Arrest",
        &[a_creature()],
        json!([{"action": {"detain": {"target": 0}}}]),
    );
    let mut t = game(vec![pinger, arrest, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .field(B, &["Pinger"])
        .hand(A, &["Arrest"])
        .start();
    let it = t.target("Pinger");
    t.give_priority(B);
    assert_eq!(t.activations("Pinger").len(), 1);
    t.pass();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Arrest", &[it]);
    t.give_priority(B);
    assert_eq!(t.activations("Pinger").len(), 0);
    t.go_to_turn(2, Step::PostcombatMain);
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(B);
    assert_eq!(t.activations("Pinger").len(), 1);
}

// ---- Provoke ----

/// Rule 702.39: it untaps a creature of the defending player, which has to block it.
#[test]
fn provoked() {
    let ram = with(creature("Ram", 5, 3), json!({"keywords": ["provoke"]}));
    let mut t = game(vec![ram, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .field(A, &["Ram", "Ox"])
        .field(B, &["Bear"])
        .start();
    let bear = t.target("Bear");
    t.attack(&["Ram", "Ox"]);
    if t.asked() == "choose_target" {
        assert_eq!(t.options(), [Choice::Target(bear)]);
        t.submit(Choice::Target(bear));
    }
    t.until(|t| t.asked() == "may");
    t.yes();
    t.until(|t| t.asked() == "declare_blockers");
    let blocks = |c: &Choice| matches!(c, Choice::Block { .. } | Choice::Done);
    let ram = t.on_field("Ram");
    let only = t
        .options()
        .iter()
        .filter(|c| blocks(c))
        .all(|c| matches!(c, Choice::Block { attacker, .. } if *attacker == ram));
    assert!(only, "{:?}", t.options());
}
