//! What the rooms of the dungeons do (rules 309 and 701.49).

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);
const LOST_MINE: &str = "Lost Mine of Phandelver";
const MAD_MAGE: &str = "Dungeon of the Mad Mage";
const TOMB: &str = "Tomb of Annihilation";

const SEEKERS: [&str; 9] = ["Veteran Dungeoneer"; 9];

/// A ventures with a Veteran Dungeoneer, into this dungeon or room if there is
/// a choice. The room's ability is on the stack then, or asks for a target.
fn into(t: &mut Table, place: &str) {
    t.cast(A, "Veteran Dungeoneer", &[]);
    t.resolve();
    t.resolve();
    if t.asked() != "choose_target" && !t.has_priority() {
        pick(t, place);
    }
}

fn through(t: &mut Table, places: &[&str]) {
    for p in places {
        into(t, p);
        finish(t, true);
    }
}

fn where_now(t: &Table, p: PlayerId) -> Option<(String, String)> {
    let (id, room) = t.game.player(p).status.dungeon?;
    let card = t.game.db().card(t.game.object(id)?.card);
    Some((card.name.clone(), card.rooms[room].name.clone()))
}

fn completed(t: &Table, p: PlayerId) -> Vec<String> {
    let all = &t.game.player(p).status.completed;
    all.iter().map(|id| t.game.db().card(*id).name.clone()).collect()
}

fn table(a: &[&str], b: &[&str], hand: &[&str]) -> Table {
    let hand: Vec<&str> = SEEKERS.iter().chain(hand).copied().collect();
    let s = setup((a, &hand), (b, &[])).library_size(A, 40);
    let lands = ["Plains"; 30];
    let field: Vec<&str> = a.iter().chain(&lands).copied().collect();
    let extra = ["Island", "Swamp", "Mountain", "Forest"].repeat(3);
    let field: Vec<&str> = field.into_iter().chain(extra).collect();
    s.field(A, &field).start()
}

/// Left and right on the way down, and the last room completes it (rules
/// 309.5a, 309.6).
#[test]
fn the_lost_mine() {
    let mut t = table(&["Memnite"], &["Hill Giant"], &["Lightning Bolt"]);
    into(&mut t, LOST_MINE);
    assert_eq!(where_now(&t, A).unwrap().1, "Cave Entrance");
    finish(&mut t, true);
    into(&mut t, "Mine Tunnels");
    finish(&mut t, true);
    assert!(t.lives("Treasure"));
    into(&mut t, "Fungi Cavern");
    let giant = t.target("Hill Giant");
    t.submit(Choice::Target(giant));
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (-1, 3));
    let hand = t.hand_size(A);
    into(&mut t, "");
    assert_eq!(completed(&t, A), Vec::<String>::new());
    t.resolve_all();
    assert_eq!((t.hand_size(A), completed(&t, A)), (hand, vec![LOST_MINE.to_string()]));
    assert_eq!(where_now(&t, A), None);
    // "Until your next turn".
    t.go_to_turn(2, Step::End);
    assert_eq!(t.pt("Hill Giant").0, -1);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.pt("Hill Giant").0, 3);
}

/// The other rooms of it.
#[test]
fn the_other_side_of_the_mine() {
    let mut t = table(&["Memnite"], &[], &[]);
    through(&mut t, &[LOST_MINE, "Goblin Lair"]);
    assert_eq!(t.now("Goblin").colors, [Color::R].into());
    into(&mut t, "Storeroom");
    let memnite = t.target("Memnite");
    t.submit(Choice::Target(memnite));
    t.resolve_all();
    assert_eq!(t.pt("Memnite"), (2, 2));
    through(&mut t, &["", LOST_MINE, "Goblin Lair", "Dark Pool"]);
    assert_eq!((t.life(A), t.life(B)), (21, 19));
}

/// Twisted Caverns: it can't attack until your next turn.
#[test]
fn twisted_caverns() {
    let mut t = table(&[], &["Hill Giant"], &[]);
    through(&mut t, &[MAD_MAGE, ""]);
    assert_eq!(t.life(A), 21);
    into(&mut t, "Twisted Caverns");
    let giant = t.target("Hill Giant");
    t.submit(Choice::Target(giant));
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(A), 21);
}

/// Two exiled cards that can be played for as long as they are there, at their
/// cost and at the usual times; a land is the one land of the turn.
#[test]
fn runestone_caverns() {
    let mut s = setup_and((&[], &SEEKERS), (&[], &[]), &["Goblin Piker", "Forest"]).library_size(A, 30);
    s = s.field(A, &[&["Plains"; 30][..], &["Mountain"; 4][..]].concat());
    let mut t = s
        .on_top(A, &["Pebble", "Pebble", "Pebble", "Goblin Piker", "Forest", "Pebble"])
        .start();
    through(&mut t, &[MAD_MAGE, "", "Goblin Bazaar", ""]);
    into(&mut t, "Runestone Caverns");
    t.resolve_all();
    assert!(says(&t, "Cast Goblin Piker") && says(&t, "Play Forest"));
    through(&mut t, &[""]);
    pick(&mut t, "Play Forest");
    assert_eq!(mine(&t, A, "Forest"), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.castable("Goblin Piker"));
    t.go_to_turn(3, Step::PrecombatMain);
    cast_from_anywhere(&mut t, "Goblin Piker");
    finish(&mut t, true);
    assert!(t.lives("Goblin Piker"));
}

/// Three cards are drawn and shown, and one of them may be cast for nothing,
/// then and there (ruling).
#[test]
fn mad_wizards_lair() {
    let pebbles = ["Pebble"; 6];
    let top = [&pebbles[..], &["Divination", "Hill Giant", "Forest"]].concat();
    let s = setup_and((&[], &SEEKERS), (&[], &[]), &["Divination", "Hill Giant"]).library_size(A, 30);
    let mut t = s.field(A, &["Plains"; 30]).on_top(A, &top).start();
    through(&mut t, &[MAD_MAGE, "", "Goblin Bazaar", "", "Muiral's Graveyard", ""]);
    assert_eq!(t.all_on_field("Skeleton").len(), 2);
    into(&mut t, "");
    t.resolve();
    let all = offered(&t).concat();
    assert!(
        all.contains("Divination") && all.contains("Hill Giant") && !all.contains("Forest"),
        "{all}"
    );
    pick(&mut t, "Divination");
    assert_eq!(completed(&t, A), [MAD_MAGE]);
    let hand = t.hand_size(A);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 2);
    assert!(t.holds(A, "Hill Giant") && !t.castable("Hill Giant"));
}

/// Everybody is asked in turn order, and who can't discard loses life.
#[test]
fn the_tomb() {
    let mut t = table(&["Memnite"], &["Hill Giant"], &["Shock"]);
    through(&mut t, &[TOMB]);
    assert_eq!((t.life(A), t.life(B)), (19, 19));
    into(&mut t, "Veils of Fear");
    t.resolve();
    t.no();
    assert_eq!((t.life(A), t.life(B)), (17, 17));
    into(&mut t, "");
    t.resolve();
    t.yes();
    t.submit(Choice::Object(t.on_field("Memnite")));
    assert_eq!((t.asked_player(), t.asked()), (B, "may_pay".into()));
    t.yes();
    choose(&mut t, "Hill Giant");
    assert!(!t.lives("Memnite") && !t.lives("Hill Giant"));
    assert_eq!((t.life(A), t.life(B)), (17, 17));
}

/// Rule 101.4: the players choose one after the other, and then all of it
/// happens at the same time. So the Blood Artist sees the Giant die, too.
#[test]
fn sandfall_cell_at_the_same_time() {
    let mut t = table(&["Blood Artist"], &["Hill Giant"], &[]);
    through(&mut t, &[TOMB, "Veils of Fear"]);
    into(&mut t, "");
    t.resolve();
    t.yes();
    choose(&mut t, "Blood Artist");
    t.yes();
    choose(&mut t, "Hill Giant");
    let life = (t.life(A), t.life(B));
    while !t.game.stack().is_empty() || !t.has_priority() {
        let c = match t.options() {
            _ if t.has_priority() => Choice::Pass,
            all if all.contains(&Choice::Target(YOU)) => Choice::Target(YOU),
            all => all[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!((t.life(A), t.life(B)), (life.0 + 2, life.1 - 2));
}

/// As much as is possible of it (rule 101.3).
#[test]
fn the_oubliette() {
    let mut t = table(&["Memnite"], &["Hill Giant"], &["Shock"]);
    through(&mut t, &[TOMB]);
    into(&mut t, "Oubliette");
    let before = t.game.battlefield().len();
    t.resolve();
    for name in ["Shock", "Memnite", "Plains"] {
        let c = named(&t, name);
        t.submit(c);
    }
    assert_eq!((t.game.battlefield().len(), t.has_priority()), (before - 2, true));
    through(&mut t, &[""]);
    let c = t.now("The Atropal");
    assert!(c.has(&Keyword::Deathtouch) && c.supertypes.contains(&Supertype::Legendary));
    assert_eq!(
        (c.power, c.toughness, completed(&t, A)),
        (Some(4), Some(4), vec![TOMB.to_string()])
    );
}

/// Without having completed the Tomb it goes back and ventures. After that it
/// stays (ruling).
#[test]
fn acererak() {
    let mut t = table(&[], &[], &["Acererak the Archlich"]);
    t.cast(A, "Acererak the Archlich", &[]);
    t.resolve();
    t.resolve();
    pick(&mut t, TOMB);
    finish(&mut t, true);
    assert!(t.holds(A, "Acererak the Archlich"));
    through(&mut t, &["Oubliette", ""]);
    assert_eq!(completed(&t, A), [TOMB]);
    t.cast_and_resolve(A, "Acererak the Archlich", &[]);
    t.resolve_all();
    assert!(t.lives("Acererak the Archlich"));
    assert_eq!(where_now(&t, A), None);
}

/// Bonuses for a dungeon that was completed before they came (ruling).
#[test]
fn nadaar() {
    let mut t = table(&["Memnite"], &[], &["Nadaar, Selfless Paladin"]);
    through(&mut t, &[LOST_MINE, "Goblin Lair", "Dark Pool", ""]);
    assert_eq!(t.pt("Memnite"), (1, 1));
    t.cast_and_resolve(A, "Nadaar, Selfless Paladin", &[]);
    finish(&mut t, true);
    assert_eq!((t.pt("Memnite"), t.pt("Nadaar, Selfless Paladin")), ((2, 2), (3, 3)));
}

/// The initiative in the dungeon that one is in already, and the other way
/// round (rule 701.49d). One can't start the Undercity with an ordinary venture.
#[test]
fn the_initiative_and_an_ordinary_venture() {
    let mut t = table(&[], &[], &["Aarakocra Sneak"]);
    t.cast(A, "Veteran Dungeoneer", &[]);
    t.resolve();
    t.resolve();
    assert!(!says(&t, "Undercity") && says(&t, TOMB) && says(&t, MAD_MAGE));
    pick(&mut t, LOST_MINE);
    finish(&mut t, true);
    t.cast(A, "Aarakocra Sneak", &[]);
    for _ in 0..3 {
        t.resolve();
    }
    assert!(says(&t, "Goblin Lair"), "{:?}", offered(&t));
    pick(&mut t, "Goblin Lair");
    finish(&mut t, true);
    assert_eq!(where_now(&t, A).unwrap().0, LOST_MINE);
}

/// The Undercity: the trap, the arena and the throne.
#[test]
fn down_the_undercity() {
    let mut t = table(&["Memnite"], &["Hill Giant"], &["Aarakocra Sneak"]);
    t.cast_and_resolve(A, "Aarakocra Sneak", &[]);
    t.resolve_all();
    finish(&mut t, true);
    assert_eq!(
        where_now(&t, A).unwrap(),
        ("Undercity".into(), "Secret Entrance".into())
    );
    into(&mut t, "Forge");
    let memnite = t.target("Memnite");
    t.submit(Choice::Target(memnite));
    t.resolve_all();
    assert_eq!(t.pt("Memnite"), (3, 3));
    into(&mut t, "Trap!");
    t.submit(Choice::Target(YOU));
    t.resolve_all();
    assert_eq!(t.life(B), 15);
    let hand = t.hand_size(A);
    through(&mut t, &[""]);
    assert_eq!((where_now(&t, A).unwrap().1, t.hand_size(A)), ("Archives".into(), hand));
}

/// Arena: the creature is goaded (rule 701.15).
#[test]
fn the_arena() {
    let mut t = table(&["Memnite"], &["Hill Giant"], &["Aarakocra Sneak"]);
    t.cast_and_resolve(A, "Aarakocra Sneak", &[]);
    finish(&mut t, true);
    through(&mut t, &["Lost Well"]);
    into(&mut t, "Arena");
    let giant = t.target("Hill Giant");
    t.submit(Choice::Target(giant));
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
}

/// The ability of a room can be countered like any other. The marker is there
/// all the same.
#[test]
fn a_countered_room() {
    let mut t = table(&[], &[], &["Stifle", "Disallow"]);
    into(&mut t, MAD_MAGE);
    let room = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Stifle", &[room]);
    t.resolve_all();
    assert_eq!((t.life(A), where_now(&t, A).unwrap().1), (20, "Yawning Portal".into()));
}

/// Ten cards are shown, one creature card comes with three counters, and it has
/// hexproof until its player's next turn.
#[test]
fn the_throne() {
    let hand: Vec<&str> = [&SEEKERS[..], &["Aarakocra Sneak"]].concat();
    let s = setup_and((&[], &hand), (&["Hill Giant"], &["Shock", "Shock"]), &["Craw Wurm"]);
    let lands = [&["Plains"; 30][..], &["Island"; 2]].concat();
    let mut s = s.field(A, &lands).field(B, &["Mountain", "Mountain"]);
    s.seat(A).library = vec!["Craw Wurm".into(); 30];
    let mut t = s.start();
    t.cast_and_resolve(A, "Aarakocra Sneak", &[]);
    finish(&mut t, true);
    through(&mut t, &["Lost Well", "Stash", "", ""]);
    assert!(t.now("Skeleton").has(&Keyword::Menace));
    assert_eq!(completed(&t, A), ["Undercity"]);
    let wurm = t.target("Craw Wurm");
    assert_eq!(counters(&t, "Craw Wurm", "+1/+1"), 3);
    t.give_priority(B);
    t.submit(Choice::Cast(t.in_hand(B, "Shock")));
    assert!(!t.options().contains(&Choice::Target(wurm)));
    t.submit(Choice::Target(ME));
    finish(&mut t, true);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    t.give_priority(B);
    t.submit(Choice::Cast(t.in_hand(B, "Shock")));
    assert!(t.options().contains(&Choice::Target(wurm)));
}

/// Both players are in dungeons of their own, and each controls the abilities
/// of their rooms (rule 309.4c).
#[test]
fn a_dungeon_for_each() {
    let seeker = ["Veteran Dungeoneer"];
    let mut t = duel((&[], &seeker), (&[], &["Veteran Dungeoneer", "Shock"]));
    into(&mut t, MAD_MAGE);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Veteran Dungeoneer", &[]);
    t.resolve();
    t.resolve();
    pick(&mut t, TOMB);
    t.cast(B, "Shock", &[ME]);
    assert_eq!(t.game.stack()[0].controller, B);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21 - 1 - 2, 19));
    let rooms = (where_now(&t, A).unwrap().1, where_now(&t, B).unwrap().1);
    assert_eq!(rooms, ("Yawning Portal".into(), "Trapped Entry".into()));
}
