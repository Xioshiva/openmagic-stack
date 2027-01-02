//! Triggered abilities, and replacing a death.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Gains its controller 1 life whenever another creature dies.
fn mourner(name: &str) -> Json {
    with(
        creature(name, 1, 1),
        json!({"abilities": [trigger(
            json!({"dies": {"all": ["other", {"type": "creature"}]}}),
            json!([{"gain_life": {"amount": 1}}]),
        )]}),
    )
}

fn kill() -> Json {
    instant(
        "Kill",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}

/// R1, rule 603.3b: the active player's triggers go on the stack first, so the
/// other player's resolve first.
#[test]
fn triggers_are_stacked_in_apnap_order() {
    let clock = card(
        "Clock",
        json!({"types": ["artifact"], "abilities": [trigger(
            json!({"step_begins": {"step": "upkeep", "whose": "any"}}),
            json!([{"gain_life": {"amount": 1}}]),
        )]}),
    );
    let mut t = game(vec![clock]).field(A, &["Clock"]).field(B, &["Clock"]).start();
    for (turn, order) in [(2, [B, A]), (3, [A, B])] {
        t.go_to_turn(turn, Step::Upkeep);
        let stacked: Vec<PlayerId> = t.game.stack().iter().map(|i| i.controller).collect();
        assert_eq!(stacked, order, "bottom to top, turn {turn}");
    }
    let (a, b) = (t.life(A), t.life(B));
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (a, b + 1));
}

/// R2, rule 603.10a: creatures that die together see each other die.
#[test]
fn simultaneous_deaths_see_each_other() {
    let wrath = instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![mourner("Mourner"), mourner("Weeper"), wrath])
        .field(A, &["Mourner", "Weeper"])
        .hand(A, &["Wrath"])
        .start();
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 22);
}

/// R3, rule 603.4: an "if" right after the trigger is checked again on resolution.
#[test]
fn intervening_if_is_checked_twice() {
    let scholar = with(
        creature("Scholar", 1, 1),
        json!({"abilities": [{"triggered": {
            "when": {"enters": "this"},
            "if": {"at_least": [{"count": {"type": "artifact"}}, 1]},
            "do": {"effects": [{"gain_life": {"amount": 1}}]}
        }}]}),
    );
    let trinket = card("Trinket", json!({"types": ["artifact"]}));
    for (respond, life) in [(false, 21), (true, 20)] {
        let mut t = game(vec![scholar.clone(), trinket.clone(), kill()])
            .field(A, &["Trinket"])
            .hand(A, &["Scholar"])
            .hand(B, &["Kill"])
            .start();
        t.cast(A, "Scholar", &[]);
        t.resolve();
        assert_eq!(t.game.stack().len(), 1, "it triggered");
        if respond {
            t.cast(B, "Kill", &[t.target("Trinket")]);
        }
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
    // False from the start: it does not even trigger.
    let mut t = game(vec![scholar]).hand(A, &["Scholar"]).start();
    t.cast(A, "Scholar", &[]);
    t.resolve();
    assert!(t.game.stack().is_empty());
}

/// R6, rule 111.7: a token does die, and then it is gone.
#[test]
fn token_dies_and_ceases_to_exist() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let summon = instant("Summon", &[], json!([{"create_token": {"token": "Imp"}}]));
    let mut t = game(vec![mourner("Mourner"), imp, summon, kill()])
        .field(A, &["Mourner"])
        .hand(A, &["Summon", "Kill"])
        .start();
    t.cast_and_resolve(A, "Summon", &[]);
    let imp = t.on_field("Imp");
    t.cast_and_resolve(A, "Kill", &[Target::Object(imp)]);
    assert_eq!(t.life(A), 21);
    assert!(!t.lives("Imp") && !t.in_graveyard(A, "Imp"));
    assert_eq!(t.game.object(imp), None);
}

/// R8, rules 603.2g and 614.6: a creature that is exiled instead never died.
#[test]
fn exile_instead_of_dying_does_not_trigger() {
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [{"exile_instead_of_dying": {"type": "creature"}}]}),
    );
    let mut t = game(vec![mourner("Mourner"), creature("Bear", 2, 2), void, kill()])
        .field(A, &["Mourner", "Void"])
        .field(B, &["Bear"])
        .hand(A, &["Kill"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    assert!(t.in_exile("Bear"));
    assert!(!t.in_graveyard(B, "Bear"));
    assert_eq!(t.life(A), 20);
}

/// R7, rules 120.8 and 614.7a: 0 damage is not dealt at all, so an effect that
/// adds 1 has nothing to change.
#[test]
fn zero_damage_cannot_be_increased() {
    let adder = card(
        "Adder",
        json!({"types": ["enchantment"], "abilities": [{"change_damage": {"to": "anything", "plus": 1}}]}),
    );
    for (amount, life) in [(0, 20), (1, 18)] {
        let zap = instant(
            "Zap",
            &[json!("any_target")],
            json!([{"damage": {"amount": amount, "to": {"target": 0}}}]),
        );
        let mut t = game(vec![adder.clone(), zap])
            .field(A, &["Adder"])
            .hand(A, &["Zap"])
            .start();
        t.cast_and_resolve(A, "Zap", &[Target::Player(B)]);
        assert_eq!(t.life(B), life);
    }
}

/// Rule 603.12: "when you do" goes on the stack by itself, and its target is
/// chosen only then.
#[test]
fn when_you_do() {
    let altar = card(
        "Altar",
        json!({"types": ["sorcery"], "spell": {"effects": [{"may": {"do": [
            {"sacrifice": {"who": "you", "what": {"type": "creature"}}},
            {"when_you_do": {
                "targets": [{"what": "any_target"}],
                "effects": [{"damage": {"amount": 3, "to": {"target": 0}}}]
            }}
        ]}}]}}),
    );
    for agree in [true, false] {
        let mut t = game(vec![altar.clone(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .hand(A, &["Altar"])
            .start();
        t.cast(A, "Altar", &[]);
        t.resolve();
        t.submit(if agree { Choice::Yes } else { Choice::No });
        if !agree {
            assert_eq!((t.kind(), t.game.stack().len()), (&DecisionKind::Priority, 0));
            continue;
        }
        t.until(|t| matches!(t.kind(), DecisionKind::ChooseTarget { .. }));
        assert!(!t.lives("Bear"));
        t.submit(Choice::Target(Target::Player(B)));
        assert_eq!((t.game.stack().len(), t.life(B)), (1, 20), "it can be answered");
        t.resolve_all();
        assert_eq!(t.life(B), 17);
    }
}

/// Rule 614: effects that make more tokens, counters or life. Several of them
/// apply in the order that suits the player: first one more, then twice.
#[test]
fn more_of_everything() {
    let more = card(
        "More",
        json!({"types": ["enchantment"], "abilities": [
            {"change_tokens": {"times": 2}},
            {"change_tokens": {"plus": 1}},
            {"change_counters": {"on": {"controller": "you"}, "kind": "+1/+1", "plus": 1}},
            {"change_life_gain": {"times": 2}}
        ]}),
    );
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let party = instant(
        "Party",
        &[a_creature()],
        json!([
            {"create_token": {"token": "Imp"}},
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 1}},
            {"gain_life": {"amount": 3}},
            {"gain_life": {"who": "each_opponent", "amount": 3}}
        ]),
    );
    let hydra = with(
        creature("Hydra", 0, 0),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 2]]}}]}),
    );
    let mut t = game(vec![more, imp, party, creature("Bear", 2, 2), hydra])
        .field(A, &["More", "Bear"])
        .hand(A, &["Party", "Hydra"])
        .start();
    t.cast_and_resolve(A, "Hydra", &[]);
    assert_eq!(t.pt("Hydra"), (3, 3));
    t.cast_and_resolve(A, "Party", &[t.target("Bear")]);
    assert_eq!(t.all_on_field("Imp").len(), 4);
    assert_eq!(t.pt("Bear"), (4, 4));
    assert_eq!((t.life(A), t.life(B)), (26, 23));
}

/// Rule 603.3b: the order is only asked for when it can make a difference. What
/// does the same for each creature that enters can go on the stack in any order.
#[test]
fn the_order_of_triggers_that_do_the_same() {
    let watcher = |name: &str, does: Json| {
        let enters = json!({"enters": {"type": "creature"}});
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [trigger(enters, does)]}),
        )
    };
    let song = watcher("Song", json!([{"gain_life": {"amount": 1}}]));
    let sting = watcher("Sting", json!([{"damage": {"to": "that", "amount": 1}}]));
    let call = instant("Call", &[], json!([{"create_token": {"token": "Bear", "count": 3}}]));
    for (name, questions, life) in [("Song", 0, 23), ("Sting", 2, 20)] {
        let mut t = game(vec![song.clone(), sting.clone(), call.clone(), creature("Bear", 2, 2)])
            .field(A, &[name])
            .hand(A, &["Call"])
            .start();
        t.cast(A, "Call", &[]);
        let mut asked = 0;
        loop {
            t.until(|t| t.asked() == "order_triggers" || t.game.stack().is_empty());
            if t.asked() != "order_triggers" {
                break;
            }
            asked += 1;
            t.submit(t.options()[0].clone());
        }
        assert_eq!((asked, t.life(A)), (questions, life), "{name}");
    }
}

/// Rule 400.7: a card in the graveyard is a new object, but for the ability that
/// triggered as it died it is not "another card". Two that die together can
/// return each other.
#[test]
fn another_card_is_not_what_it_has_become() {
    let another = json!({"card_in": {"zone": "graveyard", "filter": {"all": [{"type": "creature"}, "other"]}}});
    let returns = json!({"effects": [{"return_to_hand": {"target": 0}}], "targets": [{"what": another}]});
    let dies = json!({"triggered": {"when": {"dies": "this"}, "do": returns}});
    let ant = with(creature("Ant", 1, 1), json!({"abilities": [dies]}));
    let doom = instant("Doom", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    for (ants, back) in [(1, 0), (2, 2)] {
        let mut t = game(vec![ant.clone(), doom.clone()])
            .field(A, &["Ant", "Ant"][..ants])
            .hand(A, &["Doom"])
            .start();
        t.cast(A, "Doom", &[]);
        t.resolve();
        t.whatever();
        t.resolve_all();
        assert_eq!(t.game.player(A).hand.len(), back, "{ants} died");
    }
}
