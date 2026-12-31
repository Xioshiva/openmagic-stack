//! More questions about the last turn, this combat, how a spell was cast, the mana
//! that was spent, the party, excess damage and created tokens, together with older
//! rules: extra turns, players who leave, copies, stolen creatures, doubled tokens
//! (rules 106.3, 111.2, 120.10, 508.4, 601.2i, 700.8, 800.4i).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn aimed(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn gain(amount: Json) -> Json {
    json!({"gain_life": {"amount": amount}})
}
/// An instant that gains `n` life if this is true.
fn ask(name: &str, is: Json, n: u32) -> Json {
    free(name, json!([{"if": {"is": is, "then": [gain(json!(n))]}}]))
}
/// An instant that gains this much life.
fn count(name: &str, what: Json) -> Json {
    free(name, json!([gain(what)]))
}
fn some(what: Json) -> Json {
    json!({"at_least": [what, 1]})
}
fn a(subtypes: &[&str], name: &str) -> Json {
    with(creature(name, 2, 2), json!({"subtypes": subtypes}))
}
fn token(c: Json) -> Json {
    with(c, json!({"token": true}))
}
fn steal() -> Json {
    aimed(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}
fn blink() -> Json {
    aimed(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
fn kill() -> Json {
    aimed("Kill", json!([{"destroy": {"target": 0}}]))
}
fn gained(t: &mut Table, p: PlayerId, name: &str) -> i32 {
    let before = t.life(p);
    t.cast_and_resolve(p, name, &[]);
    t.life(p) - before
}

// ---- The last turn ----

/// An extra turn is the last turn for the one after it, also if it is the same
/// player's.
#[test]
fn an_extra_turn_was_the_last_one() {
    let cast = some(json!({"happened": {"casts_spell": {"who": "any"}}}));
    let mut t = game(vec![
        free("More", json!([{"extra_turn": "you"}])),
        ask("Busy", json!({"last_turn": {"is": cast}}), 1),
        ask("Mine", json!({"last_turn": {"of": "you", "is": cast}}), 1),
    ])
    .hand(A, &["More", "Busy", "Mine", "Mine", "Busy"])
    .start();
    t.cast_and_resolve(A, "More", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.game.active_player(), A);
    assert_eq!(gained(&mut t, A, "Busy"), 1);
    assert_eq!(gained(&mut t, A, "Mine"), 1);
    // In turn 4 the last turn of this player was turn 2, and turn 3 was quiet.
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.game.active_player(), A);
    assert_eq!(gained(&mut t, A, "Busy"), 0);
    assert_eq!(gained(&mut t, A, "Mine"), 1);
}

/// With three players "your last turn" is three turns ago, and "that player's last turn"
/// is another one for each of them.
#[test]
fn the_last_turn_of_each_player() {
    let cast = some(json!({"happened_to": {"what": {"casts_spell": {"who": "any"}}, "who": "that_player"}}));
    let is = json!({"any_player": ["each_opponent", {"last_turn": {"of": "that_player", "is": cast}}]});
    let mut t = game(vec![free("Free", json!([{"scry": 0}])), ask("Who", is, 1)])
        .players(3)
        .library_size(B, 9)
        .library_size(C, 9)
        .hand(A, &["Who", "Who"])
        .hand(B, &["Free"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Free", &[]);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Who"), 1);
    t.go_to_turn(7, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Who"), 0);
}

/// "Another creature entered under your control last turn": who controlled it then
/// counts, not who controls it now.
#[test]
fn who_controlled_it_then() {
    let mine = json!({"enters": {"all": [{"type": "creature"}, {"controller": "you"}]}});
    let is = json!({"last_turn": {"is": some(json!({"happened": mine}))}});
    let mut t = game(vec![ask("Company", is, 1), steal(), creature("Bear", 2, 2)])
        .hand(A, &["Bear", "Company"])
        .hand(B, &["Steal", "Company"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Steal", &[bear]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Company"), 1);
    assert_eq!(gained(&mut t, B, "Company"), 0);
}

/// Rule 800.4i: "the effect can find actions that were taken by a player who has left
/// the game".
#[test]
fn a_player_who_left() {
    let casts = json!({"at_least": [{"happened": {"casts_spell": {"who": "opponent"}}}, 2]});
    let mut t = game(vec![
        free("Free", json!([{"scry": 0}])),
        ask("Any", casts.clone(), 1),
        ask("Last", json!({"last_turn": {"is": casts}}), 1),
    ])
    .players(3)
    .library_size(B, 9)
    .library_size(C, 9)
    .hand(A, &["Any", "Last"])
    .hand(C, &["Free", "Free"])
    .start();
    t.cast_and_resolve(C, "Free", &[]);
    t.cast_and_resolve(C, "Free", &[]);
    t.leave(C);
    assert_eq!(gained(&mut t, A, "Any"), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Last"), 1);
}

/// The same for "if an opponent cast two spells this turn".
#[test]
fn an_opponent_who_left() {
    let casts = json!({"casts_spell": {"who": "opponent"}});
    let two = json!({"at_least": [{"happened_to": {"what": casts, "who": "that_player"}}, 2]});
    let is = json!({"any_player": ["each_opponent", two]});
    for leaves in [false, true] {
        let mut t = game(vec![free("Free", json!([{"scry": 0}])), ask("One", is.clone(), 1)])
            .players(3)
            .hand(A, &["One"])
            .hand(C, &["Free", "Free"])
            .start();
        t.cast_and_resolve(C, "Free", &[]);
        t.cast_and_resolve(C, "Free", &[]);
        if leaves {
            t.leave(C);
        }
        assert_eq!(gained(&mut t, A, "One"), 1, "{leaves}");
    }
}

/// Life that was lost and gained again was lost (ruling for First Response).
#[test]
fn life_lost_and_gained() {
    let is = json!({"last_turn": {"is": some(json!({"total_of": {"loses_life": "you"}}))}});
    let mut t = game(vec![
        free("Drain", json!([{"lose_life": {"amount": 2}}, gain(json!(8))])),
        ask("Sorry", is, 1),
    ])
    .hand(A, &["Drain", "Sorry"])
    .start();
    t.cast_and_resolve(A, "Drain", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Sorry"), 1);
}

// ---- This combat ----

/// Rule 400.7: a creature that left and came back is a new object, which did not attack.
#[test]
fn it_came_back() {
    let trophy = with(
        creature("Trophy", 1, 1),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
            {"if": {"is": {"this_combat": some(json!({"happened": {"attacks": "this"}}))}, "then": [gain(json!(1))]}}
        ]}}}]}),
    );
    let mut t = game(vec![trophy, blink()])
        .field(A, &["Trophy"])
        .hand(A, &["Blink"])
        .start();
    t.attack(&["Trophy"]);
    t.activate(A, "Trophy", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let it = t.target("Trophy");
    t.cast_and_resolve(A, "Blink", &[it]);
    t.give_priority(A);
    t.activate(A, "Trophy", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 508.4: a creature that was put onto the battlefield attacking never attacked,
/// and its power was not among those that attacked.
#[test]
fn it_came_in_attacking() {
    let wolf = creature("Wolf", 3, 3);
    let mut t = game(vec![
        wolf,
        token(creature("Imp", 4, 1)),
        free(
            "Join",
            json!([{"create_token": {"token": "Imp", "tapped": true, "attacking": true}}]),
        ),
        count("Attackers", json!({"happened": {"attacks": {"controller": "you"}}})),
        count("Power", json!("attack_power")),
    ])
    .field(A, &["Wolf"])
    .hand(A, &["Join", "Attackers", "Power", "Power"])
    .start();
    assert_eq!(gained(&mut t, A, "Power"), 0);
    t.attack(&["Wolf"]);
    t.cast_and_resolve(A, "Join", &[]);
    assert_eq!(gained(&mut t, A, "Attackers"), 1);
    assert_eq!(gained(&mut t, A, "Power"), 3);
}

/// Rule 107.1b: a creature with a negative power makes the total smaller. In the next
/// combat only the creatures that attack then count.
#[test]
fn total_power() {
    let again = free("Again", json!([{"extra_phases": ["combat"]}]));
    let mut t = game(vec![
        creature("Wolf", 3, 3),
        creature("Weed", -1, 3),
        again,
        count("Power", json!("attack_power")),
        aimed("Wake", json!([{"untap": {"target": 0}}])),
    ])
    .field(A, &["Wolf", "Weed"])
    .hand(A, &["Again", "Power", "Power", "Power", "Wake"])
    .start();
    t.attack(&["Wolf", "Weed"]);
    assert_eq!(gained(&mut t, A, "Power"), 2);
    let wolf = t.target("Wolf");
    t.cast_and_resolve(A, "Wake", &[wolf]);
    t.cast_and_resolve(A, "Again", &[]);
    t.until(|t| t.asked() == "declare_attackers");
    t.attack(&["Wolf"]);
    assert_eq!(gained(&mut t, A, "Power"), 3);
    t.to(Step::PostcombatMain);
}

// ---- As it was cast ----

fn dragons(n: u32) -> Json {
    json!({"at_least": [{"count": {"all": [{"subtype": "Dragon"}, {"controller": "you"}]}}, n]})
}

/// Rule 601.2i: a spell is cast when all costs are paid. A Dragon that was sacrificed
/// for mana was not there any more (ruling for Silumgar's Scorn).
#[test]
fn a_dragon_that_paid_for_it() {
    let whelp = with(
        a(&["Dragon"], "Whelp"),
        json!({"abilities": [{"activated": {"cost": ["sacrifice_this"], "do": {"effects": [
            {"add_mana": {"mana": ["{R}"]}}]}}}]}),
    );
    let scorn = with(
        costs(ask("Scorn", json!({"as_cast": 0}), 1), "{R}"),
        json!({"as_cast": [dragons(1)]}),
    );
    for (field, life) in [(&["Whelp"][..], 0), (&["Whelp", "Whelp"], 1), (&["Rock", "Whelp"], 1)] {
        let mut t = game(vec![whelp.clone(), scorn.clone(), mana_rock("Rock", "{R}")])
            .field(A, field)
            .hand(A, &["Scorn"])
            .start();
        t.give_priority(A);
        let scorn = t.in_hand(A, "Scorn");
        t.submit(Choice::Cast(scorn));
        t.whatever();
        t.resolve_all();
        let whelps = t.all_on_field("Whelp").len() as i32;
        assert_eq!(t.life(A) - 20, i32::from(whelps > 0), "{field:?}");
        assert_eq!(t.life(A) - 20, life, "{field:?}");
    }
}

/// "If it was the second spell you cast this turn": of its controller, and counted as it
/// was cast. A permanent that was not cast is no spell.
#[test]
fn the_second_spell() {
    let casts = |n: u32| json!({"at_least": [{"happened": {"casts_spell": {}}}, n]});
    let second = json!({"all": [casts(1), {"not": casts(2)}]});
    let cleric = with(
        creature("Cleric", 1, 1),
        json!({"as_cast": [second], "abilities": [{"triggered": {
            "when": {"enters": "this"}, "if": {"as_cast": 0}, "do": {"effects": [gain(json!(1))]}}}]}),
    );
    let mut t = game(vec![cleric, free("Free", json!([{"scry": 0}])), blink()])
        .hand(A, &["Cleric", "Cleric", "Cleric", "Free"])
        .hand(B, &["Free", "Blink"])
        .start();
    t.cast_and_resolve(B, "Free", &[]);
    t.cast(A, "Cleric", &[]);
    // A spell in response makes this one no second spell, but the next one is a third.
    t.cast_and_resolve(A, "Free", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Cleric", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Cleric", &[]);
    assert_eq!(t.life(A), 20);
    let it = Target::Object(t.all_on_field("Cleric")[0]);
    t.cast_and_resolve(B, "Blink", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// The permanent remembers it, but not after it left and came back, and a copy of the
/// permanent was never cast.
#[test]
fn a_permanent_that_was_cast() {
    let herald = with(
        creature("Herald", 1, 1),
        json!({"as_cast": [dragons(1)], "abilities": [{"triggered": {
            "when": {"enters": "this"}, "if": {"as_cast": 0}, "do": {"effects": [gain(json!(1))]}}}]}),
    );
    let copy = aimed("Copy", json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = game(vec![herald, copy, blink(), kill(), a(&["Dragon"], "Dragon")])
        .field(A, &["Dragon"])
        .hand(A, &["Herald", "Copy", "Blink", "Kill"])
        .start();
    t.cast(A, "Herald", &[]);
    let dragon = t.target("Dragon");
    t.cast_and_resolve(A, "Kill", &[dragon]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let it = t.target("Herald");
    t.cast_and_resolve(A, "Copy", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Blink", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// "Spells you've cast this game" does not count copies, but does count a commander.
#[test]
fn copies_were_not_cast() {
    let echo = count("Echo", json!({"cast_this_game": null}));
    let copy = instant(
        "Copy",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let queen = with(creature("Queen", 3, 3), json!({"supertypes": ["legendary"]}));
    let mut t = game(vec![echo, copy, queen])
        .commanders(A, &["Queen"])
        .hand(A, &["Echo", "Copy", "Echo"])
        .start();
    let start = t.life(A);
    t.cast(A, "Echo", &[]);
    let it = t.game.stack()[0].id;
    t.cast(A, "Copy", &[Target::Object(it)]);
    t.resolve_all();
    // Two of them count two spells each.
    assert_eq!(t.life(A) - start, 4);
    t.cast_commander(A, "Queen");
    t.resolve_all();
    assert_eq!(gained(&mut t, A, "Echo"), 4);
}

/// An extra turn is a turn that a player has begun. One that is skipped is none.
#[test]
fn turns_of_this_game() {
    let mut t = game(vec![
        free("More", json!([{"extra_turn": "you"}])),
        free("Skip", json!([{"skip_turn": "each_opponent"}])),
        count("Turns", json!({"tally": {"of": "turns"}})),
    ])
    .hand(A, &["More", "Skip", "Turns", "Turns"])
    .hand(B, &["Turns"])
    .start();
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(A, "Skip", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Turns"), 2);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(gained(&mut t, A, "Turns"), 3);
    assert_eq!(gained(&mut t, B, "Turns"), 0);
}

// ---- Mana that was spent ----

fn of(what: &str) -> Json {
    json!({"spent_of": {"what": what}})
}
fn snowy(c: Json) -> Json {
    with(c, json!({"supertypes": ["snow"]}))
}
/// How much of this kind of mana the spell with these fields was paid with.
fn paid_with(what: Json, cost: &str, fields: Json, field: &[&str]) -> i32 {
    let spell = with(costs(count("Spell", what), cost), fields);
    let cards = vec![
        spell,
        mana_rock("Ruby", "{R}"),
        mana_rock("Jet", "{B}"),
        mana_rock("Wastes", "{C}"),
        snowy(mana_rock("Ice", "{U}")),
        with(mana_rock("Gem", "{R}"), json!({"subtypes": ["Treasure"]})),
        with(
            mana_rock("Elf", "{G}"),
            json!({"types": ["creature"], "power": 1, "toughness": 1}),
        ),
        with(creature("Golem", 2, 2), json!({"types": ["artifact", "creature"]})),
    ];
    let mut t = game(cards).field(A, field).hand(A, &["Spell"]).start();
    t.cast(A, "Spell", &[]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Spell"), "{cost} with {field:?}");
    t.life(A) - 20
}

/// Rule 601.2h: what was really paid counts, not what the cost asks for. Mana of any
/// type can pay for generic, hybrid and snow costs, and life is no mana.
#[test]
fn what_was_really_paid() {
    let paid = |what: Json, cost: &str, field: &[&str]| paid_with(what, cost, json!({}), field);
    assert_eq!(paid(of("R"), "{B/R}{B/R}", &["Ruby", "Jet"]), 1);
    assert_eq!(paid(json!("colors_spent"), "{B/R}{B/R}", &["Ruby", "Jet"]), 2);
    assert_eq!(paid(json!("colors_spent"), "{3}", &["Ruby", "Wastes", "Gem"]), 1);
    assert_eq!(paid(json!("mana_spent"), "{2/B}{2/B}", &["Jet", "Ruby", "Gem"]), 3);
    assert_eq!(paid(json!("mana_spent"), "{1}{B/P}", &["Ruby"]), 1 - 2);
    assert_eq!(paid(of("C"), "{2}", &["Wastes", "Ice"]), 1);
    // Rule 107.4h: {S} is paid with mana from a snow source, and so may {1} be.
    assert_eq!(paid(of("snow"), "{1}{S}", &["Ice", "Ice"]), 2);
    assert_eq!(paid(json!("snow_spent"), "{1}{S}", &["Ice", "Ruby"]), 1);
    // A creature that is also an artifact gives mana "from a creature" like any other.
    assert_eq!(paid(of("creature"), "{1}{G}", &["Elf", "Elf"]), 2);
}

/// Rules 702.51b, 702.126b: tapping a creature or an artifact for convoke or improvise
/// isn't spending mana.
#[test]
fn help_is_no_mana() {
    let helped =
        |keyword: &str, what: Json, field: &[&str]| paid_with(what, "{3}", json!({"keywords": [keyword]}), field);
    assert_eq!(helped("convoke", json!("mana_spent"), &["Golem", "Golem", "Ruby"]), 1);
    assert_eq!(helped("convoke", of("creature"), &["Golem", "Golem", "Ruby"]), 0);
    assert_eq!(
        helped("improvise", json!("mana_spent"), &["Golem", "Golem", "Golem"]),
        0
    );
}

/// Rule 601.2f: the total cost with everything that is added or taken away.
#[test]
fn more_and_less_mana() {
    let kicked = |field: &[&str], yes: bool| {
        let mut t = game(vec![
            with(
                costs(count("Spell", json!("mana_spent")), "{1}"),
                json!({"kicker": "{2}"}),
            ),
            mana_rock("Ruby", "{R}"),
        ])
        .field(A, field)
        .hand(A, &["Spell"])
        .start();
        let spell = t.in_hand(A, "Spell");
        t.give_priority(A);
        t.submit(Choice::Cast(spell));
        if yes {
            t.yes();
        } else {
            t.no();
        }
        t.whatever();
        t.resolve_all();
        t.life(A) - 20
    };
    let three = ["Ruby", "Ruby", "Ruby"];
    assert_eq!((kicked(&three, true), kicked(&three, false)), (3, 1));

    let change = |by: Json| {
        let tax = card(
            "Tax",
            json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": "each_player",
                "rules": [{"change_cost": by}]}}]}),
        );
        let mut t = game(vec![
            tax,
            costs(count("Spell", json!("mana_spent")), "{2}"),
            mana_rock("Ruby", "{R}"),
        ])
        .field(A, &["Ruby", "Ruby", "Ruby", "Tax"])
        .hand(A, &["Spell"])
        .start();
        t.cast_and_resolve(A, "Spell", &[]);
        t.life(A) - 20
    };
    assert_eq!(change(json!({"spells": "any", "more": "{1}"})), 3);
    assert_eq!(change(json!({"spells": "any", "by": -1})), 1);
}

/// Rule 707.10: nothing was spent on a copy of a spell, and nothing on a permanent that
/// came back or that is a copy.
#[test]
fn nothing_was_spent() {
    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let copy = aimed("Copy", json!([{"create_copy": {"of": {"target": 0}}}]));
    let archaic = with(
        creature("Archaic", 2, 2),
        json!({"cost": "{2}", "abilities": [{"triggered": {"when": {"enters": "this"},
            "do": {"effects": [gain(json!({"plus": [1, "colors_spent"]}))]}}}]}),
    );
    let cards = vec![
        twin,
        copy,
        archaic,
        blink(),
        costs(count("Spell", json!("mana_spent")), "{2}"),
        mana_rock("Ruby", "{R}"),
        mana_rock("Jet", "{B}"),
    ];
    let rocks = ["Ruby", "Jet"];
    let mut t = game(cards.clone()).field(A, &rocks).hand(A, &["Spell", "Twin"]).start();
    t.cast(A, "Spell", &[]);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Twin", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);

    let mut t = game(cards)
        .field(A, &rocks)
        .hand(A, &["Archaic", "Blink", "Copy"])
        .start();
    t.cast_and_resolve(A, "Archaic", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    let it = t.target("Archaic");
    t.cast_and_resolve(A, "Copy", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 24);
    t.cast_and_resolve(A, "Blink", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 25);
}

/// Rule 608.2h: the source of the mana may be gone, and it may have changed: what it was
/// when it made the mana counts.
#[test]
fn where_the_mana_came_from() {
    let spawn = with(
        creature("Spawn", 0, 1),
        json!({"abilities": [{"activated": {"cost": ["sacrifice_this"], "do": {"effects": [
            {"add_mana": {"mana": ["{C}"]}}]}}}]}),
    );
    let animate = free(
        "Animate",
        json!([{"modify": {"what": {"each": {"named": "Rock"}}, "gives": [{"add_type": "creature"}, {"set_pt": [1, 1]}]}}]),
    );
    let mut t = game(vec![
        spawn,
        animate,
        mana_rock("Rock", "{R}"),
        costs(count("Spell", of("creature")), "{2}"),
    ])
    .field(A, &["Spawn", "Rock"])
    .hand(A, &["Spell", "Animate"])
    .start();
    t.cast_and_resolve(A, "Animate", &[]);
    t.cast(A, "Spell", &[]);
    assert!(!t.lives("Spawn"));
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

/// "Mana spent on that spell", also when the spell was countered or its controller
/// changed.
#[test]
fn the_mana_of_another_spell() {
    let judge = with(
        creature("Judge", 1, 1),
        json!({"abilities": [trigger(json!({"casts_spell": {"who": "any"}}),
            json!([gain(json!({"mana_spent_on": "that"}))]))]}),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![
        judge,
        no,
        costs(free("Big", json!([{"scry": 0}])), "{X}{1}"),
        mana_rock("Ruby", "{R}"),
    ])
    .field(A, &["Judge"])
    .field(B, &["Ruby", "Ruby", "Ruby"])
    .hand(A, &["No"])
    .hand(B, &["Big"])
    .start();
    t.give_priority(B);
    let big = t.in_hand(B, "Big");
    t.submit(Choice::Cast(big));
    t.submit(Choice::Number(2));
    t.whatever();
    let it = t
        .game
        .stack()
        .iter()
        .find(|s| t.game.object(s.id).is_some())
        .unwrap()
        .id;
    t.cast(A, "No", &[Target::Object(it)]);
    t.resolve_all();
    // Three for the big one, nothing for the free one.
    assert_eq!(t.life(A), 23);
}

// ---- Excess damage ----

fn sadist(what: Json) -> Json {
    with(
        creature("Sadist", 0, 9),
        json!({"abilities": [trigger(json!({"is_dealt_excess": what}), json!([gain(json!("that_much"))]))]}),
    )
}
/// Gains as much life as there was excess damage dealt to creatures of an opponent.
fn too_much() -> Json {
    sadist(json!({"what": {"all": [{"type": "creature"}, {"controller": "opponent"}]}}))
}

/// Rule 120.10: one damage from a source with deathtouch is lethal, whatever the
/// toughness is, and damage that was dealt before counts too.
#[test]
fn deathtouch_makes_it_more() {
    let bite = |keyword: &[&str], amount: i32| {
        with(
            keywords(creature("Snake", 1, 1), keyword),
            json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
                "targets": [{"what": a_creature()}],
                "effects": [{"damage": {"amount": amount, "to": {"target": 0}}}]}}}]}),
        )
    };
    let after = |snake: Json, first: bool| {
        let bolt = aimed("Bolt", json!([{"damage": {"amount": 2, "to": {"target": 0}}}]));
        let mut t = game(vec![too_much(), snake, bolt, creature("Ox", 2, 6)])
            .field(A, &["Sadist", "Snake"])
            .field(B, &["Ox"])
            .hand(A, &["Bolt"])
            .start();
        let ox = t.target("Ox");
        if first {
            t.cast_and_resolve(A, "Bolt", &[ox]);
        }
        t.give_priority(A);
        t.activate(A, "Snake", &[ox]);
        t.resolve_all();
        t.life(A) - 20
    };
    assert_eq!(after(bite(&["deathtouch"], 4), false), 3);
    assert_eq!(after(bite(&["deathtouch"], 1), false), 0);
    assert_eq!(after(bite(&[], 7), false), 1);
    assert_eq!(after(bite(&[], 7), true), 3);
    assert_eq!(after(bite(&["deathtouch"], 4), true), 3);
}

/// Combat damage from several creatures is dealt at the same time, so the excess is
/// counted once for all of them together, and one source with deathtouch is enough to
/// make the first damage lethal.
#[test]
fn excess_from_several() {
    let fight = |blockers: &[&str]| {
        let mut t = game(vec![
            too_much(),
            creature("Wolf", 3, 3),
            creature("Dog", 3, 3),
            keywords(creature("Snake", 1, 1), &["deathtouch"]),
            creature("Ox", 1, 4),
        ])
        .field(A, blockers)
        .field(B, &["Ox"])
        .hand(A, &["Sadist"])
        .start();
        t.cast_and_resolve(A, "Sadist", &[]);
        t.go_to_turn(2, Step::BeginCombat);
        t.go_to_attackers();
        t.attack_what(Target::Player(A), &["Ox"]);
        t.go_to_blockers();
        let pairs: Vec<_> = blockers.iter().map(|b| (*b, "Ox")).collect();
        t.block(&pairs);
        t.to(Step::EndCombat);
        t.resolve_all();
        t.life(A) - 20
    };
    assert_eq!(fight(&["Wolf"]), 0);
    assert_eq!(fight(&["Wolf", "Dog"]), 2);
    assert_eq!(fight(&["Snake", "Wolf"]), 3);
    assert_eq!(fight(&["Snake"]), 0);
}

/// Rule 120.10: for a planeswalker it is the loyalty that counts, deathtouch changes
/// nothing, and for a planeswalker that is also a creature the greater one of both.
#[test]
fn excess_on_a_planeswalker() {
    let hit = |creature: bool, touch: bool| {
        let list: &[&str] = if touch { &["deathtouch"] } else { &[] };
        let mut ann = json!({"types": ["planeswalker"], "loyalty": 3, "abilities": []});
        if creature {
            ann = json!({"types": ["planeswalker", "creature"], "loyalty": 3, "power": 1, "toughness": 1});
        }
        let snake = with(
            keywords(self::creature("Snake", 1, 1), list),
            json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
                "targets": [{"what": {"permanent": {"controller": "opponent"}}}],
                "effects": [{"damage": {"amount": 5, "to": {"target": 0}}}]}}}]}),
        );
        let mut t = game(vec![sadist(json!({"what": "any"})), snake, card("Ann", ann)])
            .field(A, &["Sadist", "Snake"])
            .field(B, &["Ann"])
            .start();
        let ann = t.target("Ann");
        t.activate(A, "Snake", &[ann]);
        t.resolve_all();
        t.life(A) - 20
    };
    assert_eq!((hit(false, false), hit(false, true)), (2, 2));
    assert_eq!((hit(true, false), hit(true, true)), (4, 4));
}

/// Rule 120.3d: -1/-1 counters are damage as well, and prevented damage is none.
#[test]
fn excess_with_wither_and_shields() {
    let snake = |list: &[&str]| {
        with(
            keywords(creature("Snake", 1, 1), list),
            json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
                "targets": [{"what": a_creature()}],
                "effects": [{"damage": {"amount": 5, "to": {"target": 0}}}]}}}]}),
        )
    };
    let shield = aimed(
        "Shield",
        json!([{"prevent_damage": {"to": {"target": 0}, "amount": 2}}]),
    );
    let after = |list: &[&str], shielded: bool| {
        let mut t = game(vec![too_much(), snake(list), shield.clone(), creature("Ox", 2, 3)])
            .field(A, &["Sadist", "Snake"])
            .field(B, &["Ox"])
            .hand(A, &["Shield"])
            .start();
        let ox = t.target("Ox");
        if shielded {
            t.cast_and_resolve(A, "Shield", &[ox]);
        }
        t.give_priority(A);
        t.activate(A, "Snake", &[ox]);
        t.resolve_all();
        t.life(A) - 20
    };
    assert_eq!((after(&[], false), after(&[], true)), (2, 0));
    assert_eq!((after(&["wither"], false), after(&["infect"], true)), (2, 0));
}

/// "Where X is the excess damage dealt this way": also for a creature that is gone.
#[test]
fn the_excess_of_this_effect() {
    let spill = |to: Json| {
        instant(
            "Spill",
            &[a_creature()],
            json!([
                {"damage": {"amount": 5, "to": to}},
                {"damage": {"amount": {"excess_on": to}, "to": {"controller_of": {"target": 0}}}}
            ]),
        )
    };
    let mut t = game(vec![
        spill(json!({"target": 0})),
        creature("Ox", 2, 3),
        keywords(creature("Rock", 2, 3), &["indestructible"]),
        with(
            creature("Imp", 1, 1),
            json!({"keywords": [{"protection": {"type": "instant"}}]}),
        ),
    ])
    .field(B, &["Ox", "Rock"])
    .hand(A, &["Spill", "Spill", "Spill"])
    .start();
    let (ox, rock) = (t.target("Ox"), t.target("Rock"));
    t.cast_and_resolve(A, "Spill", &[ox]);
    assert_eq!(t.life(B), 18);
    t.cast_and_resolve(A, "Spill", &[rock]);
    assert_eq!(t.life(B), 16);
    // It was already dealt more than lethal damage, so now all of it is too much.
    t.cast_and_resolve(A, "Spill", &[rock]);
    assert_eq!(t.life(B), 11);
}

// ---- Created tokens ----

fn raiser(who: Json) -> Json {
    with(
        creature("Raiser", 1, 1),
        json!({"abilities": [trigger(json!({"creates": who}), json!([gain(json!(1))]))]}),
    )
}

/// Rule 614.1: "whenever you create a token" sees what is really created: twice as many
/// with a doubled effect, none if a rule makes it none, copies too, and only the one
/// player who creates them.
#[test]
fn every_token_that_is_created() {
    let twice = card(
        "Twice",
        json!({"types": ["enchantment"], "abilities": [{"change_tokens": {"times": 2}}]}),
    );
    let cards = vec![
        raiser(json!({})),
        twice,
        token(creature("Imp", 1, 1)),
        free("Imps", json!([{"create_token": {"token": "Imp", "count": 2}}])),
        free(
            "Gift",
            json!([{"create_token": {"token": "Imp", "count": 2, "who": "each_opponent"}}]),
        ),
        aimed("Copy", json!([{"create_copy": {"of": {"target": 0}}}])),
        steal(),
        blink(),
    ];
    let mut t = game(cards)
        .field(A, &["Raiser", "Twice"])
        .hand(A, &["Imps", "Gift", "Copy", "Blink", "Steal"])
        .hand(B, &["Imps"])
        .start();
    let mut last = 20;
    let mut more = |t: &mut Table, p: PlayerId, name: &str, targets: &[Target]| {
        t.cast_and_resolve(p, name, targets);
        t.resolve_all();
        let was = std::mem::replace(&mut last, t.life(A));
        last - was
    };
    assert_eq!(more(&mut t, A, "Imps", &[]), 4);
    assert_eq!(more(&mut t, A, "Gift", &[]), 0);
    assert_eq!(more(&mut t, B, "Imps", &[]), 0);
    let theirs = t
        .all_on_field("Imp")
        .into_iter()
        .find(|id| t.game.controller(*id) == Some(B));
    let theirs = Target::Object(theirs.unwrap());
    // To take a token or to put a card onto the battlefield is not to create one.
    assert_eq!(more(&mut t, A, "Steal", &[theirs]), 0);
    let raiser = t.target("Raiser");
    assert_eq!(more(&mut t, A, "Blink", &[raiser]), 0);
    // The copies were not there before, so they don't see themselves created ... but the
    // tokens are created, and the ability of a permanent sees what enters with it.
    let raiser = t.target("Raiser");
    assert_eq!(more(&mut t, A, "Copy", &[raiser]), 2 * 3);
}

// ---- The party ----

/// Rule 700.8: only creatures on the battlefield that this player controls now, with the
/// types that they have now. A changeling can take any open place, but only one.
#[test]
fn who_is_in_the_party() {
    let cards = vec![
        count("Party", json!({"party": "you"})),
        steal(),
        a(&["Cleric"], "Priest"),
        a(&["Cleric", "Rogue"], "Thief"),
        with(creature("Shape", 1, 1), json!({"keywords": ["changeling"]})),
        a(&["Bear"], "Bear"),
        with(
            card("Banner", json!({"types": ["artifact"], "subtypes": ["Wizard"]})),
            json!({}),
        ),
        free(
            "Blind",
            json!([{"modify": {"what": {"each": {"type": "creature"}}, "gives": ["lose_all_abilities"]}}]),
        ),
    ];
    let party = |field: &[&str]| {
        let mut t = game(cards.clone()).field(A, field).hand(A, &["Party"]).start();
        gained(&mut t, A, "Party")
    };
    assert_eq!(party(&["Priest", "Priest"]), 1);
    assert_eq!(party(&["Priest", "Thief"]), 2);
    assert_eq!(party(&["Thief", "Shape", "Priest"]), 3);
    assert_eq!(party(&["Shape", "Shape", "Shape", "Shape", "Shape"]), 4);
    assert_eq!(party(&["Shape", "Bear", "Banner"]), 1);

    let mut t = game(cards)
        .field(A, &["Priest"])
        .field(B, &["Thief", "Shape"])
        .hand(A, &["Party", "Party", "Party", "Steal", "Blind"])
        .hand(B, &["Party", "Party"])
        .start();
    assert_eq!((gained(&mut t, A, "Party"), gained(&mut t, B, "Party")), (1, 2));
    let thief = t.target("Thief");
    t.cast_and_resolve(A, "Steal", &[thief]);
    assert_eq!((gained(&mut t, A, "Party"), gained(&mut t, B, "Party")), (2, 1));
}

/// Rules 700.8, 403.3: creature spells, cards in other zones and dead creatures are not in
/// it. A creature that is a Cleric and a Wizard is a party of one, and enough of them find
/// the best places.
#[test]
fn who_is_not_in_the_party() {
    let mut cards = vec![
        count("Party", json!({"party": "you"})),
        with(a(&["Cleric"], "Priest"), json!({"keywords": ["flash"]})),
        a(&["Rogue"], "Rogue"),
        a(&["Cleric", "Wizard"], "Sage"),
        a(&["Cleric", "Rogue", "Warrior", "Wizard"], "Hero"),
        a(&["Rogue", "Warrior"], "Scout"),
        a(&["Warrior", "Wizard"], "Mage"),
    ];
    let mut s = game(cards.clone())
        .field(A, &["Rogue"])
        .hand(A, &["Priest", "Mage", "Party", "Party"])
        .commanders(A, &["Hero"]);
    s.seat(A).graveyard = vec!["Sage".into()];
    let mut t = s.start();
    t.cast(A, "Priest", &[]);
    t.cast(A, "Party", &[]);
    t.resolve();
    assert_eq!(t.life(A), 21);
    t.resolve_all();
    assert_eq!(gained(&mut t, A, "Party"), 2);
    // Every one of these has more than one place, and only one way fills the most of them.
    cards.reverse();
    let best = [
        (vec!["Sage"], 1),
        (vec!["Sage", "Priest", "Mage", "Scout"], 4),
        (vec!["Hero", "Hero", "Priest", "Priest"], 3),
        (vec!["Mage", "Sage", "Scout", "Rogue"], 4),
        (vec!["Scout", "Scout", "Scout"], 2),
    ];
    for (field, n) in best {
        let mut t = game(cards.clone()).field(A, &field).hand(A, &["Party"]).start();
        assert_eq!(gained(&mut t, A, "Party"), n, "{field:?}");
    }
}
