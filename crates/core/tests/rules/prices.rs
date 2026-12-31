//! What makes spells and abilities cost more or less: targets, colours,
//! abilities of a permanent, equip and other named abilities.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Artifacts that make one mana each: "Rock" makes {C}, "Garnet" {R}, "Onyx" {B}.
fn rocks() -> Vec<Json> {
    vec![
        mana_rock("Rock", "{C}"),
        mana_rock("Garnet", "{R}"),
        mana_rock("Onyx", "{B}"),
    ]
}

fn table(more: Vec<Json>) -> Setup {
    let small = [creature("Bear", 2, 2), keywords(creature("Bird", 1, 1), &["flying"])];
    game(rocks().into_iter().chain(small).chain(more).collect())
}

/// A sorcery that destroys its targets.
fn doom(cost: &str, targets: Json, change: Json) -> Json {
    card(
        "Doom",
        json!({"cost": cost, "types": ["sorcery"], "abilities": [{"change_cost": change}],
            "spell": {"targets": [targets], "effects": [{"destroy": {"target": 0}}]}}),
    )
}

fn lord(change: Json) -> Json {
    card(
        "Lord",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": change}]}),
    )
}

fn tapped(t: &Table, names: &[&str]) -> usize {
    let all = names.iter().flat_map(|n| t.all_on_field(n));
    all.filter(|id| t.game.object(*id).unwrap().tapped).count()
}

fn targets(t: &Table) -> Vec<Target> {
    let what = |c: &Choice| match c {
        Choice::Target(t) => Some(*t),
        _ => None,
    };
    t.options().iter().filter_map(what).collect()
}

const FLYING: &str = "flying";

/// Rule 601.2f: the cost is determined after the targets are chosen.
#[test]
fn less_if_it_targets_something() {
    let doom = doom(
        "{4}",
        json!({"what": a_creature()}),
        json!({"spells": "this", "by": -2, "targets": {"keyword": FLYING}}),
    );
    // With two mana, only the creature with flying can be the target.
    let mut t = table(vec![doom.clone()])
        .field(A, &["Rock", "Rock"])
        .field(B, &["Bear", "Bird"])
        .hand(A, &["Doom"])
        .start();
    t.submit(
        t.options()
            .iter()
            .find(|c| matches!(c, Choice::Cast(_)))
            .unwrap()
            .clone(),
    );
    assert_eq!(targets(&t), [t.target("Bird")]);
    t.submit(Choice::Target(t.target("Bird")));
    t.whatever();
    t.resolve();
    assert!(!t.lives("Bird"));
    // With four, both can.
    let mut t = table(vec![doom.clone()])
        .field(A, &["Rock"; 4])
        .field(B, &["Bear", "Bird"])
        .hand(A, &["Doom", "Doom"])
        .start();
    t.cast(A, "Doom", &[t.target("Bird")]);
    assert_eq!(tapped(&t, &["Rock"]), 2);
    t.resolve();
    // Nothing with flying is left, so it costs {4} again.
    assert!(!t.castable("Doom"));
    let t = table(vec![doom])
        .field(A, &["Rock"; 4])
        .field(B, &["Bear"])
        .hand(A, &["Doom"])
        .start();
    assert!(t.castable("Doom"));
}

#[test]
fn more_for_each_target_beyond_the_first() {
    let doom = doom(
        "{1}",
        json!({"what": a_creature(), "min": 0, "max": 9}),
        json!({"spells": "this", "more": "{R}", "each_target": true}),
    );
    let start = |mana: &[&str]| {
        table(vec![doom.clone()])
            .field(A, mana)
            .field(B, &["Bear", "Bear", "Bird"])
            .hand(A, &["Doom"])
            .start()
    };
    let mut t = start(&["Rock", "Garnet", "Garnet"]);
    let bears: Vec<_> = t.all_on_field("Bear").into_iter().map(Target::Object).collect();
    t.cast(A, "Doom", &[bears[0], bears[1], t.target("Bird")]);
    assert_eq!(tapped(&t, &["Rock", "Garnet"]), 3);
    t.resolve();
    assert!(!t.lives("Bear") && !t.lives("Bird"));
    // The second target can't be paid for here.
    let mut t = start(&["Rock", "Rock"]);
    t.cast(A, "Doom", &[t.target("Bird")]);
    assert_eq!(tapped(&t, &["Rock"]), 1);
    // No target is no reason to pay less.
    let mut t = start(&["Rock"]);
    t.cast(A, "Doom", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 1);
}

/// Spells of opponents that target it cost more. Somebody else is a target
/// that costs nothing more.
#[test]
fn more_for_targeting_something() {
    let doom = doom("{1}", json!({"what": a_creature()}), json!({"spells": "this"}));
    let guard = with(
        creature("Guard", 1, 1),
        json!({"abilities": [{"change_cost": {"spells": "any", "who": "opponent", "targets": "this", "by": 2}}]}),
    );
    let mut t = table(vec![doom.clone(), guard.clone()])
        .field(A, &["Rock"])
        .field(B, &["Guard", "Bear"])
        .hand(A, &["Doom"])
        .start();
    t.submit(
        t.options()
            .iter()
            .find(|c| matches!(c, Choice::Cast(_)))
            .unwrap()
            .clone(),
    );
    assert_eq!(targets(&t), [t.target("Bear")]);
    let t = table(vec![doom, guard])
        .field(A, &["Rock", "Rock"])
        .field(B, &["Guard"])
        .hand(A, &["Doom"])
        .start();
    assert!(!t.castable("Doom"));
}

/// Rules 118.7b and 118.7c: coloured mana that is not in the cost takes away
/// generic mana, unless the effect says otherwise.
#[test]
fn less_coloured_mana() {
    let price = |cost: &str, change: Json| {
        let spell = card(
            "Spell",
            json!({"cost": cost, "types": ["creature"], "power": 1, "toughness": 1}),
        );
        let t = table(vec![spell, lord(change)])
            .field(A, &["Lord", "Rock", "Rock", "Rock", "Garnet", "Garnet", "Onyx", "Onyx"])
            .hand(A, &["Spell"])
            .start();
        t.game.view(A).casting[0].mana.to_string()
    };
    let less = |mana: &str| json!({"spells": {"type": "creature"}, "less": mana});
    assert_eq!(price("{2}{R}", less("{R}")), "{2}");
    assert_eq!(price("{2}{R}", less("{R}{R}")), "{1}");
    assert_eq!(price("{2}{R}", less("{B}")), "{1}{R}");
    assert_eq!(price("{2}{R}", less("{B}{R}{1}")), "{0}");
    assert_eq!(price("{1}{B/R}{R}", less("{R}")), "{1}{B/R}");
    assert_eq!(price("{1}{B/R}", less("{R}")), "{1}");
    let only = json!({"spells": "any", "less": "{B}{R}", "only_colored": true});
    assert_eq!(price("{2}{R}", only), "{2}");
    assert_eq!(
        price("{R}", json!({"spells": "any", "more": "{B}", "by": 1})),
        "{1}{R}{B}"
    );
    assert_eq!(
        price("{R}", json!({"spells": "any", "more": "{B}", "times": 2})),
        "{R}{B}{B}"
    );
    assert_eq!(price("{R}", json!({"spells": "any", "at_least": 3})), "{2}{R}");
    assert_eq!(price("{4}", json!({"spells": "any", "at_least": 3})), "{4}");
}

/// Cards that make others cheaper don't do it while they are cast themselves.
#[test]
fn a_lord_in_the_hand_does_nothing() {
    let c = with(
        lord(json!({"spells": {"type": "enchantment"}, "by": -1})),
        json!({"cost": "{2}"}),
    );
    let mut t = table(vec![c]).field(A, &["Rock"; 4]).hand(A, &["Lord", "Lord"]).start();
    assert_eq!(t.game.view(A).casting[0].mana.to_string(), "{2}");
    t.cast_and_resolve(A, "Lord", &[]);
    assert_eq!(t.game.view(A).casting[0].mana.to_string(), "{1}");
}

/// Only what is cast from the graveyard.
#[test]
fn cheaper_from_somewhere_else() {
    let c = with(
        creature("Ghoul", 1, 1),
        json!({"cost": "{3}", "keywords": [{"escape": "{3}"}]}),
    );
    let change = json!({"spells": "any", "from": ["graveyard"], "by": -1});
    let mut t = table(vec![c, lord(change)])
        .field(A, &["Lord", "Rock", "Rock"])
        .hand(A, &["Ghoul"]);
    t.seat(A).graveyard = vec!["Ghoul".into()];
    let t = t.start();
    assert_eq!(t.ways("Ghoul"), [("Ghoul".to_string(), "escape".to_string())]);
}

// ---- Abilities ----

/// "{3}: You gain 1 life", with more fields.
fn shrine(name: &str, more: Json) -> Json {
    let mut a = json!({"cost": [{"mana": "{3}"}], "do": {"effects": [{"gain_life": {"amount": 1}}]}});
    a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    card(name, json!({"types": ["artifact"], "abilities": [{"activated": a}]}))
}

#[test]
fn an_ability_that_costs_less_for_each_creature() {
    let by = json!({"times": [-1, {"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}]});
    let mut t = table(vec![shrine("Shrine", json!({"costs": [{"by": by}]}))])
        .field(A, &["Shrine", "Rock", "Bear", "Bear"])
        .start();
    t.activate(A, "Shrine", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 1);
    t.resolve();
    assert_eq!(t.life(A), 21);
}

/// "Can't reduce the mana in that cost to less than one mana."
#[test]
fn cheaper_abilities_of_others() {
    let change = json!({"abilities": {"type": "artifact"}, "by": -5, "keeps": 1});
    let mut t = table(vec![shrine("Shrine", json!({})), lord(change)])
        .field(A, &["Lord", "Shrine", "Rock", "Rock"])
        .start();
    t.activate(A, "Shrine", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 1);
}

/// Abilities cost more, except for mana abilities.
#[test]
fn abilities_that_cost_more() {
    let change = json!({"abilities": "any", "who": "any", "by": 2, "except_mana": true});
    let filter = card(
        "Prism",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [{"mana": "{1}"}], "do": {"effects": [{"add_mana": {"mana": ["{R}"]}}]}}}]}),
    );
    let start = |n| {
        let field = [vec!["Lord", "Shrine", "Prism"], vec!["Rock"; n]].concat();
        table(vec![shrine("Shrine", json!({})), filter.clone(), lord(change.clone())])
            .field(A, &field)
            .start()
    };
    assert_eq!(start(4).activations("Shrine"), []);
    assert_eq!(start(5).activations("Shrine").len(), 1);
    assert_eq!(start(1).activations("Prism").len(), 1);
}

/// "Equip abilities you activate that target this cost {1} less."
#[test]
fn cheaper_equip() {
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{2}"}]}),
    );
    let knight = with(
        creature("Knight", 2, 2),
        json!({"abilities": [{"change_cost": {"abilities": "any", "called": "equip", "targets": "this", "by": -1}}]}),
    );
    let mut t = table(vec![sword, knight, shrine("Shrine", json!({}))])
        .field(A, &["Knight", "Bear", "Sword", "Shrine", "Rock"])
        .start();
    // Only one mana, so only the Knight can be equipped, and nothing else is cheaper.
    assert_eq!(t.activations("Shrine"), []);
    t.submit(t.activations("Sword")[0].clone());
    assert_eq!(targets(&t), [t.target("Knight")]);
    t.submit(Choice::Target(t.target("Knight")));
    t.whatever();
    t.resolve();
    assert_eq!(t.object("Sword").attached_to, Some(t.on_field("Knight")));
}

/// Rule 702.193: once only, and cheaper by the mana cost of the permanent in
/// the turn that it entered.
#[test]
fn power_up() {
    let a = json!({"activated": {
        "cost": [{"mana": "{4}{R}{R}"}], "called": "power_up", "only_once": true,
        "costs": [{"if": {"matches": ["this", {"this_turn": {"enters": "any"}}]}, "less_cost_of": "this"}],
        "do": {"effects": [{"put_counters": {"on": "this", "count": 2, "kind": "+1/+1"}}]}}});
    let hero = with(creature("Hero", 2, 2), json!({"cost": "{2}{R}", "abilities": [a]}));
    let mut t = table(vec![hero])
        .field(A, &["Rock", "Rock", "Rock", "Rock", "Garnet", "Garnet"])
        .hand(A, &["Hero"])
        .start();
    t.cast_and_resolve(A, "Hero", &[]);
    assert_eq!(tapped(&t, &["Rock", "Garnet"]), 3);
    t.activate(A, "Hero", &[]);
    assert_eq!(tapped(&t, &["Rock", "Garnet"]), 6);
    t.resolve();
    assert_eq!(t.pt("Hero"), (4, 4));
    // Later it would cost the whole {4}{R}{R}, but it was used already.
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.activations("Hero"), []);
}

/// It costs less for a while, for the player and not only for one permanent.
#[test]
fn cheaper_spells_this_turn() {
    let sale = instant(
        "Sale",
        &[],
        json!([{"rules_for": {"players": "you", "rules": [{"change_cost": {"spells": {"type": "creature"}, "by": -2}}], "until": "end_of_turn"}}]),
    );
    let ogre = with(creature("Ogre", 3, 3), json!({"cost": "{3}"}));
    let mut t = table(vec![sale, ogre])
        .field(A, &["Rock"])
        .hand(A, &["Sale", "Ogre"])
        .hand(B, &["Ogre"])
        .field(B, &["Rock"])
        .start();
    assert!(!t.castable("Ogre"));
    t.cast_and_resolve(A, "Sale", &[]);
    assert!(t.castable("Ogre"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Ogre"));
}

/// "Whenever you activate an equip ability".
#[test]
fn triggers_when_abilities_are_activated() {
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    );
    let walker = card(
        "Walker",
        json!({"types": ["planeswalker"], "loyalty": 3, "abilities": [
            {"activated": {"cost": [{"loyalty": 1}], "do": {"effects": [{"scry": 1}]}}}]}),
    );
    let mut t = table(vec![
        sword,
        walker,
        watcher("Any", json!({"activates": {"not_mana": true}})),
        watcher("Equips", json!({"activates": {"called": "equip"}})),
        watcher(
            "Loyal",
            json!({"activates": {"called": "loyalty", "of": {"type": "planeswalker"}}}),
        ),
        watcher("Theirs", json!({"activates": {"who": "opponent"}})),
        watcher("Aimed", json!({"activates": {"targets": {"type": "creature"}}})),
    ])
    .field(
        A,
        &["Bear", "Sword", "Walker", "Any", "Equips", "Loyal", "Aimed", "Garnet"],
    )
    .field(B, &["Theirs"])
    .start();
    t.activate(A, "Sword", &[t.target("Bear")]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 21));
    t.activate(A, "Walker", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (25, 22));
}

/// Mana abilities count unless the text says something else, also those that
/// are used while a spell is cast.
#[test]
fn triggers_for_mana_abilities() {
    let once = card(
        "Once",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "called": "exhaust", "only_once": true,
            "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let song = with(instant("Song", &[], json!([{"scry": 1}])), json!({"cost": "{1}{G}"}));
    let mut t = table(vec![
        once,
        song,
        watcher("Any", json!({"activates": {}})),
        watcher("Other", json!({"activates": {"not_mana": true}})),
        watcher("Tired", json!({"activates": {"called": "exhaust"}})),
        watcher("Theirs", json!({"activates": {"who": "opponent"}})),
    ])
    .field(A, &["Once", "Rock", "Any", "Other", "Tired"])
    .field(B, &["Theirs"])
    .hand(A, &["Song"])
    .start();
    t.cast(A, "Song", &[]);
    t.whatever();
    t.resolve_all();
    // Two mana abilities, one of them an exhaust ability.
    assert_eq!((t.life(A), t.life(B)), (23, 22));
}

// ---- More of the same ----

/// "As an additional cost to cast this spell, you may sacrifice any number of
/// creatures. This spell costs {2} less to cast for each of them."
#[test]
fn less_for_each_sacrifice() {
    let feast = card(
        "Feast",
        json!({"cost": "{6}{R}", "types": ["sorcery"],
            "optional_costs": [{"name": "creatures", "cost": [{"sacrifice": {"what": {"type": "creature"}}}], "any_number": true}],
            "abilities": [{"change_cost": {"spells": "this", "by": {"times": [-2, {"times_paid": "creatures"}]}}}],
            "spell": {"effects": [{"gain_life": {"amount": {"times_paid": "creatures"}}}]}}),
    );
    let start = |mana: &[&str], creatures: &[&str]| {
        let field: Vec<&str> = mana.iter().chain(creatures).copied().collect();
        table(vec![feast.clone()]).field(A, &field).hand(A, &["Feast"]).start()
    };
    let numbers = |t: &Table| -> Vec<u32> {
        let n = |c: &Choice| match c {
            Choice::Number(n) => *n,
            c => panic!("{c:?}"),
        };
        t.options().iter().map(n).collect()
    };
    let begin = |t: &mut Table| {
        let cast = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Cast(_)))
            .unwrap()
            .clone();
        t.submit(cast);
        assert_eq!(t.asked(), "pay_extra");
    };
    // Three mana: at least two have to go. More than needed is fine.
    let mut t = start(&["Garnet", "Rock", "Rock"], &["Bear", "Bear", "Bird", "Bird"]);
    begin(&mut t);
    assert_eq!(numbers(&t), [2, 3, 4]);
    t.submit(Choice::Number(3));
    let bears = t.all_on_field("Bear");
    for id in [bears[0], bears[1], t.all_on_field("Bird")[0]] {
        assert_eq!(t.asked(), "sacrifice");
        t.submit(Choice::Object(id));
    }
    t.whatever();
    t.resolve();
    assert_eq!(t.life(A), 23);
    assert!(!t.lives("Bear") && t.all_on_field("Bird").len() == 1);
    assert_eq!(tapped(&t, &["Rock", "Garnet"]), 1);
    // Too few, or without the red mana that nothing takes away.
    assert!(!start(&["Garnet", "Rock"], &["Bear", "Bear"]).castable("Feast"));
    assert!(!start(&["Rock", "Rock"], &["Bear", "Bear", "Bear", "Bear"]).castable("Feast"));
    // With enough mana, none is fine.
    let mut t = start(&["Garnet", "Rock", "Rock", "Rock", "Rock", "Rock", "Rock"], &["Bear"]);
    begin(&mut t);
    assert_eq!(numbers(&t), [0, 1]);
}

/// "The next creature spell you cast this turn costs {2} less to cast."
#[test]
fn only_the_next_one() {
    let hurry = instant(
        "Hurry",
        &[],
        json!([{"rules_for": {"rules": [{"change_cost": {"spells": {"type": "creature"}, "by": -2, "next": true}}]}}]),
    );
    let song = instant("Song", &[], json!([{"gain_life": {"amount": 1}}]));
    let ogre = with(creature("Ogre", 3, 3), json!({"cost": "{3}"}));
    let mut t = table(vec![hurry, song, ogre])
        .field(A, &["Rock"; 4])
        .hand(A, &["Hurry", "Hurry", "Song", "Ogre", "Ogre"])
        .start();
    t.cast_and_resolve(A, "Hurry", &[]);
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_and_resolve(A, "Ogre", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 1);
    // The other one costs {3} again.
    t.cast_and_resolve(A, "Ogre", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 4);
    // It is only about this turn.
    t.cast_and_resolve(A, "Hurry", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Ogre"));
}

/// "Each spell a player casts costs {1} more to cast for each other spell that
/// player has cast this turn."
#[test]
fn more_for_who_casts_a_lot() {
    let damper =
        lord(json!({"spells": "any", "who": "any", "by": {"tally": {"who": "that_player", "of": "spells_cast"}}}));
    let song = instant("Song", &[], json!([{"gain_life": {"amount": 1}}]));
    let mut t = table(vec![damper, song])
        .field(A, &["Lord", "Rock", "Rock", "Rock"])
        .field(B, &["Rock"])
        .hand(A, &["Song", "Song", "Song", "Song"])
        .hand(B, &["Song", "Song"])
        .start();
    for all in [0, 1, 3] {
        t.cast_and_resolve(A, "Song", &[]);
        assert_eq!(tapped(&t, &["Rock"]), all);
    }
    t.cast_and_resolve(B, "Song", &[]);
    assert_eq!((t.life(A), t.life(B)), (23, 21));
}

/// "Costs {1} less to cast for each creature that attacked this turn", and "for
/// each opponent you attacked".
#[test]
fn less_for_who_attacked() {
    let cheer = |name: &str, change: Json| {
        card(
            name,
            json!({"cost": "{4}", "types": ["instant"], "abilities": [{"change_cost": change}],
                "spell": {"effects": [{"gain_life": {"amount": 1}}]}}),
        )
    };
    let attacks = json!({"attacks": {"type": "creature"}});
    let cards = vec![
        cheer(
            "Cheer",
            json!({"spells": "this", "by": {"times": [-1, {"objects_of": attacks}]}}),
        ),
        cheer(
            "Jeer",
            json!({"spells": "this", "by": {"times": [-1, {"players_of": attacks}]}}),
        ),
    ];
    let mut t = table(cards)
        .field(A, &["Bear", "Bird", "Rock", "Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Cheer", "Jeer"])
        .start();
    t.go_to_attackers();
    t.attack(&["Bear", "Bird"]);
    t.give_priority(A);
    t.cast_and_resolve(A, "Cheer", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 2);
    t.give_priority(A);
    t.cast_and_resolve(A, "Jeer", &[]);
    assert_eq!(tapped(&t, &["Rock"]), 5);
}
