//! Replacement and prevention effects (rules 614, 615): damage, tokens, counters
//! and life, and abilities that trigger an additional time or not at all.

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn damage(how: Json) -> Json {
    enchantment("Change", json!([{"change_damage": how}]))
}
fn bolt(n: i32) -> Json {
    with(
        instant(
            "Bolt",
            &[json!("any_target")],
            json!([{"damage": {"amount": n, "to": {"target": 0}}}]),
        ),
        json!({"colors": ["R"]}),
    )
}
fn me() -> Target {
    Target::Player(A)
}
fn you() -> Target {
    Target::Player(B)
}
/// What is left of `B` when `A` bolts them for 3 with this effect of A's in play.
fn bolted(how: Json) -> i32 {
    let mut t = game(vec![damage(how), bolt(3)])
        .field(A, &["Change"])
        .hand(A, &["Bolt"])
        .start();
    t.cast_and_resolve(A, "Bolt", &[you()]);
    t.life(B)
}

/// More or less damage, and only from some sources or to some players.
#[test]
fn how_much_damage() {
    assert_eq!(bolted(json!({"to": "opponent", "times": 2})), 14);
    assert_eq!(bolted(json!({"to": "you", "times": 2})), 17);
    assert_eq!(bolted(json!({"from": {"color": "R"}, "plus": 2})), 15);
    assert_eq!(bolted(json!({"from": {"color": "G"}, "plus": 2})), 17);
    assert_eq!(bolted(json!({"plus": -1})), 18);
    assert_eq!(bolted(json!({"combat": true, "times": 2})), 17);
    assert_eq!(bolted(json!({"combat": false, "times": 2})), 14);
    assert_eq!(bolted(json!({"at_least": 3, "becomes": 1})), 19);
    assert_eq!(bolted(json!({"at_least": 4, "becomes": 1})), 17);
    assert_eq!(bolted(json!({"at_most": 2, "becomes": 1})), 17);
    assert_eq!(bolted(json!({"becomes": {"half": {"of": "that_much"}}})), 19);
    assert_eq!(bolted(json!({"prevent": 1})), 18);
    assert_eq!(bolted(json!({"prevent": 5})), 20);
    assert_eq!(bolted(json!({"prevent": {"plus": ["that_much", -1]}})), 19);
    let opponent = json!({"players": "each_opponent", "permanents": {"controller": "opponent"}});
    assert_eq!(bolted(json!({"to": opponent, "times": 3})), 11);
    assert_eq!(bolted(json!({"to": {"permanents": "any"}, "times": 3})), 17);
    assert_eq!(bolted(json!({"if": "your_turn", "times": 3})), 11);
}

/// "Prevent that damage. Put a +1/+1 counter on it for each 1 damage prevented this
/// way", and damage that can't be prevented (rule 615.12).
#[test]
fn prevented_and_then() {
    let how = json!({"to": {"permanents": "this"}, "prevent": "that_much",
                     "then": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": "that_much"}}]});
    let hydra = with(creature("Hydra", 1, 1), json!({"abilities": [{"change_damage": how}]}));
    let sure = json!([{"damage": {"amount": 2, "to": {"target": 0}, "for_sure": true}}]);
    let mut t = game(vec![hydra, bolt(3), instant("Sure", &[json!("any_target")], sure)])
        .field(A, &["Hydra"])
        .hand(A, &["Bolt", "Sure"])
        .start();
    t.cast_and_resolve(A, "Bolt", &[t.target("Hydra")]);
    assert_eq!(t.pt("Hydra"), (4, 4));
    t.cast_and_resolve(A, "Sure", &[t.target("Hydra")]);
    assert_eq!((t.pt("Hydra"), t.object("Hydra").damage), ((4, 4), 2));
}

/// The same for several sources at once: `that` is each of them.
#[test]
fn it_hits_back() {
    let how = json!({"to": "you", "prevent": "that_much",
                     "then": [{"damage": {"amount": "that_much", "to": "that"}}]});
    let mut t = game(vec![damage(how), creature("Bear", 2, 2), creature("Ox", 3, 5)])
        .field(A, &["Bear", "Ox"])
        .field(B, &["Change"])
        .start();
    t.go_to_attackers();
    t.attack(&["Bear", "Ox"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.lives("Bear"), t.object("Ox").damage), (20, false, 3));
}

fn shield(how: Json, more: Json) -> Json {
    let mut all = json!({"how": how});
    all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    instant("Shield", &[], json!([{"change_damage": all}]))
}

/// "The next time", "the next 4 damage", and "this turn".
#[test]
fn shields() {
    let left = |more: Json| {
        let mut t = game(vec![
            shield(json!({"to": "you", "prevent": "that_much"}), more),
            bolt(3),
        ])
        .hand(A, &["Shield", "Bolt", "Bolt", "Bolt"])
        .start();
        t.cast_and_resolve(A, "Shield", &[]);
        for _ in 0..2 {
            t.cast_and_resolve(A, "Bolt", &[me()]);
        }
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast_and_resolve(A, "Bolt", &[me()]);
        t.life(A)
    };
    assert_eq!(left(json!({})), 17);
    assert_eq!(left(json!({"next": true})), 14);
    assert_eq!(left(json!({"amount": 4})), 15);
    assert_eq!(left(json!({"until": "your_next_turn"})), 20);
}

/// The next time is over after the first damage, also if it was not prevented
/// but doubled.
#[test]
fn doubled_the_next_time() {
    let mut t = game(vec![shield(json!({"times": 2}), json!({"next": true})), bolt(3)])
        .hand(A, &["Shield", "Bolt", "Bolt"])
        .start();
    t.cast_and_resolve(A, "Shield", &[]);
    t.cast_and_resolve(A, "Bolt", &[you()]);
    t.cast_and_resolve(A, "Bolt", &[you()]);
    assert_eq!(t.life(B), 20 - 6 - 3);
}

/// Rule 614.9: damage is dealt to something else instead, if that is still there.
#[test]
fn dealt_to_something_else() {
    let how = json!({"to": "you", "onto": {"each": {"named": "Guard"}}});
    let mut t = game(vec![damage(how), bolt(3), creature("Guard", 1, 3)])
        .field(A, &["Change", "Guard"])
        .hand(B, &["Bolt", "Bolt"])
        .start();
    t.cast_and_resolve(B, "Bolt", &[me()]);
    assert_eq!((t.life(A), t.lives("Guard")), (20, false));
    t.cast_and_resolve(B, "Bolt", &[me()]);
    assert_eq!(t.life(A), 17);
}

fn token(name: &str, types: Json) -> Json {
    card(
        name,
        with(json!({"types": types, "token": true, "colors": []}), json!({})),
    )
}
fn makes(token: &str, n: u32) -> Json {
    instant("Make", &[], json!([{"create_token": {"token": token, "count": n}}]))
}
/// How many Clues, Foods and Gems A gets for `n` of `token`.
fn made(changes: &[Json], what: &str, n: u32) -> [usize; 3] {
    let mut cards = vec![
        token("Clue", json!(["artifact"])),
        token("Food", json!(["artifact"])),
        token("Gem", json!(["enchantment"])),
        makes(what, n),
    ];
    let names: Vec<String> = (0..changes.len()).map(|i| format!("Change {i}")).collect();
    for (name, how) in names.iter().zip(changes) {
        cards.push(enchantment(name, json!([{"change_tokens": how}])));
    }
    let names: Vec<&str> = names.iter().map(|n| &n[..]).collect();
    let mut t = game(cards).field(A, &names).hand(A, &["Make"]).start();
    t.cast_and_resolve(A, "Make", &[]);
    ["Clue", "Food", "Gem"].map(|k| t.all_on_field(k).len())
}

/// Each effect applies once, in the order that gives the most tokens.
#[test]
fn other_tokens() {
    let twice = json!({"times": 2});
    let food_too = json!({"also": ["Food"]});
    let gems = json!({"also": ["Gem"], "as_many": true});
    let one_of_each = json!({"what": {"any_of": [{"named": "Clue"}, {"named": "Food"}]}, "into": ["Clue", "Food"]});
    let artifacts = json!({"what": {"type": "artifact"}, "plus": 1});
    assert_eq!(made(std::slice::from_ref(&twice), "Clue", 2), [4, 0, 0]);
    assert_eq!(made(std::slice::from_ref(&food_too), "Clue", 2), [2, 1, 0]);
    assert_eq!(made(std::slice::from_ref(&gems), "Clue", 2), [2, 0, 2]);
    assert_eq!(made(std::slice::from_ref(&one_of_each), "Clue", 2), [2, 2, 0]);
    assert_eq!(made(std::slice::from_ref(&one_of_each), "Gem", 2), [0, 0, 2]);
    assert_eq!(made(&[one_of_each.clone(), one_of_each.clone()], "Food", 1), [2, 2, 0]);
    assert_eq!(made(&[twice.clone(), food_too, one_of_each], "Clue", 1), [4, 4, 0]);
    assert_eq!(made(&[artifacts.clone(), gems, twice], "Gem", 1), [0, 0, 4]);
    assert_eq!(made(&[artifacts], "Food", 1), [0, 2, 0]);
}

/// Counters depend on who puts them there, and can become fewer.
#[test]
fn more_or_fewer_counters() {
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}}]),
    );
    let size = |how: Json, by: PlayerId| {
        let change = enchantment("Change", json!([{"change_counters": with(json!({"on": "any"}), how)}]));
        let mut t = game(vec![change, grow.clone(), creature("Bear", 2, 2)])
            .field(A, &["Change", "Bear"])
            .hand(by, &["Grow"])
            .start();
        t.cast_and_resolve(by, "Grow", &[t.target("Bear")]);
        t.pt("Bear").0 - 2
    };
    assert_eq!(size(json!({"times": 2}), B), 6);
    assert_eq!(size(json!({"times": 2, "by": "you"}), A), 6);
    assert_eq!(size(json!({"times": 2, "by": "you"}), B), 3);
    assert_eq!(size(json!({"half": true, "by": "opponent"}), B), 1);
    assert_eq!(size(json!({"plus": -1}), A), 2);
    assert_eq!(size(json!({"plus": 1, "if": {"not": "your_turn"}}), A), 3);
}

/// Damage makes a player lose life, and so more of it.
#[test]
fn more_life_lost() {
    let blood = enchantment(
        "Change",
        json!([{"change_life_loss": {"who": "opponent", "times": 2, "if": "your_turn"}}]),
    );
    let drain = instant(
        "Drain",
        &[],
        json!([{"lose_life": {"who": "each_player", "amount": 2}}]),
    );
    let mut t = game(vec![blood, drain, bolt(3)])
        .field(A, &["Change"])
        .hand(A, &["Drain", "Bolt", "Bolt"])
        .start();
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!((t.life(A), t.life(B)), (18, 16));
    t.cast_and_resolve(A, "Bolt", &[you()]);
    assert_eq!(t.life(B), 10);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(A, "Bolt", &[you()]);
    assert_eq!(t.life(B), 7);
}

fn again(what: Json) -> Json {
    enchantment("Again", json!([{"triggers_again": what}]))
}
fn bell(name: &str, what: Json) -> Json {
    enchantment(
        name,
        json!([trigger(json!({"enters": what}), json!([{"gain_life": {"amount": 1}}]))]),
    )
}
fn blink(name: &str) -> Json {
    with(creature(name, 1, 1), json!({"cost": "{0}"}))
}

/// "If a creature entering causes a triggered ability of a permanent you control to
/// trigger, that ability triggers an additional time."
#[test]
fn an_additional_time() {
    let gained = |what: Json, field: &[&str], other: &[&str]| {
        let mut t = game(vec![
            again(what),
            bell("Bell", json!({"type": "creature"})),
            blink("Elk"),
        ])
        .field(A, field)
        .field(B, other)
        .hand(A, &["Elk"])
        .start();
        t.cast_and_resolve(A, "Elk", &[]);
        t.resolve_all();
        (t.life(A) - 20, t.life(B) - 20)
    };
    let creatures = json!({"of": {"controller": "you"}, "by": {"enters": {"type": "creature"}}});
    assert_eq!(gained(creatures.clone(), &["Bell"], &["Bell"]), (1, 1));
    assert_eq!(gained(creatures.clone(), &["Bell", "Again"], &["Bell"]), (2, 1));
    assert_eq!(gained(creatures, &["Bell", "Bell", "Again", "Again"], &[]), (6, 0));
    let lands = json!({"of": {"controller": "you"}, "by": {"enters": {"type": "land"}}});
    assert_eq!(gained(lands, &["Bell", "Again"], &[]), (1, 0));
    assert_eq!(
        gained(json!({"of": {"named": "Bell"}}), &["Bell", "Again"], &["Bell"]),
        (2, 2)
    );
}

/// "Whenever one or more" counts everything, each time that it triggers.
#[test]
fn one_or_more_again() {
    let many = json!({"triggered": {"when": {"enters": {"type": "creature"}}, "one_or_more": true,
                                    "do": {"effects": [{"gain_life": {"amount": "that_much"}}]}}});
    let two = instant("Make", &[], json!([{"create_token": {"token": "Imp", "count": 3}}]));
    let imp = json!({"name": "Imp", "types": ["creature"], "power": 1, "toughness": 1, "token": true, "colors": []});
    let mut t = game(vec![again(json!({})), enchantment("Many", json!([many])), two, imp])
        .field(A, &["Many", "Again"])
        .hand(A, &["Make"])
        .start();
    t.cast_and_resolve(A, "Make", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 26);
}

/// "Creatures entering don't cause abilities to trigger."
#[test]
fn nothing_triggers() {
    let quiet = |of: Json| {
        enchantment(
            "Quiet",
            json!([{"stops_triggers": with(json!({"by": {"enters": {"type": "creature"}}}), of)}]),
        )
    };
    let gained = |of: Json| {
        let mut t = game(vec![quiet(of), bell("Bell", json!("any")), blink("Elk")])
            .field(A, &["Quiet", "Bell"])
            .field(B, &["Bell"])
            .hand(A, &["Elk"])
            .start();
        t.cast_and_resolve(A, "Elk", &[]);
        t.resolve_all();
        (t.life(A) - 20, t.life(B) - 20)
    };
    assert_eq!(gained(json!({})), (0, 0));
    assert_eq!(gained(json!({"of": {"controller": "opponent"}})), (1, 0));
}

/// "An effect" is not a cost, such as [+1] of a planeswalker.
#[test]
fn counters_as_a_cost() {
    let walker = json!({"name": "Walker", "types": ["planeswalker"], "loyalty": 3, "abilities": [
        {"activated": {"cost": [{"loyalty": 2}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]});
    let loyalty = |how: Json| {
        let change = enchantment(
            "Change",
            json!([{"change_counters": with(json!({"on": "any", "times": 2}), how)}]),
        );
        let mut t = game(vec![change, with(walker.clone(), json!({"cost": "{0}"}))])
            .field(A, &["Change"])
            .hand(A, &["Walker"])
            .start();
        t.cast_and_resolve(A, "Walker", &[]);
        assert_eq!(t.object("Walker").counters["loyalty"], 6);
        t.activate(A, "Walker", &[]);
        t.object("Walker").counters["loyalty"]
    };
    assert_eq!(loyalty(json!({})), 10);
    assert_eq!(loyalty(json!({"not_costs": true})), 8);
}

/// "If an opponent would gain life, that player loses that much life instead."
#[test]
fn something_else_than_life() {
    let how = json!([{"change_life_gain": {"who": "opponent", "instead": [{"lose_life": {"who": "that_player", "amount": "that_much"}}]}}]);
    let all = json!([{"gain_life": {"who": "each_player", "amount": 3}}, {"gain_life": {"amount": 1}}]);
    let mut t = game(vec![enchantment("Change", how), instant("Tea", &[], all)])
        .field(A, &["Change"])
        .hand(A, &["Tea"])
        .start();
    t.cast_and_resolve(A, "Tea", &[]);
    assert_eq!((t.life(A), t.life(B)), (24, 17));
}

/// "The next 2 damage that would be dealt to you this turn is dealt to Guard
/// instead": the rest stays, and what has changed already doesn't change again
/// (rule 614.5).
#[test]
fn a_part_of_the_damage_is_moved() {
    let how = json!({"to": "you", "onto": {"each": {"named": "Guard"}}});
    let more = damage(json!({"to": "you", "plus": 1}));
    let mut t = game(vec![
        shield(how, json!({"amount": 2})),
        more,
        bolt(3),
        creature("Guard", 1, 5),
    ])
    .field(A, &["Change", "Guard"])
    .hand(A, &["Shield", "Bolt", "Bolt"])
    .start();
    t.cast_and_resolve(A, "Shield", &[]);
    t.cast(A, "Bolt", &[me()]);
    t.resolve();
    // First one more, then the shield, or the other way round.
    assert_eq!(t.asked(), "order_replacements");
    assert_eq!(t.options().len(), 2);
    let first = t.options()[0].clone();
    t.submit(first);
    assert_eq!((t.life(A), t.object("Guard").damage), (18, 2));
    t.cast_and_resolve(A, "Bolt", &[me()]);
    assert_eq!((t.life(A), t.object("Guard").damage), (14, 2));
}

/// "The next time a source of your choice would deal damage to you this turn,
/// prevent that damage": a spell can be that source, too (rule 609.7).
#[test]
fn a_source_of_your_choice() {
    let sources = json!({"together": [{"each": "any"}, {"cards_in": {"zone": "stack", "who": "each_player"}}]});
    let circle = json!([
        {"pick": {"from": sources, "what": {"color": "R"}}},
        {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much"}, "next": true}}
    ]);
    let red = |name: &str| with(creature(name, 2, 2), json!({"colors": ["R"]}));
    let mut t = game(vec![
        instant("Circle", &[], circle),
        bolt(3),
        red("Imp"),
        creature("Bear", 2, 2),
    ])
    .field(B, &["Imp", "Bear"])
    .hand(A, &["Circle"])
    .hand(B, &["Bolt", "Bolt"])
    .start();
    t.cast(B, "Bolt", &[me()]);
    t.cast(A, "Circle", &[]);
    t.resolve();
    assert_eq!(names(&t), ["Bolt", "Imp"]);
    choose(&mut t, "Bolt");
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(B, "Bolt", &[me()]);
    assert_eq!(t.life(A), 17);
}

/// A circle against red sources.
fn circle() -> Json {
    let red = json!({"color": "R"});
    instant(
        "Circle",
        &[],
        json!([
            {"pick": {"from": "damage_sources", "what": red}},
            {"change_damage": {
                "how": {"from": {"all": [{"is": "picked"}, red]}, "to": "you", "prevent": "that_much"},
                "next": true
            }}
        ]),
    )
}

/// What an ability on the stack is from can be chosen although it is gone
/// (rule 609.7a).
#[test]
fn a_source_that_is_gone() {
    let fanatic = json!([{"activated": {
        "cost": ["sacrifice_this"],
        "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}
    }}]);
    let red = |card: Json| with(card, json!({"colors": ["R"]}));
    let mut t = game(vec![
        circle(),
        red(with(creature("Fanatic", 1, 1), json!({"abilities": fanatic}))),
        red(creature("Imp", 2, 2)),
        creature("Bear", 2, 2),
    ])
    .field(B, &["Fanatic", "Imp", "Bear"])
    .hand(A, &["Circle"])
    .start();
    t.activate(B, "Fanatic", &[me()]);
    t.cast(A, "Circle", &[]);
    t.resolve();
    assert_eq!(names(&t), ["Fanatic", "Imp"]);
    choose(&mut t, "Fanatic");
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// A permanent spell can be chosen, and then it is about the permanent, too, but
/// not about what the card is later (rules 400.7c, 609.7a).
#[test]
fn a_source_that_resolves() {
    let burns = json!([{"triggered": {
        "when": {"enters": "this"},
        "do": {"effects": [{"damage": {"amount": 3, "to": "each_opponent"}}]}
    }}]);
    let giant = with(creature("Giant", 3, 3), json!({"colors": ["R"], "abilities": burns}));
    let wall = instant(
        "Wall",
        &[],
        json!([
            {"pick": {"from": "damage_sources"}},
            {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much"}}}
        ]),
    );
    let bounce = instant(
        "Bounce",
        &[json!({"permanent": {"type": "creature"}})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let mut t = game(vec![giant, wall, bounce])
        .hand(A, &["Giant"])
        .hand(B, &["Wall", "Bounce"])
        .start();
    t.cast(A, "Giant", &[]);
    t.cast(B, "Wall", &[]);
    t.resolve();
    choose(&mut t, "Giant");
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    let giant = t.target("Giant");
    t.cast_and_resolve(B, "Bounce", &[giant]);
    t.cast(A, "Giant", &[]);
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// So can an emblem, but no card in a graveyard (rule 609.7a).
#[test]
fn an_emblem_as_the_source() {
    let burns = json!({"triggered": {
        "when": {"step_begins": {"step": "upkeep"}},
        "do": {"effects": [{"damage": {"amount": 1, "to": "each_opponent"}}]}
    }});
    let mut t = game(vec![
        instant("Oath", &[], json!([{"emblem": {"abilities": [burns]}}])),
        instant(
            "Shield",
            &[],
            json!([
                {"pick": {"from": "damage_sources"}},
                {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much"}}}
            ]),
        ),
        creature("Bear", 2, 2),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Shield"])
    .hand(B, &["Oath"])
    .start();
    t.cast_and_resolve(B, "Oath", &[]);
    t.cast_and_resolve(A, "Shield", &[]);
    assert_eq!(names(&t), ["Bear", "Emblem", "Shield"]);
    let asked = t.game.question(t.game.decision().unwrap());
    assert_eq!(asked, "Choose a source of damage for Shield: prevent damage from it.");
    choose(&mut t, "Emblem");
}

/// The shield looks at the source again as it would deal damage. If it is no
/// red one any more, the damage is dealt and the shield stays (rule 609.7b).
#[test]
fn a_source_that_has_changed() {
    let paint = |name: &str, to: &str| {
        instant(
            name,
            &[json!({"permanent": {"type": "creature"}})],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"set_colors": [to]}], "until": "end_of_turn"}}]),
        )
    };
    let ping = json!([{"activated": {
        "cost": [{"mana": "{0}"}],
        "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}
    }}]);
    let imp = with(creature("Imp", 2, 2), json!({"colors": ["R"], "abilities": ping}));
    let mut t = game(vec![circle(), paint("Green", "G"), paint("Red", "R"), imp])
        .field(B, &["Imp"])
        .hand(A, &["Circle", "Green", "Red"])
        .start();
    t.cast_and_resolve(A, "Circle", &[]);
    let imp = t.target("Imp");
    t.cast_and_resolve(A, "Green", &[imp]);
    t.activate(B, "Imp", &[me()]);
    t.resolve();
    assert_eq!(t.life(A), 19);
    t.cast_and_resolve(A, "Red", &[imp]);
    t.activate(B, "Imp", &[me()]);
    t.resolve();
    assert_eq!(t.life(A), 19);
    t.activate(B, "Imp", &[me()]);
    t.resolve();
    assert_eq!(t.life(A), 18);
}

/// "Prevent all damage that would be dealt to those creatures this turn": the
/// ones that there are now.
#[test]
fn those_creatures() {
    let how = json!({"to": {"permanents": {"is": {"each": {"type": "creature"}}}}, "prevent": "that_much"});
    let mut t = game(vec![
        shield(how, json!({})),
        bolt(1),
        creature("Bear", 2, 2),
        creature("Ox", 3, 5),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Shield", "Ox", "Bolt", "Bolt"])
    .start();
    t.cast_and_resolve(A, "Shield", &[]);
    t.cast_and_resolve(A, "Ox", &[]);
    t.cast_and_resolve(A, "Bolt", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Bolt", &[t.target("Ox")]);
    assert_eq!((t.object("Bear").damage, t.object("Ox").damage), (0, 1));
}

/// "Prevent the next 5 damage that would be dealt to any number of targets,
/// divided as you choose": each has its own part.
#[test]
fn divided_shields() {
    let spell = json!({
        "targets": [{"what": "any_target", "min": 0, "max": 5, "divide": 5}],
        "effects": [{"prevent_divided": 0}]
    });
    let mut t = game(vec![
        card("Balm", json!({"types": ["instant"], "spell": spell})),
        bolt(3),
        creature("Ox", 3, 5),
    ])
    .field(A, &["Ox"])
    .hand(A, &["Balm", "Bolt", "Bolt"])
    .start();
    let ox = t.target("Ox");
    t.cast(A, "Balm", &[me(), ox]);
    while t.asked() != "priority" {
        let mine = t.options().iter().find(|c| format!("{c:?}").contains("4")).cloned();
        let c = mine.unwrap_or_else(|| t.options()[0].clone());
        t.submit(c);
    }
    t.resolve();
    t.cast_and_resolve(A, "Bolt", &[me()]);
    t.cast_and_resolve(A, "Bolt", &[ox]);
    let lost = [(20 - t.life(A)) as u32, t.object("Ox").damage];
    assert!(lost == [0, 2] || lost == [2, 0], "{lost:?}");
}

/// Rule 615.12: combat damage that can't be prevented, but other damage can.
#[test]
fn combat_damage_that_cannot_be_prevented() {
    let sure = json!([{"rules_for": {"who": "you", "rules": [{"cant_prevent_combat_damage": {"controller": "you"}}]}}]);
    let mut t = game(vec![
        enchantment("Sure", sure),
        damage(json!({"prevent": "that_much"})),
        bolt(3),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Sure", "Bear", "Change"])
    .hand(A, &["Bolt"])
    .start();
    t.cast_and_resolve(A, "Bolt", &[you()]);
    assert_eq!(t.life(B), 20);
    t.go_to_attackers();
    t.attack(&["Bear"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}
