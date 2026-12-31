//! Keyword actions (rule 701), each with a card that uses it.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Rules 122.8, 701.53b: the counters stay when the token becomes a creature.
#[test]
fn incubate() {
    let mut t = duel((&["Chrome Host Seedshark"], &["Murder"]), (&["Memnite"], &[]));
    t.cast(A, "Murder", &[t.target("Memnite")]);
    t.resolve();
    assert_eq!(counters(&t, "Incubator", "+1/+1"), 3);
    assert!(!t.now("Incubator").types.contains(&CardType::Creature));
    let token = t.on_field("Incubator");
    t.resolve_all();
    t.activate(A, "Incubator", &[]);
    t.resolve_all();
    let c = t.game.characteristics(token).unwrap();
    assert_eq!((c.power, c.toughness), (Some(3), Some(3)));
    assert!(c.types.contains(&CardType::Artifact) && c.subtypes.contains("Phyrexian"));
}

/// Rules 701.50a, 701.50b: a counter for a nonland card, and none when the
/// creature is gone, but its controller still draws and discards.
#[test]
fn connive() {
    for (card, gone) in [("Memnite", false), ("Forest", false), ("Memnite", true)] {
        let mut t = duel((&["Hypnotic Grifter"], &["Memnite", "Forest"]), (&[], &["Shock"]));
        t.activate(A, "Hypnotic Grifter", &[]);
        if gone {
            t.cast(B, "Shock", &[t.target("Hypnotic Grifter")]);
            t.resolve();
        }
        t.resolve();
        let this = |c: &&Choice| t.game.describe(c).contains(card);
        let c = t.options().iter().find(this).unwrap().clone();
        t.submit(c);
        assert!(t.in_graveyard(A, card) && t.hand_size(A) == 2);
        if gone {
            assert!(!t.lives("Hypnotic Grifter"));
        } else {
            let n = u32::from(card == "Memnite");
            assert_eq!(counters(&t, "Hypnotic Grifter", "+1/+1"), n);
        }
    }
}

/// Rules 613.1f, 701.60c: menace and "can't block" are abilities, and a later
/// effect takes both away.
#[test]
#[ignore = "card: \"cannot block\" is no ability"]
fn suspect() {
    let mut t = duel((&["Grizzly Bears"], &[]), (&[], &["Person of Interest", "Dress Down"]));
    let blockers = |t: &mut Table| {
        t.go_to_attackers();
        t.attack(&["Grizzly Bears"]);
        t.go_to_blockers();
        let person = |c: &&Choice| t.game.describe(c).contains("Person of Interest");
        t.options().iter().filter(person).count()
    };
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Person of Interest", &[]);
    assert!(t.now("Person of Interest").keywords.contains(&Keyword::Menace));
    t.go_to_turn(3, Step::PrecombatMain);
    let mut quiet = Table {
        game: t.game.clone(),
        log: vec![],
    };
    assert_eq!(blockers(&mut t), 0);
    quiet.cast_and_resolve(B, "Dress Down", &[]);
    assert!(!quiet.now("Person of Interest").keywords.contains(&Keyword::Menace));
    assert_eq!(blockers(&mut quiet), 1);
}

/// Rules 701.37a, 701.46a: a monstrous creature stays so without its counters
/// being counted, and adapting asks for the counters.
#[test]
fn monstrosity_and_adapt() {
    let mut t = duel((&["Gluttonous Cyclops", "Skitter Eel"], &[]), (&[], &[]));
    for turn in [1, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.activate(A, "Gluttonous Cyclops", &[]);
        t.resolve_all();
        t.activate(A, "Skitter Eel", &[]);
        t.activate(A, "Skitter Eel", &[]);
        t.resolve_all();
        assert_eq!((t.pt("Gluttonous Cyclops"), t.pt("Skitter Eel")), ((8, 7), (5, 5)));
    }
}

/// Rules 701.19a, 701.19c: it stays, tapped and healed, unless the spell says
/// that it cannot.
#[test]
fn regenerate() {
    let mut t = duel((&["Cudgel Troll"], &[]), (&[], &["Lightning Bolt", "Murder", "Terror"]));
    t.activate(A, "Cudgel Troll", &[]);
    t.resolve_all();
    t.cast_and_resolve(B, "Lightning Bolt", &[t.target("Cudgel Troll")]);
    assert!(t.object("Cudgel Troll").tapped && t.object("Cudgel Troll").damage == 0);
    t.activate(A, "Cudgel Troll", &[]);
    t.resolve_all();
    t.cast_and_resolve(B, "Terror", &[t.target("Cudgel Troll")]);
    assert!(t.in_graveyard(A, "Cudgel Troll"));
}

/// Rules 115.1, 701.41a: other creatures, and each only once.
#[test]
fn support() {
    let mut t = duel((&["Memnite"], &["Expedition Raptor"]), (&["Ornithopter"], &[]));
    t.cast(A, "Expedition Raptor", &[]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    let targets = |t: &Table| t.options().iter().filter(|c| matches!(c, Choice::Target(_))).count();
    assert_eq!(targets(&t), 2, "not itself");
    t.submit(Choice::Target(t.target("Memnite")));
    if t.asked() == "choose_target" {
        assert_eq!(targets(&t), 1);
        t.submit(Choice::Target(t.target("Ornithopter")));
    }
    t.resolve_all();
    assert_eq!((t.pt("Memnite"), t.pt("Ornithopter")), ((2, 2), (1, 3)));
}

/// Rules 603.10a, 704.3: the Equipment sees its creature die of its own
/// bonus.
#[test]
fn skullclamp() {
    let mut t = duel((&["Memnite", "Skullclamp"], &[]), (&[], &[]));
    t.activate(A, "Skullclamp", &[t.target("Memnite")]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Memnite"));
    assert_eq!(t.hand_size(A), 2);
}
