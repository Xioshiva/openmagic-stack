//! Permanents that become copies for a while, mixed with older rules.

use crate::commander::{kill, legend};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
/// The first target becomes a copy of the second one.
fn shape(until: &str) -> Json {
    instant(
        "Shape",
        &[json!({"permanent": "any"}), json!({"permanent": "any"})],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": until}}]),
    )
}
fn twin(except: Json) -> Json {
    instant(
        "Twin",
        &[a_creature()],
        json!([{"create_copy": {"of": {"target": 0}, "except": except}}]),
    )
}
fn law(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": gives}}]}),
    )
}
/// "{0}: This becomes a copy of target creature, except it has this ability."
fn shifting(cost: Json, more: Json) -> Json {
    let mut except = vec![json!("this_ability")];
    except.extend(more.as_array().unwrap().clone());
    json!({"activated": {"cost": cost, "do": {
        "targets": [{"what": a_creature()}],
        "effects": [{"become_copy": {"of": {"target": 0}, "except": except}}]}}})
}
fn uses(t: &Table, id: ObjectId) -> Vec<Choice> {
    let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if *object == id);
    t.options().iter().filter(of).cloned().collect()
}
fn chars(t: &Table, id: ObjectId) -> &Characteristics {
    t.game.characteristics(id).unwrap()
}
fn counters_on(t: &Table, id: ObjectId, kind: &str) -> u32 {
    t.game.object(id).unwrap().counters.get(kind).copied().unwrap_or(0)
}

// ---- Which copy counts, and for how long ----

/// Rules 707.3, 707.2b: a copy of something that is a copy for the turn is a
/// copy for good. What the original becomes later does not matter.
#[test]
fn a_token_of_a_shape() {
    let mut t = game(vec![
        shape("end_of_turn"),
        twin(json!([])),
        creature("Bear", 2, 2),
        creature("Giant", 6, 6),
    ])
    .field(A, &["Bear", "Giant"])
    .hand(A, &["Shape", "Twin"])
    .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Shape", &[bear, t.target("Giant")]);
    assert_eq!(t.all_on_field("Giant").len(), 2);
    t.cast_and_resolve(A, "Twin", &[bear]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.target("Bear"), t.all_on_field("Giant").len()), (bear, 2));
}

/// Rules 613.2a, 613.7: the latest copy effect counts, and when it ends the
/// one before it counts again.
#[test]
fn a_shape_on_top_of_a_shape() {
    let stay = with(shape("forever"), json!({"name": "Stay"}));
    let mut t = game(vec![
        shape("end_of_turn"),
        stay,
        creature("Bear", 2, 2),
        creature("Giant", 6, 6),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Bear", "Giant", "Wolf"])
    .hand(A, &["Shape", "Stay"])
    .start();
    let bear = t.on_field("Bear");
    let (giant, wolf) = (t.target("Giant"), t.target("Wolf"));
    t.cast_and_resolve(A, "Stay", &[Target::Object(bear), giant]);
    t.cast_and_resolve(A, "Shape", &[Target::Object(bear), wolf]);
    assert_eq!(chars(&t, bear).name, "Wolf");
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(chars(&t, bear).name, "Giant");
}

/// Rules 707.4, 614.12: becoming a copy is not entering, so nothing "enters
/// with" counters. Counters that are there stay.
#[test]
fn counters_and_shapes() {
    let hydra = with(
        creature("Hydra", 0, 0),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 3]]}}]}),
    );
    let cards = vec![
        hydra,
        shape("end_of_turn"),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ];
    let mut t = game(cards)
        .field(A, &["Bear", "Wolf"])
        .hand(A, &["Hydra", "Shape", "Shape"])
        .start();
    t.cast_and_resolve(A, "Hydra", &[]);
    let (hydra, wolf) = (t.on_field("Hydra"), t.on_field("Wolf"));
    t.cast_and_resolve(A, "Shape", &[t.target("Bear"), Target::Object(hydra)]);
    assert!(t.in_graveyard(A, "Bear"), "a Hydra without counters");
    t.cast_and_resolve(A, "Shape", &[Target::Object(hydra), Target::Object(wolf)]);
    assert_eq!(chars(&t, hydra).power, Some(6));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Hydra"), (3, 3));
}

/// Rules 704.5i, 707.4: something that becomes a planeswalker has no loyalty.
/// A planeswalker that is something else for a while keeps its loyalty.
#[test]
fn planeswalkers_and_shapes() {
    let ann = card("Ann", json!({"types": ["planeswalker"], "loyalty": 5, "abilities": []}));
    let mut t = game(vec![
        ann,
        shape("end_of_turn"),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Ann", "Bear", "Wolf"])
    .hand(A, &["Shape", "Shape"])
    .start();
    let ann = t.on_field("Ann");
    t.cast_and_resolve(A, "Shape", &[t.target("Bear"), Target::Object(ann)]);
    assert!(t.in_graveyard(A, "Bear"));
    t.cast_and_resolve(A, "Shape", &[Target::Object(ann), t.target("Wolf")]);
    assert_eq!((t.all_on_field("Wolf").len(), counters_on(&t, ann, "loyalty")), (2, 5));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.on_field("Ann"), counters_on(&t, ann, "loyalty")), (ann, 5));
}

fn flip_card(name: &str, other: &str, power: i32) -> Json {
    with(
        creature(name, 1, 1),
        json!({"layout": "flip", "faces": [
            {"name": other, "types": ["creature"], "power": power, "toughness": 4}]}),
    )
}
fn flip() -> Json {
    instant("Flip", &[a_creature()], json!([{"transform": {"target": 0}}]))
}

/// Rules 707.3, 110.5c: being flipped is a status that stays. A flipped creature
/// that becomes a copy of an unflipped flip card is what that is when flipped.
#[test]
#[ignore = "engine: being flipped does not matter for a copy"]
fn a_flipped_creature_that_becomes_a_copy() {
    let cards = vec![
        flip_card("Student", "Master", 4),
        flip_card("Novice", "Sage", 5),
        flip(),
        shape("end_of_turn"),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Student", "Novice", "Bear"])
        .hand(A, &["Flip", "Shape", "Shape"])
        .start();
    let it = t.on_field("Student");
    t.cast_and_resolve(A, "Flip", &[Target::Object(it)]);
    assert_eq!(chars(&t, it).name, "Master");
    t.cast_and_resolve(A, "Shape", &[Target::Object(it), t.target("Bear")]);
    assert_eq!(chars(&t, it).name, "Bear");
    t.cast_and_resolve(A, "Shape", &[Target::Object(it), t.target("Novice")]);
    assert_eq!(chars(&t, it).name, "Sage");
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(chars(&t, it).name, "Master");
}

/// Rules 710.2, 110.5c: something that became a copy of a flip card can be
/// flipped. It is itself again afterwards.
#[test]
#[ignore = "engine: what became a copy cannot flip"]
fn flipping_what_became_a_copy() {
    let cards = vec![
        flip_card("Student", "Master", 4),
        flip(),
        shape("end_of_turn"),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Student", "Bear"])
        .hand(A, &["Flip", "Shape"])
        .start();
    let bear = t.on_field("Bear");
    t.cast_and_resolve(A, "Shape", &[Target::Object(bear), t.target("Student")]);
    t.cast_and_resolve(A, "Flip", &[Target::Object(bear)]);
    assert_eq!(t.on_field("Master"), bear);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.on_field("Bear"), bear);
}

// ---- What others see ----

/// Rules 603.10a, 400.7: a creature dies as what it was at that moment. The
/// card in the graveyard is itself again.
#[test]
fn dying_as_somebody_else() {
    let martyr = with(
        creature("Martyr", 1, 1),
        json!({"abilities": [trigger(json!({"dies": "this"}), gain(5))]}),
    );
    let mut t = game(vec![martyr, kill(), shape("end_of_turn"), creature("Bear", 2, 2)])
        .field(A, &["Martyr", "Bear"])
        .hand(A, &["Shape", "Shape", "Kill", "Kill"])
        .start();
    let (martyr, bear) = (t.target("Martyr"), t.target("Bear"));
    t.cast_and_resolve(A, "Shape", &[bear, martyr]);
    t.cast_and_resolve(A, "Shape", &[martyr, bear]);
    // Now the Bear is a Martyr, and the Martyr is a copy of that.
    t.cast_and_resolve(A, "Kill", &[martyr]);
    assert!(t.in_graveyard(A, "Martyr"));
    assert_eq!(t.life(A), 25);
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert!(t.in_graveyard(A, "Bear"));
    assert_eq!(t.life(A), 30);
}

/// Rules 707.2, 202.3: the copy has the mana cost of the original.
#[test]
fn the_mana_value_of_a_shape() {
    let heavy = instant(
        "Heavy",
        &[json!({"permanent": {"mana_value_at_least": 5}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![
        heavy,
        kill(),
        shape("end_of_turn"),
        creature("Bear", 2, 2),
        with(creature("Giant", 6, 6), json!({"cost": "{3}{R}{R}"})),
    ])
    .field(A, &["Bear", "Giant"])
    .hand(A, &["Shape", "Kill", "Heavy"])
    .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Shape", &[bear, t.target("Giant")]);
    let giant = *t
        .all_on_field("Giant")
        .iter()
        .find(|g| Target::Object(**g) != bear)
        .unwrap();
    t.cast_and_resolve(A, "Kill", &[Target::Object(giant)]);
    assert_eq!(chars(&t, bear.object().unwrap()).colors.len(), 1);
    t.cast_and_resolve(A, "Heavy", &[bear]);
    assert!(t.in_graveyard(A, "Bear"));
}

/// Rules 506.4, 704.5m, 704.5n: an attacker that becomes a copy of an artifact
/// leaves combat, and what was attached to it falls off.
#[test]
fn a_shape_in_combat() {
    let halo = card(
        "Halo",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": []}),
    );
    let mut t = game(vec![
        halo,
        shape("end_of_turn"),
        card("Relic", json!({"types": ["artifact"]})),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Bear", "Relic", "Wolf"])
    .hand(A, &["Halo", "Shape", "Shape"])
    .start();
    let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
    t.cast_and_resolve(A, "Halo", &[bear]);
    t.attack(&["Bear", "Wolf"]);
    // A copy of another creature goes on attacking.
    t.cast_and_resolve(A, "Shape", &[wolf, bear]);
    t.cast_and_resolve(A, "Shape", &[bear, t.target("Relic")]);
    assert!(t.in_graveyard(A, "Halo"));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

/// Rules 704.5j, 101.4: everything becomes a copy of a legend at once. Each
/// player keeps one, and at end of turn they are themselves again.
#[test]
fn everything_becomes_the_queen() {
    let weave = instant(
        "Weave",
        &[a_creature()],
        json!([{"become_copy": {"what": {"each": {"type": "creature"}}, "of": {"target": 0}, "until": "end_of_turn"}}]),
    );
    let mut t = game(vec![
        weave,
        legend("Queen", 4, 4),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Elk", 1, 1),
    ])
    .field(A, &["Queen", "Bear"])
    .field(B, &["Wolf", "Elk"])
    .hand(A, &["Weave"])
    .start();
    let (bear, elk) = (t.on_field("Bear"), t.on_field("Elk"));
    t.cast(A, "Weave", &[t.target("Queen")]);
    t.resolve();
    assert_eq!(t.asked(), "keep_legend");
    t.submit(Choice::Object(bear));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("keep_legend", B));
    t.submit(Choice::Object(elk));
    assert_eq!(t.all_on_field("Queen"), [bear, elk]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.on_field("Bear"), t.on_field("Elk")), (bear, elk));
    assert!(t.in_graveyard(A, "Queen") && t.in_graveyard(B, "Wolf"));
}

/// Rules 903.3, 903.10a: a commander that is a copy of something is still the
/// commander, and what it copies is not.
#[test]
fn a_commander_in_another_shape() {
    let mut t = game(vec![
        legend("General", 2, 2),
        shape("end_of_turn"),
        creature("Titan", 5, 5),
    ])
    .commanders(A, &["General"])
    .field(A, &["Titan"])
    .hand(A, &["Shape"])
    .start();
    t.cast_commander(A, "General");
    t.resolve_all();
    let (general, titan) = (t.on_field("General"), t.on_field("Titan"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Shape", &[Target::Object(general), Target::Object(titan)]);
    t.go_to_attackers();
    for attacker in [general, titan] {
        let defender = Target::Player(B);
        t.submit(Choice::Attack { attacker, defender });
    }
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), &t.game.commanders()[0].damage[..]), (10, &[0, 5][..]));
}

// ---- Exceptions ----

/// Rule 707.9d: "except it's a 4/4 black Zombie" leaves out the abilities that
/// define these things on the original.
#[test]
#[ignore = "engine: abilities that define power and toughness are copied and win"]
fn exceptions_beat_what_the_original_defines() {
    let horde = with(
        creature("Horde", 0, 0),
        json!({"colors": ["G"], "abilities": [
            {"static": {"affects": "this", "gives": [{"define_pt": [{"count": {"type": "creature"}}, {"count": {"type": "creature"}}]}]}},
            {"static": {"affects": "this", "gives": ["every_creature_type"]}}
        ]}),
    );
    let except = json!([{"set_pt": [4, 4]}, {"set_creature_types": ["Zombie"]}, {"set_colors": ["B"]}]);
    let mut t = game(vec![horde, twin(except)])
        .field(A, &["Horde"])
        .hand(A, &["Twin"])
        .start();
    let horde = t.target("Horde");
    t.cast_and_resolve(A, "Twin", &[horde]);
    let copy = *t
        .all_on_field("Horde")
        .iter()
        .find(|h| Target::Object(**h) != horde)
        .unwrap();
    let c = chars(&t, copy);
    assert_eq!((c.power, c.toughness), (Some(4), Some(4)));
    assert!(c.is_a("Zombie") && !c.is_a("Elf"));
}

/// Rules 707.9a, 707.9b: an exception that adds something leaves the rest,
/// also abilities that define other things.
#[test]
fn exceptions_leave_the_rest() {
    let horde = with(
        creature("Horde", 0, 0),
        json!({"subtypes": ["Orc"], "abilities": [
            {"static": {"affects": "this", "gives": [{"define_pt": [{"count": {"type": "creature"}}, {"count": {"type": "creature"}}]}]}}
        ]}),
    );
    let except = json!([{"add_keyword": "flying"}, {"add_type": "artifact"}, {"add_subtype": "Zombie"}]);
    let mut t = game(vec![horde, twin(except)])
        .field(A, &["Horde"])
        .hand(A, &["Twin"])
        .start();
    let horde = t.target("Horde");
    t.cast_and_resolve(A, "Twin", &[horde]);
    let copy = *t
        .all_on_field("Horde")
        .iter()
        .find(|h| Target::Object(**h) != horde)
        .unwrap();
    let c = chars(&t, copy);
    assert_eq!((c.power, c.toughness), (Some(2), Some(2)));
    assert!(c.is_a("Zombie") && c.is_a("Orc") && c.is(CardType::Artifact) && c.has(&Keyword::Flying));
    let c = chars(&t, horde.object().unwrap());
    assert!(!c.is(CardType::Artifact) && !c.has(&Keyword::Flying));
}

/// Rule 707.9a: "except it has this ability" is about the ability that is
/// resolving, not about another one that says the same.
#[test]
#[ignore = "engine: the first ability that says so is taken"]
fn this_ability_among_several() {
    let thief = with(
        creature("Thief", 1, 1),
        json!({"abilities": [shifting(json!([]), json!([])),
                             shifting(json!([{"pay_life": 1}]), json!([{"add_keyword": "haste"}]))]}),
    );
    let mut t = game(vec![thief, creature("Bear", 2, 2)])
        .field(A, &["Thief", "Bear"])
        .start();
    let thief = t.on_field("Thief");
    let bear = t.target("Bear");
    for life in [19, 18] {
        let last = uses(&t, thief).last().unwrap().clone();
        t.submit(last);
        t.submit(Choice::Target(bear));
        t.resolve_all();
        assert_eq!(t.life(A), life);
        assert_eq!((&*chars(&t, thief).name, uses(&t, thief).len()), ("Bear", 1));
        assert!(chars(&t, thief).has(&Keyword::Haste));
    }
}

/// Rules 707.9a, 113.7a: the ability on the stack does not depend on what its
/// source is by now. The copy has the ability, even if the source had lost it.
#[test]
#[ignore = "engine: looks for the ability on what the source is now"]
fn this_ability_after_losing_it() {
    let thief = with(
        creature("Thief", 1, 1),
        json!({"abilities": [shifting(json!([]), json!([]))]}),
    );
    let mut t = game(vec![
        thief,
        shape("end_of_turn"),
        creature("Bear", 2, 2),
        creature("Giant", 6, 6),
    ])
    .field(A, &["Thief", "Bear", "Giant"])
    .hand(A, &["Shape"])
    .start();
    let thief = t.on_field("Thief");
    t.activate(A, "Thief", &[t.target("Bear")]);
    t.cast(A, "Shape", &[Target::Object(thief), t.target("Giant")]);
    t.resolve();
    assert_eq!((&*chars(&t, thief).name, uses(&t, thief).len()), ("Giant", 0));
    t.resolve_all();
    assert_eq!((&*chars(&t, thief).name, uses(&t, thief).len()), ("Bear", 1));
}

/// Rule 707.9a: a copy of a creature that shifts has that creature's ability
/// and, as an exception, its own.
#[test]
fn a_shifter_that_copies_a_shifter() {
    let one = with(
        creature("One", 1, 1),
        json!({"abilities": [shifting(json!([]), json!([]))]}),
    );
    let two = with(
        creature("Two", 2, 2),
        json!({"abilities": [shifting(json!([{"pay_life": 1}]), json!([]))]}),
    );
    let mut t = game(vec![one, two, creature("Bear", 3, 3)])
        .field(A, &["One", "Two", "Bear"])
        .start();
    let one = t.on_field("One");
    t.activate(A, "One", &[t.target("Two")]);
    t.resolve_all();
    assert_eq!((&*chars(&t, one).name, uses(&t, one).len()), ("Two", 2));
    let two = t.all_on_field("Two").into_iter().find(|id| *id != one).unwrap();
    assert_eq!(uses(&t, two).len(), 1);
}

// ---- Layers ----

/// Rules 305.7, 613.1: a land that is a copy of another land, except it has an
/// ability, loses all of it under "nonbasic lands are Mountains".
#[test]
fn a_copied_land_under_the_moon() {
    let stage = json!({"name": "Stage", "types": ["land"], "abilities": [{"activated": {
        "cost": [],
        "do": {"targets": [{"what": {"permanent": {"type": "land"}}}],
               "effects": [{"become_copy": {"of": {"target": 0}, "except": ["this_ability"]}}]}}}]});
    let tower = json!({"name": "Tower", "types": ["land"], "abilities": [
        {"activated": {"cost": [], "do": {"effects": gain(1)}}}]});
    let mut t = game(vec![
        stage,
        tower,
        law(
            "Moon",
            json!({"type": "land"}),
            json!([{"set_land_types": ["Mountain"]}]),
        ),
        law("Fly", json!({"type": "land"}), json!([{"add_keyword": "flying"}])),
    ])
    .field(A, &["Stage", "Tower", "Fly"])
    .hand(A, &["Moon"])
    .start();
    let stage = t.on_field("Stage");
    t.activate(A, "Stage", &[t.target("Tower")]);
    t.resolve_all();
    assert_eq!((&*chars(&t, stage).name, uses(&t, stage).len()), ("Tower", 2));
    t.cast_and_resolve(A, "Moon", &[]);
    let c = chars(&t, stage);
    assert_eq!((&*c.name, uses(&t, stage).len(), c.abilities.len()), ("Tower", 0, 1));
    assert!(c.is_a("Mountain") && c.has(&Keyword::Flying));
}

/// Rules 707.4, 302.6: becoming a copy changes nothing about how long it has
/// been there. An artifact that has been there becomes a creature that can attack.
#[test]
fn a_shape_is_not_new() {
    let mut t = game(vec![
        shape("end_of_turn"),
        card("Relic", json!({"types": ["artifact"]})),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Relic"])
    .hand(A, &["Bear", "Shape"])
    .start();
    t.cast_and_resolve(A, "Bear", &[]);
    let (relic, bear) = (t.on_field("Relic"), t.on_field("Bear"));
    t.cast_and_resolve(A, "Shape", &[Target::Object(relic), Target::Object(bear)]);
    t.go_to_attackers();
    let who = |c: &Choice| match c {
        Choice::Attack { attacker, .. } => Some(*attacker),
        _ => None,
    };
    let all: Vec<ObjectId> = t.options().iter().filter_map(who).collect();
    assert_eq!(all, [relic]);
}
