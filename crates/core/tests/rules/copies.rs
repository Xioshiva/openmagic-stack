//! Copies of copies, and copies of everything that was chosen (rule 707).

use crate::commander::{kill, legend};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Enters as a copy of a creature.
fn mirror(name: &str) -> Json {
    with(
        creature(name, 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    )
}

/// Creates a token that is a copy of a creature.
fn twin() -> Json {
    instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]))
}

/// Copies a spell; new targets are allowed.
fn echo() -> Json {
    instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    )
}

fn top_of_stack(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}

/// Resolves a spell that enters as a copy, and copies `of`.
fn resolve_as_copy_of(t: &mut Table, of: ObjectId) {
    t.resolve();
    assert_eq!(t.asked(), "choose_copy");
    t.submit(Choice::Object(of));
}

/// Rules 707.2, 707.3: a copy of a copy has the printed values of the first
/// one, without counters and bonuses anywhere on the way.
#[test]
fn a_copy_of_a_copy_of_a_copy() {
    let grow = |name: &str| {
        instant(
            name,
            &[a_creature()],
            json!([
                {"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}},
                {"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "flying"}]}}
            ]),
        )
    };
    let mut t = game(vec![
        keywords(creature("Bear", 2, 2), &["trample"]),
        mirror("Mirror"),
        mirror("Shade"),
        twin(),
        grow("Grow"),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Mirror", "Shade", "Twin", "Grow", "Grow", "Grow"])
    .start();
    let mut last = t.on_field("Bear");
    for name in ["Mirror", "Shade", "Twin"] {
        t.cast_and_resolve(A, "Grow", &[Target::Object(last)]);
        let before = t.all_on_field("Bear");
        if name == "Twin" {
            t.cast_and_resolve(A, name, &[Target::Object(last)]);
        } else {
            t.cast(A, name, &[]);
            resolve_as_copy_of(&mut t, last);
        }
        let new = t.all_on_field("Bear").into_iter().find(|id| !before.contains(id));
        last = new.expect("another Bear");
        let c = t.game.characteristics(last).unwrap();
        assert_eq!((c.power, c.toughness), (Some(2), Some(2)), "{name}");
        assert_eq!(c.keywords, [Keyword::Trample], "{name}");
    }
    assert_eq!(t.all_on_field("Bear").len(), 4);
}

/// Rules 603.10a, 707.2: "create a copy of it" for a creature that died copies
/// what it was on the battlefield, not the card in the graveyard.
#[test]
fn copying_a_dead_copy() {
    let grave = card(
        "Grave",
        json!({"types": ["enchantment"], "abilities": [trigger(
            json!({"dies": {"all": [{"type": "creature"}, {"not": "token"}]}}),
            json!([{"create_copy": {"of": "that"}}]),
        )]}),
    );
    let mut t = game(vec![creature("Bear", 2, 2), mirror("Mirror"), grave, kill()])
        .field(A, &["Bear", "Grave"])
        .hand(A, &["Mirror", "Kill"])
        .start();
    let bear = t.on_field("Bear");
    t.cast(A, "Mirror", &[]);
    resolve_as_copy_of(&mut t, bear);
    let copy = *t.all_on_field("Bear").iter().find(|id| **id != bear).unwrap();
    t.cast_and_resolve(A, "Kill", &[Target::Object(copy)]);
    assert!(t.in_graveyard(A, "Mirror") && !t.lives("Mirror"));
    let bears = t.all_on_field("Bear");
    assert_eq!(bears.len(), 2);
    assert!(t.game.object(bears[1]).unwrap().token);
}

/// Rule 707.10: a copy of a copy keeps X, and "you" is whoever controls the copy.
#[test]
fn a_copy_of_a_copied_spell() {
    let siphon = with(
        instant(
            "Siphon",
            &[json!("any_target")],
            json!([
                {"damage": {"amount": "x", "to": {"target": 0}}},
                {"gain_life": {"amount": "x"}}
            ]),
        ),
        json!({"cost": "{X}"}),
    );
    let mut t = game(vec![siphon, echo(), mana_rock("Rock", "{C}")])
        .players(3)
        .field(A, &["Rock"; 3])
        .hand(A, &["Siphon", "Echo"])
        .hand(B, &["Echo"])
        .start();
    let siphon = t.game.player(A).hand[0];
    t.submit(Choice::Cast(siphon));
    t.submit(Choice::Number(3));
    t.submit(Choice::Target(Target::Player(C)));
    t.submit(Choice::AutoPay);
    // B copies it and aims the copy at A. A copies that copy and aims it at B.
    for (p, at) in [(B, A), (A, B)] {
        let copied = top_of_stack(&t);
        t.cast(p, "Echo", &[copied]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("new_target", p));
        t.submit(Choice::Target(Target::Player(at)));
        t.give_priority(A);
    }
    assert_eq!(t.game.stack().len(), 3);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20 - 3 + 6, 20 - 3 + 3, 17));
}

/// Rules 707.10, 107.3m: a copied creature spell has the same X and was kicked
/// too. A copy of the permanent has neither.
#[test]
fn x_and_kicker_of_a_copied_creature() {
    let hydra = with(
        creature("Hydra", 1, 1),
        json!({"cost": "{X}", "kicker": "{1}", "abilities": [
            {"enters_with": {"counters": [["+1/+1", "x"]]}},
            {"enters_with": {"counters": [["shield", 1]], "if": "kicked"}}
        ]}),
    );
    let mut t = game(vec![hydra, echo(), twin(), mana_rock("Rock", "{C}")])
        .field(A, &["Rock"; 3])
        .hand(A, &["Hydra", "Echo", "Twin"])
        .start();
    let hydra = t.game.player(A).hand[0];
    t.submit(Choice::Cast(hydra));
    t.yes();
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    let spell = top_of_stack(&t);
    t.cast_and_resolve(A, "Echo", &[spell]);
    let both = t.all_on_field("Hydra");
    assert_eq!(both.len(), 2);
    let counters = |t: &Table, id: ObjectId| {
        let c = &t.game.object(id).unwrap().counters;
        ["+1/+1", "shield"].map(|k| c.get(k).copied().unwrap_or(0))
    };
    for id in &both {
        assert_eq!(counters(&t, *id), [2, 1]);
    }
    t.cast_and_resolve(A, "Twin", &[Target::Object(both[0])]);
    let new = *t.all_on_field("Hydra").iter().find(|id| !both.contains(id)).unwrap();
    assert_eq!(counters(&t, new), [0, 0]);
}

/// Rules 113.7a, 608.2h, 707.10: "when you cast this, copy it" works even if
/// the spell was countered before.
#[test]
fn copying_a_spell_that_was_countered() {
    let storm = card(
        "Storm",
        json!({"types": ["enchantment"], "abilities": [trigger(
            json!({"casts_spell": {"who": "you", "what": {"type": "sorcery"}}}),
            json!([{"copy_spell": {"what": "that"}}]),
        )]}),
    );
    let bolt = card(
        "Bolt",
        json!({"types": ["sorcery"], "spell": {
            "effects": [{"damage": {"amount": 3, "to": "each_opponent"}}]
        }}),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    for (countered, life) in [(false, 14), (true, 17)] {
        let mut t = game(vec![storm.clone(), bolt.clone(), no.clone()])
            .field(A, &["Storm"])
            .hand(A, &["Bolt"])
            .hand(B, &["No"])
            .start();
        t.cast(A, "Bolt", &[]);
        let bolt = Target::Object(t.game.stack()[0].id);
        if countered {
            t.cast(B, "No", &[bolt]);
        }
        t.resolve_all();
        assert_eq!(t.life(B), life, "countered: {countered}");
    }
}

/// Rule 707.10: a copy uses what was sacrificed for the original.
#[test]
fn a_copy_knows_what_was_paid() {
    let fling = with(
        instant(
            "Fling",
            &[json!("any_target")],
            json!([
                {"damage": {"amount": {"power_of": "last"}, "to": {"target": 0}}}
            ]),
        ),
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    let mut t = game(vec![fling, echo(), creature("Giant", 5, 5)])
        .field(A, &["Giant"])
        .hand(A, &["Fling"])
        .hand(B, &["Echo"])
        .start();
    t.cast(A, "Fling", &[Target::Player(B)]);
    if t.asked() == "sacrifice" {
        t.submit(t.options()[0].clone());
    }
    let spell = top_of_stack(&t);
    t.cast(B, "Echo", &[spell]);
    t.resolve();
    t.submit(Choice::Target(Target::Player(A)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (15, 15));
}

/// Rule 115.7f: new targets take over the shares of the old ones.
#[test]
fn new_targets_keep_the_division() {
    let shower = card(
        "Shower",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": "any_target", "min": 2, "max": 2, "divide": 4}],
            "effects": [{"damage_divided": 0}]
        }}),
    );
    let mut t = game(vec![shower, echo(), creature("Wall", 0, 9), creature("Rock", 0, 9)])
        .field(B, &["Wall", "Rock"])
        .hand(A, &["Shower", "Echo"])
        .start();
    let shower = t.game.player(A).hand[0];
    t.submit(Choice::Cast(shower));
    for n in ["Wall", "Rock"] {
        t.submit(Choice::Target(t.target(n)));
    }
    assert_eq!(t.asked(), "divide");
    t.submit(Choice::Number(3));
    let spell = top_of_stack(&t);
    t.cast(A, "Echo", &[spell]);
    t.resolve();
    // The Wall's three go to B's face, and the Rock's one stays.
    t.submit(Choice::Target(Target::Player(B)));
    assert!(!t.options().contains(&Choice::Target(Target::Player(B))));
    t.submit(Choice::Target(t.target("Rock")));
    t.resolve();
    assert_eq!(
        (t.life(B), t.object("Wall").damage, t.object("Rock").damage),
        (17, 0, 1)
    );
    t.resolve_all();
    assert_eq!(
        (t.life(B), t.object("Wall").damage, t.object("Rock").damage),
        (17, 3, 2)
    );
}

/// Rule 707.10c: an illegal target may stay as it is. The copy then does nothing.
#[test]
fn a_copy_may_keep_an_illegal_target() {
    let snipe = instant(
        "Snipe",
        &[a_creature()],
        json!([
            {"destroy": {"target": 0}}, {"gain_life": {"amount": 1}}
        ]),
    );
    let mut t = game(vec![
        snipe,
        kill(),
        echo(),
        creature("Bear", 2, 2),
        creature("Elk", 3, 3),
    ])
    .field(B, &["Bear", "Elk"])
    .hand(A, &["Snipe", "Kill", "Echo"])
    .start();
    let bear = t.target("Bear");
    t.cast(A, "Snipe", &[bear]);
    let spell = top_of_stack(&t);
    t.cast(A, "Kill", &[bear]);
    t.resolve();
    t.cast(A, "Echo", &[spell]);
    t.resolve();
    assert_eq!(t.options(), [Choice::Target(bear), Choice::Target(t.target("Elk"))]);
    t.submit(Choice::Target(bear));
    t.resolve_all();
    assert!(t.lives("Elk"));
    assert_eq!(t.life(A), 20);
}

/// Rules 707.10f, 614.12a: a copied spell for a creature that enters as a copy
/// becomes a token, and it chooses for itself.
#[test]
fn copying_the_spell_of_a_mirror() {
    let mut t = game(vec![
        mirror("Mirror"),
        echo(),
        creature("Bear", 2, 2),
        creature("Elk", 3, 3),
    ])
    .field(A, &["Bear", "Elk"])
    .hand(A, &["Mirror", "Echo"])
    .start();
    let (bear, elk) = (t.on_field("Bear"), t.on_field("Elk"));
    t.cast(A, "Mirror", &[]);
    let spell = top_of_stack(&t);
    t.cast(A, "Echo", &[spell]);
    t.resolve();
    resolve_as_copy_of(&mut t, bear);
    resolve_as_copy_of(&mut t, elk);
    let tokens = |t: &Table, name: &str| {
        let ids = t.all_on_field(name).into_iter();
        ids.map(|id| t.game.object(id).unwrap().token).collect::<Vec<_>>()
    };
    assert_eq!(tokens(&t, "Bear"), [false, true]);
    assert_eq!(tokens(&t, "Elk"), [false, false]);
}

/// Rules 614, 508.4, 707.2: twice as many tokens that are copies and enter
/// attacking. Each may attack somebody else, and none of them "attacked".
#[test]
fn doubled_copies_enter_attacking() {
    let hydra = with(
        creature("Hydra", 2, 2),
        json!({"abilities": [trigger(
            json!({"attacks": "this"}),
            json!([{"create_copy": {"of": "this", "tapped": true, "attacking": true}}]),
        )]}),
    );
    let more = card(
        "More",
        json!({"types": ["enchantment"], "abilities": [{"change_tokens": {"times": 2}}]}),
    );
    let mut t = game(vec![hydra, more]).players(3).field(A, &["Hydra", "More"]).start();
    t.attack(&["Hydra"]);
    t.resolve();
    for defender in [B, C] {
        let DecisionKind::AttackWhat { attacker } = *t.kind() else {
            panic!("asked {:?}", t.kind())
        };
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(defender),
        });
    }
    assert!(t.game.stack().is_empty());
    t.to(Step::EndCombat);
    assert_eq!(t.all_on_field("Hydra").len(), 3);
    assert_eq!((t.life(B), t.life(C)), (16, 18));
}

/// Rules 903.3, 704.5j, 903.9a: a copy of a commander is no commander. If its
/// controller keeps the copy, the real one goes back to the command zone.
#[test]
fn a_copy_of_a_commander() {
    let boss = keywords(legend("Boss", 7, 7), &["haste"]);
    let mut t = game(vec![boss, twin(), kill()])
        .commanders(A, &["Boss"])
        .hand(A, &["Twin", "Kill"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    let real = t.on_field("Boss");
    t.cast(A, "Twin", &[Target::Object(real)]);
    t.resolve();
    assert_eq!(t.asked(), "keep_legend");
    let copy = *t.all_on_field("Boss").iter().find(|id| **id != real).unwrap();
    t.submit(Choice::Object(copy));
    assert_eq!(t.asked(), "command_zone");
    t.yes();
    assert!(t.in_command(A, "Boss").is_some());
    t.attack(&["Boss"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.game.commanders()[0].damage[1]), (13, 0));
    t.cast(A, "Kill", &[Target::Object(copy)]);
    t.resolve();
    assert_eq!(t.asked(), "priority");
    assert!(!t.lives("Boss") && t.game.player(A).command.len() == 1);
}

/// Rule 903.3: being a commander belongs to the card, so a commander that
/// enters as a copy of something else is still one.
#[test]
fn a_commander_that_is_a_copy() {
    let shape = with(mirror("Shape"), json!({"supertypes": ["legendary"]}));
    let bear = keywords(creature("Bear", 2, 2), &["haste"]);
    let mut t = game(vec![shape, bear, kill()])
        .commanders(A, &["Shape"])
        .field(B, &["Bear"])
        .hand(B, &["Kill"])
        .start();
    let original = t.on_field("Bear");
    t.cast_commander(A, "Shape");
    resolve_as_copy_of(&mut t, original);
    let copy = *t.all_on_field("Bear").iter().find(|id| **id != original).unwrap();
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: copy,
        defender: Target::Player(B),
    });
    t.to(Step::EndCombat);
    assert_eq!(t.game.commanders()[0].damage, [0, 2]);
    t.cast(B, "Kill", &[Target::Object(copy)]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("command_zone", A));
    t.yes();
    assert!(t.in_command(A, "Shape").is_some());
}

// ---- Permanents that become copies ----

/// Becomes a copy of a creature until end of turn, "except it has this ability".
fn shifter() -> Json {
    let effect = json!({"become_copy": {
        "of": {"target": 0}, "except": ["this_ability"], "until": "end_of_turn",
    }});
    with(
        creature("Shifter", 1, 1),
        json!({"abilities": [{"activated": {
            "cost": [],
            "do": {"targets": [{"what": a_creature()}], "effects": [effect]},
        }}]}),
    )
}

/// Rules 707.2, 707.4, 707.9a, 613.2: a permanent that becomes a copy stays the
/// same object with its counters. It has not entered the battlefield.
#[test]
fn becoming_a_copy_for_a_turn() {
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let bear = with(
        creature("Bear", 2, 2),
        json!({
            "keywords": ["trample"],
            "abilities": [trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 7}}]))],
        }),
    );
    let mut t = game(vec![shifter(), bear, creature("Giant", 6, 6), grow])
        .field(A, &["Shifter", "Bear", "Giant"])
        .hand(A, &["Grow"])
        .start();
    let me = t.on_field("Shifter");
    t.cast_and_resolve(A, "Grow", &[Target::Object(me)]);
    let (bear, giant) = (t.target("Bear"), t.target("Giant"));
    t.activate(A, "Shifter", &[bear]);
    t.resolve_all();
    let c = t.game.characteristics(me).unwrap().clone();
    assert_eq!((&*c.name, c.pow(), c.tough()), ("Bear", 3, 3));
    assert!(c.has(&Keyword::Trample));
    assert_eq!(c.abilities.len(), 2, "that of the Bear and its own");
    assert_eq!(t.life(A), 20);
    // It can do it again, and the latest effect counts.
    let again = Choice::Activate { object: me, ability: 1 };
    t.submit(again);
    t.submit(Choice::Target(giant));
    t.resolve_all();
    let c = t.game.characteristics(me).unwrap();
    assert_eq!((&*c.name, c.pow(), c.has(&Keyword::Trample)), ("Giant", 7, false));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.on_field("Shifter"), me);
    assert_eq!(t.pt("Shifter"), (2, 2));
}

/// Rules 707.9, 707.9b: what a copy is "except" can be copied too, and it does
/// not go away with the original.
#[test]
fn exceptions_are_copied() {
    let zombie = instant(
        "Raise",
        &[a_creature()],
        json!([{"create_copy": {"of": {"target": 0}, "except": [
            {"set_pt": [4, 4]}, {"set_colors": ["B"]}, {"set_creature_types": ["Zombie"]},
            {"add_keyword": "haste"}, {"set_name": "Husk"}, "no_mana_cost",
        ]}}]),
    );
    let bear = with(
        creature("Bear", 2, 2),
        json!({"cost": "{1}{G}", "subtypes": ["Bear"], "keywords": ["trample"]}),
    );
    let doom = instant("Doom", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![bear, zombie, twin(), doom])
        .field(A, &["Bear"])
        .hand(A, &["Raise", "Twin", "Doom"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Raise", &[bear]);
    t.cast_and_resolve(A, "Doom", &[bear]);
    let husk = t.target("Husk");
    t.cast_and_resolve(A, "Twin", &[husk]);
    let all = t.all_on_field("Husk");
    assert_eq!(all.len(), 2);
    for id in all {
        let c = t.game.characteristics(id).unwrap();
        assert_eq!((c.pow(), c.tough(), c.mana_value), (4, 4, 0));
        assert!(c.is_a("Zombie") && !c.is_a("Bear"));
        assert!(c.has(&Keyword::Haste) && c.has(&Keyword::Trample));
        assert!(c.colors.iter().eq([&Color::B]));
    }
}

/// Rules 613.2, 613.4: other effects apply on top of a copy, also older ones.
#[test]
fn copies_come_before_other_effects() {
    let shrink = instant(
        "Shrink",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"set_pt": [0, 3]}, {"add_keyword": "flying"}]}}]),
    );
    let mut t = game(vec![shifter(), creature("Giant", 6, 6), shrink])
        .field(A, &["Shifter", "Giant"])
        .hand(A, &["Shrink"])
        .start();
    let me = t.on_field("Shifter");
    let giant = t.target("Giant");
    t.cast_and_resolve(A, "Shrink", &[Target::Object(me)]);
    t.activate(A, "Shifter", &[giant]);
    t.resolve_all();
    let c = t.game.characteristics(me).unwrap();
    assert_eq!((&*c.name, c.pow(), c.tough()), ("Giant", 0, 3));
    assert!(c.has(&Keyword::Flying));
}

/// Rule 707.5: entering as a copy of a card in a graveyard, with something extra.
#[test]
fn entering_as_a_copy_with_exceptions() {
    let digger = with(
        creature("Digger", 0, 1),
        json!({"abilities": [{"enters_as_copy": {
            "of": {"type": "creature"}, "from": "graveyard", "except": [{"add_keyword": "haste"}],
        }}]}),
    );
    let boar = with(
        creature("Boar", 3, 2),
        json!({"abilities": [trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let doom = instant("Doom", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![digger, boar, doom])
        .field(A, &["Boar"])
        .hand(A, &["Digger", "Doom"])
        .start();
    let boar = t.target("Boar");
    t.cast_and_resolve(A, "Doom", &[boar]);
    t.cast(A, "Digger", &[]);
    t.resolve();
    assert_eq!(t.asked(), "choose_copy");
    let dead = t.options()[0].clone();
    t.submit(dead);
    t.resolve_all();
    assert_eq!(t.pt("Boar"), (3, 2));
    assert!(t.now("Boar").has(&Keyword::Haste));
    assert_eq!(t.life(A), 21);
}

/// Whatever says something about all spells is about a copy from the start.
#[test]
fn a_copy_is_like_other_spells() {
    let gives = json!([{"static": {
        "in": ["stack"], "affects": {"controller": "you"}, "gives": [{"add_color": "G"}]
    }}]);
    let paint = card("Paint", json!({"types": ["enchantment"], "abilities": gives}));
    let mut t = game(vec![paint, echo(), instant("Think", &[], json!([{"draw": {}}]))])
        .field(A, &["Paint"])
        .hand(A, &["Think", "Echo"])
        .start();
    t.cast(A, "Think", &[]);
    t.cast(A, "Echo", &[top_of_stack(&t)]);
    t.resolve();
    let copy = t.game.stack().last().unwrap().id;
    assert_eq!(t.game.name(copy), "Think");
    assert!(t.game.characteristics(copy).unwrap().colors.contains(&Color::G));
}
