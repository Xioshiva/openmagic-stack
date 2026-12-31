//! Real battles.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Its controller attacks it, and gets the Angel on its other side for nothing.
#[test]
fn invasion_of_dominaria() {
    let lands = lands_and(&["Craw Wurm", "Invasion of Dominaria"]);
    let mut t = duel((&lands, &[]), (&["Grizzly Bears"], &[]));
    let battle = t.target("Invasion of Dominaria");
    assert_eq!(counters(&t, "Invasion of Dominaria", "defense"), 5);
    t.attack_what(battle, &["Craw Wurm"]);
    t.block(&[]);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert_eq!((t.pt("Serra Faithkeeper"), t.life(B)), ((4, 4), 20));
}

/// The other side can be a sorcery, which is cast in the same way.
#[test]
fn invasion_of_kylem() {
    let mut t = duel((&["Invasion of Kylem", "Craw Wurm"], &["Lightning Bolt"]), (&[], &[]));
    t.cast(A, "Lightning Bolt", &[t.target("Invasion of Kylem")]);
    t.resolve();
    assert_eq!(counters(&t, "Invasion of Kylem", "defense"), 2);
    t.attack_what(t.target("Invasion of Kylem"), &["Craw Wurm"]);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert_eq!(t.all_on_field("Warrior").len(), 2);
    assert!(t.in_graveyard(A, "Invasion of Kylem"));
}

/// "If an opponent protects it, remove three defense counters. Otherwise put three on it."
#[test]
fn etched_host_doombringer() {
    let mut t = duel(
        (
            &["Invasion of Dominaria"],
            &["Etched Host Doombringer", "Etched Host Doombringer"],
        ),
        (&["Invasion of Moag"], &[]),
    );
    for (battle, left) in [("Invasion of Dominaria", 2), ("Invasion of Moag", 8)] {
        t.cast(A, "Etched Host Doombringer", &[]);
        t.until(|t| t.asked() == "choose_mode");
        t.submit(t.options()[1].clone());
        t.submit(Choice::Target(t.target(battle)));
        t.resolve_all();
        assert_eq!(counters(&t, battle, "defense"), left, "{battle}");
    }
}
