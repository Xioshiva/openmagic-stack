//! Triggers on things that happen: countering, drawing, discarding, milling,
//! attacking with several creatures, and what a spell or ability causes.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Answers questions with their first option and lets everything resolve.
fn settle(t: &mut Table) {
    t.whatever();
    while !t.game.stack().is_empty() {
        t.resolve();
        t.whatever();
    }
}

/// How many abilities wait on the stack after the top of it has resolved.
fn after_top(t: &mut Table) -> usize {
    t.resolve();
    t.whatever();
    t.game.stack().len()
}

/// "Except the first one they draw in each of their draw steps."
#[test]
fn orcish_bowmasters() {
    let mut t = duel(
        (&["Orcish Bowmasters"], &[]),
        (&["Phyrexian Arena"], &["Divination", "Opt"]),
    );
    // The Arena in the upkeep counts, and the card for the turn doesn't.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(after_top(&mut t), 1);
    settle(&mut t);
    t.to(Step::Draw);
    assert!(t.game.stack().is_empty());
    // One more in the draw step does.
    t.cast(B, "Opt", &[]);
    t.whatever();
    assert_eq!(after_top(&mut t), 1);
    settle(&mut t);
    t.to(Step::PrecombatMain);
    t.cast(B, "Divination", &[]);
    assert_eq!(after_top(&mut t), 2);
    settle(&mut t);
    assert_eq!(counters(&t, "Orc Army", "+1/+1"), 4);
}

/// Only what the player's own spell or ability counters.
#[test]
fn lullmage_mentor() {
    let (counter, mentor) = ("Counterspell", "Lullmage Mentor");
    let mut t = duel((&[mentor], &["Divination", counter]), (&[], &["Divination", counter]));
    t.cast(A, "Divination", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, counter, &[spell]);
    assert_eq!(after_top(&mut t), 0);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Divination", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, counter, &[spell]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    settle(&mut t);
    assert!(t.lives("Merfolk"));
}

/// "A spell or ability an opponent controls destroys": not a player's own
/// spells, and not a sacrifice.
#[test]
fn karmic_justice() {
    let (justice, ring) = ("Karmic Justice", "Sol Ring");
    let mut t = duel(
        (&[justice, ring, "Mind Stone"], &["Disenchant"]),
        (&["Grizzly Bears"], &["Disenchant"]),
    );
    let (mine, other) = (t.target(ring), t.target("Mind Stone"));
    t.cast(A, "Disenchant", &[mine]);
    assert_eq!(after_top(&mut t), 0);
    t.cast(B, "Disenchant", &[other]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    assert!(t.options().iter().all(|c| match c {
        Choice::Target(Target::Object(id)) => t.game.object(*id).unwrap().owner == B,
        _ => false,
    }));
    let bears = t.target("Grizzly Bears");
    t.submit(Choice::Target(bears));
    settle(&mut t);
    assert!(!t.lives("Grizzly Bears"));
}

/// Discarded because of an opponent, and not to somebody's own spell.
#[test]
fn quagnoth_and_sand_golem() {
    let cards = ["Quagnoth", "Sand Golem"];
    let mut t = duel(
        (&[], &["Quagnoth", "Sand Golem", "Careful Study"]),
        (&[], &["Mind Rot"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Mind Rot", &[Target::Player(A)]);
    t.resolve();
    while t.asked() != "priority" {
        let wanted = cards.iter().filter(|n| t.holds(A, n)).map(|n| t.in_hand(A, n));
        let wanted: Vec<_> = wanted.map(Choice::Object).collect();
        let options = t.options().to_vec();
        let pick = options
            .iter()
            .find(|c| wanted.contains(c))
            .unwrap_or(&options[0])
            .clone();
        t.submit(pick);
    }
    assert!(t.in_graveyard(A, "Quagnoth"));
    settle(&mut t);
    assert!(t.holds(A, "Quagnoth"));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(counters(&t, "Sand Golem", "+1/+1"), 1);
}

/// Moved to another creature, and also when the Equipment leaves.
#[test]
fn grafted_wargear() {
    let gear = "Grafted Wargear";
    let mut t = duel((&[gear, "Grizzly Bears", "Hill Giant"], &["Disenchant"]), (&[], &[]));
    for name in ["Grizzly Bears", "Hill Giant"] {
        let to = t.target(name);
        t.activate(A, gear, &[to]);
        settle(&mut t);
    }
    assert!(!t.lives("Grizzly Bears"));
    assert_eq!(t.pt("Hill Giant"), (6, 5));
    let gear = t.target(gear);
    t.cast(A, "Disenchant", &[gear]);
    settle(&mut t);
    assert!(!t.lives("Hill Giant"));
}

/// An Aura that enters attached becomes attached (rule 701.3).
#[test]
fn brood_keeper() {
    let mut t = duel(
        (&["Brood Keeper", "Grizzly Bears"], &["Holy Strength", "Holy Strength"]),
        (&[], &[]),
    );
    for name in ["Grizzly Bears", "Brood Keeper"] {
        let to = t.target(name);
        t.cast(A, "Holy Strength", &[to]);
        settle(&mut t);
        assert_eq!(t.lives("Dragon"), name == "Brood Keeper");
    }
    t.activate(A, "Dragon", &[]);
    settle(&mut t);
    assert_eq!(t.pt("Dragon"), (3, 2));
}

/// "One that hasn't been chosen this turn", for several times that it triggers.
#[test]
fn monument_to_endurance() {
    let mut t = duel(
        (
            &["Monument to Endurance"],
            &["Divination", "Divination", "Divination", "Opt"],
        ),
        (&[], &["Mind Rot", "Mind Rot"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let mut offered = vec![];
    for _ in 0..2 {
        t.cast(B, "Mind Rot", &[Target::Player(A)]);
        t.resolve();
        for _ in 0..20 {
            if t.has_priority() && t.game.stack().is_empty() {
                break;
            }
            if t.has_priority() {
                t.resolve();
                continue;
            }
            if t.asked() == "choose_mode" {
                offered.push(t.options().len());
            }
            let c = t.options()[0].clone();
            t.submit(c);
        }
    }
    // The last mode that is left needs no question, and then there is none.
    assert!(offered.starts_with(&[3, 2]), "{offered:?}");
    assert_eq!(t.life(B), 17);
    assert!(t.lives("Treasure"));
}

/// Each opponent decides for themselves, and all of them before anything is
/// sacrificed.
#[test]
fn rishadan_cutpurse() {
    let mut t = setup((&[], &["Rishadan Cutpurse"]), (&[], &[])).players(3).start();
    let lands = |t: &Table, p: PlayerId| {
        let all = t
            .game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().owner == p);
        all.count()
    };
    let before = (lands(&t, B), lands(&t, C));
    t.cast(A, "Rishadan Cutpurse", &[]);
    t.resolve();
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    t.yes();
    t.until(|t| t.player_to_act() == C || t.has_priority());
    t.no();
    settle(&mut t);
    assert_eq!((lands(&t, B), lands(&t, C)), (before.0, before.1 - 1));
}

/// Of the creatures and planeswalkers of each opponent, one with the greatest
/// mana value there.
#[test]
fn soul_shatter() {
    let mut t = duel(
        (&["Craw Wurm"], &["Soul Shatter"]),
        (&["Hill Giant", "Grizzly Bears"], &[]),
    );
    t.cast(A, "Soul Shatter", &[]);
    settle(&mut t);
    assert!(t.lives("Craw Wurm") && t.lives("Grizzly Bears") && !t.lives("Hill Giant"));
}

/// The planeswalker is dealt the damage if it is attacked, and its controller
/// discards for the other card.
#[test]
fn at_a_planeswalker() {
    let walker = "Jace Beleren";
    let mut t = duel(
        (&["Hellrider", "Grizzly Bears"], &["Blightning"]),
        (&[walker], &["Opt", "Opt", "Opt"]),
    );
    let jace = t.target(walker);
    let loyalty = counters(&t, walker, "loyalty");
    t.attack_what(jace, &["Grizzly Bears"]);
    t.resolve_all();
    assert_eq!((counters(&t, walker, "loyalty"), t.life(B)), (loyalty - 1, 20));
    let mut t = duel((&[], &["Blightning"]), (&[walker], &["Opt", "Opt", "Opt"]));
    let jace = t.target(walker);
    t.cast(A, "Blightning", &[jace]);
    settle(&mut t);
    assert!(!t.lives(walker));
    assert_eq!((t.life(B), t.hand_size(B)), (20, 1));
}

/// "Whenever one or more nonland cards are milled": once for both players'
/// cards that go at the same time.
#[test]
fn mirelurk_queen() {
    let mut s = setup_and(
        (&["Mirelurk Queen"], &["Mind Sculpt"]),
        (&[], &[]),
        &["Grizzly Bears", "Forest"],
    );
    s.seat(B).library = vec!["Grizzly Bears".into(); 20];
    let mut t = s.start();
    let hand = t.hand_size(A);
    t.cast(A, "Mind Sculpt", &[Target::Player(B)]);
    assert_eq!(after_top(&mut t), 1);
    settle(&mut t);
    assert_eq!(counters(&t, "Mirelurk Queen", "+1/+1"), 1);
    assert_eq!(t.hand_size(A), hand);
}

/// Twelve power together, and only the first attack of the turn.
#[test]
fn desert_were_worm() {
    let worm = "Desert Were-Worm";
    let mut t = setup((&[worm, "Craw Wurm"], &[]), (&[], &[])).life(B, 100).start();
    let power = t.pt(worm).0;
    assert!(power >= 12);
    t.attack(&[worm, "Craw Wurm"]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(!t.object(worm).tapped);
    t.to(Step::EndCombat);
    t.attack(&["Craw Wurm"]);
    assert!(t.game.stack().is_empty());
    let combats = t.steps().iter().filter(|s| **s == Step::BeginCombat).count();
    assert_eq!(combats, 2);
}

/// Playing a land from exile counts, as casting from there does, and a card
/// from the hand doesn't.
#[test]
fn prosper() {
    for name in ["Forest", "Opt"] {
        let mut s = setup((&["Prosper, Tome-Bound"], &["Opt", "Forest"]), (&[], &[]));
        s.seat(A).library = vec![name.into(); 10];
        let mut t = s.start();
        t.cast(A, "Opt", &[]);
        settle(&mut t);
        assert!(!t.lives("Treasure"));
        t.to(Step::End);
        settle(&mut t);
        t.go_to_turn(3, Step::PrecombatMain);
        let there = |c: &Choice| match c {
            Choice::Cast(id) | Choice::PlayLand(id) => t.game.object(*id).unwrap().zone == Zone::Exile,
            _ => false,
        };
        let play = t.options().iter().find(|c| there(c)).unwrap().clone();
        t.submit(play);
        settle(&mut t);
        assert!(t.lives("Treasure"), "{name}");
    }
}
