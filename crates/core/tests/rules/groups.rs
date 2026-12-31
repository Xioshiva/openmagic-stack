//! "One or more", "while", and triggers that work outside the battlefield.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: Json) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn when(name: &str, when: Json, more: Json, effects: Json) -> Json {
    with_trigger(card(name, json!({"types": ["enchantment"]})), when, more, effects)
}
fn with_trigger(c: Json, when: Json, more: Json, effects: Json) -> Json {
    let mut a = trigger(when, effects);
    for (k, v) in more.as_object().unwrap() {
        a["triggered"][k] = v.clone();
    }
    with(c, json!({"abilities": [a]}))
}
fn wrath() -> Json {
    instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]))
}

/// Rule 603.2c.
#[test]
fn one_or_more_triggers_once_for_everything_at_the_same_time() {
    let grave = when(
        "Grave",
        json!({"dies": {"type": "creature"}}),
        json!({"one_or_more": true}),
        gain(json!("that_much")),
    );
    let mut t = game(vec![
        grave,
        wrath(),
        creature("Ox", 2, 2),
        creature("Cow", 2, 2),
        creature("Pig", 2, 2),
    ])
    .field(A, &["Grave", "Ox", "Cow"])
    .field(B, &["Pig"])
    .hand(A, &["Wrath", "Wrath"])
    .start();
    t.cast(A, "Wrath", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 23);
}

/// Each player who is dealt damage counts for itself.
#[test]
fn one_or_more_creatures_deal_damage_to_a_player() {
    assert_eq!(raids(json!({"one_or_more": true})), 2);
}

/// "... to one or more players": all of them together (rule 603.2c). For "whenever a
/// creature" that is once for each creature.
#[test]
fn damage_to_one_or_more_players() {
    assert_eq!(raids(json!({"one_or_more": true, "players_too": true})), 1);
    assert_eq!(raids(json!({"players_too": true})), 3);
}

/// How often this triggers for two creatures that deal damage to one player and one
/// creature that deals damage to another.
fn raids(more: Json) -> usize {
    let raid = when(
        "Raid",
        json!({"deals_damage": {"source": {"type": "creature"}, "to": "player", "combat_only": true}}),
        more,
        json!([{"draw": {}}]),
    );
    let mut t = game(vec![
        raid,
        creature("Ox", 2, 2),
        creature("Cow", 3, 3),
        creature("Pig", 1, 1),
    ])
    .players(3)
    .field(A, &["Raid", "Ox", "Cow", "Pig"])
    .start();
    t.go_to_attackers();
    for (who, target) in [("Ox", B), ("Cow", B), ("Pig", C)] {
        let (attacker, defender) = (t.on_field(who), Target::Player(target));
        t.submit(Choice::Attack { attacker, defender });
    }
    let hand = t.hand_size(A);
    t.to(Step::PostcombatMain);
    t.hand_size(A) - hand
}

/// Rule 603.10a: the card is looked at as it was in the graveyard.
#[test]
fn cards_leave_the_graveyard_or_arrive_there() {
    let cards = vec![
        when(
            "Out",
            json!({"moves": {"what": {"owner": "you"}, "from": "graveyard"}}),
            json!({"one_or_more": true}),
            gain(json!(1)),
        ),
        when(
            "In",
            json!({"moves": {"what": {"all": [{"type": "creature"}, {"owner": "you"}, {"not": "token"}]}, "to": "graveyard"}}),
            json!({}),
            gain(json!(10)),
        ),
        instant("Dig", &[], json!([{"mill": {"count": 2}}])),
        instant(
            "Back",
            &[],
            json!([{"return_to_hand": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}}}]),
        ),
        creature("Ox", 2, 2),
        creature("Cow", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Out", "In"])
        .hand(A, &["Dig", "Back"])
        .on_top(A, &["Ox", "Cow"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 40);
    t.cast_and_resolve(A, "Back", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 41);
}

/// Rule 122.6: entering with counters counts as putting them on.
#[test]
fn counters_are_put_on_something() {
    let log = when(
        "Log",
        json!({"gets_counters": {"what": {"controller": "you"}, "kind": "+1/+1"}}),
        json!({}),
        gain(json!("that_much")),
    );
    let hydra = with(
        creature("Hydra", 0, 0),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 3]]}}]}),
    );
    let grow = instant(
        "Grow",
        &[],
        json!([{"put_counters": {"on": {"each": {"type": "creature"}}, "kind": "+1/+1", "count": 2}}, {"put_counters": {"on": {"each": {"type": "creature"}}, "kind": "charge"}}]),
    );
    let mut t = game(vec![log, hydra, grow])
        .field(A, &["Log"])
        .hand(A, &["Hydra", "Grow"])
        .start();
    t.cast_and_resolve(A, "Hydra", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.cast_and_resolve(A, "Grow", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 25);
}

#[test]
fn scrying_and_surveilling() {
    let cards = vec![
        when("Eye", json!({"scries": "you"}), json!({}), gain(json!(1))),
        when("Ear", json!({"surveils": "you"}), json!({}), gain(json!(10))),
        instant("Look", &[], json!([{"scry": 1}, {"scry": 0}])),
        instant("Listen", &[], json!([{"surveil": 1}])),
    ];
    let mut t = game(cards)
        .field(A, &["Eye", "Ear"])
        .hand(A, &["Look", "Listen"])
        .start();
    for (name, life) in [("Look", 21), ("Listen", 31)] {
        t.cast(A, name, &[]);
        t.resolve();
        t.submit(Choice::Done);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// Rule 701.65.
#[test]
fn committing_a_crime() {
    let cards = vec![
        when("Law", json!({"commits_crime": "you"}), json!({}), gain(json!(1))),
        instant("Poke", &[json!({"permanent": "any"})], json!([{"tap": {"target": 0}}])),
        instant(
            "Rob",
            &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
            json!([{"exile": {"target": 0}}]),
        ),
        creature("Ox", 2, 2),
        creature("Cow", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Law", "Ox"])
        .field(B, &["Cow"])
        .hand(A, &["Poke", "Poke", "Poke", "Rob"])
        .start();
    let (ox, cow) = (t.target("Ox"), t.target("Cow"));
    t.cast_and_resolve(A, "Poke", &[ox]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Poke", &[cow]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    // Their own things are fair game.
    let mine = Target::Object(t.game.player(A).graveyard[0]);
    t.cast_and_resolve(A, "Rob", &[mine]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 603.6e and 113.6: such a card has to be in the graveyard already.
#[test]
fn triggers_that_work_in_the_graveyard() {
    let ghost = with_trigger(
        creature("Ghost", 1, 1),
        json!({"dies": {"all": [{"type": "creature"}, {"controller": "you"}]}}),
        json!({"from": "graveyard"}),
        json!([{"return_to_hand": "this"}]),
    );
    let mut t = game(vec![ghost, wrath(), creature("Ox", 2, 2)])
        .field(A, &["Ghost", "Ox"])
        .hand(A, &["Wrath", "Wrath", "Ox"])
        .start();
    t.cast_and_resolve(A, "Wrath", &[]);
    assert!(t.in_graveyard(A, "Ghost"));
    t.cast_and_resolve(A, "Ox", &[]);
    t.cast_and_resolve(A, "Wrath", &[]);
    t.resolve_all();
    assert!(t.holds(A, "Ghost"));
}

/// Rule 601.2i: "when you cast this spell" works even if it is countered.
#[test]
fn triggers_as_the_spell_is_cast() {
    let titan = with_trigger(
        creature("Titan", 5, 5),
        json!({"casts_spell": {"what": "this"}}),
        json!({"from": "stack"}),
        gain(json!(3)),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![titan, no]).hand(A, &["Titan"]).hand(B, &["No"]).start();
    t.cast(A, "Titan", &[]);
    let titan = Target::Object(t.game.stack()[0].id);
    assert_eq!(t.game.stack().len(), 2);
    t.cast_and_resolve(B, "No", &[titan]);
    t.resolve_all();
    assert_eq!((t.life(A), t.in_graveyard(A, "Titan")), (23, true));
}

/// "While" matters only as the ability triggers; "if" also as it resolves.
#[test]
fn while_is_not_checked_again() {
    let there = json!({"at_least": [{"count": {"subtype": "Goat"}}, 1]});
    let make = |name: &str, word: &str| {
        let mut more = json!({});
        more[word] = there.clone();
        when(name, json!({"attack_with": {}}), more, gain(json!(1)))
    };
    let goat = with(creature("Goat", 1, 1), json!({"subtypes": ["Goat"]}));
    for (card, life) in [("While", 21), ("If", 20)] {
        let mut t = game(vec![make("While", "while"), make("If", "if"), goat.clone(), wrath()])
            .field(A, &[card, "Goat"])
            .hand(B, &["Wrath"])
            .start();
        t.attack(&["Goat"]);
        t.cast_and_resolve(B, "Wrath", &[]);
        t.resolve_all();
        assert_eq!(t.life(A), life, "{card}");
    }
}

#[test]
fn the_first_time_each_turn() {
    let cards = vec![
        when(
            "Joy",
            json!({"gains_life": "you"}),
            json!({"nth": 1}),
            json!([{"draw": {}}]),
        ),
        instant("Sip", &[], gain(json!(1))),
        with_trigger(
            creature("Hero", 1, 1),
            json!({"becomes_target": {"what": "this", "by": "you"}}),
            json!({"nth": 1}),
            gain(json!(5)),
        ),
        instant("Pat", &[json!({"permanent": "any"})], json!([{"untap": {"target": 0}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Joy", "Hero"])
        .hand(A, &["Sip", "Sip", "Pat", "Pat"])
        .start();
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, "Sip", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Sip", &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand - 1);
    let hero = t.target("Hero");
    for life in [27, 27] {
        t.cast(A, "Pat", &[hero]);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// Battalion: this creature and at least two others.
#[test]
fn attacking_together_with_others() {
    let sergeant = with_trigger(
        creature("Sergeant", 1, 1),
        json!({"attack_with": {"at_least": 2, "this": true}}),
        json!({}),
        gain(json!(1)),
    );
    for (names, life) in [
        (vec!["Sergeant", "Ox"], 21),
        (vec!["Ox", "Cow"], 20),
        (vec!["Sergeant"], 20),
    ] {
        let mut t = game(vec![sergeant.clone(), creature("Ox", 2, 2), creature("Cow", 2, 2)])
            .field(A, &["Sergeant", "Ox", "Cow"])
            .start();
        t.attack(&names);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}
