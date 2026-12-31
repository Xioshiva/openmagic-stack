//! Choosing a colour, a type, a name, a player, a number, also as a permanent
//! enters, and permanents on their way (rules 303.4, 607.2d, 611.2b, 614.12, 707).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn as_enters(effects: Json) -> Json {
    json!({ "as_enters": effects })
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn elf(name: &str) -> Json {
    with(creature(name, 1, 1), json!({"subtypes": ["Elf"]}))
}
fn goblin(name: &str) -> Json {
    with(creature(name, 1, 1), json!({"subtypes": ["Goblin"]}))
}
/// "As this enters, choose a creature type. Creatures of that type get +1/+1."
fn banner() -> Json {
    enchantment(
        "Banner",
        json!([
            as_enters(json!([{"choose": {"what": "creature_type"}}])),
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "creature_type"}]}, "gives": [{"add_pt": [1, 1]}]}}
        ]),
    )
}
fn word(w: &str) -> Choice {
    Choice::Word(w.into())
}
/// Casts it and lets it resolve until something is asked.
fn begin(t: &mut Table, name: &str, targets: &[Target]) {
    t.cast(A, name, targets);
    t.resolve();
}

/// Rule 614.12a: the choice is made before the permanent enters, so there is
/// no moment without it. Two of them each remember their own (rule 607.2d).
#[test]
fn a_type_chosen_as_it_enters() {
    let mut t = game(vec![banner(), elf("Elf"), goblin("Goblin"), elf("Scout")])
        .field(A, &["Elf", "Goblin"])
        .field(B, &["Scout"])
        .hand(A, &["Banner", "Banner"])
        .start();
    begin(&mut t, "Banner", &[]);
    assert_eq!(t.asked(), "choose");
    assert!(!t.lives("Banner"), "it is not there yet");
    let question = t.game.question(t.game.decision().unwrap());
    assert_eq!(question, "Choose a creature type for Banner.");
    assert!(t.options().len() > 300);
    t.submit(word("Goblin"));
    assert_eq!((t.pt("Goblin"), t.pt("Elf")), ((2, 2), (1, 1)));
    begin(&mut t, "Banner", &[]);
    t.submit(word("Elf"));
    assert_eq!((t.pt("Goblin"), t.pt("Elf"), t.pt("Scout")), ((2, 2), (2, 2), (2, 2)));
    let view = t.game.view(B);
    let known = view.battlefield.iter().filter_map(|c| c.chosen.as_ref());
    let types: Vec<_> = known.map(|c| c.creature_types[0].as_str()).collect();
    assert_eq!(types, ["Goblin", "Elf"], "everybody sees what was chosen");
}

/// Rule 707.6: a copy does not have the choices of the original. Whoever
/// controls it chooses anew, for tokens and for creatures that enter as a copy.
#[test]
fn copies_choose_for_themselves() {
    let herald = with(
        creature("Herald", 1, 1),
        json!({"abilities": [
            as_enters(json!([{"choose": {"what": {"colors": ["W", "U", "R"]}}}])),
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "color"}]}, "gives": [{"add_pt": [1, 0]}]}}
        ]}),
    );
    let red = with(creature("Red", 0, 1), json!({"colors": ["R"]}));
    let blue = with(creature("Blue", 0, 1), json!({"colors": ["U"]}));
    let twin = instant(
        "Twin",
        &[a_creature()],
        json!([{"create_copy": {"of": {"target": 0}, "count": 2}}]),
    );
    let mirror = with(
        creature("Mirror", 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let mut t = game(vec![herald, red, blue, twin, mirror])
        .field(A, &["Red", "Blue"])
        .hand(A, &["Herald", "Twin", "Mirror"])
        .start();
    begin(&mut t, "Herald", &[]);
    assert_eq!(t.options().len(), 3);
    t.submit(Choice::Color(Color::R));
    let original = t.target("Herald");
    begin(&mut t, "Twin", &[original]);
    t.submit(Choice::Color(Color::R));
    assert_eq!(t.all_on_field("Herald").len(), 1, "both tokens enter together");
    t.submit(Choice::Color(Color::U));
    assert_eq!(t.all_on_field("Herald").len(), 3);
    assert_eq!((t.pt("Red"), t.pt("Blue")), ((2, 1), (1, 1)));
    begin(&mut t, "Mirror", &[]);
    t.submit(Choice::Object(original.object().unwrap()));
    assert_eq!(t.asked(), "choose");
    t.submit(Choice::Color(Color::U));
    assert_eq!((t.pt("Red"), t.pt("Blue")), ((2, 1), (2, 1)));
}

/// Rule 614.1c: "as this enters, you may pay 2 life. If you don't, it enters tapped."
#[test]
fn pay_life_or_enter_tapped() {
    let spring = json!({"name": "Spring", "types": ["land"], "abilities": [as_enters(json!([
        {"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": true}}]}}
    ]))]});
    for (life, pays) in [(20, true), (20, false), (1, false)] {
        let mut t = game(vec![spring.clone()]).hand(A, &["Spring"]).life(A, life).start();
        let id = t.game.view(A).hand[0].id;
        t.submit(Choice::PlayLand(id));
        if life > 1 {
            assert!(!t.lives("Spring"));
            t.submit(if pays { Choice::Yes } else { Choice::No });
        }
        assert_eq!(t.object("Spring").tapped, !pays);
        assert_eq!(t.life(A), if pays { 18 } else { life });
        let played = |e: &Event| matches!(e, Event::LandPlayed { .. });
        assert!(t.log.iter().any(played));
    }
}

/// Rule 614.12: several that enter together all choose first. None of them
/// sees the others on the battlefield.
#[test]
fn together_they_all_choose_first() {
    let rise = instant(
        "Rise",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": "any"}}}}]),
    );
    let mill = instant("Mill", &[], json!([{"mill": {"count": 3}}]));
    let oracle = with(
        creature("Oracle", 1, 1),
        json!({"abilities": [as_enters(json!([
            {"choose": {"what": {"number": [0, {"count": {"type": "creature"}}]}}},
            {"enter": {"counters": [["+1/+1", "chosen_number"]]}}
        ]))]}),
    );
    let mut t = game(vec![rise, mill, oracle, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .on_top(A, &["Oracle", "Oracle", "Oracle"])
        .hand(A, &["Mill", "Rise"])
        .start();
    t.cast_and_resolve(A, "Mill", &[]);
    begin(&mut t, "Rise", &[]);
    for n in [1, 0, 1] {
        assert_eq!(
            t.options(),
            [Choice::Number(0), Choice::Number(1)],
            "only the Bear is there"
        );
        assert!(!t.lives("Oracle"));
        t.submit(Choice::Number(n));
    }
    let all = t.all_on_field("Oracle");
    let sizes: Vec<_> = all
        .iter()
        .map(|id| t.game.characteristics(*id).unwrap().power)
        .collect();
    assert_eq!(sizes, [Some(2), Some(1), Some(2)]);
}

/// Rule 614.1a: "If this would enter, you may discard a land card instead. If
/// you don't, put it into its owner's graveyard." It never enters.
#[test]
fn it_goes_to_the_graveyard_instead() {
    let gem = card(
        "Gem",
        json!({"types": ["artifact"], "abilities": [
            as_enters(json!([{"pay": {"cost": [{"discard": {"what": {"type": "land"}}}], "else": [{"enter": {"instead": "graveyard"}}]}}])),
            trigger(json!({"enters": "any"}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    );
    for pays in [true, false] {
        let mut t = game(vec![gem.clone()]).hand(A, &["Gem", "Pebble"]).start();
        begin(&mut t, "Gem", &[]);
        t.submit(if pays { Choice::Yes } else { Choice::No });
        t.whatever();
        t.resolve_all();
        assert_eq!((t.lives("Gem"), t.in_graveyard(A, "Gem")), (pays, !pays));
        assert_eq!(t.life(A), if pays { 21 } else { 20 });
        assert_eq!(t.hand_size(A), if pays { 0 } else { 1 });
    }
}

/// Rule 303.4f: an Aura that was not cast enters attached to what its
/// controller chooses. Rule 303.4g: without a choice it stays where it is.
#[test]
fn an_aura_put_onto_the_battlefield() {
    let wings = card(
        "Wings",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": [
            as_enters(json!([{"choose": {"what": "color"}}])),
            {"static": {"affects": "host", "gives": [{"chosen": "set_color"}]}}
        ]}),
    );
    let deploy = instant(
        "Deploy",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "enchantment"}}}}}]),
    );
    for bear in [true, false] {
        let field: &[&str] = if bear { &["Bear", "Bear"] } else { &[] };
        let mut t = game(vec![wings.clone(), deploy.clone(), creature("Bear", 2, 2)])
            .field(A, field)
            .hand(A, &["Deploy", "Wings"])
            .start();
        begin(&mut t, "Deploy", &[]);
        t.submit(Choice::Color(Color::G));
        if !bear {
            assert!(t.holds(A, "Wings"), "it stays in the hand");
            continue;
        }
        assert_eq!(t.asked(), "attach_to");
        let host = t.all_on_field("Bear")[1];
        t.submit(Choice::Object(host));
        assert_eq!(t.object("Wings").attached_to, Some(host));
        assert_eq!(t.game.characteristics(host).unwrap().colors, [Color::G].into());
    }
}

/// Rules 608.2d, 702.16: the colour is chosen while the spell resolves, and
/// stays the same afterwards. Only what has that colour is stopped.
#[test]
fn protection_from_a_chosen_color() {
    let ward = instant(
        "Ward",
        &[a_creature()],
        json!([
            {"choose": {"what": "color"}},
            {"modify": {"what": {"target": 0}, "gives": [{"add_keyword": {"protection": {"chosen": "color"}}}]}}
        ]),
    );
    let bolt = |name: &str, color: &str| {
        let hit = instant(
            name,
            &[a_creature()],
            json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
        );
        with(hit, json!({"colors": [color]}))
    };
    let mut t = game(vec![
        ward,
        bolt("Fire", "R"),
        bolt("Chill", "U"),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Bear", "Bear"])
    .hand(A, &["Ward", "Ward", "Fire", "Chill"])
    .start();
    let all = t.all_on_field("Bear");
    for (bear, color) in all.iter().zip([Color::R, Color::U]) {
        begin(&mut t, "Ward", &[Target::Object(*bear)]);
        t.submit(Choice::Color(color));
    }
    let aims = |t: &mut Table, name: &str| -> Vec<Choice> {
        let id = t.game.view(A).hand.iter().find(|c| c.now.name == name).unwrap().id;
        t.submit(Choice::Cast(id));
        let found = t.options().to_vec();
        t.submit(found[0].clone());
        found
    };
    assert_eq!(aims(&mut t, "Fire"), [Choice::Target(Target::Object(all[1]))]);
    t.resolve_all();
    assert_eq!(aims(&mut t, "Chill"), [Choice::Target(Target::Object(all[0]))]);
}

/// Rule 201.4: a name can be the name of any card in the game's card pool.
#[test]
fn a_chosen_name() {
    let ban = enchantment(
        "Ban",
        json!([
            as_enters(json!([{"choose": {"what": {"name": {"not": {"type": "land"}}}}}])),
            {"static": {"affects": {"chosen": "name"}, "gives": [{"add_pt": [-1, -1]}]}}
        ]),
    );
    let two = json!({"name": "Front", "cost": "{1}", "types": ["creature"], "power": 1, "toughness": 1, "layout": "transform",
        "faces": [{"name": "Back", "colors": [], "types": ["creature"], "power": 3, "toughness": 3}]});
    let mut t = game(vec![ban, two, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .field(B, &["Bear", "Ox"])
        .hand(A, &["Ban"])
        .start();
    begin(&mut t, "Ban", &[]);
    let names: Vec<_> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert_eq!(names, ["Back", "Ban", "Bear", "Front", "Ox"]);
    t.submit(word("Bear"));
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((1, 1), (2, 4)));
}

/// "As this enters, choose a player. At the beginning of your upkeep, that
/// player loses 1 life. Creatures the chosen player controls get -1/-0."
#[test]
fn a_chosen_player() {
    let curse = enchantment(
        "Curse",
        json!([
            as_enters(json!([{"choose": {"what": {"player": "each_opponent"}}}])),
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "player"}]}, "gives": [{"add_pt": [-1, 0]}]}},
            trigger(json!({"step_begins": {"step": "end", "whose": "any"}}), json!([{"lose_life": {"who": "chosen_player", "amount": 1}}]))
        ]),
    );
    let mut t = game(vec![curse, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .players(3)
        .field(B, &["Bear"])
        .field(C, &["Ox"])
        .hand(A, &["Curse"])
        .start();
    begin(&mut t, "Curse", &[]);
    assert_eq!(t.options(), [Choice::Player(B), Choice::Player(C)]);
    t.submit(Choice::Player(C));
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((2, 2), (1, 4)));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!((t.life(B), t.life(C)), (20, 19));
}

/// A word of the card itself decides which ability it has.
#[test]
fn a_chosen_word() {
    let camp = enchantment(
        "Camp",
        json!([
            as_enters(json!([{"choose": {"what": {"word": ["Dawn", "Dusk"]}}}])),
            {"static": {"affects": {"type": "creature"}, "if": {"chose": "Dawn"}, "gives": [{"add_pt": [1, 1]}]}},
            {"static": {"affects": {"type": "creature"}, "if": {"chose": "Dusk"}, "gives": [{"add_keyword": "flying"}]}}
        ]),
    );
    for (choice, size, flies) in [("Dawn", (3, 3), false), ("Dusk", (2, 2), true)] {
        let mut t = game(vec![camp.clone(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .hand(A, &["Camp"])
            .start();
        begin(&mut t, "Camp", &[]);
        t.submit(word(choice));
        assert_eq!(t.pt("Bear"), size);
        assert_eq!(t.now("Bear").has(&Keyword::Flying), flies);
    }
}

/// Rule 608.2d: a spell chooses while it resolves. A second spell chooses anew.
#[test]
fn a_spell_that_chooses_a_number() {
    let sweep = instant(
        "Sweep",
        &[],
        json!([
            {"choose": {"what": {"number": [0, 5]}}},
            {"destroy": {"each": {"all": [{"type": "creature"}, {"chosen": "number"}]}}}
        ]),
    );
    let costing = |name: &str, cost: &str| with(creature(name, 1, 1), json!({ "cost": cost }));
    let mut t = game(vec![
        sweep,
        costing("One", "{1}"),
        costing("Two", "{1}{G}"),
        costing("Three", "{3}"),
    ])
    .field(B, &["One", "Two", "Three"])
    .hand(A, &["Sweep", "Sweep"])
    .start();
    begin(&mut t, "Sweep", &[]);
    t.submit(Choice::Number(2));
    assert_eq!([t.lives("One"), t.lives("Two"), t.lives("Three")], [true, false, true]);
    begin(&mut t, "Sweep", &[]);
    t.submit(Choice::Number(3));
    assert_eq!([t.lives("One"), t.lives("Three")], [true, false]);
}

/// "Creatures become the creature type of your choice until end of turn" and
/// "lands you control are the chosen basic land type in addition".
#[test]
fn becoming_what_was_chosen() {
    let shift = instant(
        "Shift",
        &[],
        json!([
            {"choose": {"what": "creature_type"}},
            {"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"chosen": "set_creature_type"}]}}
        ]),
    );
    let map = enchantment(
        "Map",
        json!([
            as_enters(json!([{"choose": {"what": "basic_land_type"}}])),
            {"static": {"affects": {"type": "land"}, "gives": [{"chosen": "set_land_type"}]}}
        ]),
    );
    let mut t = game(vec![shift, map, elf("Elf"), goblin("Goblin")])
        .field(A, &["Elf", "Pebble"])
        .field(B, &["Goblin"])
        .hand(A, &["Shift", "Map"])
        .start();
    begin(&mut t, "Shift", &[]);
    t.submit(word("Wizard"));
    assert_eq!(t.now("Elf").subtypes, ["Wizard".to_string()].into());
    assert_eq!(t.now("Goblin").subtypes, ["Wizard".to_string()].into());
    begin(&mut t, "Map", &[]);
    assert_eq!(t.options().len(), 5);
    t.submit(word("Island"));
    assert_eq!(t.now("Pebble").subtypes, ["Island".to_string()].into());
    assert_eq!(t.now("Pebble").abilities.len(), 1, "it taps for blue (rule 305.7)");
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.now("Elf").subtypes, ["Elf".to_string()].into());
}

/// Mana whose colour depends on something: chosen, of the commander, what
/// other lands could produce (rule 106.7).
#[test]
fn mana_of_some_color() {
    let land = |name: &str, of: Json| {
        json!({"name": name, "types": ["land"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"of": of}}]}}}
        ]})
    };
    let mine = json!({"lands": {"controller": "you"}});
    let cards = vec![
        with(
            land("Vista", json!("chosen")),
            json!({"abilities": [
                as_enters(json!([{"choose": {"what": "color"}}])),
                {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"of": "chosen"}}]}}}
            ]}),
        ),
        land("Reflection", mine),
        land("Orchard", json!({"lands_any_type": {"controller": "opponent"}})),
        land("Tower", json!("commander")),
        json!({"name": "Grove", "types": ["land"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}", "{W}", "{C}"]}}]}}}
        ]}),
        json!({"name": "Queen", "cost": "{U}{B}", "types": ["creature"], "supertypes": ["legendary"], "power": 1, "toughness": 1}),
    ];
    let taps = |t: &Table, name: &str| -> String {
        let id = t.on_field(name);
        let all = t.options().iter().filter_map(|c| match c {
            Choice::TapForMana { object, mana, .. } if *object == id => Some(mana.to_string()),
            _ => None,
        });
        all.collect()
    };
    let mut t = game(cards)
        .field(A, &["Reflection", "Orchard", "Tower"])
        .field(B, &["Grove"])
        .hand(A, &["Vista"])
        .commanders(A, &["Queen"])
        .start();
    assert_eq!(taps(&t, "Reflection"), "{W}{U}{B}{G}", "from the Tower and the Orchard");
    assert_eq!(taps(&t, "Orchard"), "{W}{G}{C}");
    assert_eq!(taps(&t, "Tower"), "{U}{B}");
    let id = t.game.view(A).hand[0].id;
    t.submit(Choice::PlayLand(id));
    t.submit(Choice::Color(Color::R));
    assert_eq!(taps(&t, "Vista"), "{R}");
    assert_eq!(taps(&t, "Reflection"), "{W}{U}{B}{R}{G}");
}

/// "{T}: Add {B} or one mana of the chosen color."
#[test]
fn a_color_or_the_chosen_one() {
    let gate = json!({"name": "Gate", "types": ["land"], "abilities": [
        as_enters(json!([{"choose": {"what": "color"}}])),
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{B}"], "of": "chosen"}}]}}}
    ]});
    for (color, expected) in [(Color::G, vec!["{B}", "{G}"]), (Color::B, vec!["{B}"])] {
        let mut t = game(vec![gate.clone()]).hand(A, &["Gate"]).start();
        let id = t.game.view(A).hand[0].id;
        t.submit(Choice::PlayLand(id));
        t.submit(Choice::Color(color));
        let all = t.options().iter().filter_map(|c| match c {
            Choice::TapForMana { mana, .. } => Some(mana.to_string()),
            _ => None,
        });
        assert_eq!(all.collect::<Vec<_>>(), expected);
    }
}

/// "Spend this mana only to cast a creature spell of the chosen type": what
/// the source chose counts, not what the spell did.
#[test]
fn mana_for_the_chosen_type() {
    let goblin = json!({"any_of": [{"spell": {"all": [{"type": "creature"}, {"chosen": "creature_type"}]}}]});
    let cavern = json!({"name": "Cavern", "types": ["land"], "abilities": [
        as_enters(json!([{"choose": {"what": "creature_type"}}])),
        {"activated": {"cost": ["tap"], "do": {"effects": [
            {"add_mana": {"mana": ["{C}"], "rule": {"only": goblin, "gives": [{"rule": "cant_be_countered"}]}}}
        ]}}}
    ]});
    let one = |name: &str, kind: &str| with(creature(name, 1, 1), json!({"cost": "{1}", "subtypes": [kind]}));
    let counter = instant(
        "Counter",
        &[json!({"spell": "any"})],
        json!([{"counter": {"target": 0}}]),
    );
    for tapped_before in [false, true] {
        let mut t = game(vec![
            cavern.clone(),
            one("Goblin", "Goblin"),
            one("Elf", "Elf"),
            counter.clone(),
        ])
        .hand(A, &["Cavern", "Goblin", "Elf", "Counter"])
        .start();
        let id = t.game.view(A).hand.iter().find(|c| c.now.name == "Cavern").unwrap().id;
        t.submit(Choice::PlayLand(id));
        let goblin = |c: &&Choice| matches!(c, Choice::Word(w) if w == "Goblin");
        let choice = t.options().iter().find(goblin).unwrap().clone();
        t.submit(choice);
        if tapped_before {
            let tap = |c: &&Choice| matches!(c, Choice::TapForMana { .. });
            let choice = t.options().iter().find(tap).unwrap().clone();
            t.submit(choice);
        }
        assert!(t.castable("Goblin") && !t.castable("Elf"));
        t.cast(A, "Goblin", &[]);
        let spell = t.game.stack()[0].id;
        t.cast(A, "Counter", &[Target::Object(spell)]);
        t.resolve_all();
        assert!(t.lives("Goblin"));
    }
}

/// "Choose two colours at random" asks nobody.
#[test]
fn chosen_at_random() {
    let dye = enchantment(
        "Dye",
        json!([
            as_enters(json!([{"choose": {"what": "color", "count": 2, "random": true}}])),
            {"static": {"affects": {"type": "creature"}, "gives": [{"chosen": "add_color"}]}}
        ]),
    );
    let mut t = game(vec![dye, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Dye"])
        .start();
    t.cast_and_resolve(A, "Dye", &[]);
    assert_eq!(t.now("Bear").colors.len(), 2);
}

// ---- For as long as ----

/// Rule 611.2b: it ends once, and does not start again. If it is not true at
/// the start, nothing happens.
#[test]
fn for_as_long_as_you_control_this() {
    let thief = with(
        creature("Thief", 1, 1),
        json!({"abilities": [{"activated": {"cost": [], "do": {"targets": [{"what": a_creature()}], "effects": [
            {"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": {"while_this": {"controller": "you"}}}}
        ]}}}]}),
    );
    let trade = instant(
        "Trade",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![thief, trade, kill, creature("Bear", 2, 2)])
        .field(A, &["Thief"])
        .field(B, &["Bear"])
        .hand(B, &["Trade"])
        .hand(A, &["Kill"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Thief", &[bear]);
    t.resolve_all();
    assert_eq!(t.now("Bear").controller, A);
    let thief = t.target("Thief");
    t.cast_and_resolve(B, "Trade", &[thief]);
    assert_eq!((t.now("Thief").controller, t.now("Bear").controller), (B, B));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(
        (t.now("Thief").controller, t.now("Bear").controller),
        (A, B),
        "it is over for good"
    );
    // The Thief dies before its ability resolves.
    t.activate(A, "Thief", &[bear]);
    t.cast(A, "Kill", &[thief]);
    t.resolve_all();
    assert_eq!(t.now("Bear").controller, B);
}

/// "For as long as it has a counter": each creature on its own.
#[test]
fn for_as_long_as_it_has_a_counter() {
    let mark = instant(
        "Mark",
        &[],
        json!([
            {"put_counters": {"on": {"each": {"type": "creature"}}, "kind": "bounty"}},
            {"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"add_keyword": "flying"}], "until": {"while_it": {"has_counter": "bounty"}}}}
        ]),
    );
    let rub = instant(
        "Rub",
        &[a_creature()],
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "bounty"}}]),
    );
    let put = instant(
        "Put",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "bounty"}}]),
    );
    let mut t = game(vec![mark, rub, put, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .field(A, &["Bear", "Ox"])
        .hand(A, &["Mark", "Rub", "Put"])
        .start();
    let flies = |t: &Table| ["Bear", "Ox"].map(|n| t.now(n).has(&Keyword::Flying));
    t.cast_and_resolve(A, "Mark", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(flies(&t), [true, true]);
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Rub", &[ox]);
    assert_eq!(flies(&t), [true, false]);
    t.cast_and_resolve(A, "Put", &[ox]);
    assert_eq!(flies(&t), [true, false], "a new counter does not bring it back");
}
