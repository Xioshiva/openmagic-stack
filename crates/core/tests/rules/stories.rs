//! Sagas, vehicles and mounts, mixed with older rules.

use crate::commander::kill;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
/// Gains 1 life in the first chapter, 10 in the second and so on.
fn saga(name: &str, chapters: u32) -> Json {
    let all = (1..=chapters).map(|n| trigger(json!({"chapter": [n]}), gain(10i32.pow(n - 1))));
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Saga"], "abilities": all.collect::<Vec<_>>()}),
    )
}
fn lore(t: &Table, id: ObjectId) -> u32 {
    let counters = &t.game.object(id).unwrap().counters;
    counters.get(counters::LORE).copied().unwrap_or(0)
}
/// Puts this many lore counters on a permanent.
fn read(n: u32) -> Json {
    instant(
        "Read",
        &[json!({"permanent": "any"})],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "lore", "count": n}}]),
    )
}
fn blink() -> Json {
    instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
fn take() -> Json {
    instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}
fn twin() -> Json {
    instant(
        "Twin",
        &[json!({"permanent": "any"})],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    )
}
fn law(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": gives}}]}),
    )
}
/// Monstrous from now on.
fn grow() -> Json {
    instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"mark": "monstrous"}], "until": "forever"}}]),
    )
}
fn cart(name: &str, power: i32, crew: u32) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": power, "toughness": 4, "keywords": [{"crew": crew}]}),
    )
}
/// Activates the only ability of a permanent and taps these creatures for it.
fn ride(t: &mut Table, name: &str, crew: &[&str]) {
    t.activate(A, name, &[]);
    for c in crew {
        let c = Choice::Object(t.on_field(c));
        t.submit(c);
    }
    if t.asked() == "pay_with" {
        t.submit(Choice::Done);
    }
    t.resolve_all();
}
fn other(t: &Table, name: &str, than: ObjectId) -> ObjectId {
    *t.all_on_field(name).iter().find(|id| **id != than).unwrap()
}

// ---- Sagas ----

/// Rule 715.3c: only a Saga with chapter abilities gets a lore counter in the
/// main phase.
#[test]
fn a_saga_without_abilities_gets_no_counter() {
    let hush = law("Hush", json!({"subtype": "Saga"}), json!(["lose_all_abilities"]));
    let mut t = game(vec![saga("Tale", 3), hush]).hand(A, &["Tale", "Hush"]).start();
    t.cast_and_resolve(A, "Tale", &[]);
    t.cast_and_resolve(A, "Hush", &[]);
    let tale = t.on_field("Tale");
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((lore(&t, tale), t.life(A)), (1, 21));
}

/// Rules 715.3c, 603.3a: whoever controls the Saga reads it on their own turn
/// and gets what the chapter gives.
#[test]
fn a_stolen_saga() {
    let mut t = game(vec![saga("Tale", 3), take()])
        .hand(A, &["Tale"])
        .hand(B, &["Take"])
        .start();
    t.cast(A, "Tale", &[]);
    t.resolve();
    // The first chapter is on the stack and stays with A.
    t.cast_and_resolve(B, "Take", &[t.target("Tale")]);
    assert_eq!((t.life(A), t.life(B)), (21, 20));
    t.go_to_turn(2, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 30));
    t.go_to_turn(4, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.life(B), t.in_graveyard(A, "Tale")), (130, true));
}

/// Rules 400.7, 715.3a: a Saga that leaves and returns begins again. The
/// chapter on the stack still happens.
#[test]
fn a_saga_that_returns() {
    let mut t = game(vec![saga("Tale", 2), blink()]).hand(A, &["Tale", "Blink"]).start();
    t.cast_and_resolve(A, "Tale", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.game.stack().len(), 1, "the last chapter");
    t.cast_and_resolve(A, "Blink", &[t.target("Tale")]);
    assert_eq!(t.life(A), 20 + 1 + 10 + 1);
    assert_eq!(lore(&t, t.on_field("Tale")), 1);
}

/// Rules 715.4, 712.11a: the last chapter exiles the Saga and returns it with
/// its back up, so there is nothing left to sacrifice.
#[test]
fn the_last_chapter_turns_the_page() {
    let back = json!([{"exile": "this"}, {"put_onto_battlefield": {"what": "last", "transformed": true}}]);
    let tale = card(
        "Tale",
        json!({"types": ["enchantment"], "subtypes": ["Saga"], "layout": "transform",
               "abilities": [trigger(json!({"chapter": [1]}), gain(1)), trigger(json!({"chapter": [2]}), back)],
               "faces": [{"name": "Hero", "types": ["enchantment", "creature"], "colors": ["G"], "power": 4, "toughness": 4}]}),
    );
    let mourner = watcher("Mourner", json!({"sacrifices": {"who": "you", "what": "any"}}));
    let mut t = game(vec![tale, mourner])
        .field(A, &["Mourner"])
        .hand(A, &["Tale"])
        .start();
    t.cast_and_resolve(A, "Tale", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.pt("Hero"), t.life(A)), ((4, 4), 21));
    assert_eq!(lore(&t, t.on_field("Hero")), 0);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!((lore(&t, t.on_field("Hero")), t.life(A)), (0, 21));
}

/// Rules 707.2, 707.5, 715.3a: a token that is a copy of a Saga begins with its
/// first chapter, however far the original is.
#[test]
fn a_copy_of_a_saga() {
    let mut t = game(vec![saga("Tale", 3), twin()]).hand(A, &["Tale", "Twin"]).start();
    t.cast_and_resolve(A, "Tale", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    let tale = t.on_field("Tale");
    assert_eq!((lore(&t, tale), t.life(A)), (2, 31));
    t.cast_and_resolve(A, "Twin", &[Target::Object(tale)]);
    let token = other(&t, "Tale", tale);
    assert_eq!((lore(&t, token), t.life(A)), (1, 32));
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!(t.life(A), 32 + 100 + 10);
    assert_eq!(t.on_field("Tale"), token);
}

/// Rules 707.4, 715.3c, 715.4: something that becomes a copy of a Saga has not
/// entered as one. A Saga that becomes a copy of a shorter one is over at once,
/// without another chapter.
#[test]
fn becoming_a_saga() {
    let shape = instant(
        "Shape",
        &[json!({"permanent": "any"}), json!({"permanent": "any"})],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "forever"}}]),
    );
    let mut t = game(vec![
        saga("Tale", 3),
        saga("Note", 2),
        shape,
        card("Relic", json!({"types": ["artifact"]})),
    ])
    .field(A, &["Relic"])
    .hand(A, &["Tale", "Shape", "Shape", "Note"])
    .start();
    t.cast_and_resolve(A, "Tale", &[]);
    let (relic, tale) = (t.on_field("Relic"), t.on_field("Tale"));
    t.cast_and_resolve(A, "Shape", &[Target::Object(relic), Target::Object(tale)]);
    assert_eq!((lore(&t, relic), t.life(A)), (0, 21));
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((lore(&t, relic), t.life(A)), (1, 21 + 10 + 1));
    t.cast_and_resolve(A, "Note", &[]);
    assert_eq!(t.life(A), 33);
    let note = t.target("Note");
    t.cast_and_resolve(A, "Shape", &[Target::Object(tale), note]);
    assert_eq!(
        (t.life(A), t.in_graveyard(A, "Tale")),
        (33, true),
        "2 counters, 2 chapters"
    );
}

/// Rules 715.2b, 715.4: chapters are read again when counters were taken away.
/// With several chapters waiting, the Saga stays until all of them are done.
#[test]
fn reading_chapters_again() {
    let mut forget = read(0);
    forget["name"] = json!("Forget");
    forget["spell"]["effects"] = json!([{"remove_counters": {"from": {"target": 0}, "kind": "lore", "count": 1}}]);
    let mut t = game(vec![saga("Tale", 3), forget, read(2), kill()])
        .hand(A, &["Tale", "Forget", "Read"])
        .start();
    t.cast_and_resolve(A, "Tale", &[]);
    let tale = t.target("Tale");
    t.cast_and_resolve(A, "Forget", &[tale]);
    assert!(t.lives("Tale"));
    t.cast_and_resolve(A, "Read", &[tale]);
    assert_eq!(t.life(A), 20 + 1 + 1 + 10);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.lives("Tale"));
    t.resolve_all();
    assert!(t.in_graveyard(A, "Tale"));
}

/// Rule 715.4: two chapters wait, and the last one resolves first. The Saga is
/// there until the other one is done as well.
#[test]
fn the_last_chapter_first() {
    let mut t = game(vec![saga("Tale", 3), read(2)]).hand(A, &["Tale", "Read"]).start();
    t.cast_and_resolve(A, "Tale", &[]);
    t.cast(A, "Read", &[t.target("Tale")]);
    t.resolve();
    while t.asked() == "order_triggers" {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert!(t.lives("Tale"));
    t.resolve();
    assert!(t.in_graveyard(A, "Tale"));
    assert_eq!(t.life(A), 131);
}

// ---- Vehicles and mounts ----

/// Rule 702.122a: a vehicle that is a creature by now can crew another one, and
/// everything that is tapped for it becomes tapped.
#[test]
fn a_vehicle_that_crews() {
    let mut t = game(vec![
        cart("Cart", 5, 2),
        cart("Ship", 7, 5),
        creature("Bear", 2, 2),
        watcher("Bell", json!({"becomes_tapped": {"type": "creature"}})),
    ])
    .field(A, &["Cart", "Ship", "Bear", "Bell"])
    .start();
    t.give_priority(A);
    assert_eq!(t.activations("Ship").len(), 0);
    ride(&mut t, "Cart", &["Bear"]);
    ride(&mut t, "Ship", &["Cart"]);
    assert_eq!(t.life(A), 22);
    t.attack(&["Ship"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 13);
}

/// Rule 302.6: a vehicle that came this turn cannot attack, crewed or not. The
/// creatures that crew it may have come this turn, too.
#[test]
fn a_new_vehicle_stays_at_home() {
    let mut t = game(vec![cart("Cart", 5, 2), creature("Bear", 2, 2)])
        .hand(A, &["Cart", "Bear"])
        .start();
    t.cast_and_resolve(A, "Cart", &[]);
    t.cast_and_resolve(A, "Bear", &[]);
    ride(&mut t, "Cart", &["Bear"]);
    assert!(t.now("Cart").is_creature());
    t.until(|t| *t.kind() == DecisionKind::DeclareAttackers || t.game.step() == Step::PostcombatMain);
    assert_eq!(t.game.step(), Step::PostcombatMain);
}

/// Rules 702.171b, 611.3a: "as long as this is saddled" and "as long as this is
/// monstrous" work for the rest of the turn, or of the game.
#[test]
fn abilities_that_ask_for_a_mark() {
    let marked = |word: &str, add: [i32; 2]| {
        json!({"static": {"affects": "this", "gives": [{"add_pt": add}],
                          "if": {"matches": ["this", {"marked": word}]}}})
    };
    let horse = with(
        creature("Horse", 3, 3),
        json!({"keywords": [{"saddle": 2}], "abilities": [marked("saddled", [5, 0]), marked("monstrous", [0, 5])]}),
    );
    let mut t = game(vec![horse, grow(), creature("Bear", 2, 2)])
        .field(A, &["Horse", "Bear"])
        .hand(A, &["Grow"])
        .start();
    ride(&mut t, "Horse", &["Bear"]);
    assert_eq!(t.pt("Horse"), (8, 3));
    t.cast_and_resolve(A, "Grow", &[t.target("Horse")]);
    assert_eq!(t.pt("Horse"), (8, 8));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Horse"), (3, 8));
}

/// Rules 707.2, 702.171b, 400.7: that a vehicle is crewed, a mount saddled or a
/// creature monstrous is not copied, and it is gone when the permanent returns.
#[test]
fn copies_are_not_saddled() {
    let horse = with(creature("Horse", 3, 3), json!({"keywords": [{"saddle": 2}]}));
    let mut t = game(vec![
        horse,
        grow(),
        twin(),
        blink(),
        cart("Cart", 5, 2),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Horse", "Cart", "Bear", "Wolf"])
    .hand(A, &["Grow", "Twin", "Twin", "Blink"])
    .start();
    let (horse, cart) = (t.on_field("Horse"), t.on_field("Cart"));
    let marks = |t: &Table, id| -> Vec<String> { t.game.characteristics(id).unwrap().marks.iter().cloned().collect() };
    ride(&mut t, "Horse", &["Bear"]);
    ride(&mut t, "Cart", &["Wolf"]);
    t.cast_and_resolve(A, "Grow", &[Target::Object(horse)]);
    assert_eq!(marks(&t, horse), ["monstrous", "saddled"]);
    t.cast_and_resolve(A, "Twin", &[Target::Object(horse)]);
    assert!(marks(&t, other(&t, "Horse", horse)).is_empty());
    t.cast_and_resolve(A, "Twin", &[Target::Object(cart)]);
    let token = other(&t, "Cart", cart);
    assert!(!t.game.characteristics(token).unwrap().is_creature());
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(marks(&t, horse), ["monstrous"]);
    t.cast_and_resolve(A, "Blink", &[Target::Object(horse)]);
    assert!(t.all_on_field("Horse").iter().all(|h| marks(&t, *h).is_empty()));
}

/// Rules 704.5n, 514.2: Equipment on a crewed vehicle falls off when the turn
/// ends. Counters stay for the next time.
#[test]
fn what_a_vehicle_carries() {
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![cart("Cart", 5, 2), sword, grow, creature("Bear", 2, 2)])
        .field(A, &["Cart", "Bear", "Sword"])
        .hand(A, &["Grow"])
        .start();
    ride(&mut t, "Cart", &["Bear"]);
    t.activate(A, "Sword", &[t.target("Cart")]);
    t.resolve_all();
    t.cast_and_resolve(A, "Grow", &[t.target("Cart")]);
    assert_eq!(t.pt("Cart"), (7, 6));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.object("Sword").attached_to, None);
    assert!(!t.now("Cart").is_creature());
    ride(&mut t, "Cart", &["Bear"]);
    assert_eq!(t.pt("Cart"), (6, 5));
}

/// Rules 702.171b, 611.2c: it stays saddled for the turn, whoever controls it
/// and whatever happens to its abilities.
#[test]
fn a_saddled_horse_changes_hands() {
    let horse = with(creature("Horse", 3, 3), json!({"keywords": [{"saddle": 2}]}));
    let count = instant("Count", &[], gain(0));
    let count = with(
        count,
        json!({"spell": {"effects": [{"gain_life": {"amount": {"count": {"marked": "saddled"}}}}]}}),
    );
    let mut t = game(vec![
        horse,
        count,
        take(),
        law("Hush", json!({"type": "creature"}), json!(["lose_all_abilities"])),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Horse", "Bear"])
    .hand(A, &["Hush", "Count", "Count"])
    .hand(B, &["Take"])
    .start();
    ride(&mut t, "Horse", &["Bear"]);
    t.cast_and_resolve(A, "Hush", &[]);
    t.cast_and_resolve(B, "Take", &[t.target("Horse")]);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 21);
    t.go_to_turn(2, Step::Upkeep);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 21);
}

/// Equipment for a creature with "whenever something else dies, you gain 1 life".
fn mourning_blade() -> Json {
    let mourn = trigger(json!({"dies": {"all": ["any", "other"]}}), gain(1));
    card(
        "Blade",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [3, 1]}, {"add_ability": mourn}]}}]}),
    )
}
fn awaken() -> Json {
    json!({"modify": {"what": {"each": {"type": "artifact"}}, "gives": [{"add_type": "creature"}, {"set_pt": [5, 5]}]}})
}

/// Rules 704.3, 704.5p, 714.4: the last chapter turns the Equipment into a creature. It
/// falls off as the Saga is sacrificed, and what it gave until then looks back at that
/// (rule 603.10a).
#[test]
fn it_falls_off_as_the_saga_ends() {
    let war = card(
        "War",
        json!({"types": ["enchantment"], "subtypes": ["Saga"], "abilities": [trigger(json!({"chapter": [1]}), json!([awaken()]))]}),
    );
    let mut t = game(vec![war, mourning_blade(), creature("Bear", 2, 2)])
        .field(A, &["Bear", "Blade"])
        .hand(A, &["War"])
        .start();
    t.activate(A, "Blade", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (5, 3));
    t.cast_and_resolve(A, "War", &[]);
    assert_eq!((t.pt("Bear"), t.pt("Blade")), ((2, 2), (5, 5)));
    assert_eq!(t.object("Blade").attached_to, None);
    assert!(t.all_on_field("War").is_empty());
    assert_eq!(t.life(A), 21);
}

/// The same with a creature that dies then.
#[test]
fn it_falls_off_as_another_dies() {
    let wake = instant(
        "Wake",
        &[a_creature()],
        json!([awaken(), {"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let mut t = game(vec![
        wake,
        mourning_blade(),
        creature("Bear", 2, 2),
        creature("Rat", 1, 1),
    ])
    .field(A, &["Bear", "Rat", "Blade"])
    .hand(A, &["Wake"])
    .start();
    t.activate(A, "Blade", &[t.target("Bear")]);
    t.resolve_all();
    t.cast_and_resolve(A, "Wake", &[t.target("Rat")]);
    assert_eq!((t.pt("Bear"), t.pt("Blade")), ((2, 2), (5, 5)));
    assert_eq!(t.life(A), 21);
}

// ---- Read ahead (rule 702.155) ----

/// A Saga with three chapters and read ahead.
fn tale() -> Json {
    keywords(saga("Tale", 3), &["read_ahead"])
}
/// Casts it and starts with this chapter.
fn start_at(t: &mut Table, p: PlayerId, chapter: u32) -> ObjectId {
    t.cast(p, "Tale", &[]);
    t.resolve();
    assert_eq!((t.player_to_act(), t.options().len()), (p, 3));
    t.submit(Choice::Number(chapter));
    t.on_field("Tale")
}
fn fade() -> Json {
    instant(
        "Fade",
        &[json!({"permanent": "any"})],
        json!([{"phase_out": {"what": {"target": 0}}}]),
    )
}

/// Rules 702.155a, 614.16: with twice as many counters it isn't where its controller wanted.
/// Only the chapter with exactly that number triggers, and past the end none does.
#[test]
fn reading_ahead_twice_as_fast() {
    let fast = card(
        "Fast",
        json!({"types": ["enchantment"], "abilities": [{"change_counters": {"on": "any", "times": 2}}]}),
    );
    for (chapter, lore_now, life) in [(1, 2, 30), (2, 4, 20)] {
        let mut t = game(vec![tale(), fast.clone()])
            .field(A, &["Fast"])
            .hand(A, &["Tale"])
            .start();
        t.to(Step::PrecombatMain);
        t.cast(A, "Tale", &[]);
        t.resolve();
        t.submit(Choice::Number(chapter));
        if lore_now < 3 {
            assert_eq!(lore(&t, t.on_field("Tale")), lore_now);
        }
        t.resolve_all();
        assert_eq!((t.life(A), t.lives("Tale")), (life, lore_now < 3));
    }
}

/// Rules 702.155a, 715.2b: it matters only this turn. Later two counters at once are two
/// chapters, as for any Saga.
#[test]
fn reading_on_in_a_later_turn() {
    let story = keywords(saga("Tale", 4), &["read_ahead"]);
    for later in [false, true] {
        let mut t = game(vec![story.clone(), read(2)]).hand(A, &["Tale", "Read"]).start();
        t.to(Step::PrecombatMain);
        t.cast(A, "Tale", &[]);
        t.resolve();
        t.submit(Choice::Number(1));
        t.resolve_all();
        if later {
            t.go_to_turn(2, Step::PrecombatMain);
        }
        let it = t.target("Tale");
        t.cast_and_resolve(A, "Read", &[it]);
        assert_eq!(t.life(A), if later { 131 } else { 121 });
    }
}

/// Rule 702.155a: a Saga that gets read ahead after it entered has begun as usual, but for
/// the rest of the turn it skips chapters, too.
#[test]
fn read_ahead_comes_later() {
    let teacher = law(
        "Teacher",
        json!({"subtype": "Saga"}),
        json!([{"add_keyword": "read_ahead"}]),
    );
    let mut t = game(vec![saga("Tale", 4), teacher, read(2)])
        .hand(A, &["Tale", "Teacher", "Read"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Tale", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Teacher", &[]);
    let it = t.target("Tale");
    t.cast_and_resolve(A, "Read", &[it]);
    assert_eq!((lore(&t, it.object().unwrap()), t.life(A)), (3, 121));
}

/// Rules 707.5, 614.12: whoever controls it as it enters chooses, also for a copy and for a
/// Saga that returns.
#[test]
fn who_reads_ahead() {
    let mimic = card(
        "Mimic",
        json!({"types": ["enchantment"], "abilities": [{"enters_as_copy": {"of": {"subtype": "Saga"}}}]}),
    );
    let mut t = game(vec![tale(), mimic, blink(), take()])
        .hand(A, &["Tale"])
        .hand(B, &["Mimic", "Blink"])
        .start();
    t.to(Step::PrecombatMain);
    let first = start_at(&mut t, A, 1);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Mimic", &[]);
    t.resolve();
    t.submit(Choice::Object(first));
    assert_eq!((t.player_to_act(), t.options().len()), (B, 3));
    t.submit(Choice::Number(2));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 30));
    t.cast(B, "Blink", &[Target::Object(first)]);
    t.resolve();
    // It returns to its owner, whoever cast the spell.
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Number(3));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (121, 30));
}

/// Rules 702.26d, 715.4: the Saga phases out while its last chapter waits. That still
/// happens, and once it is back it is over, without another chapter.
#[test]
fn a_saga_phases_out_at_its_end() {
    let mut t = game(vec![tale(), fade()]).hand(A, &["Tale", "Fade"]).start();
    t.to(Step::PrecombatMain);
    let it = start_at(&mut t, A, 3);
    t.cast(A, "Fade", &[Target::Object(it)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.game.phased_out().count()), (120, 1));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.life(A), t.game.phased_out().count()), (120, 0));
    assert!(t.in_graveyard(A, "Tale"));
}

/// Rules 702.26d, 702.155a: it phased out and in this turn, so it still entered this turn.
/// On the next turn it goes on where it was.
#[test]
fn a_saga_phases_out_and_in() {
    let tide = instant(
        "Tide",
        &[],
        json!([{"phase_out": {"what": {"each": {"has_keyword": "phasing"}}, "back": "any"}}]),
    );
    let story = keywords(saga("Tale", 5), &["read_ahead"]);
    let mut t = game(vec![story, fade(), tide, read(2)])
        .hand(A, &["Tale", "Fade", "Tide", "Read"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Tale", &[]);
    t.resolve();
    t.submit(Choice::Number(1));
    t.resolve_all();
    let it = t.target("Tale");
    t.cast_and_resolve(A, "Fade", &[it]);
    t.cast_and_resolve(A, "Tide", &[]);
    t.cast_and_resolve(A, "Read", &[it]);
    assert_eq!((lore(&t, it.object().unwrap()), t.life(A)), (3, 121));
    t.go_to_turn(3, Step::BeginCombat);
    assert_eq!((lore(&t, it.object().unwrap()), t.life(A)), (4, 1121));
}
