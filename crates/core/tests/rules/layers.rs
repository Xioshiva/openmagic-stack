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

// ---- Several effects at once ----

/// An enchantment with one static ability.
fn law(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": gives}}]}),
    )
}

/// Gains control of any permanent.
fn steal(name: &str, until: &str) -> Json {
    instant(
        name,
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": until}}]),
    )
}

/// "You control enchanted creature."
fn yoke() -> Json {
    card(
        "Yoke",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": ["gain_control"]}}]}),
    )
}

/// Rules 613.1b, 613.7: the latest effect that gives control wins, and when it
/// ends the one before it counts again.
#[test]
fn control_effects_pile_up() {
    let cards = vec![
        creature("Bear", 2, 2),
        steal("Take", "forever"),
        steal("Borrow", "end_of_turn"),
        yoke(),
    ];
    let mut t = game(cards)
        .players(3)
        .field(C, &["Bear"])
        .hand(A, &["Yoke"])
        .hand(B, &["Take"])
        .hand(C, &["Borrow"])
        .start();
    let controller = |t: &Table| t.now("Bear").controller;
    t.cast_and_resolve(A, "Yoke", &[t.target("Bear")]);
    assert_eq!(controller(&t), A);
    t.cast_and_resolve(B, "Take", &[t.target("Bear")]);
    assert_eq!(controller(&t), B);
    t.cast_and_resolve(C, "Borrow", &[t.target("Bear")]);
    assert_eq!(controller(&t), C);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(controller(&t), B);
    t.leave(B);
    assert_eq!(controller(&t), A);
}

/// Rule 613.8a: "you control enchanted creature" depends on who controls the
/// Aura. Taking the Aura takes the creature.
#[test]
fn stealing_the_aura_that_steals() {
    let mut t = game(vec![creature("Bear", 2, 2), yoke(), steal("Take", "forever")])
        .players(3)
        .field(C, &["Bear"])
        .hand(A, &["Yoke"])
        .hand(B, &["Take"])
        .start();
    t.cast_and_resolve(A, "Yoke", &[t.target("Bear")]);
    t.cast_and_resolve(B, "Take", &[t.target("Yoke")]);
    assert_eq!((t.now("Yoke").controller, t.now("Bear").controller), (B, B));
}

/// Rules 611.3a, 613.1: control is settled first, so "creatures you control"
/// follows whoever controls the source and the creatures.
#[test]
fn a_stolen_banner_helps_the_thief() {
    let mut t = game(vec![
        law("Banner", yours(), json!([{"add_pt": [1, 1]}])),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        steal("Take", "forever"),
    ])
    .field(A, &["Banner", "Bear"])
    .field(B, &["Wolf"])
    .hand(B, &["Take", "Take"])
    .start();
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((3, 3), (3, 3)));
    t.cast_and_resolve(B, "Take", &[t.target("Banner")]);
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((2, 2), (4, 4)));
    t.cast_and_resolve(B, "Take", &[t.target("Bear")]);
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((3, 3), (4, 4)));
}

/// Rule 613.8: an effect that would apply to more objects after another one
/// waits for it, whatever came first in time.
#[test]
fn type_effects_wait_for_each_other() {
    let golems = law(
        "Golems",
        json!({"type": "artifact"}),
        json!([{"add_type": "creature"}, {"set_pt": [1, 1]}]),
    );
    let metal = law("Metal", json!({"type": "land"}), json!([{"add_type": "artifact"}]));
    for order in [["Golems", "Metal"], ["Metal", "Golems"]] {
        let t = game(vec![golems.clone(), metal.clone()])
            .field(A, &order)
            .field(B, &["Pebble"])
            .start();
        let c = t.now("Pebble");
        assert!(c.is(CardType::Artifact) && c.is_creature(), "{order:?}");
        assert_eq!(t.pt("Pebble"), (1, 1));
    }
}

/// Rule 613.8: the same with colours, where the first filter reads a colour
/// that only the second effect gives.
#[test]
fn colour_effects_wait_for_each_other() {
    let any = json!({"type": "creature"});
    let red = law("Dye", json!({"color": "G"}), json!([{"add_color": "R"}]));
    let green = law("Moss", any, json!([{"set_colors": ["G"]}]));
    for order in [["Dye", "Moss"], ["Moss", "Dye"]] {
        let t = game(vec![red.clone(), green.clone(), creature("Bear", 2, 2)])
            .field(A, &[order[0], order[1], "Bear"])
            .start();
        assert_eq!(t.now("Bear").colors, [Color::R, Color::G].into(), "{order:?}");
    }
}

/// Rule 613.8b: effects that depend on each other apply in timestamp order.
#[test]
fn a_dependency_loop_uses_timestamps() {
    let turn = |name, from: &str, to: &str| law(name, json!({ "color": from }), json!([{"set_colors": [to]}]));
    let subject = |name, c: &str| with(creature(name, 2, 2), json!({ "colors": [c] }));
    for (order, last) in [(["Leaf", "Ember"], Color::R), (["Ember", "Leaf"], Color::G)] {
        let t = game(vec![
            turn("Leaf", "R", "G"),
            turn("Ember", "G", "R"),
            subject("Fox", "R"),
            subject("Elf", "G"),
        ])
        .field(A, &[order[0], order[1], "Fox", "Elf"])
        .start();
        for name in ["Fox", "Elf"] {
            assert_eq!(t.now(name).colors, [last].into(), "{name}, {order:?}");
        }
    }
}

/// Rule 613.6: an effect that began to apply in an earlier layer goes on, even
/// if its source loses the ability afterwards.
#[test]
fn a_started_effect_outlives_its_ability() {
    let wild = with(
        creature("Wild", 3, 3),
        json!({"abilities": [{"static": {"affects": {"type": "land"}, "gives": [
            {"add_type": "creature"}, {"set_pt": [2, 2]}, {"add_keyword": "trample"}
        ]}}]}),
    );
    let hush = law("Hush", json!({"named": "Wild"}), json!(["lose_all_abilities"]));
    let t = game(vec![wild, hush])
        .field(A, &["Wild", "Hush"])
        .field(B, &["Pebble"])
        .start();
    assert!(t.now("Wild").abilities.is_empty());
    assert!(t.now("Pebble").is_creature());
    assert_eq!(t.pt("Pebble"), (2, 2));
    assert!(t.now("Pebble").has(&Keyword::Trample));
}

/// Rule 613.8a: whether a creature still has the ability that helps others
/// depends on the effect that takes abilities away.
#[test]
fn losing_the_ability_that_gives_abilities() {
    let chief = with(
        creature("Chief", 2, 2),
        json!({"abilities": [{"static": {"affects": {"type": "creature"}, "gives": [{"add_keyword": "flying"}]}}]}),
    );
    let hush = law("Hush", json!({"type": "creature"}), json!(["lose_all_abilities"]));
    for order in [["Chief", "Hush"], ["Hush", "Chief"]] {
        let t = game(vec![chief.clone(), hush.clone(), creature("Bear", 2, 2)])
            .field(A, &[order[0], order[1], "Bear"])
            .start();
        assert_eq!(t.now("Bear").keywords, [], "{order:?}");
    }
}

/// Rule 613.7a: an ability that an effect gave is as new as that effect, even
/// if the creature that has it is older than other effects.
#[test]
fn a_granted_ability_has_the_time_of_its_effect() {
    let any = json!({"type": "creature"});
    let shrink = law("Shrink", any.clone(), json!([{"set_pt": [1, 1]}]));
    let crown = instant(
        "Crown",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [
            {"add_ability": {"static": {"affects": any, "gives": [{"set_pt": [5, 5]}]}}}
        ]}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Wolf", 3, 3), shrink, crown])
        .field(A, &["Bear", "Wolf", "Shrink"])
        .hand(A, &["Crown"])
        .start();
    assert_eq!(t.pt("Wolf"), (1, 1));
    t.cast_and_resolve(A, "Crown", &[t.target("Bear")]);
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((5, 5), (5, 5)));
}

/// Rule 613.8a in layer 7c: "creatures with power 4 or more get +1/+1" depends
/// on other effects and counters that raise power.
#[test]
fn power_effects_wait_for_each_other() {
    let strong = law("Strong", json!({"power_at_least": 4}), json!([{"add_pt": [1, 1]}]));
    let banner = law("Banner", yours(), json!([{"add_pt": [2, 2]}]));
    for order in [["Strong", "Banner"], ["Banner", "Strong"]] {
        let t = game(vec![strong.clone(), banner.clone(), creature("Bear", 2, 2)])
            .field(A, &[order[0], order[1], "Bear"])
            .start();
        assert_eq!(t.pt("Bear"), (5, 5), "{order:?}");
    }
}

/// Rules 613.4c, 613.7c: counters are part of layer 7c, too. Here they are
/// older than the effect, so it sees them.
#[test]
fn power_effects_see_counters() {
    let strong = law("Strong", json!({"power_at_least": 4}), json!([{"add_pt": [1, 1]}]));
    let grown = with(
        creature("Grown", 2, 2),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 2]]}}]}),
    );
    let mut t = game(vec![strong, grown])
        .field(A, &["Grown"])
        .hand(A, &["Strong"])
        .start();
    assert_eq!(t.pt("Grown"), (4, 4));
    t.cast_and_resolve(A, "Strong", &[]);
    assert_eq!(t.pt("Grown"), (5, 5));
}

/// Rule 613.4: set, then counters and bonuses, then switch.
#[test]
fn all_parts_of_layer_seven() {
    let mix = instant(
        "Mix",
        &[a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": ["switch_pt"]}},
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}},
            {"modify": {"what": {"target": 0}, "gives": [{"add_pt": [2, 0]}]}},
            {"modify": {"what": {"target": 0}, "gives": [{"set_pt": [0, 4]}]}}
        ]),
    );
    let mut t = game(vec![mix, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Mix"])
        .start();
    t.cast_and_resolve(A, "Mix", &[t.target("Bear")]);
    assert_eq!(t.pt("Bear"), (5, 3));
}

/// Rule 707.2: what other effects made of a permanent is not copied, not even
/// that it is a creature.
#[test]
fn copying_a_land_that_is_a_creature_now() {
    let wake = instant(
        "Wake",
        &[json!({"permanent": {"type": "land"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [4, 4]}]}}]),
    );
    let mut t = game(vec![wake, mirror()])
        .field(A, &["Pebble"])
        .hand(A, &["Wake", "Mirror"])
        .start();
    let pebble = t.on_field("Pebble");
    t.cast_and_resolve(A, "Wake", &[Target::Object(pebble)]);
    let copy = copy_with_mirror(&mut t, pebble);
    let c = t.game.characteristics(copy).unwrap();
    assert!(c.is(CardType::Land) && !c.is_creature());
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.game.characteristics(pebble).unwrap().is_creature());
}

/// Rule 604.3: an ability that defines power and toughness works everywhere,
/// for example in a graveyard. Without it, they are 0.
#[test]
fn defined_power_in_every_zone() {
    let horde = with(
        creature("Horde", 0, 0),
        json!({"abilities": [{"static": {"affects": "this", "gives": [
            {"define_pt": [{"count": {"type": "land"}}, {"count": {"type": "land"}}]}
        ]}}]}),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"power_at_least": 3}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![horde, raise, kill])
        .field(A, &["Horde", "Pebble", "Pebble", "Pebble"])
        .hand(A, &["Kill", "Raise"])
        .start();
    assert_eq!(t.pt("Horde"), (3, 3));
    t.cast_and_resolve(A, "Kill", &[t.target("Horde")]);
    let horde = t.game.player(A).graveyard[0];
    let raise = *t
        .game
        .player(A)
        .hand
        .iter()
        .find(|id| t.game.name(**id) == "Raise")
        .unwrap();
    assert!(t.options().contains(&Choice::Cast(raise)), "the Horde is a target");
    t.cast_and_resolve(A, "Raise", &[Target::Object(horde)]);
    assert_eq!(t.pt("Horde"), (3, 3));
}

/// Rules 613.1f, 704.5f: without its abilities the Horde has 0 toughness.
#[test]
fn losing_the_ability_that_defines_power() {
    let horde = with(
        creature("Horde", 0, 0),
        json!({"abilities": [{"static": {"affects": "this", "gives": [
            {"define_pt": [{"count": {"type": "land"}}, {"count": {"type": "land"}}]}
        ]}}]}),
    );
    let hush = instant(
        "Hush",
        &[a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}
        ]),
    );
    let mut t = game(vec![horde, hush])
        .field(A, &["Horde", "Pebble"])
        .hand(A, &["Hush"])
        .start();
    t.cast_and_resolve(A, "Hush", &[t.target("Horde")]);
    assert!(t.in_graveyard(A, "Horde"));
}

/// Rule 611.3a: what a static ability asks for counts at every moment, also
/// when only the order of a library changes.
#[test]
fn a_bonus_that_depends_on_the_top_card() {
    let seer = with(
        creature("Seer", 1, 1),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"add_pt": [3, 3]}],
            "if": {"matches": [{"top_cards": {}}, {"type": "creature"}]}}}]}),
    );
    let scry = instant("Scry", &[], json!([{"scry": 2}]));
    let search = |what: &str, to: &str| json!([{"search": {"what": {"type": what}, "to": to}}]);
    let cards = vec![
        seer,
        scry,
        instant("Tutor", &[], search("creature", "library")),
        instant("Fetch", &[], search("planeswalker", "hand")),
        creature("Bear", 2, 2),
    ];
    let start = |spell: &str| {
        let t = game(cards.clone())
            .library_size(A, 0)
            .field(A, &["Seer"])
            .hand(A, &[spell; 6])
            .on_top(A, &["Bear", "Pebble", "Bear", "Bear", "Pebble"])
            .start();
        assert_eq!(t.pt("Seer"), (4, 4));
        t
    };
    let right = |t: &Table| {
        let top = *t.game.player(A).library.last().unwrap();
        assert_eq!(t.pt("Seer").0, if t.game.name(top) == "Bear" { 4 } else { 1 });
    };

    // The Bear goes to the bottom.
    let mut t = start("Scry");
    t.cast(A, "Scry", &[]);
    t.resolve();
    let bear = t.options().iter().find(|c| t.game.describe(c).contains("Bear"));
    t.submit(bear.unwrap().clone());
    t.submit(Choice::Done);
    assert_eq!(t.pt("Seer"), (1, 1));

    // The two cards change places.
    let mut t = start("Scry");
    t.cast(A, "Scry", &[]);
    t.resolve();
    t.submit(Choice::Done);
    for name in ["Bear", "Pebble"] {
        let next = t.options().iter().find(|c| t.game.describe(c).contains(name));
        if let Some(c) = next.cloned() {
            t.submit(c);
        }
    }
    right(&t);

    // One puts a creature on top, the other finds nothing and only shuffles.
    for spell in ["Tutor", "Fetch"] {
        let mut t = start(spell);
        for _ in 0..6 {
            t.cast(A, spell, &[]);
            t.resolve();
            if t.asked() != "priority" {
                t.submit(t.options()[0].clone());
            }
            right(&t);
        }
    }
}

/// Rule 113.11: what a creature can't have it loses, and nothing gives it that.
#[test]
fn abilities_it_cannot_have() {
    let affects = json!({"all": [{"type": "creature"}, {"controller": "opponent"}]});
    let ban = |name: &str, how: Json| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": [how]}}]}),
        )
    };
    let wings = instant(
        "Wings",
        &[a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "flying"}, {"add_pt": [1, 1]}]}},
            {"put_counters": {"on": {"target": 0}, "kind": "flying"}}
        ]),
    );
    let ward = json!({"add_keyword": {"ward": {"mana": "{2}"}}});
    let mut t = game(vec![
        ban("No flying", json!({"cant_have": "flying"})),
        ban("Less ward", json!({"lose_named": "ward"})),
        keywords(creature("Bird", 1, 1), &["flying", "vigilance"]),
        with(
            creature("Warden", 1, 1),
            json!({"keywords": [{"ward": {"mana": "{1}"}}, "haste"]}),
        ),
        instant(
            "Guard",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [ward]}}]),
        ),
        wings,
        instant(
            "Lift",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "flying"}, {"add_pt": [2, 0]}]}}]),
        ),
        instant(
            "End",
            &[json!({"permanent": "any"})],
            json!([{"destroy": {"target": 0}}]),
        ),
    ])
    .field(A, &["No flying", "Less ward"])
    .field(B, &["Bird", "Warden"])
    .hand(A, &["Wings", "Guard", "Lift", "End"])
    .start();
    let has = |t: &Table, name: &str, what: &str| t.now(name).has_named(what);
    assert!(!has(&t, "Bird", "flying") && has(&t, "Bird", "vigilance"));
    assert!(!has(&t, "Warden", "ward") && has(&t, "Warden", "haste"));
    t.cast_and_resolve(A, "Wings", &[t.target("Bird")]);
    assert!(!has(&t, "Bird", "flying"));
    assert_eq!(t.pt("Bird"), (2, 2));
    t.cast_and_resolve(A, "Lift", &[t.target("Warden")]);
    assert!(!has(&t, "Warden", "flying") && t.pt("Warden") == (3, 1));
    // Losing an ability is only true for what it had before (rule 613.7).
    t.cast_and_resolve(A, "Guard", &[t.target("Warden")]);
    assert!(has(&t, "Warden", "ward"));
    t.cast_and_resolve(A, "End", &[t.target("No flying")]);
    assert!(has(&t, "Bird", "flying"));
    // What a spell would have given it doesn't come back either.
    assert!(!has(&t, "Warden", "flying") && t.pt("Warden") == (3, 1));
}

/// Rule 701.10: each creature gets as much power as it has, and less if that is less than 0.
#[test]
fn double_power() {
    let double = |name: &str, more: Json| {
        let mut e = json!({"what": {"each": {"type": "creature"}}, "power": true});
        e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        instant(name, &[], json!([{"multiply_pt": e}]))
    };
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Weakling", -1, 3),
        double("Double", json!({})),
        double("Triple", json!({"toughness": true, "times": 3})),
    ])
    .field(A, &["Bear", "Weakling"])
    .hand(A, &["Double", "Triple"])
    .start();
    t.cast_and_resolve(A, "Double", &[]);
    assert_eq!((t.pt("Bear"), t.pt("Weakling")), ((4, 2), (-2, 3)));
    t.cast_and_resolve(A, "Triple", &[]);
    assert_eq!((t.pt("Bear"), t.pt("Weakling")), ((12, 6), (-6, 9)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.pt("Bear"), t.pt("Weakling")), ((2, 2), (-1, 3)));
}

/// The power of a card in a graveyard that its own ability defines (rule 604.3a) counts at
/// once for a permanent that looks at it, both when the card gets there and when its power
/// changes afterwards.
#[test]
fn power_in_the_graveyard() {
    let herd = json!({"count": {"type": "creature"}});
    let beast = with(
        creature("Beast", 0, 0),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"define_pt": [herd, herd]}]}}]}),
    );
    let dead = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
    let more = json!({"greatest": {"of": dead, "what": "power"}});
    let grub = with(
        creature("Grub", 0, 5),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"add_pt": [more, 0]}]}}]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![beast, grub, creature("Bear", 2, 2), kill])
        .field(A, &["Beast", "Grub", "Bear", "Bear"])
        .hand(A, &["Kill", "Kill"])
        .start();
    assert_eq!(t.pt("Grub"), (0, 5));
    t.cast(A, "Kill", &[Target::Object(t.on_field("Beast"))]);
    t.resolve_all();
    assert_eq!(t.pt("Grub"), (3, 5));
    // The Bear is a 2/2 and there are two creatures left.
    t.cast(A, "Kill", &[Target::Object(t.all_on_field("Bear")[0])]);
    t.resolve_all();
    assert_eq!(t.pt("Grub"), (2, 5));
}

/// Rule 611.3a: what a static ability does is worked out again all the time, also when
/// no permanent has changed and only something else that it looks at.
#[test]
fn conditions_about_anything_else_count_at_once() {
    let at_least = |what: Json, n: i32| json!({"at_least": [what, n]});
    let mine = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": "any"}});
    let spells = json!({"happened": {"casts_spell": {"who": "you"}}});
    let tapped = json!({"count": {"all": ["tapped", {"type": "land"}]}});
    let others = json!({"count": {"all": ["attacking", "other"]}});
    let cast: fn(&mut Table) = |t| t.cast_and_resolve(A, "Refresh", &[]);
    let attack: fn(&mut Table) = |t| {
        t.go_to_attackers();
        t.attack(&["Other"]);
    };
    let tap: fn(&mut Table) = |t| {
        let taps = |c: &&Choice| matches!(c, Choice::TapForMana { .. });
        let tap = t.options().iter().find(taps).unwrap().clone();
        t.submit(tap);
    };
    let next_turn: fn(&mut Table) = |t| t.go_to_turn(2, Step::Upkeep);
    let cases = [
        (json!({"not": "your_turn"}), next_turn),
        (json!({"during": ["upkeep"]}), next_turn),
        (at_least(json!({"life_of": "you"}), 23), cast),
        (at_least(json!({"count_sel": mine}), 1), cast),
        (json!({"not": at_least(json!({"hand_size_of": "you"}), 1)}), cast),
        (at_least(spells, 1), cast),
        (at_least(tapped, 1), tap),
        (at_least(others, 1), attack),
    ];
    for (condition, change) in cases {
        let said = condition.to_string();
        let larger = json!({"static": {"affects": "this", "if": condition, "gives": [{"add_pt": [1, 1]}]}});
        let subject = with(creature("Subject", 1, 1), json!({"abilities": [larger]}));
        let gain = instant("Refresh", &[], json!([{"gain_life": {"amount": 3}}]));
        let wood = json!({"name": "Wood", "types": ["land"], "subtypes": ["Forest"]});
        let mut t = game(vec![subject, creature("Other", 1, 1), gain, wood])
            .field(A, &["Subject", "Other", "Wood"])
            .hand(A, &["Refresh"])
            .start();
        assert_eq!(t.pt("Subject"), (1, 1), "{said}");
        change(&mut t);
        assert_eq!(t.pt("Subject"), (2, 2), "{said}");
    }
}
