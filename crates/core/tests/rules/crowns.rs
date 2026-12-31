//! The monarch, the initiative, dungeons, the Ring, rad counters, the city's
//! blessing and speed, mixed with older rules: players who leave, creatures
//! that change control or are gone, copies, and abilities on the stack.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A free instant without targets.
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn on_creature(name: &str, effect: Json) -> Json {
    instant(name, &[a_creature()], json!([effect]))
}
fn gives(name: &str, gives: Json, until: &str) -> Json {
    on_creature(
        name,
        json!({"modify": {"what": {"target": 0}, "gives": gives, "until": until}}),
    )
}
fn steal() -> Json {
    gives("Steal", json!(["gain_control"]), "forever")
}
/// Gives a title to a player.
fn grant(name: &str, title: &str) -> Json {
    instant(
        name,
        &[json!({"player": "any"})],
        json!([{"gain_title": {"who": {"target": 0}, "title": title}}]),
    )
}
fn kill() -> Json {
    on_creature("Kill", json!({"destroy": {"target": 0}}))
}
/// Counters an ability.
fn stifle() -> Json {
    instant(
        "Stifle",
        &[json!({"ability": "any"})],
        json!([{"counter": {"target": 0}}]),
    )
}
fn status(t: &Table, p: PlayerId) -> &Status {
    &t.game.player(p).status
}
fn monarch(t: &Table) -> Option<PlayerId> {
    holder(t, Title::Monarch)
}
/// Whoever has it. No two players do.
fn holder(t: &Table, title: Title) -> Option<PlayerId> {
    let has = |p: &PlayerId| t.game.player(*p).has_title(title);
    let all: Vec<PlayerId> = [A, B, C, D][..t.game.players().len()]
        .iter()
        .copied()
        .filter(has)
        .collect();
    assert!(all.len() < 2, "{all:?} have it");
    all.first().copied()
}
/// How often somebody became the monarch or took the initiative.
fn times(t: &Table, title: Title) -> usize {
    let gained = |e: &&Event| matches!(e, Event::TitleGained { title: x, .. } if *x == title);
    t.log.iter().filter(gained).count()
}

// ---- The monarch in combat ----

/// Rules 726.2, 608.2h: a creature that is gone as the ability resolves was
/// controlled by somebody, who becomes the monarch.
#[test]
fn a_creature_that_struck_and_is_gone() {
    let mut t = game(vec![
        grant("Crown", "monarch"),
        keywords(creature("Fencer", 2, 2), &["first_strike"]),
        kill(),
    ])
    .hand(A, &["Crown"])
    .hand(B, &["Kill"])
    .field(A, &["Fencer"])
    .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(B)]);
    t.attack(&["Fencer"]);
    t.to(Step::FirstStrikeDamage);
    assert_eq!((t.game.stack().len(), monarch(&t)), (1, Some(B)));
    let fencer = t.target("Fencer");
    t.cast(B, "Kill", &[fencer]);
    t.resolve();
    assert!(t.in_graveyard(A, "Fencer"));
    t.resolve_all();
    assert_eq!(monarch(&t), Some(A));
}

/// Rules 726.2, 608.2h: whoever controls the creature as the ability resolves
/// becomes the monarch, not who attacked with it.
#[test]
fn a_creature_that_struck_and_is_stolen() {
    let mut t = game(vec![grant("Crown", "monarch"), creature("Bear", 2, 2), steal()])
        .players(3)
        .hand(A, &["Crown"])
        .hand(C, &["Steal"])
        .field(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(B)]);
    t.attack(&["Bear"]);
    t.to(Step::CombatDamage);
    let bear = t.target("Bear");
    t.cast(C, "Steal", &[bear]);
    t.resolve();
    assert_eq!(monarch(&t), Some(B));
    t.resolve_all();
    assert_eq!(monarch(&t), Some(C));
}

/// Rules 726.2, 800.4a: if the attacker has left the game, there is nobody who
/// could take it.
#[test]
fn the_attacker_left_before_becoming_the_monarch() {
    let mut t = game(vec![grant("Crown", "monarch"), creature("Bear", 2, 2)])
        .players(3)
        .hand(A, &["Crown"])
        .field(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(B)]);
    t.attack(&["Bear"]);
    t.to(Step::CombatDamage);
    assert_eq!(t.game.stack().len(), 1);
    t.leave(A);
    t.resolve_all();
    assert_eq!((monarch(&t), times(&t, Title::Monarch)), (Some(B), 1));
}

/// Rules 726.2, 120.3b, 615.1: infect is damage, prevented damage is none, and
/// neither is damage from a creature that fights.
#[test]
fn what_counts_as_combat_damage_to_the_monarch() {
    let hit = on_creature(
        "Hit",
        json!({"damage": {"to": "each_opponent", "amount": 1, "from": {"target": 0}}}),
    );
    let fog = does("Fog", json!(["prevent_all_combat_damage"]));
    let mut t = game(vec![
        grant("Crown", "monarch"),
        keywords(creature("Imp", 2, 2), &["infect"]),
        hit,
        fog,
    ])
    .hand(A, &["Crown", "Hit"])
    .hand(B, &["Fog"])
    .field(A, &["Imp"])
    .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(B)]);
    let imp = t.target("Imp");
    t.cast_and_resolve(A, "Hit", &[imp]);
    assert_eq!((t.game.player(B).poison(), monarch(&t)), (1, Some(B)));
    t.attack(&["Imp"]);
    t.cast_and_resolve(B, "Fog", &[]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.game.player(B).poison(), monarch(&t)), (1, Some(B)));
    t.go_to_turn(3, Step::BeginCombat);
    t.attack(&["Imp"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.game.player(B).poison(), monarch(&t)), (3, Some(A)));
    assert_eq!(t.life(B), 20);
}

/// Rule 726.2: the ability belongs to the player who was the monarch as it
/// triggered. That player draws, even if somebody else is the monarch now.
/// Whoever becomes the monarch in their end step waits for the next one.
#[test]
fn the_crown_is_gone_but_the_card_comes() {
    let mut t = game(vec![grant("Crown", "monarch")]).hand(A, &["Crown"; 3]).start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(A)]);
    t.to(Step::End);
    assert_eq!((t.game.stack().len(), t.hand_size(A)), (1, 2));
    t.cast(A, "Crown", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(monarch(&t), Some(B));
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 0));
    t.cast_and_resolve(A, "Crown", &[Target::Player(A)]);
    assert_eq!((t.hand_size(A), monarch(&t)), (1, Some(A)));
    t.go_to_turn(2, Step::End);
    assert!(t.game.stack().is_empty());
}

// ---- Titles and players who leave ----

/// Rules 726.4, 800.4a: a monarch who dies from the damage leaves with the
/// ability on the way to the stack. The active player becomes the monarch once.
#[test]
fn killing_the_monarch() {
    let mut t = game(vec![
        grant("Crown", "monarch"),
        creature("Bear", 2, 2),
        watcher("Herald", json!({"gains_title": {"title": "monarch"}})),
    ])
    .players(3)
    .life(B, 2)
    .hand(A, &["Crown"])
    .field(A, &["Bear", "Herald"])
    .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(B)]);
    t.attack(&["Bear"]);
    t.to(Step::PostcombatMain);
    assert_eq!((monarch(&t), times(&t, Title::Monarch), t.life(A)), (Some(A), 2, 21));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
}

/// Rule 726.4: the active player and the next one leave at the same time, so
/// it is the one after them. The same when the active player left before.
#[test]
fn several_heirs_leave() {
    let crown = grant("Crown", "monarch");
    let doom = does("Doom", json!([{"lose_life": {"who": "each_player", "amount": 5}}]));
    let mut t = game(vec![crown.clone(), doom])
        .players(4)
        .life(A, 5)
        .life(B, 5)
        .hand(A, &["Crown", "Doom"])
        .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(A)]);
    t.cast(A, "Doom", &[]);
    t.resolve();
    assert_eq!((monarch(&t), times(&t, Title::Monarch)), (Some(C), 2));
    assert!(t.in_command(C, "The Monarch").is_some());

    let mut t = game(vec![crown]).players(4).hand(A, &["Crown"]).start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(C)]);
    t.leave(A);
    assert_eq!(monarch(&t), Some(C));
    // Nobody is the active player. The next in turn order after A is B.
    t.leave(C);
    assert_eq!(monarch(&t), Some(B));
}

/// Rules 727.2, 727.4: whoever inherits the initiative takes it and ventures.
/// Both titles move together.
#[test]
fn inheriting_the_initiative() {
    let mut t = game(vec![
        grant("Crown", "monarch"),
        grant("Dash", "initiative"),
        cave(),
        watcher("Scout", json!({"ventures": "any"})),
    ])
    .players(3)
    .hand(A, &["Crown", "Dash"])
    .field(A, &["Scout"])
    .start();
    t.cast_and_resolve(A, "Crown", &[Target::Player(C)]);
    t.cast_and_resolve(A, "Dash", &[Target::Player(C)]);
    assert_eq!((t.life(C), t.life(A)), (20 + 3, 21));
    t.leave(C);
    t.resolve_all();
    assert_eq!((holder(&t, Title::Initiative), monarch(&t)), (Some(A), Some(A)));
    // A enters the first room, gains 3 life and 1 from the Scout.
    assert_eq!(t.life(A), 21 + 3 + 1);
}

/// Rule 727.2: a creature that strikes twice takes the initiative twice, once
/// from the opponent. The second strike hits a player who does not have it.
#[test]
fn double_strike_and_the_initiative() {
    let mut t = game(vec![
        grant("Dash", "initiative"),
        cave(),
        keywords(creature("Duelist", 1, 1), &["double_strike"]),
    ])
    .hand(A, &["Dash"])
    .field(A, &["Duelist"])
    .start();
    t.cast_and_resolve(A, "Dash", &[Target::Player(B)]);
    t.attack(&["Duelist"]);
    t.to(Step::PostcombatMain);
    assert_eq!(holder(&t, Title::Initiative), Some(A));
    assert_eq!((times(&t, Title::Initiative), t.life(A)), (2, 20 + 3));
}

// ---- Dungeons ----

fn room(name: &str, next: &[usize], effect: Json) -> Json {
    json!({"name": name, "next": next, "do": {"effects": [effect]}})
}
fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn dungeon(name: &str, rooms: Json) -> Json {
    json!({"name": name, "types": ["dungeon"], "rooms": rooms})
}
fn tower() -> Json {
    dungeon(
        "Tower",
        json!([room("Gate", &[1], gain(2)), room("Roof", &[], gain(200))]),
    )
}
/// Only for the initiative.
fn cave() -> Json {
    let rooms = json!([
        room("Entrance", &[1], gain(3)),
        room("Lake", &[2], gain(30)),
        room("Deep", &[], gain(300))
    ]);
    with(dungeon("Big Cave", rooms), json!({"subtypes": ["Undercity"]}))
}
fn explore() -> Json {
    does("Explore", json!([{"venture": {}}]))
}

/// Rule 701.49d: whoever is in another dungeon goes on there, although it is no
/// Undercity. Only afterwards it is the Undercity.
#[test]
fn the_initiative_in_another_dungeon() {
    let mut t = game(vec![grant("Dash", "initiative"), cave(), tower(), explore()])
        .hand(A, &["Explore", "Dash", "Dash"])
        .start();
    t.cast_and_resolve(A, "Explore", &[]);
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "Dash", &[Target::Player(A)]);
    assert_eq!((t.life(A), status(&t, A).completed.len()), (222, 1));
    t.cast_and_resolve(A, "Dash", &[Target::Player(A)]);
    assert_eq!(t.life(A), 225);
    assert!(t.in_command(A, "Big Cave").is_some());
}

/// Rules 309.6, 704.5t: a countered room ability has left the stack too, and
/// then the dungeon is completed. Moving the marker did not wait for it.
#[test]
fn countering_the_last_room() {
    let mut t = game(vec![
        tower(),
        explore(),
        stifle(),
        watcher("Trophy Case", json!({"completes_dungeon": "you"})),
    ])
    .hand(A, &["Explore", "Explore", "Stifle"])
    .field(A, &["Trophy Case"])
    .start();
    t.cast_and_resolve(A, "Explore", &[]);
    t.cast(A, "Explore", &[]);
    t.resolve();
    let ability = Target::Object(t.game.stack()[0].id);
    assert!(status(&t, A).completed.is_empty());
    t.cast(A, "Stifle", &[ability]);
    t.resolve();
    assert_eq!(status(&t, A).completed.len(), 1);
    t.resolve_all();
    assert_eq!(t.life(A), 22 + 1);
}

/// Rules 603.3d, 704.5t: without a legal target the room ability never gets
/// onto the stack, and the dungeon is completed all the same.
#[test]
fn a_last_room_without_a_target() {
    let pit =
        json!({"name": "Pit", "do": {"targets": [{"what": a_creature()}], "effects": [{"destroy": {"target": 0}}]}});
    let shaft = dungeon("Shaft", json!([room("Hatch", &[1], gain(2)), pit]));
    let mut t = game(vec![shaft, explore(), creature("Bear", 2, 2), kill()])
        .hand(A, &["Explore"; 4])
        .hand(B, &["Bear", "Kill"])
        .start();
    t.cast_and_resolve(A, "Explore", &[]);
    t.cast_and_resolve(A, "Explore", &[]);
    assert_eq!((status(&t, A).completed.len(), status(&t, A).dungeon), (1, None));
    // The target is gone as it resolves: the ability leaves the stack as well.
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Bear", &[]);
    t.cast_and_resolve(A, "Explore", &[]);
    t.cast(A, "Explore", &[]);
    t.resolve();
    t.whatever(); // The only target.
    assert_eq!((t.game.stack().len(), status(&t, A).completed.len()), (1, 1));
    let bear = t.target("Bear");
    t.cast(B, "Kill", &[bear]);
    t.resolve();
    assert_eq!(status(&t, A).completed.len(), 1);
    t.resolve_all();
    assert_eq!((status(&t, A).completed.len(), status(&t, A).dungeon), (2, None));
}

/// Rules 309.4c, 603.3b: two steps at once trigger both rooms. The dungeon is
/// completed only once the last room has done what it does.
#[test]
fn two_rooms_at_once() {
    let run = does("Run", json!([{"venture": {}}, {"venture": {}}, {"draw": {}}]));
    let mut t = game(vec![tower(), run]).hand(A, &["Run", "Run"]).start();
    t.cast(A, "Run", &[]);
    t.resolve();
    if t.asked() == "order_triggers" {
        t.whatever();
    }
    assert_eq!((t.game.stack().len(), t.life(A), t.hand_size(A)), (2, 20, 2));
    assert!(status(&t, A).completed.is_empty());
    t.resolve_all();
    assert_eq!((t.life(A), status(&t, A).completed.len()), (222, 1));
}

/// Rules 707.10b, 704.5t: a copy of the room ability has the same source, so the
/// dungeon waits for both.
#[test]
fn copying_the_last_room() {
    let echo = instant(
        "Echo",
        &[json!({"ability": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![tower(), explore(), echo])
        .hand(A, &["Explore", "Explore", "Echo"])
        .start();
    t.cast_and_resolve(A, "Explore", &[]);
    t.cast(A, "Explore", &[]);
    t.resolve();
    let ability = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[ability]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert_eq!((t.life(A), status(&t, A).completed.len()), (222, 0));
    t.resolve();
    assert_eq!((t.life(A), status(&t, A).completed.len()), (422, 1));
}

/// Rules 309.3, 800.4a: everybody is in a dungeon of their own, and it leaves
/// with them, together with what its rooms still have to do.
#[test]
fn a_dungeon_leaves_with_its_player() {
    let all = does("Everybody In", json!([{"venture": {"who": "each_player"}}]));
    let drain = json!({"lose_life": {"who": "each_opponent", "amount": 1}});
    let crypt = dungeon(
        "Crypt",
        json!([room("Stairs", &[1], drain), room("Tomb", &[], gain(5))]),
    );
    let mut t = game(vec![crypt, all]).players(3).hand(A, &["Everybody In"]).start();
    t.cast(A, "Everybody In", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 3);
    t.leave(C);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (19, 19));
    assert!(t.in_command(A, "Crypt").is_some() && t.in_command(B, "Crypt").is_some());
}

// ---- The Ring ----

fn whisper() -> Json {
    does("Whisper", json!([{"the_ring_tempts": "you"}]))
}
fn legendary(t: &Table, id: ObjectId) -> bool {
    let c = t.game.characteristics(id).unwrap();
    c.supertypes.contains(&Supertype::Legendary)
}
/// Casts Whisper and chooses this creature if there is a choice.
fn tempt(t: &mut Table, bearer: ObjectId) {
    let p = t.game.characteristics(bearer).unwrap().controller;
    t.cast(p, "Whisper", &[]);
    t.resolve();
    if t.asked() == "ring_bearer" {
        t.submit(Choice::Object(bearer));
    }
    t.resolve_all();
    assert_eq!(status(t, p).ring_bearer, Some(bearer));
}

/// Rule 701.54a: tempted twice by one spell, a player chooses twice, and only
/// the last creature is the Ring-bearer.
#[test]
fn tempted_twice_at_once() {
    let mut t = game(vec![
        does(
            "Whispers",
            json!([{"the_ring_tempts": "you"}, {"the_ring_tempts": "you"}]),
        ),
        creature("Hobbit", 2, 3),
        creature("Rat", 1, 1),
        watcher("Shadow", json!({"ring_tempts": "you"})),
    ])
    .hand(A, &["Whispers"])
    .field(A, &["Hobbit", "Rat", "Shadow"])
    .start();
    let (hobbit, rat) = (t.on_field("Hobbit"), t.on_field("Rat"));
    t.cast(A, "Whispers", &[]);
    t.resolve();
    t.submit(Choice::Object(hobbit));
    assert_eq!(
        (t.asked(), status(&t, A).ring_bearer),
        ("ring_bearer".into(), Some(hobbit))
    );
    t.submit(Choice::Object(rat));
    t.resolve_all();
    assert_eq!((status(&t, A).ring_bearer, status(&t, A).temptations), (Some(rat), 2));
    assert!(legendary(&t, rat) && !legendary(&t, hobbit));
    assert_eq!(t.life(A), 22);
    // The Ring has its second ability now.
    let hand = t.hand_size(A);
    t.attack(&["Rat"]);
    t.resolve_all();
    if t.asked() == "discard" {
        t.whatever();
    }
    assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (hand, 2));
}

/// Rules 701.54c, 603.2: what the Ring gets during combat counts from then on.
/// The attack is over, the block is still to come.
#[test]
fn tempted_during_combat() {
    let mut t = game(vec![whisper(), creature("Hobbit", 2, 3), creature("Mouse", 1, 1)])
        .hand(A, &["Whisper"; 3])
        .field(A, &["Hobbit"])
        .field(B, &["Mouse"])
        .start();
    let hobbit = t.on_field("Hobbit");
    tempt(&mut t, hobbit);
    t.attack(&["Hobbit"]);
    assert!(t.game.stack().is_empty());
    tempt(&mut t, hobbit);
    tempt(&mut t, hobbit);
    assert_eq!(t.hand_size(A), 0);
    t.block(&[("Mouse", "Hobbit")]);
    assert_eq!(t.game.stack().len(), 1);
}

/// Rules 701.54c, 400.7, 701.21a: the blocker is sacrificed at the end of combat
/// by whoever controls it then. One that left and came back is another object.
#[test]
fn the_blocker_changes_before_the_end_of_combat() {
    let blink = on_creature("Blink", json!({"exile": {"target": 0}}));
    let back = does(
        "Return",
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "any"}}}}]),
    );
    let cards = vec![
        whisper(),
        creature("Hobbit", 2, 5),
        creature("Mouse", 1, 9),
        steal(),
        blink,
        back,
        watcher("Altar", json!({"sacrifices": {}})),
    ];
    let start = |hand: &[&str]| {
        let mut t = game(cards.clone())
            .hand(A, &[&["Whisper"; 3], hand].concat())
            .field(A, &["Hobbit", "Altar"])
            .field(B, &["Mouse"])
            .start();
        let hobbit = t.on_field("Hobbit");
        (0..3).for_each(|_| tempt(&mut t, hobbit));
        t.attack(&["Hobbit"]);
        t.resolve();
        let hand = t.game.player(A).hand.clone();
        let pebble = hand.into_iter().find(|c| t.game.name(*c) == "Pebble").unwrap();
        t.submit(Choice::Object(pebble));
        t.block(&[("Mouse", "Hobbit")]);
        t.resolve_all();
        t
    };
    let mut t = start(&["Steal"]);
    let mouse = t.target("Mouse");
    t.cast_and_resolve(A, "Steal", &[mouse]);
    let life = t.life(A);
    t.to(Step::PostcombatMain);
    assert!(!t.lives("Mouse") && t.in_graveyard(B, "Mouse"));
    assert_eq!(t.life(A), life + 1, "A sacrificed it");

    let mut t = start(&["Blink", "Return"]);
    let mouse = t.target("Mouse");
    t.cast_and_resolve(A, "Blink", &[mouse]);
    t.cast_and_resolve(A, "Return", &[]);
    t.to(Step::PostcombatMain);
    assert!(t.lives("Mouse"));
}

/// Rules 701.54b, 704.5j: the Ring-bearer is legendary, but a copy of it is not.
/// The legend rule sees the Ring-bearer like any other legend.
#[test]
fn the_ring_bearer_and_the_legend_rule() {
    let twin = on_creature("Twin", json!({"create_copy": {"of": {"target": 0}}}));
    let plain = on_creature(
        "Double",
        json!({"create_copy": {"of": {"target": 0}, "except": [{"remove_supertype": "legendary"}]}}),
    );
    let hero = with(creature("Hero", 3, 3), json!({"supertypes": ["legendary"]}));
    let mut t = game(vec![whisper(), twin, plain, creature("Bear", 2, 2), hero])
        .hand(A, &["Whisper", "Whisper", "Twin", "Double"])
        .field(A, &["Bear", "Hero"])
        .start();
    let (bear, hero) = (t.on_field("Bear"), t.on_field("Hero"));
    tempt(&mut t, bear);
    t.cast_and_resolve(A, "Twin", &[Target::Object(bear)]);
    let both = t.all_on_field("Bear");
    assert_eq!(both.len(), 2);
    let copy = *both.iter().find(|id| **id != bear).unwrap();
    assert!(legendary(&t, bear) && !legendary(&t, copy));

    t.cast_and_resolve(A, "Double", &[Target::Object(hero)]);
    let double = *t.all_on_field("Hero").iter().find(|id| **id != hero).unwrap();
    assert!(!legendary(&t, double));
    t.cast(A, "Whisper", &[]);
    t.resolve();
    t.submit(Choice::Object(double));
    // Now both are legendary, and one has to go.
    assert_eq!(t.asked(), "keep_legend");
    t.submit(Choice::Object(hero));
    t.resolve_all();
    assert_eq!(t.all_on_field("Hero"), [hero]);
    assert_eq!(status(&t, A).ring_bearer, None);
    assert!(!legendary(&t, bear));
}

/// Rule 701.54c: what the Ring gives is no ability of the creature. It stays
/// when the creature loses all abilities, and compares the power it has now.
#[test]
fn a_ring_bearer_without_abilities() {
    let mut t = game(vec![
        whisper(),
        gives("Blank", json!(["lose_all_abilities"]), "forever"),
        gives("Grow", json!([{"add_pt": [2, 2]}]), "end_of_turn"),
        creature("Hobbit", 1, 1),
        creature("Bear", 2, 2),
        creature("Giant", 4, 4),
    ])
    .hand(A, &["Whisper", "Blank", "Grow"])
    .field(A, &["Hobbit"])
    .field(B, &["Bear", "Giant"])
    .start();
    let hobbit = t.on_field("Hobbit");
    tempt(&mut t, hobbit);
    t.cast_and_resolve(A, "Blank", &[Target::Object(hobbit)]);
    assert!(legendary(&t, hobbit));
    t.attack(&["Hobbit"]);
    t.cast_and_resolve(A, "Grow", &[Target::Object(hobbit)]);
    t.go_to_blockers();
    let blocker = |c: &Choice| match c {
        Choice::Block { blocker, .. } => Some(*blocker),
        _ => None,
    };
    let can: Vec<ObjectId> = t.options().iter().filter_map(blocker).collect();
    assert_eq!(can, [t.on_field("Bear")]);
}

/// Rules 701.54a, 400.7: a creature that dies and comes back is no Ring-bearer.
#[test]
fn a_ring_bearer_that_comes_back() {
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"destroy": {"each": {"type": "creature"}}}, {"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![whisper(), raise, kill(), creature("Hobbit", 1, 1)])
        .hand(A, &["Whisper", "Kill", "Raise"])
        .field(A, &["Hobbit"])
        .start();
    let hobbit = t.on_field("Hobbit");
    tempt(&mut t, hobbit);
    t.cast_and_resolve(A, "Kill", &[Target::Object(hobbit)]);
    let card = t.game.player(A).graveyard.iter().copied();
    let card = card.into_iter().find(|c| t.game.name(*c) == "Hobbit").unwrap();
    t.cast_and_resolve(A, "Raise", &[Target::Object(card)]);
    assert!(t.lives("Hobbit") && !legendary(&t, t.on_field("Hobbit")));
    assert_eq!(status(&t, A).ring_bearer, None);
}

/// Rules 701.54a, 701.54e: a stolen Ring-bearer is nobody's. Its new controller
/// needs a Ring of their own, and then it is theirs alone.
#[test]
fn a_stolen_ring_bearer() {
    let mut t = game(vec![whisper(), steal(), creature("Hobbit", 1, 1)])
        .hand(A, &["Whisper", "Whisper", "Steal"])
        .hand(B, &["Whisper", "Steal"])
        .field(A, &["Hobbit"])
        .start();
    let hobbit = t.on_field("Hobbit");
    tempt(&mut t, hobbit);
    tempt(&mut t, hobbit);
    t.cast_and_resolve(B, "Steal", &[Target::Object(hobbit)]);
    assert!(!legendary(&t, hobbit));
    tempt(&mut t, hobbit);
    assert!(legendary(&t, hobbit));
    assert_eq!(
        (status(&t, A).ring_bearer, status(&t, B).ring_bearer),
        (None, Some(hobbit))
    );
    // B was tempted once, so attacking draws nothing for anybody.
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(Target::Player(A), &["Hobbit"]);
    assert!(t.game.stack().is_empty());
    // Back to A it is not A's Ring-bearer again.
    t.cast_and_resolve(A, "Steal", &[Target::Object(hobbit)]);
    assert!(!legendary(&t, hobbit));
}

/// Rule 701.54a: a Ring-bearer that is no creature for a while stays one.
#[test]
fn a_vehicle_bears_the_ring() {
    let cart = card(
        "Cart",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 3, "toughness": 3, "keywords": [{"crew": 1}]}),
    );
    let mut t = game(vec![whisper(), cart, creature("Pilot", 1, 1)])
        .hand(A, &["Whisper", "Whisper"])
        .field(A, &["Cart", "Pilot"])
        .start();
    let cart = t.on_field("Cart");
    let crew = |t: &mut Table| {
        t.give_priority(A);
        let c = t.activations("Cart")[0].clone();
        t.submit(c);
        t.whatever();
        t.resolve_all();
        assert!(t.now("Cart").is_creature());
    };
    crew(&mut t);
    tempt(&mut t, cart);
    tempt(&mut t, cart);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.now("Cart").is_creature() && legendary(&t, cart));
    crew(&mut t);
    t.attack(&["Cart"]);
    assert_eq!(t.game.stack().len(), 1, "it draws and discards");
}

// ---- Rad counters ----

fn glow(count: u32) -> Json {
    instant(
        "Glow",
        &[json!({"player": "any"})],
        json!([{"get_counters": {"who": {"target": 0}, "kind": "rad", "count": count}}]),
    )
}
fn rad(t: &Table, p: PlayerId) -> u32 {
    t.game.player(p).counters.get("rad").copied().unwrap_or(0)
}

/// Rules 729.1, 701.17c: milled cards count wherever they go, as long as
/// everybody can see them there.
#[test]
fn radiation_and_exile_instead() {
    let void = enchantment("Void", json!([{"instead_of_graveyard": {"what": "any"}}]));
    let mut t = game(vec![glow(3), void, creature("Bear", 2, 2)])
        .hand(A, &["Glow"])
        .field(A, &["Void"])
        .on_top(B, &["Pebble", "Bear", "Pebble", "Bear"])
        .start();
    t.cast_and_resolve(A, "Glow", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.game.player(B).graveyard.len(), t.life(B), rad(&t, B)), (0, 18, 1));
}

/// Rules 729.1, 603.4, 701.17b: it triggers only with counters and asks again
/// as it resolves. A short library mills what it has, and that is no loss yet.
#[test]
fn radiation_checks_twice() {
    let cure = does("Cure", json!([{"lose_counters": {"kind": "rad"}}]));
    let grow = does("Grow", json!(["proliferate"]));
    let mut t = game(vec![glow(1), cure, grow, creature("Bear", 2, 2)])
        .library_size(A, 1)
        .on_top(A, &["Pebble", "Bear", "Bear", "Bear"])
        .hand(A, &["Glow", "Glow", "Cure", "Grow"])
        .start();
    // Counters that come during the main phase wait for the next turn.
    t.cast_and_resolve(A, "Glow", &[Target::Player(A)]);
    assert!(t.game.stack().is_empty());
    t.to(Step::PostcombatMain);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.game.stack().len(), 1);
    t.cast(A, "Cure", &[]);
    t.resolve();
    t.resolve_all();
    assert_eq!((t.life(A), rad(&t, A), t.game.player(A).library.len()), (20, 0, 4));
    // In the upkeep they are in time, and proliferate adds to them.
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!(t.game.player(A).library.len(), 4);
    t.cast_and_resolve(A, "Glow", &[Target::Player(A)]);
    t.cast(A, "Grow", &[]);
    t.resolve();
    while t.asked() == "proliferate" {
        let me = Choice::Target(Target::Player(A));
        let next = if t.options().contains(&me) { me } else { Choice::Done };
        t.submit(next);
    }
    assert_eq!(rad(&t, A), 2);
}

/// Rule 701.17b: more counters than cards.
#[test]
fn radiation_and_a_short_library() {
    let mut t = game(vec![glow(5), creature("Bear", 2, 2)])
        .library_size(B, 0)
        .on_top(B, &["Pebble", "Bear", "Bear"])
        .hand(A, &["Glow"])
        .start();
    t.cast_and_resolve(A, "Glow", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.life(B), rad(&t, B), t.game.player(B).graveyard.len()), (18, 3, 2));
    assert!(t.game.result().is_none());
}

/// Rules 729.1, 505.1a: only the first main phase is a precombat main phase.
#[test]
fn radiation_only_once_a_turn() {
    let again = does("Again", json!([{"extra_phases": ["combat", "main"]}]));
    let mut t = game(vec![glow(1), again])
        .hand(B, &["Again"])
        .hand(A, &["Glow"])
        .start();
    t.cast_and_resolve(A, "Glow", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.resolve_all();
    let milled = |t: &Table| t.game.player(B).graveyard.len();
    assert_eq!(milled(&t), 1);
    t.cast_and_resolve(B, "Again", &[]);
    t.go_to_turn(3, Step::Upkeep);
    // The counter is still there, for it was a land. Again is in the graveyard.
    assert_eq!((milled(&t), rad(&t, B)), (2, 1));
}

// ---- The city's blessing ----

fn blessed(t: &Table, p: PlayerId) -> bool {
    t.game.player(p).has_title(Title::CitysBlessing)
}
/// An enchantment with ascend and more.
fn city(abilities: Json) -> Json {
    with(enchantment("City", abilities), json!({"keywords": ["ascend"]}))
}
fn with_blessing(gives: Json) -> Json {
    json!({"static": {"affects": "this", "if": {"has_title": {"title": "citys_blessing"}}, "gives": gives}})
}

/// These and `n` more permanents.
fn among<'a>(names: &[&'a str], n: usize) -> Vec<&'a str> {
    let more = std::iter::repeat_n("Pebble", n);
    names.iter().copied().chain(more).collect()
}

/// Rules 702.131b, 704.3: the tenth permanent is enough even if it dies at once,
/// or if the legend rule takes one away.
#[test]
fn ten_permanents_for_a_moment() {
    let mut t = game(vec![city(json!([])), creature("Spirit", 1, 0)])
        .hand(A, &["Spirit"])
        .field(A, &among(&["City"], 8))
        .start();
    t.cast_and_resolve(A, "Spirit", &[]);
    assert!(t.in_graveyard(A, "Spirit") && blessed(&t, A));

    let hero = with(creature("Hero", 3, 3), json!({"supertypes": ["legendary"]}));
    let mut t = game(vec![city(json!([])), hero])
        .hand(A, &["Hero"])
        .field(A, &among(&["City", "Hero"], 7))
        .start();
    t.cast(A, "Hero", &[]);
    t.resolve();
    assert_eq!(t.asked(), "keep_legend");
    t.whatever();
    assert!(blessed(&t, A) && t.all_on_field("Hero").len() == 1);
}

/// Rule 702.131d: with the tenth permanent the blessing is there before the game
/// looks for abilities that trigger, so an ability that needs it sees it enter.
#[test]
#[ignore = "engine: the blessing comes after the triggers were collected"]
fn the_blessing_comes_before_the_triggers() {
    let party = trigger(json!({"enters": {"type": "creature"}}), json!([gain(1)]));
    let city = city(json!([with_blessing(json!([{ "add_ability": party }]))]));
    let mut t = game(vec![city, creature("Bear", 2, 2)])
        .hand(A, &["Bear"])
        .field(A, &among(&["City"], 8))
        .start();
    t.cast(A, "Bear", &[]);
    t.resolve();
    assert!(blessed(&t, A));
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 702.131b: "any time" also means in the middle of a spell.
#[test]
#[ignore = "engine: the blessing waits until the spell has resolved"]
fn ten_permanents_in_the_middle_of_a_spell() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let rite = does(
        "Rite",
        json!([
            {"create_token": {"token": "Imp", "count": 9}},
            {"if": {"is": {"has_title": {"title": "citys_blessing"}}, "then": [gain(1)]}},
            {"destroy": {"each": {"type": "creature"}}}
        ]),
    );
    let mut t = game(vec![city(json!([])), imp, rite])
        .hand(A, &["Rite"])
        .field(A, &["City"])
        .start();
    t.cast_and_resolve(A, "Rite", &[]);
    assert!(blessed(&t, A));
    assert_eq!(t.life(A), 21);
}

/// Rules 702.131b, 613.1f: each player needs a permanent with ascend of their
/// own, and it has to have the ability.
#[test]
fn ascend_changes_sides() {
    let take = instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let hush = enchantment(
        "Hush",
        json!([{"static": {"affects": {"not": "this"}, "gives": ["lose_all_abilities"]}}]),
    );
    for quiet in [true, false] {
        let mut t = game(vec![city(json!([])), take.clone(), hush.clone()])
            .hand(B, &["Hush", "Take"])
            .field(A, &["City"])
            .field(B, &["Pebble"; 9])
            .start();
        if quiet {
            t.go_to_turn(2, Step::PrecombatMain);
            t.cast_and_resolve(B, "Hush", &[]);
        }
        assert!(!blessed(&t, A) && !blessed(&t, B));
        let city = t.target("City");
        t.cast_and_resolve(B, "Take", &[city]);
        assert_eq!((blessed(&t, A), blessed(&t, B)), (false, !quiet));
    }
}

// ---- Speed ----

fn racer() -> Json {
    keywords(creature("Racer", 1, 1), &["start_your_engines"])
}
fn drain() -> Json {
    does("Drain", json!([{"lose_life": {"who": "each_opponent", "amount": 1}}]))
}
fn speed(t: &Table, p: PlayerId) -> u32 {
    status(t, p).speed
}

/// Rules 702.179d, 603.2: it triggers once each turn, even if it was countered.
#[test]
fn countering_the_speed_trigger() {
    let mut t = game(vec![racer(), drain(), stifle()])
        .hand(A, &["Drain", "Drain", "Drain"])
        .hand(B, &["Stifle"])
        .field(A, &["Racer"])
        .start();
    assert_eq!(speed(&t, A), 1);
    t.cast(A, "Drain", &[]);
    t.resolve();
    let ability = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "Stifle", &[ability]);
    t.cast(A, "Drain", &[]);
    t.resolve();
    assert_eq!((t.game.stack().len(), speed(&t, A)), (0, 1));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(speed(&t, A), 2);
}

/// Rules 702.179d, 119.4, 119.5: paying life and a lower life total are losing
/// life too. It has to be an opponent and your turn.
#[test]
fn ways_to_lose_life() {
    let well = enchantment(
        "Well",
        json!([{"activated": {"cost": [{"pay_life": 2}], "do": {"effects": [{"draw": {}}]}}}]),
    );
    let set = does("Level", json!([{"set_life": {"who": "each_player", "to": 10}}]));
    let swap = does("Swap", json!([{"exchange_life": ["you", "each_opponent"]}]));
    let mut t = game(vec![racer(), well, set, swap])
        .life(A, 15)
        .hand(A, &["Level", "Swap"])
        .field(A, &["Racer"])
        .field(B, &["Well"])
        .start();
    t.activate(B, "Well", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), speed(&t, A)), (18, 2));
    // Not in B's turn.
    t.go_to_turn(2, Step::PrecombatMain);
    t.activate(B, "Well", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), speed(&t, A)), (16, 2));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Swap", &[]);
    assert_eq!((t.life(A), t.life(B), speed(&t, A)), (16, 15, 3));
    t.go_to_turn(5, Step::PrecombatMain);
    t.cast_and_resolve(A, "Level", &[]);
    assert_eq!((t.life(B), speed(&t, A)), (10, 4));
}

/// Rule 702.179d: combat damage to several opponents at once is one trigger, and
/// a second strike in the same turn is none. The Ring's last ability makes them
/// lose life again, and that is none either.
#[test]
fn striking_several_opponents() {
    let duelist = keywords(creature("Duelist", 1, 1), &["double_strike"]);
    let mut t = game(vec![racer(), duelist, whisper()])
        .players(3)
        .hand(A, &["Whisper"; 4])
        .field(A, &["Racer", "Duelist"])
        .start();
    let racer = t.on_field("Racer");
    (0..4).for_each(|_| tempt(&mut t, racer));
    t.go_to_attackers();
    let duelist = t.on_field("Duelist");
    t.submit(Choice::Attack {
        attacker: racer,
        defender: Target::Player(C),
    });
    t.submit(Choice::Attack {
        attacker: duelist,
        defender: Target::Player(B),
    });
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
    t.to(Step::PostcombatMain);
    assert_eq!(speed(&t, A), 2);
    assert_eq!((t.life(B), t.life(C)), (20 - 2 - 3, 20 - 1 - 3));
}

/// Rules 702.179c, 702.179d: speed belongs to the player. An effect can start
/// it, it stays without the permanent, and the ability comes along.
#[test]
fn speed_without_an_engine() {
    let up = does("Push", json!([{"speed_up": "you"}]));
    let mut t = game(vec![up, drain()])
        .hand(A, &["Push", "Drain"])
        .hand(B, &["Drain"])
        .start();
    t.cast_and_resolve(A, "Push", &[]);
    assert_eq!(speed(&t, A), 1);
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(speed(&t, A), 2);
    // B has no speed, so nothing happens in B's turn.
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Drain", &[]);
    assert_eq!((speed(&t, A), speed(&t, B)), (2, 0));

    let mut t = game(vec![racer(), drain(), kill(), steal()])
        .hand(A, &["Drain"])
        .hand(B, &["Drain", "Steal", "Kill"])
        .field(A, &["Racer"])
        .start();
    let racer = t.target("Racer");
    t.cast_and_resolve(B, "Steal", &[racer]);
    assert_eq!((speed(&t, A), speed(&t, B)), (1, 1));
    t.cast_and_resolve(B, "Kill", &[racer]);
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!((speed(&t, A), speed(&t, B)), (2, 1));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Drain", &[]);
    assert_eq!((speed(&t, A), speed(&t, B)), (2, 2));
}
/// Rules 702.179d, 603.4: at 4 nothing triggers any more. An extra turn is
/// another turn.
#[test]
fn full_speed() {
    let up = does("Push", json!([{"speed_up": "you"}]));
    let again = does("Again", json!([{"extra_turn": "you"}]));
    let mut t = game(vec![racer(), up, drain(), again])
        .hand(A, &["Push", "Again", "Again", "Drain", "Drain", "Drain", "Drain"])
        .field(A, &["Racer"])
        .start();
    t.cast_and_resolve(A, "Again", &[]);
    t.cast_and_resolve(A, "Drain", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.active_player(), A);
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(speed(&t, A), 3);
    t.cast_and_resolve(A, "Again", &[]);
    t.go_to_turn(3, Step::Upkeep);
    // It triggers with 3, and with 4 it does nothing as it resolves.
    t.cast(A, "Drain", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.cast(A, "Push", &[]);
    t.resolve();
    assert_eq!(speed(&t, A), 4);
    t.resolve_all();
    assert_eq!(speed(&t, A), 4);
    t.go_to_turn(5, Step::Upkeep);
    t.cast(A, "Drain", &[]);
    t.resolve();
    assert!(t.game.stack().is_empty());
}

// ---- Everything at once ----

/// Must be true whenever somebody has priority.
fn check_titles(g: &Game, before: &mut [bool; 3]) {
    let living = || g.players().iter().filter(|p| !p.lost);
    let there = |p: &Player, name: &str| p.command.iter().any(|id| g.name(*id) == name);
    for (i, (title, card)) in [(Title::Monarch, "The Monarch"), (Title::Initiative, "The Initiative")]
        .into_iter()
        .enumerate()
    {
        // Rules 726.3, 726.4: once there is one, there always is exactly one.
        let n = living().filter(|p| p.has_title(title)).count();
        assert!(n == 1 || n == 0 && !before[i], "{n} have {title:?}");
        before[i] = n == 1;
        assert!(living().all(|p| p.has_title(title) == there(p, card)));
    }
    // Rule 732.1: never neither again.
    assert!(g.time().is_some() || !before[2]);
    before[2] = g.time().is_some();

    for p in living() {
        let mine = |id: &&ObjectId| g.characteristics(**id).unwrap().controller == p.id;
        let mine: Vec<ObjectId> = g.battlefield().iter().filter(mine).copied().collect();
        let has = |k: Keyword| mine.iter().any(|id| g.characteristics(*id).unwrap().has(&k));
        let s = &p.status;
        if let Some(id) = s.ring_bearer {
            assert!(mine.contains(&id) && s.temptations > 0);
            let c = g.characteristics(id).unwrap();
            assert!(c.supertypes.contains(&Supertype::Legendary));
        }
        assert_eq!(there(p, "The Ring"), s.temptations > 0);
        assert!(s.speed <= 4 && (s.speed > 0 || !has(Keyword::StartYourEngines)));
        assert!(p.has_title(Title::CitysBlessing) || mine.len() < 10 || !has(Keyword::Ascend));
        assert!(there(p, "Radiation") || p.counters.get("rad").is_none_or(|n| *n == 0));
        if let Some((id, room)) = s.dungeon {
            let last = g.view(p.id).players[p.id.0 as usize]
                .room
                .as_ref()
                .unwrap()
                .next
                .is_empty();
            assert!(p.command.contains(&id));
            assert!(!last || g.stack().iter().any(|i| i.source == id), "room {room}");
        }
    }
    for id in g.battlefield() {
        let (o, c) = (g.object(*id).unwrap(), g.characteristics(*id).unwrap());
        // Copies with only one face cannot turn over.
        let two = !o.token && !g.db().card(o.card.front()).faces.is_empty();
        let late = match g.time() {
            Some(DayTime::Night) => c.has(&Keyword::Daybound),
            Some(DayTime::Day) => c.has(&Keyword::Nightbound),
            None => c.has(&Keyword::Daybound) || c.has(&Keyword::Nightbound),
        };
        assert!(!(late && two), "{} at {:?}", c.name, g.time());
    }
}

/// Rules 309, 701.54, 702.131, 702.145, 702.179, 726, 727, 729, 732: random games
/// in which all of this happens all the time, and players leave.
#[test]
fn random_games_with_titles() {
    let hit = instant(
        "Hit",
        &[json!("any_target")],
        json!([{"damage": {"amount": 4, "to": {"target": 0}}}]),
    );
    let crypt = dungeon(
        "Crypt",
        json!([
            room("Stairs", &[1, 2], json!({"lose_life": {"who": "each_opponent", "amount": 1}})),
            room("Well", &[3], json!({"draw": {}})),
            {"name": "Pit", "next": [3], "do": {"targets": [{"what": a_creature()}], "effects": [{"destroy": {"target": 0}}]}},
            room("Tomb", &[], json!({"the_ring_tempts": "you"})),
        ]),
    );
    let wolf = json!({"name": "Wolf", "colors": ["G"], "types": ["creature"], "power": 4, "toughness": 4,
        "keywords": ["nightbound", "trample"]});
    let villager = with(
        creature("Villager", 2, 2),
        json!({"keywords": ["daybound"], "layout": "transform", "faces": [wolf]}),
    );
    let clone = with(
        creature("Clone", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let cards = vec![
        grant("Crown", "monarch"),
        grant("Dash", "initiative"),
        explore(),
        tower(),
        crypt,
        cave(),
        whisper(),
        glow(2),
        drain(),
        racer(),
        villager,
        clone,
        hit,
        stifle(),
        steal(),
        with(
            city(json!([])),
            json!({"types": ["enchantment", "creature"], "power": 1, "toughness": 3}),
        ),
        gives("Blank", json!(["lose_all_abilities"]), "end_of_turn"),
        gives(
            "Borrow",
            json!(["gain_control", {"add_keyword": "haste"}]),
            "end_of_turn",
        ),
        on_creature("Twin", json!({"create_copy": {"of": {"target": 0}}})),
        does("Dusk", json!([{"set_time": "night"}])),
        does("Dawn", json!([{"set_time": "day"}])),
        does("Grow", json!(["proliferate"])),
        does("Again", json!([{"extra_turn": "you"}])),
        does(
            "Rally",
            json!([{"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"add_pt": [1, 0]}, {"add_keyword": "double_strike"}]}}]),
        ),
        keywords(creature("Rider", 3, 2), &["haste", "infect"]),
    ];
    let names: Vec<String> = cards
        .iter()
        .filter(|c| c["types"] != json!(["dungeon"]))
        .map(|c| c["name"].as_str().unwrap().into())
        .collect();
    let games = std::env::var("TITLE_GAMES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(20);
    let first = std::env::var("TITLE_SEED")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let mut happened = std::collections::BTreeMap::new();
    for seed in first..first + games {
        eprintln!("game {seed}"); // Shown if it fails.
        let mut rng = Rng::new(seed);
        let players = 2 + rng.below(3);
        let mut setup = game(cards.clone()).players(players);
        for p in &[A, B, C, D][..players] {
            let mut library: Vec<String> = names.iter().flat_map(|n| [n.clone(), n.clone()]).collect();
            library.extend(vec!["Pebble".into(); 12]);
            rng.shuffle(&mut library);
            let hand = library.split_off(library.len() - 7);
            let field = library.split_off(library.len() - 5);
            let permanent = |n: &String| ["Pebble", "Racer", "Villager", "City", "Rider"].contains(&n.as_str());
            let seat = setup.seat(*p);
            seat.battlefield = field.into_iter().filter(permanent).collect();
            (seat.library, seat.hand) = (library, hand);
        }
        let mut t = setup.start();
        let mut before = [false; 3];
        for _ in 0..6000 {
            let Some(d) = t.game.decision() else { break };
            if d.kind == DecisionKind::Priority {
                check_titles(&t.game, &mut before);
            }
            let n = d.options.len();
            if rng.below(2000) == 0 {
                let p = [A, B, C, D][rng.below(players)];
                if !t.game.player(p).lost {
                    t.leave(p);
                    continue;
                }
            }
            t.submit(t.options()[rng.below(n)].clone());
        }
        for e in &t.log {
            let name = format!("{e:?}");
            let name = name.split([' ', '{', '(']).next().unwrap().to_string();
            *happened.entry(name).or_insert(0) += 1;
        }
    }
    for event in [
        "TitleGained",
        "RingTempted",
        "Ventured",
        "DungeonCompleted",
        "SpeedChanged",
        "TimeChanged",
    ] {
        assert!(happened.get(event).is_some_and(|n| *n > games), "{event}: {happened:?}");
    }
}
