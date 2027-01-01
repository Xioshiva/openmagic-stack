//! Cards that are played less often, where the order of things or a new rule
//! matters.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Resolves everything. Questions that offer one of these get it, each once
/// and in this order, and all others the first answer.
pub fn steer(t: &mut Table, names: &[&str]) {
    let mut names = names.iter().peekable();
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        if t.has_priority() {
            continue;
        }
        let wanted = names.peek().map(|n| n.to_string());
        let of = |c: &&Choice| match (c, &wanted) {
            (Choice::Object(o) | Choice::Target(Target::Object(o)) | Choice::Cast(o), Some(n)) => t.game.name(*o) == *n,
            (Choice::Done, Some(n)) => n == "done",
            (Choice::No, Some(n)) => n == "no",
            _ => false,
        };
        let c = match t.options().iter().find(of) {
            Some(c) => {
                names.next();
                c.clone()
            }
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert!(names.next().is_none(), "not everything was asked for");
}

pub fn tapped_lands(t: &Table, p: PlayerId) -> usize {
    let of = |n: &&str| {
        let all = t.all_on_field(n).into_iter();
        all.filter(|id| t.game.controller(*id) == Some(p) && t.game.object(*id).unwrap().tapped)
            .count()
    };
    BASICS.iter().map(of).sum()
}

#[test]
fn craig_boone() {
    for spares in [true, false] {
        let mut t = duel(
            (&["Craig Boone, Novac Guard", "Grizzly Bears"], &[]),
            (&["Craw Wurm"], &[]),
        );
        t.attack(&["Craig Boone, Novac Guard", "Grizzly Bears"]);
        t.resolve();
        choose(&mut t, "Craw Wurm");
        t.resolve();
        assert_eq!(t.asked_player(), B);
        if spares {
            t.yes();
        } else {
            t.no();
        }
        assert_eq!(counters(&t, "Craig Boone, Novac Guard", "quest"), 2);
        assert_eq!(t.life(B), if spares { 18 } else { 20 });
        assert_eq!(t.life(A), 22);
        assert_eq!(t.object("Craw Wurm").damage, if spares { 0 } else { 2 });
    }
}

/// One artifact spell, and it has affinity. The others stay where they are.
#[test]
fn chiss_goria() {
    let mut t = setup_and(
        (&["Chiss-Goria, Forge Tyrant", "Sol Ring", "Mox Opal"], &[]),
        (&[], &[]),
        &["Myr Battlesphere", "Memnite", "Shock"],
    )
    .on_top(A, &["Myr Battlesphere", "Memnite", "Shock"])
    .start();
    t.attack(&["Chiss-Goria, Forge Tyrant"]);
    t.resolve_all();
    t.to(Step::PostcombatMain);
    assert!(open(&t, "Myr Battlesphere") && open(&t, "Memnite") && !open(&t, "Shock"));
    cast_from_anywhere(&mut t, "Myr Battlesphere");
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    // Seven, and five from artifacts: two of them are there.
    let paid = tapped_lands(&t, A) + usize::from(t.object("Sol Ring").tapped) * 2;
    assert_eq!(paid, 5);
    assert!(!open(&t, "Memnite"));
}

#[test]
fn open_into_wonder() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Open into Wonder"]),
        (&["Craw Wurm"], &[]),
    );
    let card = t.in_hand(A, "Open into Wonder");
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" | "choose_number" => Choice::Number(2),
            "choose_target" if t.options().contains(&Choice::Target(t.target("Grizzly Bears"))) => {
                Choice::Target(t.target("Grizzly Bears"))
            }
            "choose_target" => Choice::Target(t.target("Hill Giant")),
            _ => Choice::AutoPay,
        };
        t.submit(c);
    }
    t.resolve_all();
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(A)), (15, 2));
}

/// The card that is cast from the hand has a twin in the graveyard.
#[test]
fn dragonlord_kolaghan() {
    let mut t = setup(
        (&["Dragonlord Kolaghan"], &[]),
        (&[], &["Grizzly Bears", "Hill Giant", "Shock"]),
    );
    t.seat(B).graveyard = vec!["Grizzly Bears".into(), "Shock".into()];
    let mut t = t.start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Hill Giant", &[]);
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    assert_eq!(t.life(B), 20);
    t.cast_and_resolve(B, "Grizzly Bears", &[]);
    assert_eq!(t.life(B), 10);
}

#[test]
fn sanctuary_warden() {
    let mut t = duel((&["Grizzly Bears"], &["Sanctuary Warden"]), (&[], &[]));
    t.cast(A, "Sanctuary Warden", &[]);
    steer(&mut t, &["Sanctuary Warden"]);
    assert_eq!(counters(&t, "Sanctuary Warden", "shield"), 1);
    assert_eq!((t.hand_size(A), mine(&t, A, "Citizen")), (1, 1));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Sanctuary Warden"]);
    steer(&mut t, &["done"]);
    assert_eq!(mine(&t, A, "Citizen"), 1);
}

/// It comes back for the opponent, as their upkeep begins and not earlier.
#[test]
fn plague_reaver() {
    let mut t = duel((&["Plague Reaver"], &["Shock", "Shock"]), (&["Craw Wurm"], &[]));
    t.activate(A, "Plague Reaver", &[Target::Player(B)]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert!(t.in_graveyard(A, "Plague Reaver"));
    t.to(Step::End);
    assert!(!t.lives("Plague Reaver"));
    t.go_to_turn(2, Step::Draw);
    assert_eq!(mine(&t, B, "Plague Reaver"), 1);
    // Now it eats what its new controller has.
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.lives("Craw Wurm") && t.lives("Plague Reaver"));
}

#[test]
fn symmetry_matrix() {
    let mut t = duel((&["Symmetry Matrix"], &["Grizzly Bears", "Craw Wurm"]), (&[], &[]));
    t.cast(A, "Craw Wurm", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 1);
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 1);
}

/// It has to be worth two energy at most, and only from the hand.
#[test]
fn amped_raptor() {
    for (found, energy, there) in [("Grizzly Bears", 0, true), ("Hill Giant", 2, false)] {
        let mut t = setup_and((&[], &["Amped Raptor"]), (&[], &[]), &[found])
            .on_top(A, &["Forest", found])
            .start();
        t.cast(A, "Amped Raptor", &[]);
        finish(&mut t, true);
        assert_eq!(t.game.player(A).counters.get("energy").copied().unwrap_or(0), energy);
        assert_eq!((t.lives(found), t.in_exile(found)), (there, !there));
    }
}

#[test]
fn deep_cavern_bat() {
    let mut t = duel((&[], &["Deep-Cavern Bat"]), (&[], &["Shock", "Forest"]));
    t.cast(A, "Deep-Cavern Bat", &[]);
    steer(&mut t, &["Shock"]);
    assert!(t.in_exile("Shock") && t.hand_size(B) == 1);
    t.go_to_turn(2, Step::PrecombatMain);
    let bat = t.on_field("Deep-Cavern Bat");
    assert_eq!(t.game.name(bat), "Deep-Cavern Bat");
}

#[test]
fn elixir() {
    let mut t = setup((&["Elixir"], &[]), (&[], &[]));
    t.seat(A).graveyard = vec!["Elixir".into(), "Forest".into(), "Elixir".into()];
    let mut t = t.start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Elixir", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.game.player(A).graveyard.len()), (22, 1));
    assert!(t.in_exile("Elixir"));
}

#[test]
fn armed_and_armored() {
    let mut t = duel(
        (
            &[
                "Dwarven Soldier",
                "Smuggler's Copter",
                "Bonesplitter",
                "Leonin Scimitar",
                "Grizzly Bears",
            ],
            &["Armed and Armored"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Armed and Armored", &[]);
    steer(&mut t, &["Bonesplitter", "Leonin Scimitar"]);
    assert_eq!(t.pt("Dwarven Soldier"), (5, 2));
    assert_eq!(t.pt("Smuggler's Copter"), (3, 3));
}

/// Each of the three gives what is printed below.
#[test]
fn conclave_sledge_captain() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Conclave Sledge-Captain"]),
        (&[], &[]),
    );
    t.cast(A, "Conclave Sledge-Captain", &[]);
    steer(&mut t, &["Grizzly Bears", "Grizzly Bears", "Conclave Sledge-Captain"]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    assert_eq!(t.pt("Conclave Sledge-Captain"), (5, 5));
    t.attack(&["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    // Both gave it the ability: four more, twice.
    assert_eq!(t.pt("Grizzly Bears"), (12, 12));
}

/// A spell without targets is a card, and one with a target is a copy.
#[test]
fn shiko_and_narset() {
    let mut t = duel(
        (
            &["Shiko and Narset, Unified"],
            &["Shock", "Shock", "Grizzly Bears", "Grizzly Bears"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast(A, "Shock", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.hand_size(A)), (14, 2));
    t.go_to_turn(3, Step::PrecombatMain);
    let before = t.hand_size(A);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), before - 1);
}

#[test]
fn phyrexian_processor() {
    let mut t = duel((&[], &["Phyrexian Processor"]), (&[], &[]));
    t.cast(A, "Phyrexian Processor", &[]);
    t.resolve();
    t.submit(Choice::Number(7));
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(t.life(A), 13);
    t.activate(A, "Phyrexian Processor", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Phyrexian Minion"), (7, 7));
}

/// The greatest of the cards that left, and only once.
#[test]
fn amzu() {
    let mut t = setup((&["Amzu, Swarm's Hunger"], &["Call of the Herd", "Shock"]), (&[], &[]));
    t.seat(A).graveyard = vec!["Call of the Herd".into(), "Call of the Herd".into()];
    let mut t = t.start();
    for n in 1..3 {
        t.cast_by(A, "Call of the Herd", "flashback");
        finish(&mut t, true);
        assert_eq!((mine(&t, A, "Insect"), mine(&t, A, "Elephant")), (1, n));
        assert_eq!(t.pt("Insect"), (4, 4));
        assert!(t.now("Insect").keywords.contains(&Keyword::Menace));
    }
}

/// The token wasn't cast.
#[test]
fn the_sibsig_ceremony() {
    let mut t = duel((&["The Sibsig Ceremony"], &["Craw Wurm"]), (&[], &[]));
    t.cast(A, "Craw Wurm", &[]);
    assert_eq!(tapped_lands(&t, A), 4);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Craw Wurm"));
    assert_eq!(t.pt("Zombie Druid"), (2, 2));
}

#[test]
fn parker_luck() {
    let mut t = setup_and((&["Parker Luck"], &[]), (&[], &[]), &["Craw Wurm", "Shock"])
        .on_top(A, &["Craw Wurm"])
        .on_top(B, &["Shock"])
        .start();
    t.to(Step::End);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (19, 14));
    assert!(t.holds(A, "Craw Wurm") && t.holds(B, "Shock"));
}

#[test]
fn frodo() {
    let mut t = duel((&["Frodo, Sauron's Bane"], &[]), (&[], &[]));
    for _ in 0..2 {
        let c = t.activations("Frodo, Sauron's Bane");
        let pick = if t.pt("Frodo, Sauron's Bane") == (1, 2) { 0 } else { 1 };
        t.submit(c[pick].clone());
        while !t.has_priority() {
            t.submit(Choice::AutoPay);
        }
        t.resolve_all();
    }
    assert_eq!(t.pt("Frodo, Sauron's Bane"), (2, 3));
    assert!(t.now("Frodo, Sauron's Bane").subtypes.contains("Rogue"));
    for turn in [1, 3, 5, 7] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.attack(&["Frodo, Sauron's Bane"]);
        t.to(Step::PostcombatMain);
    }
    assert!(t.game.decision().is_some());
    t.go_to_turn(9, Step::PrecombatMain);
    t.attack(&["Frodo, Sauron's Bane"]);
    t.until(|_| false);
    assert!(t.game.decision().is_none());
    assert!(t.life(B) > 0);
}

#[test]
fn spry_and_mighty() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears"], &["Spry and Mighty"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Spry and Mighty", &[]);
    finish(&mut t, true);
    assert_eq!((t.pt("Craw Wurm"), t.pt("Grizzly Bears")), ((10, 8), (6, 6)));
    assert_eq!(t.hand_size(A), 4);
}

#[test]
fn ravenous_rotbelly() {
    let mut t = duel(
        (&["Scathe Zombies", "Scathe Zombies"], &["Ravenous Rotbelly"]),
        (&["Craw Wurm", "Hill Giant", "Grizzly Bears"], &[]),
    );
    t.cast(A, "Ravenous Rotbelly", &[]);
    steer(
        &mut t,
        &["Scathe Zombies", "Scathe Zombies", "done", "Hill Giant", "Craw Wurm"],
    );
    assert!(t.lives("Grizzly Bears") && !t.lives("Hill Giant") && !t.lives("Craw Wurm"));
    assert!(!t.lives("Scathe Zombies") && t.lives("Ravenous Rotbelly"));
}

#[test]
fn yunas_whistle() {
    let mut t = setup_and(
        (&["Grizzly Bears"], &["Yuna's Whistle"]),
        (&["Hill Giant"], &[]),
        &["Craw Wurm", "Shock"],
    )
    .on_top(A, &["Shock", "Craw Wurm"])
    .start();
    t.cast(A, "Yuna's Whistle", &[]);
    finish(&mut t, true);
    assert!(t.holds(A, "Craw Wurm") && !t.holds(A, "Shock"));
    assert_eq!(t.pt("Grizzly Bears"), (8, 8));
}

/// Two in the graveyard make it cheaper, and it doesn't count itself.
#[test]
fn locket_of_yesterdays() {
    let mut t = setup_and(
        (&["Locket of Yesterdays"], &["Craw Wurm", "Hill Giant"]),
        (&[], &[]),
        &["Shock"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into(), "Craw Wurm".into(), "Shock".into()];
    t.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    assert_eq!(tapped_lands(&t, A), 4);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(tapped_lands(&t, A), 8);
}

/// Creatures that were cast don't count.
#[test]
fn rapid_augmenter() {
    let mut t = duel(
        (&["Rapid Augmenter"], &["Grizzly Bears", "Raise the Alarm"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(t.pt("Rapid Augmenter"), (1, 3));
    t.cast(A, "Raise the Alarm", &[]);
    finish(&mut t, true);
    assert_eq!(t.pt("Rapid Augmenter"), (3, 5));
}

#[test]
fn matter_reshaper() {
    for (found, yes, hand, field) in [
        ("Craw Wurm", true, 1, false),
        ("Grizzly Bears", true, 0, true),
        ("Grizzly Bears", false, 1, false),
        ("Shock", true, 1, false),
    ] {
        let mut t = setup_and((&["Matter Reshaper"], &[]), (&[], &["Shock"]), &[found])
            .on_top(A, &[found])
            .start();
        let it = t.target("Matter Reshaper");
        t.cast(B, "Shock", &[it]);
        finish(&mut t, yes);
        assert_eq!((t.hand_size(A), t.lives(found)), (hand, field), "{found}");
    }
}

/// The opponent says which card comes back.
#[test]
fn tasigur() {
    let mut t = setup_and(
        (&["Tasigur, the Golden Fang"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Shock", "Opt"],
    )
    .on_top(A, &["Craw Wurm", "Forest"]);
    t.seat(A).graveyard = vec!["Shock".into()];
    let mut t = t.start();
    t.activate(A, "Tasigur, the Golden Fang", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    assert!(!t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == "Forest")));
    choose(&mut t, "Shock");
    assert!(t.holds(A, "Shock") && t.in_graveyard(A, "Craw Wurm"));
}

/// Whoever casts it copies it for their own creatures.
#[test]
fn mirrorwing_dragon() {
    let mut t = duel(
        (&["Mirrorwing Dragon", "Craw Wurm"], &["Giant Growth"]),
        (&["Hill Giant", "Serra Angel"], &["Shock", "Giant Growth"]),
    );
    let dragon = t.target("Mirrorwing Dragon");
    t.cast(B, "Giant Growth", &[dragon]);
    finish(&mut t, true);
    assert_eq!((t.pt("Hill Giant"), t.pt("Serra Angel")), ((6, 6), (7, 7)));
    assert_eq!((t.pt("Mirrorwing Dragon"), t.pt("Craw Wurm")), ((7, 8), (6, 4)));
    t.cast(A, "Giant Growth", &[dragon]);
    finish(&mut t, true);
    assert_eq!((t.pt("Mirrorwing Dragon"), t.pt("Craw Wurm")), ((10, 11), (9, 7)));
}

/// The card has left the graveyard as its ability goes on the stack.
#[test]
fn neerdiv() {
    let mut t = setup_and(
        (&["Neerdiv, Devious Diver"], &[]),
        (&[], &[]),
        &["Firebolt", "Angel of Sanctions"],
    );
    t.seat(A).graveyard = vec!["Firebolt".into(), "Angel of Sanctions".into()];
    let mut t = t.start();
    t.cast_by_at(A, "Firebolt", "flashback", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!((t.pt("Neerdiv, Devious Diver"), t.hand_size(A)), ((3, 3), 1));
    let angel = dead(&t, A, "Angel of Sanctions").object().unwrap();
    let it = t.activations_of(angel)[0].clone();
    t.submit(it);
    while !t.has_priority() {
        t.whatever();
    }
    finish(&mut t, true);
    assert_eq!((t.pt("Neerdiv, Devious Diver"), t.hand_size(A)), ((4, 4), 2));
}

#[test]
fn back_for_seconds() {
    let mut t = setup_and(
        (&["Sol Ring"], &["Back for Seconds"]),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Hill Giant".into(), "Craw Wurm".into()];
    let mut t = t.start();
    t.submit(Choice::Cast(t.in_hand(A, "Back for Seconds")));
    steer(&mut t, &["Hill Giant", "Craw Wurm"]);
    assert!(t.lives("Hill Giant") && t.holds(A, "Craw Wurm") && !t.lives("Sol Ring"));
}

/// Everything that is there is face down as it arrives, but no tokens.
#[test]
fn ixidron() {
    let mut t = duel(
        (&["Craw Wurm"], &["Raise the Alarm", "Ixidron"]),
        (&["Serra Angel"], &[]),
    );
    t.cast(A, "Raise the Alarm", &[]);
    finish(&mut t, true);
    t.cast_and_resolve(A, "Ixidron", &[]);
    assert!(!t.lives("Serra Angel") && !t.lives("Craw Wurm"));
    assert_eq!(t.pt("Ixidron"), (2, 2));
    assert_eq!(mine(&t, A, "Soldier"), 2);
}

#[test]
fn mordenkainen_and_jace() {
    let mut t = duel(
        (
            &["Doubling Season", "Doubling Season", "Doubling Season"],
            &["Mordenkainen", "Jace, Reality Sculptor", "Shock", "Opt"],
        ),
        (&["Island"], &["Shock"]),
    );
    t.cast_and_resolve(A, "Mordenkainen", &[]);
    t.cast_and_resolve(A, "Jace, Reality Sculptor", &[]);
    let m = t.on_field("Mordenkainen");
    let j = t.on_field("Jace, Reality Sculptor");
    let library = t.game.player(A).library.len();
    let last = t.activations_of(m).last().unwrap().clone();
    t.submit(last);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.game.player(A).library.len()), (library, 2));
    let bottom = t.game.player(B).library[0];
    let zero = t.activations_of(j)[2].clone();
    t.submit(zero);
    t.resolve_all();
    assert_eq!(t.game.player(B).library, vec![bottom]);
}

#[test]
fn pirated_copy() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Pirated Copy"]),
        (&["Grizzly Bears"], &[]),
    );
    t.cast(A, "Pirated Copy", &[]);
    steer(&mut t, &["Grizzly Bears"]);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 2);
    t.go_to_turn(3, Step::PrecombatMain);
    let before = t.hand_size(A);
    t.go_to_attackers();
    for attacker in t
        .all_on_field("Grizzly Bears")
        .into_iter()
        .chain(t.all_on_field("Hill Giant"))
    {
        if t.game.controller(attacker) == Some(A) {
            t.submit(Choice::Attack {
                attacker,
                defender: Target::Player(B),
            });
        }
    }
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(A)), (13, before + 2));
}

/// At the end of combat, with one of those who saddled it.
#[test]
fn fortune() {
    let mut t = duel(
        (&["Fortune, Loyal Steed", "Arashin Cleric", "Hill Giant"], &[]),
        (&[], &[]),
    );
    let all = t.activations("Fortune, Loyal Steed");
    t.submit(all[0].clone());
    while !t.has_priority() {
        match t.options().contains(&Choice::Done) {
            true => t.submit(Choice::Done),
            false => choose(&mut t, "Arashin Cleric"),
        }
    }
    t.resolve_all();
    t.attack(&["Fortune, Loyal Steed"]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.until(|t| t.asked() == "pick");
    assert_eq!(t.life(B), 18);
    assert!(!t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == "Hill Giant")));
    choose(&mut t, "Arashin Cleric");
    finish(&mut t, true);
    assert_eq!(t.life(A), 23);
    assert!(!t.object("Fortune, Loyal Steed").tapped);
}

#[test]
fn tanazir() {
    let mut t = duel((&["Tanazir Quandrix", "Grizzly Bears"], &[]), (&["Hill Giant"], &[]));
    t.attack(&["Tanazir Quandrix", "Grizzly Bears"]);
    finish(&mut t, true);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((4, 4), (3, 3)));
}

/// Once for all cards that are exiled at the same time.
#[test]
fn the_war_doctor() {
    let mut t = setup(
        (
            &["The War Doctor", "Tormod's Crypt", "Grizzly Bears"],
            &["Swords to Plowshares"],
        ),
        (&[], &[]),
    );
    t.seat(B).graveyard = vec!["Grizzly Bears".into(); 3];
    let mut t = t.start();
    t.activate(A, "Tormod's Crypt", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(counters(&t, "The War Doctor", "time"), 1);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Swords to Plowshares", &[bears]);
    assert_eq!(counters(&t, "The War Doctor", "time"), 2);
}

#[test]
fn belbe() {
    let mut t = duel((&["Belbe, Corrupted Observer"], &["Shock"]), (&[], &["Shock"]));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    t.to(Step::PostcombatMain);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 2);
}

#[test]
fn michelangelo() {
    let mut t = duel(
        (
            &["Michelangelo, Improviser"],
            &["Craw Wurm", "Hill Giant", "Forest", "Shock"],
        ),
        (&[], &[]),
    );
    t.attack(&["Michelangelo, Improviser"]);
    t.until(|t| t.asked() == "pick");
    choose(&mut t, "Craw Wurm");
    assert!(!t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == "Hill Giant")));
    choose(&mut t, "Forest");
    finish(&mut t, true);
    assert!(t.lives("Craw Wurm"));
    assert_eq!(t.hand_size(A), 2);
}

/// Only the next creature spell, at any time, and with a counter.
#[test]
fn savage_summoning() {
    let mut t = duel(
        (&[], &["Savage Summoning", "Hill Giant", "Craw Wurm"]),
        (&[], &["Cancel"]),
    );
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(!t.castable("Craw Wurm"));
    t.cast_and_resolve(A, "Savage Summoning", &[]);
    t.give_priority(A);
    t.cast(A, "Craw Wurm", &[]);
    assert!(!t.castable("Hill Giant"));
    let wurm = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Cancel", &[wurm]);
    t.resolve_all();
    assert_eq!(t.pt("Craw Wurm"), (7, 5));
    t.give_priority(A);
    assert!(!t.castable("Hill Giant"));
}

/// Not now, and not in the turn of the opponent.
#[test]
fn galvanic_relay() {
    let mut t = setup_and((&[], &["Galvanic Relay"]), (&[], &[]), &["Shock"])
        .on_top(A, &["Shock"])
        .start();
    t.cast(A, "Galvanic Relay", &[]);
    finish(&mut t, true);
    assert!(!open(&t, "Shock"));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(!open(&t, "Shock"));
    t.go_to_turn(3, Step::Upkeep);
    assert!(open(&t, "Shock"));
    t.go_to_turn(5, Step::Upkeep);
    assert!(!open(&t, "Shock"));
}

/// Announces a spell with this X. Everything else gets the first answer.
fn cast_x(t: &mut Table, p: PlayerId, name: &str, x: u32, targets: &[Target]) {
    t.give_priority(p);
    let mut targets = targets.iter();
    t.submit(Choice::Cast(t.in_hand(p, name)));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => targets.next().map_or(Choice::Done, |t| Choice::Target(*t)),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert!(targets.next().is_none());
}

/// How cards in exile can be cast, also those that are face down.
fn exiled_spells(t: &Table) -> Vec<Choice> {
    let there = |o: &ObjectId| t.game.object(*o).unwrap().zone == Zone::Exile;
    let of = |c: &&Choice| matches!(c, Choice::Cast(o) | Choice::CastAs { object: o, .. } if there(o));
    t.options().iter().filter(of).cloned().collect()
}

fn aimable(t: &Table, name: &str) -> bool {
    let mut all = t.options().iter();
    all.any(|c| matches!(c, Choice::Target(Target::Object(o)) | Choice::Object(o) if t.game.name(*o) == name))
}

/// What it costs is looked at when the end step comes.
#[test]
fn angrath_the_flame_chained() {
    for (name, dies) in [("Grizzly Bears", true), ("Craw Wurm", false)] {
        let mut t = duel((&["Angrath, the Flame-Chained"], &[]), (&[name], &[]));
        let take = t.activations("Angrath, the Flame-Chained")[1].clone();
        t.submit(take);
        t.submit(Choice::Target(t.target(name)));
        t.resolve_all();
        t.attack(&[name]);
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!((mine(&t, B, name) == 1, t.in_graveyard(B, name)), (!dies, dies));
        assert!(t.life(B) < 20);
    }
}

#[test]
fn summary_dismissal() {
    let mut t = duel(
        (&["Prodigal Sorcerer"], &["Shock", "Summary Dismissal"]),
        (&[], &["Shock"]),
    );
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.cast_and_resolve(A, "Summary Dismissal", &[]);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    assert!(t.in_exile("Shock") && t.in_graveyard(A, "Summary Dismissal") && !t.in_graveyard(A, "Shock"));
}

#[test]
fn public_enemy() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Public Enemy", "Doom Blade"]),
        (&["Hill Giant"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Public Enemy", &[giant]);
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
    t.attack(&["Grizzly Bears"]);
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, "Doom Blade", &[giant]);
    assert_eq!(t.hand_size(A), hand);
}

/// Each artifact is protected from what costs as much as another of them.
#[test]
fn rebbec() {
    for (ring, safe) in [
        (&["Rebbec, Architect of Ascension", "Ornithopter"][..], false),
        (&["Rebbec, Architect of Ascension", "Ornithopter", "Sol Ring"], true),
    ] {
        let mut t = duel((ring, &[]), (&[], &["Shock"]));
        t.give_priority(B);
        t.submit(Choice::Cast(t.in_hand(B, "Shock")));
        assert_eq!(
            (
                aimable(&t, "Ornithopter"),
                aimable(&t, "Rebbec, Architect of Ascension")
            ),
            (!safe, true)
        );
    }
}

/// Also when others attack them, but not when they attack you.
#[test]
fn gahiji() {
    let all: (&[&str], &[&str]) = (&["Craw Wurm"], &[]);
    for (whom, more) in [(A, 0), (C, 2)] {
        let mut t = setup((&["Gahiji, Honored One"], &[]), all).players(3).start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.go_to_attackers();
        let hers = t
            .all_on_field("Craw Wurm")
            .into_iter()
            .find(|o| t.game.controller(*o) == Some(B))
            .unwrap();
        t.submit(Choice::Attack {
            attacker: hers,
            defender: Target::Player(whom),
        });
        if t.asked() == "declare_attackers" {
            t.submit(Choice::Done);
        }
        t.until(|t| t.life(whom) < 20);
        assert_eq!(t.life(whom), 20 - 6 - more);
    }
}

#[test]
fn zagras() {
    let mut t = duel(
        (&["Zagras, Thief of Heartbeats", "Grizzly Bears"], &[]),
        (&["Mordenkainen"], &[]),
    );
    let walker = t.target("Mordenkainen");
    t.attack_what(walker, &["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert!(t.in_graveyard(B, "Mordenkainen"));
}

/// Only what costs no more than they have lost.
#[test]
fn abaddon() {
    let hand = ["Shock", "Grizzly Bears", "Hill Giant"];
    let t = setup_and((&["Abaddon the Despoiler"], &hand), (&[], &[]), &["Ornithopter"]);
    let mut t = t.on_top(A, &["Ornithopter"]).start();
    t.cast(A, "Shock", &[Target::Player(B)]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    t.cast(A, "Hill Giant", &[]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert!(t.lives("Ornithopter") && t.lives("Grizzly Bears"));
}

#[test]
fn spawnsire_of_ulamog() {
    let mut t = setup_and(
        (&["Spawnsire of Ulamog"], &[]),
        (&[], &[]),
        &["Eldrazi Mimic", "Craw Wurm", "Matter Reshaper"],
    );
    t.seat(A).sideboard = vec![
        "Eldrazi Mimic".into(),
        "Craw Wurm".into(),
        "Matter Reshaper".into(),
        "Eldrazi Mimic".into(),
    ];
    let mut t = t.start();
    let all = t.activations("Spawnsire of Ulamog");
    t.submit(all[1].clone());
    t.whatever();
    finish(&mut t, true);
    assert_eq!(
        (
            mine(&t, A, "Eldrazi Mimic"),
            t.lives("Matter Reshaper"),
            t.lives("Craw Wurm")
        ),
        (2, true, false)
    );
}

/// What was exiled before can be played, and only such spells are cheaper.
#[test]
fn urianger() {
    let mut t = setup_and((&["Urianger Augurelt"], &["Hill Giant"]), (&[], &[]), &["Craw Wurm"])
        .on_top(A, &["Craw Wurm"])
        .start();
    let draw = t.activations("Urianger Augurelt")[0].clone();
    t.submit(draw);
    finish(&mut t, true);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(exiled_spells(&t).is_empty());
    let play = t.activations("Urianger Augurelt")[1].clone();
    t.submit(play);
    finish(&mut t, true);
    t.submit(exiled_spells(&t)[0].clone());
    finish(&mut t, true);
    assert_eq!((t.life(A), tapped_lands(&t, A), t.lives("Craw Wurm")), (22, 4, true));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!((t.life(A), tapped_lands(&t, A)), (22, 8));
}

#[test]
fn krang_and_shredder() {
    for gone in [true, false] {
        let mut t = setup_and(
            (&["Krang & Shredder", "Ornithopter"], &["Shock"]),
            (&[], &[]),
            &["Craw Wurm", "Hill Giant"],
        )
        .on_top(B, &["Forest", "Craw Wurm", "Hill Giant"])
        .start();
        t.attack(&["Krang & Shredder"]);
        t.resolve_all();
        assert!(t.in_exile("Craw Wurm") && t.in_exile("Forest") && !t.in_exile("Hill Giant"));
        if gone {
            let bird = t.target("Ornithopter");
            t.cast_and_resolve(A, "Shock", &[bird]);
        }
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Craw Wurm"), gone as usize);
    }
}

#[test]
fn mirror_of_life_trapping() {
    let mut t = duel(
        (
            &["Mirror of Life Trapping"],
            &["Grizzly Bears", "Hill Giant", "Raise the Alarm"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert!(t.in_exile("Grizzly Bears"));
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    assert_eq!(mine(&t, A, "Soldier"), 2);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert!(t.in_exile("Hill Giant") && t.lives("Grizzly Bears"));
}

#[test]
fn wall_of_shards() {
    let mut t = duel((&["Wall of Shards"], &[]), (&[], &[]));
    for (turn, life) in [(3, 21), (5, 23)] {
        t.go_to_turn(turn, Step::Upkeep);
        finish(&mut t, true);
        assert_eq!((t.life(B), t.lives("Wall of Shards")), (life, true));
    }
    t.go_to_turn(7, Step::Upkeep);
    finish(&mut t, false);
    assert_eq!((t.life(B), t.lives("Wall of Shards")), (23, false));
}

#[test]
fn blitzwing() {
    let (front, back) = ("Blitzwing, Cruel Tormentor", "Blitzwing, Adaptive Assailant");
    let mut t = duel((&[front], &["Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(B), t.lives(front)), (16, true));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!((t.life(B), t.lives(back)), (16, true));
    t.go_to_turn(5, Step::PrecombatMain);
    t.attack(&[back]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.lives(front)), (13, true));
}

/// What was lost when it resolves counts, and only for these colors.
#[test]
fn rowan_scion_of_war() {
    let mut t = duel(
        (&["Rowan, Scion of War"], &["Shock", "Shock", "Craw Wurm", "Hill Giant"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Shock", &[Target::Player(A)]);
    t.activate(A, "Rowan, Scion of War", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Shock", &[Target::Player(A)]);
    assert_eq!(tapped_lands(&t, A), 2);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(tapped_lands(&t, A), 4);
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    assert_eq!(tapped_lands(&t, A), 10);
}

/// One of each kind, and nothing for the fourth.
#[test]
fn genku() {
    let mut t = duel(
        (
            &[
                "Genku, Future Shaper",
                "Grizzly Bears",
                "Hill Giant",
                "Craw Wurm",
                "Ornithopter",
            ],
            &["Wrath of God"],
        ),
        (&["Serra Angel"], &[]),
    );
    t.cast(A, "Wrath of God", &[]);
    finish(&mut t, true);
    let all = ["Fox", "Moonfolk", "Rat"].map(|n| mine(&t, A, n));
    assert_eq!(all, [1, 1, 1]);
}

/// It knows no colors, and it isn't a creature before three are here.
#[test]
fn arvinox() {
    let mut t = setup_and(
        (&["Arvinox, the Mind Flail"], &["Control Magic"]),
        (&["Grizzly Bears"], &[]),
        &["Craw Wurm"],
    );
    t.seat(B).library.push("Craw Wurm".into());
    let mut t = t.start();
    assert!(!t.now("Arvinox, the Mind Flail").is(CardType::Creature));
    t.to(Step::End);
    finish(&mut t, true);
    assert!(t.game.battlefield().iter().all(|o| t.game.name(*o) != "Craw Wurm"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.submit(exiled_spells(&t)[0].clone());
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

#[test]
fn cunning_nightbonder() {
    let mut t = duel(
        (
            &["Cunning Nightbonder"],
            &["Zagras, Thief of Heartbeats", "Spell Queller", "Hill Giant"],
        ),
        (&[], &["Cancel"]),
    );
    t.cast(A, "Spell Queller", &[]);
    assert_eq!(tapped_lands(&t, A), 2);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Cancel", &[it]);
    finish(&mut t, true);
    assert!(t.lives("Spell Queller"));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(tapped_lands(&t, A), 6);
}

#[test]
fn serra_avenger() {
    let mut t = duel((&[], &["Serra Avenger"]), (&[], &[]));
    assert!(!t.castable("Serra Avenger"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.castable("Serra Avenger"));
    t.go_to_turn(7, Step::PrecombatMain);
    assert!(t.castable("Serra Avenger"));
}

#[test]
fn admirals_order() {
    for raid in [true, false] {
        let mut t = duel((&["Grizzly Bears"], &["Admiral's Order"]), (&[], &["Shock"]));
        if raid {
            t.attack(&["Grizzly Bears"]);
        }
        t.to(Step::PostcombatMain);
        t.cast(B, "Shock", &[Target::Player(A)]);
        t.give_priority(A);
        let ways: Vec<String> = t.ways("Admiral's Order").into_iter().map(|w| w.1).collect();
        assert_eq!(ways.contains(&"raid".to_string()), raid);
        if raid {
            let shock = Target::Object(t.game.stack()[0].id);
            t.cast_by_at(A, "Admiral's Order", "raid", &[shock]);
            t.resolve_all();
            assert_eq!((t.life(A), tapped_lands(&t, A)), (20, 1));
        }
    }
}

#[test]
fn transmogrants_crown() {
    let mut t = duel((&["Transmogrant's Crown", "Grizzly Bears"], &[]), (&[], &["Shock"]));
    let bears = t.target("Grizzly Bears");
    let equip = t.activations("Transmogrant's Crown")[0].clone();
    t.submit(equip);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (4, 2));
    let hand = t.hand_size(A);
    t.cast_and_resolve(B, "Shock", &[bears]);
    assert_eq!(t.hand_size(A), hand + 1);
}

/// Only such creatures, and only from there do they get bigger.
#[test]
fn mikey_and_don() {
    let turtle = "Michelangelo, Improviser";
    let mut t = setup_and(
        (&["Mikey & Don, Party Planners"], &[turtle]),
        (&[], &[]),
        &["Hill Giant"],
    )
    .on_top(A, &[turtle, "Hill Giant"])
    .start();
    let top = *t.game.player(A).library.last().unwrap();
    t.submit(Choice::Cast(top));
    finish(&mut t, true);
    assert_eq!(t.pt(turtle), (5, 5));
    assert!(!t.castable("Hill Giant"));
}

/// It is copied with all it does, but only the next one.
#[test]
fn pit_automaton() {
    let mut t = duel(
        (&["Pit Automaton", "Afterburner Expert", "Afterburner Expert"], &[]),
        (&[], &[]),
    );
    let tap = t.activations("Pit Automaton").last().unwrap().clone();
    t.submit(tap);
    t.whatever();
    t.resolve_all();
    for (id, pt) in t.all_on_field("Afterburner Expert").into_iter().zip([(8, 6), (6, 4)]) {
        let exhaust = t.activations_of(id)[0].clone();
        t.submit(exhaust);
        t.whatever();
        finish(&mut t, true);
        let now = t.game.characteristics(id).unwrap();
        assert_eq!((now.power.unwrap(), now.toughness.unwrap()), pt);
    }
}

#[test]
fn worship() {
    for (field, life) in [(&["Worship", "Grizzly Bears"][..], 1), (&["Worship"], -1)] {
        let mut t = setup((field, &[]), (&[], &["Shock", "Shock"])).life(A, 3).start();
        t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
        assert_eq!(t.life(A), 1);
        t.cast(B, "Shock", &[Target::Player(A)]);
        t.pass();
        t.pass();
        assert_eq!(t.life(A), life);
    }
}

/// Only what has dealt damage this turn, to a player too.
#[test]
fn dealt_damage_this_turn() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Treacherous Greed"]),
        (
            &["Craw Wurm", "Serra Angel"],
            &["Avenging Arrow", "Executioner's Swing"],
        ),
    );
    assert!(!t.castable("Treacherous Greed"));
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.block(&[("Serra Angel", "Hill Giant")]);
    t.to(Step::PostcombatMain);
    assert!(t.in_graveyard(A, "Hill Giant"));
    t.give_priority(B);
    t.submit(Choice::Cast(t.in_hand(B, "Avenging Arrow")));
    assert!(aimable(&t, "Grizzly Bears") && aimable(&t, "Serra Angel") && !aimable(&t, "Craw Wurm"));
    let angel = t.target("Serra Angel");
    t.submit(Choice::Target(angel));
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(B, "Serra Angel"));
    t.cast(A, "Treacherous Greed", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Grizzly Bears"));
    assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (23, 15, 3));
}

/// For good.
#[test]
fn brine_hag() {
    let mut t = duel((&["Brine Hag"], &[]), (&["White Knight", "Hill Giant"], &[]));
    t.attack(&["Brine Hag"]);
    t.block(&[("White Knight", "Brine Hag")]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.pt("White Knight"), t.pt("Hill Giant")), ((0, 2), (3, 3)));
}

#[test]
fn giant_albatross() {
    for (pays, life) in [(true, 18), (false, 20)] {
        let mut t = duel((&["Giant Albatross"], &[]), (&["Hill Giant", "Craw Wurm"], &[]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.go_to_attackers();
        t.submit(Choice::Attack {
            attacker: t.on_field("Hill Giant"),
            defender: Target::Player(A),
        });
        if t.asked() == "declare_attackers" {
            t.submit(Choice::Done);
        }
        t.block(&[("Giant Albatross", "Hill Giant")]);
        t.until(|t| t.asked().contains("pay") || t.options().contains(&Choice::Yes));
        assert_eq!(t.asked_player(), A);
        t.yes();
        t.until(|t| t.asked_player() == B && t.options().contains(&Choice::Yes));
        if pays {
            t.yes()
        } else {
            t.no()
        }
        finish(&mut t, true);
        assert_eq!(
            (t.life(B), t.lives("Hill Giant"), t.lives("Craw Wurm")),
            (life, pays, true)
        );
    }
}

/// One is cast, one goes to the hand, and the others to the bottom.
#[test]
fn invasion_of_alara() {
    let mut t = setup_and(
        (&[], &["Invasion of Alara"]),
        (&[], &[]),
        &["Craw Wurm", "Grizzly Bears", "Hill Giant", "Serra Angel"],
    )
    .on_top(
        A,
        &["Craw Wurm", "Grizzly Bears", "Forest", "Hill Giant", "Serra Angel"],
    )
    .start();
    t.cast(A, "Invasion of Alara", &[]);
    finish(&mut t, true);
    let front =
        t.lives("Grizzly Bears") && t.holds(A, "Hill Giant") || t.lives("Hill Giant") && t.holds(A, "Grizzly Bears");
    assert!(front);
    let library = &t.game.player(A).library;
    assert_eq!(t.game.name(*library.last().unwrap()), "Serra Angel");
    let bottom: Vec<_> = library.iter().take(2).map(|o| t.game.name(*o)).collect();
    assert!(["Craw Wurm", "Forest"].iter().all(|n| bottom.iter().any(|b| b == n)));
}

/// The artifact that was put there can be copied at once.
#[test]
fn awaken_the_maelstrom() {
    let mut t = duel(
        (
            &["Invasion of Alara", "Vampire Hexmage", "Craw Wurm", "Hill Giant"],
            &["Sol Ring"],
        ),
        (&["Serra Angel"], &[]),
    );
    let siege = t.target("Invasion of Alara");
    t.activate(A, "Vampire Hexmage", &[siege]);
    t.resolve_all();
    t.submit(t.options()[0].clone());
    t.submit(at(A));
    choose(&mut t, "Serra Angel");
    let hand = t.hand_size(A);
    t.until(|t| aimable(t, "Sol Ring"));
    assert_eq!(t.hand_size(A), hand + 2);
    choose(&mut t, "Sol Ring");
    choose(&mut t, "Sol Ring");
    assert_eq!(t.asked(), "divide");
    t.submit(Choice::Number(1));
    t.resolve_all();
    assert_eq!(mine(&t, A, "Sol Ring"), 2);
    assert!(t.in_graveyard(B, "Serra Angel"));
    let all = counters(&t, "Craw Wurm", "+1/+1") + counters(&t, "Hill Giant", "+1/+1");
    assert_eq!(all, 3);
}

/// It comes back under the control of the opponent, and again when it dies there.
#[test]
fn endless_whispers() {
    let mut t = duel((&["Endless Whispers"], &["Shock"]), (&["Grizzly Bears"], &["Shock"]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Grizzly Bears"));
    t.to(Step::End);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Shock", &[bears]);
    finish(&mut t, true);
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Grizzly Bears"));
    t.to(Step::End);
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
}

#[test]
fn dubious_challenge() {
    let mut t = setup_and(
        (&[], &["Dubious Challenge"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Shock"],
    )
    .on_top(A, &["Shock", "Hill Giant", "Craw Wurm"])
    .start();
    t.cast(A, "Dubious Challenge", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.asked(), "look");
    t.submit(t.options()[0].clone());
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    assert_eq!(t.asked_player(), B);
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert_eq!((mine(&t, B, "Craw Wurm"), mine(&t, A, "Hill Giant")), (1, 1));
}

/// Only in the turn of the opponent, who has to attack with it.
#[test]
fn the_beamtown_bullies() {
    let mut t = setup_and((&["The Beamtown Bullies"], &[]), (&[], &[]), &["Craw Wurm"]);
    t.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    assert!(t.activations("The Beamtown Bullies").is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    let wurm = dead(&t, A, "Craw Wurm");
    t.activate(A, "The Beamtown Bullies", &[Target::Player(B), wurm]);
    t.resolve_all();
    assert_eq!(mine(&t, B, "Craw Wurm"), 1);
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
    t.submit(t.options()[0].clone());
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.in_exile("Craw Wurm") && t.life(A) == 14);
}

/// Each of them once, until it changes hands.
#[test]
fn solkanar_the_tainted() {
    let name = "Sol'Kanar the Tainted";
    let mut t = duel((&[name], &[]), (&[], &[]));
    for (turn, mode) in [(1, 1), (3, 3)] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.until(|t| t.options().iter().any(|c| matches!(c, Choice::Mode(_))));
        assert_eq!(t.options().contains(&Choice::Mode(1)), turn == 1);
        t.submit(Choice::Mode(mode));
        finish(&mut t, true);
    }
    assert_eq!((t.life(A), t.life(B), mine(&t, B, name)), (22, 18, 1));
    t.until(|t| t.options().iter().any(|c| matches!(c, Choice::Mode(_))));
    assert_eq!((t.asked_player(), t.options().len()), (B, 4));
}

/// The life is lost with each of them.
#[test]
fn zuko_conflicted() {
    let mut t = duel((&["Zuko, Conflicted"], &[]), (&[], &[]));
    for turn in [3, 5, 7] {
        t.go_to_turn(turn, Step::Draw);
        t.until(|t| t.options().iter().any(|c| matches!(c, Choice::Mode(_))));
        t.submit(t.options()[0].clone());
        finish(&mut t, true);
    }
    assert_eq!((t.life(A), mine(&t, B, "Zuko, Conflicted")), (12, 1));
}

fn divide(t: &mut Table, shares: &[u32]) {
    t.until(|t| t.asked() == "divide");
    for n in shares {
        assert_eq!(t.asked(), "divide");
        t.submit(Choice::Number(*n));
    }
}

/// As many as it had.
#[test]
fn vastwood_hydra() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Hill Giant", "Craw Wurm"],
            &["Vastwood Hydra", "Doom Blade"],
        ),
        (&[], &[]),
    );
    cast_x(&mut t, A, "Vastwood Hydra", 4, &[]);
    t.resolve_all();
    assert_eq!(t.pt("Vastwood Hydra"), (4, 4));
    let hydra = t.target("Vastwood Hydra");
    t.cast_and_resolve(A, "Doom Blade", &[hydra]);
    t.yes();
    divide(&mut t, &[1, 0]);
    let all = ["Grizzly Bears", "Hill Giant", "Craw Wurm"].map(|n| counters(&t, n, "+1/+1"));
    assert!(t.has_priority() && all.contains(&1) && all.contains(&0) && all.contains(&3));
}

#[test]
fn feast_of_the_victorious_dead() {
    let mut t = duel(
        (
            &["Feast of the Victorious Dead", "Ornithopter", "Hill Giant", "Craw Wurm"],
            &["Shock", "Shock"],
        ),
        (&["Grizzly Bears"], &[]),
    );
    for n in ["Ornithopter", "Grizzly Bears"] {
        let it = t.target(n);
        t.cast_and_resolve(A, "Shock", &[it]);
    }
    divide(&mut t, &[2]);
    assert_eq!(t.life(A), 22);
    let all = ["Hill Giant", "Craw Wurm"].map(|n| counters(&t, n, "+1/+1"));
    assert!(all == [2, 0] || all == [0, 2]);
}

/// Only mana from snow lands counts, and the cards come after the counters.
#[test]
fn blessing_of_frost() {
    let mut t = setup_and(
        (&[], &["Blessing of Frost"]),
        (&[], &[]),
        &["Snow-Covered Forest", "Hill Giant"],
    )
    .field(
        A,
        &[
            "Snow-Covered Forest",
            "Snow-Covered Forest",
            "Snow-Covered Forest",
            "Forest",
            "Hill Giant",
            "Hill Giant",
        ],
    )
    .start();
    t.cast(A, "Blessing of Frost", &[]);
    t.resolve_all();
    divide(&mut t, &[2]);
    let all: Vec<i32> = t
        .all_on_field("Hill Giant")
        .iter()
        .map(|o| t.game.characteristics(*o).unwrap().power.unwrap())
        .collect();
    assert!(all == [5, 4] || all == [4, 5]);
    assert_eq!(t.hand_size(A), 2);
}

#[test]
fn stumpsquall_hydra() {
    let mut t = setup_and(
        (&[], &["Stumpsquall Hydra"]),
        (&["Hill Giant"], &[]),
        &["Belbe, Corrupted Observer"],
    )
    .commanders(A, &["Belbe, Corrupted Observer"])
    .start();
    t.cast_commander(A, "Belbe, Corrupted Observer");
    t.resolve_all();
    cast_x(&mut t, A, "Stumpsquall Hydra", 5, &[]);
    t.resolve_all();
    divide(&mut t, &[2]);
    let all = ["Stumpsquall Hydra", "Belbe, Corrupted Observer"].map(|n| counters(&t, n, "+1/+1"));
    assert!(all == [2, 3] || all == [3, 2]);
}

#[test]
fn crashing_wave() {
    let mut t = duel(
        (&["Ornithopter", "Sol Ring"], &["Crashing Wave"]),
        (&["Hill Giant", "Craw Wurm", "Serra Angel"], &[]),
    );
    let two = [t.target("Hill Giant"), t.target("Craw Wurm")];
    cast_x(&mut t, A, "Crashing Wave", 2, &two);
    t.resolve_all();
    divide(&mut t, &[1]);
    let all = ["Hill Giant", "Craw Wurm", "Serra Angel"].map(|n| (counters(&t, n, "stun"), t.object(n).tapped));
    assert!(all == [(1, true), (2, true), (0, false)] || all == [(2, true), (1, true), (0, false)]);
}

/// Only the next spell, whatever it is.
#[test]
fn marshland_bloodcaster() {
    let mut t = duel(
        (&["Marshland Bloodcaster"], &["Craw Wurm", "Hill Giant", "Shock"]),
        (&[], &[]),
    );
    t.activate(A, "Marshland Bloodcaster", &[]);
    t.resolve_all();
    let by_life =
        |c: &&Choice| matches!(c, Choice::CastAs { object, way: 1, .. } if t.game.name(*object) == "Craw Wurm");
    t.submit(t.options().iter().find(by_life).unwrap().clone());
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!((t.life(A), tapped_lands(&t, A), t.ways("Hill Giant").len()), (14, 2, 1));
}

/// Once, and it stays a Spirit.
#[test]
fn fang() {
    let mut t = duel(
        (&["Fang, Roku's Companion"], &["Doom Blade", "Murder", "Murder"]),
        (&[], &[]),
    );
    for (lives, spirit) in [(true, true), (false, false)] {
        let it = t.target("Fang, Roku's Companion");
        t.cast_and_resolve(A, "Murder", &[it]);
        finish(&mut t, true);
        assert_eq!(t.lives("Fang, Roku's Companion"), lives);
        assert!(
            !spirit || t.now("Fang, Roku's Companion").is_a("Spirit") && t.now("Fang, Roku's Companion").is_a("Dragon")
        );
    }
}

#[test]
fn phabine() {
    let mut t = setup_and(
        (&["Phabine, Boss's Confidant"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Shock"],
    )
    .on_top(A, &["Forest", "Shock"])
    .on_top(B, &["Craw Wurm"])
    .start();
    t.to(Step::BeginCombat);
    finish(&mut t, true);
    assert_eq!(
        (
            mine(&t, A, "Citizen"),
            t.pt("Citizen"),
            t.pt("Phabine, Boss's Confidant")
        ),
        (1, (2, 2), (4, 7))
    );
    assert!(t.holds(A, "Forest") && t.holds(B, "Craw Wurm"));
}

#[test]
fn augusta() {
    for (hers, n) in [("Shock", 2), ("Forest", 1)] {
        let mut t = setup_and((&["Augusta, Order Returned"], &[]), (&[], &[]), &["Shock"]);
        t.seat(A).graveyard = vec!["Shock".into()];
        t.seat(B).graveyard = vec![hers.into()];
        let mut t = t.start();
        t.attack(&["Augusta, Order Returned"]);
        finish(&mut t, true);
        assert_eq!(counters(&t, "Augusta, Order Returned", "+1/+1"), n);
        assert!(t.game.player(B).graveyard.is_empty());
    }
}

/// An Equipment comes from the graveyard, and it's attached at once.
#[test]
fn vault_101() {
    let mut t = setup_and(
        (&["Grizzly Bears"], &["Vault 101: Birthday Party"]),
        (&[], &[]),
        &["Conjurer's Mantle"],
    );
    t.seat(A).graveyard = vec!["Conjurer's Mantle".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Vault 101: Birthday Party", &[]);
    assert_eq!(
        (
            mine(&t, A, "Soldier") + mine(&t, A, "Human Soldier"),
            mine(&t, A, "Food")
        ),
        (1, 1)
    );
    t.go_to_turn(3, Step::PrecombatMain);
    steer(&mut t, &["Conjurer's Mantle", "Grizzly Bears"]);
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
}

#[test]
fn leonardo_da_vinci() {
    let mut t = duel((&["Leonardo da Vinci"], &["Sol Ring", "Shock"]), (&[], &[]));
    let all = t.activations("Leonardo da Vinci");
    t.submit(all[1].clone());
    t.whatever();
    steer(&mut t, &["Sol Ring"]);
    let ring = t.now("Sol Ring");
    assert!(ring.is(CardType::Creature) && ring.is_a("Thopter") && ring.has(&Keyword::Flying));
    assert_eq!(t.pt("Sol Ring"), (0, 2));
    assert!(t.in_exile("Sol Ring"));
    let grow = t.activations("Leonardo da Vinci")[0].clone();
    t.submit(grow);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Sol Ring"), (2, 2));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert_eq!(t.pt("Sol Ring"), (2, 2));
}

#[test]
fn daredevil() {
    for (top, pt) in [
        ("Leonardo da Vinci", (3, 4)),
        ("Flash Thompson, Spider-Fan", (3, 4)),
        ("Daredevil, Man Without Fear", (5, 5)),
    ] {
        let name = "Daredevil, Man Without Fear";
        let mut t = setup_and((&[name], &[]), (&[], &[]), &[top]).on_top(A, &[top]).start();
        t.attack(&[name]);
        finish(&mut t, true);
        assert_eq!(t.pt(name), pt);
        t.to(Step::PostcombatMain);
        assert!(open(&t, top));
        t.go_to_turn(3, Step::PrecombatMain);
        assert!(!open(&t, top));
    }
}

/// Pairs are counted, not permanents, and three colors are none.
#[test]
fn niv_mizzet_guildpact() {
    let name = "Niv-Mizzet, Guildpact";
    let mut t = duel(
        (
            &[
                name,
                "Detention Sphere",
                "Belbe, Corrupted Observer",
                "Belbe, Corrupted Observer",
                "Abaddon the Despoiler",
            ],
            &[],
        ),
        (&[], &[]),
    );
    t.attack(&[name]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(at(B));
    t.submit(at(A));
    let hand = t.hand_size(A);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (22, 12, hand + 2));
}

#[test]
fn detention_sphere() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Detention Sphere"]),
        (&["Grizzly Bears", "Hill Giant"], &["Disenchant"]),
    );
    t.cast(A, "Detention Sphere", &[]);
    steer(&mut t, &["Grizzly Bears"]);
    assert!(!t.lives("Grizzly Bears") && t.lives("Hill Giant"));
    let sphere = t.target("Detention Sphere");
    t.cast_and_resolve(B, "Disenchant", &[sphere]);
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, B, "Grizzly Bears")), (1, 1));
}

/// The owner may cast it for nothing, and only then.
#[test]
fn spell_queller() {
    for yes in [true, false] {
        let mut t = duel((&[], &["Spell Queller"]), (&[], &["Grizzly Bears", "Doom Blade"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Grizzly Bears", &[]);
        t.cast(A, "Spell Queller", &[]);
        finish(&mut t, true);
        assert!(t.in_exile("Grizzly Bears"));
        let spirit = t.target("Spell Queller");
        t.cast_and_resolve(B, "Doom Blade", &[spirit]);
        assert_eq!(t.asked_player(), B);
        finish(&mut t, yes);
        assert_eq!(
            (mine(&t, B, "Grizzly Bears"), t.in_exile("Grizzly Bears")),
            (yes as usize, !yes)
        );
    }
}

#[test]
fn lost_days() {
    for (second, place) in [(true, 1), (false, 0)] {
        let mut t = duel((&[], &["Lost Days"]), (&["Grizzly Bears"], &[]));
        let bears = t.target("Grizzly Bears");
        t.cast_and_resolve(A, "Lost Days", &[bears]);
        assert_eq!(t.asked_player(), B);
        finish(&mut t, second);
        let library = &t.game.player(B).library;
        let there = if second {
            library[library.len() - 1 - place]
        } else {
            library[0]
        };
        assert_eq!((t.game.name(there), mine(&t, A, "Clue")), ("Grizzly Bears".into(), 1));
    }
}

/// How many can be targeted is known as it's cast, and stays so.
#[test]
fn reap() {
    let mut t = setup_and(
        (&[], &["Reap"]),
        (
            &["Belbe, Corrupted Observer", "Marshland Bloodcaster", "Hill Giant"],
            &["Shock"],
        ),
        &["Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into(); 3];
    let mut t = t.start();
    let three = t.game.player(A).graveyard.clone();
    let two = [Target::Player(B), Target::Object(three[0]), Target::Object(three[1])];
    t.cast(A, "Reap", &two);
    let belbe = t.target("Belbe, Corrupted Observer");
    t.cast_and_resolve(B, "Shock", &[belbe]);
    assert_eq!(t.hand_size(A), 2);
}

/// Once each turn, for Otters and noncreature spells.
#[test]
fn harnesser_of_storms() {
    let mut t = setup_and(
        (&["Harnesser of Storms"], &["Grizzly Bears", "Shock", "Shock"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant"],
    )
    .on_top(A, &["Craw Wurm", "Hill Giant"])
    .start();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert!(!open(&t, "Craw Wurm"));
    for _ in 0..2 {
        t.cast(A, "Shock", &[Target::Player(B)]);
        finish(&mut t, true);
    }
    assert!(open(&t, "Craw Wurm") && !t.in_exile("Hill Giant"));
}

#[test]
fn agents_toolkit() {
    let mut t = duel((&[], &["Agent's Toolkit", "Grizzly Bears"]), (&[], &[]));
    t.cast_and_resolve(A, "Agent's Toolkit", &[]);
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    let left: u32 = t.object("Agent's Toolkit").counters.values().sum();
    let moved: u32 = t.object("Grizzly Bears").counters.values().sum();
    assert_eq!((left, moved), (3, 1));
}

#[test]
fn aurelia() {
    for (name, trample, vigilance) in [
        ("Hill Giant", true, false),
        ("Serra Avenger", false, true),
        ("Grizzly Bears", false, false),
    ] {
        let mut t = duel((&["Aurelia, Exemplar of Justice", name], &[]), (&[], &[]));
        t.until(|t| t.asked() == "choose_target");
        choose(&mut t, name);
        t.resolve_all();
        let now = t.now(name);
        let has = (now.has(&Keyword::Trample), now.has(&Keyword::Vigilance));
        assert_eq!(has, (trample, vigilance || name == "Serra Avenger"));
        assert!(t.pt(name).0 >= 4);
    }
}

#[test]
fn deathleaper() {
    let mut t = duel(
        (&["Deathleaper, Terror Weapon", "Hill Giant"], &["Grizzly Bears"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    let strikes = |t: &Table, n: &str| t.now(n).has(&Keyword::DoubleStrike);
    assert!(strikes(&t, "Grizzly Bears") && !strikes(&t, "Hill Giant"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!strikes(&t, "Grizzly Bears"));
}

/// Everything that costs as much as there were counters, or less.
#[test]
fn sarulf() {
    let mut t = duel(
        (&["Sarulf, Realm Eater", "Sol Ring"], &["Shock", "Shock"]),
        (&["Grizzly Bears", "Ornithopter", "White Knight", "Hill Giant"], &[]),
    );
    for n in ["Grizzly Bears", "Ornithopter"] {
        let it = t.target(n);
        t.cast_and_resolve(A, "Shock", &[it]);
    }
    assert_eq!(t.pt("Sarulf, Realm Eater"), (5, 5));
    t.go_to_turn(3, Step::Upkeep);
    finish(&mut t, true);
    assert_eq!(t.pt("Sarulf, Realm Eater"), (3, 3));
    assert!(t.in_exile("White Knight") && t.in_exile("Sol Ring") && t.lives("Hill Giant"));
}

fn library_top(t: &Table, p: PlayerId) -> String {
    t.game.name(*t.game.player(p).library.last().unwrap())
}

#[test]
fn keen_eyed_curator() {
    let mut t = setup_and(
        (&["Keen-Eyed Curator"], &[]),
        (&[], &[]),
        &["Shock", "Divination", "Sol Ring", "Ornithopter"],
    );
    t.seat(B).graveyard = ["Shock", "Divination", "Sol Ring", "Ornithopter"]
        .map(String::from)
        .to_vec();
    let mut t = t.start();
    for (n, pt) in [
        ("Shock", (3, 3)),
        ("Divination", (3, 3)),
        ("Sol Ring", (3, 3)),
        ("Ornithopter", (7, 7)),
    ] {
        let it = dead(&t, B, n);
        t.activate(A, "Keen-Eyed Curator", &[it]);
        t.resolve_all();
        assert_eq!(t.pt("Keen-Eyed Curator"), pt);
    }
}

#[test]
fn cultivator_of_blades() {
    let mut t = duel(
        (&["Cultivator of Blades", "Grizzly Bears", "Hill Giant"], &[]),
        (&[], &[]),
    );
    t.attack(&["Cultivator of Blades", "Grizzly Bears"]);
    finish(&mut t, true);
    assert_eq!(
        (t.pt("Cultivator of Blades"), t.pt("Grizzly Bears"), t.pt("Hill Giant")),
        ((1, 1), (3, 3), (3, 3))
    );
}

/// With ten permanents it can go to the top of the library.
#[test]
fn expel_from_orazca() {
    for top in [true, false] {
        let mut t = duel((&[], &["Expel from Orazca"]), (&["Hill Giant"], &[]));
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Expel from Orazca", &[giant]);
        finish(&mut t, top);
        assert_eq!(
            (t.holds(B, "Hill Giant"), library_top(&t, B) == "Hill Giant"),
            (!top, top)
        );
    }
    let mut t = setup((&[], &["Expel from Orazca"]), (&["Hill Giant"], &[]))
        .field(A, &["Island", "Island", "Island"])
        .start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Expel from Orazca", &[giant]);
    assert!(t.has_priority() && t.holds(B, "Hill Giant"));
}

#[test]
fn plan_for_all_outcomes() {
    let mut t = duel(
        (&[], &["Plan for All Outcomes", "Shock", "Shock"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Plan for All Outcomes", &[]);
    steer(&mut t, &["Hill Giant"]);
    assert!(!t.lives("Hill Giant"));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert!(!t.lives("Jace"));
    t.go_to_turn(2, Step::Upkeep);
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert_eq!(counters(&t, "Jace", "loyalty"), 1);
}

/// It was declared as a blocker, and it goes away before damage.
#[test]
fn ride_down() {
    let mut t = duel(
        (&["Craw Wurm", "Hill Giant"], &["Ride Down"]),
        (&["Grizzly Bears", "Serra Angel"], &[]),
    );
    t.attack(&["Craw Wurm", "Hill Giant"]);
    t.block(&[("Grizzly Bears", "Craw Wurm"), ("Serra Angel", "Hill Giant")]);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Ride Down", &[bears]);
    assert!(t.now("Craw Wurm").has(&Keyword::Trample) && !t.now("Hill Giant").has(&Keyword::Trample));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 14);
}

/// Power and toughness together, as it is now and as the card says.
#[test]
fn wild_pair() {
    let mut t = setup_and(
        (&["Wild Pair"], &["Grizzly Bears", "Hill Giant"]),
        (&[], &[]),
        &["Pendelhaven", "Ornithopter", "Eldrazi Mimic", "Ornithopter"],
    )
    .on_top(A, &["Ornithopter", "Eldrazi Mimic", "Hill Giant"])
    .start();
    t.cast(A, "Grizzly Bears", &[]);
    t.resolve_all();
    t.yes();
    t.whatever();
    assert!(!t.lives("Eldrazi Mimic") && !t.lives("Ornithopter") && !t.lives("Hill Giant"));
    t.cast(A, "Hill Giant", &[]);
    t.resolve_all();
    t.yes();
    steer(&mut t, &["Hill Giant"]);
    assert_eq!(mine(&t, A, "Hill Giant"), 2);
}

#[test]
fn manabond() {
    for (yes, left) in [(true, 0), (false, 3)] {
        let mut t = duel((&["Manabond"], &["Forest", "Island", "Shock"]), (&[], &[]));
        let lands = t.game.battlefield().len();
        t.to(Step::End);
        finish(&mut t, yes);
        assert_eq!(
            (t.hand_size(A), t.game.battlefield().len()),
            (left, lands + if yes { 2 } else { 0 })
        );
        assert_eq!(t.in_graveyard(A, "Shock"), yes);
    }
}

#[test]
fn rent_is_due() {
    for (field, stays) in [
        (&["Rent Is Due", "Grizzly Bears", "Hill Giant"][..], true),
        (&["Rent Is Due", "Grizzly Bears"], false),
    ] {
        let mut t = duel((field, &[]), (&[], &[]));
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!((t.lives("Rent Is Due"), t.hand_size(A)), (stays, stays as usize));
    }
}

/// Everybody's lands go back.
#[test]
fn storm_cauldron() {
    let mut t = duel(
        (&["Storm Cauldron"], &["Shock", "Forest", "Forest", "Forest"]),
        (&[], &["Shock"]),
    );
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert!(t.holds(A, "Mountain"));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    assert!(t.holds(B, "Mountain"));
    for left in [3, 2] {
        assert_eq!(t.hand_size(A), left + 1);
        let land = t.in_hand(A, "Forest");
        t.give_priority(A);
        t.submit(Choice::PlayLand(land));
    }
    assert!(!t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
}

#[test]
fn winter_misanthropic_guide() {
    let mut t = setup_and(
        (&["Winter, Misanthropic Guide"], &[]),
        (&[], &["Shock"]),
        &["Divination", "Sol Ring", "Grizzly Bears"],
    );
    t.seat(A).graveyard = ["Shock", "Divination", "Sol Ring", "Grizzly Bears"]
        .map(String::from)
        .to_vec();
    t.seat(B).hand = vec!["Shock".into(); 6];
    let mut t = t.start();
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.hand_size(B), 3);
}

#[test]
fn exiled_cards() {
    let mut t = setup(
        (
            &["Grizzly Bears"],
            &[
                "Riftsweeper",
                "Pull from Eternity",
                "Swords to Plowshares",
                "Swords to Plowshares",
            ],
        ),
        (&["Hill Giant"], &[]),
    )
    .start();
    for n in ["Grizzly Bears", "Hill Giant"] {
        let it = t.target(n);
        t.cast_and_resolve(A, "Swords to Plowshares", &[it]);
    }
    let giant = *t
        .game
        .exile()
        .iter()
        .find(|o| t.game.name(**o) == "Hill Giant")
        .unwrap();
    t.cast_and_resolve(A, "Pull from Eternity", &[Target::Object(giant)]);
    assert!(t.in_graveyard(B, "Hill Giant"));
    t.cast(A, "Riftsweeper", &[]);
    finish(&mut t, true);
    assert!(t.game.exile().is_empty());
    let library = &t.game.player(A).library;
    assert!(library.iter().any(|o| t.game.name(*o) == "Grizzly Bears"));
}

#[test]
fn enchanters_bane() {
    for (yes, life) in [(true, 20), (false, 16)] {
        let mut t = duel((&["Enchanter's Bane"], &[]), (&["Worship"], &[]));
        t.until(|t| t.asked() == "choose_target");
        choose(&mut t, "Worship");
        t.resolve_all();
        assert_eq!(t.asked_player(), B);
        finish(&mut t, yes);
        assert_eq!((t.life(B), t.lives("Worship")), (life, !yes));
    }
}

#[test]
fn last_one_standing() {
    let all = ["Grizzly Bears", "Hill Giant", "Craw Wurm"];
    let mut t = duel((&all, &["Last One Standing"]), (&["Serra Angel"], &[]));
    t.cast_and_resolve(A, "Last One Standing", &[]);
    let left = all.iter().chain(&["Serra Angel"]).filter(|n| t.lives(n)).count();
    assert_eq!(left, 1);
}

#[test]
fn breakthrough() {
    let mut t = duel((&[], &["Breakthrough", "Shock", "Hill Giant"]), (&[], &[]));
    cast_x(&mut t, A, "Breakthrough", 2, &[]);
    steer(&mut t, &["Hill Giant"]);
    assert!(t.holds(A, "Hill Giant") && t.hand_size(A) == 2);
}

/// Something else that was there has to leave, or something be warped.
#[test]
fn hymn_of_the_faller() {
    for (dies, cards) in [(true, 2), (false, 1)] {
        let mut t = duel((&["Ornithopter"], &["Shock", "Hymn of the Faller"]), (&[], &[]));
        let to = if dies {
            t.target("Ornithopter")
        } else {
            Target::Player(B)
        };
        t.cast_and_resolve(A, "Shock", &[to]);
        t.cast(A, "Hymn of the Faller", &[]);
        finish(&mut t, true);
        assert_eq!((t.hand_size(A), t.life(A)), (cards, 19));
    }
}

/// The new one and the one that's transformed can be the same.
#[test]
fn sunder_the_gateway() {
    let mut t = duel((&[], &["Sunder the Gateway"]), (&["Sol Ring"], &[]));
    t.submit(Choice::Cast(t.in_hand(A, "Sunder the Gateway")));
    t.submit(Choice::Mode(1));
    t.whatever();
    t.resolve_all();
    let it = t
        .game
        .battlefield()
        .iter()
        .find(|o| t.game.object(**o).unwrap().token)
        .unwrap();
    let now = t.game.characteristics(*it).unwrap();
    assert!(now.is(CardType::Creature) && now.is(CardType::Artifact) && now.is_a("Phyrexian"));
    assert_eq!((now.power, now.toughness), (Some(2), Some(2)));
}

#[test]
fn tariel() {
    let mut t = setup_and(
        (&["Tariel, Reckoner of Souls"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Shock"],
    );
    t.seat(B).graveyard = vec!["Shock".into(), "Craw Wurm".into(), "Shock".into()];
    let mut t = t.start();
    t.activate(A, "Tariel, Reckoner of Souls", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// Only commanders, and not to the hand.
#[test]
fn leadership_vacuum() {
    let mut t = setup_and(
        (&[], &["Leadership Vacuum"]),
        (&["Grizzly Bears"], &[]),
        &["Belbe, Corrupted Observer"],
    )
    .commanders(B, &["Belbe, Corrupted Observer"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, "Belbe, Corrupted Observer");
    t.resolve_all();
    t.cast_and_resolve(A, "Leadership Vacuum", &[Target::Player(B)]);
    assert!(t.in_command(B, "Belbe, Corrupted Observer").is_some() && t.lives("Grizzly Bears"));
}

/// Also from the graveyard, and only that one.
#[test]
fn kassandra() {
    let spear = "The Spear of Leonidas";
    let mut t = setup_and(
        (&["Grizzly Bears"], &["Kassandra, Eagle Bearer"]),
        (&[], &[]),
        &[spear, "Sol Ring"],
    );
    t.seat(A).graveyard = vec![spear.into(), "Sol Ring".into()];
    let mut t = t.start();
    t.cast(A, "Kassandra, Eagle Bearer", &[]);
    finish(&mut t, true);
    assert!(t.lives(spear) && !t.lives("Sol Ring"));
}

/// Only creatures of others that are no tokens, for two mana each.
#[test]
fn valentin() {
    let mut t = duel(
        (&["Valentin, Dean of the Vein", "Hill Giant"], &["Wrath of God"]),
        (&["Grizzly Bears", "Craw Wurm"], &[]),
    );
    t.cast(A, "Wrath of God", &[]);
    finish(&mut t, true);
    assert!(t.in_exile("Grizzly Bears") && t.in_exile("Craw Wurm") && t.in_graveyard(A, "Hill Giant"));
    assert_eq!((mine(&t, A, "Pest"), tapped_lands(&t, A)), (2, 8));
}

#[test]
fn outlaws_merriment() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..12 {
        let mut t = setup((&["Outlaws' Merriment"], &[]), (&[], &[])).start_with(seed);
        t.go_to_turn(3, Step::Upkeep);
        finish(&mut t, true);
        let it = *t
            .game
            .battlefield()
            .iter()
            .find(|o| t.game.object(**o).unwrap().token)
            .unwrap();
        let now = t.game.characteristics(it).unwrap();
        assert!(now.is_a("Human") && now.has(&Keyword::Haste) && now.colors.len() == 2);
        assert_eq!(t.life(A) + t.life(B) < 40, now.is_a("Rogue"));
        seen.insert((now.power, now.toughness));
    }
    assert_eq!(seen.len(), 3);
}

/// Not in this turn, but at the end of the next.
#[test]
fn chance_for_glory() {
    let mut t = duel((&["Grizzly Bears"], &["Chance for Glory"]), (&[], &["Doom Blade"]));
    t.cast_and_resolve(A, "Chance for Glory", &[]);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Doom Blade", &[bears]);
    assert!(t.lives("Grizzly Bears"));
    t.go_to_turn(2, Step::PostcombatMain);
    assert_eq!(t.game.active_player(), A);
    t.until(|_| false);
    assert!(t.game.decision().is_none() && t.game.turn() == 2);
}

/// Two more for the second target, and the creatures of both.
#[test]
fn officious_interrogation() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Officious Interrogation"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Officious Interrogation", &[Target::Player(A), Target::Player(B)]);
    assert_eq!((mine(&t, A, "Clue"), tapped_lands(&t, A)), (3, 4));
}

/// The next spell can come at any time, and makes one trigger.
#[test]
fn ride_the_avalanche() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Ride the Avalanche", "Craw Wurm", "Hill Giant"]),
        (&[], &[]),
    );
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(!t.castable("Craw Wurm"));
    t.cast_and_resolve(A, "Ride the Avalanche", &[]);
    t.cast_and_resolve(A, "Craw Wurm", &[t.target("Grizzly Bears")]);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Craw Wurm")), ((8, 8), (6, 4)));
    t.give_priority(A);
    assert!(!t.castable("Hill Giant"));
}

#[test]
fn rally_the_ancestors() {
    let mut t = setup_and(
        (&[], &["Rally the Ancestors"]),
        (&[], &[]),
        &["Grizzly Bears", "Hill Giant", "Craw Wurm"],
    );
    t.seat(A).graveyard = ["Grizzly Bears", "Hill Giant", "Craw Wurm"].map(String::from).to_vec();
    let mut t = t.start();
    cast_x(&mut t, A, "Rally the Ancestors", 4, &[]);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && t.lives("Hill Giant") && !t.lives("Craw Wurm"));
    assert!(t.in_exile("Rally the Ancestors"));
    t.go_to_turn(3, Step::Draw);
    assert!(t.in_exile("Grizzly Bears") && t.in_exile("Hill Giant"));
}

/// Those that died under your control, tokens apart.
#[test]
fn vile_redeemer() {
    let mut t = duel(
        (
            &["Ornithopter", "Hill Giant", "Sol Ring"],
            &["Wrath of God", "Vile Redeemer", "Raise the Alarm"],
        ),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.cast_and_resolve(A, "Wrath of God", &[]);
    t.cast(A, "Vile Redeemer", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Eldrazi Scion"), 2);
}

/// What it puts there attacks, so it happens again with a smaller one.
#[test]
fn arni_metalbrow() {
    let mut t = duel(
        (&["Arni Metalbrow"], &["Grizzly Bears", "Ornithopter", "Hill Giant"]),
        (&[], &[]),
    );
    t.attack(&["Arni Metalbrow"]);
    t.until(|t| t.options().contains(&Choice::Yes));
    t.yes();
    t.until(|t| t.asked() == "pick");
    assert!(aimable(&t, "Grizzly Bears") && !aimable(&t, "Hill Giant"));
    choose(&mut t, "Grizzly Bears");
    t.until(|t| t.options().contains(&Choice::Yes));
    t.yes();
    t.until(|t| t.asked() == "pick");
    choose(&mut t, "Ornithopter");
    finish(&mut t, false);
    assert!(t.object("Ornithopter").tapped && t.object("Grizzly Bears").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 15);
}

#[test]
fn tomik() {
    let mut t = setup_and(
        (&["Tomik, Distinguished Advokist"], &["Stone Rain"]),
        (&["Crucible of Worlds"], &["Stone Rain"]),
        &[],
    );
    t.seat(B).graveyard = vec!["Forest".into()];
    let mut t = t.start();
    assert!(t.castable("Stone Rain"));
    t.go_to_turn(2, Step::PrecombatMain);
    let forest = dead(&t, B, "Forest").object().unwrap();
    let playable = |c: &Choice| *c == Choice::PlayLand(forest);
    assert!(!t.options().iter().any(playable));
    if t.castable("Stone Rain") {
        t.submit(Choice::Cast(t.in_hand(B, "Stone Rain")));
        assert!(t
            .options()
            .iter()
            .all(|c| matches!(c, Choice::Target(Target::Object(o)) if t.game.controller(*o) == Some(B))));
    }
}

#[test]
fn hide_in_plain_sight() {
    let top = ["Grizzly Bears", "Shock", "Forest", "Hill Giant", "Craw Wurm"];
    let mut t = setup_and((&[], &["Hide in Plain Sight"]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    let before = t.game.battlefield().len();
    t.cast(A, "Hide in Plain Sight", &[]);
    finish(&mut t, true);
    assert_eq!(t.game.battlefield().len(), before + 2);
    let down = t.game.battlefield()[before..]
        .iter()
        .map(|o| t.game.characteristics(*o).unwrap());
    assert!(down
        .into_iter()
        .all(|c| (c.power, c.toughness) == (Some(2), Some(2)) && c.name.is_empty()));
}

/// Half of 20 isn't less than half.
#[test]
fn anya() {
    for (life, pt, safe) in [(10, (4, 4), false), (9, (7, 7), true)] {
        let t = setup((&["Anya, Merciless Angel"], &[]), (&[], &[]))
            .life(B, life)
            .start();
        assert_eq!(t.pt("Anya, Merciless Angel"), pt);
        assert_eq!(t.now("Anya, Merciless Angel").has(&Keyword::Indestructible), safe);
    }
}

/// From the bottom, if it isn't stronger.
#[test]
fn grenzo_and_cellar_door() {
    let mut t = setup_and(
        (&["Grenzo, Dungeon Warden", "Cellar Door"], &[]),
        (&[], &[]),
        &["Grizzly Bears", "Hill Giant"],
    );
    t.seat(A).library.extend(["Hill Giant".into(), "Grizzly Bears".into()]);
    t.seat(B).library.push("Hill Giant".into());
    let mut t = t.start();
    for n in ["Grizzly Bears", "Hill Giant"] {
        t.activate(A, "Grenzo, Dungeon Warden", &[]);
        t.resolve_all();
        assert_eq!(
            (t.lives(n), t.in_graveyard(A, n)),
            (n == "Grizzly Bears", n != "Grizzly Bears")
        );
    }
    t.activate(A, "Cellar Door", &[Target::Player(B)]);
    t.resolve_all();
    assert!(t.in_graveyard(B, "Hill Giant") && mine(&t, A, "Zombie") == 1);
}

#[test]
fn nicol_bolas() {
    let back = "Nicol Bolas, the Arisen";
    let mut t = setup_and((&["Nicol Bolas, the Ravager"], &[]), (&[], &["Shock"]), &["Craw Wurm"]);
    t.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    t.activate(A, "Nicol Bolas, the Ravager", &[]);
    t.resolve_all();
    assert!(t.lives(back) && t.hand_size(B) == 1);
    let wurm = dead(&t, B, "Craw Wurm");
    let take = t.activations(back)[2].clone();
    t.submit(take);
    t.submit(Choice::Target(wurm));
    t.resolve_all();
    assert_eq!((mine(&t, A, "Craw Wurm"), counters(&t, back, "loyalty")), (1, 3));
}

/// A copy of a card that's in a graveyard, three times.
#[test]
fn daretti() {
    let name = "Daretti, Ingenious Iconoclast";
    let mut t = setup_and((&[name], &[]), (&["Grizzly Bears"], &[]), &["Sol Ring"]);
    t.seat(B).graveyard = vec!["Sol Ring".into()];
    let mut t = t.start();
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let more = t.activations(name)[0].clone();
        t.submit(more);
        t.resolve_all();
    }
    assert_eq!(mine(&t, A, "Construct"), 3);
    t.go_to_turn(7, Step::PrecombatMain);
    let ring = dead(&t, B, "Sol Ring");
    let last = t.activations(name).last().unwrap().clone();
    t.submit(last);
    t.submit(Choice::Target(ring));
    t.resolve_all();
    assert_eq!(mine(&t, A, "Sol Ring"), 3);
}

/// Each player whose land is destroyed can look for another.
#[test]
fn krenkos_buzzcrusher() {
    let mut t = duel((&["Pendelhaven"], &["Krenko's Buzzcrusher"]), (&["Pendelhaven"], &[]));
    let forests = (mine(&t, A, "Forest"), mine(&t, B, "Forest"));
    let t0 = t.game.battlefield().len();
    t.cast(A, "Krenko's Buzzcrusher", &[]);
    t.resolve_all();
    let hers = t
        .all_on_field("Pendelhaven")
        .into_iter()
        .find(|o| t.game.controller(*o) == Some(B))
        .unwrap();
    while !t.has_priority() {
        let c = t
            .options()
            .iter()
            .find(|c| **c == Choice::Object(hers))
            .unwrap_or(&t.options()[0])
            .clone();
        t.submit(c);
    }
    assert_eq!(mine(&t, B, "Pendelhaven"), 0);
    // There is no basic land in these libraries.
    assert_eq!((mine(&t, A, "Forest"), mine(&t, B, "Forest")), forests);
    assert!(t.game.battlefield().len() < t0 + 1);
}

/// On those of any player, and also on what has just come back.
#[test]
fn invoke_justice() {
    let mut t = setup_and((&["Hill Giant"], &["Invoke Justice"]), (&[], &[]), &["Craw Wurm"]);
    t.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    let wurm = dead(&t, A, "Craw Wurm");
    t.cast(A, "Invoke Justice", &[wurm, Target::Player(A)]);
    t.resolve_all();
    divide(&mut t, &[1]);
    let all = ["Hill Giant", "Craw Wurm"].map(|n| counters(&t, n, "+1/+1"));
    assert!(all == [1, 3] || all == [3, 1]);
}

#[test]
fn ashiok() {
    let name = "Ashiok, Nightmare Weaver";
    let mut t = setup_and(
        (&[name], &[]),
        (&[], &["Shock"]),
        &["Grizzly Bears", "Hill Giant", "Craw Wurm"],
    )
    .on_top(B, &["Grizzly Bears", "Hill Giant", "Craw Wurm"])
    .start();
    let more = t.activations(name)[0].clone();
    t.submit(more);
    t.submit(at(B));
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm"));
    t.go_to_turn(3, Step::PrecombatMain);
    let take = t.activations(name)[1].clone();
    t.submit(take);
    t.submit(Choice::Number(2));
    t.resolve_all();
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!((mine(&t, A, "Grizzly Bears"), counters(&t, name, "loyalty")), (1, 3));
    assert!(t.now("Grizzly Bears").is_a("Nightmare") && t.now("Grizzly Bears").is_a("Bear"));
}

#[test]
fn the_fifth_doctor() {
    let mut t = duel(
        (&["The Fifth Doctor", "Hill Giant", "Craw Wurm"], &["Grizzly Bears"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.attack(&["Craw Wurm"]);
    t.to(Step::End);
    t.resolve_all();
    let all = ["The Fifth Doctor", "Hill Giant", "Craw Wurm", "Grizzly Bears"].map(|n| counters(&t, n, "+1/+1"));
    assert_eq!(all, [1, 1, 0, 0]);
    assert!(t.object("Craw Wurm").tapped);
}

/// A land of each type and a creature of each color, and one can be several.
#[test]
fn coalition_victory() {
    for (creature, won) in [("Niv-Mizzet, Guildpact", true), ("Phabine, Boss's Confidant", false)] {
        let mut t = duel((&[creature], &["Coalition Victory"]), (&[], &[]));
        t.cast_and_resolve(A, "Coalition Victory", &[]);
        assert_eq!(t.game.decision().is_none(), won);
    }
}

#[test]
fn psychic_spiral() {
    let mut t = setup_and((&[], &["Psychic Spiral"]), (&[], &[]), &["Shock"]);
    t.seat(A).graveyard = vec!["Shock".into(); 4];
    let mut t = t.start();
    t.cast_and_resolve(A, "Psychic Spiral", &[Target::Player(B)]);
    assert_eq!(
        (t.game.player(A).graveyard.len(), t.game.player(B).graveyard.len()),
        (1, 4)
    );
}

#[test]
fn eldritch_pact() {
    let mut t = setup_and((&[], &["Eldritch Pact"]), (&[], &[]), &["Shock"]);
    t.seat(A).graveyard = vec!["Shock".into(); 4];
    let mut t = t.start();
    t.cast_and_resolve(A, "Eldritch Pact", &[Target::Player(A)]);
    assert_eq!((t.life(A), t.hand_size(A)), (16, 4));
}

/// The token wasn't cast, so there is no third.
#[test]
fn ran_and_shaw() {
    for (dragons, n) in [(3, 2), (2, 1)] {
        let mut t = setup_and((&[], &["Ran and Shaw"]), (&[], &[]), &["Fang, Roku's Companion"]);
        t.seat(A).graveyard = vec!["Fang, Roku's Companion".into(); dragons];
        let mut t = t.start();
        t.cast_and_resolve(A, "Ran and Shaw", &[]);
        assert_eq!(mine(&t, A, "Ran and Shaw"), n);
    }
}

#[test]
fn apocalypse_hydra() {
    for (x, n) in [(4, 4), (5, 10)] {
        let mut t = duel((&[], &["Apocalypse Hydra"]), (&[], &[]));
        cast_x(&mut t, A, "Apocalypse Hydra", x, &[]);
        t.resolve_all();
        assert_eq!(t.pt("Apocalypse Hydra"), (n, n));
        t.activate(A, "Apocalypse Hydra", &[Target::Player(B)]);
        t.resolve_all();
        assert_eq!((t.life(B), t.pt("Apocalypse Hydra")), (19, (n - 1, n - 1)));
    }
}

#[test]
fn azure_fleet_admiral() {
    let mut t = duel(
        (&["Azure Fleet Admiral"], &["Azure Fleet Admiral"]),
        (&["Grizzly Bears"], &[]),
    );
    t.attack(&["Azure Fleet Admiral"]);
    t.until(|t| t.asked() == "declare_blockers");
    assert!(t.options().iter().any(|c| matches!(c, Choice::Block { .. })));
    // Player B hits back and is the monarch when player A attacks again.
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Azure Fleet Admiral", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    let bears = t.on_field("Grizzly Bears");
    t.submit(Choice::Attack {
        attacker: bears,
        defender: Target::Player(A),
    });
    t.go_to_turn(3, Step::PrecombatMain);
    t.go_to_attackers();
    let one = t.all_on_field("Azure Fleet Admiral")[0];
    t.submit(Choice::Attack {
        attacker: one,
        defender: Target::Player(B),
    });
    t.submit(Choice::Done);
    let mut blocked = false;
    while t.game.turn() == 3 && t.game.step() != Step::PostcombatMain {
        blocked |= t.options().iter().any(|c| matches!(c, Choice::Block { .. }));
        let c = if t.has_priority() {
            Choice::Pass
        } else {
            t.options().last().unwrap().clone()
        };
        t.submit(c);
    }
    assert!(!blocked);
}

#[test]
fn gate_colossus() {
    let mut t = setup_and(
        (&["Azorius Guildgate"], &["Gate Colossus", "Azorius Guildgate"]),
        (&[], &[]),
        &[],
    );
    t.seat(A).graveyard = vec!["Gate Colossus".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Gate Colossus", &[]);
    assert_eq!(tapped_lands(&t, A), 7);
    let gate = t.in_hand(A, "Azorius Guildgate");
    t.submit(Choice::PlayLand(gate));
    finish(&mut t, true);
    assert_eq!(library_top(&t, A), "Gate Colossus");
}

#[test]
fn sorin_the_mirthless() {
    for (yes, life) in [(true, 14), (false, 20)] {
        let mut t = setup_and((&["Sorin the Mirthless"], &[]), (&[], &[]), &["Craw Wurm"])
            .on_top(A, &["Craw Wurm"])
            .start();
        let more = t.activations("Sorin the Mirthless")[0].clone();
        t.submit(more);
        t.resolve_all();
        finish(&mut t, yes);
        assert_eq!((t.life(A), t.holds(A, "Craw Wurm")), (life, yes));
    }
}

/// Anyone's life total counts.
#[test]
fn game_over() {
    for (life, lands) in [(10, 3), (11, 5)] {
        let mut t = setup((&["Grizzly Bears"], &["Game Over"]), (&[], &[]))
            .life(B, life)
            .start();
        t.cast_and_resolve(A, "Game Over", &[]);
        assert_eq!((tapped_lands(&t, A), t.lives("Grizzly Bears")), (lands, false));
    }
}

/// The land goes to the one who is targeted.
#[test]
fn yavimaya_dryad() {
    let mut t = setup_and((&[], &["Yavimaya Dryad"]), (&[], &[]), &["Forest"])
        .on_top(A, &["Forest"])
        .start();
    let before = mine(&t, B, "Forest");
    t.cast(A, "Yavimaya Dryad", &[]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(at(B));
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Forest"), before + 1);
}

/// Each time that player has cast one.
#[test]
fn commanders_insight() {
    let mut t = setup_and(
        (&[], &["Commander's Insight"]),
        (&[], &[]),
        &["Belbe, Corrupted Observer"],
    )
    .commanders(A, &["Belbe, Corrupted Observer"])
    .start();
    t.cast_commander(A, "Belbe, Corrupted Observer");
    t.resolve_all();
    cast_x(&mut t, A, "Commander's Insight", 2, &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 3);
}

#[test]
fn tangleweave_armor() {
    let mut t = setup_and(
        (&[], &["Tangleweave Armor"]),
        (&[], &[]),
        &["Phabine, Boss's Confidant", "Belbe, Corrupted Observer"],
    )
    .commanders(A, &["Phabine, Boss's Confidant", "Belbe, Corrupted Observer"])
    .start();
    t.cast_and_resolve(A, "Tangleweave Armor", &[]);
    assert_eq!(t.pt("Phyrexian Germ"), (6, 6));
}

/// The numbers are those of the other one as this is carried out.
#[test]
fn eldrazi_mimic() {
    let mut t = duel((&["Eldrazi Mimic"], &["Ornithopter", "Gate Colossus"]), (&[], &[]));
    for (n, pt) in [("Ornithopter", (0, 2)), ("Gate Colossus", (8, 8))] {
        t.cast(A, n, &[]);
        finish(&mut t, true);
        assert_eq!(t.pt("Eldrazi Mimic"), pt);
    }
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Eldrazi Mimic"), (2, 1));
}

#[test]
fn zedruu() {
    let mut t = duel(
        (&["Zedruu the Greathearted", "Sol Ring", "Ornithopter"], &[]),
        (&[], &[]),
    );
    for n in ["Sol Ring", "Ornithopter"] {
        let it = t.target(n);
        t.activate(A, "Zedruu the Greathearted", &[Target::Player(B), it]);
        t.resolve_all();
        assert_eq!(mine(&t, B, n), 1);
    }
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (22, 2));
}

/// Only with enough counters, which is soon the case if they are doubled.
#[test]
fn jace_reality_sculptor() {
    let name = "Jace, Reality Sculptor";
    let mut t = duel((&[name, "Doubling Season", "Doubling Season"], &[]), (&[], &[]));
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert_eq!(t.activations(name).len(), if turn == 1 { 2 } else { 3 }, "{turn}");
        let more = t.activations(name)[0].clone();
        t.submit(more);
        finish(&mut t, true);
    }
}

#[test]
fn skyscribing() {
    let mut t = duel((&[], &["Skyscribing"]), (&[], &[]));
    let it = t.in_hand(A, "Skyscribing");
    assert!(t.activations_of(it).is_empty());
    t.go_to_turn(3, Step::Upkeep);
    let forecast = t.activations_of(it)[0].clone();
    let (mine, hers) = (t.hand_size(A), t.hand_size(B));
    t.submit(forecast);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (mine + 1, hers + 1));
    assert!(t.activations_of(it).is_empty() && t.holds(A, "Skyscribing"));
}

/// Only one card, of all that were exiled.
#[test]
fn krang_and_shredder_cast_one() {
    // The one between them is drawn.
    let top = ["Hill Giant", "Forest", "Craw Wurm"];
    let mut t = setup_and((&["Krang & Shredder", "Ornithopter"], &["Shock"]), (&[], &[]), &top)
        .on_top(B, &top)
        .start();
    for turn in [1, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.attack(&["Krang & Shredder"]);
        t.resolve_all();
    }
    assert!(t.in_exile("Hill Giant") && t.in_exile("Craw Wurm"));
    let bird = t.target("Ornithopter");
    t.cast_and_resolve(A, "Shock", &[bird]);
    t.to(Step::End);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Hill Giant") + mine(&t, A, "Craw Wurm"), 1);
}

#[test]
fn nahiri_heir_of_the_ancients() {
    let name = "Nahiri, Heir of the Ancients";
    let mut t = duel((&[name, "Transmogrant's Crown"], &[]), (&["Hill Giant"], &[]));
    let more = t.activations(name)[0].clone();
    t.submit(more);
    t.resolve_all();
    finish(&mut t, true);
    let it = *t
        .game
        .battlefield()
        .iter()
        .find(|o| t.game.object(**o).unwrap().token)
        .unwrap();
    assert_eq!(t.object("Transmogrant's Crown").attached_to, Some(it));
    t.go_to_turn(3, Step::PrecombatMain);
    let shoot = t.activations(name)[2].clone();
    t.submit(shoot);
    t.submit(Choice::Target(t.target("Hill Giant")));
    t.resolve_all();
    assert_eq!(t.object("Hill Giant").damage, 2);
}

/// Exactly X, no less.
#[test]
fn immortal_servitude() {
    let mut t = setup_and(
        (&[], &["Immortal Servitude"]),
        (&[], &[]),
        &["Grizzly Bears", "Hill Giant", "White Knight"],
    );
    t.seat(A).graveyard = ["Grizzly Bears", "Hill Giant", "White Knight"]
        .map(String::from)
        .to_vec();
    let mut t = t.start();
    cast_x(&mut t, A, "Immortal Servitude", 2, &[]);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && t.lives("White Knight") && !t.lives("Hill Giant"));
}

/// The creature that was enchanted last fights, also if the Aura is gone.
#[test]
fn cartouche_of_strength() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Craw Wurm"], &["Cartouche of Strength"]),
            (&["Serra Angel"], &["Disenchant"]),
        );
        t.cast(A, "Cartouche of Strength", &[t.target("Craw Wurm")]);
        t.resolve();
        t.until(|t| t.asked() == "choose_target");
        choose(&mut t, "Serra Angel");
        if gone {
            let aura = t.target("Cartouche of Strength");
            t.cast(B, "Disenchant", &[aura]);
            t.resolve();
        }
        finish(&mut t, true);
        assert!(t.in_graveyard(B, "Serra Angel"));
        assert_eq!((t.lives("Craw Wurm"), t.in_graveyard(A, "Craw Wurm")), (!gone, gone));
    }
}

#[test]
fn nightmare_unmaking() {
    for (mode, dead_one, left) in [(0, "Craw Wurm", "Grizzly Bears"), (1, "Grizzly Bears", "Craw Wurm")] {
        let hand = ["Nightmare Unmaking", "Shock", "Shock", "Shock"];
        let mut t = duel((&["Craw Wurm", "Hill Giant", "Grizzly Bears"], &hand), (&[], &[]));
        t.submit(Choice::Cast(t.in_hand(A, "Nightmare Unmaking")));
        t.submit(Choice::Mode(mode));
        t.whatever();
        t.resolve_all();
        assert!(t.in_exile(dead_one) && t.lives(left) && t.lives("Hill Giant"));
    }
}

#[test]
fn foul_tongue_shriek() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant", "Craw Wurm"], &["Foul-Tongue Shriek"]),
        (&[], &[]),
    );
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.cast_and_resolve(A, "Foul-Tongue Shriek", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B)), (22, 18));
}

/// Each player's own card, and no instant.
#[test]
fn gate_to_the_aether() {
    let mut t = setup_and((&["Gate to the Aether"], &[]), (&[], &[]), &["Craw Wurm", "Shock"])
        .on_top(B, &["Craw Wurm"])
        .on_top(A, &["Shock"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.asked_player(), B);
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Craw Wurm"), 1);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert!(t.has_priority() && library_top(&t, A) == "Shock");
}

#[test]
fn koth_of_the_hammer() {
    let name = "Koth of the Hammer";
    let mut t = duel((&[name], &[]), (&[], &[]));
    let land = t
        .all_on_field("Mountain")
        .into_iter()
        .find(|o| t.game.controller(*o) == Some(A))
        .unwrap();
    let wake = t.activations(name)[0].clone();
    t.submit(wake);
    t.submit(Choice::Target(Target::Object(land)));
    t.resolve_all();
    let now = t.game.characteristics(land).unwrap();
    assert!(now.is(CardType::Land) && now.is(CardType::Creature) && now.is_a("Elemental") && now.is_a("Mountain"));
    assert_eq!((now.power, now.toughness, now.colors.len()), (Some(4), Some(4), 1));
    t.go_to_turn(3, Step::PrecombatMain);
    let mana = t.activations(name)[1].clone();
    t.submit(mana);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 8);
}

#[test]
fn vengeful_regrowth() {
    let mut t = setup_and((&[], &["Vengeful Regrowth"]), (&[], &[]), &["Pendelhaven", "Forest"]);
    t.seat(A).graveyard = vec!["Forest".into(), "Pendelhaven".into(), "Forest".into()];
    let mut t = t.start();
    let two = t.game.player(A).graveyard[..2]
        .iter()
        .map(|o| Target::Object(*o))
        .collect::<Vec<_>>();
    t.cast_and_resolve(A, "Vengeful Regrowth", &two);
    assert_eq!(
        (mine(&t, A, "Plant Warrior"), t.object("Pendelhaven").tapped),
        (2, true)
    );
}

#[test]
fn iridian_maelstrom() {
    let mut t = duel(
        (&["Niv-Mizzet, Guildpact", "Ornithopter"], &["Iridian Maelstrom"]),
        (&["Phabine, Boss's Confidant"], &[]),
    );
    t.cast_and_resolve(A, "Iridian Maelstrom", &[]);
    assert!(t.lives("Niv-Mizzet, Guildpact") && !t.lives("Ornithopter") && !t.lives("Phabine, Boss's Confidant"));
}

#[test]
fn back_on_top() {
    let mut t = setup_and(
        (&["Sequestered Stash"], &["Glowspore Shaman"]),
        (&[], &[]),
        &["Sol Ring", "Shock", "Craw Wurm"],
    )
    .on_top(A, &["Shock", "Forest", "Craw Wurm", "Shock", "Sol Ring"])
    .start();
    t.cast(A, "Glowspore Shaman", &[]);
    steer(&mut t, &["Forest"]);
    assert_eq!(
        (library_top(&t, A), t.game.player(A).graveyard.len()),
        ("Forest".into(), 2)
    );
    let dig = t.activations("Sequestered Stash")[0].clone();
    t.submit(dig);
    t.whatever();
    steer(&mut t, &["Sol Ring"]);
    assert!(library_top(&t, A) == "Sol Ring" && t.in_graveyard(A, "Sequestered Stash"));
}

/// Only what shares a creature type with the one that carries it.
#[test]
fn conjurers_mantle() {
    let top = ["Craw Wurm", "Eldrazi Mimic", "Grizzly Bears", "Shock"];
    let mut t = setup_and((&["Conjurer's Mantle", "Grizzly Bears"], &[]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Conjurer's Mantle", &[bears]);
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.asked() == "pick");
    assert!(aimable(&t, "Grizzly Bears") && !aimable(&t, "Craw Wurm") && !aimable(&t, "Shock"));
    choose(&mut t, "Grizzly Bears");
    finish(&mut t, true);
    assert!(t.holds(A, "Grizzly Bears"));
}

#[test]
fn simple_numbers() {
    let mut t = duel(
        (
            &["Sylvan Advocate", "Pendelhaven"],
            &["Resolute Archangel", "Hurkyl's Recall"],
        ),
        (&["Sol Ring", "Ornithopter"], &["Shock"]),
    );
    assert_eq!(t.pt("Sylvan Advocate"), (4, 5));
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    t.cast_and_resolve(A, "Resolute Archangel", &[]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Hurkyl's Recall", &[Target::Player(B)]);
    assert!(t.holds(B, "Sol Ring") && t.holds(B, "Ornithopter"));
}

/// Whoever controlled it, but not what you own.
#[test]
fn kothophed() {
    let mut t = duel(
        (&["Kothophed, Soul Hoarder", "Ornithopter"], &["Shock", "Shock"]),
        (&["Grizzly Bears"], &[]),
    );
    for (n, life) in [("Ornithopter", 20), ("Grizzly Bears", 19)] {
        let it = t.target(n);
        t.cast_and_resolve(A, "Shock", &[it]);
        assert_eq!(t.life(A), life);
    }
    assert_eq!(t.hand_size(A), 1);
}

#[test]
fn graven_lore() {
    let snow = [
        "Snow-Covered Island",
        "Snow-Covered Island",
        "Island",
        "Island",
        "Island",
    ];
    let mut t = setup_and(
        (&[], &["Graven Lore"]),
        (&[], &[]),
        &["Snow-Covered Island", "Shock", "Hill Giant", "Craw Wurm"],
    )
    .field(A, &snow)
    .on_top(A, &["Shock", "Hill Giant", "Craw Wurm"])
    .start();
    t.cast(A, "Graven Lore", &[]);
    t.resolve_all();
    assert!(aimable(&t, "Shock") && aimable(&t, "Hill Giant") && !aimable(&t, "Craw Wurm"));
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 3);
}

/// Only what targets it costs more, whoever casts it.
#[test]
fn kaerveks_torch() {
    for (aimed, paid) in [(true, 4), (false, 2)] {
        let mut t = duel(
            (&[], &["Kaervek's Torch", "Shock"]),
            (&["Hill Giant"], &["Counterspell"]),
        );
        let giant = t.target("Hill Giant");
        t.cast(A, "Kaervek's Torch", &[]);
        t.submit(Choice::Number(1));
        t.submit(Choice::Target(giant));
        t.whatever();
        t.cast(A, "Shock", &[giant]);
        let it = Target::Object(t.game.stack()[usize::from(!aimed)].id);
        t.give_priority(B);
        t.cast(B, "Counterspell", &[it]);
        assert_eq!(tapped_lands(&t, B), paid);
    }
}
fn has(t: &Table, name: &str, k: Keyword) -> bool {
    t.now(name).has(&k)
}

#[test]
fn lovisa_and_early_harvest() {
    let mut t = duel(
        (
            &[
                "Lovisa Coldeyes",
                "Berserkers of Blood Ridge",
                "Grizzly Bears",
                "Pendelhaven",
            ],
            &["Early Harvest", "Craw Wurm"],
        ),
        (&[], &[]),
    );
    assert!(has(&t, "Berserkers of Blood Ridge", Keyword::Haste) && !has(&t, "Grizzly Bears", Keyword::Haste));
    assert_eq!(t.pt("Lovisa Coldeyes"), (3, 3));
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    t.cast(A, "Early Harvest", &[Target::Player(A)]);
    assert_eq!(tapped_lands(&t, A), 9);
    t.resolve_all();
    assert_eq!(tapped_lands(&t, A), 0);
}

/// Only a 1/1, and it's still one as this resolves.
#[test]
fn pendelhaven() {
    let mut t = duel(
        (&["Pendelhaven", "Cultivator of Blades", "Grizzly Bears"], &[]),
        (&["Cultivator of Blades"], &[]),
    );
    let pump = t.activations("Pendelhaven").into_iter().next().unwrap();
    t.submit(pump);
    assert!(aimable(&t, "Cultivator of Blades") && !aimable(&t, "Grizzly Bears"));
    choose(&mut t, "Cultivator of Blades");
    t.resolve_all();
    let all = t.all_on_field("Cultivator of Blades");
    assert!(all.iter().any(|o| t.game.characteristics(*o).unwrap().power == Some(2)));
}

#[test]
fn banewhip_punisher() {
    let mut t = duel((&[], &["Banewhip Punisher"]), (&["Craw Wurm", "Hill Giant"], &[]));
    t.cast(A, "Banewhip Punisher", &[]);
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert_eq!(t.pt("Craw Wurm"), (5, 3));
    let end = t.activations("Banewhip Punisher")[0].clone();
    t.submit(end);
    assert!(aimable(&t, "Craw Wurm") && !aimable(&t, "Hill Giant"));
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Craw Wurm") && t.in_graveyard(A, "Banewhip Punisher"));
}

/// From the graveyard it can be used only as a sorcery.
#[test]
fn gollums_bite() {
    let mut t = duel((&["Grizzly Bears"], &["Gollum's Bite"]), (&["Ornithopter"], &[]));
    let it = t.target("Ornithopter");
    t.cast_and_resolve(A, "Gollum's Bite", &[it]);
    assert!(t.in_graveyard(B, "Ornithopter"));
    let bite = dead(&t, A, "Gollum's Bite").object().unwrap();
    let tempt = t.activations_of(bite)[0].clone();
    t.to(Step::BeginCombat);
    assert!(t.activations_of(bite).is_empty());
    t.to(Step::PostcombatMain);
    t.submit(tempt);
    t.whatever();
    finish(&mut t, true);
    assert!(t.in_exile("Gollum's Bite") && t.now("Grizzly Bears").supertypes.contains(&Supertype::Legendary));
}

#[test]
fn flash_thompson() {
    let name = "Flash Thompson, Spider-Fan";
    let mut t = duel((&["Grizzly Bears"], &[name]), (&["Hill Giant"], &[]));
    t.attack(&["Grizzly Bears"]);
    t.cast(A, name, &[]);
    t.resolve();
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(1));
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Grizzly Bears");
    t.resolve_all();
    assert!(t.object("Hill Giant").tapped && !t.object("Grizzly Bears").tapped);
}

/// It attacks at once, and it has to attack again when it's back.
#[test]
fn besmirch() {
    let mut t = duel((&[], &["Besmirch"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Besmirch", &[giant]);
    t.attack(&["Hill Giant"]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((t.life(B), mine(&t, B, "Hill Giant")), (17, 1));
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
}

#[test]
fn shield_of_kaldra() {
    let mut t = duel(
        (
            &["Shield of Kaldra", "Sword of Kaldra", "Grizzly Bears", "Sol Ring"],
            &[],
        ),
        (&[], &[]),
    );
    for (n, safe) in [
        ("Shield of Kaldra", true),
        ("Sword of Kaldra", true),
        ("Sol Ring", false),
        ("Grizzly Bears", false),
    ] {
        assert_eq!(has(&t, n, Keyword::Indestructible), safe);
    }
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Shield of Kaldra", &[bears]);
    t.resolve_all();
    assert!(has(&t, "Grizzly Bears", Keyword::Indestructible));
}

#[test]
fn beyond_the_quiet() {
    let mut t = duel(
        (&["Grizzly Bears", "Sol Ring"], &["Beyond the Quiet"]),
        (&["Hill Giant"], &[]),
    );
    t.cast_and_resolve(A, "Beyond the Quiet", &[]);
    assert!(t.in_exile("Grizzly Bears") && t.in_exile("Hill Giant") && t.lives("Sol Ring"));
}

/// Only with the initiative, and a second card with a completed dungeon.
#[test]
fn imoen() {
    let mut t = duel((&["Imoen, Mystic Trickster"], &["Aarakocra Sneak"]), (&[], &[]));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.hand_size(A), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Aarakocra Sneak", &[]);
    finish(&mut t, true);
    let hand = t.hand_size(A);
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.hand_size(A), hand + 1);
}

/// Only those who attack you or your walkers, and for the whole turn.
#[test]
fn jace_reality_sculptor_guards() {
    let name = "Jace, Reality Sculptor";
    let mut t = duel((&[name], &[]), (&["Craw Wurm", "Hill Giant"], &[]));
    let all = t.activations(name);
    t.submit(all[1].clone());
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Craw Wurm", "Hill Giant"]);
    t.resolve_all();
    assert_eq!((t.pt("Craw Wurm"), t.pt("Hill Giant")), ((1, 4), (-2, 3)));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.life(A), 19);
}

/// The top creature card, whatever lies above it, and only for this turn.
#[test]
fn shallow_grave_and_wake_the_dead() {
    let mut t = setup_and(
        (&[], &["Shallow Grave"]),
        (&[], &["Wake the Dead"]),
        &["Craw Wurm", "Hill Giant", "Shock", "Grizzly Bears"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into(), "Hill Giant".into(), "Shock".into()];
    t.seat(B).graveyard = vec!["Craw Wurm".into(), "Hill Giant".into(), "Grizzly Bears".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Shallow Grave", &[]);
    assert!(t.lives("Hill Giant") && has(&t, "Hill Giant", Keyword::Haste) && !t.castable("Wake the Dead"));
    t.attack(&["Hill Giant"]);
    let back = [dead(&t, B, "Craw Wurm"), dead(&t, B, "Grizzly Bears")];
    cast_x(&mut t, B, "Wake the Dead", 2, &back);
    t.resolve_all();
    assert_eq!((mine(&t, B, "Craw Wurm"), mine(&t, B, "Grizzly Bears")), (1, 1));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.in_exile("Hill Giant") && t.in_graveyard(B, "Craw Wurm") && t.in_graveyard(B, "Grizzly Bears"));
}

/// Each opponent may, and it gets only one counter in each combat.
#[test]
fn desecration_demon_and_reservoir_kraken() {
    let mut t = duel(
        (&["Desecration Demon", "Reservoir Kraken"], &[]),
        (&["Grizzly Bears", "Ornithopter"], &[]),
    );
    t.to(Step::BeginCombat);
    finish(&mut t, true);
    assert!(t.object("Desecration Demon").tapped && t.object("Reservoir Kraken").tapped);
    assert_eq!(
        (counters(&t, "Desecration Demon", "+1/+1"), mine(&t, A, "Fish")),
        (1, 1)
    );
    assert_eq!(
        t.all_on_field("Grizzly Bears").len() + t.all_on_field("Ornithopter").len(),
        1
    );
    // In the turn of the opponent the Kraken is still tapped.
    t.go_to_turn(2, Step::BeginCombat);
    finish(&mut t, false);
    assert_eq!(
        (counters(&t, "Desecration Demon", "+1/+1"), mine(&t, A, "Fish")),
        (1, 1)
    );
}

#[test]
fn urborg_and_hammerheim() {
    let mut t = duel(
        (&["Urborg", "Hammerheim", "Bog Wraith", "White Knight"], &[]),
        (&[], &[]),
    );
    let it = t.target("White Knight");
    t.submit(t.activations("Urborg")[0].clone());
    t.submit(Choice::Target(it));
    t.resolve();
    t.submit(Choice::Word("first strike".into()));
    assert!(!has(&t, "White Knight", Keyword::FirstStrike));
    assert_eq!(t.now("Bog Wraith").keywords.len(), 1);
    let it = t.target("Bog Wraith");
    t.submit(t.activations("Hammerheim")[0].clone());
    t.submit(Choice::Target(it));
    t.resolve_all();
    assert_eq!(t.now("Bog Wraith").keywords.len(), 0);
}

/// Any number of cards, until there are four types among them.
#[test]
fn nethergoyf() {
    let mut s = setup_and(
        (&[], &[]),
        (&[], &[]),
        &["Nethergoyf", "Grizzly Bears", "Hill Giant", "Shock", "Ornithopter"],
    );
    s.seat(A).graveyard = ["Nethergoyf", "Grizzly Bears", "Hill Giant", "Shock", "Forest"]
        .map(Into::into)
        .to_vec();
    assert!(!s.start().castable("Nethergoyf"));
    let mut s = setup_and(
        (&[], &[]),
        (&[], &[]),
        &["Nethergoyf", "Grizzly Bears", "Hill Giant", "Shock", "Ornithopter"],
    );
    s.seat(A).graveyard = [
        "Nethergoyf",
        "Grizzly Bears",
        "Hill Giant",
        "Shock",
        "Forest",
        "Ornithopter",
    ]
    .map(Into::into)
    .to_vec();
    let mut t = s.start();
    t.cast_by(A, "Nethergoyf", "escape");
    for n in ["Ornithopter", "Shock"] {
        assert!(!t.options().contains(&Choice::Done));
        t.submit(named(&t, n));
    }
    assert!(!t.options().contains(&Choice::Done));
    t.submit(named(&t, "Forest"));
    t.submit(Choice::Done);
    finish(&mut t, true);
    assert_eq!((t.pt("Nethergoyf"), t.in_graveyard(A, "Hill Giant")), ((1, 2), true));
}

/// Nobody draws, and the card has to be cast if that is possible.
#[test]
fn omen_machine() {
    let s = setup_and(
        (&["Omen Machine"], &["Divination"]),
        (&[], &[]),
        &["Hill Giant", "Shock"],
    )
    .on_top(B, &["Hill Giant", "Shock"]);
    let mut t = s.on_top(A, &["Forest"]).start();
    t.cast_and_resolve(A, "Divination", &[]);
    assert_eq!(t.hand_size(A), 0);
    t.go_to_turn(2, Step::Draw);
    t.resolve();
    assert!(!t.options().contains(&Choice::No));
    t.whatever();
    t.resolve_all();
    assert_eq!((mine(&t, B, "Hill Giant"), t.hand_size(B)), (1, 0));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.in_exile("Shock") || t.lives("Forest"));
}

/// A card without a legal target stays in the hand.
#[test]
fn wild_evocation() {
    let mut t = duel((&["Wild Evocation"], &[]), (&[], &["Doom Blade"]));
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    assert!(t.has_priority());
    t.to(Step::Draw);
    assert!(t.holds(B, "Doom Blade"));
    let mut t = duel((&["Wild Evocation"], &[]), (&[], &["Hill Giant"]));
    t.go_to_turn(2, Step::Upkeep);
    t.resolve();
    assert!(!t.options().contains(&Choice::No));
    t.whatever();
    t.resolve_all();
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

#[test]
fn disa_and_tarmogoyf_nest() {
    let mut s = setup_and(
        (&["Disa the Restless", "Grizzly Bears"], &["Tarmogoyf Nest"]),
        (&[], &[]),
        &["Shock", "Tarmogoyf"],
    );
    s.seat(B).graveyard = vec!["Shock".into(), "Forest".into()];
    let mut t = s.start();
    t.attack(&["Disa the Restless", "Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.all_on_field("Tarmogoyf").len(), t.pt("Tarmogoyf")), (1, (2, 3)));
    t.cast_and_resolve(A, "Tarmogoyf Nest", &[Target::Object(t.all_on_field("Forest")[0])]);
    t.go_to_turn(3, Step::PrecombatMain);
    let nested = t
        .all_on_field("Forest")
        .into_iter()
        .find(|o| !t.activations_of(*o).is_empty())
        .unwrap();
    t.submit(t.activations_of(nested).last().unwrap().clone());
    t.whatever();
    t.resolve_all();
    assert_eq!(t.all_on_field("Tarmogoyf").len(), 2);
}

/// The counters are about the spell, with its X.
#[test]
fn runadi() {
    let mut t = duel(
        (&["Runadi, Behemoth Caller"], &["Hydroid Krasis", "Craw Wurm"]),
        (&[], &[]),
    );
    t.cast(A, "Craw Wurm", &[]);
    t.resolve_all();
    assert_eq!(
        (counters(&t, "Craw Wurm", "+1/+1"), has(&t, "Craw Wurm", Keyword::Haste)),
        (2, false)
    );
    cast_x(&mut t, A, "Hydroid Krasis", 6, &[]);
    t.resolve_all();
    assert_eq!(
        (
            counters(&t, "Hydroid Krasis", "+1/+1"),
            has(&t, "Hydroid Krasis", Keyword::Haste)
        ),
        (10, true)
    );
}

/// Three players: one discards, one sacrifices, and the third gets the damage.
#[test]
fn zoyowa_and_sticktwister() {
    let s = setup_and(
        (&["Zoyowa Lava-Tongue", "Osseous Sticktwister"], &["Forest"]),
        (&["Sol Ring"], &[]),
        &["Shock", "Ornithopter"],
    );
    let mut s = s.players(3);
    s.seat(A).graveyard = vec!["Shock".into(), "Forest".into(), "Ornithopter".into()];
    s.seat(PlayerId(2)).battlefield = vec![];
    let mut t = s.start();
    t.go_to_turn(1, Step::End);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve();
    // The other player has nothing to give away.
    t.yes();
    choose(&mut t, "Sol Ring");
    t.resolve_all();
    assert_eq!((t.life(B), t.life(PlayerId(2)), t.life(A)), (20, 18, 22));
}

/// What came goes back to the hand, and the rest of the cards below.
#[test]
fn arthur() {
    let name = "Arthur, Marigold Knight";
    let s = setup_and(
        (&[name, "Grizzly Bears"], &[]),
        (&[], &[]),
        &["Shock", "Craw Wurm", "Hill Giant"],
    )
    .on_top(A, &["Shock", "Craw Wurm", "Hill Giant"]);
    let mut t = s.start();
    t.attack(&[name, "Grizzly Bears"]);
    steer(&mut t, &["Craw Wurm"]);
    t.to(Step::CombatDamage);
    assert_eq!(t.life(B), 20 - 4 - 2 - 6);
    t.to(Step::PostcombatMain);
    assert!(t.holds(A, "Craw Wurm") && !t.lives("Craw Wurm") && t.lives(name));
}

#[test]
fn mirko() {
    let name = "Mirko, Obsessive Theorist";
    let mut s = setup_and((&[name], &["Consider"]), (&[], &[]), &["Grizzly Bears", "Ornithopter"]);
    s.seat(A).graveyard = vec!["Grizzly Bears".into(), "Ornithopter".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Consider", &[]);
    finish(&mut t, true);
    assert_eq!(counters(&t, name, "+1/+1"), 1);
    t.until(|t| t.asked() == "choose_target");
    assert!(aimable(&t, "Ornithopter") && !aimable(&t, "Grizzly Bears"));
    choose(&mut t, "Ornithopter");
    finish(&mut t, true);
    assert_eq!(counters(&t, "Ornithopter", "finality"), 1);
}

/// Its power with the Equipment counts.
#[test]
fn thorin() {
    let name = "Thorin, Mountain-king";
    let mut t = duel(
        (&["Bonesplitter", "Vulshok Morningstar", "Ornithopter"], &[name]),
        (&["Craw Wurm"], &[]),
    );
    t.cast(A, name, &[]);
    t.resolve();
    choose(&mut t, "Bonesplitter");
    choose(&mut t, "Vulshok Morningstar");
    t.until(|t| t.options().iter().any(|c| *c == named(t, "Ornithopter")));
    choose(&mut t, "Ornithopter");
    t.until(|t| aimable(t, "Craw Wurm"));
    assert_eq!(t.pt("Ornithopter"), (4, 4));
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert!(t.in_graveyard(B, "Craw Wurm"));
}

#[test]
fn worldfire() {
    let mut s = setup_and(
        (&["Grizzly Bears"], &["Worldfire", "Shock"]),
        (&["Sol Ring"], &["Forest"]),
        &["Hill Giant"],
    );
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Worldfire", &[]);
    assert!(["Grizzly Bears", "Sol Ring", "Hill Giant", "Shock"]
        .iter()
        .all(|n| t.in_exile(n)));
    assert_eq!(
        (t.life(A), t.life(B), t.hand_size(B), t.game.battlefield().len()),
        (1, 1, 0, 0)
    );
}

/// Three that fly, tapped, for the time of an instant.
#[test]
fn tegwylls_scouring_and_final_word_phantom() {
    let mut t = duel(
        (&["Ornithopter", "Ornithopter", "Serra Angel"], &["Tegwyll's Scouring"]),
        (&["Final-Word Phantom"], &["Hill Giant"]),
    );
    t.to(Step::End);
    t.pass();
    assert!(t.castable("Hill Giant"));
    t.go_to_turn(2, Step::Upkeep);
    t.cast_by(A, "Tegwyll's Scouring", "flash");
    for _ in 0..3 {
        let it = t.options()[0].clone();
        t.submit(it);
    }
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Serra Angel") && mine(&t, A, "Faerie Rogue") == 3);
}

#[test]
fn valgavoths_onslaught() {
    let mut t = duel((&[], &["Valgavoth's Onslaught"]), (&[], &[]));
    cast_x(&mut t, A, "Valgavoth's Onslaught", 3, &[]);
    finish(&mut t, true);
    let here = t
        .game
        .battlefield()
        .iter()
        .copied()
        .filter(|o| t.game.object(*o).unwrap().face_down.is_some());
    let sizes: Vec<_> = here
        .map(|o| t.game.characteristics(o).unwrap().power.unwrap())
        .collect();
    assert_eq!((sizes, t.game.player(A).graveyard.len()), (vec![5, 5, 5], 4));
}

#[test]
fn ashes_of_the_abhorrent() {
    let mut s = setup_and(
        (&["Ashes of the Abhorrent"], &["Shock"]),
        (&["Ornithopter"], &[]),
        &["Think Twice", "Loam Dryad", "Firebolt", "Scavenging Ghoul"],
    );
    s.seat(A).graveyard = vec![
        "Think Twice".into(),
        "Loam Dryad".into(),
        "Firebolt".into(),
        "Scavenging Ghoul".into(),
    ];
    let mut t = s.start();
    assert!(!t.castable("Think Twice") && !t.castable("Firebolt"));
    t.cast_and_resolve(A, "Shock", &[t.target("Ornithopter")]);
    assert_eq!(t.life(A), 21);
}

/// A card that surveil put into the graveyard comes back, if it is cheap enough.
#[test]
fn enlightened_confidant() {
    for (top, back) in [("Ornithopter", true), ("Hill Giant", false)] {
        let mut t = setup_and(
            (&["Enlightened Confidant"], &[]),
            (&[], &[]),
            &["Ornithopter", "Hill Giant"],
        )
        .on_top(A, &[top])
        .start();
        t.attack(&["Enlightened Confidant"]);
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!((t.life(A), t.holds(A, top), t.in_graveyard(A, top)), (22, back, !back));
    }
}

#[test]
fn dyadrine() {
    let name = "Dyadrine, Synthesis Amalgam";
    let mut t = duel((&["Grizzly Bears"], &[name]), (&[], &[]));
    cast_x(&mut t, A, name, 3, &[]);
    t.resolve_all();
    assert_eq!((t.pt(name), counters(&t, name, "+1/+1")), ((5, 6), 5));
    t.go_to_turn(3, Step::PrecombatMain);
    // There is only one creature with counters.
    t.attack(&[name]);
    finish(&mut t, true);
    assert_eq!((counters(&t, name, "+1/+1"), t.lives("Robot")), (5, false));
    let mut t = duel((&["Dragonscale Boon", "Servant of the Scale"], &[name]), (&[], &[]));
    cast_x(&mut t, A, name, 0, &[]);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.attack(&[name]);
    finish(&mut t, true);
    assert_eq!(
        (counters(&t, name, "+1/+1"), t.hand_size(A), mine(&t, A, "Robot")),
        (1, hand + 1, 1)
    );
}

/// Only abilities that target a creature or a player.
#[test]
fn ertha_jo() {
    let name = "Ertha Jo, Frontier Mentor";
    let mut t = duel(
        (&["Prodigal Sorcerer", "Icy Manipulator", "Sol Ring"], &[name]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, name, &[]);
    t.resolve_all();
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    finish(&mut t, false);
    assert_eq!(t.life(B), 18);
    let ring = t.target("Sol Ring");
    t.activate(A, "Icy Manipulator", &[ring]);
    assert_eq!(t.game.stack().len(), 1);
}

/// It works from the command zone, and the token goes at the next end step.
#[test]
fn inalla() {
    let name = "Inalla, Archmage Ritualist";
    let s = setup_and(
        (&[], &["Prodigal Sorcerer"]),
        (&[], &[]),
        &["Inalla, Archmage Ritualist"],
    )
    .commanders(A, &[name]);
    let mut t = s.start();
    t.cast(A, "Prodigal Sorcerer", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Prodigal Sorcerer"), 2);
    let quick = t
        .all_on_field("Prodigal Sorcerer")
        .into_iter()
        .filter(|o| t.game.characteristics(*o).unwrap().has(&Keyword::Haste));
    assert_eq!(quick.count(), 1);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(mine(&t, A, "Prodigal Sorcerer"), 1);
}

/// The base power counts, also of a creature with counters.
#[test]
fn angelic_aberration() {
    let mut t = duel(
        (
            &["Ornithopter", "Llanowar Elves", "Grizzly Bears"],
            &["Angelic Aberration"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Angelic Aberration", &[]);
    t.until(|t| t.options().contains(&Choice::Done) && !t.has_priority());
    assert!(!aimable(&t, "Grizzly Bears"));
    choose(&mut t, "Ornithopter");
    choose(&mut t, "Llanowar Elves");
    t.whatever();
    t.resolve_all();
    let angels = t.all_on_field("Eldrazi Angel");
    let strong = |o: &ObjectId| t.game.characteristics(*o).unwrap().power == Some(4);
    assert!(angels.len() == 2 && angels.iter().all(strong));
}

/// The counter changes what is odd.
#[test]
fn zimones_hypothesis() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Zimone's Hypothesis"]),
        (&["Craw Wurm", "Ornithopter"], &[]),
    );
    t.cast(A, "Zimone's Hypothesis", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    t.until(|t| t.options().contains(&Choice::Word("even".into())));
    t.submit(Choice::Word("even".into()));
    t.resolve_all();
    assert_eq!(
        t.game
            .battlefield()
            .iter()
            .filter(|o| t.game.characteristics(**o).unwrap().is_creature())
            .count(),
        0
    );
}

/// Tokens count as well, and the birds come with the next upkeep.
#[test]
fn the_eagles_are_coming() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Hill Giant", "Ornithopter"],
            &["The Eagles Are Coming!"],
        ),
        (&[], &[]),
    );
    t.to(Step::End);
    let way = t.ways("The Eagles Are Coming!");
    assert_eq!(way.len(), 1);
    t.submit(Choice::Cast(t.in_hand(A, "The Eagles Are Coming!")));
    t.yes();
    choose(&mut t, "Grizzly Bears");
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Hill Giant") && !t.lives("Bird Soldier"));
    t.go_to_turn(2, Step::Draw);
    assert_eq!(mine(&t, A, "Bird Soldier"), 2);
}

#[test]
fn angels_trumpet() {
    let mut t = duel(
        (&["Angel's Trumpet", "Grizzly Bears", "Hill Giant", "Ornithopter"], &[]),
        (&["Craw Wurm"], &[]),
    );
    t.attack(&["Hill Giant"]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), t.life(B)), (18, 17));
    assert!(t.object("Grizzly Bears").tapped && !t.object("Hill Giant").tapped && !t.object("Craw Wurm").tapped);
}

/// What was sacrificed says how much is drawn, and what can come.
#[test]
fn venom() {
    let mut s = setup_and(
        (
            &["Eddie Brock", "Hill Giant"],
            &["Craw Wurm", "Serra Angel", "Bog Wraith"],
        ),
        (&[], &[]),
        &["Ornithopter"],
    );
    s.seat(A).graveyard = vec!["Ornithopter".into()];
    let mut t = s.start();
    t.activate(A, "Eddie Brock", &[]);
    t.resolve_all();
    let hand = t.hand_size(A);
    t.attack(&["Venom, Lethal Protector"]);
    t.resolve();
    t.yes();
    choose(&mut t, "Hill Giant");
    t.until(|t| aimable(t, "Bog Wraith"));
    assert_eq!(t.hand_size(A), hand + 4);
    let all = t.options();
    assert!(
        !all.contains(&Choice::Object(t.in_hand(A, "Craw Wurm")))
            && !all.contains(&Choice::Object(t.in_hand(A, "Serra Angel")))
    );
    choose(&mut t, "Bog Wraith");
    t.resolve_all();
    assert!(t.lives("Bog Wraith") && t.in_graveyard(A, "Hill Giant"));
}

#[test]
fn tangle_wire() {
    let mut t = duel((&[], &["Tangle Wire"]), (&["Craw Wurm", "Omniscience"], &[]));
    t.cast_and_resolve(A, "Tangle Wire", &[]);
    t.go_to_turn(2, Step::Upkeep);
    finish(&mut t, true);
    t.to(Step::Draw);
    let tapped = t
        .game
        .battlefield()
        .iter()
        .filter(|o| t.game.object(**o).unwrap().tapped && t.game.controller(**o) == Some(B));
    assert_eq!((tapped.count(), t.object("Omniscience").tapped), (4, false));
}

/// Two cards with all card types in common, and not just one of them.
#[test]
fn demonic_covenant() {
    for (top, stays) in [
        (["Hill Giant", "Craw Wurm"], false),
        (["Hill Giant", "Ornithopter"], true),
        (["Shock", "Forest"], true),
    ] {
        let mut t = setup_and(
            (&["Demonic Covenant"], &[]),
            (&[], &[]),
            &["Hill Giant", "Craw Wurm", "Ornithopter", "Shock"],
        )
        .on_top(A, &top)
        .start();
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!((t.lives("Demonic Covenant"), mine(&t, A, "Demon")), (stays, 1));
    }
}

/// A creature from there has haste and goes at the end step, an instant doesn't.
#[test]
fn strago_and_relm() {
    let s = setup_and((&["Strago and Relm"], &[]), (&[], &[]), &["Hill Giant", "Shock"])
        .on_top(B, &["Forest", "Hill Giant", "Shock"]);
    let mut t = s.start();
    t.activate(A, "Strago and Relm", &[Target::Player(B)]);
    t.resolve();
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(t.in_exile("Forest") && mine(&t, A, "Hill Giant") == 1);
    t.attack(&["Hill Giant"]);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_graveyard(B, "Hill Giant") && t.life(B) == 17);
}

#[test]
fn sandman_returns() {
    let name = "Sandman, Shifting Scoundrel";
    let mut s = setup_and((&[], &[]), (&[], &[]), &["Pendelhaven", "Sandman, Shifting Scoundrel"]);
    s.seat(A).graveyard = vec![name.into(), "Pendelhaven".into()];
    let mut t = s.start();
    let him = dead(&t, A, name).object().unwrap();
    let it = dead(&t, A, "Pendelhaven");
    t.submit(t.activations_of(him)[0].clone());
    t.submit(Choice::Target(it));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert!(t.object(name).tapped && t.object("Pendelhaven").tapped);
    // Eight of each basic land, and the one that came back.
    assert_eq!(t.now(name).power, Some(41));
}

/// They come back as an artifact that is no creature, and only once.
#[test]
fn tom_bert_and_william() {
    let name = "Tom, Bert, and William";
    let mut t = duel(
        (&[name, "Craw Wurm"], &["Doom Blade", "Forest"]),
        (&[], &["Shatter", "Murder"]),
    );
    t.submit(t.activations(name)[0].clone());
    t.whatever();
    t.resolve_all();
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(t.hand_size(A), 2 + 6 - 1);
    t.cast(B, "Murder", &[t.target(name)]);
    t.resolve_all();
    let now = t.now(name);
    assert!(now.types.contains(&CardType::Artifact) && !now.is_creature());
    t.cast(B, "Shatter", &[t.target(name)]);
    t.resolve_all();
    assert!(t.in_graveyard(A, name));
}

/// Five different mana values, with the card of this time.
#[test]
fn azors_gateway() {
    let names = ["Forest", "Shock", "Grizzly Bears", "Bog Wraith", "Craw Wurm"];
    let mut t = duel((&["Azor's Gateway", "Reliquary Tower"], &names), (&[], &[]));
    for (i, n) in names.iter().enumerate() {
        t.go_to_turn(2 * i as u32 + 1, Step::PrecombatMain);
        t.activate(A, "Azor's Gateway", &[]);
        t.resolve();
        choose(&mut t, n);
        t.resolve_all();
        assert_eq!(t.lives("Sanctum of the Sun"), i == 4);
    }
    assert!(t.life(A) == 25 && !t.object("Sanctum of the Sun").tapped);
}

#[test]
fn campsite_cuisine() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Hill Giant", "Ornithopter"],
            &["Campsite Cuisine", "Campsite Cuisine"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Campsite Cuisine", &[]);
    t.cast_and_resolve(A, "Campsite Cuisine", &[]);
    assert_eq!(mine(&t, A, "Food"), 2);
    t.attack(&["Grizzly Bears", "Hill Giant", "Ornithopter"]);
    t.resolve();
    let food = t.options()[0].clone();
    t.submit(food);
    let food = t.options()[0].clone();
    t.submit(food);
    t.until(|t| aimable(t, "Ornithopter"));
    choose(&mut t, "Ornithopter");
    choose(&mut t, "Grizzly Bears");
    finish(&mut t, false);
    assert_eq!(
        (t.pt("Ornithopter"), t.pt("Grizzly Bears"), t.pt("Hill Giant")),
        ((3, 5), (5, 5), (3, 3))
    );
}

/// Two creatures with the same power can't both be chosen.
#[test]
fn sigardas_vanguard() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Serra Angel", "Ornithopter"],
            &["Sigarda's Vanguard"],
        ),
        (&["Bear Cub"], &[]),
    );
    t.cast(A, "Sigarda's Vanguard", &[]);
    t.until(|t| aimable(t, "Grizzly Bears"));
    choose(&mut t, "Grizzly Bears");
    assert!(!aimable(&t, "Bear Cub"));
    choose(&mut t, "Serra Angel");
    finish(&mut t, false);
    assert!(has(&t, "Grizzly Bears", Keyword::DoubleStrike) && !has(&t, "Ornithopter", Keyword::DoubleStrike));
}

/// The types of what was put away, which is then below all others.
#[test]
fn reality_scramble() {
    let s = setup_and(
        (&["Ornithopter"], &["Reality Scramble"]),
        (&[], &[]),
        &["Shock", "Sol Ring", "Craw Wurm"],
    )
    .on_top(A, &["Forest", "Shock", "Sol Ring", "Craw Wurm"]);
    let mut t = s.start();
    t.cast_and_resolve(A, "Reality Scramble", &[t.target("Ornithopter")]);
    assert!(t.lives("Sol Ring") && !t.lives("Ornithopter") && library_top(&t, A) == "Craw Wurm");
}

#[test]
fn gigantoplasm() {
    let mut t = duel((&["Hill Giant"], &["Gigantoplasm"]), (&[], &[]));
    t.cast(A, "Gigantoplasm", &[]);
    finish(&mut t, true);
    let it = t
        .all_on_field("Hill Giant")
        .into_iter()
        .find(|o| !t.activations_of(*o).is_empty())
        .unwrap();
    t.submit(t.activations_of(it)[0].clone());
    t.submit(Choice::Number(4));
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.characteristics(it).unwrap().power, Some(4));
}

/// He is a creature in your turns only, and nothing hurts him then.
#[test]
fn gideon_blackblade() {
    let name = "Gideon Blackblade";
    let mut t = duel((&[name, "Ornithopter"], &[]), (&["Craw Wurm"], &["Shock"]));
    assert_eq!(t.pt(name), (4, 4));
    let bird = t.target("Ornithopter");
    t.submit(t.activations(name)[0].clone());
    t.submit(Choice::Target(bird));
    t.resolve();
    t.submit(Choice::Word("lifelink".into()));
    assert!(has(&t, "Ornithopter", Keyword::Lifelink) && counters(&t, name, "loyalty") == 5);
    t.cast(B, "Shock", &[t.target(name)]);
    t.resolve_all();
    assert_eq!(counters(&t, name, "loyalty"), 5);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.now(name).is_creature());
}

/// Free as the first spell of the game.
#[test]
fn once_upon_a_time() {
    let mut t = duel(
        (&[], &["Once Upon a Time", "Shock"]),
        (&[], &["Once Upon a Time", "Shock"]),
    );
    assert!(t.ways("Once Upon a Time").iter().any(|w| w.1 == "free"));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    assert!(t.ways("Once Upon a Time").iter().any(|w| w.1 == "free"));
    t.cast(A, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    assert!(!t.ways("Once Upon a Time").iter().any(|w| w.1 == "free"));
}

/// Three artifacts, legends or Sagas once, and then the story stays.
#[test]
fn storied() {
    let fili = "Fíli the Pathfinder";
    let mut t = duel(
        (
            &[fili, "Sol Ring"],
            &["Ornithopter", "Shatter", "Balin, Loremaster", "Shock"],
        ),
        (&["Grizzly Bears"], &[]),
    );
    assert_eq!(t.pt(fili), (2, 2));
    t.cast_and_resolve(A, "Ornithopter", &[]);
    assert_eq!((t.pt(fili), t.pt("Ornithopter")), ((3, 3), (1, 3)));
    t.cast_and_resolve(A, "Shatter", &[t.target("Sol Ring")]);
    assert_eq!((t.pt(fili), t.pt("Grizzly Bears")), ((3, 3), (2, 2)));
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A) as i32 - 1;
    t.cast(A, "Balin, Loremaster", &[]);
    finish(&mut t, true);
    assert!(mine(&t, A, "Dwarf") == 1 && hand > 0);
    // For himself and for the token, each time with the whole hand.
    assert_eq!((t.life(B), t.hand_size(A) as i32), (20 - 2 * hand, hand));
}

/// Only one kicked spell in each turn.
#[test]
fn vine_gecko() {
    let mut t = duel(
        (
            &["Vine Gecko"],
            &["Burst Lightning", "Burst Lightning", "Burst Lightning"],
        ),
        (&[], &[]),
    );
    let mut before = 0;
    for (kicked, paid) in [(false, 1), (true, 4), (true, 5)] {
        t.cast(A, "Burst Lightning", &[]);
        while !t.has_priority() {
            let one = match t.asked().as_str() {
                "choose_target" => Choice::Target(Target::Player(B)),
                "pay_mana" => Choice::AutoPay,
                _ if kicked => t.options().iter().find(|c| **c != Choice::No).unwrap().clone(),
                _ => Choice::No,
            };
            t.submit(one);
        }
        assert_eq!(tapped_lands(&t, A) - before, paid);
        before = tapped_lands(&t, A);
        t.resolve_all();
    }
}
