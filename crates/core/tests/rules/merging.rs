//! Permanents that are made of more than one card: mutate (rules 702.140, 731)
//! and meld (rules 701.42, 713).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A 5/5 with trample: "Whenever this creature mutates, you gain 1 life" and
/// "When this creature enters, you gain 10 life".
fn beast() -> Json {
    let abilities = json!([
        trigger(
            json!({"does": {"what": "this", "word": "mutates"}}),
            json!([{"gain_life": {"amount": 1}}])
        ),
        trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 10}}]))
    ]);
    let more = json!({"subtypes": ["Beast"], "cost": "{4}", "keywords": ["trample", {"mutate": "{1}"}], "abilities": abilities});
    with(creature("Beast", 5, 5), more)
}
/// A 1/1 with flying: "{0}: You gain as much life as often as this has mutated."
fn bird() -> Json {
    let gain = json!([{"gain_life": {"amount": {"times_mutated": "this"}}}]);
    let abilities = json!([{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": gain}}}]);
    let more = json!({"subtypes": ["Bird"], "cost": "{2}", "keywords": ["flying"], "abilities": abilities});
    with(creature("Bird", 1, 1), more)
}
fn table(more: Vec<Json>) -> Setup {
    let human = with(creature("Clerk", 2, 2), json!({"subtypes": ["Human"]}));
    let any = |name: &str, does: Json| instant(name, &[a_creature()], json!([does]));
    let blink = json!([
        {"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}
    ]);
    let all = vec![
        beast(),
        bird(),
        human,
        any("Axe", json!({"destroy": {"target": 0}})),
        any("Grow", json!({"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}})),
        any("Wave", json!({"return_to_hand": {"target": 0}})),
        any("Twin", json!({"create_copy": {"of": {"target": 0}}})),
        instant("Blink", &[a_creature()], blink),
        mana_rock("Rock", "{C}{C}{C}{C}"),
        watcher("Grave", json!({"dies": {"type": "creature"}})),
    ];
    game([all, more].concat()).field(A, &["Rock", "Bird"])
}
fn start(setup: Setup) -> Table {
    let mut t = setup.start();
    t.to(Step::PrecombatMain);
    t
}
fn life(t: &Table, p: PlayerId) -> i32 {
    t.game.player(p).life
}
/// Casts Beast with mutate onto this creature, which stays the same object.
fn mutate(t: &mut Table, host: &str, on_top: bool) -> ObjectId {
    let id = t.on_field(host);
    t.cast_by_at(A, "Beast", "mutate", &[Target::Object(id)]);
    t.resolve_all();
    assert_eq!(t.asked(), "merge_on_top");
    if on_top {
        t.yes()
    } else {
        t.no()
    }
    t.resolve_all();
    id
}
fn now(t: &Table, id: ObjectId) -> Characteristics {
    t.game.characteristics(id).unwrap().clone()
}
fn names(t: &Table, cards: &[ObjectId]) -> Vec<String> {
    let mut all: Vec<String> = cards.iter().map(|id| t.game.name(*id)).collect();
    all.sort();
    all
}

/// Rules 702.140c, 702.140e and 731.2b.
#[test]
fn on_top_or_under() {
    for on_top in [true, false] {
        let mut t = start(table(vec![]).hand(A, &["Grow", "Beast"]));
        let bird = t.on_field("Bird");
        t.cast_and_resolve(A, "Grow", &[Target::Object(bird)]);
        let id = mutate(&mut t, "Bird", on_top);
        // It mutated, but nothing entered.
        assert_eq!(life(&t, A), 21);
        assert_eq!(t.game.battlefield().len(), 2);
        let c = now(&t, id);
        let (name, size) = if on_top { ("Beast", 6) } else { ("Bird", 2) };
        assert_eq!((c.name.as_str(), c.power, c.toughness), (name, Some(size), Some(size)));
        assert_eq!(c.mana_value, if on_top { 4 } else { 2 });
        assert_eq!(c.subtypes.contains("Beast"), on_top);
        assert!(c.has(&Keyword::Flying) && c.has(&Keyword::Trample));
        t.activate(A, name, &[]);
        t.resolve_all();
        assert_eq!(life(&t, A), 22);
        // The bird was there all the time, so it can attack.
        t.attack(&[name]);
        t.to(Step::PostcombatMain);
        assert_eq!(life(&t, B), 20 - size);
    }
}

/// Rule 702.140a: "a non-Human creature with the same owner".
#[test]
fn what_it_can_target() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "until": "forever", "gives": ["gain_control"]}}]),
    );
    let setup = table(vec![steal])
        .field(A, &["Rock", "Bird", "Clerk"])
        .field(B, &["Bird"]);
    let mut t = start(setup.hand(A, &["Beast"]).hand(B, &["Steal"]));
    let mine = t.all_on_field("Bird")[0];
    assert_eq!(now(&t, mine).controller, A);
    t.cast_and_resolve(B, "Steal", &[Target::Object(mine)]);
    t.give_priority(A);
    let way = |c: &&Choice| matches!(c, Choice::CastAs { by, .. } if by == "mutate");
    let way = t.options().iter().find(way).unwrap().clone();
    t.submit(way);
    assert_eq!(t.options(), [Choice::Target(Target::Object(mine))]);
    t.submit(t.options()[0].clone());
    t.submit(Choice::AutoPay);
    t.resolve_all();
    t.yes();
    t.resolve_all();
    // Its controller gets what it does.
    assert_eq!(now(&t, mine).controller, B);
    assert_eq!((life(&t, A), life(&t, B)), (20, 21));
}

/// Rule 702.140b: without its target it is an ordinary creature spell.
#[test]
fn without_its_target() {
    let mut t = start(table(vec![]).hand(A, &["Beast"]).hand(B, &["Axe"]));
    let bird = t.on_field("Bird");
    t.cast_by_at(A, "Beast", "mutate", &[Target::Object(bird)]);
    t.cast(B, "Axe", &[Target::Object(bird)]);
    t.resolve_all();
    assert_eq!(life(&t, A), 30);
    assert_eq!(names(&t, t.game.battlefield()), ["Beast", "Rock"]);
}

/// Rule 731.3: one creature dies, two cards are put into the graveyard.
#[test]
fn all_cards_leave() {
    let cards = watcher(
        "Tomb",
        json!({"moves": {"what": {"type": "creature"}, "to": "graveyard"}}),
    );
    let setup = table(vec![cards])
        .field(A, &["Rock", "Bird"])
        .field(B, &["Grave", "Tomb"]);
    let mut t = start(setup.hand(A, &["Beast", "Axe"]));
    let id = mutate(&mut t, "Bird", true);
    t.cast_and_resolve(A, "Axe", &[Target::Object(id)]);
    assert_eq!(names(&t, &t.game.player(A).graveyard.clone()), ["Axe", "Beast", "Bird"]);
    assert_eq!(life(&t, B), 23);
    // Both know what they are again.
    let c = now(&t, t.game.player(A).graveyard[0]);
    assert!(!(c.has(&Keyword::Flying) && c.has(&Keyword::Trample)));
}

/// Rule 731.3c: what finds the new object finds all of them.
#[test]
fn they_come_back_apart() {
    let mut t = start(table(vec![]).hand(A, &["Beast", "Blink"]));
    let id = mutate(&mut t, "Bird", false);
    t.cast_and_resolve(A, "Blink", &[Target::Object(id)]);
    assert_eq!(names(&t, t.game.battlefield()), ["Beast", "Bird", "Rock"]);
    assert_eq!(life(&t, A), 31);

    // The same if they are exiled until something leaves, or if the creature
    // returns itself.
    let hold = json!({"triggered": {"when": {"enters": "this"}, "do": {
        "targets": [{"what": a_creature()}], "effects": [{"exile_until_leaves": {"target": 0}}]}}});
    let jail = with(creature("Jail", 1, 1), json!({"abilities": [hold]}));
    let back = json!({"triggered": {"when": {"dies": "this"}, "do": {"effects": [{"put_onto_battlefield": {"what": "this"}}]}}});
    let phoenix = with(creature("Phoenix", 1, 1), json!({"abilities": [back]}));
    let setup = table(vec![jail, phoenix]).field(A, &["Rock", "Phoenix"]);
    let mut t = start(setup.hand(A, &["Beast", "Jail", "Axe", "Axe"]));
    let id = mutate(&mut t, "Phoenix", true);
    t.cast(A, "Jail", &[]);
    t.resolve();
    t.submit(Choice::Target(Target::Object(id)));
    t.resolve_all();
    assert_eq!(names(&t, t.game.exile()), ["Beast", "Phoenix"]);
    let jail = t.on_field("Jail");
    t.cast_and_resolve(A, "Axe", &[Target::Object(jail)]);
    assert_eq!(names(&t, t.game.battlefield()), ["Beast", "Phoenix", "Rock"]);
    assert!(t.game.exile().is_empty());

    let setup = table(vec![with(
        creature("Phoenix", 1, 1),
        json!({"abilities": [json!({"triggered": {
        "when": {"dies": "this"}, "do": {"effects": [{"put_onto_battlefield": {"what": "this"}}]}}})]}),
    )]);
    let mut t = start(setup.field(A, &["Rock", "Phoenix"]).hand(A, &["Beast", "Axe"]));
    let id = mutate(&mut t, "Phoenix", true);
    t.cast_and_resolve(A, "Axe", &[Target::Object(id)]);
    assert_eq!(names(&t, t.game.battlefield()), ["Beast", "Phoenix", "Rock"]);
}

/// Rules 731.2d and 707.2: what is on top decides if it is a token, and a copy
/// has all of the abilities.
#[test]
fn tokens_and_copies() {
    for on_top in [true, false] {
        let mut t = start(table(vec![]).hand(A, &["Twin", "Wave", "Beast", "Twin", "Wave"]));
        let bird = t.on_field("Bird");
        t.cast_and_resolve(A, "Twin", &[Target::Object(bird)]);
        t.cast_and_resolve(A, "Wave", &[Target::Object(bird)]);
        let id = mutate(&mut t, "Bird", on_top);
        assert_eq!(t.game.object(id).unwrap().token, !on_top);
        let mine = |t: &Table| t.game.battlefield().to_vec();
        t.cast_and_resolve(A, "Twin", &[Target::Object(id)]);
        // Beast says something as it enters, on top or not.
        assert_eq!(life(&t, A), 31);
        let copy = mine(&t)
            .into_iter()
            .find(|x| *x != id && t.game.characteristics(*x).unwrap().is_creature());
        let c = now(&t, copy.unwrap());
        assert!(c.has(&Keyword::Flying) && c.has(&Keyword::Trample));
        assert_eq!(c.name, if on_top { "Beast" } else { "Bird" });
        // The copy has not mutated.
        let use_it = t.activations_of(copy.unwrap())[0].clone();
        t.submit(use_it);
        t.resolve_all();
        assert_eq!(life(&t, A), 31);
        // Only the card goes to the hand.
        t.cast_and_resolve(A, "Wave", &[Target::Object(id)]);
        assert_eq!(names(&t, &t.game.player(A).hand.clone()), ["Beast", "Bird"]);
    }
}

/// A copy of the spell becomes a part, too (rule 731.2a).
#[test]
fn copies_of_the_spell() {
    let fork = instant(
        "Fork",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = start(table(vec![fork]).hand(A, &["Beast", "Fork", "Axe"]));
    let bird = t.on_field("Bird");
    t.cast_by_at(A, "Beast", "mutate", &[Target::Object(bird)]);
    let spell = t.game.stack()[0].id;
    t.cast(A, "Fork", &[Target::Object(spell)]);
    t.until(|t| matches!(t.kind(), DecisionKind::MergeOnTop { .. }));
    t.yes();
    assert!(t.game.object(bird).unwrap().token);
    t.until(|t| matches!(t.kind(), DecisionKind::MergeOnTop { .. }));
    t.no();
    t.resolve_all();
    // It triggers once for the first time and twice for the second.
    assert_eq!(life(&t, A), 23);
    assert_eq!(t.game.object(bird).unwrap().made_of.len(), 3);
    t.cast_and_resolve(A, "Axe", &[Target::Object(bird)]);
    assert_eq!(
        names(&t, &t.game.player(A).graveyard.clone()),
        ["Axe", "Beast", "Bird", "Fork"]
    );
}

/// Rules 731.2e and 731.2f.
#[test]
fn face_down_parts() {
    let hidden = with(
        creature("Moth", 3, 1),
        json!({"cost": "{3}", "keywords": ["haste", {"morph": "{1}"}]}),
    );
    for on_top in [true, false] {
        let setup = table(vec![hidden.clone()]).field(A, &["Rock", "Rock"]);
        let mut t = start(setup.hand(A, &["Moth", "Beast"]));
        t.cast_by(A, "Moth", "morph");
        t.resolve_all();
        let id = *t
            .game
            .battlefield()
            .iter()
            .find(|id| t.game.object(**id).unwrap().face_down.is_some())
            .unwrap();
        t.cast_by_at(A, "Beast", "mutate", &[Target::Object(id)]);
        t.resolve_all();
        if on_top {
            t.yes()
        } else {
            t.no()
        }
        t.resolve_all();
        let c = now(&t, id);
        if on_top {
            assert_eq!(
                (c.name.as_str(), c.power, c.has(&Keyword::Haste)),
                ("Beast", Some(5), false)
            );
            assert_eq!(life(&t, A), 21);
            continue;
        }
        assert_eq!(
            (c.name.as_str(), c.power, c.has(&Keyword::Trample)),
            ("", Some(2), false)
        );
        let up = |c: &&Choice| matches!(c, Choice::Special { .. });
        let up = t.options().iter().find(up).unwrap().clone();
        t.submit(up);
        t.submit(Choice::AutoPay);
        let c = now(&t, id);
        assert_eq!((c.name.as_str(), c.power), ("Moth", Some(3)));
        assert!(c.has(&Keyword::Haste) && c.has(&Keyword::Trample));
    }
}

/// Rule 731.2i: every part with two faces turns over.
#[test]
fn parts_that_transform() {
    let wolf = json!({"name": "Villager", "layout": "transform", "types": ["creature"], "cost": "{1}", "power": 1, "toughness": 1,
        "keywords": ["vigilance"],
        "faces": [{"name": "Wolf", "types": ["creature"], "colors": ["G"], "power": 4, "toughness": 4, "keywords": ["reach"]}]});
    let turn = instant("Moon", &[a_creature()], json!([{"transform": {"target": 0}}]));
    for on_top in [true, false] {
        let setup = table(vec![wolf.clone(), turn.clone()]).field(A, &["Rock", "Villager"]);
        let mut t = start(setup.hand(A, &["Beast", "Moon", "Moon"]));
        let id = mutate(&mut t, "Villager", on_top);
        t.cast_and_resolve(A, "Moon", &[Target::Object(id)]);
        let c = now(&t, id);
        assert_eq!(c.name, if on_top { "Beast" } else { "Wolf" });
        assert!(c.has(&Keyword::Reach) && !c.has(&Keyword::Vigilance) && c.has(&Keyword::Trample));
        t.cast_and_resolve(A, "Moon", &[Target::Object(id)]);
        assert!(now(&t, id).has(&Keyword::Vigilance));
    }
}

/// Rules 903.3c and 903.9c: it is a commander as long as the commander is a
/// part of it, and only that card can go to the command zone.
#[test]
fn a_commander_in_it() {
    for home in [true, false] {
        let mut t = start(table(vec![]).commanders(A, &["Beast"]).hand(A, &["Wave"]));
        let id = mutate(&mut t, "Bird", false);
        assert!(t.game.view(A).card(id).unwrap().commander);
        t.attack(&["Bird"]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.game.commanders()[0].damage, [0, 1]);
        t.cast(A, "Wave", &[Target::Object(id)]);
        t.resolve_all();
        assert_eq!(t.asked(), "command_zone");
        if home {
            t.yes()
        } else {
            t.no()
        }
        let (hand, command) = (&t.game.player(A).hand, &t.game.player(A).command);
        assert_eq!((hand.len(), command.len()), if home { (1, 1) } else { (2, 0) });
        if home {
            assert_eq!(
                (names(&t, hand), names(&t, command)),
                (vec!["Bird".into()], vec!["Beast".to_string()])
            );
            assert!(!t.game.view(A).card(hand[0]).unwrap().commander);
        }
    }
}

/// Everybody sees what is under it, and a saved game goes on.
#[test]
fn it_can_be_seen_and_saved() {
    let mut t = start(table(vec![]).hand(A, &["Beast", "Axe"]));
    let id = mutate(&mut t, "Bird", true);
    let view = t.game.view(B);
    let card = view.card(id).unwrap();
    let under: Vec<&str> = card.under.iter().map(|c| &*t.game.db().card(*c).name).collect();
    assert_eq!(under, ["Bird"]);
    let before = now(&t, id);
    let text = serde_json::to_string(&t.game).unwrap();
    let mut back: Game = serde_json::from_str(&text).unwrap();
    back.attach_db(t.game.db().clone()).unwrap();
    t.game = back;
    assert_eq!(now(&t, id), before);
    t.cast_and_resolve(A, "Axe", &[Target::Object(id)]);
    assert_eq!(t.game.player(A).graveyard.len(), 3);
}

// ---- Meld ----

/// "{0}: If you both own and control this and a creature named Left, exile
/// them, then meld them into Whole."
fn meld_cards() -> Vec<Json> {
    let mine =
        |name: &str| json!({"all": [{"type": "creature"}, {"named": name}, {"owner": "you"}, {"controller": "you"}]});
    let both = json!({"all": [
        {"matches": ["this", {"all": [{"owner": "you"}, {"controller": "you"}]}]}, {"at_least": [{"count": mine("Left")}, 1]}]});
    let meld = json!([{"if": {"is": both, "then": [
        {"pick": {"from": {"each": mine("Left")}}},
        {"exile": {"together": ["this", "last"]}},
        {"meld": {"what": "last", "into": "Whole"}}
    ]}}]);
    let ability = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": meld}}});
    vec![
        with(creature("Left", 1, 1), json!({"cost": "{3}", "keywords": ["flying"]})),
        with(creature("Right", 2, 2), json!({"cost": "{4}", "abilities": [ability]})),
        with(
            creature("Whole", 9, 9),
            json!({"token": true, "layout": "melded", "melds": ["Left", "Right"], "cost": null, "colors": ["W"], "mana_value": 7, "keywords": ["trample"],
                "abilities": [trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 10}}]))]}),
        ),
    ]
}

/// Rules 713.5c, 713.8 and 202.3c.
#[test]
fn two_cards_become_one() {
    let setup = table(meld_cards()).field(A, &["Left", "Right"]).field(B, &["Grave"]);
    let mut t = start(setup.hand(A, &["Twin", "Axe"]));
    t.activate(A, "Right", &[]);
    t.resolve_all();
    assert_eq!(names(&t, t.game.battlefield()), ["Grave", "Whole"]);
    assert!(t.game.exile().is_empty());
    assert_eq!(life(&t, A), 30);
    let id = t.on_field("Whole");
    let c = now(&t, id);
    assert_eq!((c.power, c.mana_value, c.has(&Keyword::Flying)), (Some(9), 7, false));
    // A copy has no mana value, and no cards are behind it.
    t.cast_and_resolve(A, "Twin", &[Target::Object(id)]);
    let copy = *t.game.battlefield().last().unwrap();
    assert_eq!((now(&t, copy).name.as_str(), now(&t, copy).mana_value), ("Whole", 0));
    t.cast_and_resolve(A, "Axe", &[Target::Object(id)]);
    assert_eq!(
        names(&t, &t.game.player(A).graveyard.clone()),
        ["Axe", "Left", "Right", "Twin"]
    );
    assert_eq!(life(&t, B), 21);
}

/// Rule 713.8b: whoever exiles it says which of the two cards came last.
#[test]
fn the_last_one_of_two() {
    let last = json!({"newest": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}});
    let like = json!({"static": {"affects": "this", "gives": [{"set_pt": [{"power_of": last}, {"toughness_of": last}]}],
        "if": {"at_least": [{"count_sel": last}, 1]}}});
    let eats = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {
        "effects": [{"exile": {"target": 0}}], "targets": [{"what": {"permanent": {"type": "creature"}}}]}}});
    for name in ["Left", "Right"] {
        let eater = with(creature("Eater", 4, 4), json!({"abilities": [like, eats]}));
        let plain = with(creature("Plain", 4, 4), json!({"abilities": [eats]}));
        let cards = meld_cards().into_iter().chain([eater, plain]).collect();
        let setup = table(cards).field(A, &["Left", "Right"]).field(B, &["Eater", "Plain"]);
        let mut t = start(setup);
        t.activate(A, "Right", &[]);
        t.resolve_all();
        let whole = t.target("Whole");
        t.activate(B, "Eater", &[whole]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.asked_player()), ("last_exiled", B));
        let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
        let it = t.options().iter().find(is).cloned().unwrap();
        t.submit(it);
        assert_eq!(t.pt("Eater"), if name == "Left" { (1, 1) } else { (2, 2) });
    }
    // Nobody is asked if it is the same either way.
    let plain = with(creature("Plain", 4, 4), json!({"abilities": [eats]}));
    let setup = table(meld_cards().into_iter().chain([plain]).collect());
    let mut t = start(setup.field(A, &["Left", "Right"]).field(B, &["Plain"]));
    t.activate(A, "Right", &[]);
    t.resolve_all();
    let whole = t.target("Whole");
    t.activate(B, "Plain", &[whole]);
    t.resolve();
    assert!(t.has_priority() && t.in_exile("Left") && t.in_exile("Right"));
}

/// Rules 701.42b and 701.42c: a copy of a card is not one of the pair.
#[test]
fn what_can_not_be_melded() {
    let mut t = start(
        table(meld_cards())
            .field(A, &["Left", "Right"])
            .hand(A, &["Twin", "Wave"]),
    );
    let left = t.on_field("Left");
    t.cast_and_resolve(A, "Twin", &[Target::Object(left)]);
    t.cast_and_resolve(A, "Wave", &[Target::Object(left)]);
    t.activate(A, "Right", &[]);
    t.resolve_all();
    assert_eq!(names(&t, t.game.exile()), ["Right"]);
    assert!(t.game.battlefield().is_empty());
    assert_eq!(life(&t, A), 20);
}

/// Something can merge with a melded permanent.
#[test]
fn melded_and_mutated() {
    let setup = table(meld_cards()).field(A, &["Rock", "Left", "Right"]);
    let mut t = start(setup.hand(A, &["Beast", "Axe"]));
    t.activate(A, "Right", &[]);
    t.resolve_all();
    let id = mutate(&mut t, "Whole", true);
    let c = now(&t, id);
    assert_eq!((c.name.as_str(), c.mana_value), ("Beast", 4));
    t.cast_and_resolve(A, "Axe", &[Target::Object(id)]);
    assert_eq!(
        names(&t, &t.game.player(A).graveyard.clone()),
        ["Axe", "Beast", "Left", "Right"]
    );
}
