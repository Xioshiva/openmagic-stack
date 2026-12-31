//! Classes, creatures that level up, Spacecraft, Planets and Cases (rules
//! 711, 717, 720, 722).

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Activates the first ability that this permanent offers now.
fn use_first(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let c = t.activations(name)[0].clone();
    t.submit(c);
    t.whatever();
}

/// Rule 717.2: a level only follows the one before it, "becomes level 3" is
/// not true for level 2, and the levels before go on working.
#[test]
fn cleric_class() {
    let mut s = setup_and((&["Cleric Class"], &[]), (&[], &[]), &["Craw Wurm"]);
    s.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    assert_eq!(t.activations("Cleric Class").len(), 1);
    use_first(&mut t, A, "Cleric Class");
    t.resolve_all();
    assert!(t.in_graveyard(A, "Craw Wurm"));
    // Level 2 can't be had again.
    assert_eq!(t.activations("Cleric Class").len(), 1);
    use_first(&mut t, A, "Cleric Class");
    t.resolve();
    let wurm = t.game.player(A).graveyard[0];
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(Target::Object(wurm)));
    t.resolve();
    // 4 life and 1 more, and that puts a counter on something.
    assert_eq!(t.life(A), 25);
    let wurm = t.target("Craw Wurm");
    t.submit(Choice::Target(wurm));
    t.resolve_all();
    assert_eq!(t.pt("Craw Wurm"), (7, 5));
    assert!(t.activations("Cleric Class").is_empty());
}

/// What it does on a higher level it does not do before.
#[test]
fn ranger_class() {
    let mut t = duel((&["Ranger Class", "Grizzly Bears"], &[]), (&[], &[]));
    t.attack(&["Grizzly Bears"]);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    use_first(&mut t, A, "Ranger Class");
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    let bears = t.target("Grizzly Bears");
    t.submit(Choice::Target(bears));
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
}

/// Rule 711.2: the size of the level is a base size, and between two levels
/// nothing changes.
#[test]
fn student_of_warfare() {
    let mut t = duel((&["Student of Warfare"], &["Giant Growth"]), (&[], &[]));
    let mut seen = vec![];
    for _ in 0..8 {
        let c = t.now("Student of Warfare");
        let strikes = (c.has(&Keyword::FirstStrike), c.has(&Keyword::DoubleStrike));
        seen.push((t.pt("Student of Warfare"), strikes));
        t.activate(A, "Student of Warfare", &[]);
        t.resolve_all();
    }
    let low = ((1, 1), (false, false));
    let middle = ((3, 3), (true, false));
    let high = ((4, 4), (false, true));
    assert_eq!(seen, [low, low, middle, middle, middle, middle, middle, high]);
    let student = t.target("Student of Warfare");
    t.cast_and_resolve(A, "Giant Growth", &[student]);
    assert_eq!(t.pt("Student of Warfare"), (7, 7));
    // Levelling is for a time when a sorcery could be cast.
    t.to(Step::BeginCombat);
    assert!(t.activations("Student of Warfare").is_empty());
}

/// Rules 722.2 and 702.184: a Spacecraft is no creature until it has the
/// counters, and it can't help to station itself.
#[test]
fn seriema() {
    let mut t = duel((&["The Seriema", "Craw Wurm", "Grizzly Bears"], &[]), (&[], &[]));
    assert!(!t.now("The Seriema").is_creature());
    let abilities = t.activations("The Seriema");
    assert_eq!(abilities.len(), 1);
    t.submit(abilities[0].clone());
    let wurm = t.on_field("Craw Wurm");
    let options = t.options().to_vec();
    let wurm = options.iter().find(|c| format!("{c:?}").contains(&format!("{wurm:?}")));
    t.submit(wurm.expect("the Wurm can station it").clone());
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, "The Seriema", "charge"), 6);
    assert!(!t.now("The Seriema").is_creature() && t.object("Craw Wurm").tapped);
    use_first(&mut t, A, "The Seriema");
    t.resolve_all();
    assert_eq!(counters(&t, "The Seriema", "charge"), 8);
    let now = t.now("The Seriema");
    assert!(now.is_creature() && now.is(CardType::Artifact) && now.has(&Keyword::Flying));
    assert_eq!(t.pt("The Seriema"), (5, 5));
}

/// Rule 720.3: it looks at the end step of its controller, once, and stays
/// solved although the condition is not true any more.
#[test]
fn case_of_the_crimson_pulse() {
    let mut t = duel(
        (&["Case of the Crimson Pulse"], &["Grizzly Bears", "Giant Growth"]),
        (&[], &[]),
    );
    t.to(Step::End);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Giant Growth", &[bears]);
    while t.hand_size(A) > 0 {
        // What was drawn since then.
        let land = t.game.player(A).hand[0];
        t.submit(Choice::PlayLand(land));
    }
    t.to(Step::End);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
}

/// "Creature cards in your graveyard gain ...": only until end of turn, and
/// only those that are there now.
#[test]
fn case_of_the_uneaten_feast() {
    let mut s = setup_and(
        (&["Case of the Uneaten Feast"], &["Soul's Attendant", "Raise the Alarm"]),
        (&[], &[]),
        &["Craw Wurm"],
    );
    s.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    assert!(t.activations("Case of the Uneaten Feast").is_empty());
    t.cast_and_resolve(A, "Soul's Attendant", &[]);
    t.cast(A, "Raise the Alarm", &[]);
    t.whatever();
    while !t.game.stack().is_empty() {
        t.resolve();
        t.whatever();
    }
    // 1 for the Attendant, and 2 for each Soldier.
    assert_eq!(t.life(A), 25);
    t.to(Step::End);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Craw Wurm"));
    t.activate(A, "Case of the Uneaten Feast", &[]);
    t.resolve_all();
    let wurm = t.game.player(A).graveyard[0];
    t.submit(Choice::Cast(wurm));
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Craw Wurm"));
}

/// Rule 701.64: once it is harnessed, it stays so.
#[test]
fn soul_stone() {
    let mut s = setup_and((&["The Soul Stone", "Grizzly Bears"], &[]), (&[], &[]), &["Craw Wurm"]);
    s.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.game.stack().is_empty());
    t.to(Step::PrecombatMain);
    use_first(&mut t, A, "The Soul Stone");
    assert!(t.in_exile("Grizzly Bears"));
    t.resolve_all();
    t.until(|t| t.game.turn() == 5 && t.asked() == "choose_target");
    let wurm = t.game.player(A).graveyard[0];
    t.submit(Choice::Target(Target::Object(wurm)));
    t.resolve_all();
    assert!(t.lives("Craw Wurm"));
}
