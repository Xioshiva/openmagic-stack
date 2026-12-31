//! Delayed triggers that last for a turn, "repeat this process", abilities with
//! several events, and "do this only once each turn", mixed with older rules
//! (rules 603.2, 603.7, 608.2c).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn bear() -> Json {
    with(creature("Bear", 2, 2), json!({"cost": "{2}"}))
}
fn hut() -> Json {
    card("Hut", json!({"types": ["land"]}))
}
fn song() -> Json {
    does("Song", json!([]))
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn wrath() -> Json {
    does("Wrath", json!([{"destroy": {"each": {"type": "creature"}}}]))
}
fn blink() -> Json {
    instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
/// Copies a spell for the player who casts this.
fn echo() -> Json {
    instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    )
}
fn steal() -> Json {
    instant(
        "Steal",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}
/// "Whenever ... this turn, you gain a life."
fn whenever(name: &str, when: Json) -> Json {
    does(
        name,
        json!([{"later": {"when": when, "every": true, "until": "end_of_turn", "do": [gain(1)]}}]),
    )
}
fn first(t: &Table) -> Target {
    Target::Object(t.game.stack()[0].id)
}

// ---- Delayed triggers ----

/// Rules 603.7d, 707.10: one for each time. "You" is who controlled the spell or
/// the copy that made it.
#[test]
fn several_delayed_triggers() {
    let feast = whenever("Feast", json!({"casts_spell": {"who": "you"}}));
    let mut t = game(vec![feast, song(), echo()])
        .hand(A, &["Feast", "Feast", "Song"])
        .hand(B, &["Echo", "Song"])
        .start();
    t.cast(A, "Feast", &[]);
    let it = first(&t);
    t.cast_and_resolve(B, "Echo", &[it]);
    t.cast_and_resolve(A, "Feast", &[]);
    // The first one has seen the second spell.
    assert_eq!((t.life(A), t.life(B)), (21, 20));
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_and_resolve(B, "Song", &[]);
    assert_eq!((t.life(A), t.life(B)), (23, 21));
}

/// Rule 603.7b: without "whenever", two creatures that die together set it off
/// once. With it, twice.
#[test]
fn two_events_at_once() {
    let when = json!({"dies": {"type": "creature"}});
    let once = does(
        "Once",
        json!([{"later": {"when": when, "until": "end_of_turn", "do": [gain(10)]}}]),
    );
    let mut t = game(vec![
        once,
        whenever("Each", when),
        wrath(),
        bear(),
        creature("Ox", 3, 3),
    ])
    .field(A, &["Bear"])
    .field(B, &["Ox"])
    .hand(A, &["Once", "Each", "Wrath", "Bear", "Wrath"])
    .start();
    t.cast_and_resolve(A, "Once", &[]);
    t.cast_and_resolve(A, "Each", &[]);
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 32);
}

/// Rules 603.7c, 400.7: "when that creature dies this turn" follows a creature
/// that changes its controller or its looks, but not one that left and returned.
#[test]
fn that_creature_changes() {
    let mark = instant(
        "Mark",
        &[a_creature()],
        json!([{"later": {
            "when": {"moves": {"what": {"is": {"target": 0}}, "from": "battlefield", "to": "graveyard"}},
            "until": "end_of_turn", "do": [gain(5)]
        }}]),
    );
    let twin = instant(
        "Twin",
        &[a_creature(), a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities", {"set_pt": [1, 1]}]}}]),
    );
    let cards = vec![mark, twin, steal(), blink(), kill(), bear(), creature("Ox", 3, 3)];
    for (change, gained) in [("Steal", 5), ("Twin", 5), ("Blink", 0)] {
        let mut t = game(cards.clone())
            .field(B, &["Bear", "Ox"])
            .hand(A, &["Mark", change, "Kill"])
            .start();
        let (it, ox) = (t.target("Bear"), t.target("Ox"));
        t.cast_and_resolve(A, "Mark", &[it]);
        let targets = if change == "Twin" { vec![it, ox] } else { vec![it] };
        t.cast_and_resolve(A, change, &targets);
        let it = t.target("Bear");
        t.cast_and_resolve(A, "Kill", &[it]);
        assert_eq!(t.life(A) - 20, gained, "{change}");
    }
}

/// Rules 800.4a, 603.7: the delayed triggers of a player who left are gone.
#[test]
fn delayed_triggers_of_a_player_who_left() {
    let feast = whenever("Feast", json!({"casts_spell": {"who": "any"}}));
    let hurt = does(
        "Hurt",
        json!([{"later": {"when": {"casts_spell": {"who": "any"}}, "every": true, "until": "end_of_turn",
            "do": [{"damage": {"amount": 1, "to": "each_opponent"}}]}}]),
    );
    let mut t = game(vec![feast, hurt, song()])
        .players(3)
        .hand(A, &["Song"])
        .hand(B, &["Hurt"])
        .hand(C, &["Feast"])
        .start();
    t.cast_and_resolve(B, "Hurt", &[]);
    t.cast_and_resolve(C, "Feast", &[]);
    assert_eq!((t.life(A), t.life(C)), (19, 19));
    t.leave(B);
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!((t.life(A), t.life(C)), (19, 20));
}

/// Rules 603.4, 603.7b: if the "if" is not true the ability doesn't trigger, so
/// it is not used up. It is checked again on resolution.
#[test]
fn a_delayed_trigger_with_a_condition() {
    let plan = does(
        "Plan",
        json!([{"later": {
            "when": {"casts_spell": {"who": "you"}}, "until": "end_of_turn",
            "if": {"at_least": [{"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}, 1]},
            "do": [gain(5)]
        }}]),
    );
    let mut t = game(vec![plan, song(), with(bear(), json!({"cost": "{0}"})), kill()])
        .hand(A, &["Plan", "Song", "Bear", "Song", "Song"])
        .hand(B, &["Kill"])
        .start();
    t.cast_and_resolve(A, "Plan", &[]);
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.life(A), 20);
    t.cast(A, "Song", &[]);
    assert_eq!(t.game.stack().len(), 2);
    let it = t.target("Bear");
    t.cast_and_resolve(B, "Kill", &[it]);
    assert_eq!(t.life(A), 20);
    // It has triggered once.
    t.cast(A, "Song", &[]);
    assert_eq!(t.game.stack().len(), 1);
}

/// Rule 514.2: "this turn" is over with the turn, also if there is another one
/// right after it. "Until end of combat" is over sooner.
#[test]
fn how_long_they_wait() {
    let more = does("More", json!([{"extra_turn": "you"}]));
    let fight = does(
        "Fight",
        json!([{"later": {"when": {"casts_spell": {"who": "you"}}, "every": true, "until": "end_of_combat", "do": [gain(1)]}}]),
    );
    let feast = whenever("Feast", json!({"casts_spell": {"who": "you"}}));
    let mut t = game(vec![more, fight, feast, song()])
        .hand(A, &["Feast", "More", "Fight", "Song", "Song", "Song"])
        .start();
    t.cast_and_resolve(A, "Feast", &[]);
    t.cast_and_resolve(A, "More", &[]);
    t.to(Step::BeginCombat);
    t.cast_and_resolve(A, "Fight", &[]);
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!(t.life(A), 24);
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!(t.life(A), 25);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!(t.life(A), 25);
}

// ---- Abilities with several events ----

fn either(events: Json, more: Json) -> Json {
    let mut a = trigger(json!({ "any_of": events }), json!([gain(1)]));
    for (k, v) in more.as_object().unwrap() {
        a["triggered"][k] = v.clone();
    }
    card("Watch", json!({"types": ["enchantment"], "abilities": [a]}))
}

/// Rule 603.2c: one event is one trigger, although it is both of them. Two events
/// are two.
#[test]
fn an_event_that_fits_twice() {
    let golem = |name: &str, token: bool| {
        with(
            creature(name, 1, 1),
            json!({"types": ["artifact", "creature"], "token": token}),
        )
    };
    let two = does(
        "Two",
        json!([{"create_token": {"token": "Droid"}}, {"create_token": {"token": "Droid"}}]),
    );
    let events =
        json!([{"enters": {"type": "artifact"}}, {"enters": {"type": "creature"}}, {"dies": {"type": "creature"}}]);
    let mut t = game(vec![
        either(events, json!({})),
        golem("Golem", false),
        golem("Droid", true),
        two,
        kill(),
        wrath(),
    ])
    .field(A, &["Watch"])
    .hand(A, &["Golem", "Two", "Kill", "Wrath"])
    .start();
    t.cast_and_resolve(A, "Golem", &[]);
    assert_eq!(t.life(A), 21);
    let it = t.target("Golem");
    t.cast_and_resolve(A, "Kill", &[it]);
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "Two", &[]);
    assert_eq!(t.life(A), 24);
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 26);
}

/// Rules 603.2c, 603.2h: "one or more" and "only once each turn" are about the
/// whole ability, whichever event it was.
#[test]
fn limits_for_several_events() {
    let events = json!([{"enters": {"type": "creature"}}, {"dies": {"type": "creature"}}, {"gains_life": "opponent"}]);
    let life = does("Life", json!([gain(3)]));
    let cards = |more: Json| {
        vec![
            either(events.clone(), more),
            bear(),
            wrath(),
            life.clone(),
            creature("Ox", 3, 3),
        ]
    };
    let start = |more: Json| {
        game(cards(more))
            .field(A, &["Watch", "Bear", "Ox"])
            .hand(A, &["Wrath"])
            .hand(B, &["Life"])
            .start()
    };
    let mut t = start(json!({"one_or_more": true}));
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(B, "Life", &[]);
    assert_eq!(t.life(A), 22);

    let mut t = start(json!({"once_per_turn": true}));
    t.cast_and_resolve(B, "Life", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 21);
}

/// "Whenever this enters or attacks" on a copy, and on a creature that lost its
/// abilities before it attacked.
#[test]
fn enters_or_attacks() {
    let angel = with(
        keywords(creature("Angel", 3, 3), &["haste"]),
        json!({"abilities": [trigger(json!({"any_of": [{"enters": "this"}, {"attacks": "this"}]}), json!([gain(1)]))]}),
    );
    let copy = instant("Two", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let blank = instant(
        "Blank",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities", {"add_keyword": "haste"}]}}]),
    );
    let mut t = game(vec![angel, copy, blank])
        .hand(A, &["Angel", "Two", "Blank"])
        .start();
    t.cast_and_resolve(A, "Angel", &[]);
    assert_eq!(t.life(A), 21);
    let it = t.target("Angel");
    t.cast_and_resolve(A, "Two", &[it]);
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "Blank", &[it]);
    t.go_to_attackers();
    for attacker in t.all_on_field("Angel") {
        let defender = Target::Player(B);
        t.submit(Choice::Attack { attacker, defender });
    }
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

// ---- Repeat this process ----

/// Rule 608.2h: with an empty library nothing is revealed, so the last card does
/// not count again.
#[test]
fn repeating_with_an_empty_library() {
    let greed = does(
        "Greed",
        json!([{"repeat": {"do": [
            {"reveal": {"top_cards": {}}},
            {"return_to_hand": "last"},
            {"lose_life": {"amount": {"mana_value_of": "last"}}},
            {"may": {"do": ["again"]}}
        ]}}]),
    );
    let mut t = game(vec![greed, bear()])
        .library_size(A, 0)
        .on_top(A, &["Bear", "Bear"])
        .hand(A, &["Greed"])
        .start();
    t.cast(A, "Greed", &[]);
    t.resolve();
    for left in [18, 16, 16, 16] {
        assert_eq!((t.life(A), t.asked()), (left, "may".into()));
        t.yes();
    }
    t.no();
    assert_eq!((t.asked(), t.hand_size(A), t.life(A)), ("priority".into(), 2, 16));
}

/// `again` is about the innermost process, and what comes after it still happens
/// once for each time.
#[test]
fn a_process_in_a_process() {
    let maze = does(
        "Maze",
        json!([{"repeat": {"times": 2, "do": [
            {"repeat": {"do": [
                {"pick": {"from": {"cards_in": {"zone": "hand", "who": "you"}}, "what": {"type": "land"}, "up_to": true}},
                {"put_onto_battlefield": {"what": "picked", "tapped": true}},
                {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [gain(1), "again"]}}
            ]}},
            gain(10)
        ]}}]),
    );
    let mut t = game(vec![maze, hut()]).hand(A, &["Maze", "Hut", "Hut", "Hut"]).start();
    t.cast(A, "Maze", &[]);
    t.resolve();
    let pick = |t: &mut Table| {
        let c = t.options().iter().find(|c| matches!(c, Choice::Object(_))).unwrap();
        t.submit(c.clone());
    };
    pick(&mut t);
    pick(&mut t);
    t.submit(Choice::Done);
    assert_eq!(t.life(A), 32);
    pick(&mut t);
    if t.asked() != "priority" {
        t.whatever();
    }
    assert_eq!((t.life(A), t.all_on_field("Hut").len()), (43, 3));
}

/// "Clash with an opponent. If you win, repeat this process": the second clash
/// counts for the second time.
#[test]
fn repeating_a_clash() {
    let duel = instant(
        "Duel",
        &[json!({"player": "opponent"})],
        json!([{"repeat": {"do": [
            gain(1),
            {"action": {"clash": {"target": 0}}},
            {"if": {"is": {"chose": "won the clash"}, "then": ["again"]}}
        ]}}]),
    );
    let mut t = game(vec![duel, bear(), hut()])
        .on_top(A, &["Bear", "Bear", "Hut", "Bear"])
        .on_top(B, &["Hut"])
        .hand(A, &["Duel"])
        .start();
    t.cast(A, "Duel", &[Target::Player(B)]);
    t.resolve();
    while t.asked() == "may" {
        if t.player_to_act() == A {
            t.yes();
        } else {
            t.no();
        }
    }
    assert_eq!(t.life(A), 23);
}

/// Each player goes through it as often as they like, also after another left.
#[test]
fn each_player_repeats() {
    let trade = does(
        "Trade",
        json!([{"for_each": {"of": "each_player", "do": [
            {"repeat": {"do": [
                {"may": {"who": "that_player", "do": [
                    {"lose_life": {"who": "that_player", "amount": 1}},
                    {"draw": {"who": "that_player"}},
                    "again"
                ]}}
            ]}}
        ]}}]),
    );
    let mut t = game(vec![trade, bear()]).players(3).hand(A, &["Trade"]).start();
    t.cast(A, "Trade", &[]);
    t.resolve();
    for (p, n) in [(A, 2), (B, 1)] {
        for _ in 0..n {
            assert_eq!(t.player_to_act(), p);
            t.yes();
        }
        if p == B {
            t.leave(B);
        } else {
            t.no();
        }
    }
    assert_eq!((t.player_to_act(), t.asked()), (C, "may".into()));
    t.yes();
    t.yes();
    t.no();
    assert_eq!((t.life(A), t.life(C)), (18, 18));
    assert_eq!((t.hand_size(A), t.hand_size(C)), (2, 2));
}

// ---- Do this only once each turn ----

/// "Whenever another creature enters, you may gain 5 life. Do this only once each
/// turn."
fn priest(who: Json) -> Json {
    let mut done = json!({"word": "does it"});
    let mut before = json!({"what": "this", "word": "does it"});
    if who != Json::Null {
        done["who"] = who.clone();
        before["who"] = who;
    }
    let when = json!({"enters": {"all": [{"type": "creature"}, "other"]}});
    let mut a = trigger(when, json!([{"may": {"do": [{ "does": done }, gain(5)]}}]));
    a["triggered"]["if"] = json!({"not": {"at_least": [{"happened": { "does": before }}, 1]}});
    with(creature("Priest", 1, 1), json!({ "abilities": [a] }))
}

/// Rule 603.2h: who says no can still do it later in the turn. After it was done
/// the ability does not trigger, and one that waits does nothing.
#[test]
fn only_once_a_turn() {
    let two = does(
        "Two",
        json!([{"create_token": {"token": "Chick"}}, {"create_token": {"token": "Chick"}}]),
    );
    let chick = with(creature("Chick", 1, 1), json!({"token": true}));
    let cheap = with(bear(), json!({"cost": "{0}"}));
    let mut t = game(vec![priest(Json::Null), two, chick, cheap, blink()])
        .field(A, &["Priest"])
        .hand(A, &["Bear", "Two", "Bear", "Blink", "Bear", "Bear"])
        .start();
    t.cast(A, "Bear", &[]);
    t.resolve();
    t.resolve();
    t.no();
    t.cast(A, "Two", &[]);
    t.resolve();
    t.whatever(); // The order of the two.
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    t.yes();
    assert_eq!((t.life(A), t.game.stack().len()), (25, 1));
    t.resolve();
    assert_eq!((t.life(A), t.asked()), (25, "priority".into()));
    t.cast(A, "Bear", &[]);
    t.resolve();
    assert!(t.game.stack().is_empty());

    // Another Priest, or the same card as a new object (rule 400.7).
    let it = t.target("Priest");
    t.cast_and_resolve(A, "Blink", &[it]);
    t.cast(A, "Bear", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    assert_eq!(t.life(A), 30);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Bear", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    assert_eq!(t.life(A), 35);
}

/// Rule 603.2h: it depends on whether "its source's controller" did it, so another
/// player who takes control can do it in the same turn.
#[test]
fn only_once_a_turn_for_each_controller() {
    let cheap = with(bear(), json!({"cost": "{0}", "keywords": ["flash"]}));
    let mut t = game(vec![priest(json!("you")), cheap, steal()])
        .field(A, &["Priest"])
        .hand(A, &["Bear", "Bear"])
        .hand(B, &["Steal", "Bear", "Bear"])
        .start();
    let enter = |t: &mut Table, p| {
        t.cast(p, "Bear", &[]);
        t.resolve();
        let triggered = t.game.stack().len();
        if triggered == 1 {
            t.resolve();
            t.yes();
        }
        triggered
    };
    assert_eq!((enter(&mut t, A), enter(&mut t, A)), (1, 0));
    let it = t.target("Priest");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert_eq!((enter(&mut t, B), enter(&mut t, B)), (1, 0));
    assert_eq!((t.life(A), t.life(B)), (25, 25));
}
