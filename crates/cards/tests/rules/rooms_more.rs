//! Real Rooms with other real cards: bans, copies, mana, convoke, what leaves together.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn doors(t: &Table) -> Vec<Choice> {
    let is = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::Unlock(_),
                ..
            }
        )
    };
    t.options().iter().filter(is).cloned().collect()
}
fn door_names(t: &Table) -> Vec<String> {
    let name = |c: &Choice| t.game.describe(c).trim_start_matches("Unlock ").to_string();
    doors(t).iter().map(name).collect()
}
fn unlock(t: &mut Table, door: &str) {
    let is = |c: &&Choice| t.game.describe(c).starts_with(&format!("Unlock {door}"));
    let c = doors(t).iter().find(is).unwrap_or_else(|| panic!("no {door}")).clone();
    t.submit(c);
}
fn pick(t: &mut Table, name: &str) {
    let is = |c: &&Choice| t.game.describe(c).contains(name);
    let none = || panic!("no {name}: {:?}", all(t));
    let c = t.options().iter().find(is).unwrap_or_else(none).clone();
    t.submit(c);
}
fn all(t: &Table) -> Vec<String> {
    t.options().iter().map(|c| t.game.describe(c)).collect()
}
fn rooms(t: &Table) -> Vec<ObjectId> {
    let is = |id: &ObjectId| t.game.characteristics(*id).unwrap().is_a("Room");
    t.game.battlefield().iter().copied().filter(is).collect()
}
fn name(t: &Table, id: ObjectId) -> &str {
    &t.game.characteristics(id).unwrap().name
}
/// Casts this half, and does whatever is asked.
fn open(t: &mut Table, door: &str) -> ObjectId {
    t.cast_by(A, door, "");
    t.whatever();
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    *rooms(t).iter().max().unwrap()
}
fn main_phase(s: Setup) -> Table {
    let mut t = s.library_size(A, 20).library_size(B, 20).start();
    t.to(Step::PrecombatMain);
    t
}
const FUNERAL: &str = "Funeral Room // Awakening Hall";
const POOL: &str = "Bottomless Pool // Locker Room";
const CRYPT: &str = "Defiled Crypt // Cadaver Lab";
const TUNNEL: &str = "Underwater Tunnel // Slimy Aquarium";
const LOUNGE: &str = "Smoky Lounge // Misty Salon";

/// It leaves with two creatures and sees both of them (ruling). Awakening Hall alone
/// doesn't care.
#[test]
fn a_funeral_for_all() {
    let mine = ["Hill Giant", "Grizzly Bears"];
    let mut t = main_phase(setup((&mine, &[FUNERAL, "Planar Cleansing"]), (&["Craw Wurm"], &[])));
    open(&mut t, "Funeral Room");
    t.cast_and_resolve(A, "Planar Cleansing", &[]);
    assert_eq!((t.life(A), t.life(B)), (22, 18));

    let more = [&mine[..], &["Plains"; 6]].concat();
    let mut t = main_phase(setup((&more, &[FUNERAL, "Planar Cleansing"]), (&[], &[])));
    open(&mut t, "Awakening Hall");
    t.cast_and_resolve(A, "Planar Cleansing", &[]);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
}

/// One of the two names is chosen (ruling). That half can't be cast, but its door can be
/// unlocked.
#[test]
fn a_forbidden_name() {
    let mut t = main_phase(setup((&[], &["Meddling Mage", POOL]), (&[], &[])));
    t.cast(A, "Meddling Mage", &[]);
    t.resolve();
    t.submit(Choice::Word("Locker Room".into()));
    t.resolve_all();
    let ways: Vec<String> = t.ways(POOL).into_iter().map(|w| w.0).collect();
    assert_eq!(ways, ["Bottomless Pool"]);
    let id = open(&mut t, "Bottomless Pool");
    unlock(&mut t, "Locker Room");
    t.whatever();
    assert_eq!(name(&t, id), POOL);
}

/// "Can't cast more than one spell each turn" is no reason against a door.
#[test]
fn one_spell_and_its_doors() {
    let mut t = main_phase(setup((&["Rule of Law"], &[TUNNEL, "Opt"]), (&[], &[])));
    open(&mut t, "Underwater Tunnel");
    assert!(!t.castable("Opt"));
    unlock(&mut t, "Slimy Aquarium");
    t.whatever();
    t.resolve_all();
    assert_eq!(rooms(&t).len(), 1);
    assert_eq!(name(&t, rooms(&t)[0]), TUNNEL);
}

/// All of them at once from the graveyard: locked.
#[test]
fn replenish() {
    let mut s = setup((&["Balemurk Leech"], &["Replenish", FUNERAL, POOL]), (&[], &[]));
    s.seat(A).hand = vec!["Replenish".into()];
    s.seat(A).graveyard = vec![FUNERAL.into(), POOL.into()];
    let mut t = main_phase(s);
    t.cast(A, "Replenish", &[]);
    t.resolve();
    assert_eq!(rooms(&t).len(), 2);
    assert!(rooms(&t).iter().all(|id| name(&t, *id).is_empty()));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 18, "two enchantments entered");
    let mut names = door_names(&t);
    names.sort();
    assert_eq!(names.len(), 4, "{names:?}");
    unlock(&mut t, "Bottomless Pool");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 18, "only one door of it");
}

/// Devotion of what is unlocked: {2}{R} and {1}{R} make five with a god and two others.
#[test]
fn devotion() {
    let studio = "Painter's Studio // Defaced Gallery";
    let god = "Purphoros, Bronze-Blooded";
    let mut t = main_phase(setup((&[god, "Hill Giant", "Hill Giant"], &[studio]), (&[], &[])));
    assert!(!t.now(god).is_creature());
    open(&mut t, "Painter's Studio");
    assert!(!t.now(god).is_creature());
    unlock(&mut t, "Defaced Gallery");
    t.whatever();
    assert!(t.now(god).is_creature());
}

/// Mana for Room spells and doors, and for nothing else.
#[test]
fn smoky_lounge() {
    let studio = "Painter's Studio // Defaced Gallery";
    let mut t = main_phase(
        real(&[LOUNGE, studio, "Shock"])
            .field(A, &["Mountain", "Mountain", "Mountain"])
            .hand(A, &[LOUNGE, studio, "Shock"]),
    );
    t.cast_by(A, "Smoky Lounge", "");
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 2);
    // Two red mana from it, and three Mountains.
    t.cast_by(A, "Defaced Gallery", "");
    t.until(|t| t.game.stack().is_empty() && t.asked() == "priority");
    assert_eq!(rooms(&t).len(), 2);
    let tapped = |t: &Table| {
        t.all_on_field("Mountain")
            .iter()
            .filter(|m| t.game.object(**m).unwrap().tapped)
            .count()
    };
    assert_eq!((t.game.player(A).mana.total(), tapped(&t)), (0, 0));
    unlock(&mut t, "Painter's Studio");
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t), 3);
}

/// X counts all unlocked doors of Rooms you control as it resolves, its own too.
#[test]
fn misty_salon() {
    let mut t = main_phase(setup((&[], &[LOUNGE, FUNERAL, "Naturalize"]), (&[], &[])));
    open(&mut t, "Funeral Room");
    let lounge = open(&mut t, "Smoky Lounge");
    unlock(&mut t, "Misty Salon");
    t.whatever();
    t.cast(A, "Naturalize", &[Target::Object(lounge)]);
    t.resolve_all();
    assert_eq!(t.pt("Spirit"), (1, 1), "the Room itself is gone");
}

/// Locked again in response: what triggered is on the stack, and it counts what is left.
#[test]
fn locked_in_response() {
    let mut t = main_phase(setup((&["Marina Vendrell"], &[LOUNGE, "Opt"]), (&[], &[])));
    let room = open(&mut t, "Smoky Lounge");
    unlock(&mut t, "Misty Salon");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Spirit"), (2, 2));
    t.activate(A, "Marina Vendrell", &[Target::Object(room)]);
    t.resolve();
    pick(&mut t, "Lock Misty Salon");
    assert_eq!(name(&t, room), "Smoky Lounge");
    assert_eq!(t.pt("Spirit"), (2, 2), "it was counted once");
    unlock(&mut t, "Misty Salon");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.all_on_field("Spirit").len(), 2);
}

/// One card for each player that was hit (ruling).
#[test]
fn locker_room() {
    let mut t = real(&[POOL, "Hill Giant", "Grizzly Bears", "Air Elemental"])
        .players(3)
        .field(A, &lands_and(&["Hill Giant", "Grizzly Bears", "Air Elemental"]))
        .hand(A, &[POOL])
        .library_size(A, 20)
        .start();
    t.to(Step::PrecombatMain);
    open(&mut t, "Locker Room");
    t.go_to_attackers();
    for (name, p) in [("Hill Giant", B), ("Grizzly Bears", C), ("Air Elemental", C)] {
        let (attacker, defender) = (t.on_field(name), Target::Player(p));
        t.submit(Choice::Attack { attacker, defender });
    }
    t.whatever();
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C), t.hand_size(A)), (17, 14, 2));
}

/// It takes the card that Cadaver Lab next to it returns, once each turn.
#[test]
fn defiled_crypt() {
    let mut s = setup((&["Hill Giant"], &[CRYPT, "Naturalize"]), (&[], &[]));
    s.seat(A).graveyard = vec!["Hill Giant".into()];
    let mut t = main_phase(s);
    open(&mut t, "Defiled Crypt");
    unlock(&mut t, "Cadaver Lab");
    t.until(|t| t.asked() == "choose_target" || t.game.stack().is_empty());
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Hill Giant"));
    let horror = t.on_field("Horror");
    assert!(t.game.characteristics(horror).unwrap().is(CardType::Enchantment));
}

/// Life for the mana value of the half that is cast (ruling), once each of your turns.
#[test]
fn access_maze() {
    let mut t = main_phase(setup(
        (&[], &["Cramped Vents // Access Maze", POOL, "Hill Giant", "Opt"]),
        (&["Hill Giant"], &[]),
    ));
    open(&mut t, "Access Maze");
    let for_life = |t: &Table| -> Vec<Choice> {
        let ways = t.game.view(A).casting;
        let paid = ways
            .iter()
            .filter(|w| t.game.name(w.object) == POOL && w.price.contains("life"));
        let this = |w: &CastOption, c: &Choice| matches!(c, Choice::CastAs { object, way, .. } if (*object, *way) == (w.object, w.way));
        let choice = |w| t.options().iter().find(|c| this(w, c)).unwrap().clone();
        paid.map(choice).collect()
    };
    let both = for_life(&t);
    assert_eq!(both.len(), 2);
    let tapped = |t: &Table| {
        t.game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().tapped)
            .count()
    };
    assert_eq!(tapped(&t), 7);
    t.submit(both[1].clone());
    t.whatever();
    t.resolve_all();
    assert_eq!(name(&t, *rooms(&t).iter().max().unwrap()), "Locker Room");
    assert_eq!((t.life(A), tapped(&t)), (15, 7));
    let more = t.game.view(A).casting;
    assert!(!more.is_empty() && more.iter().all(|w| !w.price.contains("life")));
}

/// Creature spells can be paid with creatures, and those untap in the other player's turn,
/// one with stun counters loses one instead.
#[test]
fn dazzling_theater() {
    let theater = "Dazzling Theater // Prop Room";
    let locker = "Meat Locker // Drowned Diner";
    let mut t = main_phase(
        real(&[
            theater,
            locker,
            "Hill Giant",
            "Grizzly Bears",
            "Craw Wurm",
            "Divination",
        ])
        .field(A, &lands_and(&["Grizzly Bears", "Hill Giant"]))
        .hand(A, &[theater, locker, "Craw Wurm", "Divination"]),
    );
    open(&mut t, "Dazzling Theater");
    unlock(&mut t, "Prop Room");
    t.whatever();
    let bears = t.target("Grizzly Bears");
    t.cast_by(A, "Meat Locker", "");
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(bears));
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, "Grizzly Bears", "stun"), 2);
    let c = |t: &Table, n: &str| t.object(n).tapped;
    assert!(c(&t, "Grizzly Bears") && !c(&t, "Hill Giant"));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(counters(&t, "Grizzly Bears", "stun"), 1);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(
        (counters(&t, "Grizzly Bears", "stun"), c(&t, "Grizzly Bears")),
        (0, true)
    );
    t.go_to_turn(4, Step::Upkeep);
    assert!(!c(&t, "Grizzly Bears"));
}

/// Eight names win the game, not eight doors.
#[test]
fn promising_stairs() {
    let stairs = "Central Elevator // Promising Stairs";
    let hand = [stairs, FUNERAL, POOL, TUNNEL, LOUNGE];
    for (twice, wins) in [(true, false), (false, true)] {
        let fourth = if twice { TUNNEL } else { LOUNGE };
        let list = [stairs, FUNERAL, TUNNEL, fourth];
        let mut t = main_phase(
            real(&hand)
                .field(A, &["Island", "Mountain", "Swamp"].map(|l| [l; 30]).concat())
                .hand(A, &list),
        );
        for (one, other) in [
            ("Promising Stairs", "Central Elevator"),
            ("Awakening Hall", "Funeral Room"),
        ] {
            open(&mut t, one);
            unlock(&mut t, other);
            t.whatever();
            t.resolve_all();
        }
        let two = if twice {
            ("Underwater Tunnel", "Slimy Aquarium")
        } else {
            ("Smoky Lounge", "Misty Salon")
        };
        for (one, other) in [("Underwater Tunnel", "Slimy Aquarium"), two] {
            open(&mut t, one);
            unlock(&mut t, other);
            t.whatever();
            t.resolve_all();
            t.whatever();
            t.resolve_all();
        }
        assert_eq!(rooms(&t).len(), 4);
        t.until(|t| t.game.result().is_some() || t.game.turn() == 3 && t.game.step() == Step::Draw);
        assert_eq!(t.game.result().is_some(), wins);
    }
}

/// A copy of a Room, with another ability: both doors are locked, that ability is there.
#[test]
fn estrids_invocation() {
    let mut t = main_phase(setup((&[], &[FUNERAL, "Estrid's Invocation"]), (&[], &[])));
    let id = open(&mut t, "Funeral Room");
    t.cast(A, "Estrid's Invocation", &[]);
    t.resolve();
    t.submit(Choice::Object(id));
    t.resolve_all();
    let copy = *rooms(&t).iter().max().unwrap();
    assert_ne!(copy, id);
    assert_eq!(name(&t, copy), "");
    assert_eq!(door_names(&t).len(), 3);
    unlock(&mut t, "Funeral Room");
    t.whatever();
    assert_eq!(name(&t, copy), "Funeral Room");
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert_eq!(t.asked(), "may");
    t.yes();
    // Back again it can be the copy of another one, or nothing.
    assert_eq!(t.asked(), "choose_copy");
}
