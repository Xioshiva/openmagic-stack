//! "When you do", "if you do", escalate and aftermath with real cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Answers questions until somebody has priority: with this mode if it can be
/// chosen, and else with `yes` or the first option.
fn choose_modes(t: &mut Table, modes: &[usize]) {
    for m in modes {
        assert_eq!(t.asked(), "choose_mode");
        t.submit(Choice::Mode(*m));
    }
    if t.options().contains(&Choice::Done) && t.asked() == "choose_mode" {
        t.submit(Choice::Done);
    }
}

/// Rule 603.12: what is a target is chosen after the card was discarded, and
/// it triggers although nothing was put into the graveyard by surveil.
#[test]
fn dream_eater() {
    let mut t = duel((&[], &["Dream Eater"]), (&["Grizzly Bears"], &[]));
    t.cast(A, "Dream Eater", &[]);
    t.resolve();
    t.resolve();
    // Every card stays on top of the library.
    while t.asked() != "choose_target" {
        let c = t.options().last().unwrap().clone();
        t.submit(c);
        assert_ne!(t.asked(), "priority");
    }
    assert!(t.game.player(A).graveyard.is_empty());
    let bears = t.target("Grizzly Bears");
    t.submit(Choice::Target(bears));
    t.resolve();
    t.yes();
    assert!(t.holds(B, "Grizzly Bears"));
}

/// "When you do, if ..., ...": with fewer creature cards it doesn't trigger, so
/// nothing is a target.
#[test]
fn sigil_of_myrkul() {
    for (there, triggers) in [(3, false), (4, true)] {
        let mut s = setup((&["Sigil of Myrkul", "Grizzly Bears"], &[]), (&[], &[]));
        s.seat(A).graveyard = vec!["Grizzly Bears".into(); there];
        let mut t = s.start();
        t.to(Step::BeginCombat);
        t.resolve();
        assert_eq!(t.asked() == "choose_target", triggers);
        if triggers {
            let bears = t.target("Grizzly Bears");
            t.submit(Choice::Target(bears));
            t.resolve();
        }
        let has = t.now("Grizzly Bears").has(&Keyword::Deathtouch);
        assert_eq!((t.pt("Grizzly Bears").0, has), (2 + i32::from(triggers), triggers));
    }
}

/// What follows is a part of the ability: "It gains haste" is about its target,
/// not about the Army.
#[test]
fn grishnakh() {
    let mut t = duel(
        (&[], &["Grishnákh, Brash Instigator"]),
        (&["Grizzly Bears", "Craw Wurm"], &[]),
    );
    t.cast(A, "Grishnákh, Brash Instigator", &[]);
    t.resolve();
    t.resolve();
    let bears = t.target("Grizzly Bears");
    assert_eq!(t.asked(), "choose_target");
    assert_eq!(t.options().len(), 1);
    t.submit(Choice::Target(bears));
    t.resolve();
    let now = t.now("Grizzly Bears");
    assert!(now.controller == A && now.has(&Keyword::Haste));
    assert!(t
        .game
        .battlefield()
        .iter()
        .all(|id| t.game.name(*id) != "Orc Army" || !t.game.object(*id).unwrap().tapped));
}

/// Rule 702.120: one more card is discarded for each mode after the first.
#[test]
fn collective_brutality() {
    let hand = ["Collective Brutality", "Swamp", "Swamp"];
    let mut t = duel((&[], &hand), (&["Grizzly Bears"], &["Shock"]));
    let id = t.in_hand(A, "Collective Brutality");
    t.submit(Choice::Cast(id));
    choose_modes(&mut t, &[0, 1, 2]);
    t.submit(Choice::Target(Target::Player(B)));
    let bears = t.target("Grizzly Bears");
    t.submit(Choice::Target(bears));
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    assert_eq!(t.hand_size(A), 0);
    t.resolve();
    t.whatever();
    assert!(t.in_graveyard(B, "Shock") && t.in_graveyard(B, "Grizzly Bears"));
    assert_eq!((t.life(A), t.life(B)), (22, 18));
}

/// With one card to discard only two modes can be chosen, with none only one.
#[test]
fn collective_brutality_with_few_cards() {
    for (cards, most) in [
        (&["Collective Brutality"][..], 1),
        (&["Collective Brutality", "Swamp"], 2),
    ] {
        let mut t = duel((&[], cards), (&["Grizzly Bears"], &[]));
        let id = t.in_hand(A, "Collective Brutality");
        t.submit(Choice::Cast(id));
        let mut chosen = 0;
        while t.asked() == "choose_mode" {
            t.submit(t.options()[0].clone());
            chosen += 1;
        }
        assert_eq!(chosen, most);
    }
}

/// Tapped creatures pay for the other modes.
#[test]
fn collective_effort() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Collective Effort"]),
        (&["Craw Wurm", "Glorious Anthem"], &[]),
    );
    let id = t.in_hand(A, "Collective Effort");
    t.submit(Choice::Cast(id));
    choose_modes(&mut t, &[0, 1]);
    let (wurm, anthem) = (t.target("Craw Wurm"), t.target("Glorious Anthem"));
    t.submit(Choice::Target(wurm));
    t.submit(Choice::Target(anthem));
    t.whatever();
    assert!(t.object("Grizzly Bears").tapped);
    t.resolve_all();
    assert!(!t.lives("Craw Wurm") && !t.lives("Glorious Anthem"));
}

/// Rule 702.127: the other half is cast from the graveyard only, and exiled.
#[test]
fn dusk_and_dawn() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears"], &["Dusk // Dawn", "Murder"]),
        (&[], &[]),
    );
    assert_eq!(t.ways("Dusk // Dawn").len(), 1);
    t.cast_by(A, "Dusk", "");
    t.resolve_all();
    assert!(!t.lives("Craw Wurm") && t.lives("Grizzly Bears"));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Murder", &[bears]);
    t.cast_by(A, "Dawn", "aftermath");
    t.resolve_all();
    assert!(t.holds(A, "Grizzly Bears") && !t.holds(A, "Craw Wurm"));
    assert!(t.in_exile("Dusk // Dawn"));
}
