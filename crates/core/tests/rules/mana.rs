//! Paying with more than lands: helping creatures, snow, life, mana with rules.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn land(name: &str, abilities: Json) -> Json {
    json!({"name": name, "types": ["land"], "abilities": abilities})
}
fn tap_for(mana: &[&str]) -> Json {
    makes(json!(["tap"]), json!([{"add_mana": {"mana": mana}}]))
}
fn makes(cost: Json, effects: Json) -> Json {
    json!({"activated": {"cost": cost, "do": {"effects": effects}}})
}
fn forest() -> Json {
    land("Woods", json!([tap_for(&["{G}"])]))
}
fn spell(name: &str, cost: &str, words: &[&str]) -> Json {
    let gain = json!({"effects": [{"gain_life": {"amount": 1}}]});
    json!({"name": name, "cost": cost, "types": ["sorcery"], "keywords": words, "spell": gain})
}
fn colored(c: Json, color: &str) -> Json {
    with(c, json!({"cost": format!("{{{color}}}")}))
}
fn mana(t: &Table, p: PlayerId) -> String {
    t.game.player(p).mana.to_string()
}
/// The ways to pay by hand that are offered now, in words.
fn offers(t: &Table) -> Vec<String> {
    let mut all: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    all.retain(|c| c != "Pay automatically");
    all.sort();
    all.dedup();
    all
}
/// Starts to cast something without paying.
fn begin(t: &mut Table, name: &str) {
    let of = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.name(*id) == name);
    let choice = t.options().iter().find(of).unwrap().clone();
    t.submit(choice);
}
fn tapped(t: &Table, name: &str) -> usize {
    let all = t.all_on_field(name);
    all.iter().filter(|id| t.game.object(**id).unwrap().tapped).count()
}

// ---- Convoke, improvise, delve ----

/// Rule 702.51a: a creature pays for one generic mana or one of its colours.
/// Summoning sickness does not matter, but it has to be untapped.
#[test]
fn creatures_help_with_convoke() {
    let cards = vec![
        forest(),
        colored(creature("Elf", 1, 1), "G"),
        creature("Golem", 2, 2),
        spell("Chorus", "{2}{G}{G}", &["convoke"]),
    ];
    for (field, can) in [
        (vec!["Woods", "Elf", "Golem", "Golem"], true),
        (vec!["Woods", "Golem", "Golem", "Golem"], false),
        (vec!["Elf", "Elf", "Elf", "Elf"], true),
        (vec!["Woods", "Woods", "Elf"], false),
    ] {
        let mut t = game(cards.clone()).field(A, &field).hand(A, &["Chorus"]).start();
        assert_eq!(t.castable("Chorus"), can, "{field:?}");
        if can {
            t.cast(A, "Chorus", &[]);
            let all: usize = ["Woods", "Elf", "Golem"].iter().map(|n| tapped(&t, n)).sum();
            assert_eq!(all, 4);
            // Convoke is not mana, so nothing but the land's mana was spent.
            let spent = t.game.view(A).stack[0].cast.spent.total() as usize;
            assert_eq!(spent, field.iter().filter(|n| **n == "Woods").count());
        }
    }
}

/// Rules 601.2h, 702.51: each creature is tapped by hand if the player wants to.
#[test]
fn choosing_who_helps() {
    let cards = vec![
        forest(),
        colored(creature("Elf", 1, 1), "G"),
        creature("Golem", 2, 2),
        spell("Chorus", "{1}{G}", &["convoke"]),
    ];
    let mut t = game(cards)
        .field(A, &["Woods", "Elf", "Golem"])
        .hand(A, &["Chorus"])
        .start();
    begin(&mut t, "Chorus");
    let elf = t.on_field("Elf");
    let golem = t.on_field("Golem");
    let help = |object, color| Choice::Help {
        object,
        by: Help::Convoke,
        color,
    };
    assert!(t.options().contains(&help(elf, None)));
    assert!(!t.options().contains(&help(golem, Some(Color::G))));
    t.submit(help(elf, Some(Color::G)));
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{1}".into(),
            life: 0
        }
    );
    t.submit(help(golem, None));
    assert_eq!((tapped(&t, "Woods"), t.game.stack().len()), (0, 1));

    // It can be taken back while the spell is being paid for.
    let mut t = game(vec![creature("Golem", 2, 2), spell("Chorus", "{2}", &["convoke"])])
        .field(A, &["Golem", "Golem"])
        .hand(A, &["Chorus"])
        .start();
    begin(&mut t, "Chorus");
    let first = t.all_on_field("Golem")[0];
    t.submit(help(first, None));
    t.game.take_back().unwrap();
    assert_eq!((tapped(&t, "Golem"), t.hand_size(A)), (0, 1));
}

/// Rules 601.2h, 702.51: a creature can help and then be sacrificed for the
/// same spell, but it cannot pay twice by tapping.
#[test]
fn a_creature_that_helps_and_goes() {
    let rite = with(
        spell("Rite", "{1}", &["convoke"]),
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    let march = with(
        spell("March", "{1}", &["convoke"]),
        json!({"additional_costs": [{"tap_others": {"what": {"type": "creature"}}}]}),
    );
    let t = game(vec![creature("Golem", 2, 2), rite, march])
        .field(A, &["Golem"])
        .hand(A, &["Rite", "March"])
        .start();
    assert!(t.castable("Rite") && !t.castable("March"));
    // A creature that taps for mana does one or the other.
    let mut t = game(vec![
        with(creature("Elf", 1, 1), json!({"abilities": [tap_for(&["{G}"])]})),
        spell("Small", "{1}", &["convoke"]),
        spell("Big", "{2}", &["convoke"]),
    ])
    .field(A, &["Elf"])
    .hand(A, &["Small", "Big"])
    .start();
    assert!(t.castable("Small") && !t.castable("Big"));
    t.cast_and_resolve(A, "Small", &[]);
    assert_eq!(t.life(A), 21);
}

/// Rule 702.126a: artifacts pay for generic mana only.
#[test]
fn artifacts_help_with_improvise() {
    let cards = vec![
        forest(),
        mana_rock("Rock", "{G}"),
        card("Cog", json!({"types": ["artifact"]})),
        spell("Work", "{2}{G}", &["improvise"]),
    ];
    let start = |field: &[&str]| game(cards.clone()).field(A, field).hand(A, &["Work"]).start();
    assert!(!start(&["Cog", "Cog", "Cog"]).castable("Work"));
    // The rock taps for {G} and the others pay the rest.
    let mut t = start(&["Cog", "Cog", "Rock"]);
    t.cast(A, "Work", &[]);
    assert_eq!((tapped(&t, "Cog"), tapped(&t, "Rock")), (2, 1));
}

/// Rule 702.66a: each exiled card pays for one generic mana, and never more
/// than there is.
#[test]
fn cards_help_with_delve() {
    let cards = vec![
        forest(),
        instant("Note", &[], json!([])),
        spell("Dig", "{3}{G}", &["delve"]),
    ];
    let start = |notes: usize| {
        let mut t = game(cards.clone())
            .field(A, &["Woods", "Woods"])
            .hand(A, &[vec!["Note"; notes], vec!["Dig"]].concat())
            .start();
        for _ in 0..notes {
            t.cast_and_resolve(A, "Note", &[]);
        }
        t
    };
    assert!(!start(1).castable("Dig"));
    let mut t = start(5);
    t.cast(A, "Dig", &[]);
    assert_eq!((t.game.exile().len(), tapped(&t, "Woods")), (3, 1));
    // By hand: two cards and both lands.
    let mut t = start(2);
    begin(&mut t, "Dig");
    let note = t.game.player(A).graveyard[0];
    t.submit(Choice::Help {
        object: note,
        by: Help::Delve,
        color: None,
    });
    assert_eq!(t.game.exile(), [t.game.exile()[0]]);
    t.submit(Choice::AutoPay);
    assert_eq!((t.game.exile().len(), tapped(&t, "Woods")), (2, 2));
}

/// Rules 601.2f, 702.66: what helps also pays for X.
#[test]
fn helping_with_x() {
    let blast = json!({"name": "Blast", "cost": "{X}{G}", "types": ["sorcery"], "keywords": ["convoke"],
        "spell": {"effects": [{"gain_life": {"amount": "x"}}]}});
    let mut t = game(vec![forest(), creature("Golem", 2, 2), blast])
        .field(A, &["Woods", "Golem", "Golem"])
        .hand(A, &["Blast"])
        .start();
    begin(&mut t, "Blast");
    assert_eq!(t.options(), [0, 1, 2].map(Choice::Number));
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    t.resolve();
    assert_eq!(t.life(A), 22);
}

// ---- Symbols ----

/// Rules 107.4f, 118.4: 2 life pay for a Phyrexian symbol, also for abilities.
#[test]
fn life_for_phyrexian_mana() {
    let cards = vec![
        forest(),
        spell("Probe", "{W/P}", &[]),
        spell("Leaf", "{G/P}{G/P}", &[]),
        card(
            "Pod",
            json!({"types": ["artifact"], "abilities": [
            makes(json!([{"mana": "{1}{G/P}"}, "tap"]), json!([{"gain_life": {"amount": 10}}]))]}),
        ),
    ];
    let start = |life| {
        game(cards.clone())
            .field(A, &["Woods", "Pod"])
            .hand(A, &["Probe", "Leaf"])
            .life(A, life)
            .start()
    };
    let t = start(1);
    assert!(!t.castable("Probe") && !t.castable("Leaf") && t.activations("Pod").is_empty());
    let mut t = start(2);
    assert!(t.castable("Probe") && t.castable("Leaf") && t.activations("Pod").len() == 1);
    // With a Forest only one of the symbols costs life.
    begin(&mut t, "Leaf");
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{G/P}{G/P}".into(),
            life: 2
        }
    );
    assert_eq!(
        offers(&t),
        ["Pay 2 life for {G/P}", "Tap Woods #1 for {G}"]
            .map(|s| s.replace("#1", &format!("#{}", t.on_field("Woods").0)))
    );
    t.submit(Choice::AutoPay);
    assert_eq!((t.life(A), tapped(&t, "Woods")), (0, 1));

    let mut t = start(20);
    t.activate(A, "Pod", &[]);
    assert_eq!((t.life(A), tapped(&t, "Woods")), (18, 1));
    // By hand, all of it with life.
    let mut t = start(20);
    begin(&mut t, "Leaf");
    let life = Choice::PayLife("{G/P}".parse().unwrap());
    t.submit(life.clone());
    t.submit(life);
    assert_eq!((t.life(A), tapped(&t, "Woods")), (16, 0));
    // The mana value counts the symbols (rule 202.3g).
    let probe: ManaCost = "{1}{W/P}{G/U/P}".parse().unwrap();
    assert_eq!(
        (probe.mana_value(), probe.colors()),
        (3, vec![Color::W, Color::U, Color::G])
    );
}

/// Rule 107.4h: only mana from a snow permanent pays for {S}, of any type.
#[test]
fn snow_mana() {
    let snowy = with(
        land("Drift", json!([tap_for(&["{G}"])])),
        json!({"supertypes": ["snow"]}),
    );
    let count = json!({"name": "Icicle", "cost": "{S}{1}", "types": ["sorcery"],
        "spell": {"effects": [{"gain_life": {"amount": "snow_spent"}}]}});
    let start = |field: &[&str]| {
        game(vec![
            forest(),
            snowy.clone(),
            count.clone(),
            spell("Leaf", "{G}{1}", &[]),
        ])
        .field(A, field)
        .hand(A, &["Icicle", "Leaf"])
        .start()
    };
    let t = start(&["Woods", "Woods"]);
    assert!(!t.castable("Icicle") && t.castable("Leaf"));
    for (field, snow) in [(["Drift", "Woods"], 1), (["Drift", "Drift"], 2)] {
        let mut t = start(&field);
        t.cast_and_resolve(A, "Icicle", &[]);
        assert_eq!(t.life(A), 20 + snow);
    }
    // Mana that is in the pool already is still snow mana.
    let mut t = start(&["Woods", "Drift"]);
    let tap = t.options().iter().filter(|c| matches!(c, Choice::TapForMana { .. }));
    for c in tap.cloned().collect::<Vec<_>>() {
        t.submit(c);
    }
    assert_eq!(mana(&t, A), "{G}{G}");
    t.cast_and_resolve(A, "Icicle", &[]);
    assert_eq!((t.life(A), mana(&t, A)), (21, String::new()));
}

/// Rules 107.4e, 202.3f: {2/W} takes two mana of any kind instead of white.
#[test]
fn two_generic_or_a_colour() {
    let cards = vec![forest(), spell("Hearth", "{2/W}{2/G}", &[])];
    let start = |n| {
        game(cards.clone())
            .field(A, &vec!["Woods"; n])
            .hand(A, &["Hearth"])
            .start()
    };
    assert!(!start(2).castable("Hearth"));
    let mut t = start(4);
    t.cast(A, "Hearth", &[]);
    assert_eq!(tapped(&t, "Woods"), 3);
    let hearth: ManaCost = "{2/W}{2/G}".parse().unwrap();
    assert_eq!(hearth.mana_value(), 4);
}

// ---- Mana abilities with other costs and effects ----

/// Rules 605.3b, 119.3: a land that hurts is used for what others cannot pay.
#[test]
fn painful_lands() {
    let reef = land(
        "Reef",
        json!([
            tap_for(&["{C}"]),
            makes(
                json!(["tap"]),
                json!([
            {"add_mana": {"mana": ["{U}", "{G}"]}}, {"damage": {"amount": 1, "to": "you"}}])
            )
        ]),
    );
    let cards = vec![
        forest(),
        reef,
        spell("Leaf", "{1}{G}", &[]),
        spell("Wave", "{1}{U}", &[]),
    ];
    for (name, life) in [("Leaf", 20), ("Wave", 19)] {
        let mut t = game(cards.clone())
            .field(A, &["Reef", "Woods"])
            .hand(A, &["Leaf", "Wave"])
            .start();
        t.cast(A, name, &[]);
        assert_eq!((t.life(A), tapped(&t, "Reef"), t.game.stack().len()), (life, 1, 1));
        t.resolve();
        assert_eq!(t.life(A), life + 1);
    }
    // Nobody dies while the engine pays, but it can be used by hand.
    let mut t = game(cards)
        .field(A, &["Reef", "Woods"])
        .hand(A, &["Wave"])
        .life(A, 1)
        .start();
    assert!(!t.castable("Wave"));
    let hurt = |c: &&Choice| matches!(c, Choice::TapForMana { mana, .. } if mana.0[1] == 1);
    let hurt = t.options().iter().find(hurt).unwrap().clone();
    t.submit(hurt);
    assert!(t.game.result().is_some());
}

/// Rules 118.3, 605.1a: other costs of mana abilities have to be possible, and
/// something can only be given up once.
#[test]
fn mana_for_other_costs() {
    let altar = card(
        "Altar",
        json!({"types": ["artifact"], "abilities": [
        makes(json!([{"sacrifice": {"what": {"type": "creature"}}}]), json!([{"add_mana": {"mana": ["{C}{C}"]}}]))]}),
    );
    let drum = card(
        "Drum",
        json!({"types": ["artifact"], "abilities": [
        makes(json!(["tap", {"tap_others": {"what": {"type": "creature"}}}]), json!([{"add_mana": {"mana": ["{G}", "{U}"]}}]))]}),
    );
    let vase = card(
        "Vase",
        json!({"types": ["artifact"], "abilities": [
        {"enters_with": {"counters": [["charge", 2]]}},
        makes(json!([{"remove_counters": {"kind": "charge"}}]), json!([{"add_mana": {"mana": ["{G}", "{U}"]}}]))]}),
    );
    let monkey = json!({"name": "Monkey", "cost": "{4}", "types": ["creature"], "power": 2, "toughness": 2, "abilities": [
        {"activated": {"cost": ["exile_this"], "from": "hand", "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]});
    let well = card(
        "Well",
        json!({"types": ["artifact"], "abilities": [
        makes(json!([{"pay_life": 2}]), json!([{"add_mana": {"mana": ["{B}"]}}]))]}),
    );
    let cards = vec![
        altar,
        drum,
        vase,
        monkey,
        well,
        creature("Bear", 2, 2),
        spell("One", "{G}", &[]),
        spell("Two", "{2}", &[]),
        spell("Three", "{3}", &[]),
        spell("Four", "{4}", &[]),
        spell("Both", "{G}{U}", &[]),
        spell("Dark", "{B}{B}", &[]),
        spell("Vow", "{B}{W/P}", &[]),
    ];
    let can = |field: &[&str], life: i32, name: &str| {
        let mut t = game(cards.clone())
            .field(A, field)
            .hand(A, &[name])
            .life(A, life)
            .start();
        if t.castable(name) {
            t.cast(A, name, &[]);
            assert_eq!(t.game.stack().len(), 1);
            return Some(t);
        }
        None
    };
    // Each Bear is worth two mana, once.
    assert!(can(&["Altar", "Bear"], 20, "Three").is_none());
    let t = can(&["Altar", "Bear", "Bear"], 20, "Four").unwrap();
    assert!(!t.lives("Bear"));
    assert!(can(&["Altar", "Bear", "Bear"], 20, "Two").unwrap().lives("Bear"));
    // A tapped Bear can still be sacrificed.
    assert!(can(&["Altar", "Drum", "Bear"], 20, "Three").is_some());
    assert!(can(&["Altar", "Drum", "Bear"], 20, "Four").is_none());
    assert!(can(&["Drum"], 20, "One").is_none());
    assert!(can(&["Drum", "Drum", "Bear"], 20, "Both").is_none());
    assert!(can(&["Drum", "Drum", "Bear", "Bear"], 20, "Both").is_some());
    let t = can(&["Vase"], 20, "Both").unwrap();
    assert!(t.object("Vase").counters.values().all(|n| *n == 0));
    assert!(can(&["Vase"], 20, "Three").is_none());
    // Life is shared by abilities and Phyrexian mana.
    assert_eq!(can(&["Well"], 5, "Dark").unwrap().life(A), 1);
    assert!(can(&["Well"], 3, "Dark").is_none());
    assert_eq!(can(&["Well"], 4, "Vow").unwrap().life(A), 0);
    assert!(can(&["Well"], 3, "Vow").is_none());

    // A card in the hand helps to cast another one, but not itself.
    let mut t = game(cards.clone()).hand(A, &["Monkey", "One"]).start();
    assert!(!t.castable("Monkey"));
    t.cast(A, "One", &[]);
    assert!(t.in_exile("Monkey"));
}

// ---- Mana with rules ----

/// Rule 106.6: restricted mana only pays for what it says.
#[test]
fn mana_for_one_purpose() {
    let den = |only: Json| {
        land(
            "Den",
            json!([makes(
                json!(["tap"]),
                json!([{"add_mana": {"mana": ["{G}"], "rule": {"only": only}}}])
            )]),
        )
    };
    let bear = json!({"name": "Bear", "cost": "{1}{G}", "types": ["creature"], "power": 2, "toughness": 2, "abilities": [
        makes(json!([{"mana": "{G}"}]), json!([{"gain_life": {"amount": 1}}]))]});
    let tool = with(
        card("Tool", json!({"types": ["artifact"]})),
        json!({"abilities": [
        makes(json!([{"mana": "{G}"}]), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let cards = |only| {
        vec![
            forest(),
            den(only),
            bear.clone(),
            tool.clone(),
            spell("Leaf", "{1}{G}", &[]),
        ]
    };

    let mut t = game(cards(json!({"spell": {"type": "creature"}})))
        .field(A, &["Woods", "Den", "Tool"])
        .hand(A, &["Bear", "Leaf"])
        .start();
    assert!(t.castable("Bear") && !t.castable("Leaf"));
    // It stays in the pool while something else is paid for.
    let den_id = t.on_field("Den");
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == den_id);
    let tap = t.options().iter().find(tap).unwrap().clone();
    t.submit(tap);
    assert_eq!(mana(&t, A), "{G}");
    t.activate(A, "Tool", &[]);
    assert_eq!((mana(&t, A), tapped(&t, "Woods")), ("{G}".into(), 1));
    t.resolve_all();
    assert!(!t.castable("Leaf") && !t.castable("Bear"));
    assert_eq!(t.game.view(B).players[0].marked.len(), 1);

    // For spells or abilities of creatures.
    let only = json!({"any_of": [{"spell": {"type": "creature"}}, {"ability": {"type": "creature"}}]});
    let t = game(cards(only)).field(A, &["Den", "Bear", "Tool"]).start();
    assert_eq!((t.activations("Bear").len(), t.activations("Tool").len()), (1, 0));
}

/// Rules 106.6, 400.7e: mana can give something to the spell, which the
/// permanent keeps.
#[test]
fn mana_that_gives_something() {
    let cave = |gives: Json| {
        let rule = json!({"to": {"type": "creature"}, "gives": gives});
        land(
            "Cave",
            json!([makes(
                json!(["tap"]),
                json!([{"add_mana": {"mana": ["{G}"], "rule": rule}}])
            )]),
        )
    };
    let bear = json!({"name": "Bear", "cost": "{G}", "types": ["creature"], "power": 2, "toughness": 2});
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let start = |gives| {
        game(vec![cave(gives), bear.clone(), no.clone(), spell("Leaf", "{G}", &[])])
            .field(A, &["Cave"])
            .hand(A, &["Bear", "Leaf"])
            .hand(B, &["No"])
            .start()
    };
    for (name, survives) in [("Bear", true), ("Leaf", false)] {
        let mut t = start(json!([{"rule": "cant_be_countered"}]));
        t.cast(A, name, &[]);
        let target = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(B, "No", &[target]);
        assert_eq!(t.lives("Bear") || t.life(A) == 21, survives);
    }
    let mut t = start(json!([{"add_keyword": "haste"}]));
    t.cast_and_resolve(A, "Bear", &[]);
    assert!(t.now("Bear").has(&Keyword::Haste));
}

/// Rule 106.4: mana is lost as each step and phase ends, unless it stays.
#[test]
fn mana_that_stays() {
    let ember = |keeps: bool| {
        instant(
            "Ember",
            &[],
            json!([{"add_mana": {"mana": ["{R}{R}"], "rule": {"keeps": keeps}}}]),
        )
    };
    for keeps in [true, false] {
        let mut t = game(vec![ember(keeps)]).hand(A, &["Ember"]).start();
        t.cast_and_resolve(A, "Ember", &[]);
        assert_eq!(mana(&t, A), "{R}{R}");
        t.to(Step::End);
        assert_eq!(mana(&t, A), if keeps { "{R}{R}" } else { "" });
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(mana(&t, A), "");
    }
}

/// Rule 609.4b: spending mana as though it were of another colour or type.
#[test]
fn mana_as_though_it_were_another() {
    let prism = |any: &str| {
        card(
            "Prism",
            json!({"types": ["artifact"], "abilities": [{"any_mana": {"any": any}}]}),
        )
    };
    let cards = |any| {
        vec![
            forest(),
            prism(any),
            spell("Wave", "{U}", &[]),
            spell("Void", "{C}", &[]),
        ]
    };
    for (any, wave, void) in [("color", true, false), ("type", true, true)] {
        let mut t = game(cards(any))
            .field(A, &["Woods", "Prism"])
            .hand(A, &["Wave", "Void"])
            .start();
        assert_eq!((t.castable("Wave"), t.castable("Void")), (wave, void));
        t.cast(A, "Wave", &[]);
        // The mana itself is still green.
        assert_eq!(t.game.view(A).stack[0].cast.spent.to_string(), "{G}");
    }
}

/// Rule 601.2h: whatever is used first, the rest can still be paid. Games with
/// random choices and every way to pay never get stuck and never go back.
#[test]
fn every_offered_payment_works() {
    let ability = |cost: Json, mana: &[&str]| makes(cost, json!([{"add_mana": {"mana": mana}}]));
    let artifact = |name: &str, a: Json| card(name, json!({"types": ["artifact"], "abilities": [a]}));
    let mut cards = vec![
        forest(),
        with(
            land("Drift", json!([tap_for(&["{U}", "{G}"])])),
            json!({"supertypes": ["snow"]}),
        ),
        land(
            "Reef",
            json!([
                tap_for(&["{C}"]),
                makes(
                    json!(["tap"]),
                    json!([
            {"add_mana": {"mana": ["{B}", "{G}"]}}, {"damage": {"amount": 1, "to": "you"}}])
                )
            ]),
        ),
        land(
            "Den",
            json!([makes(
                json!(["tap"]),
                json!([{"add_mana": {"mana": ["{G}{G}"],
            "rule": {"only": {"spell": {"type": "creature"}}}}}])
            )]),
        ),
        artifact(
            "Altar",
            ability(json!([{"sacrifice": {"what": {"type": "creature"}}}]), &["{C}{C}"]),
        ),
        artifact(
            "Drum",
            ability(
                json!(["tap", {"tap_others": {"what": {"type": "creature"}}}]),
                &["{G}", "{U}"],
            ),
        ),
        artifact(
            "Mill",
            ability(json!([{"sacrifice": {"what": {"type": "artifact"}}}]), &["{C}"]),
        ),
        artifact("Well", ability(json!([{"pay_life": 1}]), &["{B}"])),
        with(
            creature("Elf", 1, 1),
            json!({"cost": "{G}", "abilities": [tap_for(&["{G}"])]}),
        ),
        with(creature("Ape", 2, 2), json!({"cost": "{G/P}", "keywords": ["convoke"]})),
        with(
            creature("Hulk", 5, 5),
            json!({"cost": "{3}{2/U}{G}", "keywords": ["convoke", "delve"]}),
        ),
        spell("Work", "{4}{B/P}{B/P}", &["improvise", "delve"]),
        spell("Icicle", "{S}{1}", &["convoke"]),
    ];
    cards.push(
        json!({"name": "Rite", "cost": "{X}{B}", "types": ["sorcery"], "keywords": ["convoke", "improvise", "delve"],
        "additional_costs": [{"sacrifice": {"what": "any"}}], "spell": {"effects": [{"draw": {"count": 1}}]}}),
    );
    let names: Vec<String> = cards.iter().map(|c| c["name"].as_str().unwrap().into()).collect();
    let mut db = CardDb::new();
    for c in cards {
        db.add(serde_json::from_value(c).unwrap()).unwrap();
    }
    let db = std::sync::Arc::new(db);
    let deck: Vec<(String, u32)> = names.iter().map(|n| (n.clone(), 4)).collect();
    let mut paid = std::collections::BTreeMap::new();
    for seed in 0..60 {
        let mut g = Game::new(db.clone(), GameConfig::default(), &[deck.clone(), deck.clone()], seed).unwrap();
        let mut random = seed;
        for _ in 0..1500 {
            let Some(d) = g.decision() else { break };
            random = random
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let i = (random >> 33) as usize % d.options.len();
            if matches!(d.kind, DecisionKind::PayMana { .. }) {
                let how = format!("{:?}", d.options[i]);
                let how = how.split(|c: char| !c.is_alphanumeric()).next().unwrap().to_string();
                *paid.entry(how).or_insert(0) += 1;
            }
            let events = g.choose(i).unwrap();
            assert!(
                !events.iter().any(|e| matches!(e, Event::ActionTakenBack { .. })),
                "seed {seed}"
            );
        }
    }
    assert!(paid.len() == 4 && paid.values().all(|n| *n > 50), "{paid:?}");
}

/// A land that turns itself into a creature is better paid for by other lands,
/// but it can pay for itself if there is nothing else.
#[test]
fn own_mana_comes_last() {
    let machine = card(
        "Machine",
        json!({"types": ["land"], "abilities": [
            tap_for(&["{C}"]),
            {"activated": {"cost": [{"mana": "{1}"}], "do": {"effects": [{"modify": {"what": "this", "gives": [
                {"add_type": "creature"}, {"set_pt": [2, 2]}]}}]}}}]}),
    );
    for others in [true, false] {
        let field: &[&str] = if others { &["Machine", "Woods"] } else { &["Machine"] };
        let mut t = game(vec![machine.clone(), forest()]).field(A, field).start();
        t.activate(A, "Machine", &[]);
        t.resolve_all();
        assert_eq!(t.pt("Machine"), (2, 2));
        assert_eq!(t.object("Machine").tapped, !others);
        assert!(!others || t.object("Woods").tapped);
    }
}
