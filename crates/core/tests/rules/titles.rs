//! The monarch, the initiative, dungeons, the Ring, rad counters, the city's
//! blessing, day and night, and speed (rules 309, 701.49, 701.54, 702.131,
//! 702.145, 702.179, 724, 725, 728, 731).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A free instant without targets.
fn does(name: &str, effect: Json) -> Json {
    instant(name, &[], json!([effect]))
}
fn crown() -> Json {
    does("Crown", json!({"gain_title": {"title": "monarch"}}))
}
fn hands_off() -> Json {
    does(
        "Robbery",
        json!({"gain_title": {"who": "each_opponent", "title": "monarch"}}),
    )
}
fn is_monarch(t: &Table, p: PlayerId) -> bool {
    t.game.player(p).has_title(Title::Monarch)
}
fn status(t: &Table, p: PlayerId) -> &Status {
    &t.game.player(p).status
}

// ---- The monarch ----

/// Rule 724.2: the monarch draws in their end step.
#[test]
fn the_monarch_draws_a_card() {
    let mut t = game(vec![crown()]).hand(A, &["Crown"]).start();
    t.cast_and_resolve(A, "Crown", &[]);
    assert!(is_monarch(&t, A) && !is_monarch(&t, B));
    t.to(Step::End);
    assert_eq!((t.game.stack().len(), t.hand_size(A)), (1, 0));
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
    // Not in the end step of anybody else.
    t.go_to_turn(2, Step::End);
    assert!(t.game.stack().is_empty());
}

/// Rule 724.2: combat damage by a creature takes it away, once for each player.
#[test]
fn combat_damage_makes_another_monarch() {
    let cards = vec![
        crown(),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        watcher("Herald", json!({"gains_title": {"title": "monarch"}})),
    ];
    let mut t = game(cards)
        .hand(A, &["Crown"])
        .field(B, &["Bear", "Wolf", "Herald"])
        .start();
    t.cast_and_resolve(A, "Crown", &[]);
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(Target::Player(A), &["Bear", "Wolf"]);
    t.to(Step::CombatDamage);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert!(is_monarch(&t, B) && !is_monarch(&t, A));
    // The second trigger changed nothing, for B was the monarch already.
    assert_eq!((t.life(A), t.life(B)), (16, 21));
    let gone = t.game.player(A).command.is_empty();
    assert!(gone && t.in_command(B, "The Monarch").is_some());
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.hand_size(B), 2);
}

/// Rule 724.3: becoming the monarch again is nothing. An effect can ask who it is.
#[test]
fn already_the_monarch() {
    let cards = vec![
        crown(),
        hands_off(),
        watcher("Herald", json!({"gains_title": {"who": "any", "title": "monarch"}})),
        with(
            creature("Knight", 1, 1),
            json!({"abilities": [{"static": {"affects": "this",
                "if": {"has_title": {"title": "monarch"}}, "gives": [{"add_pt": [2, 2]}]}}]}),
        ),
    ];
    let mut t = game(cards)
        .hand(A, &["Crown", "Crown", "Robbery"])
        .field(A, &["Herald", "Knight"])
        .start();
    assert_eq!(t.pt("Knight"), (1, 1));
    t.cast_and_resolve(A, "Crown", &[]);
    t.cast_and_resolve(A, "Crown", &[]);
    assert_eq!((t.life(A), t.pt("Knight")), (21, (3, 3)));
    t.cast_and_resolve(A, "Robbery", &[]);
    assert_eq!((t.life(A), t.pt("Knight")), (22, (1, 1)));
}

/// Rule 724.4: the active player becomes the monarch when the monarch leaves,
/// or the next player if it was the active player who left.
#[test]
fn when_the_monarch_leaves() {
    let give = instant(
        "Crowning",
        &[json!({"player": "any"})],
        json!([{"gain_title": {"who": {"target": 0}, "title": "monarch"}}]),
    );
    for (monarch, heir) in [(C, A), (A, B)] {
        let mut t = game(vec![give.clone()]).players(3).hand(A, &["Crowning"]).start();
        t.cast_and_resolve(A, "Crowning", &[Target::Player(monarch)]);
        assert!(is_monarch(&t, monarch));
        t.leave(monarch);
        assert!(is_monarch(&t, heir), "after {monarch}");
        assert!(t.in_command(heir, "The Monarch").is_some());
    }
}

// ---- Dungeons ----

fn room(name: &str, next: &[usize], effect: Json) -> Json {
    json!({"name": name, "next": next, "do": {"effects": [effect]}})
}
fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
/// Down either side of it, and then to the end.
fn cellar() -> Json {
    json!({"name": "Cellar", "types": ["dungeon"], "rooms": [
        room("Door", &[1, 2], gain(1)),
        room("Pantry", &[3], json!({"draw": {}})),
        room("Well", &[3], gain(10)),
        room("Vault", &[], gain(100)),
    ]})
}
fn tower() -> Json {
    json!({"name": "Tower", "types": ["dungeon"], "rooms": [
        room("Gate", &[1], gain(2)), room("Roof", &[], gain(200)),
    ]})
}
fn undercity() -> Json {
    json!({"name": "Big Cave", "types": ["dungeon"], "subtypes": ["Undercity"], "rooms": [
        room("Entrance", &[1], gain(3)), room("Lake", &[2], gain(30)), room("Deep", &[], gain(300)),
    ]})
}
fn explore() -> Json {
    does("Explore", json!({"venture": {}}))
}
fn say(t: &mut Table, word: &str) {
    t.submit(Choice::Word(word.into()));
}
fn words(t: &Table) -> Vec<String> {
    let word = |c: &Choice| match c {
        Choice::Word(w) => w.clone(),
        c => panic!("{c:?}"),
    };
    t.options().iter().map(word).collect()
}

/// Rules 309, 701.49: from the first room to the last, choosing the way.
#[test]
fn through_a_dungeon() {
    let cards = vec![
        cellar(),
        tower(),
        undercity(),
        explore(),
        watcher("Mapmaker", json!({"ventures": "you"})),
        watcher("Trophy Case", json!({"completes_dungeon": "you"})),
    ];
    let mut t = game(cards)
        .hand(A, &["Explore"; 4])
        .field(A, &["Mapmaker", "Trophy Case"])
        .start();
    t.cast(A, "Explore", &[]);
    t.resolve();
    // Undercity can only be entered with the initiative (rule 701.49d).
    assert_eq!(
        (t.asked(), words(&t)),
        ("venture".into(), vec!["Cellar".into(), "Tower".into()])
    );
    say(&mut t, "Cellar");
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 1 + 1);
    assert_eq!(t.game.view(B).players[0].room.as_ref().unwrap().name, "Door");

    t.cast(A, "Explore", &[]);
    t.resolve();
    assert_eq!(words(&t), ["Pantry", "Well"]);
    say(&mut t, "Well");
    t.resolve_all();
    assert_eq!(t.life(A), 22 + 1 + 10);

    // Only one way is left, so nobody is asked.
    t.cast(A, "Explore", &[]);
    t.resolve();
    assert_ne!(t.asked(), "venture");
    let there = t.in_command(A, "Cellar").is_some();
    assert!(there && status(&t, A).completed.is_empty());
    t.resolve_all();
    // Rule 704.5t: once the last room is done, the dungeon is completed.
    assert_eq!(t.life(A), 33 + 1 + 100 + 1);
    assert!(t.in_command(A, "Cellar").is_none());
    assert_eq!((status(&t, A).completed.len(), status(&t, A).dungeon), (1, None));

    // Then another one begins.
    t.cast(A, "Explore", &[]);
    t.resolve();
    assert_eq!(words(&t), ["Cellar", "Tower"]);
}

/// Rule 701.49c: whoever ventures on from the last room completes the dungeon
/// first, even if its room ability is still on the stack.
#[test]
fn on_from_the_last_room() {
    let done = |name: &str| json!({"static": {"affects": "this", "if": {"completed_dungeon": name}, "gives": [{"add_pt": [1, 0]}]}});
    let count = json!({"static": {"affects": "this", "gives": [{"add_pt": [0, {"tally": {"of": "dungeons"}}]}]}});
    let rogue = with(
        creature("Rogue", 1, 1),
        json!({"abilities": [done("Tower"), done("Cellar"), count]}),
    );
    let mut t = game(vec![tower(), explore(), rogue])
        .hand(A, &["Explore"; 3])
        .field(A, &["Rogue"])
        .start();
    t.cast_and_resolve(A, "Explore", &[]);
    t.cast(A, "Explore", &[]);
    t.resolve();
    assert_eq!((t.life(A), t.game.stack().len(), t.pt("Rogue")), (22, 1, (1, 1)));
    t.cast(A, "Explore", &[]);
    t.resolve();
    assert_eq!(t.pt("Rogue"), (2, 2));
    assert_eq!(status(&t, A).dungeon.map(|d| d.1), Some(0));
    // Both abilities still do what they do.
    t.resolve_all();
    assert_eq!(t.life(A), 22 + 2 + 200);
}

/// Rule 725.2: the initiative leads into the Undercity, as it is taken and in
/// each upkeep, and creatures take it away by combat damage.
#[test]
fn the_initiative() {
    let take = does("Dash Ahead", json!({"gain_title": {"title": "initiative"}}));
    let cards = vec![
        cellar(),
        undercity(),
        take,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
    ];
    let mut t = game(cards)
        .hand(A, &["Dash Ahead", "Dash Ahead"])
        .field(B, &["Bear", "Wolf"])
        .start();
    t.cast_and_resolve(A, "Dash Ahead", &[]);
    assert_eq!(t.life(A), 23);
    // Taking it again ventures again, though A had it already.
    t.cast_and_resolve(A, "Dash Ahead", &[]);
    assert_eq!(t.life(A), 53);
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(Target::Player(A), &["Bear", "Wolf"]);
    t.to(Step::CombatDamage);
    assert_eq!(t.game.stack().len(), 1, "one trigger for both creatures");
    t.resolve_all();
    assert!(t.game.player(B).has_title(Title::Initiative) && !t.game.player(A).has_title(Title::Initiative));
    assert_eq!(t.life(B), 23);
    // A stays where they are in the dungeon.
    assert_eq!(status(&t, A).dungeon.map(|d| d.1), Some(1));
    t.go_to_turn(4, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.life(B), 53);
}

/// Nothing happens without any dungeon, and they are no cards for a deck.
#[test]
fn no_dungeon_to_enter() {
    let mut t = game(vec![explore(), undercity()]).hand(A, &["Explore"]).start();
    t.cast_and_resolve(A, "Explore", &[]);
    assert_eq!((t.asked(), status(&t, A).dungeon), ("priority".into(), None));

    let mut db = CardDb::new();
    db.add(serde_json::from_value(tower()).unwrap()).unwrap();
    let deck = vec![("Tower".to_string(), 40)];
    assert!(Game::new(db.into(), GameConfig::default(), &[deck.clone(), deck], 1).is_err());

    let wrong = [
        json!({"name": "Hole", "types": ["dungeon"]}),
        json!({"name": "Hole", "types": ["dungeon"], "rooms": [room("Loop", &[0], gain(1))]}),
        json!({"name": "Hole", "types": ["dungeon"], "rooms": [room("Top", &[], gain(1)), room("Lost", &[], gain(1))]}),
    ];
    for w in wrong {
        let def: CardDef = serde_json::from_value(w).unwrap();
        assert!(def.validate().is_err());
    }
}

// ---- The Ring ----

fn ring() -> Json {
    does("Whisper", json!({"the_ring_tempts": "you"}))
}
fn small_and_big() -> Vec<Json> {
    vec![
        ring(),
        creature("Hobbit", 2, 3),
        creature("Rat", 1, 1),
        creature("Mouse", 2, 1),
        creature("Giant", 3, 9),
        creature("Bear", 2, 2),
    ]
}

/// Rule 701.54: each time the Ring does more, and another creature can bear it.
#[test]
fn the_ring_tempts_you() {
    let mut cards = small_and_big();
    cards.push(watcher("Shadow", json!({"ring_tempts": "you"})));
    let mut t = game(cards)
        .hand(A, &["Whisper"; 4])
        .field(A, &["Hobbit", "Rat", "Shadow"])
        .field(B, &["Mouse", "Giant"])
        .start();
    t.cast(A, "Whisper", &[]);
    t.resolve();
    assert_eq!(t.asked(), "ring_bearer");
    t.submit(Choice::Object(t.on_field("Hobbit")));
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    assert!(t.now("Hobbit").supertypes.contains(&Supertype::Legendary));
    assert!(!t.now("Rat").supertypes.contains(&Supertype::Legendary));

    // Level 1: no blockers with greater power.
    t.attack(&["Hobbit"]);
    t.go_to_blockers();
    let (mouse, giant) = (t.on_field("Mouse"), t.on_field("Giant"));
    let blocks = |id| {
        let by = move |c: &Choice| matches!(c, Choice::Block { blocker, .. } if *blocker == id);
        t.options().iter().any(by)
    };
    assert!(blocks(mouse) && !blocks(giant));

    // Level 2: loot as it attacks. Level 3: blockers are sacrificed.
    t.go_to_turn(3, Step::PrecombatMain);
    for bearer in ["Rat", "Hobbit"] {
        t.cast(A, "Whisper", &[]);
        t.resolve();
        t.submit(Choice::Object(t.on_field(bearer)));
        t.resolve_all();
        assert_eq!(status(&t, A).ring_bearer, Some(t.on_field(bearer)));
    }
    assert!(!t.now("Rat").supertypes.contains(&Supertype::Legendary));
    let before = t.game.player(A).graveyard.len();
    t.attack(&["Hobbit"]);
    t.resolve();
    assert_eq!(t.asked(), "discard");
    let hand = t.game.player(A).hand.clone();
    let pebble = hand.into_iter().find(|c| t.game.name(*c) == "Pebble").unwrap();
    t.submit(Choice::Object(pebble));
    assert_eq!(t.game.player(A).graveyard.len(), before + 1);
    t.block(&[("Mouse", "Hobbit")]);
    t.resolve_all();
    assert!(t.lives("Mouse"));
    t.to(Step::EndCombat);
    t.resolve_all();
    assert!(!t.lives("Mouse") && t.in_graveyard(B, "Mouse"));

    // Level 4: combat damage to a player costs each opponent 3 life.
    t.go_to_turn(5, Step::PrecombatMain);
    t.cast(A, "Whisper", &[]);
    t.resolve();
    t.submit(Choice::Object(t.on_field("Rat")));
    t.resolve_all();
    let life = t.life(B);
    t.attack(&["Rat"]);
    t.to(Step::CombatDamage);
    t.resolve_all();
    assert_eq!(t.life(B), life - 1 - 3);
}

/// Rule 701.54a: it tempts also without creatures. Rule 701.54e: the bearer is
/// one no longer once somebody else controls it.
#[test]
fn losing_the_ring_bearer() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut cards = small_and_big();
    cards.push(steal);
    cards.push(watcher("Shadow", json!({"ring_tempts": "you"})));
    let mut t = game(cards.clone()).hand(A, &["Whisper"]).field(A, &["Shadow"]).start();
    t.cast_and_resolve(A, "Whisper", &[]);
    assert_eq!((t.life(A), status(&t, A).temptations), (21, 1));
    assert!(status(&t, A).ring_bearer.is_none());

    let mut t = game(cards)
        .hand(A, &["Whisper"])
        .hand(B, &["Steal"])
        .field(A, &["Hobbit"])
        .start();
    t.cast_and_resolve(A, "Whisper", &[]);
    let legendary = |t: &Table| t.now("Hobbit").supertypes.contains(&Supertype::Legendary);
    assert!(legendary(&t));
    let hobbit = t.target("Hobbit");
    t.cast_and_resolve(B, "Steal", &[hobbit]);
    assert!(!legendary(&t));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!legendary(&t) && t.now("Hobbit").controller == A);
}

// ---- Rad counters ----

/// Rule 728.1: mill that many, and for each nonland card lose 1 life and a counter.
#[test]
fn rad_counters() {
    let glow = does(
        "Glow",
        json!({"get_counters": {"who": "each_opponent", "kind": "rad", "count": 3}}),
    );
    let mut t = game(vec![glow, creature("Bear", 2, 2)])
        .hand(A, &["Glow"])
        .on_top(B, &["Pebble", "Bear", "Bear", "Pebble", "Bear"])
        .start();
    t.cast_and_resolve(A, "Glow", &[]);
    t.to(Step::PostcombatMain);
    assert!(t.game.stack().is_empty());
    // One card is drawn before. Two of the next three are no lands.
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((t.life(B), t.game.player(B).graveyard.len()), (18, 3));
    assert_eq!(t.game.player(B).counters.get("rad"), Some(&1));
    t.go_to_turn(4, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.life(B), t.game.player(B).graveyard.len()), (18, 4));
    t.go_to_turn(6, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!(t.game.player(B).counters.get("rad"), Some(&1));
}

// ---- The city's blessing ----

/// Rule 702.131: with the tenth permanent, and for the rest of the game.
#[test]
fn the_citys_blessing() {
    let city = with(
        card("City", json!({"types": ["enchantment"], "keywords": ["ascend"]})),
        json!({"abilities": [{"rules_for": {"rules": ["hexproof"], "if": {"has_title": {"title": "citys_blessing"}}}}]}),
    );
    let quake = instant("Quake", &[], json!([{"destroy": {"each": "any"}}]));
    let mut t = game(vec![city, creature("Bear", 2, 2), quake])
        .hand(A, &["City", "Bear", "Quake"])
        .field(A, &["Pebble"; 8])
        .start();
    let blessed = |t: &Table| t.game.player(A).has_title(Title::CitysBlessing);
    t.cast_and_resolve(A, "City", &[]);
    assert!(!blessed(&t));
    t.cast_and_resolve(A, "Bear", &[]);
    assert!(blessed(&t));
    assert_eq!(t.game.view(B).players[0].rules, [PlayerRule::Hexproof]);
    t.cast_and_resolve(A, "Quake", &[]);
    assert!(blessed(&t) && t.game.battlefield().is_empty());
}

// ---- Day and night ----

fn werewolf() -> Json {
    let back = json!({"name": "Wolf", "colors": ["G"], "types": ["creature"], "power": 4, "toughness": 4,
        "keywords": ["nightbound"]});
    with(
        creature("Villager", 2, 2),
        json!({"keywords": ["daybound"], "layout": "transform", "faces": [back]}),
    )
}
fn trick() -> Json {
    does("Trick", gain(1))
}
fn time(t: &Table) -> Option<DayTime> {
    t.game.time()
}

/// Rules 702.145, 731.2: a turn without spells brings the night, two spells
/// the day.
#[test]
fn day_and_night() {
    let clock = watcher("Clock", json!("time_changes"));
    let cards = vec![werewolf(), trick(), clock];
    let mut t = game(cards)
        .hand(A, &["Villager", "Trick", "Trick", "Trick"])
        .hand(B, &["Trick", "Villager"])
        .field(B, &["Clock"])
        .start();
    assert_eq!(time(&t), None);
    t.cast_and_resolve(A, "Villager", &[]);
    assert_eq!((time(&t), t.life(B)), (Some(DayTime::Day), 20));

    // A cast a spell in turn 1. Only A does in turn 2, so it gets dark.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(time(&t), Some(DayTime::Day));
    t.cast_and_resolve(A, "Trick", &[]);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!((time(&t), t.life(B)), (Some(DayTime::Night), 21));
    assert_eq!(t.pt("Wolf"), (4, 4));

    // One spell is not enough for the day.
    t.cast_and_resolve(A, "Trick", &[]);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(time(&t), Some(DayTime::Night));
    // At night they enter with the other side up.
    t.cast_and_resolve(B, "Villager", &[]);
    assert_eq!(t.all_on_field("Wolf").len(), 2);
    t.cast_and_resolve(B, "Trick", &[]);
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!((time(&t), t.all_on_field("Villager").len()), (Some(DayTime::Day), 2));
}

/// Rules 702.145b, 702.145e: nothing else turns them over. An effect can set
/// the time.
#[test]
fn only_the_time_turns_them_over() {
    let cards = vec![
        werewolf(),
        instant("Moonlight", &[a_creature()], json!([{"transform": {"target": 0}}])),
        does("Dusk", json!({"set_time": "night"})),
        does("Dawn", json!({"set_time": "day"})),
        with(
            creature("Owl", 1, 1),
            json!({"abilities": [{"static": {"affects": "this", "if": {"time": "night"}, "gives": [{"add_pt": [1, 1]}]}}]}),
        ),
        watcher("Mirror", json!({"transforms": {"type": "creature"}})),
    ];
    let mut t = game(cards)
        .hand(A, &["Moonlight", "Dusk", "Dawn", "Dawn"])
        .field(A, &["Villager", "Owl", "Mirror"])
        .start();
    // It is day as soon as there is one.
    assert_eq!(time(&t), Some(DayTime::Day));
    let villager = t.target("Villager");
    t.cast_and_resolve(A, "Moonlight", &[villager]);
    assert_eq!((t.lives("Villager"), t.life(A)), (true, 20));
    t.cast_and_resolve(A, "Dusk", &[]);
    assert_eq!((t.lives("Wolf"), t.pt("Owl"), t.life(A)), (true, (2, 2), 21));
    t.cast_and_resolve(A, "Dawn", &[]);
    t.cast_and_resolve(A, "Dawn", &[]);
    assert_eq!((t.lives("Villager"), t.pt("Owl"), t.life(A)), (true, (1, 1), 22));
}

// ---- Speed ----

/// Rule 702.179: from 1 to 4, once in each of your turns.
#[test]
fn start_your_engines() {
    let car = with(
        creature("Racer", 1, 1),
        json!({"keywords": ["start_your_engines"], "abilities": [{"static": {"affects": "this",
            "if": {"at_least": [{"tally": {"of": "speed"}}, 4]}, "gives": [{"add_pt": [5, 5]}]}}]}),
    );
    let drain = does("Drain", json!({"lose_life": {"who": "each_opponent", "amount": 1}}));
    let bleed = does("Bleed", json!({"lose_life": {"amount": 1}}));
    let mut t = game(vec![car, drain, bleed])
        .players(3)
        .hand(A, &["Racer", "Drain", "Drain", "Drain", "Drain"])
        .hand(B, &["Bleed"])
        .start();
    // Without speed nothing happens.
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(status(&t, A).speed, 0);
    t.cast_and_resolve(A, "Racer", &[]);
    assert_eq!(status(&t, A).speed, 1);
    t.cast(A, "Drain", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1, "once for both opponents");
    t.resolve_all();
    assert_eq!(status(&t, A).speed, 2);
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(status(&t, A).speed, 2);
    // Not in the turn of somebody else.
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Bleed", &[]);
    assert_eq!(status(&t, A).speed, 2);
    for (turn, speed) in [(4, 3), (7, 4), (10, 4)] {
        t.go_to_turn(turn, Step::BeginCombat);
        t.attack(&["Racer"]);
        t.to(Step::PostcombatMain);
        assert_eq!(status(&t, A).speed, speed, "turn {turn}");
        assert_eq!(t.pt("Racer").0, if speed == 4 { 6 } else { 1 });
    }
}

/// All of it is part of a saved game, and everybody sees it.
#[test]
fn saved_and_seen() {
    let start = json!([
        {"gain_title": {"title": "monarch"}}, {"venture": {}}, {"the_ring_tempts": "you"},
        {"speed_up": "you"}, {"set_time": "night"}
    ]);
    let mut t = game(vec![instant("Everything", &[], start), tower(), creature("Bear", 2, 2)])
        .hand(A, &["Everything"])
        .field(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Everything", &[]);
    let saved = serde_json::to_string(&t.game).unwrap();
    let mut back: Game = serde_json::from_str(&saved).unwrap();
    back.attach_db(t.game.db().clone()).unwrap();
    let (view, again) = (t.game.view(B), back.view(B));
    assert_eq!(view, again);
    let s = &view.players[0].status;
    assert_eq!((s.speed, s.temptations, s.dungeon.is_some()), (1, 1, true));
    assert_eq!((view.time, s.titles.len()), (Some(DayTime::Night), 1));
    let told: Vec<String> = t.log.iter().filter_map(|e| t.game.describe_event(e)).collect();
    for part in [
        "becomes the monarch",
        "Gate (Tower)",
        "Ring-bearer is Bear",
        "has speed 1",
        "becomes night",
    ] {
        assert!(told.iter().any(|w| w.contains(part)), "{part}: {told:?}");
    }
}
