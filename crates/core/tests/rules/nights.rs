//! Day and night, daybound and nightbound (rules 702.145, 732), mixed with older
//! rules: copies, lost abilities, face-down cards, extra and skipped turns,
//! untapping, and players who leave.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn on_creature(name: &str, effect: Json) -> Json {
    instant(name, &[a_creature()], json!([effect]))
}
fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn trick() -> Json {
    does("Trick", json!([gain(1)]))
}
fn dusk() -> Json {
    does("Dusk", json!([{"set_time": "night"}]))
}
fn dawn() -> Json {
    does("Dawn", json!([{"set_time": "day"}]))
}
/// A 2/2 by day and a 4/4 by night. More fields for both sides.
fn werewolf_with(front: Json, back: Json) -> Json {
    let wolf = json!({"name": "Wolf", "colors": ["G"], "types": ["creature"], "power": 4, "toughness": 4,
        "keywords": ["nightbound"]});
    let villager = json!({"keywords": ["daybound"], "layout": "transform", "faces": [with(wolf, back)]});
    with(with(creature("Villager", 2, 2), villager), front)
}
fn werewolf() -> Json {
    werewolf_with(json!({}), json!({}))
}
fn is_night(t: &Table) -> bool {
    t.game.time() == Some(DayTime::Night)
}
/// How many Villagers and how many Wolves are on the battlefield.
fn pack(t: &Table) -> (usize, usize) {
    (t.all_on_field("Villager").len(), t.all_on_field("Wolf").len())
}

// ---- Entering at night ----

/// Rules 702.145b, 614.12, 603.6a: it enters as a Wolf. The Villager's counters
/// and its ability for entering do not matter, those of the Wolf do.
#[test]
fn entering_at_night() {
    let front = json!({"abilities": [
        {"enters_with": {"counters": [["+1/+1", 1]]}},
        trigger(json!({"enters": "this"}), json!([gain(1)]))
    ]});
    let back = json!({"abilities": [
        {"enters_with": {"tapped": true}},
        trigger(json!({"enters": "this"}), json!([gain(10)])),
        trigger(json!({"transforms": "this"}), json!([gain(100)]))
    ]});
    let mut t = game(vec![werewolf_with(front, back), dusk()])
        .hand(A, &["Dusk", "Villager"])
        .hand(B, &["Villager"])
        .start();
    t.cast_and_resolve(A, "Dusk", &[]);
    t.cast_and_resolve(A, "Villager", &[]);
    assert_eq!((t.pt("Wolf"), t.object("Wolf").tapped, t.life(A)), ((4, 4), true, 30));
}

/// Rules 702.145b, 400.7: what leaves and returns at night enters as a Wolf, too,
/// and so does a commander.
#[test]
fn returning_at_night() {
    let blink = on_creature("Blink", json!({"exile": {"target": 0}}));
    let back = does(
        "Return",
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "any"}}}}]),
    );
    let mut t = game(vec![werewolf(), dusk(), dawn(), blink, back])
        .hand(A, &["Dusk", "Blink", "Return"])
        .hand(B, &["Dusk", "Dawn"])
        .field(A, &["Villager"])
        .commanders(B, &["Villager"])
        .start();
    t.cast_and_resolve(A, "Dusk", &[]);
    let wolf = t.target("Wolf");
    t.cast_and_resolve(A, "Blink", &[wolf]);
    assert!(t.in_exile("Villager"));
    t.cast_and_resolve(A, "Return", &[]);
    assert_eq!(pack(&t), (0, 1));
    // A cast more than one spell, so it is day again.
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(pack(&t), (1, 0));
    t.cast_and_resolve(B, "Dusk", &[]);
    t.cast_commander(B, "Villager");
    t.resolve_all();
    assert_eq!(pack(&t), (0, 2));
    t.cast_and_resolve(B, "Dawn", &[]);
    assert_eq!(pack(&t), (2, 0));
}

/// Rules 702.145f, 702.145g: an effect can put it there with the night side up.
/// By day it turns over at once. If it is neither, it becomes night.
#[test]
fn entering_with_the_night_side_up() {
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}, "transformed": true}}]),
    );
    let toss = does("Toss", json!([{"discard": {}}]));
    for day in [true, false] {
        let mut t = game(vec![werewolf(), dawn(), raise.clone(), toss.clone()])
            .hand(A, &["Dawn", "Raise", "Toss", "Villager"])
            .start();
        if day {
            t.cast_and_resolve(A, "Dawn", &[]);
        }
        t.cast(A, "Toss", &[]);
        t.resolve();
        let hand = t.game.player(A).hand.clone();
        let card = hand.into_iter().find(|c| t.game.name(*c) == "Villager").unwrap();
        t.submit(Choice::Object(card));
        let card = *t
            .game
            .player(A)
            .graveyard
            .iter()
            .find(|c| t.game.name(**c) == "Villager")
            .unwrap();
        assert_eq!(t.game.time(), day.then_some(DayTime::Day));
        t.cast_and_resolve(A, "Raise", &[Target::Object(card)]);
        assert_eq!(
            (pack(&t), is_night(&t)),
            if day { ((1, 0), false) } else { ((0, 1), true) }
        );
    }
}

/// Rules 614.12, 702.145b, 702.145c: where creatures have no abilities it enters
/// with the day side up, for it has no daybound there. As soon as it has it
/// again, it turns over.
#[test]
fn entering_at_night_without_abilities() {
    let hush = card(
        "Hush",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"type": "creature"}, "gives": ["lose_all_abilities"]}}
        ]}),
    );
    let noise = instant(
        "Noise",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![werewolf(), dusk(), hush, noise])
        .hand(A, &["Dusk", "Villager", "Noise"])
        .field(A, &["Hush"])
        .start();
    t.cast_and_resolve(A, "Dusk", &[]);
    t.cast_and_resolve(A, "Villager", &[]);
    assert_eq!(pack(&t), (1, 0));
    let hush = t.target("Hush");
    t.cast_and_resolve(A, "Noise", &[hush]);
    assert_eq!(pack(&t), (0, 1));
}

// ---- What turns over ----

/// Rules 702.145b, 702.145c, 702.145f: without daybound it neither turns over
/// as night falls nor is it kept from turning over by something else. With
/// the ability back, the time decides again.
#[test]
fn losing_daybound_for_a_turn() {
    let blank = on_creature(
        "Blank",
        json!({"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}),
    );
    let turn = on_creature("Moonlight", json!({"transform": {"target": 0}}));
    let mut t = game(vec![werewolf(), dusk(), blank, turn, trick()])
        .hand(A, &["Dusk", "Blank", "Blank", "Moonlight", "Trick"])
        .field(A, &["Villager"])
        .start();
    let it = t.target("Villager");
    t.cast_and_resolve(A, "Blank", &[it]);
    // It turns over by day, and back at the end of the turn.
    t.cast_and_resolve(A, "Moonlight", &[it]);
    assert_eq!((pack(&t), is_night(&t)), ((0, 1), false));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((pack(&t), is_night(&t)), ((1, 0), false));
    // It stays as night falls, until the end of the turn.
    t.cast_and_resolve(A, "Blank", &[it]);
    t.cast_and_resolve(A, "Dusk", &[]);
    assert_eq!((pack(&t), is_night(&t)), ((1, 0), true));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((pack(&t), is_night(&t)), ((0, 1), true));
}

/// Rule 707.8a: a token that copies a double-faced permanent has both faces and
/// the same one up. It turns over with the others.
#[test]
fn tokens_of_werewolves() {
    let twin = on_creature("Twin", json!({"create_copy": {"of": {"target": 0}}}));
    let mut t = game(vec![werewolf(), dusk(), dawn(), twin])
        .hand(A, &["Twin", "Dusk", "Twin", "Dawn"])
        .field(A, &["Villager"])
        .start();
    let first = t.on_field("Villager");
    t.cast_and_resolve(A, "Twin", &[Target::Object(first)]);
    assert_eq!(pack(&t), (2, 0));
    t.cast_and_resolve(A, "Dusk", &[]);
    assert_eq!(pack(&t), (0, 2));
    t.cast_and_resolve(A, "Twin", &[Target::Object(first)]);
    assert_eq!(pack(&t), (0, 3));
    t.cast_and_resolve(A, "Dawn", &[]);
    assert_eq!(pack(&t), (3, 0));
}

/// Rules 702.145b, 707.2, 712.10: a card with one face that is a copy of a
/// werewolf has daybound, but cannot turn over.
#[test]
fn a_card_with_one_face_as_a_werewolf() {
    let clone = with(
        creature("Clone", 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let mut t = game(vec![werewolf(), clone, dusk(), dawn()])
        .hand(A, &["Clone", "Dusk", "Clone", "Dawn"])
        .field(A, &["Villager"])
        .start();
    let copy = |t: &mut Table, name: &str| {
        t.cast(A, "Clone", &[]);
        t.resolve();
        let of = Choice::Object(t.all_on_field(name)[0]);
        t.submit(of);
        t.resolve_all();
    };
    copy(&mut t, "Villager");
    assert_eq!(pack(&t), (2, 0));
    t.cast_and_resolve(A, "Dusk", &[]);
    assert_eq!(pack(&t), (1, 1));
    copy(&mut t, "Wolf");
    assert_eq!(pack(&t), (1, 2));
    t.cast_and_resolve(A, "Dawn", &[]);
    assert_eq!(pack(&t), (2, 1));
}

/// Rules 701.27j and 712.11b: a card with a sorcery on its back that enters at night as a
/// copy of a werewolf would do so with the back up. As a spell it goes to the graveyard,
/// and from another zone it stays there. By day it enters.
#[test]
fn a_card_with_a_sorcery_on_its_back_as_a_werewolf() {
    let copy = json!({"enters_as_copy": {"of": {"named": "Villager"}, "always": true}});
    let back = json!({"name": "Back", "types": ["sorcery"], "colors": ["R"], "spell": {"effects": [gain(1)]}});
    let two_sides = json!({"abilities": [copy], "layout": "transform", "faces": [back]});
    let dead = json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}});
    let cards = vec![
        werewolf(),
        with(creature("Mirror", 0, 1), two_sides),
        with(creature("Glass", 0, 1), json!({ "abilities": [copy] })),
        dusk(),
        instant(
            "Rise",
            &[dead],
            json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
        ),
    ];
    for night in [false, true] {
        let hand = ["Glass", "Mirror", "Dusk", "Rise"];
        let mut t = game(cards.clone()).field(A, &["Villager"]).hand(A, &hand).start();
        t.cast_and_resolve(A, "Glass", &[]);
        if night {
            t.cast_and_resolve(A, "Dusk", &[]);
        }
        t.cast(A, "Mirror", &[]);
        t.resolve();
        t.whatever();
        assert_eq!(pack(&t), if night { (1, 1) } else { (3, 0) });
        assert_eq!(t.in_graveyard(A, "Mirror"), night);
        if night {
            let grave = &t.game.player(A).graveyard;
            let it = *grave.iter().find(|id| t.game.name(**id) == "Mirror").unwrap();
            t.cast_and_resolve(A, "Rise", &[Target::Object(it)]);
            assert_eq!(pack(&t), (1, 1));
            assert!(t.in_graveyard(A, "Mirror"));
        }
    }
}

/// Rules 708.2, 702.145c: a face-down card has no daybound. Turned face up at
/// night it turns over at once.
#[test]
fn a_face_down_werewolf() {
    let mut t = game(vec![
        werewolf(),
        dusk(),
        does("Hide", json!([{"manifest": {"what": {"top_cards": {}}}}])),
    ])
    .on_top(A, &["Villager"])
    .hand(A, &["Hide", "Dusk"])
    .start();
    t.cast_and_resolve(A, "Hide", &[]);
    assert_eq!(t.game.time(), None);
    t.cast_and_resolve(A, "Dusk", &[]);
    let hidden = *t.game.battlefield().last().unwrap();
    assert!(t.game.object(hidden).unwrap().face_down.is_some());
    t.give_priority(A);
    let up = t.options().iter().find(|c| matches!(c, Choice::Special { .. }));
    let up = up.expect("it can be turned face up").clone();
    t.submit(up);
    t.whatever();
    assert_eq!(pack(&t), (0, 1));
}

// ---- When it becomes day or night ----

/// Rules 702.145d, 113.6: only a permanent brings the day, no spell and no card
/// anywhere else.
#[test]
fn a_werewolf_that_never_got_there() {
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![werewolf(), no])
        .hand(A, &["Villager", "Villager"])
        .hand(B, &["No"])
        .start();
    t.cast(A, "Villager", &[]);
    assert_eq!(t.game.time(), None);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "No", &[spell]);
    assert!(t.in_graveyard(A, "Villager"));
    // Rule 732.2c: and so it does not get dark either.
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.game.time(), None);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Villager", &[]);
    assert_eq!(t.game.time(), Some(DayTime::Day));
}

/// Rule 702.145d: "any time" also means in the middle of a spell.
#[test]
fn the_day_begins_in_the_middle_of_a_spell() {
    let call = instant(
        "Call",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([
            {"put_onto_battlefield": {"what": {"target": 0}}},
            {"if": {"is": {"time": "day"}, "then": [gain(1)]}}
        ]),
    );
    let toss = does("Toss", json!([{"discard": {}}]));
    let mut t = game(vec![werewolf(), call, toss])
        .hand(A, &["Toss", "Villager", "Call"])
        .start();
    t.cast(A, "Toss", &[]);
    t.resolve();
    let hand = t.game.player(A).hand.clone();
    let card = hand.into_iter().find(|c| t.game.name(*c) == "Villager").unwrap();
    t.submit(Choice::Object(card));
    let card = *t
        .game
        .player(A)
        .graveyard
        .iter()
        .find(|c| t.game.name(**c) == "Villager")
        .unwrap();
    t.cast_and_resolve(A, "Call", &[Target::Object(card)]);
    assert_eq!((t.game.time(), t.life(A)), (Some(DayTime::Day), 21));
}

/// Rule 732.2a: what counts is the turn before and its player, also with extra
/// turns and when a turn is skipped.
#[test]
fn extra_and_skipped_turns() {
    let again = does("Again", json!([{"extra_turn": "you"}]));
    let mut t = game(vec![werewolf(), again])
        .hand(A, &["Again"])
        .field(A, &["Villager"])
        .start();
    t.cast_and_resolve(A, "Again", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.game.active_player(), is_night(&t)), (A, false));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.game.active_player(), is_night(&t)), (B, true));

    let wait = does("Wait", json!([{"skip_turn": "each_opponent"}]));
    let mut t = game(vec![werewolf(), wait])
        .hand(A, &["Wait"])
        .field(A, &["Villager"])
        .start();
    t.cast_and_resolve(A, "Wait", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.game.active_player(), is_night(&t)), (A, false));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.game.active_player(), is_night(&t)), (B, true));
}

/// Rules 732.2a, 800.4: the player whose turn it was may be gone. What they cast
/// still counts.
#[test]
fn the_player_of_the_last_turn_left() {
    for (cast, night) in [(true, false), (false, true)] {
        let mut t = game(vec![werewolf(), trick()])
            .players(3)
            .hand(A, &["Trick"])
            .hand(B, &["Trick"])
            .field(B, &["Villager"])
            .start();
        // What B casts in the turn of A never counts.
        t.cast_and_resolve(B, "Trick", &[]);
        if cast {
            t.cast_and_resolve(A, "Trick", &[]);
        }
        t.leave(A);
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!((t.game.active_player(), is_night(&t)), (B, night));
    }
}

/// Rules 732.2b, 707.10: two spells bring the day. A copy was not cast, but a
/// countered spell was.
#[test]
fn copies_and_countered_spells() {
    let mirror = instant(
        "Mirror",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let cards = vec![werewolf(), dusk(), trick(), mirror, no];
    let mut t = game(cards)
        .hand(A, &["Dusk", "Trick"])
        .hand(B, &["Mirror", "Trick", "Trick", "No"])
        .field(A, &["Villager"])
        .start();
    t.cast_and_resolve(A, "Dusk", &[]);
    t.go_to_turn(3, Step::Upkeep);
    // A casts one spell, and B copies it.
    t.cast(A, "Trick", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "Mirror", &[spell]);
    assert_eq!((t.life(A), t.life(B)), (21, 21));
    t.go_to_turn(4, Step::Upkeep);
    assert!(is_night(&t));
    // B casts two, and one of them is countered.
    t.cast(B, "Trick", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "No", &[spell]);
    assert_eq!(t.life(B), 21);
    t.go_to_turn(5, Step::Upkeep);
    assert!(!is_night(&t));
}

/// Rules 502.2, 502.3: they turn over before permanents untap. A Wolf that does
/// not untap stays tapped in the turn in which it gets dark, and untaps in the
/// turn in which the day comes.
#[test]
fn turning_over_before_untapping() {
    let lazy = json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "doesnt_untap"}]}}]});
    let tap = on_creature("Tap", json!({"tap": {"target": 0}}));
    let mut t = game(vec![werewolf_with(json!({}), lazy), tap, trick()])
        .hand(A, &["Tap"])
        .hand(B, &["Trick", "Trick"])
        .field(A, &["Villager"])
        .start();
    let it = t.target("Villager");
    t.cast_and_resolve(A, "Tap", &[it]);
    // B casts nothing in turn 2.
    t.go_to_turn(3, Step::Upkeep);
    assert!(is_night(&t) && t.object("Wolf").tapped);
    t.go_to_turn(4, Step::Upkeep);
    t.cast_and_resolve(B, "Trick", &[]);
    t.cast_and_resolve(B, "Trick", &[]);
    t.go_to_turn(5, Step::Upkeep);
    assert!(!is_night(&t) && !t.object("Villager").tapped);
}

/// Rules 702.145b, 704.3: all of them turn over at the same time. Damage stays,
/// and what is too much for the other side destroys it, but not in between.
#[test]
fn damage_and_the_dawn() {
    let hit = on_creature("Hit", json!({"damage": {"to": {"target": 0}, "amount": 3}}));
    // By day everybody gets +0/+1 for each Villager.
    let front = json!({"abilities": [{"static": {"affects": {"type": "creature"}, "gives": [{"add_pt": [0, 1]}]}}]});
    let mut t = game(vec![werewolf_with(front, json!({})), dusk(), dawn(), hit])
        .hand(A, &["Dusk", "Hit", "Hit", "Dawn"])
        .field(A, &["Villager", "Villager"])
        .start();
    t.cast_and_resolve(A, "Dusk", &[]);
    for wolf in t.all_on_field("Wolf") {
        t.cast_and_resolve(A, "Hit", &[Target::Object(wolf)]);
    }
    assert_eq!(pack(&t), (0, 2));
    t.cast_and_resolve(A, "Dawn", &[]);
    // Two Villagers are 2/4 each.
    assert_eq!(pack(&t), (2, 0));
}

/// Rules 732.1a, 603.3b: "whenever day becomes night" waits for the upkeep, and
/// an ability of the night side is there in time.
#[test]
fn the_night_side_sees_the_night_fall() {
    let back = json!({"abilities": [
        trigger(json!({"transforms": "this"}), json!([gain(1)])),
        trigger(json!({"step_begins": {"step": "upkeep"}}), json!([gain(10)]))
    ]});
    let mut t = game(vec![werewolf_with(json!({}), back)])
        .field(A, &["Villager"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    assert_eq!((is_night(&t), t.life(A)), (true, 21));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.life(A), 31);
}
