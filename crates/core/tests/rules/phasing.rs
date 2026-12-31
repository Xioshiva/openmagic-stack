//! Phasing (rule 702.26).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn did(what: Json, word: &str) -> Json {
    json!({"does": {"what": what, "word": word}})
}
/// A 2/2 with phasing that gains 1 life as it phases in, 10 as it enters, and loses 5
/// as it phases out.
fn drake() -> Json {
    let abilities = json!([
        trigger(did(json!("this"), "phases in"), json!([{"gain_life": {"amount": 1}}])),
        trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 10}}])),
        trigger(did(json!("this"), "phases out"), json!([{"lose_life": {"amount": 5}}])),
        trigger(json!({"leaves": "this"}), json!([{"lose_life": {"amount": 100}}]))
    ]);
    with(
        keywords(creature("Drake", 2, 2), &["phasing"]),
        json!({"abilities": abilities}),
    )
}
/// "Target permanent phases out."
fn fade() -> Json {
    instant(
        "Fade",
        &[json!({"permanent": "any"})],
        json!([{"phase_out": {"what": {"target": 0}}}]),
    )
}
fn sweep() -> Json {
    instant("Sweep", &[], json!([{"destroy": {"each": {"type": "creature"}}}]))
}
/// An Aura or an Equipment that gives +1/+1.
fn attached(name: &str, subtype: &str) -> Json {
    let mut c = card(
        name,
        json!({"types": ["enchantment"], "subtypes": [subtype], "enchant": {"type": "creature"},
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    if subtype == "Equipment" {
        c["types"] = json!(["artifact"]);
        c["keywords"] = json!([{"equip": "{0}"}]);
        c.as_object_mut().unwrap().remove("enchant");
    }
    c
}
fn away(t: &Table) -> Vec<String> {
    let mut names: Vec<String> = t.game.view(A).phased_out.iter().map(|c| c.now.name.clone()).collect();
    names.sort();
    names
}

/// Rules 702.26a and 702.26d: every second untap step it is gone, and it never left.
#[test]
fn there_and_back() {
    let mut t = game(vec![
        drake(),
        instant(
            "Grow",
            &[a_creature()],
            json!([
                {"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}, {"tap": {"target": 0}}
            ]),
        ),
    ])
    .field(A, &["Drake"])
    .hand(A, &["Grow"])
    .start();
    let drake = t.target("Drake");
    t.cast_and_resolve(A, "Grow", &[drake]);
    for (turn, there) in [(2, true), (3, false), (4, false), (5, true), (6, true), (7, false)] {
        t.go_to_turn(turn, Step::Draw);
        assert_eq!(t.lives("Drake"), there, "turn {turn}");
        assert_eq!(away(&t).len(), usize::from(!there));
        if there {
            assert_eq!(t.target("Drake"), drake);
            assert_eq!(t.pt("Drake"), (3, 3));
        }
    }
    assert_eq!(t.life(A), 20 - 5 + 1 - 5);
}

/// It untaps right after it phased in, and it can attack.
#[test]
fn ready_at_once() {
    let mut t = game(vec![drake()]).hand(A, &["Drake"]).start();
    t.cast_and_resolve(A, "Drake", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.lives("Drake"));
    t.go_to_turn(5, Step::PrecombatMain);
    t.attack(&["Drake"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    assert!(t.object("Drake").tapped);
}

/// Rule 702.26g: what is attached goes and comes with it, also when it is the opponent's.
#[test]
fn attached_things() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        attached("Sword", "Equipment"),
        attached("Curse", "Aura"),
        fade(),
        sweep(),
    ])
    .field(A, &["Bear", "Sword"])
    .hand(A, &["Sweep"])
    .hand(B, &["Curse", "Fade"])
    .start();
    let bear = t.target("Bear");
    t.activate(A, "Sword", &[bear]);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Curse", &[bear]);
    assert_eq!(t.pt("Bear"), (4, 4));
    t.cast_and_resolve(B, "Fade", &[bear]);
    assert_eq!(away(&t), ["Bear", "Curse", "Sword"]);
    t.cast_and_resolve(A, "Sweep", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Bear"), (4, 4));
    assert_eq!(t.game.controller(t.on_field("Curse")), Some(B));
    assert!(away(&t).is_empty());
}

/// Rule 702.26i: an Aura that phased out alone looks for what it was attached to.
#[test]
fn an_aura_alone() {
    let mut curse = attached("Curse", "Aura");
    curse["keywords"] = json!(["phasing"]);
    let sword = keywords(attached("Sword", "Equipment"), &["phasing"]);
    let mut sword = with(sword, json!({}));
    sword["keywords"] = json!(["phasing", {"equip": "{0}"}]);
    for dead in [false, true] {
        let mut t = game(vec![creature("Bear", 2, 2), curse.clone(), sword.clone(), sweep()])
            .field(A, &["Bear", "Sword"])
            .hand(A, &["Curse", "Sweep"])
            .start();
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Curse", &[bear]);
        t.activate(A, "Sword", &[bear]);
        t.resolve_all();
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.pt("Bear"), (2, 2));
        assert_eq!(away(&t), ["Curse", "Sword"]);
        if dead {
            t.cast_and_resolve(A, "Sweep", &[]);
        }
        t.go_to_turn(5, Step::PrecombatMain);
        assert!(t.lives("Sword"));
        if dead {
            assert!(t.in_graveyard(A, "Curse"));
            assert_eq!(t.object("Sword").attached_to, None);
        } else {
            assert_eq!(t.pt("Bear"), (4, 4));
        }
    }
}

/// Rules 702.26b, 702.26e and 702.26f: nothing finds it, its own effects stop, and what
/// it got lasts as long as always.
#[test]
fn as_if_it_was_not_there() {
    let lord = with(
        creature("Lord", 2, 2),
        json!({"abilities": [{"static": {"affects": {"named": "Bear"}, "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let paint = instant(
        "Paint",
        &[a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "flying"}], "until": "forever"}},
            {"modify": {"what": {"target": 0}, "gives": [{"add_pt": [5, 5]}]}}
        ]),
    );
    let axe = instant(
        "Axe",
        &[a_creature()],
        json!([{"destroy": {"target": 0}}, {"draw": {}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), lord, paint, axe, fade()])
        .field(A, &["Bear", "Lord"])
        .hand(A, &["Paint", "Axe", "Fade"])
        .start();
    let lord = t.target("Lord");
    t.cast_and_resolve(A, "Paint", &[lord]);
    assert_eq!((t.pt("Lord"), t.pt("Bear")), ((7, 7), (3, 3)));
    t.cast(A, "Axe", &[lord]);
    t.cast(A, "Fade", &[lord]);
    t.resolve_all();
    // No target, no card.
    assert_eq!(t.hand_size(A), 0);
    assert_eq!(t.pt("Bear"), (2, 2));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((t.pt("Lord"), t.pt("Bear")), ((2, 2), (3, 3)));
    assert!(t.now("Lord").has(&Keyword::Flying));
}

/// "For as long as" ends if one of the two phases out.
#[test]
fn borrowed() {
    let thief = with(
        creature("Thief", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {
            "targets": [{"what": a_creature()}],
            "effects": [{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": {"while_this": {"controller": "you"}}}}]
        }}}]}),
    );
    for gone in ["Thief", "Bear"] {
        let mut t = game(vec![creature("Bear", 2, 2), thief.clone(), fade()])
            .field(A, &["Thief"])
            .field(B, &["Bear"])
            .hand(A, &["Fade"])
            .start();
        let bear = t.on_field("Bear");
        t.activate(A, "Thief", &[Target::Object(bear)]);
        t.resolve_all();
        assert_eq!(t.game.controller(bear), Some(A));
        let it = t.target(gone);
        t.cast_and_resolve(A, "Fade", &[it]);
        // It phases in under the control of the player who had it, and nobody else.
        t.go_to_turn(3, Step::PrecombatMain);
        let of = if gone == "Thief" { B } else { A };
        assert_eq!(t.game.controller(bear), Some(of), "{gone}");
    }
}

/// Rule 506.4: it is no longer attacking or blocking.
#[test]
fn out_of_combat() {
    for gone in ["Bear", "Ox"] {
        let mut t = game(vec![creature("Bear", 2, 2), creature("Ox", 2, 4), fade()])
            .field(A, &["Bear"])
            .field(B, &["Ox"])
            .hand(B, &["Fade"])
            .start();
        t.attack(&["Bear"]);
        t.block(&[("Ox", "Bear")]);
        let it = t.target(gone);
        t.cast_and_resolve(B, "Fade", &[it]);
        t.to(Step::PostcombatMain);
        // The attacker stays blocked.
        assert_eq!(t.life(B), 20);
        assert_eq!(away(&t), [gone]);
    }
}

/// "Target creature phases out until this leaves the battlefield. Tap it as it phases in
/// this way."
#[test]
fn until_something_leaves() {
    let cell = with(
        creature("Cell", 0, 3),
        json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": {
            "targets": [{"what": a_creature()}],
            "effects": [{"phase_out": {"what": {"target": 0}, "until_this_leaves": true, "tapped": true}}]
        }}}]}),
    );
    let axe = instant("Axe", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![creature("Bear", 2, 2), cell.clone(), axe.clone()])
        .field(B, &["Bear"])
        .hand(A, &["Cell"])
        .hand(B, &["Axe"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Cell", &[]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(away(&t), ["Bear"]);
    let cell_there = t.target("Cell");
    t.cast_and_resolve(B, "Axe", &[cell_there]);
    assert_eq!(t.target("Bear"), bear);
    assert!(t.object("Bear").tapped);

    // It was gone before the ability resolved.
    let mut t = game(vec![creature("Bear", 2, 2), cell, axe])
        .field(B, &["Bear"])
        .hand(A, &["Cell"])
        .hand(B, &["Axe"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Cell", &[]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(bear));
    let cell_there = t.target("Cell");
    t.cast(B, "Axe", &[cell_there]);
    t.resolve_all();
    assert_eq!(t.target("Bear"), bear);
}

#[test]
fn kept_in_and_out() {
    let chain = instant(
        "Chain",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"rule": "cant_phase_out"}], "until": "your_next_turn"}}]),
    );
    let mut t = game(vec![drake(), chain])
        .field(A, &["Drake"])
        .hand(B, &["Chain"])
        .start();
    let it = t.target("Drake");
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Chain", &[it]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.lives("Drake"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.lives("Drake"));

    // "Target creature phases out. It can't phase in for as long as you control this." And
    // "permanents can't phase in".
    let seal = |name: &str, how: Json| {
        with(
            creature(name, 0, 3),
            json!({"abilities": [
                {"triggered": {"when": {"enters": "this"}, "do": {"targets": [{"what": a_creature()}], "effects": how}}}
            ]}),
        )
    };
    let once = seal(
        "Seal",
        json!([
            {"phase_out": {"what": {"target": 0}}},
            {"modify": {"what": "last", "gives": [{"rule": "cant_phase_in"}], "until": {"while_this": {"controller": "you"}}}}
        ]),
    );
    let mut always = seal("Seal", json!([{"phase_out": {"what": {"target": 0}}}]));
    let rule = json!({"rules_for": {"who": "each_player", "rules": ["cant_phase_in"]}});
    always["abilities"].as_array_mut().unwrap().push(rule);
    let axe = instant("Axe", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    for seal in [once, always] {
        let mut t = game(vec![creature("Bear", 2, 2), seal, axe.clone()])
            .field(B, &["Bear"])
            .hand(A, &["Seal"])
            .hand(B, &["Axe"])
            .start();
        let bear = t.target("Bear");
        t.cast(A, "Seal", &[]);
        t.until(|t| t.asked() == "choose_target");
        t.submit(Choice::Target(bear));
        t.resolve_all();
        t.go_to_turn(4, Step::PrecombatMain);
        assert_eq!(away(&t), ["Bear"]);
        let it = t.target("Seal");
        t.cast_and_resolve(B, "Axe", &[it]);
        assert_eq!(away(&t), ["Bear"]);
        t.go_to_turn(6, Step::PrecombatMain);
        assert_eq!(t.target("Bear"), bear);
    }
}

/// "Simultaneously, all phased-out creatures phase in and all creatures with phasing phase
/// out." Tokens phase like everything else, and a saved game has all of it.
#[test]
fn time_and_tide() {
    let tide = instant(
        "Tide",
        &[],
        json!([{"phase_out": {
            "what": {"each": {"all": [{"type": "creature"}, {"has_keyword": "phasing"}]}},
            "back": {"type": "creature"}
        }}]),
    );
    let wisp = with(creature("Wisp", 1, 1), json!({"token": true}));
    let make = instant("Make", &[], json!([{"create_token": {"token": "Wisp"}}]));
    let gem = card("Gem", json!({"types": ["artifact"]}));
    let mut t = game(vec![drake(), tide, wisp, make, gem, fade()])
        .field(A, &["Drake", "Gem"])
        .hand(A, &["Make", "Fade", "Fade", "Tide"])
        .start();
    t.cast_and_resolve(A, "Make", &[]);
    for name in ["Wisp", "Gem"] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Fade", &[it]);
    }
    assert_eq!(away(&t), ["Gem", "Wisp"]);
    let text = serde_json::to_string(&t.game).unwrap();
    let mut back: Game = serde_json::from_str(&text).unwrap();
    back.attach_db(t.game.db().clone()).unwrap();
    t.game = back;
    t.cast_and_resolve(A, "Tide", &[]);
    assert_eq!(away(&t), ["Drake", "Gem"]);
    assert!(t.lives("Wisp"));
}

/// Rules 702.26k and 702.26n: a player leaves, with what is theirs. What phased out under
/// their control comes back once their next turn would have begun.
#[test]
fn its_player_leaves() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let c = PlayerId(2);
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ox", 2, 4), steal, fade()])
        .players(3)
        .field(B, &["Ox"])
        .field(c, &["Bear"])
        .hand(B, &["Steal", "Fade", "Fade"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.cast_and_resolve(B, "Steal", &[bear]);
    t.cast_and_resolve(B, "Fade", &[bear]);
    t.cast_and_resolve(B, "Fade", &[ox]);
    assert_eq!(away(&t), ["Bear", "Ox"]);
    t.leave(B);
    assert_eq!(away(&t), ["Bear"]);
    let mut turns = vec![];
    t.until(|t| t.lives("Bear"));
    turns.push((t.game.active_player(), t.game.controller(t.on_field("Bear"))));
    assert_eq!(turns, [(c, Some(c))]);
    assert_eq!(t.game.turn(), 5);
}

/// "Landwalk of the chosen type" is about what the Aura chose, not about its
/// creature. "Choose a land type" also offers the types that no basic land has.
#[test]
fn landwalk_of_the_chosen_type() {
    let cloak = card(
        "Cloak",
        json!({
            "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [
                {"as_enters": [{"choose": {"what": "land_type"}}]},
                {"static": {"affects": "host", "gives": [{"add_keyword": {"landwalk": {"chosen": "land_type"}}}]}},
            ],
        }),
    );
    let gate = card("Portal", json!({"types": ["land"], "subtypes": ["Gate"]}));
    let mut t = game(vec![cloak, gate, creature("Bear", 2, 2), creature("Wall", 0, 4)])
        .field(A, &["Bear"])
        .field(B, &["Portal", "Wall"])
        .hand(A, &["Cloak"])
        .start();
    let bear = t.object("Bear").id;
    t.cast(A, "Cloak", &[Target::Object(bear)]);
    t.pass();
    t.pass();
    t.submit(Choice::Word("Gate".into()));
    t.attack(&["Bear"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 18, "the wall could not block");
}
