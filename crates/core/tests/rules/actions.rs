//! Keyword actions that are written down in `actions.json`, delayed triggers
//! that last, and cards outside the game (rules 400.11, 603.7, 701).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A free instant without targets.
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn bear() -> Json {
    creature("Bear", 2, 2)
}
fn land(name: &str) -> Json {
    card(name, json!({"types": ["land"]}))
}
/// A card that costs this much.
fn costing(name: &str, cost: &str) -> Json {
    with(creature(name, 1, 1), json!({ "cost": cost }))
}
fn plus(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("+1/+1").copied().unwrap_or(0)
}
/// Chooses the option whose text has this in it.
fn choose(t: &mut Table, text: &str) {
    let fits = |c: &&Choice| t.game.describe(c).contains(text);
    let c = t.options().iter().find(fits);
    let c = c.unwrap_or_else(|| panic!("no {text} among {:?}", t.options()));
    t.submit(c.clone());
}

// ---- Actions ----

/// Rule 701.47a: the first time makes an Army, later the same one grows and
/// learns another creature type.
#[test]
fn amass() {
    let army = with(
        creature("Horde", 0, 0),
        json!({"token": true, "subtypes": ["Zombie", "Army"]}),
    );
    let amass = |name: &str, n: u32, word: &str| {
        does(
            name,
            json!([{"action": {"amass": {"number": n, "word": word, "token": "Horde"}}}]),
        )
    };
    let seer = watcher("Seer", json!({"does": {"who": "you", "word": "amasses"}}));
    let mut t = game(vec![amass("Rise", 2, "Zombie"), amass("March", 1, "Orc"), army, seer])
        .hand(A, &["Rise", "March"])
        .field(A, &["Seer"])
        .start();
    t.cast_and_resolve(A, "Rise", &[]);
    assert_eq!(t.pt("Horde"), (2, 2));
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "March", &[]);
    assert_eq!((t.pt("Horde"), t.all_on_field("Horde").len()), ((3, 3), 1));
    let types = &t.now("Horde").subtypes;
    assert!(["Zombie", "Army", "Orc"].iter().all(|s| types.contains(*s)));
}

/// Rule 701.39a: only creatures with the least toughness.
#[test]
fn bolster() {
    let cards = vec![
        does("Drill", json!([{"action": {"bolster": 2}}])),
        creature("Wall", 0, 5),
        creature("Mouse", 3, 1),
        creature("Rat", 1, 1),
    ];
    let mut t = game(cards)
        .hand(A, &["Drill"])
        .field(A, &["Wall", "Mouse", "Rat"])
        .start();
    t.cast(A, "Drill", &[]);
    t.resolve();
    assert_eq!(t.options().len(), 2);
    choose(&mut t, "Mouse");
    assert_eq!((plus(&t, "Mouse"), plus(&t, "Wall"), plus(&t, "Rat")), (2, 0, 0));
}

/// Rule 701.36: a copy of a creature token, and nothing without one.
#[test]
fn populate() {
    let cards = vec![
        does("Bloom", json!([{"action": "populate"}])),
        does("Hatch", json!([{"create_token": {"token": "Chick"}}])),
        with(creature("Chick", 1, 1), json!({"token": true})),
    ];
    let mut t = game(cards).hand(A, &["Bloom", "Hatch", "Bloom"]).start();
    t.cast_and_resolve(A, "Bloom", &[]);
    assert!(!t.lives("Chick"));
    t.cast_and_resolve(A, "Hatch", &[]);
    t.cast_and_resolve(A, "Bloom", &[]);
    assert_eq!(t.all_on_field("Chick").len(), 2);
}

/// Rule 701.44a: a land goes to the hand, anything else brings a counter.
#[test]
fn explore() {
    let scout = with(
        creature("Scout", 1, 1),
        json!({"abilities": [
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"action": "explore"}]}}},
            trigger(json!({"does": {"what": "this", "word": "explores"}}), json!([{"gain_life": {"amount": 1}}])),
        ]}),
    );
    let mut t = game(vec![scout, land("Meadow"), bear()])
        .field(A, &["Scout"])
        .on_top(A, &["Meadow", "Bear", "Bear"])
        .start();
    let mut go = |yes: Option<bool>| {
        t.activate(A, "Scout", &[]);
        t.resolve();
        match yes {
            Some(true) => t.yes(),
            Some(false) => t.no(),
            None => {}
        }
        t.resolve_all();
        let bears = |cards: &[ObjectId]| cards.iter().filter(|id| t.game.name(**id) == "Bear").count();
        let p = t.game.player(A);
        (p.hand.len(), plus(&t, "Scout"), bears(&p.graveyard), t.life(A))
    };
    assert_eq!(go(None), (1, 0, 0, 21));
    assert_eq!(go(Some(false)), (1, 1, 0, 22));
    assert_eq!(go(Some(true)), (1, 2, 1, 23));
}

/// Rules 701.30: you win with the higher mana value, not with the same one.
#[test]
fn clash() {
    let duel = instant(
        "Duel",
        &[json!({"player": "opponent"})],
        json!([
            {"action": {"clash": {"target": 0}}},
            {"if": {"is": {"chose": "won the clash"}, "then": [{"gain_life": {"amount": 5}}]}}
        ]),
    );
    for (mine, theirs, won) in [("Three", "Two", true), ("Two", "Two", false), ("Two", "Three", false)] {
        let cards = vec![
            duel.clone(),
            costing("Three", "{3}"),
            costing("Two", "{2}"),
            watcher("Fan", json!({"does": {"who": "you", "word": "wins a clash"}})),
        ];
        let mut t = game(cards)
            .hand(A, &["Duel"])
            .field(A, &["Fan"])
            .on_top(A, &[mine])
            .on_top(B, &[theirs])
            .start();
        t.cast(A, "Duel", &[Target::Player(B)]);
        t.resolve();
        assert_eq!(t.player_to_act(), A);
        t.yes();
        assert_eq!(t.player_to_act(), B);
        t.no();
        t.resolve_all();
        assert_eq!(t.life(A), if won { 26 } else { 20 }, "{mine} and {theirs}");
        let name = |id: ObjectId| t.game.name(id).to_string();
        assert_ne!(name(*t.game.player(A).library.last().unwrap()), mine);
        assert_eq!(name(t.game.player(A).library[0]), mine);
        assert_eq!(name(*t.game.player(B).library.last().unwrap()), theirs);
    }
}

/// Rule 701.50a: a counter for each nonland card.
#[test]
fn connive() {
    let agent = with(
        creature("Agent", 1, 1),
        json!({"abilities": [{"activated": {
            "cost": [{"mana": "{0}"}], "do": {"effects": [{"action": {"connive": {"number": 2}}}]}
        }}]}),
    );
    let mut t = game(vec![agent, land("Meadow"), bear()])
        .field(A, &["Agent"])
        .on_top(A, &["Meadow", "Bear"])
        .start();
    t.activate(A, "Agent", &[]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), plus(&t, "Agent")), (0, 1));
}

/// Rule 701.57a: the spell is free, or the card goes to the hand.
#[test]
fn discover() {
    let cards = vec![
        does("Dive", json!([{"action": {"discover": 3}}])),
        land("Meadow"),
        costing("Whale", "{6}"),
        costing("Crab", "{3}"),
        watcher("Diver", json!({"does": {"who": "you", "word": "discovers"}})),
    ];
    for cast in [true, false] {
        let mut t = game(cards.clone())
            .hand(A, &["Dive"])
            .field(A, &["Diver"])
            .on_top(A, &["Meadow", "Whale", "Crab"])
            .start();
        t.cast(A, "Dive", &[]);
        t.resolve();
        if cast {
            choose(&mut t, "Crab")
        } else {
            t.no()
        }
        t.resolve_all();
        assert_eq!((t.lives("Crab"), t.holds(A, "Crab")), (cast, !cast));
        assert!(!t.in_exile("Whale") && !t.in_exile("Meadow"));
        assert_eq!((t.game.player(A).library.len(), t.life(A)), (12, 21));
    }
}

/// Rule 701.65a: the land dies as a creature and comes back tapped, once.
#[test]
fn earthbend() {
    let cards = vec![
        instant(
            "Quake",
            &[json!({"permanent": {"all": [{"type": "land"}, {"controller": "you"}]}})],
            json!([{"action": {"earthbend": {"what": {"target": 0}, "number": 2}}}]),
        ),
        instant("Doom", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        land("Meadow"),
    ];
    let mut t = game(cards)
        .hand(A, &["Quake"])
        .hand(B, &["Doom"])
        .field(A, &["Meadow"])
        .start();
    let old = t.on_field("Meadow");
    t.cast_and_resolve(A, "Quake", &[t.target("Meadow")]);
    assert_eq!(t.pt("Meadow"), (2, 2));
    assert!(t.now("Meadow").has(&Keyword::Haste) && t.now("Meadow").types.contains(&CardType::Land));
    t.cast(B, "Doom", &[t.target("Meadow")]);
    t.resolve_all();
    assert_ne!(t.on_field("Meadow"), old);
    assert!(t.object("Meadow").tapped && !t.now("Meadow").types.contains(&CardType::Creature));
}

/// Rules 701.65: the owner may cast it for {2}, also in later turns.
#[test]
fn airbend() {
    let cards = vec![
        instant("Gust", &[a_creature()], json!([{"action": {"airbend": {"target": 0}}}])),
        costing("Whale", "{6}"),
        mana_rock("Rock", "{C}"),
        with(mana_rock("Stone", "{C}"), json!({})),
    ];
    let mut t = game(cards)
        .hand(A, &["Gust"])
        .field(B, &["Whale", "Rock", "Stone"])
        .start();
    t.cast_and_resolve(A, "Gust", &[t.target("Whale")]);
    assert!(t.in_exile("Whale"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_by(B, "Whale", "airbend");
    t.resolve_all();
    assert!(t.lives("Whale") && t.object("Rock").tapped && t.object("Stone").tapped);
}

/// Rule 701.63a: counters or a token.
#[test]
fn endure() {
    let cards = vec![
        with(
            creature("Elder", 1, 1),
            json!({"abilities": [{"activated": {
                "cost": [{"mana": "{0}"}], "do": {"effects": [{"action": {"endure": {"number": 2, "token": "Ghost"}}}]}
            }}]}),
        ),
        with(creature("Ghost", 0, 0), json!({"token": true})),
    ];
    let mut t = game(cards).field(A, &["Elder"]).start();
    t.activate(A, "Elder", &[]);
    t.resolve();
    t.yes();
    assert_eq!((t.pt("Elder"), t.lives("Ghost")), ((3, 3), false));
    t.activate(A, "Elder", &[]);
    t.resolve();
    t.no();
    assert_eq!((t.pt("Elder"), t.pt("Ghost")), ((3, 3), (2, 2)));
}

/// Rule 701.68: a counter on a creature of the one who blights, also as a cost.
#[test]
fn blight() {
    let cards = vec![
        does(
            "Rot",
            json!([{"action": {"blight": {"number": 1, "who": "each_opponent"}}}]),
        ),
        with(
            does("Wither", json!([{"gain_life": {"amount": 3}}])),
            json!({"additional_costs": [{"add_counters": {
                "kind": "-1/-1", "count": 2, "on": {"all": [{"type": "creature"}, {"controller": "you"}]}
            }}]}),
        ),
        bear(),
        creature("Wall", 0, 5),
        creature("Hill", 0, 5),
    ];
    let mut t = game(cards)
        .hand(A, &["Rot", "Wither"])
        .field(A, &["Hill"])
        .field(B, &["Bear", "Wall"])
        .start();
    t.cast(A, "Rot", &[]);
    t.resolve();
    assert_eq!((t.player_to_act(), t.options().len()), (B, 2));
    choose(&mut t, "Wall");
    assert_eq!(t.pt("Wall"), (-1, 4));
    t.cast(A, "Wither", &[]);
    choose(&mut t, "Hill");
    assert_eq!(t.pt("Hill"), (-2, 3), "it is a cost");
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// Rules 701.48a, 400.11: a Lesson from the sideboard, or a card for a card.
#[test]
fn learn() {
    let cards = vec![
        does("Study", json!([{"action": "learn"}])),
        with(bear(), json!({"subtypes": ["Lesson"]})),
        creature("Wall", 0, 5),
    ];
    let start = || {
        let mut s = game(cards.clone()).hand(A, &["Study", "Pebble"]);
        s.seat(A).sideboard = vec!["Bear".into(), "Wall".into()];
        s.start()
    };
    let mut t = start();
    assert_eq!((t.game.view(A).sideboard.len(), t.game.view(B).sideboard.len()), (2, 0));
    t.cast(A, "Study", &[]);
    t.resolve();
    t.no();
    choose(&mut t, "Bear");
    assert!(t.holds(A, "Bear") && t.hand_size(A) == 2);
    assert_eq!(t.game.player(A).outside.len(), 1);

    let mut t = start();
    t.cast(A, "Study", &[]);
    t.resolve();
    t.yes();
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.game.player(A).outside.len()), (1, 2));
}

/// Rules 701.43a, 508.1g: exerting is a choice while it attacks, and it stays
/// tapped for one untap step.
#[test]
fn exert() {
    let runner = with(
        creature("Runner", 2, 2),
        json!({"abilities": [
            {"as_attacks": [{"may": {"do": [{"action": "exert"}]}}]},
            trigger(json!({"does": {"what": "this", "word": "is exerted"}}), json!([{"gain_life": {"amount": 1}}])),
        ]}),
    );
    let mut t = game(vec![runner]).field(A, &["Runner"]).start();
    t.go_to_attackers();
    t.attack(&["Runner"]);
    assert_eq!(t.asked(), "may");
    t.yes();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Runner").tapped);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.object("Runner").tapped);
}

/// Rule 701.59a: cards with this total mana value, or none at all.
#[test]
fn collecting_evidence() {
    let sleuth = with(
        creature("Sleuth", 1, 1),
        json!({"abilities": [{"activated": {
            "cost": [{"exile": {"from": "graveyard", "mana_value": 4}}, {"named": "collects evidence"}], "do": {"effects": []}
        }}]}),
    );
    let fan = watcher("Fan", json!({"does": {"who": "you", "word": "collects evidence"}}));
    let cards = vec![fan, sleuth, costing("Three", "{3}"), costing("Two", "{2}")];
    for (grave, can) in [
        (vec!["Three"], false),
        (vec!["Two", "Two"], true),
        (vec!["Three", "Two", "Two"], true),
    ] {
        let mut s = game(cards.clone()).field(A, &["Sleuth", "Fan"]);
        s.seat(A).graveyard = grave.iter().map(|n| n.to_string()).collect();
        let mut t = s.start();
        assert_eq!(!t.activations("Sleuth").is_empty(), can, "{grave:?}");
        if can {
            t.activate(A, "Sleuth", &[]);
            assert_eq!(t.asked(), "pay_with");
            t.whatever();
            t.resolve_all();
            assert_eq!((t.life(A), t.game.view(A).exile.len()), (21, grave.len()));
        }
    }
}

/// "You may exile any number of creature cards from your graveyard. This costs
/// {1} less for each." With a full graveyard there are too many ways to try all.
#[test]
fn many_cards_to_exile_for_a_cost() {
    let eater = with(
        costing("Eater", "{2}{B}{B}"),
        json!({
            "optional_costs": [{"name": "fuel", "cost": [{"exile": {"what": {"type": "creature"}}}], "any_number": true}],
            "abilities": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"times_paid": "fuel"}]}}}]
        }),
    );
    let names: Vec<String> = (0..25).map(|n| format!("Dead {n}")).collect();
    let mut cards: Vec<Json> = names.iter().map(|n| creature(n, 1, 1)).collect();
    cards.extend([eater, with(land("Bog"), json!({"subtypes": ["Swamp"]}))]);
    for (lands, can) in [(1, false), (2, true)] {
        let mut s = game(cards.clone()).field(A, &vec!["Bog"; lands]).hand(A, &["Eater"]);
        s.seat(A).graveyard = names.clone();
        let t = s.start();
        assert_eq!(t.castable("Eater"), can, "{lands}");
    }
}

// ---- Again ----

/// Rule 608.2c: the same instructions once more, as often as they say so.
#[test]
fn repeat_this_process() {
    let dig = does(
        "Dig",
        json!([
            {"repeat": {"do": [
                {"reveal": {"top_cards": {}}},
                {"if": {
                    "is": {"matches": ["last", {"type": "land"}]},
                    "then": [{"put_into_graveyard": "last"}, "again"]
                }}
            ]}},
            {"repeat": {"times": 3, "do": [{"gain_life": {"amount": 1}}]}}
        ]),
    );
    let mut t = game(vec![dig, land("Meadow"), bear()])
        .hand(A, &["Dig"])
        .on_top(A, &["Meadow", "Meadow", "Bear", "Meadow"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert_eq!((t.game.player(A).graveyard.len(), t.life(A)), (3, 23));
}

// ---- Delayed triggers ----

/// Rule 603.7: this one happens each time until the turn ends.
#[test]
fn whenever_this_turn() {
    let cards = vec![
        does(
            "Feast",
            json!([{"later": {
                "when": {"casts_spell": {"who": "you"}}, "every": true, "until": "end_of_turn",
                "do": [{"gain_life": {"amount": 2}}]
            }}]),
        ),
        does("Blink", json!([])),
    ];
    let mut t = game(cards).hand(A, &["Feast", "Blink", "Blink", "Blink"]).start();
    t.cast_and_resolve(A, "Feast", &[]);
    t.cast(A, "Blink", &[]);
    t.resolve_all();
    t.cast(A, "Blink", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 24);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(A, "Blink", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 24);
}

/// Rules 603.7b, 603.10a: once, and only for that creature.
#[test]
fn when_that_creature_dies_this_turn() {
    let mark = instant(
        "Mark",
        &[a_creature()],
        json!([{"later": {
            "when": {"moves": {"what": {"is": {"target": 0}}, "from": "battlefield", "to": "graveyard"}},
            "until": "end_of_turn",
            "do": [{"gain_life": {"amount": {"power_of": "that"}}}]
        }}]),
    );
    let doom = instant("Doom", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let cards = vec![mark, doom, bear(), creature("Giant", 5, 5)];
    let start = || {
        game(cards.clone())
            .hand(A, &["Mark", "Doom", "Doom"])
            .field(B, &["Bear", "Giant"])
            .start()
    };
    let mut t = start();
    t.cast_and_resolve(A, "Mark", &[t.target("Giant")]);
    t.cast(A, "Doom", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast(A, "Doom", &[t.target("Giant")]);
    t.resolve_all();
    assert_eq!(t.life(A), 25);

    let mut t = start();
    t.cast_and_resolve(A, "Mark", &[t.target("Giant")]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(A, "Doom", &[t.target("Giant")]);
    t.resolve_all();
    assert_eq!(t.life(A), 20, "the turn is over");
}

/// Rule 603.3d: a delayed trigger chooses its own targets.
#[test]
fn a_delayed_trigger_with_a_target() {
    let plan = does(
        "Plan",
        json!([{"later": {
            "when": {"casts_spell": {"who": "you", "what": {"type": "creature"}}}, "until": "end_of_turn",
            "targets": [{"what": a_creature()}],
            "do": [{"destroy": {"target": 0}}]
        }}]),
    );
    let mut t = game(vec![plan, bear(), creature("Wall", 0, 5)])
        .hand(A, &["Plan", "Bear"])
        .field(B, &["Wall"])
        .start();
    t.cast_and_resolve(A, "Plan", &[]);
    t.cast(A, "Bear", &[t.target("Wall")]);
    t.resolve_all();
    assert!(t.lives("Bear") && !t.lives("Wall"));
}
