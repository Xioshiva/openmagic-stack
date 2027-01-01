//! More cards that are played less often, where the order of things matters.

use crate::by_hand_more::*;
use crate::cards_8000::{steer, tapped_lands};
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn kind(t: &Table, name: &str, k: Keyword) -> bool {
    t.now(name).keywords.contains(&k)
}

/// Uses a mana ability.
fn tap(t: &mut Table, name: &str) {
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == name);
    let one = t.options().iter().find(of).unwrap().clone();
    t.submit(one);
}

fn main_phase_of_turn(t: &mut Table, turn: u32) {
    t.go_to_turn(turn, Step::PrecombatMain);
}

/// The spell goes to the pool, and another one comes out of it.
#[test]
fn knowledge_pool() {
    let mut t = setup_and(
        (&[], &["Knowledge Pool", "Shock"]),
        (&[], &[]),
        &["Craw Wurm", "Grizzly Bears", "Forest"],
    )
    .on_top(A, &["Craw Wurm", "Forest", "Forest"])
    .on_top(B, &["Grizzly Bears", "Forest", "Forest"])
    .start();
    t.cast_and_resolve(A, "Knowledge Pool", &[]);
    assert!(t.in_exile("Craw Wurm") && t.in_exile("Grizzly Bears"));
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve();
    assert!(!t.has_priority());
    steer(&mut t, &["Grizzly Bears"]);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
    assert!(t.in_exile("Shock") && t.life(B) == 20);
}

/// Only a card of the same type, and everything else goes to the bottom.
#[test]
fn possibility_storm() {
    let mut t = setup_and(
        (&["Possibility Storm"], &["Grizzly Bears"]),
        (&[], &[]),
        &["Craw Wurm", "Shock", "Forest"],
    )
    .on_top(A, &["Shock", "Forest", "Craw Wurm"])
    .start();
    let before = t.game.player(A).library.len();
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert!(t.lives("Craw Wurm") && !t.lives("Grizzly Bears"));
    assert!(!t.in_exile("Shock") && !t.in_exile("Grizzly Bears"));
    // One more than before, and the one that was cast is not there.
    assert_eq!(t.game.player(A).library.len(), before);
}

#[test]
fn grindstone() {
    let mut t = setup_and(
        (&["Grindstone"], &[]),
        (&[], &[]),
        &["Grizzly Bears", "Craw Wurm", "Shock", "Forest"],
    )
    .on_top(
        B,
        &[
            "Grizzly Bears",
            "Craw Wurm",
            "Craw Wurm",
            "Grizzly Bears",
            "Shock",
            "Craw Wurm",
            "Grizzly Bears",
        ],
    )
    .start();
    t.activate(A, "Grindstone", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.game.player(B).graveyard.len(), 6);
}

/// To the left: everybody gets what the next player has.
#[test]
fn aminatou() {
    let mut t = duel(
        (&["Aminatou, the Fateshifter", "Grizzly Bears"], &[]),
        (&["Hill Giant"], &[]),
    );
    for turn in [1, 3, 5] {
        main_phase_of_turn(&mut t, turn);
        let up = t.activations("Aminatou, the Fateshifter")[0].clone();
        t.submit(up);
        finish(&mut t, true);
    }
    assert_eq!(counters(&t, "Aminatou, the Fateshifter", "loyalty"), 6);
    main_phase_of_turn(&mut t, 7);
    let last = t.activations("Aminatou, the Fateshifter").last().unwrap().clone();
    t.submit(last);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, B, "Grizzly Bears")), (1, 1));
    assert!(!t.lives("Aminatou, the Fateshifter"));
}

/// One Dragon of all colours gets five counters, and that isn't five Dragons.
#[test]
fn call_the_spirit_dragons() {
    for wins in [false, true] {
        let five = [
            "The Ur-Dragon",
            "The Ur-Dragon",
            "The Ur-Dragon",
            "The Ur-Dragon",
            "The Ur-Dragon",
        ];
        let all = ["Shivan Dragon", "Call the Spirit Dragons", "Mirror Gallery"];
        let field = [&all[..], &five[..if wins { 5 } else { 1 }]].concat();
        let mut t = duel((&field, &[]), (&[], &[]));
        t.go_to_turn(3, Step::Upkeep);
        if !wins {
            steer(&mut t, &["Shivan Dragon"]);
            assert_eq!(counters(&t, "Shivan Dragon", "+1/+1"), 1);
            assert_eq!(counters(&t, "The Ur-Dragon", "+1/+1"), 4);
            assert!(kind(&t, "Shivan Dragon", Keyword::Indestructible));
            continue;
        }
        // Another one each time.
        let mut named = vec![];
        while t.game.decision().is_some() && !(t.has_priority() && t.game.stack().is_empty()) {
            if t.has_priority() {
                t.pass();
                continue;
            }
            let fresh = |c: &&Choice| !named.contains(*c) && !matches!(c, Choice::Done);
            let c = t.options().iter().find(fresh).unwrap().clone();
            named.push(c.clone());
            t.submit(c);
        }
        assert!(t.game.decision().is_none() && t.life(B) > 0);
    }
}

/// Six together, from the hand and from the graveyard, and both are exiled.
#[test]
fn invoke_calamity() {
    let mut t = setup(
        (&[], &["Invoke Calamity", "Lava Axe", "Lightning Bolt"]),
        (&[], &["Shock"]),
    );
    t.seat(A).graveyard = vec!["Shock".into()];
    let mut t = t.start();
    t.cast(A, "Invoke Calamity", &[]);
    t.resolve();
    steer(&mut t, &["Lava Axe", "Shock"]);
    assert!(t.in_exile("Invoke Calamity") && t.in_exile("Lava Axe") && t.in_exile("Shock"));
    assert!(t.holds(A, "Lightning Bolt"));
}

/// Paying twice gives two of the three.
#[test]
fn tranquil_frillback() {
    let mut t = duel((&[], &["Tranquil Frillback"]), (&["Sol Ring"], &[]));
    t.cast(A, "Tranquil Frillback", &[]);
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        if t.has_priority() {
            continue;
        }
        let numbers = t.options().iter().any(|c| matches!(c, Choice::Number(_)));
        match numbers {
            true if t.options().contains(&Choice::Number(2)) => t.submit(Choice::Number(2)),
            _ => t.submit(t.options()[0].clone()),
        }
    }
    assert!(!t.lives("Sol Ring"));
    assert_eq!(tapped_lands(&t, A), 5);
    assert_eq!(t.life(A), 20);
}

/// Mana from an artifact makes a spell quick, and so it can't be answered.
#[test]
fn shadow_the_hedgehog() {
    for artifact in [false, true] {
        let mut t = duel(
            (&["Shadow the Hedgehog", "Sol Ring"], &["Hill Giant", "Shock"]),
            (&[], &["Shock"]),
        );
        if artifact {
            tap(&mut t, "Sol Ring");
        }
        t.cast(A, "Hill Giant", &[]);
        let used = t.object("Sol Ring").tapped;
        t.pass();
        assert_eq!(t.castable("Shock"), !used);
        assert!(used || !artifact);
        t.resolve_all();
        let hand = t.hand_size(A);
        t.cast_and_resolve(A, "Shock", &[t.target("Shadow the Hedgehog")]);
        assert_eq!(t.hand_size(A), hand);
    }
}

/// The rest of the graveyard pays for it, and it is exiled when it dies.
#[test]
fn osteomancer_adept() {
    let mut t = setup_and(
        (&["Osteomancer Adept"], &["Lightning Bolt"]),
        (&[], &[]),
        &["Grizzly Bears", "Shock"],
    );
    t.seat(A).graveyard = ["Grizzly Bears", "Shock", "Shock", "Shock"].map(String::from).to_vec();
    let mut t = t.start();
    assert!(!casts(&t, "Grizzly Bears"));
    t.activate(A, "Osteomancer Adept", &[]);
    t.resolve_all();
    assert!(casts(&t, "Grizzly Bears") && !casts(&t, "Shock"));
    cast_from_anywhere(&mut t, "Grizzly Bears");
    finish(&mut t, true);
    assert_eq!(counters(&t, "Grizzly Bears", "finality"), 1);
    assert!(t.in_exile("Shock") && t.game.player(A).graveyard.is_empty());
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Lightning Bolt", &[bears]);
    assert!(t.in_exile("Grizzly Bears"));
}

fn casts(t: &Table, name: &str) -> bool {
    let of = |c: &Choice| match c {
        Choice::Cast(o) | Choice::CastAs { object: o, .. } => t.game.name(*o) == name,
        _ => false,
    };
    t.options().iter().any(of)
}

/// The creature goes to the one who cast the spell, and the spell hits them.
#[test]
fn sudden_substitution() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Sudden Substitution"]),
        (&["Craw Wurm"], &["Lava Axe"]),
    );
    main_phase_of_turn(&mut t, 2);
    t.cast(B, "Lava Axe", &[Target::Player(A)]);
    t.give_priority(A);
    let axe = t.game.stack()[0].id;
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Sudden Substitution", &[Target::Object(axe), bears]);
    t.resolve();
    while !t.has_priority() {
        let other = at(B);
        let c = if t.options().contains(&other) {
            other
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 15));
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
}

#[test]
fn mechtitan_core() {
    let parts = ["Ornithopter", "Memnite", "Smuggler's Copter", "Ornithopter"];
    let mut t = duel((&[&["Mechtitan Core"], &parts[..]].concat(), &["Murder"]), (&[], &[]));
    let c = t.activations("Mechtitan Core");
    t.submit(c[0].clone());
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.pt("Mechtitan"), (10, 10));
    assert!(t.in_exile("Memnite") && t.in_exile("Mechtitan Core"));
    let it = t.target("Mechtitan");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert_eq!(mine(&t, A, "Ornithopter"), 2);
    assert!(t.object("Memnite").tapped && t.lives("Smuggler's Copter"));
    assert!(t.in_exile("Mechtitan Core"));
}

/// The second spell waits four turns, and a copy happens at once.
#[test]
fn taigam() {
    let mut t = duel((&["Taigam, Master Opportunist"], &["Shock", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast(A, "Shock", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!(t.life(B), 16);
    assert!(t.in_exile("Shock"));
    t.go_to_turn(7, Step::PrecombatMain);
    assert_eq!(t.life(B), 16);
    t.to(Step::End);
    while t.game.turn() < 9 || t.game.step() != Step::PrecombatMain {
        match t.has_priority() {
            true => t.pass(),
            false => t.submit(if t.options().contains(&at(B)) {
                at(B)
            } else {
                t.options()[0].clone()
            }),
        }
    }
    assert_eq!(t.life(B), 14);
}

#[test]
fn clockspinning() {
    for more in [true, false] {
        let mut t = duel((&["Trenzalore Clocktower"], &["Clockspinning"]), (&[], &[]));
        tap(&mut t, "Trenzalore Clocktower");
        assert_eq!(counters(&t, "Trenzalore Clocktower", "time"), 1);
        let tower = t.target("Trenzalore Clocktower");
        t.cast(A, "Clockspinning", &[]);
        while !t.has_priority() {
            // Without buyback.
            let c = match t.kind() {
                DecisionKind::ChooseTarget { .. } => Choice::Target(tower),
                DecisionKind::PayMana { .. } => Choice::AutoPay,
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        t.resolve();
        let asked = t.options().to_vec();
        if t.has_priority() {
            panic!("nothing was asked");
        }
        t.submit(asked[usize::from(more)].clone());
        while !t.has_priority() {
            t.whatever();
        }
        let n = counters(&t, "Trenzalore Clocktower", "time");
        assert_eq!(n, if more { 2 } else { 0 }, "{asked:?}");
    }
}

/// What it chose is a Treasure only while it is there.
#[test]
fn kitesail_larcenist() {
    let mut t = duel(
        (&["Sol Ring"], &["Kitesail Larcenist", "Murder"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast(A, "Kitesail Larcenist", &[]);
    steer(&mut t, &["Sol Ring", "Craw Wurm"]);
    for n in ["Sol Ring", "Craw Wurm"] {
        let now = t.now(n);
        assert!(
            now.subtypes.contains("Treasure") && !now.types.contains(&CardType::Creature),
            "{n}"
        );
        assert!(now.types.contains(&CardType::Artifact));
    }
    assert!(!t.now("Craw Wurm").subtypes.contains("Wurm"));
    let it = t.target("Kitesail Larcenist");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert_eq!(t.pt("Craw Wurm"), (6, 4));
    assert!(!t.now("Sol Ring").subtypes.contains("Treasure"));
}

/// Two copies, one after the other, and both are gone at the end.
#[test]
fn calamity_galloping_inferno() {
    let mut t = duel((&["Calamity, Galloping Inferno", "Grizzly Bears"], &[]), (&[], &[]));
    t.activate(A, "Calamity, Galloping Inferno", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    t.attack(&["Calamity, Galloping Inferno"]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 3);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 12);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
}

#[test]
fn faerie_artisans() {
    let mut t = duel((&["Faerie Artisans"], &[]), (&[], &["Grizzly Bears", "Craw Wurm"]));
    main_phase_of_turn(&mut t, 2);
    t.cast_and_resolve(B, "Grizzly Bears", &[]);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
    t.cast_and_resolve(B, "Craw Wurm", &[]);
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, A, "Craw Wurm")), (0, 1));
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
}

/// The one that was sacrificed doesn't come back.
#[test]
fn deadly_brew() {
    let mut t = setup_and(
        (&["Grizzly Bears"], &["Deadly Brew"]),
        (&["Craw Wurm"], &[]),
        &["Hill Giant", "Shock"],
    );
    t.seat(A).graveyard = vec!["Hill Giant".into(), "Shock".into()];
    let mut t = t.start();
    t.cast(A, "Deadly Brew", &[]);
    t.resolve();
    let offered = |t: &Table, n: &str| {
        t.options()
            .iter()
            .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == n))
    };
    while !t.has_priority() {
        if offered(&t, "Hill Giant") {
            assert!(!offered(&t, "Grizzly Bears") && !offered(&t, "Shock"));
            choose(&mut t, "Hill Giant");
            continue;
        }
        t.submit(t.options()[0].clone());
    }
    assert!(t.holds(A, "Hill Giant") && !t.lives("Craw Wurm") && !t.lives("Grizzly Bears"));
}

#[test]
fn olorins_searing_light() {
    for mastery in [false, true] {
        let mut t = setup_and(
            (&[], &["Olórin's Searing Light"]),
            (&["Craw Wurm", "Grizzly Bears"], &[]),
            &["Shock"],
        );
        if mastery {
            t.seat(A).graveyard = vec!["Shock".into(), "Shock".into()];
        }
        let mut t = t.start();
        t.cast(A, "Olórin's Searing Light", &[]);
        finish(&mut t, true);
        assert!(t.in_exile("Craw Wurm") && t.lives("Grizzly Bears"));
        assert_eq!(t.life(B), if mastery { 14 } else { 20 });
    }
}

/// Each of the three answers, and what is then left of the turn.
#[test]
fn fatespinner() {
    for n in 0..3 {
        let mut t = duel((&["Fatespinner"], &[]), (&[], &["Forest"]));
        t.go_to_turn(2, Step::Upkeep);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        let c = t.options().to_vec();
        assert_eq!(c.len(), 3);
        t.submit(c[n].clone());
        let (mut steps, mut hand) = (vec![], 0);
        while t.game.turn() == 2 {
            if steps.last() != Some(&t.game.step()) {
                steps.push(t.game.step());
            }
            hand = t.hand_size(B);
            match t.has_priority() {
                true => t.pass(),
                false => t.submit(t.options().last().unwrap().clone()),
            }
        }
        let has = |s| steps.contains(&s);
        let seen = (
            hand == 2,
            has(Step::PrecombatMain) || has(Step::PostcombatMain),
            has(Step::BeginCombat),
        );
        let missing = [!seen.0, !seen.1, !seen.2];
        assert_eq!(missing.iter().filter(|x| **x).count(), 1, "{n}: {steps:?} {hand}");
    }
}

#[test]
fn blightwing_bandit() {
    let mut t = setup_and(
        (&["Blightwing Bandit"], &["Shock", "Shock"]),
        (&[], &[]),
        &["Craw Wurm", "Forest"],
    )
    .on_top(B, &["Forest", "Craw Wurm"])
    .start();
    main_phase_of_turn(&mut t, 2);
    t.cast(A, "Shock", &[Target::Player(B)]);
    finish(&mut t, true);
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.game.player(A).hand.len(), 0);
    main_phase_of_turn(&mut t, 3);
    let wurm = t.game.exile()[0];
    assert!(t.game.exile().len() == 1 && t.options().contains(&Choice::Cast(wurm)));
    t.submit(Choice::Cast(wurm));
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// Half of three is one card for each, and no damage.
#[test]
fn sokrates() {
    let mut t = duel((&["Sokrates, Athenian Teacher", "Hill Giant"], &[]), (&[], &[]));
    let giant = t.target("Hill Giant");
    t.activate(A, "Sokrates, Athenian Teacher", &[giant]);
    t.resolve_all();
    let (a, b) = (t.hand_size(A), t.hand_size(B));
    t.attack(&["Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(A) - a, t.hand_size(B) - b), (20, 1, 1));
}

#[test]
fn sidisi() {
    let mut t = setup_and(
        (&["Sidisi, Regent of the Mire", "Memnite", "Grizzly Bears"], &[]),
        (&[], &[]),
        &["Llanowar Elves", "Hill Giant", "Gray Ogre"],
    );
    t.seat(A).graveyard = ["Hill Giant", "Gray Ogre", "Llanowar Elves"].map(String::from).to_vec();
    let mut t = t.start();
    let c = t.activations("Sidisi, Regent of the Mire")[0].clone();
    t.submit(c);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" | "choose_number" => Choice::Number(2),
            "choose_target" => {
                assert_eq!(t.options().len(), 1, "{:?}", t.options());
                t.options()[0].clone()
            }
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(t.lives("Gray Ogre") && !t.lives("Grizzly Bears") && t.lives("Memnite"));
}

/// The chosen one and Zenos stay as they are, and Zenos turns over later.
#[test]
fn zenos() {
    let mut t = duel(
        (&["Hill Giant"], &["Zenos yae Galvus", "Murder"]),
        (&["Craw Wurm", "Llanowar Elves"], &[]),
    );
    t.cast(A, "Zenos yae Galvus", &[]);
    steer(&mut t, &["Craw Wurm"]);
    assert_eq!(
        (t.pt("Craw Wurm"), t.pt("Hill Giant"), t.pt("Zenos yae Galvus")),
        ((6, 4), (1, 1), (4, 4))
    );
    assert!(!t.lives("Llanowar Elves"));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Murder", &[wurm]);
    finish(&mut t, true);
    assert_eq!(t.pt("Shinryu, Transcendent Rival"), (8, 8));
    t.leave(B);
    assert!(t.game.decision().is_none() && t.life(A) == 20);
}

/// A land goes on, and the next one that isn't ends it.
#[test]
fn sin() {
    let mut t = setup_and((&[], &["Sin, Spira's Punishment"]), (&[], &[]), &["Craw Wurm", "Shock"]);
    t.seat(A).graveyard = ["Forest", "Forest", "Craw Wurm", "Shock"].map(String::from).to_vec();
    let mut t = t.start();
    let before = mine(&t, A, "Forest");
    t.cast(A, "Sin, Spira's Punishment", &[]);
    finish(&mut t, true);
    let left = t.game.player(A).graveyard.len();
    assert!(t.in_graveyard(A, "Shock"));
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    assert!(t.object("Craw Wurm").tapped);
    assert_eq!(mine(&t, A, "Forest") - before + 1 + left, 4);
}

#[test]
fn sothera() {
    let mut t = duel(
        (&["Sothera, the Supervoid", "Grizzly Bears"], &["Murder"]),
        (&["Craw Wurm"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Murder", &[bears]);
    finish(&mut t, true);
    assert!(t.in_exile("Craw Wurm"));
    t.to(Step::End);
    finish(&mut t, true);
    assert!(!t.lives("Sothera, the Supervoid"));
    assert_eq!((mine(&t, A, "Craw Wurm"), t.pt("Craw Wurm")), (1, (8, 6)));
}

/// It comes in as a creature, so its own number doesn't matter.
#[test]
fn displaced_dinosaurs() {
    let mut t = duel(
        (
            &["Displaced Dinosaurs"],
            &["Sol Ring", "Grizzly Bears", "Isamaru, Hound of Konda"],
        ),
        (&[], &[]),
    );
    for n in ["Sol Ring", "Grizzly Bears", "Isamaru, Hound of Konda"] {
        t.cast_and_resolve(A, n, &[]);
    }
    assert_eq!((t.pt("Sol Ring"), t.pt("Grizzly Bears")), ((7, 7), (2, 2)));
    assert_eq!(t.pt("Isamaru, Hound of Konda"), (7, 7));
    let dog = t.now("Isamaru, Hound of Konda");
    assert!(dog.subtypes.contains("Dinosaur") && dog.subtypes.contains("Dog"));
    assert!(t.now("Sol Ring").types.contains(&CardType::Artifact));
}

#[test]
fn rose() {
    let mut t = duel((&["Rose, Cutthroat Raider", "Grizzly Bears"], &[]), (&[], &[]));
    t.attack(&["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert_eq!(mine(&t, A, "Junk"), 1);
    t.activate(A, "Junk", &[]);
    assert!(!t.lives("Junk"));
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 1);
}

/// Who was there before comes back, and what was just sacrificed doesn't.
#[test]
fn bringer_of_the_last_gift() {
    let mut t = setup_and(
        (&["Grizzly Bears"], &["Bringer of the Last Gift"]),
        (&["Hill Giant"], &[]),
        &["Craw Wurm", "Shock"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into(), "Shock".into()];
    t.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    t.cast(A, "Bringer of the Last Gift", &[]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Craw Wurm")), (1, 1));
    assert!(t.in_graveyard(A, "Grizzly Bears") && t.in_graveyard(B, "Hill Giant"));
    assert!(t.lives("Bringer of the Last Gift"));
}

#[test]
fn ramses() {
    for attacks in [true, false] {
        let mut t = setup((&["Ramses, Assassin Lord"], &["Shock"]), (&[], &[]))
            .life(B, 6)
            .players(3)
            .start();
        t.go_to_attackers();
        if attacks {
            let attacker = t.on_field("Ramses, Assassin Lord");
            t.submit(Choice::Attack {
                attacker,
                defender: Target::Player(B),
            });
        }
        t.to(Step::PostcombatMain);
        if !attacks {
            t.leave(B);
        } else {
            t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        }
        t.resolve_all();
        assert_eq!(t.game.decision().is_none(), attacks);
    }
}

/// Two more for a spell at you, but not for others.
#[test]
fn monastery_siege() {
    let mut t = duel((&[], &["Monastery Siege"]), (&["Grizzly Bears"], &["Shock", "Shock"]));
    t.cast(A, "Monastery Siege", &[]);
    t.resolve();
    let last = t.options().last().unwrap().clone();
    t.submit(last);
    main_phase_of_turn(&mut t, 2);
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    assert_eq!(tapped_lands(&t, B), 3);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Shock", &[bears]);
    assert_eq!(tapped_lands(&t, B), 4);
}

#[test]
fn celes() {
    let mut t = setup_and(
        (
            &["Grizzly Bears"],
            &["Celes, Rune Knight", "Shock", "Shock", "Reanimate", "Hill Giant"],
        ),
        (&[], &[]),
        &["Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    t.cast(A, "Celes, Rune Knight", &[]);
    steer(&mut t, &["Shock", "Shock", "done"]);
    // Two are gone and three are new.
    assert_eq!(t.hand_size(A), 5);
    t.cast(A, "Hill Giant", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (2, 2));
    let wurm = dead(&t, A, "Craw Wurm");
    t.cast_and_resolve(A, "Reanimate", &[wurm]);
    assert_eq!(
        (t.pt("Grizzly Bears"), t.pt("Craw Wurm"), t.pt("Celes, Rune Knight")),
        ((3, 3), (7, 5), (5, 5))
    );
}

#[test]
fn strixhaven_stadium() {
    let mut t = duel(
        (&["Strixhaven Stadium", "Grizzly Bears"], &["Giant Growth"]),
        (&["Hill Giant"], &[]),
    );
    let mut turn = 1;
    while t.game.decision().is_some() && turn < 20 {
        main_phase_of_turn(&mut t, turn);
        tap(&mut t, "Strixhaven Stadium");
        if turn == 3 {
            // One on each of the two turns, one from the attack, and one less.
            t.go_to_turn(4, Step::PrecombatMain);
            t.attack_what(Target::Player(A), &["Hill Giant"]);
            t.to(Step::PostcombatMain);
            let n = counters(&t, "Strixhaven Stadium", "point");
            assert_eq!(n, 2);
            turn = 5;
            continue;
        }
        t.attack(&["Grizzly Bears"]);
        t.until(|t| t.game.step() == Step::PostcombatMain);
        turn += 2;
    }
    assert!(t.game.decision().is_none() && t.life(B) > 0);
}

#[test]
fn chaos_defiler() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Chaos Defiler"]),
        (&["Craw Wurm", "Hill Giant"], &[]),
    );
    t.cast(A, "Chaos Defiler", &[]);
    steer(&mut t, &["Hill Giant"]);
    assert!(!t.lives("Hill Giant") && t.lives("Craw Wurm") && t.lives("Grizzly Bears"));
}

#[test]
fn damping_sphere() {
    let mut t = duel(
        (&["Damping Sphere", "Ancient Tomb"], &["Shock", "Shock", "Shock"]),
        (&[], &[]),
    );
    tap(&mut t, "Ancient Tomb");
    assert_eq!(t.game.player(A).mana.total(), 1);
    let mut used = vec![];
    for _ in 0..3 {
        let before = tapped_lands(&t, A) as u32 + 1 - t.game.player(A).mana.total();
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        used.push(tapped_lands(&t, A) as u32 + 1 - t.game.player(A).mana.total() - before);
    }
    assert_eq!(used, [1, 2, 3]);
}

/// What stays is a land for its chooser.
#[test]
fn disorienting_choice() {
    for gives in [true, false] {
        let mut t = duel((&[], &["Disorienting Choice"]), (&["Sol Ring"], &[]));
        let ring = t.target("Sol Ring");
        t.cast(A, "Disorienting Choice", &[ring]);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        if gives {
            t.yes();
        } else {
            t.no();
        }
        while !t.has_priority() {
            t.whatever();
        }
        assert_eq!(t.lives("Sol Ring"), !gives);
    }
}

#[test]
fn kaito_shizuki() {
    let mut t = duel((&[], &["Kaito Shizuki", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Kaito Shizuki", &[]);
    let up = t.activations("Kaito Shizuki")[0].clone();
    t.submit(up);
    finish(&mut t, true);
    // Nobody attacked, so one card was discarded.
    assert_eq!(t.hand_size(A), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.lives("Kaito Shizuki"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(counters(&t, "Kaito Shizuki", "loyalty"), 4);
}

/// Only creatures of the same toughness together.
#[test]
fn vats() {
    let mut t = duel(
        (&[], &["V.A.T.S."]),
        (&["Grizzly Bears", "Craw Wurm", "Gray Ogre", "Hill Giant"], &[]),
    );
    let targets = [t.target("Grizzly Bears"), t.target("Gray Ogre")];
    let card = t.in_hand(A, "V.A.T.S.");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Target(targets[0]));
    let wurm = Choice::Target(t.target("Craw Wurm"));
    assert!(!t.options().contains(&wurm) && t.options().contains(&Choice::Target(targets[1])));
    t.submit(Choice::Target(targets[1]));
    while !t.has_priority() {
        let c = if t.options().contains(&Choice::Done) {
            Choice::Done
        } else {
            Choice::AutoPay
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears") && !t.lives("Gray Ogre") && t.lives("Craw Wurm") && t.lives("Hill Giant"));
}

/// Twenty power, and then only once.
#[test]
fn inferno_of_the_star_mounts() {
    let mut t = duel((&["Inferno of the Star Mounts"], &["Giant Growth"]), (&[], &[]));
    let dragon = t.target("Inferno of the Star Mounts");
    for _ in 0..2 {
        t.activate(A, "Inferno of the Star Mounts", &[]);
        t.resolve_all();
    }
    t.cast_and_resolve(A, "Giant Growth", &[dragon]);
    assert_eq!(t.pt("Inferno of the Star Mounts"), (11, 9));
    for _ in 0..6 {
        t.activate(A, "Inferno of the Star Mounts", &[]);
        t.resolve_all();
    }
    assert_eq!(t.pt("Inferno of the Star Mounts").0, 17);
}

#[test]
fn shadow_of_mortality() {
    let mut t = setup((&[], &["Shadow of Mortality"]), (&[], &[])).life(A, 9).start();
    t.cast_and_resolve(A, "Shadow of Mortality", &[]);
    assert!(t.lives("Shadow of Mortality"));
}

#[test]
fn nahiris_lithoforming() {
    let mut t = duel((&[], &["Nahiri's Lithoforming", "Forest"]), (&[], &[]));
    let before = tapped_lands(&t, A);
    let card = t.in_hand(A, "Nahiri's Lithoforming");
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" | "choose_number" => Choice::Number(3),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    finish(&mut t, true);
    let lands: usize = BASICS.iter().map(|n| mine(&t, A, n)).sum();
    assert_eq!((lands, t.hand_size(A), before), (37, 4, 0));
    let all_tapped = |t: &Table| {
        t.all_on_field("Forest")
            .iter()
            .filter(|o| t.game.object(**o).unwrap().tapped)
            .count()
    };
    let before = all_tapped(&t);
    let land = t.in_hand(A, "Forest");
    t.submit(Choice::PlayLand(land));
    assert_eq!(all_tapped(&t), before + 1);
}

#[test]
fn everything_comes_to_dust() {
    let mut t = duel(
        (
            &["Llanowar Elves", "Elvish Mystic", "Grizzly Bears", "Sol Ring"],
            &["Everything Comes to Dust"],
        ),
        (&["Craw Wurm", "Fyndhorn Elves"], &[]),
    );
    let card = t.in_hand(A, "Everything Comes to Dust");
    t.submit(Choice::Cast(card));
    let elves = t.on_field("Llanowar Elves");
    let help = |c: &&Choice| matches!(c, Choice::Help { object, .. } if *object == elves);
    while !t.options().iter().any(|c| help(&c)) {
        t.submit(t.options()[0].clone());
    }
    let c = t.options().iter().find(help).unwrap().clone();
    t.submit(c);
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve_all();
    assert!(t.lives("Llanowar Elves") && t.lives("Elvish Mystic") && t.lives("Fyndhorn Elves"));
    assert!(t.in_exile("Craw Wurm") && t.in_exile("Sol Ring"));
}
