//! Cards whose definitions were written by hand, in `tools/cardgen/hand_cards.py`.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// The option that is about something with this name.
fn named(t: &Table, name: &str) -> Choice {
    let of = |c: &&Choice| match c {
        Choice::Object(o) | Choice::Target(Target::Object(o)) => t.game.name(*o) == name,
        _ => false,
    };
    let found = t.options().iter().find(of);
    found.unwrap_or_else(|| panic!("{name}: {:?}", t.kind())).clone()
}

/// The first answer to this one question.
fn first(t: &mut Table) {
    let one = t.options()[0].clone();
    t.submit(one);
}

fn choose(t: &mut Table, name: &str) {
    let one = named(t, name);
    t.submit(one);
}

/// Resolves everything, with yes or no whenever that is the question, and the
/// first answer to any other.
fn finish(t: &mut Table, yes: bool) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        match yes {
            false if t.options().contains(&Choice::No) => t.no(),
            false if t.options().contains(&Choice::Done) && !t.has_priority() => t.submit(Choice::Done),
            _ => t.whatever(),
        }
    }
}

fn mine(t: &Table, p: PlayerId, name: &str) -> usize {
    let all = t.all_on_field(name).into_iter();
    all.filter(|id| t.game.controller(*id) == Some(p)).count()
}

fn dead(t: &Table, p: PlayerId, name: &str) -> Target {
    let all = &t.game.player(p).graveyard;
    Target::Object(*all.iter().find(|id| t.game.name(**id) == name).unwrap())
}

/// The abilities of the first chapters stay until it is gone; the third finds
/// a card with this very mana cost, not {W}.
#[test]
fn urzas_saga() {
    let mut t = setup_and(
        (&[], &["Urza's Saga"]),
        (&[], &[]),
        &["Sol Ring", "Mox Diamond", "Portable Hole"],
    );
    t.seat(A).library = [
        "Forest",
        "Forest",
        "Forest",
        "Sol Ring",
        "Mox Diamond",
        "Portable Hole",
        "Forest",
        "Forest",
        "Forest",
    ]
    .map(String::from)
    .to_vec();
    let mut t = t.start();
    let saga = t.in_hand(A, "Urza's Saga");
    t.submit(Choice::PlayLand(saga));
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    let make = t.activations("Urza's Saga").last().unwrap().clone();
    t.submit(make);
    finish(&mut t, true);
    // A Construct that counts itself.
    assert_eq!(t.pt("Construct"), (1, 1));
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve();
    let names: Vec<String> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Object(o) => Some(t.game.name(*o)),
            _ => None,
        })
        .collect();
    assert!(
        names.iter().any(|n| n == "Sol Ring")
            && names.iter().any(|n| n == "Mox Diamond")
            && names.iter().all(|n| n != "Portable Hole")
    );
    choose(&mut t, "Sol Ring");
    finish(&mut t, true);
    assert_eq!((t.lives("Urza's Saga"), t.pt("Construct")), (false, (2, 2)));
}

/// Only cards that were drawn this turn, and 4 life for each that stays.
#[test]
fn sylvan_library() {
    let mut t = setup_and(
        (&["Sylvan Library"], &["Craw Wurm", "Craw Wurm"]),
        (&[], &[]),
        &["Shock"],
    )
    .on_top(A, &["Shock", "Shock", "Shock", "Shock"])
    .start();
    let mut t = {
        t.go_to_turn(2, Step::End);
        t
    };
    t.until(|t| t.asked() == "may" && t.game.turn() == 3);
    t.yes();
    let options = |t: &Table| {
        let all = t.options().iter();
        all.filter_map(|c| match c {
            Choice::Object(o) => Some(t.game.name(*o).to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(options(&t), ["Shock", "Shock", "Shock"]);
    first(&mut t);
    first(&mut t);
    // The order, then one is paid for and the other goes back.
    let mut paid = false;
    while !t.has_priority() {
        if t.options().contains(&Choice::Yes) {
            t.submit(if paid { Choice::No } else { Choice::Yes });
            paid = true;
        } else {
            first(&mut t);
        }
    }
    assert_eq!((t.life(A), t.hand_size(A)), (16, 4));
    let top = *t.game.player(A).library.last().unwrap();
    assert_eq!(t.game.name(top), "Shock");
}

/// "If both targets are still legal", and the card belongs to the player who
/// controls the artifact.
#[test]
fn goblin_welder() {
    for gone in [false, true] {
        let mut t = setup_and(
            (&["Goblin Welder"], &[]),
            (&["Sol Ring"], &["Shatter"]),
            &["Wurmcoil Engine"],
        );
        t.seat(B).graveyard = vec!["Wurmcoil Engine".into()];
        t.seat(A).graveyard = vec!["Wurmcoil Engine".into()];
        let mut t = t.start();
        let ring = t.target("Sol Ring");
        let act = t.activations("Goblin Welder")[0].clone();
        t.submit(act);
        t.submit(Choice::Target(ring));
        let theirs = dead(&t, B, "Wurmcoil Engine");
        let at: Vec<&Choice> = t.options().iter().filter(|c| matches!(c, Choice::Target(_))).collect();
        assert_eq!(at, [&Choice::Target(theirs)]);
        t.submit(Choice::Target(theirs));
        if gone {
            t.cast(B, "Shatter", &[ring]);
        }
        t.resolve_all();
        assert_eq!(mine(&t, B, "Wurmcoil Engine"), usize::from(!gone));
        assert!(!t.lives("Sol Ring"));
    }
}

/// From sacrifices and discards of opponents, and only permanent cards.
#[test]
fn tergrid() {
    let hand = ["Diabolic Edict", "Mind Rot"];
    let mut t = duel(
        (&["Tergrid, God of Fright"], &hand),
        (&["Craw Wurm"], &["Hill Giant", "Shock"]),
    );
    t.cast_and_resolve(A, "Diabolic Edict", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    t.cast(A, "Mind Rot", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert!(t.in_graveyard(B, "Shock"));
}

/// It goes on until a card is taken or two cards have the same name.
#[test]
fn tainted_pact() {
    for (take, exiled) in [(Some(2), 1), (None, 4)] {
        let mut t = setup_and(
            (&[], &["Tainted Pact"]),
            (&[], &[]),
            &["Craw Wurm", "Shock", "Hill Giant"],
        )
        .on_top(A, &["Craw Wurm", "Shock", "Hill Giant", "Shock", "Forest"])
        .start();
        t.cast(A, "Tainted Pact", &[]);
        t.resolve();
        let mut seen = 0;
        while !t.has_priority() {
            seen += 1;
            t.submit(if take == Some(seen) { Choice::Yes } else { Choice::No });
        }
        assert_eq!(t.game.exile().len(), exiled);
        assert_eq!(t.hand_size(A), usize::from(take.is_some()));
    }
}

/// One card of each permanent type from the graveyard in each of your turns.
#[test]
fn muldrotha() {
    let dead = [
        "Memnite",
        "Craw Wurm",
        "Grizzly Bears",
        "Sol Ring",
        "Forest",
        "Island",
        "Shock",
    ];
    let mut t = setup_and((&["Muldrotha, the Gravetide"], &[]), (&[], &[]), &dead);
    t.seat(A).graveyard = dead.iter().map(|n| n.to_string()).collect();
    let mut t = t.start();
    let playable = |t: &Table| {
        let mut all: Vec<String> = t
            .options()
            .iter()
            .filter_map(|c| match c {
                Choice::PlayLand(o) | Choice::Cast(o) => Some(t.game.name(*o).to_string()),
                Choice::CastAs { object, .. } => Some(t.game.name(*object).to_string()),
                _ => None,
            })
            .collect();
        all.sort();
        all.dedup();
        all
    };
    assert_eq!(
        playable(&t),
        ["Craw Wurm", "Forest", "Grizzly Bears", "Island", "Memnite", "Sol Ring"]
    );
    let cast = |t: &mut Table, name: &str| {
        let by = |c: &&Choice| match c {
            Choice::PlayLand(o) | Choice::Cast(o) => t.game.name(*o) == name,
            Choice::CastAs { object, .. } => t.game.name(*object) == name,
            _ => false,
        };
        let one = t.options().iter().find(by).unwrap().clone();
        t.submit(one);
        finish(t, true);
    };
    cast(&mut t, "Forest");
    cast(&mut t, "Grizzly Bears");
    // An artifact creature can still come as the artifact.
    assert_eq!(playable(&t), ["Memnite", "Sol Ring"]);
    cast(&mut t, "Sol Ring");
    assert!(playable(&t).is_empty());
}

/// What comes because of it doesn't trigger it again.
#[test]
fn kodama() {
    let mut t = duel(
        (
            &["Kodama of the East Tree"],
            &["Craw Wurm", "Hill Giant", "Grizzly Bears"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Craw Wurm", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(t.lives("Hill Giant") && t.holds(A, "Grizzly Bears"));
}

/// The creature comes back at the same time as the land.
#[test]
fn sword_of_hearth_and_home() {
    let mut t = setup(
        (&["Sword of Hearth and Home", "Grizzly Bears", "Wall of Omens"], &[]),
        (&[], &[]),
    )
    .on_top(A, &["Pebble", "Forest"])
    .start();
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Sword of Hearth and Home", &[bears]);
    t.resolve_all();
    let (lands, cards) = (mine(&t, A, "Forest"), t.hand_size(A));
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Wall of Omens");
    t.resolve();
    choose(&mut t, "Forest");
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Forest"), t.hand_size(A)), (lands + 1, cards + 1));
}

/// A copy of each token, and only once each turn.
#[test]
fn kambal_copies_each() {
    let mut t = duel(
        (&["Kambal, Profiteering Mayor"], &[]),
        (&[], &["Raise the Alarm", "Raise the Alarm"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    for _ in 0..2 {
        t.cast(B, "Raise the Alarm", &[]);
        finish(&mut t, true);
    }
    assert_eq!((mine(&t, B, "Soldier"), mine(&t, A, "Soldier")), (4, 2));
    assert_eq!((t.life(A), t.life(B)), (21, 19));
}

/// The power on the die limits all cards together.
#[test]
fn ancient_brass_dragon() {
    let mut t = setup_and((&["Ancient Brass Dragon"], &[]), (&[], &[]), &["Craw Wurm", "Memnite"]);
    t.seat(A).graveyard = vec!["Craw Wurm".into(), "Memnite".into()];
    t.seat(B).graveyard = vec!["Craw Wurm".into(), "Memnite".into()];
    let mut t = t.start();
    t.attack(&["Ancient Brass Dragon"]);
    t.until(|t| t.asked() == "choose_target");
    let mut total = 0;
    while t.asked() == "choose_target" {
        let at = t.options().iter().find(|c| matches!(c, Choice::Target(_)));
        let next = at.cloned().unwrap_or(Choice::Done);
        if let Choice::Target(Target::Object(o)) = &next {
            total += if t.game.name(*o) == "Craw Wurm" { 6 } else { 0 };
        }
        t.submit(next);
    }
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm") * 6, total);
    assert_eq!(mine(&t, B, "Memnite"), 0);
}

/// "As an additional cost", and a copy for each creature.
#[test]
fn plumb_the_forbidden() {
    let mut t = duel(
        (&["Memnite", "Memnite", "Memnite"], &["Plumb the Forbidden"]),
        (&[], &[]),
    );
    t.cast(A, "Plumb the Forbidden", &[]);
    let mut asked = 0;
    while !t.has_priority() {
        match t.asked().as_str() {
            "pay_extra" if t.options().contains(&Choice::Number(2)) => t.submit(Choice::Number(2)),
            "pay_extra" => {
                asked += 1;
                t.submit(if asked <= 2 { Choice::Yes } else { Choice::No });
            }
            _ => first(&mut t),
        }
    }
    finish(&mut t, true);
    assert_eq!((t.life(A), t.hand_size(A), t.all_on_field("Memnite").len()), (17, 3, 1));
}

/// They choose: a card for you, or the cards and their life.
#[test]
fn palantir_of_orthanc() {
    for draws in [true, false] {
        let mut t = setup_and((&["Palantír of Orthanc"], &[]), (&[], &[]), &["Craw Wurm"])
            .on_top(A, &["Craw Wurm", "Craw Wurm", "Craw Wurm"])
            .start();
        t.until(|t| t.asked() == "choose_target");
        t.submit(Choice::Target(Target::Player(B)));
        while t.asked() != "may" {
            match t.has_priority() {
                true => t.pass(),
                false => first(&mut t),
            }
        }
        assert_eq!(t.asked_player(), B);
        t.submit(if draws { Choice::Yes } else { Choice::No });
        finish(&mut t, true);
        assert_eq!((t.hand_size(A), t.life(B)), if draws { (1, 20) } else { (0, 14) });
    }
}

/// Only an opponent of the chosen player's choice draws, and only for {1}{B}.
#[test]
fn baleful_mastery() {
    for way in ["", "other cost"] {
        let mut t = duel((&[], &["Baleful Mastery"]), (&["Craw Wurm"], &[]));
        let wurm = t.target("Craw Wurm");
        t.cast_by_at(A, "Baleful Mastery", way, &[wurm]);
        finish(&mut t, true);
        assert!(t.in_exile("Craw Wurm"));
        assert_eq!(t.hand_size(B), usize::from(!way.is_empty()));
    }
}

/// Mana value, power or toughness.
#[test]
fn talion() {
    let hand = ["Craw Wurm", "Hill Giant", "Grizzly Bears", "Shock"];
    let mut t = duel((&[], &["Talion, the Kindly Lord"]), (&[], &hand));
    t.cast(A, "Talion, the Kindly Lord", &[]);
    t.resolve();
    t.submit(Choice::Number(4));
    t.go_to_turn(2, Step::PrecombatMain);
    let cards = t.hand_size(A);
    for (n, triggers) in [("Craw Wurm", 1), ("Hill Giant", 2), ("Grizzly Bears", 2)] {
        t.cast(B, n, &[]);
        t.resolve_all();
        assert_eq!(
            (t.life(B), t.hand_size(A)),
            (20 - 2 * triggers, cards + triggers as usize),
            "{n}"
        );
    }
}

/// The artifact comes back after the end of your next turn.
#[test]
fn treasure_nabber() {
    let mut t = duel((&["Treasure Nabber"], &[]), (&["Sol Ring"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == "Sol Ring");
    let tap = t.options().iter().find(tap).unwrap().clone();
    t.submit(tap);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Sol Ring"), 1);
    t.go_to_turn(3, Step::End);
    assert_eq!(mine(&t, A, "Sol Ring"), 1);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(mine(&t, B, "Sol Ring"), 1);
}

/// The top half, and what is in exile then.
#[test]
fn ulamog_the_defiler() {
    let mut t = setup_and((&[], &["Ulamog, the Defiler"]), (&[], &[]), &["Craw Wurm"])
        .library_size(B, 21)
        .on_top(B, &["Craw Wurm"])
        .start();
    let cards = t.game.player(B).library.len();
    let card = t.in_hand(A, "Ulamog, the Defiler");
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        t.whatever();
    }
    finish(&mut t, true);
    assert_eq!(t.game.exile().len(), cards.div_ceil(2));
    assert_eq!(
        (
            counters(&t, "Ulamog, the Defiler", "+1/+1"),
            t.pt("Ulamog, the Defiler")
        ),
        (6, (13, 13))
    );
    // Annihilator 6, and no more than there is.
    let lands = t.game.battlefield().len();
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Ulamog, the Defiler"]);
    finish(&mut t, true);
    assert_eq!(lands - t.game.battlefield().len(), 6);
}

/// "At the beginning of that player's next end step", not in the turn before.
#[test]
fn the_eternal_wanderer() {
    let mut t = duel((&["The Eternal Wanderer"], &[]), (&["Hill Giant"], &[]));
    let up = t.activations("The Eternal Wanderer")[0].clone();
    t.submit(up);
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.in_exile("Hill Giant"));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// Damage for each card, and only half of the time.
#[test]
fn valakut_exploration() {
    let mut t = setup_and((&["Valakut Exploration"], &["Forest"]), (&[], &[]), &["Craw Wurm"])
        .on_top(A, &["Craw Wurm", "Craw Wurm"])
        .start();
    let land = t.in_hand(A, "Forest");
    t.submit(Choice::PlayLand(land));
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm") && t.castable("Craw Wurm"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_graveyard(A, "Craw Wurm"));
    assert_eq!(t.life(B), 19);
}

/// The card is returned to the battlefield only if you have the counters for it.
#[test]
fn meren() {
    for (n, back) in [("Memnite", true), ("Craw Wurm", false)] {
        let mut t = setup_and((&["Meren of Clan Nel Toth"], &[]), (&[], &[]), &[n]);
        t.seat(A).graveyard = vec![n.into()];
        let mut t = t.start();
        t.until(|t| t.asked() == "choose_target");
        choose(&mut t, n);
        t.resolve_all();
        assert_eq!((t.lives(n), t.holds(A, n)), (back, !back));
    }
}

/// Only the colored part, and only once for each symbol.
#[test]
fn morophon() {
    let mut t = duel(
        (&[], &["Morophon, the Boundless", "Sliver Overlord", "Sliver Hivelord"]),
        (&[], &[]),
    );
    t.cast(A, "Morophon, the Boundless", &[]);
    t.resolve();
    while !t.has_priority() {
        let sliver = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Word(w) if w == "Sliver"));
        let sliver = sliver.cloned();
        match sliver {
            Some(s) => t.submit(s),
            None => first(&mut t),
        }
    }
    for n in ["Sliver Overlord", "Sliver Hivelord"] {
        t.cast(A, n, &[]);
        assert_ne!(t.asked(), "pay_mana", "{n} is free");
        t.resolve_all();
        assert!(t.lives(n));
    }
}
