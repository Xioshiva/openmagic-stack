//! What the words on some cards refer to: "it", "your graveyard", "other", "this turn",
//! and all that happens at the same time.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Resolves everything, with the first answer to each question.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        t.whatever();
    }
}

fn in_graveyard(t: &Table, p: PlayerId, name: &str) -> Target {
    let graveyard = &t.game.player(p).graveyard;
    let found = graveyard.iter().find(|id| t.game.name(**id) == name);
    Target::Object(*found.unwrap_or_else(|| panic!("{name} is not in the graveyard of {p}")))
}

/// Whether this card in a graveyard can be the target that is asked for now.
fn can_be_chosen(t: &Table, p: PlayerId, name: &str) -> bool {
    assert_eq!(t.asked(), "choose_target");
    let at = in_graveyard(t, p, name);
    t.options().contains(&Choice::Target(at))
}

/// "Transform it": the enchantment, not the creature that it exiled.
#[test]
#[ignore = "card: it is never transformed"]
fn profane_procession() {
    let field = ["Profane Procession"];
    let theirs = ["Craw Wurm", "Grizzly Bears", "Serra Angel"];
    let mut t = duel((&field, &[]), (&theirs, &[]));
    for (n, turn) in [(0, 1), (1, 3), (2, 5)] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert!(t.lives("Profane Procession"), "{n} cards are exiled");
        let at = t.target(theirs[n]);
        t.activate(A, "Profane Procession", &[at]);
        t.resolve_all();
        assert!(t.in_exile(theirs[n]));
    }
    assert!(t.lives("Tomb of the Dusk Rose"));
    t.go_to_turn(7, Step::PrecombatMain);
    let put = t.activations("Tomb of the Dusk Rose");
    t.submit(put.last().unwrap().clone());
    finish(&mut t);
    let back = theirs.iter().filter(|n| t.lives(n)).count();
    assert_eq!(back, 1);
}

/// "Each other creature": all but the one that deals the damage.
#[test]
#[ignore = "card: the creature deals damage to itself too"]
fn arcbond() {
    let mut t = duel(
        (&["Craw Wurm", "Serra Angel"], &["Arcbond", "Shock"]),
        (&["Grizzly Bears", "Hill Giant"], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Arcbond", &[wurm]);
    t.cast_and_resolve(A, "Shock", &[wurm]);
    assert_eq!((t.life(A), t.life(B)), (18, 18));
    assert!(t.lives("Craw Wurm") && t.lives("Serra Angel") && t.lives("Hill Giant"));
    assert!(!t.lives("Grizzly Bears"));
    assert_eq!(t.object("Craw Wurm").damage, 2);
}

/// "From your graveyard" is not from the graveyard of the player who owns it, when somebody
/// else puts it onto the battlefield.
#[test]
#[ignore = "card: also from a graveyard that isn't yours"]
fn phyrexian_dragon_engine() {
    for by in [A, B] {
        let hand = ["Reanimate", "Shock"];
        let mut t = setup_and((&[], &hand), (&[], &hand), &["Phyrexian Dragon Engine"]);
        t.seat(A).graveyard = vec!["Phyrexian Dragon Engine".into()];
        let mut t = t.start();
        t.go_to_turn(if by == A { 1 } else { 2 }, Step::PrecombatMain);
        let engine = in_graveyard(&t, A, "Phyrexian Dragon Engine");
        t.cast_and_resolve(by, "Reanimate", &[engine]);
        assert_eq!(t.now("Phyrexian Dragon Engine").controller, by);
        assert_eq!(t.asked() == "may", by == A, "{by}: {}", t.asked());
    }
}

/// "Vampire or Wizard creature card": also the Vampire has to be a creature card.
#[test]
#[ignore = "card: also cards that are no creatures"]
fn bloodline_necromancer() {
    let dead = ["Nameless Inversion", "Vampire Nighthawk"];
    let mut t = setup_and((&[], &["Bloodline Necromancer"]), (&[], &[]), &dead);
    t.seat(A).graveyard = dead.iter().map(|n| n.to_string()).collect();
    let mut t = t.start();
    t.cast(A, "Bloodline Necromancer", &[]);
    t.resolve();
    assert!(can_be_chosen(&t, A, "Vampire Nighthawk"));
    assert!(!can_be_chosen(&t, A, "Nameless Inversion"));
}

/// The same for the other cards that name several types.
#[test]
#[ignore = "card: also cards that are no creatures"]
fn thwart_the_grave() {
    let dead = ["Notorious Throng", "Vampire Nighthawk", "Grizzly Bears"];
    let mut t = setup_and((&[], &["Thwart the Grave"]), (&[], &[]), &dead);
    t.seat(A).graveyard = dead.iter().map(|n| n.to_string()).collect();
    let mut t = t.start();
    let card = t.in_hand(A, "Thwart the Grave");
    t.submit(Choice::Cast(card));
    assert!(!can_be_chosen(&t, A, "Notorious Throng"));
    t.submit(Choice::Target(in_graveyard(&t, A, "Grizzly Bears")));
    if t.asked() == "choose_target" {
        assert!(!can_be_chosen(&t, A, "Notorious Throng"));
    }
}

/// Only permanent spells are copied, and only creature spells.
#[test]
#[ignore = "card: also spells that are no creatures or permanents"]
fn spells_of_two_types() {
    for (field, spell) in [
        ("Archmage of Echoes", "Peppersmoke"),
        ("Thurid, Mare of Destiny", "Nameless Inversion"),
        ("Tawnos, the Toymaker", "Nameless Inversion"),
    ] {
        let mut t = duel((&[field], &[spell]), (&["Craw Wurm"], &[]));
        let wurm = t.target("Craw Wurm");
        t.cast(A, spell, &[wurm]);
        assert_eq!(t.game.stack().len(), 1, "{field}: {spell}");
    }
}
