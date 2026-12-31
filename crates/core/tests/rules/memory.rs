//! What the game remembers about a turn, when things change in the meantime.

use crate::commander::kill;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: Json) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
/// An enchantment with one triggered ability; `more` adds to it.
fn when(name: &str, when: Json, more: Json, effects: Json) -> Json {
    let mut a = json!({"when": when, "do": {"effects": effects}});
    a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    card(name, json!({"types": ["enchantment"], "abilities": [{"triggered": a}]}))
}
fn wrath() -> Json {
    instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]))
}
/// Gains control of any permanent.
fn take() -> Json {
    instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}
/// "{0}: You gain N life. Activate only once each turn."
fn daily(n: i32) -> Json {
    json!({"activated": {"cost": [], "once_per_turn": true, "do": {"effects": gain(json!(n))}}})
}
/// An Aura that gives an ability.
fn lesson(name: &str, ability: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
               "abilities": [{"static": {"affects": "host", "gives": [{"add_ability": ability}]}}]}),
    )
}
fn break_it() -> Json {
    instant(
        "Break",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}

// ---- Once each turn ----

/// Rule 602.5b: the limit belongs to the object, whoever controls it now.
#[test]
fn a_used_ability_stays_used_for_the_next_controller() {
    let shrine = card("Shrine", json!({"types": ["artifact"], "abilities": [daily(1)]}));
    let mut t = game(vec![shrine, take()])
        .field(A, &["Shrine"])
        .hand(B, &["Take"])
        .start();
    t.activate(A, "Shrine", &[]);
    t.resolve_all();
    t.cast_and_resolve(B, "Take", &[t.target("Shrine")]);
    t.give_priority(B);
    assert!(t.activations("Shrine").is_empty());
    t.go_to_turn(2, Step::Upkeep);
    t.activate(B, "Shrine", &[]);
}

/// Rule 602.5c: the limit belongs to one ability. It stays used up when another
/// ability of the creature goes away, and says nothing about a new one.
#[test]
fn a_used_ability_among_changing_ones() {
    let mut t = game(vec![
        creature("Monk", 1, 1),
        lesson("First", daily(1)),
        lesson("Second", daily(10)),
        break_it(),
    ])
    .field(A, &["Monk"])
    .hand(A, &["First", "Second", "Break", "First"])
    .start();
    let monk = t.target("Monk");
    t.cast_and_resolve(A, "First", &[monk]);
    t.cast_and_resolve(A, "Second", &[monk]);
    let both = t.activations("Monk");
    assert_eq!(both.len(), 2);
    t.submit(both[1].clone());
    t.resolve_all();
    assert_eq!(t.life(A), 30);
    t.cast_and_resolve(A, "Break", &[t.target("First")]);
    assert_eq!(t.activations("Monk").len(), 0, "the second one was used");
    t.cast_and_resolve(A, "First", &[monk]);
    t.activate(A, "Monk", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 31);
}

/// Rule 602.5c: an ability from another object is another ability, even if it
/// has the same words. If the used one goes away, the other one is still there.
#[test]
#[ignore = "engine: equal abilities count as the same one"]
fn the_same_words_from_somebody_else() {
    let cards = vec![creature("Monk", 1, 1), lesson("First", daily(1)), break_it()];
    for (gone, left) in [(0, 1), (1, 0)] {
        let mut t = game(cards.clone())
            .field(A, &["Monk"])
            .hand(A, &["First", "First", "Break"])
            .start();
        let monk = t.target("Monk");
        t.cast_and_resolve(A, "First", &[monk]);
        t.activate(A, "Monk", &[]);
        t.resolve_all();
        t.cast_and_resolve(A, "First", &[monk]);
        assert_eq!(t.activations("Monk").len(), 1);
        let lessons = t.all_on_field("First");
        t.cast_and_resolve(A, "Break", &[Target::Object(lessons[gone])]);
        assert_eq!(t.activations("Monk").len(), left, "without number {gone}");
    }
}

/// The same for a triggered ability that triggers only once each turn.
#[test]
fn a_used_trigger_among_changing_ones() {
    let once = |n: i32| json!({"triggered": {"when": {"casts_spell": {}}, "once_per_turn": true, "do": {"effects": gain(json!(n))}}});
    let mut t = game(vec![
        creature("Monk", 1, 1),
        lesson(
            "First",
            json!({"activated": {"cost": ["tap"], "do": {"effects": gain(json!(1))}}}),
        ),
        lesson("Second", once(10)),
        break_it(),
        instant("Sip", &[], json!([{"scry": 0}])),
    ])
    .field(A, &["Monk"])
    .hand(A, &["First", "Second", "Break", "Sip", "Sip"])
    .start();
    let monk = t.target("Monk");
    t.cast_and_resolve(A, "First", &[monk]);
    t.cast_and_resolve(A, "Second", &[monk]);
    t.cast_and_resolve(A, "Sip", &[]);
    assert_eq!(t.life(A), 30);
    t.cast_and_resolve(A, "Break", &[t.target("First")]);
    t.cast_and_resolve(A, "Sip", &[]);
    assert_eq!(t.life(A), 30);
}

// ---- Counting ----

/// Rules 601.2i, 707.10, 702.102b: the second spell of the turn counts spells
/// that were countered and those from other zones, but no copies.
#[test]
fn which_spells_count() {
    let knight = with(
        creature("Knight", 3, 3),
        json!({"layout": "adventure", "faces": [
            {"name": "Quest", "cost": "{0}", "types": ["instant"], "subtypes": ["Adventure"],
             "spell": {"effects": [{"scry": 0}]}}]}),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let second = when(
        "Second",
        json!({"casts_spell": {"who": "any"}}),
        json!({"nth": 2}),
        gain(json!(1)),
    );
    // The Adventure, then the creature from exile.
    let mut t = game(vec![knight.clone(), second.clone(), no.clone(), echo.clone()])
        .field(A, &["Second"])
        .hand(A, &["Knight", "Second"])
        .hand(B, &["Echo"])
        .start();
    t.cast_by(A, "Quest", "");
    let quest = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Echo", &[quest]);
    t.resolve_all();
    assert_eq!(t.life(A), 20, "one spell each, and a copy");
    t.cast_by(A, "Knight", "");
    t.resolve_all();
    assert_eq!(t.life(A), 21);

    // A countered spell was cast, also before this was there to see it.
    let mut t = game(vec![knight, second, no, echo])
        .hand(A, &["Knight", "Second", "Knight"])
        .hand(B, &["No"])
        .start();
    t.cast_by(A, "Knight", "");
    let knight = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[knight]);
    t.resolve_all();
    t.cast_and_resolve(A, "Second", &[]);
    t.cast_by(A, "Knight", "");
    t.resolve_all();
    assert_eq!(t.life(A), 20, "that was the third");
}

/// Rule 608.2h: "a creature you controlled died" looks at who controlled it
/// then, not at who owned it or who has it now.
#[test]
fn whose_creature_died() {
    let died = |name: &str, who: &str| {
        let event = json!({"dies": {"all": [{"type": "creature"}, {"controller": who}]}});
        instant(name, &[], gain(json!({"times": [10, {"happened": event}]})))
    };
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        kill(),
        take(),
        died("Mine", "you"),
        died("Theirs", "opponent"),
    ])
    .field(A, &["Wolf"])
    .field(B, &["Bear"])
    .hand(A, &["Take", "Kill", "Mine", "Theirs"])
    .start();
    let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
    t.cast_and_resolve(A, "Take", &[bear]);
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert!(t.in_graveyard(B, "Bear"));
    t.cast_and_resolve(A, "Theirs", &[]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Mine", &[]);
    assert_eq!(t.life(A), 30);
    assert!(wolf.object().is_some());
}

/// Rule 608.2h: what died is looked at as it last was on the battlefield, with
/// its counters, types and abilities of that moment.
#[test]
fn creatures_as_they_were_when_they_died() {
    let counts =
        |name: &str, what: Json| instant(name, &[], gain(json!({"times": [10, {"happened": {"dies": what}}]})));
    let animate = instant(
        "Animate",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [1, 1]}, {"add_keyword": "flying"}]}}]),
    );
    let grow = instant(
        "Grow",
        &[json!({"permanent": "any"})],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![
        card("Relic", json!({"types": ["artifact"]})),
        creature("Bear", 2, 2),
        animate,
        grow,
        wrath(),
        counts("Creatures", json!({"type": "creature"})),
        counts("Fliers", json!({"keyword": "flying"})),
        counts("Grown", json!("has_counters")),
        counts("Big", json!({"power_at_least": 3})),
    ])
    .field(A, &["Relic", "Bear"])
    .hand(A, &["Animate", "Grow", "Wrath", "Creatures", "Fliers", "Grown", "Big"])
    .start();
    t.cast_and_resolve(A, "Animate", &[t.target("Relic")]);
    t.cast_and_resolve(A, "Grow", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Wrath", &[]);
    for (name, life) in [("Creatures", 40), ("Fliers", 50), ("Grown", 60), ("Big", 70)] {
        t.cast_and_resolve(A, name, &[]);
        assert_eq!(t.life(A), life, "{name}");
    }
}

/// Rule 400.7: a creature that was dealt damage and then left and returned is
/// a new one, to which nothing has happened this turn.
#[test]
fn a_returned_creature_has_no_history() {
    let ping = instant(
        "Ping",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let finish = instant(
        "Finish",
        &[json!({"permanent": {"this_turn": {"is_dealt_damage": {"type": "creature"}}}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![
        ping,
        blink,
        finish,
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(B, &["Bear", "Wolf"])
    .hand(A, &["Ping", "Ping", "Blink", "Finish"])
    .start();
    assert!(!t.castable("Finish"));
    t.cast_and_resolve(A, "Ping", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Ping", &[t.target("Wolf")]);
    t.cast_and_resolve(A, "Blink", &[t.target("Bear")]);
    let hand: Vec<ObjectId> = t.game.player(A).hand.clone();
    let card = *hand.iter().find(|id| t.game.name(**id) == "Finish").unwrap();
    t.give_priority(A);
    t.submit(Choice::Cast(card));
    assert_eq!(t.options(), [Choice::Target(t.target("Wolf"))]);
}

/// Rules 603.4, 608.2h: "if a creature died this turn" is still true when the
/// creature died after the ability triggered, but it has to be true then too.
#[test]
fn an_intervening_if_about_this_turn() {
    let ghoul = when(
        "Ghoul",
        json!({"step_begins": {"step": "end", "whose": "any"}}),
        json!({"if": {"at_least": [{"happened": {"dies": {"type": "creature"}}}, 1]}}),
        gain(json!(1)),
    );
    for (step, life) in [(Step::PostcombatMain, 21), (Step::End, 20)] {
        let mut t = game(vec![ghoul.clone(), kill(), creature("Bear", 2, 2)])
            .field(A, &["Ghoul", "Bear"])
            .hand(A, &["Kill"])
            .start();
        t.to(step);
        t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.life(A), life, "killed in {step:?}");
    }
}

// ---- One or more ----

/// Rules 603.2c, 603.10a: "whenever one or more creatures die" sees everything
/// that dies together, also the creature that has the ability, and is asked
/// once for each creature with such an ability.
#[test]
fn one_or_more_while_everything_dies() {
    let ghoul = |name: &str, n: i32| {
        with(
            creature(name, 1, 1),
            json!({"abilities": [{"triggered": {
                "when": {"dies": {"type": "creature"}}, "one_or_more": true,
                "do": {"effects": gain(json!({"times": [n, "that_much"]}))}}}]}),
        )
    };
    let mut t = game(vec![
        ghoul("Ghoul", 1),
        ghoul("Ghast", 10),
        wrath(),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Ghoul", "Bear"])
    .field(B, &["Ghast", "Bear", "Bear"])
    .hand(A, &["Wrath"])
    .start();
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!((t.life(A), t.life(B)), (25, 70));
}

/// Rules 510.4, 603.2c: first-strike damage and regular damage are two events,
/// so the ability triggers twice for a creature with double strike.
#[test]
fn one_or_more_in_both_damage_steps() {
    let drum = when(
        "Drum",
        json!({"deals_damage": {"source": {"controller": "you"}, "to": "player", "combat_only": true}}),
        json!({"one_or_more": true}),
        gain(json!(1)),
    );
    let mut t = game(vec![
        drum,
        keywords(creature("Twice", 1, 1), &["double_strike"]),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Drum", "Twice", "Bear", "Wolf"])
    .start();
    t.attack(&["Twice", "Bear", "Wolf"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (22, 13));
}

/// Rule 603.2c: the parts of one effect that follow each other are separate
/// events.
#[test]
fn one_or_more_twice_in_one_spell() {
    let twice = instant(
        "Twice",
        &[a_creature(), a_creature()],
        json!([{"destroy": {"target": 0}}, {"destroy": {"target": 1}}]),
    );
    let mourn = when(
        "Mourn",
        json!({"dies": {"type": "creature"}}),
        json!({"one_or_more": true}),
        gain(json!(1)),
    );
    let mut t = game(vec![twice, mourn, creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .field(A, &["Mourn", "Bear", "Wolf"])
        .hand(A, &["Twice"])
        .start();
    t.cast_and_resolve(A, "Twice", &[t.target("Bear"), t.target("Wolf")]);
    assert_eq!(t.life(A), 22);
}

// ---- Outside the battlefield ----

/// Rules 707.10, 603.2: "when you cast this spell, copy it" makes one copy, as
/// the copy is not cast.
#[test]
fn a_spell_that_copies_itself() {
    let storm = with(
        instant("Storm", &[], gain(json!(1))),
        json!({"abilities": [{"triggered": {
            "when": {"casts_spell": {"what": "this"}}, "from": "stack",
            "do": {"effects": [{"copy_spell": {"what": "this", "count": 2}}]}}}]}),
    );
    let mut t = game(vec![storm]).hand(A, &["Storm"]).start();
    t.cast_and_resolve(A, "Storm", &[]);
    assert_eq!(t.life(A), 23);
    assert!(t.in_graveyard(A, "Storm"));
}

/// Rule 700.13: a crime is about who controls the target now. In a graveyard
/// it is about whose graveyard it is.
#[test]
fn crimes_after_a_theft() {
    let law = when("Law", json!({"commits_crime": "you"}), json!({}), gain(json!(1)));
    let poke = instant("Poke", &[json!({"permanent": "any"})], json!([{"tap": {"target": 0}}]));
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![
        law,
        poke,
        no,
        take(),
        creature("Bear", 2, 2),
        instant("Sip", &[], gain(json!(0))),
    ])
    .field(A, &["Law", "Bear"])
    .hand(A, &["Poke", "Poke", "Take", "No", "No", "Sip"])
    .hand(B, &["Take", "Sip"])
    .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Poke", &[bear]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(B, "Take", &[bear]);
    t.cast_and_resolve(A, "Poke", &[bear]);
    assert_eq!(t.life(A), 21, "B controls it now");
    t.cast_and_resolve(A, "Take", &[bear]);
    assert_eq!(t.life(A), 22);
    t.cast(A, "Sip", &[]);
    let mine = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "No", &[mine]);
    assert_eq!(t.life(A), 22, "their own spell");
    t.cast(B, "Sip", &[]);
    let theirs = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "No", &[theirs]);
    assert_eq!(t.life(A), 23);
}
