//! Continuous effects and layers.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn change(name: &str, gives: Json) -> Json {
    instant(
        name,
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [gives]}}]),
    )
}

/// Casts the changes on the creature in this order and returns it.
fn after(subject: Json, changes: &[Json]) -> Characteristics {
    let names = ["First", "Second", "Third"];
    let mut cards = vec![with(subject, json!({"name": "Subject"}))];
    cards.extend(changes.iter().zip(names).map(|(g, n)| change(n, g.clone())));
    let mut t = game(cards)
        .field(A, &["Subject"])
        .hand(A, &names[..changes.len()])
        .start();
    for n in &names[..changes.len()] {
        t.cast_and_resolve(A, n, &[t.target("Subject")]);
    }
    t.now("Subject").clone()
}

fn pt_after(p: i32, t: i32, changes: &[Json]) -> (i32, i32) {
    let c = after(creature("Subject", p, t), changes);
    (c.power.unwrap(), c.toughness.unwrap())
}

/// L1, rule 613.4: setting comes before adding, whatever came first in time.
#[test]
fn setting_applies_before_adding() {
    let changes = [json!({"add_pt": [2, 2]}), json!({"set_pt": [1, 1]})];
    assert_eq!(pt_after(3, 3, &changes), (3, 3));
}

/// L2 and L3, rule 613.4d: switching comes last, whatever came first in time.
#[test]
fn switching_applies_last() {
    let (add, switch) = (json!({"add_pt": [2, 0]}), json!("switch_pt"));
    assert_eq!(pt_after(1, 4, &[add.clone(), switch.clone()]), (4, 3));
    assert_eq!(pt_after(1, 4, &[switch, add]), (4, 3));
}

fn yours() -> Json {
    json!({"all": [{"type": "creature"}, {"controller": "you"}]})
}

/// L4, rule 611.2c: a resolved effect that changes characteristics only affects
/// what was there.
#[test]
fn one_shot_bonus_misses_later_creatures() {
    let rally = instant(
        "Rally",
        &[],
        json!([{"modify": {"what": {"each": yours()}, "gives": [{"add_pt": [1, 1]}]}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Late", 2, 2), rally])
        .field(A, &["Bear"])
        .hand(A, &["Rally", "Late"])
        .start();
    t.cast_and_resolve(A, "Rally", &[]);
    t.cast_and_resolve(A, "Late", &[]);
    assert_eq!((t.pt("Bear"), t.pt("Late")), ((3, 3), (2, 2)));
}

/// L4b, rule 611.2c: an effect that changes no characteristics changes the
/// rules of the game, so "creatures can't block this turn" catches later ones.
#[test]
#[ignore = "engine: rule 611.2c, modify fixes its objects for rule changes too"]
fn cant_block_this_turn_affects_later_creatures() {
    let panic = instant(
        "Panic",
        &[],
        json!([{"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"rule": "cant_block"}]}}]),
    );
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Early", 2, 2),
        keywords(creature("Late", 2, 2), &["flash"]),
        panic,
    ])
    .field(A, &["Bear"])
    .field(B, &["Early"])
    .hand(A, &["Panic"])
    .hand(B, &["Late"])
    .start();
    t.cast_and_resolve(A, "Panic", &[]);
    t.cast_and_resolve(B, "Late", &[]);
    t.attack(&["Bear"]);
    t.until(|t| t.game.step() == Step::EndCombat || *t.kind() == DecisionKind::DeclareBlockers);
    assert_eq!(t.game.step(), Step::EndCombat, "offered {:?}", t.options());
}

/// L5, rule 611.3a: a static ability also affects later creatures.
#[test]
fn static_bonus_reaches_later_creatures() {
    let banner = card(
        "Banner",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": yours(), "gives": [{"add_pt": [1, 1]}]}}
        ]}),
    );
    let mut t = game(vec![banner, creature("Late", 2, 2)])
        .field(A, &["Banner"])
        .hand(A, &["Late"])
        .start();
    t.cast_and_resolve(A, "Late", &[]);
    assert_eq!(t.pt("Late"), (3, 3));
}

/// L6, rule 707.2: counters and effects on the original are not copied.
#[test]
fn copy_ignores_counters_and_auras() {
    let strength = card(
        "Strength",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}, {"add_keyword": "flying"}]}}]}),
    );
    let train = instant(
        "Train",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), mirror(), strength, train])
        .field(A, &["Bear"])
        .hand(A, &["Strength", "Train", "Mirror"])
        .start();
    let bear = t.on_field("Bear");
    t.cast_and_resolve(A, "Strength", &[Target::Object(bear)]);
    t.cast_and_resolve(A, "Train", &[Target::Object(bear)]);
    assert_eq!(t.pt("Bear"), (5, 5));
    let copy = copy_with_mirror(&mut t, bear);
    let c = t.game.characteristics(copy).unwrap();
    assert_eq!((c.power, c.toughness), (Some(2), Some(2)));
    assert_eq!(c.keywords, []);
}

/// L8, rule 707.5: "enters with counters" is copied and works for the copy.
#[test]
fn copy_enters_with_its_own_counters() {
    let hydra = with(
        creature("Hydra", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 2]]}}]}),
    );
    let mut t = game(vec![hydra, mirror()])
        .field(B, &["Hydra"])
        .hand(A, &["Mirror"])
        .start();
    let hydra = t.on_field("Hydra");
    let copy = copy_with_mirror(&mut t, hydra);
    assert_eq!(t.game.object(copy).unwrap().counters.get("+1/+1"), Some(&2));
    let c = t.game.characteristics(copy).unwrap();
    assert_eq!((c.power, c.toughness), (Some(3), Some(3)));
}

fn mirror() -> Json {
    with(
        creature("Mirror", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    )
}

/// Casts Mirror as a copy of this permanent and returns the copy.
fn copy_with_mirror(t: &mut Table, original: ObjectId) -> ObjectId {
    let before = t.game.battlefield().to_vec();
    t.cast(A, "Mirror", &[]);
    t.resolve();
    t.submit(Choice::Object(original));
    let new: Vec<ObjectId> = t
        .game
        .battlefield()
        .iter()
        .copied()
        .filter(|i| !before.contains(i))
        .collect();
    assert_eq!(new.len(), 1);
    new[0]
}

/// L7, rule 613.7: within a layer the later effect wins.
#[test]
fn abilities_follow_timestamps() {
    let (lose, fly) = (json!("lose_all_abilities"), json!({"add_keyword": "flying"}));
    let subject = keywords(creature("Subject", 2, 2), &["trample"]);
    let c = after(subject.clone(), &[lose.clone(), fly.clone()]);
    assert_eq!(c.keywords, [Keyword::Flying]);
    let c = after(subject, &[fly, lose]);
    assert_eq!(c.keywords, []);
}
