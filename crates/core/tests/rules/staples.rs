//! Rules that only a few cards need, but cards that are played a lot.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn rule(name: &str, r: Json) -> Json {
    enchantment(name, json!([{"rules_for": {"rules": [r]}}]))
}
fn activated(cost: Json, effects: Json) -> Json {
    json!({"activated": {"cost": cost, "do": {"effects": effects}}})
}
fn colored(name: &str, cost: &str, kind: &str) -> Json {
    card(name, json!({"types": [kind], "cost": cost, "power": 1, "toughness": 1}))
}
/// Answers with "auto" when mana is to be paid.
fn pay(t: &mut Table) {
    if t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}
fn life_for(color: &str, spells: Option<Json>) -> Json {
    let mut r = json!({ "color": color });
    if let Some(s) = spells {
        r["spells"] = s;
    }
    json!({ "pays_life_for": r })
}

/// Rule 107.4f for a colour: every symbol of it, also in the cost of an ability.
#[test]
fn life_instead_of_each_black_symbol() {
    let mut t = game(vec![
        rule("Pact", life_for("B", None)),
        colored("Ghost", "{1}{B}{B}", "creature"),
        mana_rock("Rock", "{C}"),
        enchantment(
            "Well",
            json!([activated(json!([{"mana": "{B}"}]), json!([{"draw": {}}]))]),
        ),
    ])
    .field(A, &["Pact", "Rock", "Well"])
    .hand(A, &["Ghost"])
    .start();
    t.cast(A, "Ghost", &[]);
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Ghost")), (16, true));
    t.activate(A, "Well", &[]);
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (14, 1));
}

/// "As an additional cost ..., you may pay 2 life. Those spells cost {G} less":
/// one symbol for each such effect, and only for these spells.
#[test]
fn life_instead_of_one_symbol() {
    let green = || Some(json!({"all": [{"color": "G"}, {"type": "creature"}]}));
    let start = |field: &[&str], life: i32| {
        game(vec![
            rule("Pact", life_for("G", green())),
            colored("Elk", "{G}{G}", "creature"),
            colored("Growth", "{G}", "enchantment"),
            mana_rock("Rock", "{G}"),
        ])
        .field(A, field)
        .hand(A, &["Elk", "Growth"])
        .life(A, life)
        .start()
    };
    let t = start(&["Pact"], 20);
    assert!(!t.castable("Elk") && !t.castable("Growth"));
    let t = start(&["Pact", "Rock"], 1);
    assert!(!t.castable("Elk") && t.castable("Growth"));
    for field in [&["Pact", "Rock"][..], &["Pact", "Pact"]] {
        let mut t = start(field, 20);
        t.cast(A, "Elk", &[]);
        pay(&mut t);
        t.resolve_all();
        let twice = field.len() - field.iter().filter(|n| **n == "Rock").count();
        assert_eq!((t.life(A), t.lives("Elk")), (20 - 2 * twice as i32, true));
    }
}

/// Rule 702.150a: a loyalty counter less twice for each symbol paid with life.
#[test]
fn compleated() {
    let walker = card(
        "Sage",
        json!({"types": ["planeswalker"], "cost": "{G/P}{G/P}", "loyalty": 7, "keywords": ["compleated"]}),
    );
    for (rocks, loyalty, life) in [(0, 3, 16), (1, 5, 18), (2, 7, 20)] {
        let mut t = game(vec![walker.clone(), mana_rock("Rock", "{G}")])
            .field(A, &["Rock", "Rock"][..rocks])
            .hand(A, &["Sage"])
            .start();
        t.cast(A, "Sage", &[]);
        pay(&mut t);
        t.resolve_all();
        let sage = t.object("Sage").counters.get("loyalty").copied();
        assert_eq!((sage, t.life(A)), (Some(loyalty), life), "{rocks}");
    }
}

/// "Spend only black mana on X".
#[test]
fn only_this_mana_for_x() {
    let drain = card(
        "Drain",
        json!({"types": ["sorcery"], "cost": "{X}{1}{B}", "additional_costs": [{"x_of": ["B"]}],
            "spell": {"effects": [{"gain_life": {"amount": "x"}}]}}),
    );
    let mut t = game(vec![drain, mana_rock("Black", "{B}"), mana_rock("Red", "{R}")])
        .field(A, &["Black", "Black", "Black", "Red", "Red", "Red"])
        .hand(A, &["Drain"])
        .start();
    t.cast(A, "Drain", &[]);
    assert_eq!(t.asked(), "choose_x");
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    assert_eq!(most.max(), Some(2));
    t.submit(Choice::Number(2));
    pay(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

/// "Spend only mana of the chosen color to activate this ability."
#[test]
fn only_the_chosen_color() {
    let throne = card(
        "Throne",
        json!({"types": ["artifact"], "abilities": [
            {"as_enters": [{"choose": {"what": "color"}}]},
            activated(json!([{"mana": "{2}"}, "only_chosen_color"]), json!([{"draw": {}}]))]}),
    );
    for (n, color) in [(0, Color::R), (1, Color::G)] {
        let mut t = game(vec![throne.clone(), mana_rock("Green", "{G}"), mana_rock("Red", "{R}")])
            .field(A, &["Green", "Green", "Red"])
            .hand(A, &["Throne"])
            .start();
        t.cast(A, "Throne", &[]);
        t.resolve();
        t.submit(Choice::Color(color));
        assert_eq!(t.activations("Throne").len(), n, "{color:?}");
    }
}

/// Rule 602.5d: "you may activate equip abilities any time you could cast an
/// instant", and the first one for nothing.
#[test]
fn equip_at_any_time() {
    let sword = |name: &str| {
        card(
            name,
            json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{3}"}]}),
        )
    };
    let free = json!({"change_cost": {"abilities": "any", "called": "equip", "instead": "{0}",
        "if": {"not": {"at_least": [{"happened": {"activates": {"of": "any", "called": "equip"}}}, 1]}}}});
    let mut t = game(vec![
        rule("Forge", json!({"activates_as_instant": {"called": "equip"}})),
        enchantment("Gift", json!([free])),
        sword("Sword"),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Forge", "Gift", "Sword", "Bear"])
    .start();
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    let bear = t.target("Bear");
    t.activate(A, "Sword", &[bear]);
    t.resolve_all();
    assert_eq!(t.object("Sword").attached_to.map(Target::Object), Some(bear));
    // The second one costs {3}.
    t.give_priority(A);
    assert!(t.activations("Sword").is_empty());
}

/// "Creatures you control can boast twice during each of your turns."
#[test]
fn boasting_twice() {
    let boaster = with(
        creature("Bard", 2, 2),
        json!({"abilities": [{"activated": {"cost": [], "called": "boast", "once_per_turn": true,
            "if": {"matches": ["this", {"this_turn": {"attacks": "any"}}]},
            "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    let goddess = enchantment(
        "Goddess",
        json!([{"static": {"affects": {"type": "creature"}, "gives": [{"rule": "boast_twice"}]}}]),
    );
    for (field, times) in [
        (&["Bard"][..], 1),
        (&["Bard", "Goddess"], 2),
        (&["Bard", "Goddess", "Goddess"], 2),
    ] {
        let mut t = game(vec![boaster.clone(), goddess.clone()]).field(A, field).start();
        t.attack(&["Bard"]);
        for _ in 0..3 {
            if !t.activations("Bard").is_empty() {
                t.activate(A, "Bard", &[]);
                t.resolve_all();
            }
        }
        assert_eq!(t.life(A), 20 + times, "{field:?}");
    }
}

/// Rule 701.14c: they fight at the same time, each one with another creature.
#[test]
fn each_fights_another_one() {
    let war = instant(
        "War",
        &[],
        json!([
            {"pick": {"from": {"each": {"all": [{"type": "creature"}, {"controller": "opponent"}]}}, "all": true}},
            {"fight_each": {"each": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}, "different": "picked"}}
        ]),
    );
    let mut t = game(vec![
        war,
        creature("Beast", 4, 4),
        creature("Giant", 3, 5),
        creature("Elf", 1, 1),
    ])
    .field(A, &["Beast", "Beast", "Beast"])
    .field(B, &["Giant", "Elf"])
    .hand(A, &["War"])
    .start();
    t.cast(A, "War", &[]);
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    assert!(!t.lives("Elf") && t.lives("Giant"));
    let mut damage: Vec<u32> = t
        .all_on_field("Beast")
        .iter()
        .map(|b| t.game.object(*b).unwrap().damage)
        .collect();
    damage.sort();
    assert_eq!((t.object("Giant").damage, damage), (4, vec![0, 1, 3]));
}

/// "With mana cost {0} or {1}": not {W}, and not a land without any cost.
#[test]
fn an_exact_mana_cost() {
    let tutor = instant(
        "Saga",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"mana_costs": ["{0}", "{1}"]}}})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let mut s = game(vec![
        tutor,
        colored("Ring", "{1}", "artifact"),
        colored("Mox", "{0}", "artifact"),
        colored("Lotus", "{W}", "artifact"),
        colored("Orb", "{2}", "artifact"),
        with(card("Field", json!({"types": ["land"]})), json!({ "cost": null })),
    ])
    .hand(A, &["Saga"]);
    s.seat(A).graveyard = ["Ring", "Mox", "Lotus", "Orb", "Field"].map(String::from).to_vec();
    let mut t = s.start();
    let saga = t.in_hand(A, "Saga");
    t.submit(Choice::Cast(saga));
    let mut names: Vec<String> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Target(Target::Object(o)) => Some(t.game.name(*o).to_string()),
            _ => None,
        })
        .collect();
    names.sort();
    assert_eq!(names, ["Mox", "Ring"]);
}

/// A condition about the object itself: "creature with mana value less than or
/// equal to the number of cards in its controller's graveyard".
#[test]
fn what_is_true_for_it() {
    let dead = json!({"cards_in": {"zone": "graveyard", "who": {"controller_of": "whom"}}});
    let filter =
        json!({"all": [{"type": "creature"}, {"where": {"at_least": [{"count_sel": dead}, {"power_of": "whom"}]}}]});
    let mut s = game(vec![
        instant(
            "Drown",
            &[json!({ "permanent": filter })],
            json!([{"destroy": {"target": 0}}]),
        ),
        creature("Mouse", 1, 1),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Mouse", "Bear"])
    .field(B, &["Bear", "Wolf"])
    .hand(A, &["Drown"]);
    s.seat(B).graveyard = vec!["Mouse".into(), "Mouse".into()];
    let mut t = s.start();
    let drown = t.in_hand(A, "Drown");
    t.submit(Choice::Cast(drown));
    let theirs = |o: &ObjectId| t.game.controller(*o) == Some(B);
    let bear = t.all_on_field("Bear").into_iter().find(theirs).unwrap();
    let targets: Vec<&Choice> = t.options().iter().filter(|c| matches!(c, Choice::Target(_))).collect();
    assert_eq!(targets, [&Choice::Target(Target::Object(bear))]);
}

/// Rule 701.21: "can't be sacrificed" stops effects and costs, and nothing else.
#[test]
fn it_cant_be_sacrificed() {
    let rope = with(
        creature("Rope", 1, 1),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "cant_be_sacrificed"}]}},
            activated(json!(["sacrifice_this"]), json!([{"draw": {}}]))]}),
    );
    let altar = enchantment(
        "Altar",
        json!([activated(
            json!([{"sacrifice": {"what": {"type": "creature"}}}]),
            json!([{"draw": {}}])
        )]),
    );
    let mut t = game(vec![
        rope,
        altar,
        creature("Bear", 2, 2),
        instant(
            "Edict",
            &[json!({"player": "any"})],
            json!([{"sacrifice": {"who": {"target": 0}, "what": {"type": "creature"}}}]),
        ),
        instant("End", &[], json!([{"destroy": {"each": {"type": "creature"}}}])),
    ])
    .field(A, &["Rope", "Altar"])
    .field(B, &["Rope", "Bear"])
    .hand(A, &["Edict", "Edict", "End"])
    .start();
    assert!(t.activations("Altar").is_empty());
    assert!(t.all_on_field("Rope").iter().all(|r| t.activations_of(*r).is_empty()));
    for _ in 0..2 {
        t.cast_and_resolve(A, "Edict", &[Target::Player(B)]);
    }
    assert!(!t.lives("Bear"));
    assert_eq!(t.all_on_field("Rope").len(), 2);
    t.cast_and_resolve(A, "End", &[]);
    assert!(t.all_on_field("Rope").is_empty());
}

/// "Copy it that many times plus an additional time."
#[test]
fn one_more_copy() {
    let fork = instant(
        "Fork",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let heal = instant("Heal", &[], json!([{"gain_life": {"amount": 1}}]));
    for (staffs, life) in [(0, 22), (1, 23), (2, 24)] {
        let mut t = game(vec![
            fork.clone(),
            heal.clone(),
            rule("Staff", json!("copies_spells_once_more")),
        ])
        .field(A, &["Staff", "Staff"][..staffs])
        .hand(A, &["Fork", "Heal"])
        .start();
        t.cast(A, "Heal", &[]);
        let heal = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Fork", &[heal]);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// "A creature with a mana ability", also one that it only has for now.
#[test]
fn creatures_with_mana_abilities() {
    let boss = enchantment(
        "Boss",
        json!([{"static": {"affects": {"all": [{"type": "creature"}, "has_mana_ability"]}, "gives": [{"add_pt": [2, 2]}]}}]),
    );
    let mana = json!({"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}});
    let elf = with(creature("Elf", 1, 1), json!({ "abilities": [mana] }));
    let gives = instant(
        "Lesson",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{ "add_ability": mana }]}}]),
    );
    let mut t = game(vec![boss, elf, creature("Bear", 2, 2), gives])
        .field(A, &["Boss", "Elf", "Bear"])
        .hand(A, &["Lesson"])
        .start();
    assert_eq!((t.pt("Elf"), t.pt("Bear")), ((3, 3), (2, 2)));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Lesson", &[bear]);
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// "Whenever you put one or more counters on a permanent or player."
#[test]
fn counters_that_you_put() {
    let when = json!({"any_of": [{"gets_counters": {"what": "any", "by": "you"}}, {"player_gets_counters": {"who": "any", "by": "you"}}]});
    let one = json!([{"triggered": {"when": when, "one_or_more": true, "do": {"effects": [{"gain_life": {"amount": "that_much"}}]}}}]);
    let poison = instant(
        "Bite",
        &[json!({"player": "any"})],
        json!([{"get_counters": {"who": {"target": 0}, "kind": "poison", "count": 2}}]),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}}]),
    );
    let mut t = game(vec![enchantment("One", one), poison, grow, creature("Bear", 2, 2)])
        .field(A, &["One", "Bear"])
        .hand(A, &["Bite", "Grow"])
        .hand(B, &["Bite", "Grow"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Bite", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Grow", &[bear]);
    assert_eq!(t.life(A), 25);
    t.cast_and_resolve(B, "Bite", &[Target::Player(B)]);
    t.cast_and_resolve(B, "Grow", &[bear]);
    assert_eq!(t.life(A), 25);
}

/// "Each opponent chooses money or friends" is no vote: nobody has more than
/// one, and nothing happens because of it.
#[test]
fn each_of_them_chooses() {
    let party = instant(
        "Party",
        &[],
        json!([
            {"vote": {"for": {"words": ["money", "friends"]}, "choosers": "each_opponent"}},
            {"for_each": {"of": {"voters": "money"}, "do": [{"gain_life": {"amount": 1}}, {"gain_life": {"who": "that_player", "amount": 5}}]}},
            {"for_each": {"of": {"voters": "friends"}, "do": [{"lose_life": {"who": "that_player", "amount": 5}}]}}
        ]),
    );
    let mut t = game(vec![
        party,
        rule("Senate", json!({"extra_vote": {"optional": false}})),
        watcher("Clerk", json!("players_finish_voting")),
    ])
    .players(3)
    .field(A, &["Clerk"])
    .field(B, &["Senate"])
    .hand(A, &["Party"])
    .start();
    t.cast(A, "Party", &[]);
    t.resolve();
    for (p, word) in [(B, "money"), (C, "friends")] {
        assert_eq!(t.asked_player(), p);
        t.submit(Choice::Word(word.into()));
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (21, 25, 15));
}

/// Rule 702.33c: a spell with two kickers was kicked, whichever was paid.
#[test]
fn two_kickers() {
    let storm = card(
        "Storm",
        json!({"types": ["sorcery"],
            "optional_costs": [{"name": "kicker {1}", "cost": "{1}"}, {"name": "kicker {R}", "cost": "{R}"}],
            "spell": {"effects": [
                {"gain_life": {"amount": {"times_paid": "kicker"}}},
                {"if": {"is": "kicked", "then": [{"draw": {}}]}}]}}),
    );
    for paid in 0..=2 {
        let mut t = game(vec![storm.clone(), mana_rock("Rock", "{R}")])
            .field(A, &["Rock", "Rock"])
            .hand(A, &["Storm"])
            .start();
        t.cast(A, "Storm", &[]);
        for n in 0..2 {
            assert_eq!(t.asked(), "pay_extra");
            t.submit(if n < paid { Choice::Yes } else { Choice::No });
        }
        pay(&mut t);
        t.resolve_all();
        assert_eq!((t.life(A), t.hand_size(A)), (20 + paid, usize::from(paid > 0)));
    }
}

/// Rule 500.8: an extra combat phase, and what happens as it begins.
#[test]
fn at_the_beginning_of_that_combat() {
    let fury = watcher("Drum", json!({"step_begins": {"step": "begin_combat"}}));
    let again = instant(
        "Again",
        &[],
        json!([{"extra_combat": {"begins": [{"untap": {"each": {"type": "creature"}}}]}}]),
    );
    let mut t = game(vec![fury, again, creature("Bear", 2, 2)])
        .field(A, &["Drum", "Bear"])
        .hand(A, &["Again"])
        .start();
    t.attack(&["Bear"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (21, 18));
    t.cast_and_resolve(A, "Again", &[]);
    assert!(t.object("Bear").tapped);
    t.go_to_attackers();
    assert!(!t.object("Bear").tapped);
    t.attack(&["Bear"]);
    t.to(Step::End);
    assert_eq!((t.life(A), t.life(B)), (22, 16));
}

/// "Those creatures": all that one trigger is about, whenever they attacked.
#[test]
fn all_of_those() {
    let banner = json!([{"triggered": {"when": {"attacks_player": {"what": {"controller": "you"}, "whom": "any"}}, "one_or_more": true,
        "do": {"effects": [{"modify": {"what": "those", "gives": [{"add_pt": [1, 0]}]}}]}}}]);
    let mut t = game(vec![
        enchantment("Banner", banner),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Elf", 1, 1),
    ])
    .players(3)
    .field(A, &["Banner", "Bear", "Wolf", "Elf"])
    .start();
    t.go_to_attackers();
    for (name, p) in [("Bear", B), ("Wolf", B), ("Elf", C)] {
        let attacker = t.on_field(name);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(p),
        });
    }
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    // One for each player who is attacked.
    assert_eq!((t.asked().as_str(), t.options().len()), ("order_triggers", 2));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C)), (20 - 7, 18));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((t.pt("Bear"), t.pt("Elf")), ((2, 2), (1, 1)));
}

/// "As this creature transforms into ...", before anything else can happen.
#[test]
fn as_it_transforms() {
    let angel = json!({"name": "Angel", "types": ["creature"], "colors": ["W"], "power": 5, "toughness": 5,
        "abilities": [{"as_transforms": [{"gain_life": {"amount": 3}}]}]});
    let hero = with(
        creature("Hero", 1, 1),
        json!({"colors": [], "layout": "transform", "faces": [angel],
            "abilities": [activated(json!([]), json!([{"transform": "this"}]))]}),
    );
    let mut t = game(vec![hero]).field(A, &["Hero"]).start();
    t.activate(A, "Hero", &[]);
    t.resolve();
    assert!(t.lives("Angel") && t.game.stack().is_empty());
    assert_eq!(t.life(A), 23);
}
