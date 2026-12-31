//! What conditions and numbers can ask about: the last turn, this combat, the
//! party, the mana that a spell was cast with, and what was true as it was cast.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn spell(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn gain(amount: Json) -> Json {
    json!({"gain_life": {"amount": amount}})
}
/// An instant that gains `n` life if this is true.
fn ask(name: &str, is: Json, n: u32) -> Json {
    spell(name, json!([{"if": {"is": is, "then": [gain(json!(n))]}}]))
}
fn some(what: Json) -> Json {
    json!({"at_least": [what, 1]})
}
fn a(subtypes: &[&str], name: &str) -> Json {
    with(creature(name, 2, 2), json!({"subtypes": subtypes}))
}

/// Rule 700.8: up to one each of Cleric, Rogue, Warrior and Wizard. A creature with
/// several of the types is only one of them, whichever makes the party larger.
#[test]
fn the_party() {
    let size = |mine: &[&str]| {
        let t = game(vec![
            a(&["Cleric", "Rogue"], "Priest"),
            a(&["Rogue"], "Thief"),
            a(&["Wizard", "Warrior", "Rogue", "Cleric"], "Hero"),
            a(&["Wizard"], "Mage"),
            a(&["Bear"], "Bear"),
            with(
                creature("Sizer", 0, 1),
                json!({"abilities": [{"static": {"affects": "this", "gives": [{"add_pt": [{"party": "you"}, 0]}]}}]}),
            ),
        ])
        .field(A, &[&["Sizer"], mine].concat())
        .field(B, &["Mage", "Mage"])
        .start();
        t.pt("Sizer").0
    };
    assert_eq!(size(&[]), 0);
    assert_eq!(size(&["Bear"]), 0);
    assert_eq!(size(&["Thief", "Thief"]), 1);
    assert_eq!(size(&["Hero"]), 1);
    assert_eq!(size(&["Priest", "Thief"]), 2);
    assert_eq!(size(&["Thief", "Priest"]), 2);
    assert_eq!(size(&["Hero", "Hero", "Thief"]), 3);
    assert_eq!(size(&["Mage", "Hero", "Priest", "Thief", "Hero"]), 4);
}

/// "If no spells were cast last turn", and "if you lost life during your last turn"
/// for a player whose last turn was two turns ago.
#[test]
fn the_last_turn() {
    let cast = some(json!({"happened": {"casts_spell": {"who": "any"}}}));
    let mut t = game(vec![
        spell("Free", json!([{"scry": 0}])),
        ask("Quiet", json!({"not": {"last_turn": {"is": cast}}}), 1),
        ask("Mine", json!({"last_turn": {"of": "you", "is": cast}}), 10),
    ])
    .hand(A, &["Free", "Quiet", "Quiet", "Mine", "Mine"])
    .start();
    // Nothing has happened before the first turn.
    t.cast_and_resolve(A, "Quiet", &[]);
    t.cast_and_resolve(A, "Mine", &[]);
    assert_eq!(t.life(A), 21);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Quiet", &[]);
    assert_eq!(t.life(A), 22, "nobody cast a spell in turn 2");
    t.cast_and_resolve(A, "Mine", &[]);
    assert_eq!(t.life(A), 32, "turn 1 was the last turn of this player");
}

/// The same for the turn right before: a spell of any player counts.
#[test]
fn a_spell_was_cast_last_turn() {
    let cast = some(json!({"happened": {"casts_spell": {"who": "any"}}}));
    let mut t = game(vec![
        spell("Free", json!([{"scry": 0}])),
        ask("Quiet", json!({"not": {"last_turn": {"is": cast}}}), 1),
    ])
    .hand(A, &["Quiet"])
    .hand(B, &["Free"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Free", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Quiet", &[]);
    assert_eq!(t.life(A), 20);
}

/// Rule 106.3: mana has a source, and a spell can ask for its colour and what made it.
#[test]
fn the_mana_that_was_spent() {
    let of = |what: &str| json!({"spent_of": {"what": what}});
    let sum = |x: Json, y: Json| gain(json!({"plus": [x, {"times": [10, y]}]}));
    let cost = |c: Json, cost: &str| with(c, json!({"cost": cost}));
    let gem = with(mana_rock("Gem", "{R}"), json!({"subtypes": ["Treasure"]}));
    let elf = with(
        mana_rock("Elf", "{G}"),
        json!({"types": ["creature"], "power": 1, "toughness": 1}),
    );
    let cards = vec![
        cost(spell("Colors", json!([sum(of("R"), of("G"))])), "{2}"),
        cost(spell("Sources", json!([sum(of("treasure"), of("creature"))])), "{2}"),
        gem,
        elf,
        mana_rock("Rock", "{R}"),
    ];
    let life = |spell: &str, with: &[&str]| {
        let mut t = game(cards.clone()).field(A, with).hand(A, &[spell]).start();
        t.cast_and_resolve(A, spell, &[]);
        t.life(A) - 20
    };
    assert_eq!(life("Colors", &["Gem", "Elf"]), 11);
    assert_eq!(life("Colors", &["Gem", "Rock"]), 2);
    assert_eq!(life("Sources", &["Gem", "Elf"]), 11);
    assert_eq!(life("Sources", &["Gem", "Gem"]), 2);
    assert_eq!(life("Sources", &["Rock", "Rock"]), 0);
}

/// "That spell" after it was countered: what it was, and the mana spent to cast it
/// (rule 608.2h).
#[test]
fn a_spell_that_was_countered() {
    let stop = instant(
        "Stop",
        &[json!({"spell": "any"})],
        json!([
            {"counter": {"target": 0}},
            gain(json!({"mana_spent_on": "moved"})),
            {"if": {"is": {"matches": ["moved", {"color": "R"}]}, "then": [gain(json!(10))]}}
        ]),
    );
    let bolt = with(spell("Bolt", json!([gain(json!(1))])), json!({"cost": "{1}{R}"}));
    let mut t = game(vec![stop, bolt, mana_rock("Rock", "{R}")])
        .field(B, &["Rock", "Rock"])
        .hand(A, &["Stop"])
        .hand(B, &["Bolt"])
        .start();
    t.cast(B, "Bolt", &[]);
    let bolt = t.game.stack()[0].id;
    t.cast(A, "Stop", &[Target::Object(bolt)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (32, 20));
}

/// Pack tactics: the total power of the creatures as they were declared. Neither a
/// later bonus nor a creature that is gone changes it.
#[test]
fn the_power_that_attacked() {
    let pump = instant(
        "Pump",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [5, 0]}]}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![
        creature("Wolf", 3, 3),
        creature("Bear", 2, 2),
        ask("Pack", json!({"at_least": ["attack_power", 6]}), 10),
        ask("Pair", json!({"at_least": ["attack_power", 5]}), 1),
        pump,
        kill,
    ])
    .field(A, &["Wolf", "Bear"])
    .hand(A, &["Pack", "Pair", "Pump", "Kill"])
    .start();
    t.attack(&["Wolf", "Bear"]);
    let (wolf, bear) = (t.target("Wolf"), t.target("Bear"));
    t.cast_and_resolve(A, "Pump", &[wolf]);
    t.cast_and_resolve(A, "Kill", &[bear]);
    t.cast_and_resolve(A, "Pack", &[]);
    t.cast_and_resolve(A, "Pair", &[]);
    assert_eq!(t.life(A), 21);
}

/// "For each other spell named this that you've cast this game", in any turn, also if it
/// was countered. "At least 10 life more than your starting life total."
#[test]
fn this_game() {
    let more = json!({"at_least": ["starting_life", 20]});
    let mut t = game(vec![
        spell("Echo", json!([gain(json!({"cast_this_game": "Echo"}))])),
        spell("All", json!([gain(json!({"cast_this_game": null}))])),
        ask("Start", more, 100),
        instant("Stop", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
    ])
    .hand(A, &["Echo", "Echo", "Echo", "All", "Start"])
    .hand(B, &["Stop", "Echo"])
    .start();
    t.cast(A, "Echo", &[]);
    let echo = t.game.stack()[0].id;
    t.cast(B, "Stop", &[Target::Object(echo)]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(B, "Echo", &[]);
    assert_eq!(t.life(B), 21);
    t.cast_and_resolve(A, "Echo", &[]);
    assert_eq!(t.life(A), 22);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Echo", &[]);
    assert_eq!(t.life(A), 25);
    t.cast_and_resolve(A, "All", &[]);
    assert_eq!(t.life(A), 29);
    t.cast_and_resolve(A, "Start", &[]);
    assert_eq!(t.life(A), 129);
}

/// "During your first, second or third turn of the game" counts only your own.
#[test]
fn how_many_turns() {
    let turns = json!({"tally": {"of": "turns"}});
    let mut t = game(vec![spell("Count", json!([gain(turns)]))])
        .hand(A, &["Count", "Count"])
        .hand(B, &["Count"])
        .start();
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 21);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Count", &[]);
    assert_eq!(t.life(B), 21);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 23);
}

/// "Whenever you create a token" triggers once for each, whoever's effect made it, and
/// `that` is the token.
#[test]
fn tokens_that_are_created() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let two = json!([{"create_token": {"token": "Imp", "count": 2}}]);
    let raiser = with(
        creature("Raiser", 1, 1),
        json!({"abilities": [trigger(
            json!({"creates": {}}),
            json!([{"modify": {"what": "that", "gives": [{"add_pt": [2, 0]}]}}]),
        )]}),
    );
    let mut t = game(vec![imp, spell("Imps", two), raiser])
        .field(A, &["Raiser"])
        .hand(A, &["Imps"])
        .hand(B, &["Imps"])
        .start();
    t.cast_and_resolve(B, "Imps", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Imps", &[]);
    t.whatever();
    t.resolve_all();
    let mut all: Vec<_> = t
        .all_on_field("Imp")
        .into_iter()
        .map(|id| t.game.characteristics(id).unwrap().power)
        .collect();
    all.sort();
    assert_eq!(all, [Some(1), Some(1), Some(3), Some(3)]);
}

/// Rule 120.10: excess damage is what goes beyond lethal damage, all at once for all
/// that is dealt at the same time.
#[test]
fn too_much_damage() {
    let sadist = |what: Json| {
        with(
            creature("Sadist", 0, 9),
            json!({"abilities": [trigger(json!({"is_dealt_excess": what}), json!([gain(json!("that_much"))]))]}),
        )
    };
    let bolt = instant(
        "Bolt",
        &[a_creature()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    let start = |what: Json| {
        game(vec![
            sadist(what),
            bolt.clone(),
            creature("Ox", 2, 4),
            creature("Wolf", 3, 3),
        ])
        .field(A, &["Sadist", "Wolf"])
        .field(B, &["Ox"])
        .hand(A, &["Bolt", "Bolt"])
        .start()
    };
    let foe = json!({"what": {"controller": "opponent"}});
    let mut t = start(foe.clone());
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Bolt", &[ox]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Bolt", &[ox]);
    t.resolve_all();
    assert_eq!(t.life(A), 22, "three more, and one was enough");

    let calm = json!({"what": {"controller": "opponent"}, "noncombat_only": true});
    for (what, life) in [(foe, 22), (calm, 20)] {
        let mut t = start(what);
        t.attack(&["Wolf"]);
        t.go_to_blockers();
        t.block(&[("Ox", "Wolf")]);
        let ox = t.target("Ox");
        // One damage less than lethal is left, and the Wolf deals three.
        t.cast_and_resolve(A, "Bolt", &[ox]);
        t.to(Step::EndCombat);
        t.resolve_all();
        assert_eq!(t.life(A), life, "two more than enough in combat");
        assert!(!t.lives("Ox"));
    }
}

/// "If it attacked this combat", "if it was blocked this combat": in a second combat
/// phase what happened in the first one doesn't count (rule 506.1).
#[test]
fn this_combat() {
    let attacked = |more: Json| {
        let mut is = some(json!({"happened": {"attacks": {"named": "Bear"}}}));
        if more != Json::Null {
            is = json!({"this_combat": is});
        }
        is
    };
    let angel = with(
        creature("Angel", 3, 3),
        json!({"abilities": [{"triggered": {"when": {"attacks": "this"}, "nth": 1, "do": {
            "effects": [{"untap": "this"}, {"extra_phases": ["combat"]}]}}}]}),
    );
    let mut t = game(vec![
        angel,
        creature("Bear", 2, 2),
        ask("Now", attacked(json!(1)), 1),
        ask("Today", attacked(Json::Null), 10),
    ])
    .field(A, &["Angel", "Bear"])
    .hand(A, &["Now", "Now", "Today"])
    .start();
    t.attack(&["Angel", "Bear"]);
    t.resolve_all();
    t.cast_and_resolve(A, "Now", &[]);
    assert_eq!(t.life(A), 21);
    t.until(|t| t.asked() == "declare_attackers");
    t.attack(&["Angel"]);
    t.cast_and_resolve(A, "Now", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Today", &[]);
    assert_eq!(t.life(A), 31);
}

/// "If you controlled a Dragon as you cast this spell" is settled then, and a copy was
/// never cast.
#[test]
fn as_it_was_cast() {
    let dragon = some(json!({"count": {"all": [{"subtype": "Dragon"}, {"controller": "you"}]}}));
    let scorn = with(
        spell(
            "Scorn",
            json!([{"if": {"is": {"as_cast": 0}, "then": [gain(json!(5))], "else": [gain(json!(1))]}}]),
        ),
        json!({"as_cast": [dragon]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let make = spell("Make", json!([{"create_token": {"token": "Whelp"}}]));
    let copy = instant(
        "Copy",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let whelp = with(a(&["Dragon"], "Whelp"), json!({"token": true}));
    let start = |field: &[&str]| {
        game(vec![
            scorn.clone(),
            kill.clone(),
            make.clone(),
            copy.clone(),
            whelp.clone(),
            a(&["Dragon"], "Dragon"),
        ])
        .field(A, field)
        .hand(A, &["Scorn", "Kill", "Make", "Copy"])
        .start()
    };
    // The Dragon is gone when it resolves.
    let mut t = start(&["Dragon"]);
    t.cast(A, "Scorn", &[]);
    let dragon = t.target("Dragon");
    t.cast_and_resolve(A, "Kill", &[dragon]);
    t.resolve_all();
    assert_eq!(t.life(A), 25);
    // It comes too late.
    let mut t = start(&[]);
    t.cast(A, "Scorn", &[]);
    t.cast_and_resolve(A, "Make", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    // The copy.
    let mut t = start(&["Dragon"]);
    t.cast(A, "Scorn", &[]);
    let scorn = t.game.stack()[0].id;
    t.cast(A, "Copy", &[Target::Object(scorn)]);
    t.resolve();
    t.resolve();
    assert_eq!(t.life(A), 21);
    t.resolve_all();
    assert_eq!(t.life(A), 26);
}
