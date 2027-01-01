//! More rules that only a few cards need, but cards that are played a lot.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const C: PlayerId = PlayerId(2);
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn rule(name: &str, who: &str, r: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "cost": "{0}", "abilities": [{"rules_for": {"who": who, "rules": [r]}}]}),
    )
}
/// The same rule for everybody.
fn law(name: &str, r: Json) -> Json {
    rule(name, "each_player", r)
}
fn activated(cost: Json, what: Json) -> Json {
    json!({"activated": {"cost": cost, "do": what}})
}
fn gain(amount: i32) -> Json {
    json!({"effects": [{"gain_life": {"amount": amount}}]})
}
/// Answers with "auto" when mana is to be paid.
fn pay(t: &mut Table) {
    if t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}
fn most(t: &Table) -> Option<u32> {
    let number = |c: &Choice| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    };
    t.options().iter().filter_map(number).max()
}

/// "Until your next end step": what this turn's end step starts is no longer
/// allowed in it, and what one starts lasts for the whole next turn cycle.
#[test]
fn until_your_next_end_step() {
    let dig = json!([
        {"exile": {"top_cards": {}}},
        {"may_play": {"what": "last", "until": "your_next_end_step"}}
    ]);
    let cards = || {
        vec![
            instant("Dig", &[], dig.clone()),
            instant("Spark", &[], json!([{"draw": {}}])),
        ]
    };
    let start = || {
        let mut t = game(cards()).hand(A, &["Dig"]).on_top(A, &["Spark"]);
        t.seat(A);
        t.start()
    };
    let mut t = start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert!(t.castable("Spark"));
    t.to(Step::End);
    assert!(!t.castable("Spark"));
    // During the end step: not over yet in the next upkeep, nor in the turn of
    // the other player.
    let mut t = start();
    t.to(Step::End);
    t.cast_and_resolve(A, "Dig", &[]);
    assert!(t.castable("Spark"));
    t.go_to_turn(2, Step::End);
    t.give_priority(A);
    assert!(t.castable("Spark"));
    t.go_to_turn(3, Step::PostcombatMain);
    assert!(t.castable("Spark"));
    t.to(Step::End);
    assert!(!t.castable("Spark"));
}

/// "Creature cards in graveyards and libraries can't enter the battlefield."
#[test]
fn cards_that_cant_enter() {
    let bear = creature("Bear", 2, 2);
    let rise = |name: &str, from: &str| {
        instant(
            name,
            &[json!({"card_in": {"zone": from, "filter": "any"}})],
            json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
        )
    };
    let top = instant(
        "Top",
        &[],
        json!([{"put_onto_battlefield": {"what": {"top_cards": {}}}}]),
    );
    let flash = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let cage = law(
        "Cage",
        json!({"cant_enter": {"what": {"type": "creature"}, "from": ["graveyard", "library"]}}),
    );
    let mut setup = game(vec![
        bear,
        rise("Rise", "graveyard"),
        top,
        flash,
        cage,
        mana_rock("Rock", "{C}"),
    ])
    .field(B, &["Cage"])
    .field(A, &["Bear"])
    .hand(A, &["Rise", "Rise", "Top", "Top", "Blink"])
    .on_top(A, &["Bear", "Rock"]);
    setup.seat(A).graveyard = vec!["Bear".into(), "Rock".into()];
    let mut t = setup.start();
    let there = |t: &Table, name: &str| {
        let all = t.game.player(A).graveyard.iter().copied();
        let id = all.clone().find(|o| t.game.name(*o) == name).unwrap();
        Target::Object(id)
    };
    let (dead, stone) = (there(&t, "Bear"), there(&t, "Rock"));
    t.cast_and_resolve(A, "Rise", &[dead]);
    assert!(t.in_graveyard(A, "Bear") && t.all_on_field("Bear").len() == 1);
    // It is only about creatures.
    t.cast_and_resolve(A, "Rise", &[stone]);
    assert!(t.lives("Rock"));
    t.cast_and_resolve(A, "Top", &[]);
    assert_eq!(t.all_on_field("Bear").len(), 1);
    // And only about these zones.
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Blink", &[bear]);
    assert_eq!(t.all_on_field("Bear").len(), 1);
    assert_ne!(t.target("Bear"), bear);
}

fn walker(name: &str) -> Json {
    let one = |n: i32| activated(json!([{ "loyalty": n }]), gain(1));
    card(
        name,
        json!({"types": ["planeswalker"], "loyalty": 5, "abilities": [
            one(1), one(-1), activated(json!([{"pay_life": 1}]), gain(3))
        ]}),
    )
}

/// "Players can't activate planeswalkers' loyalty abilities."
#[test]
fn no_loyalty_abilities() {
    let sun = law(
        "Sun",
        json!({"cant_activate": {"what": {"type": "planeswalker"}, "called": "loyalty"}}),
    );
    let t = game(vec![walker("Sage")]).field(A, &["Sage"]).start();
    assert_eq!(t.activations("Sage").len(), 3);
    let t = game(vec![walker("Sage"), sun]).field(A, &["Sage", "Sun"]).start();
    assert_eq!(t.activations("Sage").len(), 1);
}

/// "For each planeswalker you control, you may activate one of its loyalty
/// abilities once this turn as though none of its loyalty abilities had been
/// activated this turn": one more time for each such effect, also for those
/// that come later, and only this turn.
#[test]
fn loyalty_once_more() {
    let veil = instant(
        "Veil",
        &[],
        json!([{"modify": {
            "what": {"each": {"all": [{"type": "planeswalker"}, {"controller": "you"}]}},
            "gives": [{"more_loyalty": 1}]
        }}]),
    );
    let mut t = game(vec![walker("Sage"), walker("Seer"), veil])
        .field(A, &["Sage"])
        .hand(A, &["Veil", "Veil", "Seer"])
        .start();
    let loyal = |t: &Table, name: &str| t.activations(name).len() == 3;
    let use_it = |t: &mut Table, name: &str| {
        let first = t.activations(name)[0].clone();
        t.submit(first);
        t.resolve_all();
    };
    use_it(&mut t, "Sage");
    assert!(!loyal(&t, "Sage"));
    t.cast_and_resolve(A, "Veil", &[]);
    t.cast_and_resolve(A, "Veil", &[]);
    t.cast_and_resolve(A, "Seer", &[]);
    for name in ["Sage", "Sage", "Seer", "Seer", "Seer"] {
        assert!(loyal(&t, name));
        use_it(&mut t, name);
    }
    assert!(!loyal(&t, "Sage") && !loyal(&t, "Seer"));
    t.go_to_turn(3, Step::PrecombatMain);
    use_it(&mut t, "Sage");
    assert!(!loyal(&t, "Sage") && loyal(&t, "Seer"));
}

/// "X can't be greater than ...", for spells and for what is paid while
/// something resolves.
#[test]
fn x_at_most_so_much() {
    let two = json!({"x_at_most": {"count_sel": "each_player"}});
    let way = card(
        "Way",
        json!({"types": ["sorcery"], "cost": "{X}{1}", "additional_costs": [two.clone()],
            "spell": {"effects": [{"gain_life": {"amount": "x"}}]}}),
    );
    let toll = instant(
        "Toll",
        &[],
        json!([{"pay": {"cost": [{"mana": "{X}"}, two], "then": [{"gain_life": {"amount": "x"}}]}}]),
    );
    let start = |rocks: usize| {
        game(vec![way.clone(), toll.clone(), mana_rock("Rock", "{C}")])
            .field(A, &["Rock"; 9][..rocks])
            .hand(A, &["Way", "Toll"])
            .start()
    };
    for (rocks, x) in [(9, 2), (2, 1)] {
        let mut t = start(rocks);
        t.cast(A, "Way", &[]);
        assert_eq!((t.asked().as_str(), most(&t)), ("choose_x", Some(x)));
        t.submit(Choice::Number(x));
        pay(&mut t);
        t.resolve_all();
        assert_eq!(t.life(A), 20 + x as i32);
    }
    let mut t = start(5);
    t.cast(A, "Toll", &[]);
    t.resolve();
    if t.asked() != "choose_x" {
        t.submit(Choice::Yes);
    }
    assert_eq!((t.asked().as_str(), most(&t)), ("choose_x", Some(2)));
    t.submit(Choice::Number(2));
    pay(&mut t);
    assert_eq!(t.life(A), 22);
}

/// "You may play one of those cards."
#[test]
fn play_one_of_them() {
    let look = instant(
        "Look",
        &[],
        json!([
            {"exile": {"top_cards": {"count": 3}}},
            {"may_play": {"what": "last", "count": 1, "until": "end_of_turn"}}
        ]),
    );
    let land = card("Field", json!({"types": ["land"]}));
    let spell = |n: &str| instant(n, &[], json!([{"gain_life": {"amount": 1}}]));
    let mut t = game(vec![look, land, spell("Red"), spell("Blue"), spell("Green")])
        .hand(A, &["Look", "Look"])
        .on_top(A, &["Red", "Field", "Blue", "Green", "Red", "Blue"])
        .start();
    let playable = |t: &Table| {
        let ways = t.options().iter().filter(|c| matches!(c, Choice::PlayLand { .. }));
        ways.count() + ["Red", "Blue", "Green"].iter().filter(|n| t.castable(n)).count()
    };
    let cast = |t: &mut Table, name: &str| {
        let this = |c: &&Choice| matches!(c, Choice::Cast(o) if t.game.name(*o) == name);
        let choice = t.options().iter().find(this).cloned();
        t.submit(choice.unwrap());
        t.resolve_all();
    };
    t.cast_and_resolve(A, "Look", &[]);
    assert_eq!(playable(&t), 3);
    cast(&mut t, "Red");
    assert_eq!((t.life(A), playable(&t)), (21, 0));
    // Another such effect counts for itself.
    t.cast_and_resolve(A, "Look", &[]);
    assert_eq!(playable(&t), 3);
    cast(&mut t, "Green");
    assert_eq!((t.life(A), playable(&t)), (22, 0));
}

/// "Return it to the command zone": whoever controls it, and it is the same
/// commander as before.
#[test]
fn back_into_the_command_zone() {
    let boss = with(creature("Boss", 3, 3), json!({"supertypes": ["legendary"]}));
    let home = instant(
        "Home",
        &[a_creature()],
        json!([{"put_into_command_zone": {"target": 0}}]),
    );
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![boss, home, steal])
        .commanders(A, &["Boss"])
        .hand(A, &["Home"])
        .hand(B, &["Steal"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    assert!(t.in_command(A, "Boss").is_none());
    let boss = t.target("Boss");
    t.give_priority(B);
    t.cast(B, "Steal", &[boss]);
    t.resolve_all();
    t.give_priority(A);
    t.cast(A, "Home", &[boss]);
    t.resolve_all();
    assert!(!t.lives("Boss") && t.in_command(A, "Boss").is_some());
}

/// Rule 701.12g: a life total and the power or toughness of a creature.
#[test]
fn life_for_power() {
    let swap = |name: &str, more: Json| {
        let mut e = json!({"what": {"target": 0}});
        e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        instant(name, &[a_creature()], json!([{"exchange_life_with": e}]))
    };
    let growth = json!({"effects": [{"put_counters": {"on": "this", "kind": "+1/+1"}}]});
    let bear = with(
        creature("Bear", 2, 3),
        json!({"abilities": [activated(json!([{"pay_life": 1}]), growth)]}),
    );
    let cards = || {
        vec![
            bear.clone(),
            swap("Power", json!({})),
            swap("Skin", json!({"toughness": true})),
            swap("Theirs", json!({"who": "each_opponent"})),
            law("No More", json!("cant_gain_life")),
            law("No Less", json!("cant_lose_life")),
        ]
    };
    let start = |field: &[&str], life: i32| {
        game(cards())
            .field(A, field)
            .hand(A, &["Power", "Skin", "Theirs"])
            .life(A, 9)
            .life(B, life)
            .start()
    };
    let mut t = start(&["Bear"], 20);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Power", &[bear]);
    assert_eq!((t.life(A), t.pt("Bear")), (2, (9, 3)));
    t.cast_and_resolve(A, "Skin", &[bear]);
    assert_eq!((t.life(A), t.pt("Bear")), (3, (9, 2)));
    // A counter counts for what the player gets, and stays.
    t.activate(A, "Bear", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Bear")), (2, (10, 3)));
    t.cast_and_resolve(A, "Theirs", &[bear]);
    assert_eq!((t.life(B), t.pt("Bear")), (10, (21, 3)));
    // It happens as a whole or not at all (rule 701.12a).
    for (field, spell) in [("No Less", "Power"), ("No More", "Theirs")] {
        let mut t = start(&["Bear", field], 1);
        let bear = t.target("Bear");
        let (a, b, pt) = (t.life(A), t.life(B), t.pt("Bear"));
        t.cast_and_resolve(A, spell, &[bear]);
        assert_eq!((t.life(A), t.life(B), t.pt("Bear")), (a, b, pt), "{field}");
    }
}

/// "Each mode must target a different player", also when targets are changed.
#[test]
fn each_mode_another_player() {
    let at = |player: &str, e: Json| json!({"effects": [e], "targets": [{"what": {"player": player}, "apart": true}]});
    let modes = json!([
        at("any", json!({"gain_life": {"who": {"target": 0}, "amount": 3}})),
        at("opponent", json!({"lose_life": {"who": {"target": 0}, "amount": 2}})),
        at("any", json!({"draw": {"who": {"target": 0}}})),
    ]);
    let quill = |name: &str, more: Json| {
        let mut body = json!({"modes": modes.clone(), "choose": 2});
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        card(name, json!({"types": ["instant"], "spell": body}))
    };
    let bend = instant(
        "Bend",
        &[json!({"spell": "any"})],
        json!([{"change_targets": {"of": {"target": 0}, "new": true}}]),
    );
    let players = |t: &Table| -> Vec<PlayerId> {
        let who = |c: &Choice| match c {
            Choice::Target(Target::Player(p)) => Some(*p),
            _ => None,
        };
        t.options().iter().filter_map(who).collect()
    };
    let start = |n: usize| {
        game(vec![
            quill("Quill", json!({})),
            quill("Pen", json!({"at_least": 1})),
            bend.clone(),
        ])
        .players(n)
        .hand(A, &["Quill", "Pen", "Bend"])
        .start()
    };
    let mut t = start(3);
    t.cast(A, "Quill", &[]);
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(1));
    if t.asked() == "choose_modes" {
        t.submit(Choice::Done);
    }
    assert_eq!(players(&t), [A, B, C]);
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(players(&t), [C]);
    t.submit(Choice::Target(Target::Player(C)));
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20, 23, 18));
    // The first one must leave a player for the second.
    let mut t = start(2);
    t.cast(A, "Quill", &[]);
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(1));
    assert_eq!(players(&t), [A]);
    // Three modes don't fit two players.
    let mut t = game(vec![quill("Quill", json!({"choose": 3}))])
        .hand(A, &["Quill"])
        .start();
    assert!(!t.castable("Quill"));
    t.pass();
}

/// "You may choose two": that many or none, nothing between.
#[test]
fn two_or_none() {
    let at = |e: Json| json!({"effects": [e], "targets": [{"what": {"player": "any"}, "apart": true}]});
    let modes = json!([
        at(json!({"gain_life": {"who": {"target": 0}, "amount": 3}})),
        at(json!({"draw": {"who": {"target": 0}}})),
        at(json!({"lose_life": {"who": {"target": 0}, "amount": 1}})),
    ]);
    let dragon = with(
        creature("Dragon", 2, 5),
        json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": {
            "or_none": true, "modes": modes, "choose": 2}}}]}),
    );
    let start = || {
        let mut t = game(vec![dragon.clone()]).hand(A, &["Dragon"]).start();
        t.cast(A, "Dragon", &[]);
        t.resolve();
        t
    };
    let mut t = start();
    assert!(t.options().contains(&Choice::Done), "{}", t.asked());
    t.submit(Choice::Done);
    assert!(t.game.stack().is_empty());
    let mut t = start();
    t.submit(Choice::Mode(0));
    assert!(!t.options().contains(&Choice::Done));
    t.submit(Choice::Mode(2));
    t.submit(Choice::Target(Target::Player(A)));
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 19));
}

/// "You may spend mana as though it were mana of any color to activate those
/// abilities": only the ones that it has from the other cards.
#[test]
fn any_color_for_given_abilities() {
    let elf = with(
        creature("Elf", 1, 1),
        json!({"abilities": [activated(json!([{"mana": "{G}"}]), gain(2))]}),
    );
    let mimic = |any: Json| {
        let mut of = json!({"of": {"each": {"named": "Elf"}}, "only": "activated"});
        of.as_object_mut().unwrap().extend(any.as_object().unwrap().clone());
        with(
            creature("Mimic", 1, 1),
            json!({"abilities": [
                activated(json!([{"mana": "{R}"}]), gain(5)),
                {"static": {"affects": "this", "gives": [{"add_abilities_of": of}]}}
            ]}),
        )
    };
    for (any, ways) in [(json!({"any_mana": "color"}), 1), (json!({}), 0)] {
        let mut t = game(vec![elf.clone(), mimic(any), mana_rock("Rock", "{W}")])
            .field(A, &["Elf", "Mimic", "Rock"])
            .start();
        assert_eq!((t.activations("Elf").len(), t.activations("Mimic").len()), (0, ways));
        if ways == 1 {
            t.activate(A, "Mimic", &[]);
            pay(&mut t);
            t.resolve_all();
            assert_eq!(t.life(A), 22);
        }
    }
}

/// "You may cast this spell as though it had flash if it targets ...": the
/// target must fit when it is cast that way.
#[test]
fn flash_for_some_targets() {
    let bolt = card(
        "Bolt",
        json!({"types": ["sorcery"], "spell": {"effects": [{"damage": {"amount": 3, "to": {"target": 0}}}],
            "targets": [{"what": {"permanent": {"type": "creature"}}}]},
            "ways": [{"name": "flash", "flash": true,
                "spell": {"effects": [{"damage": {"amount": 3, "to": {"target": 0}}}],
                    "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, {"keyword": "flying"}]}}}]}}]}),
    );
    let bird = keywords(creature("Bird", 1, 1), &["flying"]);
    let mut t = game(vec![bolt, bird, creature("Bear", 2, 2)])
        .field(B, &["Bird", "Bear"])
        .hand(A, &["Bolt"])
        .start();
    assert_eq!(t.ways("Bolt").len(), 2);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert_eq!(t.ways("Bolt").len(), 1);
    let bird = t.target("Bird");
    t.cast_by_at(A, "Bolt", "flash", &[bird]);
    t.resolve_all();
    assert!(!t.lives("Bird"));
}

/// "You may pay {0} rather than pay the equip cost": the whole cost, also what
/// is not mana. A cycled card is discarded all the same.
#[test]
fn nothing_for_a_keyword_ability() {
    let first = |word: &str, did: Json| {
        json!({"change_cost": {"abilities": "any", "called": word, "instead": "{0}",
            "if": {"not": {"at_least": [{"happened": did}, 1]}}}})
    };
    let equips = json!({"activates": {"called": "equip"}});
    let axe = card(
        "Axe",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": [{"mana": "{2}"}, {"pay_life": 3}]}],
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let sand = card(
        "Sand",
        json!({"types": ["land"], "keywords": [{"cycling": [{"mana": "{1}"}, {"pay_life": 2}]}]}),
    );
    let mut t = game(vec![
        enchantment(
            "Smith",
            json!([first("equip", equips), first("cycling", json!({"cycles": {}}))]),
        ),
        axe,
        sand,
        creature("Bear", 2, 2),
    ])
    .field(A, &["Smith", "Axe", "Bear"])
    .hand(A, &["Sand", "Sand"])
    .start();
    let bear = t.target("Bear");
    t.activate(A, "Axe", &[bear]);
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Bear")), (20, (3, 3)));
    assert!(t.activations("Axe").is_empty());
    let sand = t.in_hand(A, "Sand");
    let cycle = t.activations_of(sand)[0].clone();
    t.submit(cycle);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (20, 2));
    let other = t.in_hand(A, "Sand");
    assert!(t.in_graveyard(A, "Sand"));
    assert_eq!(t.activations_of(other), []);
}

/// Before X is chosen, a spell or ability can be used if some X has targets
/// and can be paid for.
#[test]
fn targets_for_some_x() {
    let same = |more: Json| json!({"all": [more, {"mana_value_at_least": "x"}, {"mana_value_at_most": "x"}]});
    let creature_x = || json!({"permanent": same(json!({"type": "creature"}))});
    let kill = json!([{"destroy": {"target": 0}}]);
    let cost = |c: Json, cost: &str| with(c, json!({ "cost": cost }));
    let bolt = cost(instant("Unmake", &[creature_x()], kill.clone()), "{X}{1}");
    let modes = json!({"modes": [
        {"effects": kill, "targets": [{"what": creature_x()}]},
        {"effects": [{"counter": {"target": 0}}], "targets": [{"what": {"spell": same(json!("any"))}}]}
    ]});
    let charm = card("Charm", json!({"types": ["instant"], "cost": "{X}{1}", "spell": modes}));
    let wizard = |name: &str, price: Json| {
        let body = json!({"effects": kill, "targets": [{"what": creature_x()}]});
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [activated(price, body)]}),
        )
    };
    let start = |theirs: &str, rocks: usize| {
        let mine = [&["Picker", "Payer", "Sage"][..], &["Rock"; 5][..rocks]].concat();
        game(vec![
            bolt.clone(),
            charm.clone(),
            cost(creature("Ox", 2, 2), "{2}"),
            cost(creature("Whale", 9, 9), "{9}"),
            wizard("Picker", json!([{"discard": {"what": same(json!("any"))}}])),
            wizard("Payer", json!([{"mana": "{X}"}])),
            wizard("Sage", json!([{"pay_life": "x"}])),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, &mine)
        .field(B, &[theirs])
        .hand(A, &["Unmake", "Charm", "Ox"])
        .life(A, 5)
        .start()
    };
    let usable = |t: &Table| {
        let spells = ["Unmake", "Charm"].map(|n| t.castable(n));
        let abilities = ["Picker", "Payer", "Sage"].map(|n| !t.activations(n).is_empty());
        (spells, abilities)
    };
    assert_eq!(usable(&start("Whale", 5)), ([false; 2], [false; 3]));
    assert_eq!(usable(&start("Ox", 1)), ([false; 2], [true, false, true]));
    assert_eq!(usable(&start("Ox", 2)), ([false; 2], [true, true, true]));
    assert_eq!(usable(&start("Ox", 3)), ([true; 2], [true, true, true]));
    let numbers = |t: &Table| t.options().iter().filter(|c| matches!(c, Choice::Number(_))).count();
    for name in ["Unmake", "Charm"] {
        let mut t = start("Ox", 5);
        t.cast(A, name, &[]);
        if t.asked() == "choose_mode" {
            assert_eq!(t.options(), [Choice::Mode(0)]);
            t.submit(Choice::Mode(0));
        }
        assert_eq!((t.asked().as_str(), most(&t), numbers(&t)), ("choose_x", Some(2), 1));
        t.submit(Choice::Number(2));
        t.whatever();
        t.resolve_all();
        assert!(!t.lives("Ox"));
    }
    for name in ["Picker", "Payer", "Sage"] {
        let mut t = start("Ox", 5);
        let act = t.activations(name)[0].clone();
        t.submit(act);
        assert_eq!((t.asked().as_str(), most(&t), numbers(&t)), ("choose_x", Some(2), 1));
        t.submit(Choice::Number(2));
        t.whatever();
        t.resolve_all();
        assert!(!t.lives("Ox"));
        assert_eq!(t.holds(A, "Ox"), name != "Picker");
        assert_eq!(t.life(A), if name == "Sage" { 3 } else { 5 });
    }
}

/// "For each Equipment attached to it."
#[test]
fn for_each_attached_to_it() {
    let worth = json!({"count": {"all": [{"type": "enchantment"}, {"attached_to": "that"}]}});
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    let lord = enchantment(
        "Lord",
        json!([{"static": {"affects": mine, "gives": [{"add_pt": [worth, 0]}]}}]),
    );
    let aura = card(
        "Aura",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}}),
    );
    let mut t = game(vec![lord, aura, creature("Bear", 2, 2), creature("Ox", 1, 1)])
        .field(A, &["Lord", "Bear", "Ox"])
        .hand(A, &["Aura", "Aura"])
        .start();
    let bear = t.target("Bear");
    for power in [3, 4] {
        t.cast_and_resolve(A, "Aura", &[bear]);
        assert_eq!((t.pt("Bear"), t.pt("Ox")), ((power, 2), (1, 1)));
    }
}

/// Several limits on what untaps hold together, and there is no choice to
/// untap fewer (rule 502.3).
#[test]
fn only_so_many_untap() {
    let limit = |what: Json, n: u32| json!({"rules_for": {"who": "each_player", "rules": [{"untaps_at_most": {"what": what, "count": n}}]}});
    let orbs = enchantment(
        "Orbs",
        json!([limit(json!({"type": "land"}), 1), limit(json!({"type": "creature"}), 2)]),
    );
    let nap = instant("Nap", &[], json!([{"tap": {"each": {"controller": "you"}}}]));
    let mut t = game(vec![orbs, nap, creature("Bear", 2, 2)])
        .field(A, &["Orbs", "Bear", "Bear", "Bear", "Pebble", "Pebble", "Pebble"])
        .hand(A, &["Nap"])
        .start();
    t.cast_and_resolve(A, "Nap", &[]);
    t.go_to_turn(3, Step::Upkeep);
    let awake = |n: &str| {
        let all = t.all_on_field(n).into_iter();
        all.filter(|id| !t.game.object(*id).unwrap().tapped).count()
    };
    assert_eq!((awake("Bear"), awake("Pebble"), awake("Orbs")), (2, 1, 1));
}

/// Each deals its own damage, all at once, and "whom" is the one that does.
#[test]
fn several_deal_damage() {
    let charge = instant(
        "Charge",
        &[a_creature()],
        json!([{"damage": {"amount": {"power_of": "whom"}, "each": true, "to": {"target": 0},
            "from": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}}}]),
    );
    let watch = creature("Ox", 9, 9);
    let counter = trigger(
        json!({"is_dealt": {"what": "this", "source": true}}),
        json!([{"gain_life": {"amount": "that_much"}}]),
    );
    let ox = with(watch, json!({"abilities": [counter]}));
    let mut t = game(vec![charge, ox, creature("Bear", 2, 2), creature("Cat", 3, 1)])
        .field(A, &["Bear", "Cat"])
        .hand(A, &["Charge"])
        .field(B, &["Ox"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Charge", &[ox]);
    assert_eq!((t.object("Ox").damage, t.life(B)), (5, 25));
    assert_eq!(t.damage_by(t.on_field("Cat")), [(ox, 3)]);
}

/// All damage to you that is prevented at the same time is one event, whatever
/// prevents it (rule 615.13).
#[test]
fn damage_that_was_prevented() {
    let ward = enchantment(
        "Ward",
        json!([
            {"change_damage": {"from": {"type": "creature"}, "to": "you", "prevent": "that_much"}},
            trigger(json!({"damage_prevented": {}}), json!([{"draw": {}}, {"gain_life": {"amount": "that_much"}}])),
        ]),
    );
    let mut t = game(vec![ward, creature("Bear", 2, 2), creature("Cat", 3, 1)])
        .field(A, &["Bear", "Cat"])
        .field(B, &["Ward"])
        .start();
    t.go_to_attackers();
    t.attack(&["Bear", "Cat"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(B)), (25, 1));
}

/// X divided evenly among as many as there are.
#[test]
fn an_even_share() {
    let some = json!([{"what": "any_target", "min": 0, "max": 9}]);
    let share = json!({"share": {"of": 7, "parts": {"count_sel": {"target": 0}}}});
    let effects = json!([{"damage": {"amount": share, "to": {"target": 0}}}]);
    let storm = card(
        "Storm",
        json!({"types": ["instant"], "spell": {"effects": effects, "targets": some}}),
    );
    let mut t = game(vec![storm, creature("Ox", 9, 9)])
        .field(B, &["Ox"])
        .hand(A, &["Storm", "Storm"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Storm", &[ox, Target::Player(B)]);
    assert_eq!((t.object("Ox").damage, t.life(B)), (3, 17));
    t.cast_and_resolve(A, "Storm", &[]);
    assert_eq!((t.object("Ox").damage, t.life(B)), (3, 17));
}

/// A cost that gives life to an opponent needs one who can gain it.
#[test]
fn life_for_an_opponent_as_a_cost() {
    let way = json!([{"name": "other", "cost": ["promise_opponent", {"do": [{"gain_life": {"who": "promised", "amount": 3}}]}]}]);
    let gift = card(
        "Gift",
        json!({"cost": "{9}", "types": ["instant"], "ways": way, "spell": {"effects": [{"draw": {}}]}}),
    );
    let vow = enchantment("Vow", json!([{"change_life_gain": {"who": "opponent", "times": 0}}]));
    let mut t = game(vec![gift.clone(), vow.clone()]).hand(A, &["Gift"]).start();
    t.cast_by(A, "Gift", "other");
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (23, 1));
    let t = game(vec![gift, vow]).field(A, &["Vow"]).hand(A, &["Gift"]).start();
    assert!(!t.castable("Gift"));
}
