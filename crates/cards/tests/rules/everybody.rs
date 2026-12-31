//! "Each player ...", votes and gifts on real cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn begin(t: &mut Table, name: &str) {
    t.cast(A, name, &[]);
    t.resolve();
}
/// Chooses by name for whoever is asked.
fn choose(t: &mut Table, who: PlayerId, name: &str) {
    assert_eq!(t.asked_player(), who, "{:?}", t.kind());
    let is = |c: &&Choice| match c {
        Choice::Object(id) | Choice::Target(Target::Object(id)) => t.game.name(*id) == name,
        _ => false,
    };
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} in {:?}", t.options())));
}
fn finish(t: &mut Table) {
    t.whatever();
    t.resolve_all();
}

#[test]
fn balance() {
    let field = ["Plains", "Plains", "Plains", "Grizzly Bears"];
    let mut t = real(&["Balance", "Grizzly Bears", "Craw Wurm"])
        .field(A, &["Plains", "Plains"])
        .field(B, &[&field[..], &["Craw Wurm"]].concat())
        .hand(A, &["Balance"])
        .hand(B, &["Craw Wurm", "Grizzly Bears"])
        .start();
    begin(&mut t, "Balance");
    // A keeps everything there is, and B has to choose two lands.
    while t.asked_player() == A && !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    choose(&mut t, B, "Plains");
    finish(&mut t);
    assert_eq!(t.all_on_field("Plains").len(), 4);
    // The one with the fewest cards is A with none, and with no creatures.
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 0));
    assert!(!t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
}

/// Everybody discards before anybody draws, and everybody draws seven.
#[test]
fn wheel_of_fortune() {
    let mut t = duel(
        (&[], &["Wheel of Fortune", "Grizzly Bears"]),
        (&[], &["Craw Wurm", "Craw Wurm"]),
    );
    t.cast_and_resolve(A, "Wheel of Fortune", &[]);
    assert!(t.in_graveyard(A, "Grizzly Bears") && t.in_graveyard(B, "Craw Wurm"));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (7, 7));
}

#[test]
fn cataclysm() {
    let cards = ["Cataclysm", "Ornithopter", "Grizzly Bears", "Sol Ring", "Pacifism"];
    let mut t = real(&cards)
        .field(A, &["Plains", "Plains", "Plains", "Plains", "Ornithopter", "Sol Ring"])
        .field(B, &["Forest", "Grizzly Bears", "Grizzly Bears"])
        .hand(A, &["Cataclysm"])
        .start();
    begin(&mut t, "Cataclysm");
    choose(&mut t, A, "Sol Ring");
    choose(&mut t, A, "Ornithopter");
    choose(&mut t, A, "Plains");
    finish(&mut t);
    assert!(t.lives("Sol Ring") && t.lives("Ornithopter") && t.lives("Forest"));
    assert_eq!(
        (t.all_on_field("Plains").len(), t.all_on_field("Grizzly Bears").len()),
        (1, 1)
    );
}

/// The caster chooses for everybody, and lands stay.
#[test]
fn tragic_arrogance() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears"], &["Tragic Arrogance"]),
        (&["Craw Wurm", "Grizzly Bears"], &[]),
    );
    begin(&mut t, "Tragic Arrogance");
    choose(&mut t, A, "Craw Wurm");
    choose(&mut t, A, "Grizzly Bears");
    finish(&mut t);
    assert_eq!(t.now("Craw Wurm").controller, A);
    assert_eq!(t.now("Grizzly Bears").controller, B);
    assert_eq!(t.all_on_field("Plains").len(), 16);
}

#[test]
fn pox() {
    let field = ["Swamp", "Swamp", "Swamp", "Grizzly Bears", "Grizzly Bears"];
    let mut t = real(&["Pox", "Grizzly Bears"])
        .field(A, &field)
        .field(B, &field[..4])
        .hand(A, &["Pox", "Grizzly Bears"])
        .hand(B, &["Grizzly Bears"; 4])
        .start();
    begin(&mut t, "Pox");
    finish(&mut t);
    assert_eq!((t.life(A), t.life(B)), (13, 13));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 2));
    // One of two and one of one creature, one of three lands each.
    assert_eq!(t.all_on_field("Grizzly Bears").len(), 1);
    assert_eq!(t.all_on_field("Swamp").len(), 4);
}

/// Everybody searches for as many lands as all of them paid, after all have paid.
#[test]
fn collective_voyage() {
    let mut t = setup((&[], &["Collective Voyage"]), (&["Craw Wurm"], &[]))
        .on_top(A, &["Forest"; 4])
        .on_top(B, &["Swamp", "Craw Wurm"])
        .start();
    let count = |t: &Table| [t.all_on_field("Forest").len(), t.all_on_field("Swamp").len()];
    let before = count(&t);
    begin(&mut t, "Collective Voyage");
    for (who, n) in [(A, 1), (B, 2)] {
        assert_eq!(t.asked_player(), who);
        while t.options().contains(&Choice::Yes) {
            t.yes();
        }
        t.submit(Choice::Number(n));
        while t.asked() == "pay_mana" {
            t.submit(Choice::AutoPay);
        }
    }
    for _ in 0..3 {
        choose(&mut t, A, "Forest");
    }
    choose(&mut t, B, "Swamp");
    finish(&mut t);
    assert_eq!(count(&t), [before[0] + 3, before[1] + 1]);
}

/// "Will of the council": the most votes or a tie.
#[test]
fn councils_judgment() {
    let mut t = setup(
        (&[], &["Council's Judgment"]),
        (&["Craw Wurm", "Grizzly Bears", "Blightsteel Colossus"], &[]),
    )
    .players(3)
    .field(C, &[])
    .start();
    begin(&mut t, "Council's Judgment");
    for (who, what) in [(A, "Blightsteel Colossus"), (B, "Grizzly Bears"), (C, "Grizzly Bears")] {
        choose(&mut t, who, what);
    }
    assert!(t.in_exile("Grizzly Bears") && t.lives("Blightsteel Colossus") && t.lives("Craw Wurm"));
}

#[test]
fn expropriate() {
    let mut t = setup((&["Sol Ring"], &["Expropriate"]), (&["Craw Wurm"], &[]))
        .players(3)
        .field(C, &[])
        .start();
    begin(&mut t, "Expropriate");
    t.submit(Choice::Word("time".into()));
    t.submit(Choice::Word("money".into()));
    t.submit(Choice::Word("time".into()));
    // One permanent that B owns.
    choose(&mut t, A, "Craw Wurm");
    assert_eq!(t.now("Craw Wurm").controller, A);
    assert!(t.in_exile("Expropriate"));
    // Two extra turns.
    for turn in [2, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert_eq!(t.game.active_player(), A);
    }
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.game.active_player(), B);
}

/// It has the votes of its own controller twice.
#[test]
fn tivit() {
    let mut t = duel((&[], &["Tivit, Seller of Secrets"]), (&[], &[]));
    t.cast(A, "Tivit, Seller of Secrets", &[]);
    t.until(|t| t.asked() == "vote");
    for vote in ["evidence", "bribery", "bribery"] {
        t.submit(Choice::Word(vote.into()));
    }
    assert_eq!((t.all_on_field("Clue").len(), t.all_on_field("Treasure").len()), (1, 2));
}

#[test]
fn into_the_flood_maw() {
    let start = |field: &[&str]| duel((&[], &["Into the Flood Maw"]), (field, &[]));
    let id = |t: &Table| Choice::Cast(t.in_hand(A, "Into the Flood Maw"));
    let mut t = start(&["Sol Ring"]);
    t.submit(id(&t));
    assert_eq!(t.options(), [Choice::Yes]);
    t.yes();
    choose(&mut t, A, "Sol Ring");
    finish(&mut t);
    assert!(t.holds(B, "Sol Ring"));
    assert!(t.object("Fish").tapped && t.now("Fish").controller == B);
}

/// An Octopus for the opponent, and the copy at the end of the turn is for you.
#[test]
fn octomancer() {
    let mut t = duel((&[], &["Octomancer"]), (&[], &[]));
    let id = t.in_hand(A, "Octomancer");
    t.submit(Choice::Cast(id));
    t.yes();
    finish(&mut t);
    assert_eq!((t.pt("Octopus"), t.now("Octopus").controller), ((8, 8), B));
    t.to(Step::End);
    t.resolve_all();
    finish(&mut t);
    let mine = t.all_on_field("Octopus");
    let mine = mine
        .iter()
        .filter(|i| t.game.characteristics(**i).unwrap().controller == A);
    assert_eq!(mine.count(), 1);
}

/// Everybody puts permanents onto the battlefield until nobody does.
#[test]
fn eureka() {
    let mut t = duel(
        (&[], &["Eureka", "Craw Wurm", "Lightning Bolt"]),
        (&[], &["Grizzly Bears", "Sol Ring"]),
    );
    begin(&mut t, "Eureka");
    choose(&mut t, A, "Craw Wurm");
    choose(&mut t, B, "Sol Ring");
    choose(&mut t, B, "Grizzly Bears");
    while !t.has_priority() {
        t.submit(Choice::Done);
    }
    assert!(t.lives("Craw Wurm") && t.lives("Sol Ring") && t.lives("Grizzly Bears"));
    assert!(t.holds(A, "Lightning Bolt"));
}

/// Only a player with more creatures than the one whose upkeep it is.
#[test]
fn oath_of_druids() {
    let many = ["Grizzly Bears", "Grizzly Bears", "Craw Wurm"];
    let mut t = setup_and((&["Oath of Druids"], &[]), (&many, &[]), &["Ornithopter", "Sol Ring"])
        .on_top(A, &["Sol Ring", "Ornithopter", "Sol Ring"])
        .start();
    t.go_to_turn(2, Step::Draw);
    assert!(!t.lives("Ornithopter"));
    t.until(|t| t.asked() == "may");
    assert_eq!((t.game.turn(), t.asked_player()), (3, A));
    t.yes();
    assert!(t.lives("Ornithopter") && t.in_graveyard(A, "Sol Ring"));
}
