//! Bestow (rule 702.103) together with older rules: what kind of spell it is,
//! copies, protection, taxes, control, and when it is a creature again.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A 2/2 enchantment creature with bestow {2} that gives +2/+2.
fn satyr() -> Json {
    let grow = json!({"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}});
    with(
        creature("Satyr", 2, 2),
        json!({"types": ["enchantment", "creature"], "cost": "{4}", "colors": ["G"],
               "keywords": [{"bestow": "{2}"}], "abilities": [grow]}),
    )
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn a_spell() -> Json {
    json!({"spell": "any"})
}
/// Player A has a Bear and mana for the Satyr in hand.
fn bestowing(cards: Vec<Json>, field: &[&str], hand: &[&str], theirs: &[&str]) -> Table {
    let mut all = vec![satyr(), creature("Bear", 2, 2), kill(), mana_rock("Rock", "{C}{C}")];
    all.extend(cards);
    let field = [&["Bear", "Rock"], field].concat();
    let hand = [&["Satyr"], hand].concat();
    game(all)
        .field(A, &field)
        .hand(A, &hand)
        .hand(B, theirs)
        .library_size(A, 9)
        .library_size(B, 9)
        .start()
}
fn bestow(t: &mut Table) {
    let bear = t.target("Bear");
    t.give_priority(A);
    t.cast_by_at(A, "Satyr", "bestow", &[bear]);
}
fn is_creature(t: &Table) -> bool {
    t.now("Satyr").is_creature()
}

/// Rules 702.103b, 702.103d: it is an Aura spell and no creature spell. That
/// matters for what triggers, for what is forbidden and for costs.
#[test]
fn no_creature_spell() {
    let cast = |what: Json| json!({"casts_spell": {"who": "any", "what": what}});
    let start = |more: Json| {
        let name = more["name"].as_str().unwrap().to_string();
        bestowing(vec![more], &[&name], &[], &[])
    };
    let mut t = start(watcher("Watcher", cast(json!({"type": "creature"}))));
    bestow(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    let mut t = start(watcher("Watcher", cast(json!({"subtype": "Aura"}))));
    bestow(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let ban = json!([{"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"type": "creature"}}}]}}]);
    let t = start(enchantment("Ban", ban));
    assert_eq!(t.ways("Satyr"), [("Satyr".to_string(), "bestow".to_string())]);
    let price = |t: &Table| {
        t.game
            .view(A)
            .casting
            .iter()
            .map(|w| w.price.clone())
            .collect::<Vec<_>>()
    };
    let less = |what: Json| enchantment("Less", json!([{"change_cost": {"spells": what, "by": -1}}]));
    // The rock pays for two, so for the creature it is not enough.
    assert_eq!(price(&start(less(json!({"type": "creature"})))), ["{2}"]);
    assert_eq!(price(&start(less(json!({"subtype": "Aura"})))), ["{1}"]);
}

/// A Satyr in the graveyard and "you may cast ... spells from your graveyard".
fn from_the_graveyard(what: Json) -> Vec<(String, String)> {
    let may = enchantment("May", json!([{"play_from": {"zone": "graveyard", "what": what}}]));
    let waste = instant("Waste", &[], json!([{"discard": {}}]));
    let mut t = bestowing(vec![may, waste], &["May", "Rock"], &["Waste"], &[]);
    t.cast_and_resolve(A, "Waste", &[]);
    t.give_priority(A);
    t.ways("Satyr")
}

/// Rule 702.103d: "you may cast creature spells from your graveyard" is not
/// for a bestowed Aura.
#[test]
#[ignore = "engine: a card that may be cast as a creature spell can be bestowed too"]
fn permission_for_creature_spells() {
    let ways = from_the_graveyard(json!({"type": "creature"}));
    assert_eq!(ways, [("Satyr".to_string(), String::new())]);
}

/// Rule 702.103d, the other way round: "you may cast Aura spells from your
/// graveyard" is for the bestowed card.
#[test]
#[ignore = "engine: bestow is not looked at when only Aura spells may be cast"]
fn permission_for_aura_spells() {
    let ways = from_the_graveyard(json!({"subtype": "Aura"}));
    assert_eq!(ways, [("Satyr".to_string(), "bestow".to_string())]);
}

/// Rule 601.3b: the example for spells with flash.
#[test]
fn aura_spells_with_flash() {
    for (what, by) in [
        (json!({"type": "creature"}), ""),
        (json!({"subtype": "Aura"}), "bestow"),
    ] {
        let quick = enchantment("Quick", json!([{"cast_as_instant": what}]));
        let mut t = bestowing(vec![quick], &["Quick", "Rock"], &[], &[]);
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert_eq!(t.ways("Satyr"), [("Satyr".to_string(), by.to_string())]);
    }
}

/// Rule 702.103f: when it stops being an Aura it has been there before, so it
/// does not enter, and it can attack (rule 302.6).
#[test]
fn it_does_not_enter_again() {
    let enters = |what: Json| json!({"enters": what});
    let watcher = watcher("Watcher", enters(json!({"type": "creature"})));
    let mut t = bestowing(vec![watcher], &["Watcher"], &["Kill"], &[]);
    bestow(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::PrecombatMain);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert!(is_creature(&t) && t.life(A) == 20);
    t.attack(&["Satyr"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

/// Rule 702.103f: everything that ends the enchanting counts, here protection
/// from its colour and a host that is no creature any more.
#[test]
fn a_host_that_can_not_be_enchanted() {
    let shield =
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": {"protection": {"color": "G"}}}]}}]);
    let stone = json!([{"modify": {"what": {"target": 0}, "gives": [{"set_types": ["artifact"]}]}}]);
    for effects in [shield, stone] {
        let change = instant("Change", &[a_creature()], effects);
        let mut t = bestowing(vec![change], &[], &["Change"], &[]);
        bestow(&mut t);
        t.resolve_all();
        assert!(!is_creature(&t));
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Change", &[bear]);
        assert!(is_creature(&t));
        assert_eq!(t.pt("Satyr"), (2, 2));
        // It stays a creature after that.
        t.go_to_turn(2, Step::Upkeep);
        assert!(is_creature(&t));
        assert_eq!(t.pt("Bear"), (2, 2));
    }
}

/// Rule 702.103e: the target can also become illegal through protection.
#[test]
fn a_target_with_protection() {
    let shield =
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": {"protection": {"color": "G"}}}]}}]);
    let mut t = bestowing(vec![instant("Shield", &[a_creature()], shield)], &[], &["Shield"], &[]);
    bestow(&mut t);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Shield", &[bear]);
    assert!(is_creature(&t));
    assert_eq!(t.pt("Bear"), (2, 2));
}

/// Rule 702.103c: a copy of the spell is bestowed too, and becomes a creature
/// later like the original.
#[test]
fn a_copy_of_the_spell() {
    let echo = instant("Echo", &[a_spell()], json!([{"copy_spell": {"what": {"target": 0}}}]));
    let mut t = bestowing(vec![echo], &[], &["Echo", "Kill"], &[]);
    bestow(&mut t);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[it]);
    t.resolve_all();
    let all = t.all_on_field("Satyr");
    let creatures = |t: &Table| {
        let is = |id: &&ObjectId| t.game.characteristics(**id).is_some_and(|c| c.is_creature());
        all.iter().filter(is).count()
    };
    assert_eq!((all.len(), creatures(&t)), (2, 0));
    assert_eq!(t.pt("Bear"), (6, 6));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert_eq!((t.all_on_field("Satyr").len(), creatures(&t)), (2, 2));
}

/// Rule 400.7: a new object, so it comes back as a creature.
#[test]
fn exiled_and_returned() {
    let blink = instant(
        "Blink",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = bestowing(vec![blink], &[], &["Blink"], &[]);
    bestow(&mut t);
    t.resolve_all();
    let it = t.target("Satyr");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert!(is_creature(&t));
    assert_eq!(t.pt("Bear"), (2, 2));
}

/// Rule 303.4e: who controls the Aura has nothing to do with who controls the
/// creature. It is a creature of the one who controls it.
#[test]
fn control_of_the_aura() {
    let steal = |name: &str, what: &str| {
        instant(
            name,
            &[json!({"permanent": {"type": what}})],
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
        )
    };
    let cards = vec![steal("Take", "enchantment"), steal("Charm", "creature")];
    let mut t = bestowing(cards, &[], &[], &["Take", "Charm", "Kill"]);
    bestow(&mut t);
    t.resolve_all();
    let (bear, satyr) = (t.target("Bear"), t.target("Satyr"));
    t.cast_and_resolve(B, "Charm", &[bear]);
    assert_eq!((t.now("Bear").controller, t.now("Satyr").controller), (B, A));
    assert_eq!(t.pt("Bear"), (4, 4));
    t.cast_and_resolve(B, "Take", &[satyr]);
    assert_eq!(t.now("Satyr").controller, B);
    assert!(!is_creature(&t));
    t.cast_and_resolve(B, "Kill", &[bear]);
    assert!(is_creature(&t));
    assert_eq!(t.now("Satyr").controller, B);
}

/// Everything that is a creature is destroyed at the same time. The Aura was
/// none then, so it survives (rule 704.3).
#[test]
fn destroying_all_creatures() {
    let wrath = instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = bestowing(vec![wrath], &[], &["Wrath"], &[]);
    bestow(&mut t);
    t.resolve_all();
    t.cast_and_resolve(A, "Wrath", &[]);
    assert!(!t.lives("Bear") && is_creature(&t));
}

/// "All creatures lose all abilities": it is no creature, so it keeps its own
/// until it is one.
#[test]
fn creatures_without_abilities() {
    let dress = enchantment(
        "Dress",
        json!([{"static": {"affects": {"type": "creature"}, "gives": ["lose_all_abilities", {"set_pt": [1, 1]}]}}]),
    );
    let mut t = bestowing(vec![dress], &["Dress"], &["Kill"], &[]);
    bestow(&mut t);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (3, 3));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert_eq!(t.pt("Satyr"), (1, 1));
}

/// Rules 118.9, 903.8: the commander tax comes on top of the bestow cost.
#[test]
fn a_commander_with_bestow() {
    let mut boss = satyr();
    boss["supertypes"] = json!(["legendary"]);
    let mut t = game(vec![boss, creature("Bear", 2, 2), kill(), mana_rock("Rock", "{C}{C}")])
        .field(A, &["Bear", "Bear", "Rock", "Rock", "Rock"])
        .commanders(A, &["Satyr"])
        .hand(A, &["Kill", "Kill"])
        .start();
    let bears = t.all_on_field("Bear");
    let bear = |i: usize| Target::Object(bears[i]);
    let price = |t: &Table| {
        let view = t.game.view(A);
        let way = view.casting.iter().find(|w| w.by == "bestow");
        way.map(|w| w.price.clone())
    };
    t.give_priority(A);
    assert_eq!(price(&t).as_deref(), Some("{2}"));
    t.cast_by_at(A, "Satyr", "bestow", &[bear(0)]);
    t.resolve_all();
    assert!(!is_creature(&t));
    t.cast_and_resolve(A, "Kill", &[bear(0)]);
    let it = t.target("Satyr");
    t.cast(A, "Kill", &[it]);
    t.until(|t| t.asked() != "priority");
    t.yes();
    t.resolve_all();
    t.give_priority(A);
    assert_eq!(price(&t).as_deref(), Some("{4}"));
    t.cast_by_at(A, "Satyr", "bestow", &[bear(1)]);
    t.resolve_all();
    assert!(!is_creature(&t));
}

/// Rule 702.103b: put onto the battlefield without being cast, it is a creature.
#[test]
fn put_onto_the_battlefield() {
    let show = instant(
        "Show",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "creature"}}}}}]),
    );
    let mut t = bestowing(vec![show], &[], &["Show"], &[]);
    t.cast_and_resolve(A, "Show", &[]);
    assert!(is_creature(&t));
}

/// Rule 701.3: an Aura that is moved to another creature is still bestowed.
/// The new one can enchant only what the first could.
#[test]
fn moved_to_another_creature() {
    let moving = instant(
        "Move",
        &[json!({"permanent": {"subtype": "Aura"}}), a_creature()],
        json!([{"attach": {"what": {"target": 0}, "to": {"target": 1}}}]),
    );
    let mut t = bestowing(vec![moving, creature("Ox", 0, 4)], &["Ox"], &["Move"], &[]);
    bestow(&mut t);
    t.resolve_all();
    let (it, ox) = (t.target("Satyr"), t.target("Ox"));
    t.cast_and_resolve(A, "Move", &[it, ox]);
    assert!(!is_creature(&t));
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((2, 2), (2, 6)));
}
