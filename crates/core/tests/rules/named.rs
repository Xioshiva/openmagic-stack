//! Keywords that are written down as data, in `keywords.json` (rule 702).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Something with one keyword, such as `"exalted"` or `{"bushido": 1}`.
fn has(c: Json, keyword: Json) -> Json {
    with(c, json!({ "keywords": [keyword] }))
}
fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
/// A free instant that gives its controller 1 life.
fn song(name: &str) -> Json {
    instant(name, &[], json!([gain(1)]))
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
/// Taps for six mana.
fn vault() -> Json {
    mana_rock("Vault", "{C}{C}{C}{C}{C}{C}")
}
fn subtype(c: Json, s: &str) -> Json {
    with(c, json!({ "subtypes": [s] }))
}

/// Passes in the main phase until this player's next main phase.
fn next_main(t: &mut Table, p: PlayerId) {
    let turn = t.game.turn();
    t.until(|t| t.game.turn() > turn && t.game.active_player() == p && t.game.step() == Step::PrecombatMain);
}

fn asks(t: &Table, kind: &str) {
    assert_eq!(t.asked(), kind, "asked: {:?}", t.game.decision());
}

fn counters(t: &Table, name: &str, kind: &str) -> u32 {
    let of = &t.object(name).counters;
    of.iter().filter(|(k, _)| k.to_string() == kind).map(|(_, n)| *n).sum()
}

// ---- When a spell is cast ----

/// Rule 702.40a: one copy for each spell cast before it this turn, by anybody,
/// also if those were countered.
#[test]
fn storm() {
    let grapes = has(song("Grapes"), json!("storm"));
    let mut t = game(vec![song("Song"), grapes])
        .hand(A, &["Song", "Grapes"])
        .hand(B, &["Song"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_and_resolve(B, "Song", &[]);
    t.cast(A, "Grapes", &[]);
    assert_eq!(t.game.stack().len(), 2, "the spell and its trigger");
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 1 + 3);
}

/// Rule 702.40b: each instance of storm triggers.
#[test]
fn storm_twice() {
    let grapes = with(song("Grapes"), json!({"keywords": ["storm", "storm"]}));
    let mut t = game(vec![song("Song"), grapes]).hand(A, &["Song", "Grapes"]).start();
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_and_resolve(A, "Grapes", &[]);
    assert_eq!(t.life(A), 20 + 1 + 3);
}

/// Rule 702.69a: permanents of both players and tokens count.
#[test]
fn gravestorm() {
    let ode = has(song("Ode"), json!("gravestorm"));
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ox", 2, 2), kill(), ode])
        .field(A, &["Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Kill", "Kill", "Ode"])
        .start();
    for name in ["Bear", "Ox"] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Kill", &[it]);
    }
    t.cast_and_resolve(A, "Ode", &[]);
    assert_eq!(t.life(A), 20 + 3);
}

fn cascading() -> Table {
    let costs = |c: Json, cost: &str| with(c, json!({ "cost": cost }));
    let elf = has(costs(creature("Elf", 3, 3), "{4}"), json!("cascade"));
    game(vec![
        vault(),
        elf,
        costs(creature("Giant", 5, 5), "{4}"),
        costs(creature("Bear", 2, 2), "{3}"),
        song("Song"),
    ])
    .field(A, &["Vault"])
    .hand(A, &["Elf"])
    .on_top(A, &["Pebble", "Giant", "Bear", "Song"])
    .start()
}

/// Rule 702.85a: lands and cards that cost as much or more are passed over. The
/// found card may be cast for free, before the spell with cascade resolves.
#[test]
fn cascade() {
    let mut t = cascading();
    t.cast(A, "Elf", &[]);
    t.resolve();
    asks(&t, "may_cast");
    let bear = match t.options()[0] {
        Choice::Cast(id) => id,
        ref c => panic!("{c:?}"),
    };
    assert_eq!(t.game.name(bear), "Bear");
    t.submit(Choice::Cast(bear));
    assert_eq!(t.game.stack().len(), 2);
    assert!(t.game.exile().is_empty());
    let library = &t.game.player(A).library;
    assert_eq!(library.len(), 13);
    let last: Vec<String> = library[..2].iter().map(|i| t.game.name(*i)).collect();
    assert!(
        last.contains(&"Giant".into()) && last.contains(&"Pebble".into()),
        "{last:?}"
    );
    t.resolve_all();
    assert!(t.lives("Bear") && t.lives("Elf"));
}

/// Rule 702.85a: a card that is not cast goes to the bottom with the others.
#[test]
fn cascade_without_casting() {
    let mut t = cascading();
    t.cast(A, "Elf", &[]);
    t.resolve();
    t.no();
    t.resolve_all();
    assert!(t.game.exile().is_empty() && !t.lives("Bear") && t.lives("Elf"));
    assert_eq!(t.game.player(A).library.len(), 14);
}

/// Rule 702.144a.
#[test]
fn demonstrate() {
    let lesson = has(song("Lesson"), json!("demonstrate"));
    let mut t = game(vec![lesson]).players(3).hand(A, &["Lesson"]).start();
    t.cast(A, "Lesson", &[]);
    t.resolve();
    t.yes();
    asks(&t, "choose");
    t.submit(Choice::Player(C));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (22, 20, 21));
}

/// Rules 702.56a, 702.78a, 702.153a: paid for as the spell is cast, copied by a
/// trigger.
#[test]
fn replicate_conspire_and_casualty() {
    let blue = |c: Json| with(c, json!({"colors": ["U"]}));
    let mut t = game(vec![
        has(song("Echoes"), json!({"replicate": "{1}"})),
        blue(has(song("Plot"), json!("conspire"))),
        has(song("Toll"), json!({"casualty": 2})),
        blue(creature("Merrow", 1, 1)),
        creature("Bear", 2, 2),
        mana_rock("Rock", "{C}{C}"),
    ])
    .field(A, &["Merrow", "Merrow", "Bear", "Rock"])
    .hand(A, &["Echoes", "Plot", "Toll"])
    .start();
    t.cast(A, "Echoes", &[]);
    asks(&t, "pay_extra");
    t.yes();
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 3, "replicated twice");
    t.cast(A, "Plot", &[]);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 23 + 2);
    assert!(
        t.game
            .battlefield()
            .iter()
            .filter(|i| t.game.object(**i).unwrap().tapped)
            .count()
            >= 3
    );
    t.cast(A, "Toll", &[]);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 25 + 2);
    assert!(!t.lives("Bear") && t.all_on_field("Merrow").len() == 2);
}

// ---- Costs ----

/// Rules 702.41a, 702.125a.
#[test]
fn affinity_and_undaunted() {
    let costs = |name, kw| with(has(song(name), kw), json!({"cost": "{3}"}));
    let relic = card("Relic", json!({"types": ["artifact"]}));
    let t = |relics: &[&str], players| {
        game(vec![
            costs("Forge", json!({"affinity": {"type": "artifact"}})),
            costs("Stand", json!("undaunted")),
            relic.clone(),
        ])
        .players(players)
        .field(A, relics)
        .hand(A, &["Forge", "Stand"])
        .start()
    };
    assert!(!t(&["Relic", "Relic"], 2).castable("Forge"));
    assert!(t(&["Relic", "Relic", "Relic"], 2).castable("Forge"));
    assert!(!t(&[], 3).castable("Stand"));
    assert!(t(&[], 4).castable("Stand"));
}

/// Rules 702.175a, 702.157a: one token for offspring, one per payment for squad.
#[test]
fn offspring_and_squad() {
    let mut t = game(vec![
        has(creature("Mouse", 3, 3), json!({"offspring": "{1}"})),
        has(creature("Guard", 2, 2), json!({"squad": "{1}"})),
        vault(),
    ])
    .field(A, &["Vault"])
    .hand(A, &["Mouse", "Guard"])
    .start();
    t.cast(A, "Mouse", &[]);
    t.yes();
    t.whatever();
    t.resolve_all();
    let mice: Vec<_> = t
        .all_on_field("Mouse")
        .iter()
        .map(|i| t.game.characteristics(*i).unwrap().power)
        .collect();
    assert_eq!(mice, [Some(3), Some(1)]);
    t.cast(A, "Guard", &[]);
    t.yes();
    t.yes();
    t.no();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.all_on_field("Guard").len(), 3);
}

// ---- Other ways to cast ----

/// Rules 702.81a, 702.133a: the cost of the card itself and a discarded card.
#[test]
fn retrace_and_jump_start() {
    let costs = |name, kw| with(has(song(name), kw), json!({"cost": "{1}"}));
    let mut t = game(vec![
        costs("Loam", json!("retrace")),
        costs("Leap", json!("jump_start")),
        song("Song"),
        vault(),
    ])
    .field(A, &["Vault"])
    .hand(A, &["Loam", "Leap", "Pebble", "Pebble", "Song"])
    .start();
    t.cast_and_resolve(A, "Loam", &[]);
    t.cast_and_resolve(A, "Leap", &[]);
    t.cast_by(A, "Loam", "retrace");
    asks(&t, "discard");
    assert_eq!(
        t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count(),
        2,
        "only lands"
    );
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Loam") && t.in_graveyard(A, "Pebble"));
    t.cast_by(A, "Leap", "jump-start");
    assert_eq!(
        t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count(),
        2,
        "any card"
    );
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile("Leap"));
    assert_eq!(t.life(A), 24);
}

/// Rule 702.185: exiled at the next end step, and cast again on a later turn.
#[test]
fn warp() {
    let ship = with(
        has(creature("Pilot", 3, 3), json!({"warp": "{0}"})),
        json!({"cost": "{2}"}),
    );
    let mut t = game(vec![ship, vault()])
        .field(A, &["Vault"])
        .hand(A, &["Pilot"])
        .start();
    t.cast_by(A, "Pilot", "warp");
    t.resolve_all();
    assert!(t.lives("Pilot"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.in_exile("Pilot"));
    assert!(!t.castable("Pilot"));
    next_main(&mut t, A);
    assert_eq!(
        t.ways("Pilot"),
        [("Pilot".to_string(), String::new())],
        "for its mana cost"
    );
    t.cast_by(A, "Pilot", "");
    t.resolve_all();
    t.to(Step::End);
    t.resolve_all();
    assert!(t.lives("Pilot"), "this time it stays");
}

/// Rules 702.74a, 702.109a, 702.152a.
#[test]
fn evoke_dash_and_blitz() {
    let costs = |name, kw| with(has(creature(name, 2, 2), kw), json!({"cost": "{9}"}));
    let mut t = game(vec![
        costs("Flicker", json!({"evoke": "{0}"})),
        costs("Raider", json!({"dash": "{0}"})),
        costs("Racer", json!({"blitz": "{0}"})),
    ])
    .hand(A, &["Flicker", "Raider", "Racer"])
    .start();
    t.cast_by(A, "Flicker", "evoke");
    t.resolve();
    assert!(t.lives("Flicker"));
    t.resolve_all();
    assert!(t.in_graveyard(A, "Flicker"));
    t.cast_by(A, "Raider", "dash");
    t.resolve_all();
    t.cast_by(A, "Racer", "blitz");
    t.resolve_all();
    let hand = t.hand_size(A);
    t.attack(&["Raider", "Racer"]);
    t.to(Step::End);
    t.resolve_all();
    assert!(t.holds(A, "Raider") && t.in_graveyard(A, "Racer"));
    assert_eq!(t.hand_size(A), hand + 2, "the dashed card and a drawn one");
}

/// Rule 702.176: no creature until the last counter is gone.
#[test]
fn impending() {
    let c = with(
        has(
            creature("Dread", 5, 5),
            json!({"impending": {"number": 2, "cost": "{0}"}}),
        ),
        json!({"types": ["enchantment", "creature"], "cost": "{9}"}),
    );
    let mut t = game(vec![c]).hand(A, &["Dread"]).start();
    t.cast_by(A, "Dread", "impending");
    t.resolve_all();
    assert_eq!(counters(&t, "Dread", "time"), 2);
    assert!(!t.now("Dread").is_creature());
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.now("Dread").is_creature());
    next_main(&mut t, A);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.pt("Dread"), (5, 5));
}

/// Rules 702.75, 702.117a, 702.173a: only if something happened this turn.
#[test]
fn ways_after_something_happened() {
    let costs = |name, kw| with(has(song(name), kw), json!({"cost": "{9}"}));
    let ping = instant(
        "Ping",
        &[json!({"player": "any"})],
        json!([{"damage": {"to": {"target": 0}, "amount": 1}}]),
    );
    let mut t = game(vec![
        costs("Show", json!({"spectacle": "{0}"})),
        costs("Wave", json!({"surge": "{0}"})),
        costs("Dive", json!({"freerunning": "{0}"})),
        subtype(costs("Raid", json!({"prowl": "{0}"})), "Rogue"),
        costs("Riot", json!({"mayhem": "{0}"})),
        subtype(creature("Thief", 1, 1), "Rogue"),
        subtype(creature("Blade", 1, 1), "Assassin"),
        ping,
        instant("Drop", &[], json!([{"discard": {"count": 9}}])),
    ])
    .field(A, &["Thief", "Blade"])
    .hand(A, &["Show", "Wave", "Dive", "Raid", "Ping"])
    .start();
    assert!(!t.castable("Show") && !t.castable("Wave"));
    t.cast_and_resolve(A, "Ping", &[Target::Player(B)]);
    assert!(t.castable("Show") && t.castable("Wave"));
    assert!(!t.castable("Dive") && !t.castable("Raid"));
    t.attack(&["Thief"]);
    t.to(Step::PostcombatMain);
    assert!(!t.castable("Dive"), "it was no Assassin");
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Raid"), "that was another turn");
    t.attack(&["Blade"]);
    t.to(Step::PostcombatMain);
    assert!(t.castable("Dive"));
}

/// Rule 702.187: from the graveyard in the turn in which it was discarded.
#[test]
fn mayhem() {
    let c = with(has(song("Prank"), json!({"mayhem": "{0}"})), json!({"cost": "{9}"}));
    let mut t = game(vec![c, instant("Drop", &[], json!([{"discard": {"count": 9}}]))])
        .hand(A, &["Drop", "Prank"])
        .start();
    t.cast_and_resolve(A, "Drop", &[]);
    assert_eq!(t.ways("Prank"), [("Prank".to_string(), "mayhem".to_string())]);
    next_main(&mut t, A);
    assert!(!t.castable("Prank"));
}

// ---- Entering while attacking ----

fn ninja_table(keyword: Json) -> Table {
    let ninja = with(has(creature("Ninja", 3, 3), keyword), json!({"cost": "{9}"}));
    game(vec![ninja, creature("Rat", 1, 1), creature("Bear", 2, 2)])
        .field(A, &["Rat", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Ninja"])
        .start()
}

/// Rule 702.49: only an unblocked attacker can go back, and the Ninja attacks
/// the same player without having been declared.
#[test]
fn ninjutsu() {
    let mut t = ninja_table(json!({"ninjutsu": "{0}"}));
    t.go_to_attackers();
    for n in t.all_on_field("Bear") {
        if t.game.controller(n) == Some(A) {
            t.submit(Choice::Attack {
                attacker: n,
                defender: Target::Player(B),
            });
        }
    }
    let rat = t.on_field("Rat");
    t.submit(Choice::Attack {
        attacker: rat,
        defender: Target::Player(B),
    });
    t.go_to_blockers();
    let mine = |t: &Table, p| {
        *t.all_on_field("Bear")
            .iter()
            .find(|i| t.game.controller(**i) == Some(p))
            .unwrap()
    };
    let (blocker, attacker) = (mine(&t, B), mine(&t, A));
    t.submit(Choice::Block { blocker, attacker });
    if t.asked() == "declare_blockers" {
        t.submit(Choice::Done);
    }
    t.give_priority(A);
    let use_it = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .unwrap()
        .clone();
    t.submit(use_it);
    t.whatever();
    assert!(t.holds(A, "Rat"), "the only unblocked one");
    t.resolve_all();
    assert!(t.object("Ninja").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Rule 702.49: nothing to return before blockers are declared.
#[test]
fn ninjutsu_needs_an_unblocked_attacker() {
    let mut t = ninja_table(json!({"ninjutsu": "{0}"}));
    t.attack(&["Rat"]);
    t.give_priority(A);
    assert!(!t.options().iter().any(|c| matches!(c, Choice::Activate { .. })));
}

/// Rule 702.190: a spell that is cast in the declare blockers step.
#[test]
fn sneak() {
    let mut t = ninja_table(json!({"sneak": "{0}"}));
    t.attack(&["Rat"]);
    assert!(!t.castable("Ninja"));
    t.block(&[]);
    t.give_priority(A);
    t.cast_by(A, "Ninja", "sneak");
    t.whatever();
    assert!(t.holds(A, "Rat"));
    t.resolve_all();
    assert!(t.object("Ninja").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Rule 702.116: a copy for each other opponent, exiled at end of combat.
#[test]
fn myriad() {
    let mut t = game(vec![has(creature("Banner", 2, 2), json!("myriad"))])
        .players(4)
        .field(A, &["Banner"])
        .start();
    t.attack(&["Banner"]);
    t.resolve();
    asks(&t, "may");
    t.yes();
    t.yes();
    assert_eq!(t.all_on_field("Banner").len(), 3);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C), t.life(D)), (18, 18, 18));
    assert_eq!(t.all_on_field("Banner").len(), 1);
}

// ---- As it enters ----

/// Rule 702.98.
#[test]
fn unleash() {
    let ogre = has(creature("Ogre", 2, 2), json!("unleash"));
    for yes in [true, false] {
        let mut t = game(vec![ogre.clone(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .hand(B, &["Ogre"])
            .start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Ogre", &[]);
        t.resolve();
        t.submit(if yes { Choice::Yes } else { Choice::No });
        assert_eq!(t.pt("Ogre"), if yes { (3, 3) } else { (2, 2) });
        t.go_to_turn(3, Step::PrecombatMain);
        t.attack(&["Bear"]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        assert_eq!(t.asked() == "declare_blockers", !yes);
    }
}

/// Rule 702.136.
#[test]
fn riot() {
    let ogre = has(creature("Ogre", 2, 2), json!("riot"));
    let mut t = game(vec![ogre]).hand(A, &["Ogre"]).start();
    t.cast(A, "Ogre", &[]);
    t.resolve();
    t.no();
    assert!(t.now("Ogre").has(&Keyword::Haste) && t.pt("Ogre") == (2, 2));
}

/// Rule 614.12: a keyword that it only has on the battlefield counts as it enters.
#[test]
fn riot_from_something_else() {
    let lord = card(
        "Lord",
        json!({"types": ["enchantment"], "abilities": [{"static": {
            "affects": {"type": "creature"}, "gives": [{"add_keyword": "riot"}, {"add_keyword": {"bloodthirst": 2}}]
        }}]}),
    );
    let ping = instant("Ping", &[json!({"player": "any"})], json!([{"damage": {"to": {"target": 0}, "amount": 1}}]));
    let mut t = game(vec![lord, creature("Bear", 2, 2), ping])
        .field(A, &["Lord"])
        .hand(A, &["Bear", "Ping"])
        .start();
    t.cast_and_resolve(A, "Ping", &[Target::Player(B)]);
    t.cast(A, "Bear", &[]);
    t.resolve();
    asks(&t, "may");
    t.yes();
    assert_eq!(t.pt("Bear"), (5, 5));
}

/// Rule 702.82: any number of other permanents, all at once, as it enters.
#[test]
fn devour() {
    let dragon = has(
        creature("Dragon", 1, 1),
        json!({"devour": {"number": 2, "filter": {"type": "creature"}}}),
    );
    let mut t = game(vec![dragon, creature("Goat", 0, 1)])
        .field(A, &["Goat", "Goat", "Goat"])
        .hand(A, &["Dragon"])
        .start();
    t.cast(A, "Dragon", &[]);
    t.resolve();
    asks(&t, "sacrifice");
    for _ in 0..2 {
        let goat = t.all_on_field("Goat")[0];
        let goat = t
            .options()
            .iter()
            .find(|c| **c != Choice::Done)
            .cloned()
            .unwrap_or(Choice::Object(goat));
        t.submit(goat);
    }
    t.submit(Choice::Done);
    assert_eq!(t.pt("Dragon"), (5, 5));
    assert_eq!(t.all_on_field("Goat").len(), 1);
}

/// Rule 702.104: the opponent decides, and others can see it.
#[test]
fn tribute() {
    let fell = json!({"triggered": {"when": {"enters": "this"},
        "if": {"not": {"matches": ["this", {"marked": "tribute"}]}}, "do": {"effects": [gain(3)]}}});
    let c = with(
        has(creature("Snake", 1, 1), json!({"tribute": 2})),
        json!({ "abilities": [fell] }),
    );
    for paid in [true, false] {
        let mut t = game(vec![c.clone()]).hand(A, &["Snake"]).start();
        t.cast(A, "Snake", &[]);
        t.resolve();
        asks(&t, "may");
        assert_eq!(t.player_to_act(), B);
        t.submit(if paid { Choice::Yes } else { Choice::No });
        t.resolve_all();
        assert_eq!(t.pt("Snake").0, if paid { 3 } else { 1 });
        assert_eq!(t.life(A), if paid { 20 } else { 23 });
    }
}

/// Rule 702.38: cards that share a creature type with it are shown.
#[test]
fn amplify() {
    let elder = subtype(has(creature("Elder", 1, 1), json!({"amplify": 2})), "Goblin");
    let mut t = game(vec![
        elder,
        subtype(creature("Runt", 1, 1), "Goblin"),
        subtype(creature("Hound", 1, 1), "Dog"),
    ])
    .hand(A, &["Elder", "Runt", "Runt", "Hound"])
    .start();
    t.cast(A, "Elder", &[]);
    t.resolve();
    t.yes();
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    assert_eq!(most.max(), Some(2), "asked: {:?}", t.game.decision());
    t.submit(Choice::Number(2));
    t.whatever();
    assert_eq!(t.pt("Elder"), (5, 5));
}

/// Rule 702.72: the exiled card comes back when the champion leaves.
#[test]
fn champion() {
    let c = has(creature("Hero", 5, 5), json!({"champion": {"subtype": "Elf"}}));
    let elf = subtype(creature("Elf", 1, 1), "Elf");
    let mut t = game(vec![c, elf, kill()])
        .field(A, &["Elf"])
        .hand(A, &["Hero", "Hero", "Kill"])
        .start();
    t.cast(A, "Hero", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    t.whatever();
    assert!(t.in_exile("Elf") && t.lives("Hero"));
    let hero = t.target("Hero");
    t.cast_and_resolve(A, "Kill", &[hero]);
    assert!(t.lives("Elf") && !t.lives("Hero"));
    let elf = t.on_field("Elf");
    assert_eq!(t.game.controller(elf), Some(A));
}

/// Rule 702.110: without the creature itself it can still sacrifice something.
#[test]
fn exploit() {
    let vet = with(
        has(creature("Vet", 1, 1), json!("exploit")),
        json!({"abilities": [trigger(json!({"does": {"what": "this", "word": "exploits"}}), json!([gain(2)]))]}),
    );
    let mut t = game(vec![vet, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Vet"])
        .start();
    t.cast(A, "Vet", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    let bear = t.on_field("Bear");
    t.submit(Choice::Object(bear));
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    assert!(t.in_graveyard(A, "Bear"));
}

// ---- Counters ----

/// Rules 702.43, 702.58.
#[test]
fn modular_and_graft() {
    let artifact = |c: Json| with(c, json!({"types": ["artifact", "creature"]}));
    let mut t = game(vec![
        artifact(has(creature("Worker", 0, 0), json!({"modular": 2}))),
        artifact(creature("Golem", 1, 1)),
        has(creature("Sapling", 0, 0), json!({"graft": 2})),
        kill(),
    ])
    .hand(A, &["Worker", "Golem", "Sapling", "Kill"])
    .start();
    t.cast_and_resolve(A, "Sapling", &[]);
    t.cast(A, "Golem", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    assert_eq!((t.pt("Sapling"), t.pt("Golem")), ((1, 1), (2, 2)));
    t.cast(A, "Worker", &[]);
    t.resolve();
    t.resolve();
    t.no();
    let worker = t.target("Worker");
    t.cast(A, "Kill", &[worker]);
    t.resolve();
    asks(&t, "choose_target");
    let golem = t.target("Golem");
    t.submit(Choice::Target(golem));
    t.resolve();
    t.yes();
    assert_eq!(t.pt("Golem"), (4, 4));
}

/// Rules 702.79a, 702.93a.
#[test]
fn persist_and_undying() {
    let mut t = game(vec![
        has(creature("Witch", 3, 3), json!("persist")),
        has(creature("Wolf", 3, 3), json!("undying")),
        kill(),
    ])
    .field(A, &["Witch", "Wolf"])
    .hand(A, &["Kill", "Kill", "Kill", "Kill"])
    .start();
    for (name, after) in [("Witch", (2, 2)), ("Wolf", (4, 4))] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Kill", &[it]);
        assert_eq!(t.pt(name), after);
        let it = t.target(name);
        t.cast_and_resolve(A, "Kill", &[it]);
        assert!(!t.lives(name));
    }
}

/// Rules 702.63a, 702.32a: vanishing goes with the last counter, fading one
/// upkeep later.
#[test]
fn vanishing_and_fading() {
    let mut t = game(vec![
        has(creature("Wisp", 1, 1), json!({"vanishing": 2})),
        has(creature("Shade", 1, 1), json!({"fading": 2})),
    ])
    .hand(A, &["Wisp", "Shade"])
    .start();
    t.cast_and_resolve(A, "Wisp", &[]);
    t.cast_and_resolve(A, "Shade", &[]);
    let mut lived = vec![];
    for _ in 0..3 {
        next_main(&mut t, A);
        lived.push((t.lives("Wisp"), t.lives("Shade")));
    }
    assert_eq!(lived, [(true, true), (false, true), (false, false)]);
}

/// Rules 702.100, 702.191: compared again as the ability resolves.
#[test]
fn evolve_and_increment() {
    let mut t = game(vec![
        has(creature("Shark", 1, 1), json!("evolve")),
        has(creature("Scholar", 2, 2), json!("increment")),
        creature("Bear", 1, 2),
        creature("Mite", 1, 1),
        with(song("Tale"), json!({"cost": "{3}"})),
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Shark", "Scholar", "Rock"])
    .hand(A, &["Mite", "Bear", "Tale"])
    .start();
    t.cast_and_resolve(A, "Mite", &[]);
    assert_eq!(t.pt("Shark"), (1, 1));
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!((t.pt("Shark"), t.pt("Scholar")), ((2, 2), (2, 2)));
    t.cast_and_resolve(A, "Tale", &[]);
    assert_eq!(t.pt("Scholar"), (3, 3));
}

/// Rules 702.87, 702.184.
#[test]
fn level_up_and_station() {
    let ship = card("Ship", json!({"types": ["artifact"], "keywords": ["station"]}));
    let mut t = game(vec![ship, has(creature("Knight", 2, 2), json!({"level_up": "{0}"}))])
        .field(A, &["Ship", "Knight"])
        .start();
    t.activate(A, "Knight", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Knight", "level"), 1);
    t.activate(A, "Ship", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.object("Knight").tapped);
    assert_eq!(counters(&t, "Ship", "charge"), 2);
    assert!(t.activations("Ship").is_empty());
}

// ---- Attacking and blocking ----

/// Rules 702.83, 702.45, 702.25, 702.23, 702.91.
#[test]
fn bonuses_in_combat() {
    let mut t = game(vec![
        has(creature("Squire", 1, 1), json!("exalted")),
        has(creature("Samurai", 2, 2), json!({"bushido": 1})),
        has(creature("Rider", 5, 5), json!("flanking")),
        has(creature("Beast", 5, 5), json!({"rampage": 2})),
        creature("Ox", 3, 3),
        creature("Cow", 3, 3),
        has(creature("Lancer", 3, 3), json!("flanking")),
    ])
    .field(A, &["Squire", "Samurai", "Rider", "Beast"])
    .field(B, &["Ox", "Cow", "Lancer"])
    .start();
    t.attack(&["Samurai"]);
    t.resolve_all();
    assert_eq!(t.pt("Samurai"), (3, 3), "exalted");
    t.block(&[("Ox", "Samurai")]);
    t.resolve_all();
    assert_eq!(t.pt("Samurai"), (4, 4), "bushido");
    t.go_to_turn(3, Step::PrecombatMain);
    let mut t = game(vec![
        has(creature("Rider", 5, 5), json!("flanking")),
        has(creature("Beast", 5, 5), json!({"rampage": 2})),
        creature("Ox", 3, 3),
        creature("Cow", 3, 3),
        has(creature("Lancer", 3, 3), json!("flanking")),
    ])
    .field(A, &["Rider", "Beast"])
    .field(B, &["Ox", "Cow", "Lancer"])
    .start();
    t.attack(&["Rider", "Beast"]);
    t.block(&[("Ox", "Beast"), ("Cow", "Beast"), ("Lancer", "Rider")]);
    t.resolve_all();
    assert_eq!(t.pt("Beast"), (7, 7), "for one blocker after the first");
    assert_eq!(t.pt("Lancer"), (3, 3), "it has flanking itself");
}

/// Rule 702.25a: each blocker without flanking.
#[test]
fn flanking() {
    let mut t = game(vec![
        has(creature("Rider", 5, 5), json!("flanking")),
        creature("Ox", 3, 3),
        creature("Imp", 1, 1),
    ])
    .field(A, &["Rider"])
    .field(B, &["Ox", "Imp"])
    .start();
    t.attack(&["Rider"]);
    t.block(&[("Ox", "Rider"), ("Imp", "Rider")]);
    t.resolve_all();
    assert_eq!(t.pt("Ox"), (2, 2));
    assert!(!t.lives("Imp"));
}

/// Rules 702.105, 702.121, 702.130.
#[test]
fn dethrone_melee_and_afflict() {
    let cards = vec![
        has(creature("Rebel", 1, 1), json!("dethrone")),
        has(creature("Rider", 2, 2), json!("melee")),
        has(creature("Fiend", 1, 9), json!({"afflict": 3})),
        creature("Ox", 0, 9),
    ];
    let mut t = game(cards)
        .players(3)
        .life(C, 30)
        .field(A, &["Rebel", "Rider", "Fiend"])
        .field(B, &["Ox"])
        .start();
    t.go_to_attackers();
    for (name, whom) in [("Rebel", B), ("Rider", C), ("Fiend", B)] {
        let attacker = t.on_field(name);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(whom),
        });
    }
    t.resolve_all();
    assert_eq!(t.pt("Rebel"), (1, 1), "somebody has more life");
    assert_eq!(t.pt("Rider"), (4, 4), "two opponents were attacked");
    t.block(&[("Ox", "Fiend")]);
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// Rule 702.105a.
#[test]
fn dethrone() {
    let mut t = game(vec![has(creature("Rebel", 1, 1), json!("dethrone"))])
        .field(A, &["Rebel"])
        .start();
    t.attack(&["Rebel"]);
    t.resolve_all();
    assert_eq!(t.pt("Rebel"), (2, 2), "tied for the most life");
}

/// Who can block whom (rules 702.13b, 702.28b, 702.31b, 702.36b, 702.118b).
#[test]
fn who_can_block() {
    let can = |attacker: Json, blocker: Json| {
        let mut t = game(vec![
            with(attacker, json!({"name": "It"})),
            with(blocker, json!({"name": "Wall"})),
        ])
        .field(A, &["It"])
        .field(B, &["Wall"])
        .start();
        t.attack(&["It"]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        t.asked() == "declare_blockers"
    };
    let c = |p, t| creature("C", p, t);
    let colored = |c: Json, color: &str| with(c, json!({ "colors": [color] }));
    let artifact = with(c(2, 2), json!({"types": ["artifact", "creature"]}));
    let fear = has(c(2, 2), json!("fear"));
    assert!(can(fear.clone(), colored(c(1, 1), "B")) && can(fear.clone(), artifact.clone()));
    assert!(!can(fear, colored(c(1, 1), "R")));
    let intimidate = colored(has(c(2, 2), json!("intimidate")), "R");
    assert!(can(intimidate.clone(), colored(c(1, 1), "R")) && can(intimidate.clone(), artifact));
    assert!(!can(intimidate, colored(c(1, 1), "B")));
    assert!(!can(has(c(2, 2), json!("intimidate")), c(1, 1)), "both have no color");
    let skulk = has(c(2, 2), json!("skulk"));
    assert!(can(skulk.clone(), c(2, 2)) && !can(skulk, c(3, 1)));
    let shadow = has(c(2, 2), json!("shadow"));
    assert!(can(shadow.clone(), shadow.clone()));
    assert!(!can(shadow.clone(), c(1, 1)) && !can(c(1, 1), shadow));
    let rider = has(c(2, 2), json!("horsemanship"));
    assert!(can(c(1, 1), rider.clone()) && !can(rider, c(1, 1)));
}

/// Rule 702.14c: the lands of the player that is attacked count.
#[test]
fn landwalk() {
    let forest = |name| json!({"name": name, "types": ["land"], "subtypes": ["Forest"]});
    let elf = has(creature("Elf", 1, 1), json!({"landwalk": {"subtype": "Forest"}}));
    for (lands, blockable) in [(vec!["Wall"], true), (vec!["Wall", "Wood"], false)] {
        let mut t = game(vec![elf.clone(), forest("Wood"), creature("Wall", 0, 4)])
            .field(A, &["Elf", "Wood"])
            .field(B, &lands)
            .start();
        t.attack(&["Elf"]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        assert_eq!(t.asked() == "declare_blockers", blockable);
    }
}

// ---- Damage ----

/// Rules 702.112, 702.115, 702.70.
#[test]
fn renown_ingest_and_poisonous() {
    let c = with(
        creature("Hound", 1, 1),
        json!({"keywords": [{"renown": 2}, "ingest", {"poisonous": 1}]}),
    );
    let mut t = game(vec![c]).field(A, &["Hound"]).start();
    t.attack(&["Hound"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.pt("Hound"), (3, 3));
    assert_eq!((t.game.player(B).poison(), t.game.exile().len()), (1, 1));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Hound"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.pt("Hound"), (3, 3), "only once");
}

// ---- The rest ----

/// Rule 702.30: only in the first upkeep after it came.
#[test]
fn echo() {
    let c = has(creature("Digger", 2, 2), json!({"echo": "{1}"}));
    let mut t = game(vec![c.clone(), vault()])
        .field(A, &["Vault"])
        .hand(A, &["Digger"])
        .start();
    t.cast_and_resolve(A, "Digger", &[]);
    t.until(|t| t.asked() == "may_pay");
    assert_eq!((t.game.turn(), t.game.step()), (3, Step::Upkeep));
    t.yes();
    t.whatever();
    assert!(t.lives("Digger"));
    t.until(|t| t.asked() == "may_pay" || t.game.turn() == 6);
    assert_eq!(t.game.turn(), 6, "not again");
    let mut t = game(vec![c]).hand(A, &["Digger"]).start();
    t.cast_and_resolve(A, "Digger", &[]);
    next_main(&mut t, A);
    assert!(!t.lives("Digger"));
}

/// Rule 702.24: the cost once for each age counter.
#[test]
fn cumulative_upkeep() {
    let c = has(creature("Frost", 2, 2), json!({"cumulative_upkeep": [{"pay_life": 1}]}));
    let mut t = game(vec![c]).field(A, &["Frost"]).start();
    let mut life = vec![];
    for _ in 0..3 {
        t.until(|t| t.asked() == "may_pay");
        t.yes();
        t.whatever();
        life.push(t.life(A));
    }
    assert_eq!(life, [19, 17, 14]);
    t.until(|t| t.asked() == "may_pay");
    t.no();
    assert!(!t.lives("Frost"));
}

/// Rule 702.101: the life gained is what was lost in total.
#[test]
fn extort() {
    let c = has(creature("Clerk", 1, 1), json!("extort"));
    let mut t = game(vec![c, song("Song"), mana_rock("Rock", "{W}")])
        .players(3)
        .field(A, &["Clerk", "Rock"])
        .hand(A, &["Song"])
        .start();
    t.cast(A, "Song", &[]);
    t.resolve();
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (23, 19, 19));
}

/// Rules 702.128, 702.129, 702.97, 702.84.
#[test]
fn from_the_graveyard() {
    let c = |name, kw| subtype(has(creature(name, 2, 3), kw), "Human");
    let use_from_grave = |t: &mut Table, target: Option<Target>| {
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Activate { .. }))
            .unwrap()
            .clone();
        t.submit(c);
        if let Some(target) = target {
            t.submit(Choice::Target(target));
        }
        t.whatever();
        t.resolve_all();
    };
    let start = |c: Json| {
        let name = c["name"].as_str().unwrap().to_string();
        let mut t = game(vec![c, kill(), creature("Bear", 2, 2)])
            .field(A, &[&name, "Bear"])
            .hand(A, &["Kill"])
            .start();
        let it = t.target(&name);
        t.cast_and_resolve(A, "Kill", &[it]);
        assert!(t.in_graveyard(A, &name));
        t
    };
    let mut t = start(c("Mummy", json!({"embalm": "{0}"})));
    use_from_grave(&mut t, None);
    let now = t.now("Mummy");
    assert!(now.colors.contains(&Color::W) && now.is_a("Zombie") && now.is_a("Human"));
    assert_eq!((t.pt("Mummy"), t.in_exile("Mummy")), ((2, 3), true));
    let mut t = start(c("King", json!({"eternalize": "{0}"})));
    use_from_grave(&mut t, None);
    assert_eq!(t.pt("King"), (4, 4));
    let mut t = start(c("Carcass", json!({"scavenge": "{0}"})));
    let bear = t.target("Bear");
    use_from_grave(&mut t, Some(bear));
    assert_eq!(t.pt("Bear"), (4, 4));
    let mut t = start(c("Ghost", json!({"unearth": "{0}"})));
    use_from_grave(&mut t, None);
    assert!(t.now("Ghost").has(&Keyword::Haste));
    let ghost = t.target("Ghost");
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.lives("Ghost") && t.in_exile("Ghost"), "{ghost:?}");
}

/// Rules 702.77, 702.53: abilities of a card in the hand.
#[test]
fn from_the_hand() {
    let mut t = game(vec![
        has(
            creature("Drill", 1, 1),
            json!({"reinforce": {"number": 2, "cost": "{0}"}}),
        ),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Drill"])
    .start();
    let c = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .unwrap()
        .clone();
    t.submit(c);
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 4));
    assert!(t.in_graveyard(A, "Drill"));
}

/// Rules 702.67, 301.6: a Fortification is attached to a land only.
#[test]
fn fortify() {
    let garrison = card(
        "Garrison",
        json!({"types": ["artifact"], "subtypes": ["Fortification"], "keywords": [{"fortify": "{0}"}]}),
    );
    let mut t = game(vec![garrison, creature("Bear", 2, 2)])
        .field(A, &["Garrison", "Pebble", "Bear"])
        .start();
    let land = t.target("Pebble");
    t.activate(A, "Garrison", &[land]);
    t.resolve_all();
    assert_eq!(t.object("Garrison").attached_to.map(Target::Object), Some(land));
}

/// Rules 702.73, 702.114: in every zone.
#[test]
fn changeling_and_devoid() {
    let mut t = game(vec![
        has(creature("Shape", 1, 1), json!("changeling")),
        with(has(creature("Drone", 1, 1), json!("devoid")), json!({"colors": ["U"]})),
    ])
    .hand(A, &["Shape", "Drone"])
    .start();
    let view = t.game.view(A);
    let hand = &view.hand;
    let find = |name: &str| hand.iter().find(|c| c.now.name == name).unwrap();
    assert!(find("Shape").now.is_a("Goblin"));
    assert!(find("Drone").now.colors.is_empty());
    t.cast_and_resolve(A, "Drone", &[]);
    assert!(t.now("Drone").colors.is_empty());
}

/// Every keyword in the list is one that a card can have, and has a text.
#[test]
fn all_of_them_have_a_text() {
    for name in keyword_names() {
        let text = keyword_text(name).unwrap();
        assert!(text.ends_with('.') && text.len() > 20, "{name}: {text}");
    }
}
