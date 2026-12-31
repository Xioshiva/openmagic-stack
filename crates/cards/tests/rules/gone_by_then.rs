//! What a card counts or names may be gone, changed or not there yet when it is looked at.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Answers with the first option until the stack is empty.
pub fn settle(t: &mut Table) {
    t.whatever();
    while !t.game.stack().is_empty() {
        t.resolve();
        t.whatever();
    }
}

/// Casts a spell and taps these creatures for it, then lands.
fn convoke(t: &mut Table, name: &str, targets: &[Target], helpers: &[&str]) {
    t.give_priority(A);
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    for x in targets {
        t.submit(Choice::Target(*x));
    }
    for name in helpers {
        let id = t.on_field(name);
        let helps = |c: &&Choice| matches!(c, Choice::Help { object, .. } if *object == id);
        let help = t.options().iter().find(helps).cloned();
        t.submit(help.expect("it can convoke"));
    }
    t.submit(Choice::AutoPay);
}

fn library(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).library.len()
}

/// The first creature attacks A and the second one C, while A holds a Lightning Bolt.
fn attack_two_players(name: &str) -> (Table, ObjectId) {
    let mut t = setup((&[name], &["Lightning Bolt"]), (&["Grizzly Bears", "Hill Giant"], &[]))
        .players(3)
        .field(C, &[])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    let (bears, giant) = (t.on_field("Grizzly Bears"), t.on_field("Hill Giant"));
    for (attacker, p) in [(bears, A), (giant, C)] {
        let defender = Target::Player(p);
        t.submit(Choice::Attack { attacker, defender });
    }
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    (t, bears)
}

/// The creatures that convoked a spell are remembered (rule 702.51c).
#[test]
#[ignore = "engine: forgets who convoked a spell as soon as it is paid for"]
fn it_convoked_this() {
    let mut t = duel((&["Grizzly Bears"], &["Venerated Loxodon"]), (&[], &[]));
    convoke(&mut t, "Venerated Loxodon", &[], &["Grizzly Bears"]);
    settle(&mut t);
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
}

/// Also the ones that died since.
#[test]
#[ignore = "engine: forgets who convoked a spell; card: counts only the creatures that are still there"]
fn two_convoked_this() {
    for shot in [false, true] {
        let mut t = duel(
            (&["Grizzly Bears", "Hill Giant"], &["Ancient Imperiosaur"]),
            (&[], &["Lightning Bolt"]),
        );
        let helpers = ["Grizzly Bears", "Hill Giant"];
        convoke(&mut t, "Ancient Imperiosaur", &[], &helpers);
        if shot {
            let bears = t.target("Grizzly Bears");
            t.cast(B, "Lightning Bolt", &[bears]);
            t.resolve();
        }
        settle(&mut t);
        assert_eq!(t.pt("Ancient Imperiosaur"), (10, 10));
    }
}

/// A creature that is gone connives too: its controller still draws and discards (rule 701.50b).
#[test]
#[ignore = "engine: forgets who convoked a spell; card: leaves out the creatures that are gone"]
fn it_connives_after_all() {
    for shot in [false, true] {
        let mut t = duel(
            (&["Grizzly Bears"], &["Lethal Scheme", "Forest", "Forest"]),
            (&["Hill Giant"], &["Lightning Bolt"]),
        );
        let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
        convoke(&mut t, "Lethal Scheme", &[giant], &["Grizzly Bears"]);
        if shot {
            t.cast(B, "Lightning Bolt", &[bears]);
            t.resolve();
        }
        let before = library(&t, A);
        settle(&mut t);
        assert_eq!((before - library(&t, A), t.hand_size(A)), (1, 2));
        assert!(!t.lives("Hill Giant"));
    }
}

/// It gives the counters it has at that moment, not one per counter on the creature.
#[test]
#[ignore = "engine: counts the counters of the wrong permanent, and too late"]
fn as_many_counters_as_the_enchantment() {
    let hand = ["Communal Brewing", "Grizzly Bears"];
    let mut t = setup((&[], &hand), (&[], &[])).players(3).start();
    t.cast(A, "Communal Brewing", &[]);
    t.resolve();
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Target(Target::Player(C)));
    settle(&mut t);
    assert_eq!((t.hand_size(B), t.hand_size(C)), (1, 1));
    assert_eq!(counters(&t, "Communal Brewing", "ingredient"), 3);
    t.cast(A, "Grizzly Bears", &[]);
    settle(&mut t);
    assert_eq!(t.pt("Grizzly Bears"), (5, 5));
}

/// It is still in the graveyard while its counters are counted (rule 614.12).
#[test]
#[ignore = "engine: a card that enters from the graveyard isn't counted there any more"]
fn the_troll_counts_itself() {
    let cards = ["Golgari Grave-Troll", "Memnite"];
    let mut s = setup_and((&[], &["Reanimate"]), (&[], &[]), &cards);
    s.seat(A).graveyard = cards.map(Into::into).into();
    let mut t = s.start();
    let troll = t.game.player(A).graveyard[0];
    t.cast_and_resolve(A, "Reanimate", &[Target::Object(troll)]);
    assert_eq!(counters(&t, "Golgari Grave-Troll", "+1/+1"), 2);
}

/// The same from exile: its own mana value is the greatest one there.
#[test]
#[ignore = "engine: a card that enters from exile isn't counted there any more"]
fn ulamog_counts_itself() {
    let name = "Ulamog, the Defiler";
    let mut t = duel((&[name], &["Cloudshift"]), (&[], &[]));
    let it = t.target(name);
    t.cast_and_resolve(A, "Cloudshift", &[it]);
    settle(&mut t);
    assert_eq!(counters(&t, name, "+1/+1"), 10);
}

/// An attacker that died in response was still attacking you.
#[test]
#[ignore = "card: counts only the attackers that are still there"]
fn a_dead_attacker_still_attacked() {
    let mut t = duel(
        (&["Mangara, the Diplomat"], &["Lightning Bolt"]),
        (&["Grizzly Bears", "Hill Giant"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Grizzly Bears", "Hill Giant"]);
    let before = library(&t, A);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Lightning Bolt", &[bears]);
    assert_eq!(before - library(&t, A), 1);
}

/// One of the attackers went for the Commando's controller, so B gets nothing, whatever happens to it.
#[test]
fn one_of_them_attacked_you() {
    for shot in [false, true] {
        let (mut t, bears) = attack_two_players("Firemane Commando");
        let before = library(&t, B);
        if shot {
            t.cast_and_resolve(A, "Lightning Bolt", &[Target::Object(bears)]);
        }
        t.resolve_all();
        assert_eq!(library(&t, B), before, "{shot}");
    }
}

/// The damage is only prevented if an opponent isn't attacked.
#[test]
fn everybody_is_attacked() {
    let (mut t, _) = attack_two_players("Suppressor Skyguard");
    t.resolve_all();
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), t.life(C)), (18, 17));

    let mut t = setup((&["Suppressor Skyguard"], &[]), (&["Grizzly Bears"], &[]))
        .players(3)
        .field(C, &[])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Grizzly Bears"]);
    t.resolve_all();
    t.to(Step::EndCombat);
    assert_eq!(t.life(A), 20);
}

/// The copy of a copy is a creature for good; only the Mirror turns back (rule 707.2).
#[test]
fn the_mirror_turns_back() {
    let mut t = duel((&["Grizzly Bears"], &["Cursed Mirror", "Clone"]), (&[], &[]));
    let bears = t.on_field("Grizzly Bears");
    let copies = |t: &mut Table, name: &str, what: ObjectId| {
        t.cast(A, name, &[]);
        t.resolve();
        while !t.has_priority() {
            let c = [Choice::Yes, Choice::Object(what)];
            let c = c.into_iter().find(|c| t.options().contains(c));
            t.submit(c.unwrap());
        }
    };
    copies(&mut t, "Cursed Mirror", bears);
    let both = t.all_on_field("Grizzly Bears");
    let mirror = *both.iter().find(|id| **id != bears).unwrap();
    copies(&mut t, "Clone", mirror);
    assert_eq!(t.all_on_field("Grizzly Bears").len(), 3);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.all_on_field("Cursed Mirror"), [mirror]);
    assert_eq!(t.all_on_field("Grizzly Bears").len(), 2);
}

/// The fourth card is exiled after it transformed, and doesn't turn it back (rule 701.27g).
#[test]
fn it_transforms_only_once() {
    let names = ["Grizzly Bears", "Hill Giant", "Memnite", "Ornithopter"];
    let mut t = duel((&["Profane Procession"], &[]), (&names, &[]));
    let exile = |t: &mut Table, name: &str| {
        let what = t.target(name);
        t.activate(A, "Profane Procession", &[what]);
    };
    for name in &names[..2] {
        exile(&mut t, name);
        t.resolve();
    }
    t.go_to_turn(3, Step::PrecombatMain);
    for name in &names[2..] {
        exile(&mut t, name);
    }
    for _ in 0..2 {
        t.resolve();
        assert_eq!(t.all_on_field("Tomb of the Dusk Rose").len(), 1);
    }
    assert!(names.iter().all(|n| t.in_exile(n)));
}

/// It comes back at the end of its owner's turn, not at the end of this one.
#[test]
fn the_wanderer_gives_it_back() {
    let mut t = duel((&["The Eternal Wanderer"], &[]), (&["Grizzly Bears"], &[]));
    t.give_priority(A);
    let up = t.activations("The Eternal Wanderer")[0].clone();
    t.submit(up);
    let bears = t.target("Grizzly Bears");
    t.submit(Choice::Target(bears));
    t.resolve_all();
    t.go_to_turn(2, Step::PostcombatMain);
    assert!(t.in_exile("Grizzly Bears"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears"));
}

/// Until the end of A's next turn.
#[test]
fn the_ring_is_borrowed() {
    let mut t = duel((&["Treasure Nabber"], &[]), (&["Sol Ring"], &[]));
    t.give_priority(B);
    let ring = t.on_field("Sol Ring");
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == ring);
    let tap = t.options().iter().find(taps).cloned();
    t.submit(tap.unwrap());
    settle(&mut t);
    assert_eq!(t.now("Sol Ring").controller, A);
    t.go_to_turn(3, Step::PostcombatMain);
    assert_eq!(t.now("Sol Ring").controller, A);
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.now("Sol Ring").controller, B);
}

/// A sacrifices B's creature, so it is in B's graveyard when both get one back.
#[test]
fn a_borrowed_sacrifice() {
    let hand = ["Infernal Offering", "Act of Treason"];
    let mut t = duel((&[], &hand), (&["Grizzly Bears"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Act of Treason", &[bears]);
    t.cast(A, "Infernal Offering", &[]);
    settle(&mut t);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 0));
    assert_eq!(t.now("Grizzly Bears").controller, B);
}

/// The one with the greatest power is looked for when it resolves, and only one of two is lost.
#[test]
fn one_of_the_biggest() {
    let theirs = ["Grizzly Bears", "Hill Giant", "Hill Giant", "Memnite"];
    let mut t = duel((&["Air Elemental"], &["Will of the Abzan"]), (&theirs, &[]));
    let id = t.in_hand(A, "Will of the Abzan");
    t.submit(Choice::Cast(id));
    t.submit(Choice::Mode(0));
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    t.resolve();
    assert_eq!((t.player_to_act(), t.options().len()), (B, 2));
    settle(&mut t);
    assert_eq!((t.life(B), t.all_on_field("Hill Giant").len()), (17, 1));
}
