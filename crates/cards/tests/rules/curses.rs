//! Auras attached to players (rules 303.4 and 702.5), and steps that come once
//! more.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);

/// Answers questions with their first option and lets everything resolve.
fn settle(t: &mut Table) {
    t.whatever();
    while !t.game.stack().is_empty() {
        t.resolve();
        t.whatever();
    }
}

/// Casts this Aura on a player.
fn curse(t: &mut Table, name: &str, on: PlayerId) {
    t.cast(A, name, &[Target::Player(on)]);
    settle(t);
}

/// Declares this attack, for whoever attacks now.
fn attack_as_said(t: &mut Table, all: &[(&str, PlayerId)]) {
    t.go_to_attackers();
    for (name, whom) in all {
        let attacker = t.on_field(name);
        let defender = Target::Player(*whom);
        t.submit(Choice::Attack { attacker, defender });
    }
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
}

/// Rules 702.11c and 303.4c: a player with hexproof can't be the target of an
/// opponent's Curse, and one with protection from it loses it.
#[test]
fn who_can_be_cursed() {
    let hold = "Curse of Death's Hold";
    let mut t = duel((&["Aegis of the Gods"], &[]), (&[], &[hold]));
    t.go_to_turn(2, Step::PrecombatMain);
    let card = t.in_hand(B, hold);
    t.submit(Choice::Cast(card));
    assert_eq!(t.asked(), "choose_target");
    assert_eq!(t.options(), [Choice::Target(Target::Player(B))]);

    let mut t = duel((&["Grizzly Bears"], &["Giant Growth"]), (&[], &[hold]));
    t.go_to_turn(2, Step::PrecombatMain);
    let bears = t.target("Grizzly Bears");
    t.cast(B, hold, &[Target::Player(A)]);
    t.resolve_all();
    assert!(t.lives(hold));
    assert_eq!(t.pt("Grizzly Bears"), (1, 1));
    t.cast_and_resolve(A, "Giant Growth", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
}

/// Protection from the name of a Curse, chosen while it is there already.
#[test]
fn halo_against_a_curse() {
    let hold = "Curse of Death's Hold";
    let mut t = duel((&[], &["Runed Halo", hold]), (&[], &[]));
    curse(&mut t, hold, A);
    assert!(t.lives(hold));
    t.cast(A, "Runed Halo", &[]);
    t.resolve();
    t.submit(Choice::Word(hold.into()));
    assert!(t.in_graveyard(A, hold));
}

/// "Can't cast more than one spell each turn" is for the enchanted player, also
/// for what they cast before the Curse was there (rulings).
#[test]
fn curse_of_exhaustion() {
    let mut t = duel(
        (&[], &["Curse of Exhaustion", "Giant Growth"]),
        (&["Grizzly Bears"], &["Giant Growth", "Giant Growth"]),
    );
    let bears = t.target("Grizzly Bears");
    curse(&mut t, "Curse of Exhaustion", B);
    t.cast_and_resolve(A, "Giant Growth", &[bears]);
    t.cast_and_resolve(B, "Giant Growth", &[bears]);
    t.give_priority(B);
    assert!(!t.castable("Giant Growth"));
}

/// Whoever attacks the enchanted player gets a Gold too: one each, however many
/// creatures attack, and nothing for who only watches.
#[test]
fn curse_of_opulence() {
    let mut t = real(&["Curse of Opulence", "Grizzly Bears", "Hill Giant", "Storm Crow"])
        .players(4)
        .field(A, &lands_and(&[]))
        .hand(A, &["Curse of Opulence"])
        .field(C, &["Grizzly Bears", "Hill Giant", "Storm Crow"])
        .start();
    curse(&mut t, "Curse of Opulence", B);
    t.go_to_turn(3, Step::BeginCombat);
    attack_as_said(&mut t, &[("Grizzly Bears", B), ("Hill Giant", B), ("Storm Crow", D)]);
    assert_eq!(t.game.stack().len(), 1);
    settle(&mut t);
    let gold = t.all_on_field("Gold");
    let whose: Vec<_> = gold.iter().map(|id| t.game.object(*id).unwrap().owner).collect();
    assert_eq!(whose, [A, C]);
}

/// When a player loses the game, what triggers on it sees the Aura as it was
/// (rules 603.10, 800.4a).
#[test]
fn curse_of_vengeance() {
    let mut t = setup(
        (&["Grizzly Bears"], &["Curse of Vengeance"]),
        (&[], &["Giant Growth", "Giant Growth"]),
    )
    .players(3)
    .start();
    let bears = t.target("Grizzly Bears");
    curse(&mut t, "Curse of Vengeance", B);
    for _ in 0..2 {
        t.cast_and_resolve(B, "Giant Growth", &[bears]);
    }
    assert_eq!(counters(&t, "Curse of Vengeance", "spite"), 2);
    let hand = t.hand_size(A);
    t.leave(B);
    settle(&mut t);
    assert_eq!((t.life(A), t.hand_size(A)), (22, hand + 2));
    assert!(t.in_graveyard(A, "Curse of Vengeance"));
}

/// A Curse that is put onto the battlefield attached to the same player, but
/// none with the name of one that is there.
#[test]
fn curse_of_misfortunes() {
    let (more, thirst) = ("Curse of Misfortunes", "Curse of Thirst");
    let mut s = setup_and((&[], &[more]), (&[], &[]), &[thirst, "Curse of Exhaustion"]);
    s.seat(A).library = vec![more.into(), thirst.into(), thirst.into(), more.into()];
    let mut t = s.start();
    curse(&mut t, more, B);
    t.until(|t| t.game.turn() == 3 && !t.game.stack().is_empty());
    t.resolve();
    t.yes();
    let names: Vec<_> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Object(id) => Some(t.game.name(*id).to_string()),
            _ => None,
        })
        .collect();
    assert!(!names.is_empty() && names.iter().all(|n| n == thirst), "{names:?}");
    settle(&mut t);
    assert!(t.lives(thirst));
    let life = t.life(B);
    // Two Curses by then.
    t.go_to_turn(4, Step::Upkeep);
    settle(&mut t);
    assert_eq!(t.life(B), life - 2);
}

/// It moves on to somebody else, if there is somebody.
#[test]
fn maddening_hex() {
    for n in [2, 3] {
        let hex = "Maddening Hex";
        let mut t = setup((&["Grizzly Bears"], &[hex]), (&[], &["Giant Growth", "Giant Growth"]))
            .players(n)
            .start();
        let bears = t.target("Grizzly Bears");
        curse(&mut t, hex, B);
        t.cast(B, "Giant Growth", &[bears]);
        settle(&mut t);
        let hit = 20 - t.life(B);
        assert!((1..=6).contains(&hit));
        t.cast(B, "Giant Growth", &[bears]);
        settle(&mut t);
        assert_eq!(t.life(B) == 20 - hit, n == 3);
        assert!(t.lives(hex));
    }
}

/// An Aura for a creature that comes back as one for a player.
#[test]
fn radiant_grace() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Radiant Grace", "Murder"]),
        (&[], &["Hill Giant"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Radiant Grace", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (3, 2));
    t.cast(A, "Murder", &[bears]);
    t.until(|t| t.asked() == "choose_target" || t.game.stack().is_empty());
    settle(&mut t);
    assert!(t.lives("Radiant Restraints"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Hill Giant", &[]);
    assert!(t.object("Hill Giant").tapped);
}

/// Only the spells with this name, and only from this player.
#[test]
fn curse_of_silence() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Curse of Silence", "Giant Growth"]),
        (&[], &["Giant Growth"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Curse of Silence", &[Target::Player(B)]);
    t.resolve();
    t.submit(Choice::Word("Giant Growth".into()));
    let untapped = |t: &Table, p: PlayerId| {
        let all = t.game.battlefield().iter().map(|id| t.game.object(*id).unwrap());
        all.filter(|o| o.owner == p && !o.tapped).count()
    };
    let before = (untapped(&t, A), untapped(&t, B));
    t.cast_and_resolve(A, "Giant Growth", &[bears]);
    t.cast(B, "Giant Growth", &[bears]);
    assert_eq!((untapped(&t, A), untapped(&t, B)), (before.0 - 1, before.1 - 3));
    let hand = t.hand_size(A);
    settle(&mut t);
    assert_eq!(t.hand_size(A), hand + 1);
    assert!(t.in_graveyard(A, "Curse of Silence"));
}

/// Counts how often this step begins in the turn that starts now.
fn how_often(t: &mut Table, turn: u32, step: Step) -> usize {
    t.go_to_turn(turn, step);
    let from = t
        .log
        .iter()
        .rposition(|e| matches!(e, Event::TurnBegan { .. }))
        .unwrap_or(0);
    t.go_to_turn(turn + 1, Step::Upkeep);
    let to = t
        .log
        .iter()
        .rposition(|e| matches!(e, Event::TurnBegan { .. }))
        .unwrap();
    let steps = t.log[from..to].iter();
    steps
        .filter(|e| matches!(e, Event::StepBegan { step: s, .. } if *s == step))
        .count()
}

/// Rules 500.8 to 500.11: another upkeep after this one, and the new one brings
/// no more.
#[test]
fn paradox_haze() {
    let mut t = duel((&[], &["Paradox Haze"]), (&[], &[]));
    curse(&mut t, "Paradox Haze", B);
    assert_eq!(how_often(&mut t, 2, Step::Upkeep), 2);
    assert_eq!(how_often(&mut t, 3, Step::Upkeep), 1);
}

/// "First end step of the turn": twice, not for ever.
#[test]
fn yshtola() {
    let mut t = duel((&["Y'shtola Rhul", "Grizzly Bears"], &[]), (&[], &[]));
    assert_eq!(how_often(&mut t, 1, Step::End), 2);
}

/// As many upkeep steps as the damage, after the combat phase.
#[test]
fn obeka() {
    let mut t = duel((&["Obeka, Splitter of Seconds", "Phyrexian Arena"], &[]), (&[], &[]));
    t.attack(&["Obeka, Splitter of Seconds"]);
    t.to(Step::EndCombat);
    let hand = t.hand_size(A);
    let hit = 20 - t.life(B);
    t.to(Step::PostcombatMain);
    assert_eq!(t.hand_size(A), hand + hit as usize);
}
