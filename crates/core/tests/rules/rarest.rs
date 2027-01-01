//! Forms for the cards that are played least: effects with abilities that end, what this created, mana
//! only from some sources, creatures that attack together, secret choices, offering, notes from a draft.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn law(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// "{T}: do this", on an artifact.
fn device(name: &str, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": effects}}}]}),
    )
}
fn land(name: &str, mana: &str, more: Json) -> Json {
    with(
        card(
            name,
            json!({"types": ["land"], "abilities": [
                {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": [mana]}}]}}}]}),
        ),
        more,
    )
}
fn bear() -> Json {
    creature("Bear", 2, 2)
}

/// "Until end of turn, if you would put one or more +1/+1 counters on a creature, put that many plus one
/// instead" is an effect with an ability that ends, no emblem.
#[test]
fn abilities_that_end() {
    let more = json!({"change_counters": {"on": {"all": [{"type": "creature"}, {"controller": "you"}]}, "kind": "+1/+1", "plus": 1}});
    let spur = instant(
        "Spur",
        &[],
        json!([{"emblem": {"abilities": [more], "text": "More counters.", "until": "end_of_turn"}}]),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![spur, grow, bear()])
        .field(A, &["Bear"])
        .hand(A, &["Spur", "Grow", "Grow"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Spur", &[]);
    assert_eq!(t.game.view(A).players[0].command.len(), 1);
    t.cast_and_resolve(A, "Grow", &[bear]);
    assert_eq!(t.pt("Bear"), (4, 4));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.game.view(A).players[0].command.len(), 0);
    t.cast_and_resolve(A, "Grow", &[bear]);
    assert_eq!(t.pt("Bear"), (5, 5));
}

/// "Put all tokens created with this into …" knows its own tokens.
#[test]
fn tokens_of_this() {
    let maker = |name: &str| {
        card(
            name,
            json!({"types": ["artifact"], "abilities": [
                {"activated": {"cost": ["tap"], "do": {"effects": [
                    {"create_token": {"token": "Rat"}}]}}},
                {"triggered": {"when": {"leaves": "this"}, "do": {"effects": [
                    {"exile": {"each": "created_with_this"}}]}}}]}),
        )
    };
    let end = instant(
        "End",
        &[json!({"permanent": {"type": "artifact"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let rat = with(creature("Rat", 1, 1), json!({"token": true}));
    let mut t = game(vec![maker("One"), maker("Two"), end, rat])
        .field(A, &["One", "Two"])
        .hand(A, &["End"])
        .start();
    t.activate(A, "One", &[]);
    t.resolve_all();
    t.activate(A, "Two", &[]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Rat").len(), 2);
    let one = t.target("One");
    t.cast_and_resolve(A, "End", &[one]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Rat").len(), 1);
}

/// "An Aura with enchant creature" and "a land that could produce {C}".
#[test]
fn what_it_enchants_and_what_it_produces() {
    let aura = |name: &str, what: &str| {
        card(
            name,
            json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": what}}),
        )
    };
    let seek = instant(
        "Seek",
        &[],
        json!([{"pick": {"from": {"cards_in": {"zone": "library", "who": "you"}}, "what": {"has_enchant": {"type": "creature"}}, "search": true}},
            {"return_to_hand": "picked"}]),
    );
    let crack = instant(
        "Crack",
        &[json!({"permanent": {"could_produce": "C"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![
        aura("Skin", "creature"),
        aura("Soil", "land"),
        seek,
        crack,
        land("Waste", "{C}", json!({})),
        land("Wood", "{G}", json!({})),
    ])
    .field(B, &["Waste", "Wood"])
    .hand(A, &["Seek", "Crack"])
    .on_top(A, &["Skin", "Soil"])
    .start();
    t.cast(A, "Seek", &[]);
    t.resolve();
    let found = t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count();
    assert_eq!(found, 1);
    t.whatever();
    assert!(t.holds(A, "Skin") && !t.holds(A, "Soil"));
    t.give_priority(A);
    let crack = t.in_hand(A, "Crack");
    t.submit(Choice::Cast(crack));
    assert_eq!(t.options().len(), 1);
    let waste = t.target("Waste");
    t.submit(Choice::Target(waste));
    t.resolve_all();
    assert!(!t.lives("Waste"));
}

/// "An opponent chooses one": they choose the mode, its targets stay the choice of the caster.
#[test]
fn modes_that_an_opponent_chooses() {
    let lore = card(
        "Lore",
        json!({"types": ["sorcery"], "spell": {"opponent_chooses": true, "modes": [
            {"effects": [{"draw": {"count": 3}}]},
            {"targets": [{"what": a_creature()}], "effects": [{"destroy": {"target": 0}}, {"draw": {"who": "that_player", "count": 1}}]}]}}),
    );
    let mut t = game(vec![lore, bear()]).field(B, &["Bear"]).hand(A, &["Lore"]).start();
    let lore = t.in_hand(A, "Lore");
    t.submit(Choice::Cast(lore));
    assert_eq!((t.asked().as_str(), t.asked_player()), ("choose_mode", B));
    let second = t.options()[1].clone();
    t.submit(second);
    assert_eq!((t.asked().as_str(), t.asked_player()), ("choose_target", A));
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    assert!(!t.lives("Bear"));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 1));
}

/// "You may spend white mana as though it were red mana."
#[test]
fn white_as_though_red() {
    let glasses = law("Glasses", json!([{"any_mana": {"only": ["W", ["R"]]}}]));
    let spell = |name: &str, cost: &str| with(creature(name, 1, 1), json!({"cost": cost}));
    for (field, can) in [
        (vec!["Plain", "Glasses"], [true, false]),
        (vec!["Plain"], [false, false]),
        (vec!["Water", "Glasses"], [false, true]),
    ] {
        let t = game(vec![
            glasses.clone(),
            spell("Red", "{R}"),
            spell("Blue", "{U}"),
            land("Plain", "{W}", json!({})),
            land("Water", "{U}", json!({})),
        ])
        .field(A, &field)
        .hand(A, &["Red", "Blue"])
        .start();
        assert_eq!([t.castable("Red"), t.castable("Blue")], can, "{field:?}");
    }
}

/// "Spend only mana from basic lands to cast this", or only if it is cast another way.
#[test]
fn only_mana_from_basics() {
    let pure = with(
        creature("Pure", 4, 4),
        json!({"cost": "{2}", "abilities": [{"only_mana_from": {"from": "basic_land"}}]}),
    );
    let fussy = with(
        creature("Fussy", 4, 4),
        json!({"cost": "{2}", "ways": [{"name": "cheap", "cost": "{1}"}],
            "abilities": [{"only_mana_from": {"from": "basic_land", "as": "cheap"}}]}),
    );
    let cards = || {
        vec![
            pure.clone(),
            fussy.clone(),
            land("Basic", "{G}", json!({"supertypes": ["basic"]})),
            land("Odd", "{G}", json!({})),
        ]
    };
    for (field, all) in [
        (vec!["Basic", "Basic"], vec!["Pure", "Fussy", "cheap"]),
        (vec!["Basic", "Odd"], vec!["Fussy", "cheap"]),
        (vec!["Odd", "Odd"], vec!["Fussy"]),
        (vec!["Basic"], vec!["cheap"]),
        (vec!["Odd"], vec![]),
    ] {
        let t = game(cards()).field(A, &field).hand(A, &["Pure", "Fussy"]).start();
        let mut can = vec![];
        for (name, way) in t.ways("Pure").into_iter().chain(t.ways("Fussy")) {
            can.push(if way.is_empty() { name } else { way });
        }
        assert_eq!(can, all, "{field:?}");
    }
    let mut t = game(cards())
        .field(A, &["Basic", "Basic", "Odd"])
        .hand(A, &["Pure"])
        .start();
    t.cast_and_resolve(A, "Pure", &[]);
    assert!(t.lives("Pure") && !t.object("Odd").tapped);
}

/// "Buyback costs cost {2} less."
#[test]
fn cheaper_buyback() {
    let crystal = law(
        "Crystal",
        json!([{"change_cost": {"spells": "any", "who": "any", "by": -2, "of_extra": "buyback"}}]),
    );
    let back = with(
        instant("Back", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{1}", "keywords": [{"buyback": "{3}"}]}),
    );
    for (rocks, crystals, can) in [(3, 0, false), (4, 0, true), (2, 1, true), (1, 1, false), (1, 2, true)] {
        let mut field = vec!["Rock"; rocks];
        field.extend(vec!["Crystal"; crystals]);
        let mut t = game(vec![crystal.clone(), back.clone(), mana_rock("Rock", "{C}")])
            .field(A, &field)
            .hand(A, &["Back"])
            .start();
        let back = t.in_hand(A, "Back");
        t.submit(Choice::Cast(back));
        let asked = t.asked() != "pay_mana" && !t.has_priority();
        assert_eq!(asked, can, "{rocks} {crystals}");
        if can {
            t.yes();
            if t.asked() == "pay_mana" {
                t.submit(Choice::AutoPay);
            }
            t.resolve_all();
            assert!(t.holds(A, "Back"));
            assert_eq!(t.life(A), 21);
        }
    }
}

/// "You may cast it if you discard a card as well. It goes to the bottom afterwards."
#[test]
fn cast_for_more_and_then_to_the_bottom() {
    let voltage = device(
        "Voltage",
        json!([{"cast": {"what": {"cards_in": {"zone": "graveyard", "who": "you"}}, "count": 1, "plus": [{"discard": {}}]}},
            {"bottom_after": "last"}]),
    );
    let zap = instant("Zap", &[], json!([{"gain_life": {"amount": 1}}]));
    let mut setup = game(vec![voltage, zap])
        .field(A, &["Voltage"])
        .hand(A, &["Zap", "Pebble"]);
    setup.seat(A).graveyard = vec!["Zap".into()];
    let mut t = setup.start();
    t.activate(A, "Voltage", &[]);
    t.resolve();
    let zap = (t
        .options()
        .iter()
        .find(|c| !matches!(c, Choice::Done | Choice::No))
        .cloned())
    .unwrap();
    t.submit(zap);
    while !t.has_priority() {
        let c = (t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Object(id) if t.game.name(*id) == "Pebble")))
        .or(t.options().first())
        .cloned();
        t.submit(c.unwrap());
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (21, 1));
    let last = t.game.player(A).library[0];
    assert_eq!(t.game.name(last), "Zap");
}

/// "Reorder your graveyard as you choose."
#[test]
fn a_graveyard_in_another_order() {
    let find = instant("Find", &[], json!([{"reorder_graveyard": "you"}]));
    let mut setup = game(vec![
        find,
        creature("One", 1, 1),
        creature("Two", 2, 2),
        creature("Three", 3, 3),
    ]);
    setup.seat(A).graveyard = vec!["One".into(), "Two".into(), "Three".into()];
    let mut t = setup.hand(A, &["Find"]).start();
    t.cast(A, "Find", &[]);
    t.resolve();
    for name in ["Three", "One", "Two"] {
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Object(id) if t.game.name(*id) == name));
        let c = c.cloned().unwrap();
        t.submit(c);
    }
    t.whatever();
    let names: Vec<_> = t.game.player(A).graveyard.iter().map(|id| t.game.name(*id)).collect();
    assert_eq!(names, ["Three", "One", "Two", "Find"]);
}

/// "If this attacks, all creatures with this attack if able."
#[test]
fn attacking_together() {
    let bey = with(
        creature("Bey", 4, 3),
        json!({"abilities": [{"static": {"affects": {"all": [{"type": "creature"}, {"controller": "you"}]},
            "gives": [{"combat": {"attacks_if": "this"}}]}}]}),
    );
    let mut t = game(vec![bey, bear(), creature("Ox", 1, 1)])
        .field(A, &["Bey", "Bear", "Ox"])
        .start();
    t.go_to_attackers();
    let attack = |t: &Table, name: &str| {
        let id = t.on_field(name);
        let of = |c: &&Choice| matches!(c, Choice::Attack { attacker, .. } if *attacker == id);
        t.options().iter().find(of).cloned().unwrap()
    };
    let done = |t: &Table| t.options().contains(&Choice::Done);
    assert!(done(&t));
    let bey = attack(&t, "Bey");
    t.submit(bey);
    assert!(!done(&t));
    let bear = attack(&t, "Bear");
    t.submit(bear);
    assert!(!done(&t));
    let ox = attack(&t, "Ox");
    t.submit(ox);
    t.whatever();
    assert_eq!(t.game.view(A).combat.len(), 3);
}

/// "Put two cards from a single graveyard on the bottom of their owner's library."
#[test]
fn from_a_single_graveyard() {
    let grunt = law(
        "Grunt",
        json!([{"activated": {"cost": [{"put": {"count": 2, "from": "graveyard", "to": "library", "bottom": true, "anyones": true}}, "same_owner"],
            "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]),
    );
    for (mine, theirs, can) in [(1, 1, false), (2, 1, true), (1, 2, true)] {
        let mut setup = game(vec![grunt.clone()]).field(A, &["Grunt"]);
        setup.seat(A).graveyard = vec!["Pebble".into(); mine];
        setup.seat(B).graveyard = vec!["Pebble".into(); theirs];
        let t = setup.start();
        assert_eq!(!t.activations("Grunt").is_empty(), can, "{mine} {theirs}");
    }
}

/// "Secretly choose an opponent", and later "reveal the chosen player".
#[test]
fn a_secret() {
    let killer = card(
        "Killer",
        json!({"types": ["artifact"], "abilities": [
            {"as_enters": [{"choose": {"what": {"player": "each_opponent"}, "secret": true}}]},
            {"activated": {"cost": ["tap"], "do": {"effects": [
                {"reveal_choice": "this"}, {"lose_life": {"who": "chosen_player", "amount": 2}}]}}}]}),
    );
    let mut t = game(vec![killer]).players(3).hand(A, &["Killer"]).start();
    t.cast(A, "Killer", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Player(C));
    let chosen = |t: &Table, p: PlayerId| {
        let view = t.game.view(p);
        let card = view.battlefield.iter().find(|c| c.now.name == "Killer").unwrap();
        card.chosen.clone().map(|c| c.players.clone())
    };
    assert_eq!(chosen(&t, A), Some(vec![C]));
    assert_eq!(chosen(&t, B).unwrap_or_default(), vec![]);
    let told = serde_json::to_string(&t.log).unwrap();
    assert!(!told.contains("chose"), "{told}");
    t.activate(A, "Killer", &[]);
    t.resolve_all();
    assert_eq!(chosen(&t, B), Some(vec![C]));
    assert_eq!((t.life(B), t.life(C)), (20, 18));
}

/// Offering: as though it had flash, for a sacrifice whose mana cost is taken off the cost (rule 702.48).
#[test]
fn offering() {
    let patron = with(
        creature("Patron", 5, 5),
        json!({"cost": "{4}{R}{R}", "keywords": [{"offering": {"subtype": "Goblin"}}]}),
    );
    let goblin = |name: &str, cost: &str| with(creature(name, 1, 1), json!({"cost": cost, "subtypes": ["Goblin"]}));
    let cards = || {
        vec![
            patron.clone(),
            goblin("Red", "{2}{R}"),
            goblin("Green", "{G}{G}{G}"),
            goblin("Free", ""),
            mana_rock("Rock", "{C}"),
            mana_rock("Fire", "{R}"),
        ]
    };
    // {4}{R}{R} without {2}{R}: {2}{R}. Without {G}{G}{G}: {1}{R}{R}.
    for (goblin, rocks, can) in [
        ("Red", vec!["Rock", "Rock", "Fire"], true),
        ("Red", vec!["Rock", "Fire"], false),
        ("Red", vec!["Rock", "Rock", "Rock"], false),
        ("Green", vec!["Rock", "Fire", "Fire"], true),
        ("Green", vec!["Rock", "Rock", "Fire"], false),
        ("Free", vec!["Rock", "Rock", "Fire", "Fire"], false),
    ] {
        let mut field = rocks.clone();
        field.push(goblin);
        let mut t = game(cards()).field(B, &field).hand(B, &["Patron"]).start();
        t.give_priority(B);
        assert_eq!(t.castable("Patron"), can, "{goblin} {rocks:?}");
        if can {
            t.cast_by(B, "Patron", "offering");
            while !t.has_priority() {
                let auto = t.options().iter().position(|c| *c == Choice::AutoPay);
                t.submit(t.options()[auto.unwrap_or(0)].clone());
            }
            t.resolve_all();
            assert!(t.lives("Patron") && !t.lives(goblin));
            let all = rocks.iter().flat_map(|r| t.all_on_field(r));
            assert!(all.into_iter().all(|id| t.game.object(id).unwrap().tapped));
        }
    }
}

fn note(with: &str, fields: Json) -> DraftNote {
    let mut note = json!({"with": with});
    note.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    serde_json::from_value(note).unwrap()
}

/// Cards that look at what was noted in the draft.
#[test]
fn notes_from_a_draft() {
    let drafted = |by: &str| json!({"drafted": {"with": "Scout", "by": by}});
    let mine = |f: Json| json!({"all": [{"type": "creature"}, {"controller": "you"}, f]});
    let lord = |name: &str, by: &str| {
        law(
            name,
            json!([{"static": {"affects": mine(drafted(by)), "gives": [{"add_pt": [1, 1]}]}}]),
        )
    };
    let grinder = with(
        creature("Grinder", 0, 0),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", {"draft_removed": {"with": "Grinder"}}]]}}]}),
    );
    let beast = with(
        creature("Beast", 0, 0),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", {"draft_number": "Beast"}]]}},
            {"enters_with": {"counters": [["wing", {"draft_removed": {"with": "Grinder", "what": {"keyword": "flying"}}}]]}}]}),
    );
    let city = card(
        "City",
        json!({"types": ["land"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"of": {"noted_colors": "City"}}}]}}}]}),
    );
    let searcher = device(
        "Searcher",
        json!([{"cast": {"what": {"cards_in": {"zone": "exile", "who": "you", "filter": {"drafted": {"with": "Searcher", "by": "exiled"}}}}}}]),
    );
    let tracker = device(
        "Tracker",
        json!([{"lose_life": {"who": {"noted_players": "Tracker"}, "amount": 3}}]),
    );
    let bird = keywords(creature("Bird", 1, 1), &["flying"]);
    let zap = instant("Zap", &[], json!([{"gain_life": {"amount": 1}}]));
    let red = with(creature("Red", 1, 1), json!({"cost": "{R}"}));
    let mut setup = game(vec![
        lord("Names", "name"),
        lord("Types", "creature_type"),
        grinder,
        beast,
        city,
        searcher,
        tracker,
        bird,
        bear(),
        zap,
        red,
    ])
    .players(3)
    .field(A, &["Names", "City", "Tracker", "Searcher", "Bear", "Bird"])
    .hand(A, &["Grinder", "Beast", "Red"]);
    setup.seat(A).drafted = vec![
        note("Scout", json!({"words": ["Bear"]})),
        note("Grinder", json!({"removed": ["Bird", "Bear", "Bear"]})),
        note("Beast", json!({"number": 2})),
        note("Beast", json!({"number": 4})),
        note("City", json!({"words": ["red", "blue"]})),
        note("Tracker", json!({"players": [2]})),
        note("Searcher", json!({"exiled": ["Zap"]})),
    ];
    let mut t = setup.start();
    assert_eq!((t.pt("Bear"), t.pt("Bird")), ((3, 3), (1, 1)));
    t.cast_and_resolve(A, "Grinder", &[]);
    assert_eq!(t.pt("Grinder"), (3, 3));
    t.cast_and_resolve(A, "Beast", &[]);
    assert_eq!(t.pt("Beast"), (4, 4));
    assert_eq!(t.object("Beast").counters.get("wing"), Some(&1));
    assert!(t.in_exile("Zap") && t.castable("Red"));
    t.activate(A, "Tracker", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), t.life(C)), (20, 17));
    t.activate(A, "Searcher", &[]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}
