//! Real cards that phase out, and Sagas with read ahead.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Everything is gone until its player's next untap step, and that player
/// can't be hurt.
#[test]
fn teferis_protection() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Teferi's Protection"]),
        (&["Craw Wurm"], &["Lightning Bolt"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.pass();
    t.cast(A, "Teferi's Protection", &[]);
    t.resolve();
    assert!(!t.lives("Grizzly Bears") && !t.lives("Hill Giant"));
    assert_eq!(t.game.view(B).phased_out.len(), t.game.view(A).phased_out.len());
    assert!(t.in_exile("Teferi's Protection"));
    let life = t.life(A);
    t.attack_what(Target::Player(A), &["Craw Wurm"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(A), life);
    t.to(Step::PostcombatMain);
    t.give_priority(B);
    let bolt = t.in_hand(B, "Lightning Bolt");
    t.submit(Choice::Cast(bolt));
    assert!(!t.options().contains(&Choice::Target(Target::Player(A))));
    t.submit(Choice::Target(Target::Player(B)));
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.lives("Grizzly Bears") && t.lives("Hill Giant"));
}

/// Skipping to the last chapter leaves out the others.
#[test]
fn the_elder_dragon_war() {
    let mut t = duel((&[], &["The Elder Dragon War"]), (&["Grizzly Bears"], &[]));
    t.to(Step::PrecombatMain);
    t.cast(A, "The Elder Dragon War", &[]);
    t.pass();
    t.pass();
    t.submit(Choice::Number(3));
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && t.lives("Dragon"));
    assert_eq!((t.life(A), t.life(B)), (20, 20));
}
