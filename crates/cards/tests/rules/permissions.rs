//! Real cards that are cast from unusual places or for unusual costs: emerge,
//! harmonize, encore, ripple, and "you may cast ...".

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn buried(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}
fn untapped(t: &Table, p: PlayerId) -> usize {
    let mine = t.game.battlefield().iter().map(|id| t.game.object(*id).unwrap());
    mine.filter(|o| o.owner == p && !o.tapped).count()
}
/// Answers with the first option until this is asked.
fn go_on_to(t: &mut Table, question: &str) {
    t.until(|t| t.asked() == question);
}

/// Starts casting this card in the way with this number.
fn by_way(t: &mut Table, name: &str, n: usize) {
    let view = t.game.view(t.player_to_act());
    let ways: Vec<_> = view.casting.iter().filter(|w| t.game.name(w.object) == name).collect();
    assert!(ways.len() > n, "{ways:?}");
    let (id, by) = (ways[n].object, ways[n].way);
    let is = |c: &&Choice| match c {
        Choice::Cast(x) => (*x, 0) == (id, by),
        Choice::CastAs { object, way, .. } => (*object, *way) == (id, by),
        _ => false,
    };
    t.submit(t.options().iter().find(is).unwrap().clone());
}

/// Sacrificing Hill Giant (mana value 4) pays {4} of the {5}, not of the {U}{U}. The
/// ability triggers although the creature is still a spell.
#[test]
fn elder_deep_fiend() {
    let mut t = duel((&["Hill Giant"], &["Elder Deep-Fiend"]), (&["Serra Angel"], &[]));
    t.to(Step::PrecombatMain);
    let before = untapped(&t, A);
    let angel = t.target("Serra Angel");
    t.cast_by(A, "Elder Deep-Fiend", "emerge");
    t.until(|t| t.options().contains(&Choice::Target(angel)));
    t.submit(Choice::Target(angel));
    t.submit(Choice::Done);
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.lives("Elder Deep-Fiend"));
    assert_eq!(untapped(&t, A), before - 1 - 3 + 1);
    assert!(t.object("Serra Angel").tapped);
}

/// Tapping a creature with power 3 takes {3} off the {5}. The card is exiled then.
#[test]
fn channeled_dragonfire() {
    let s = setup((&["Hill Giant"], &[]), (&[], &["Channeled Dragonfire"]));
    let mut t = buried(s, A, &["Channeled Dragonfire"]).start();
    t.give_priority(A);
    assert_eq!(t.ways("Channeled Dragonfire").len(), 2);
    let before = untapped(&t, A);
    let face = Target::Player(B);
    by_way(&mut t, "Channeled Dragonfire", 1);
    t.until(|t| t.options().contains(&Choice::Target(face)));
    t.submit(Choice::Target(face));
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(B), untapped(&t, A)), (18, before - 1 - 4));
    assert!(t.object("Hill Giant").tapped);
    assert!(t.in_exile("Channeled Dragonfire"));
}

/// The token made by encore enters, attacks, and is sacrificed. What Impulsivity
/// casts comes from any graveyard and is exiled then.
#[test]
fn impulsivity() {
    let s = setup((&[], &[]), (&[], &["Divination", "Impulsivity"]));
    let s = buried(s, A, &["Impulsivity"]);
    let mut t = buried(s, B, &["Divination"]).start();
    t.to(Step::PrecombatMain);
    let hand = t.hand_size(A);
    let encore = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == "Impulsivity");
    let encore = t.options().iter().find(encore).unwrap().clone();
    t.submit(encore);
    t.whatever();
    t.resolve();
    go_on_to(&mut t, "may_cast");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 2);
    assert!(t.in_exile("Divination") && t.in_exile("Impulsivity"));
    assert!(t.lives("Impulsivity"));
    t.go_to_attackers();
    let attack = Choice::Attack {
        attacker: t.on_field("Impulsivity"),
        defender: Target::Player(B),
    };
    assert_eq!(t.options().len(), 1, "it has to attack");
    t.submit(attack);
    t.whatever();
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.lives("Impulsivity"));
}

/// A copy that is cast with ripple ripples itself. The rest goes to the bottom.
#[test]
fn surging_flame() {
    let mut t = real(&["Surging Flame", "Divination"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Surging Flame"])
        .library_size(A, 20)
        .on_top(A, &["Divination", "Surging Flame"])
        .start();
    let face = Target::Player(B);
    t.cast(A, "Surging Flame", &[face]);
    let mut asked = 0;
    while !t.game.stack().is_empty() {
        if t.asked() == "priority" {
            t.pass();
        } else if t.options().contains(&Choice::Target(face)) {
            t.submit(Choice::Target(face));
        } else {
            asked += 1;
            t.submit(t.options()[0].clone());
        }
    }
    assert_eq!(t.life(B), 16, "{asked}");
    assert_eq!(t.game.player(A).library.len(), 20 - 1 + 2);
}

/// Every spell from the hand is free, also when it is not a creature, but none
/// from the graveyard.
#[test]
fn omniscience() {
    let s = setup((&["Omniscience"], &["Serra Angel"]), (&[], &["Divination"]));
    let mut t = buried(s, A, &["Divination"]).start();
    t.to(Step::PrecombatMain);
    assert!(!t.castable("Divination"));
    let before = untapped(&t, A);
    by_way(&mut t, "Serra Angel", 1);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Serra Angel"));
    assert_eq!(untapped(&t, A), before + 1);
}

/// Life for the mana value, and lands from the top of the library as the land for
/// the turn.
#[test]
fn bolass_citadel() {
    let mut t = real(&["Bolas's Citadel", "Serra Angel"])
        .field(A, &["Bolas's Citadel"])
        .library_size(A, 9)
        .on_top(A, &["Serra Angel", "Forest", "Forest"])
        .start();
    t.go_to_turn(3, Step::PrecombatMain);
    // The Angel was drawn.
    let land = |t: &Table| {
        let is = |c: &&Choice| matches!(c, Choice::PlayLand(_) | Choice::PlayLandAs { .. });
        t.options().iter().find(is).cloned()
    };
    t.submit(land(&t).unwrap());
    assert!(t.lives("Forest") && land(&t).is_none());

    let mut t = real(&["Bolas's Citadel", "Serra Angel"])
        .field(A, &["Bolas's Citadel"])
        .library_size(A, 9)
        .on_top(A, &["Forest", "Serra Angel"])
        .start();
    t.go_to_turn(3, Step::PrecombatMain);
    by_way(&mut t, "Serra Angel", 0);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 15);
    assert!(t.lives("Serra Angel"));
}

/// Paying {3} finds the instant with mana value 3 and nothing else. It is cast for
/// free from the other player's graveyard and exiled then.
#[test]
fn halo_forager() {
    for x in [2, 3] {
        let s = setup((&[], &["Halo Forager"]), (&["Hill Giant"], &["Murder", "Counterspell"]));
        let mut t = buried(s, B, &["Murder"]).start();
        t.to(Step::PrecombatMain);
        t.cast(A, "Halo Forager", &[]);
        t.resolve();
        t.resolve();
        t.submit(Choice::Yes);
        t.submit(Choice::Number(x));
        t.whatever();
        t.resolve_all();
        t.whatever();
        t.resolve_all();
        assert_eq!(t.lives("Hill Giant"), x == 2);
        assert_eq!(t.in_exile("Murder"), x == 3);
    }
}

/// One spell in each of your own turns, and it is exiled then.
#[test]
fn kess_dissident_mage() {
    let s = setup((&["Kess, Dissident Mage"], &[]), (&[], &["Divination", "Murder"]));
    let mut t = buried(s, A, &["Divination", "Divination", "Murder"]).start();
    t.to(Step::PrecombatMain);
    assert_eq!(t.ways("Divination").len(), 2);
    by_way(&mut t, "Divination", 0);
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile("Divination"));
    assert!(!t.castable("Divination") && !t.castable("Murder"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Murder"));
}

/// Any player may cast small creatures for free whenever they could cast an instant.
#[test]
fn aluren() {
    let mut t = real(&["Aluren", "Grizzly Bears", "Hill Giant"])
        .field(A, &["Aluren"])
        .hand(B, &["Grizzly Bears", "Hill Giant"])
        .start();
    t.give_priority(B);
    assert!(t.castable("Grizzly Bears") && !t.castable("Hill Giant"));
    by_way(&mut t, "Grizzly Bears", 0);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.now("Grizzly Bears").controller, B);
}

/// It asks for a card that shares a colour with the spell, for each player.
#[test]
fn dream_halls() {
    let mut t = real(&["Dream Halls", "Serra Angel", "Divination", "Counterspell", "Disenchant"])
        .field(A, &["Dream Halls"])
        .hand(A, &["Serra Angel", "Divination"])
        .hand(B, &["Counterspell", "Divination", "Disenchant"])
        .start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Serra Angel") && !t.castable("Divination"));
    t.go_to_turn(4, Step::PrecombatMain);
    t.give_priority(B);
    assert!(t.castable("Divination") && !t.castable("Disenchant"));
    let hand = t.hand_size(B);
    by_way(&mut t, "Divination", 0);
    t.whatever();
    assert!(t.in_graveyard(B, "Counterspell"));
    t.resolve_all();
    assert_eq!(t.hand_size(B), hand - 2 + 2);
}

/// Landfall: this one card, this turn, for its cost. It is not kicked then.
#[test]
fn skyclave_shade() {
    let s = setup((&[], &["Forest"]), (&[], &["Skyclave Shade", "Hill Giant"]));
    let mut t = buried(s, A, &["Skyclave Shade", "Hill Giant"]).start();
    t.to(Step::PrecombatMain);
    assert!(!t.castable("Skyclave Shade"));
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    let land = t.options().iter().find(land).unwrap().clone();
    t.submit(land);
    t.resolve_all();
    assert!(t.castable("Skyclave Shade") && !t.castable("Hill Giant"));
    t.to(Step::End);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Skyclave Shade"));
}

/// "If an instant or sorcery spell cast this way": an artifact is not exiled.
#[test]
fn scholar_of_the_lost_trove() {
    for (name, exiled) in [("Divination", true), ("Ornithopter", false)] {
        let s = setup(
            (&[], &["Scholar of the Lost Trove"]),
            (&[], &["Divination", "Ornithopter", "Counterspell"]),
        );
        let mut t = buried(s, A, &[name]).start();
        t.to(Step::PrecombatMain);
        t.cast(A, "Scholar of the Lost Trove", &[]);
        t.resolve();
        t.whatever();
        t.resolve();
        t.whatever();
        assert_eq!(t.game.stack().len(), 1);
        let spell = t.game.stack()[0].id;
        t.cast_and_resolve(B, "Counterspell", &[Target::Object(spell)]);
        assert_eq!((t.in_exile(name), t.in_graveyard(A, name)), (exiled, !exiled));
    }
}

/// Up to two sorceries of the top six, and the rest goes to the bottom.
#[test]
fn collected_conjuring() {
    let mut t = real(&["Collected Conjuring", "Divination", "Murder", "Hill Giant"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Collected Conjuring"])
        .library_size(A, 20)
        .on_top(
            A,
            &[
                "Divination",
                "Murder",
                "Divination",
                "Divination",
                "Hill Giant",
                "Forest",
            ],
        )
        .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Collected Conjuring", &[]);
    t.resolve();
    let mut cast = 0;
    while t.asked() == "may_cast" {
        t.submit(t.options()[0].clone());
        cast += 1;
    }
    assert_eq!((cast, t.game.stack().len()), (2, 2));
    assert_eq!(t.game.player(A).library.len(), 20 + 6 - 2);
    assert!(!t.in_exile("Murder"));
    t.resolve_all();
    assert_eq!(t.hand_size(A), 4);
}

/// Each outlaw creature card gets its own encore cost.
#[test]
fn graywaters_fixer() {
    let s = setup(
        (&["Graywater's Fixer"], &[]),
        (&[], &["Zulaport Cutthroat", "Hill Giant"]),
    );
    let mut t = buried(s, A, &["Zulaport Cutthroat", "Hill Giant"]).start();
    t.to(Step::PrecombatMain);
    let encore = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.object(*object).unwrap().zone == Zone::Graveyard);
    assert_eq!(t.options().iter().filter(encore).count(), 1);
}
