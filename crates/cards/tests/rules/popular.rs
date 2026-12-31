//! Popular cards that were written by hand, with what makes each of them
//! special.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn tap_for_mana(t: &mut Table, name: &str) {
    let id = |o: &ObjectId| t.game.name(*o) == name;
    let one = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if id(object));
    let one = t.options().iter().find(one).unwrap().clone();
    t.submit(one);
}

/// The mana counts for as long as it is there.
#[test]
fn ozai_the_phoenix_king() {
    let mut t = duel((&["Ozai, the Phoenix King"], &[]), (&[], &[]));
    let flies = |t: &Table| t.now("Ozai, the Phoenix King").has(&Keyword::Flying);
    for n in 0..6 {
        assert!(!flies(&t), "{n} mana");
        tap_for_mana(&mut t, "Forest");
    }
    assert!(flies(&t));
    // It becomes red instead of going away.
    t.go_to_attackers();
    assert_eq!(t.game.player(A).mana.to_string(), "{R}{R}{R}{R}{R}{R}");
    assert!(flies(&t));
}

/// Another player gets the mana.
#[test]
fn victory_chimes() {
    let mut t = duel((&["Victory Chimes"], &[]), (&[], &[]));
    t.activate(A, "Victory Chimes", &[]);
    assert!(t.game.stack().is_empty());
    let b = t
        .options()
        .iter()
        .find(|c| format!("{c:?}").contains("PlayerId(1)"))
        .unwrap()
        .clone();
    t.submit(b);
    assert_eq!((t.game.player(A).mana.total(), t.game.player(B).mana.total()), (0, 1));
    // It untaps in the other player's untap step.
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.object("Victory Chimes").tapped);
}

/// Both sides change hands, and all of them can attack.
#[test]
fn reins_of_power() {
    let mut t = duel(
        (&["Craw Wurm", "Hill Giant"], &["Reins of Power"]),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Reins of Power", &[Target::Player(B)]);
    assert_eq!(
        (
            mine(&t, A, "Grizzly Bears"),
            mine(&t, B, "Craw Wurm"),
            mine(&t, B, "Hill Giant")
        ),
        (1, 1, 1)
    );
    assert!(t.now("Grizzly Bears").has(&Keyword::Haste) && t.now("Craw Wurm").has(&Keyword::Haste));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((mine(&t, B, "Grizzly Bears"), mine(&t, A, "Craw Wurm")), (1, 1));
}

/// As big as the chosen creatures together.
#[test]
fn benthic_anomaly() {
    let b = (&["Craw Wurm", "Grizzly Bears"][..], &[][..]);
    let mut s = setup_and((&[], &["Benthic Anomaly"]), b, &["Hill Giant"]).players(3);
    s.seat(PlayerId(2)).battlefield = vec!["Hill Giant".into()];
    let mut t = s.library_size(PlayerId(2), 9).start();
    t.cast(A, "Benthic Anomaly", &[]);
    t.resolve();
    // There is nothing to choose among those of the other opponent.
    choose(&mut t, "Craw Wurm");
    choose(&mut t, "Craw Wurm");
    assert!(t.has_priority() && t.game.stack().len() == 1);
    let all = t.all_on_field("Craw Wurm");
    let copy = *all.iter().find(|id| t.game.controller(**id) == Some(A)).unwrap();
    let c = t.game.characteristics(copy).unwrap();
    assert_eq!((c.power, c.toughness), (Some(9), Some(7)));
    assert!(c.colors.is_empty() && c.subtypes.contains("Eldrazi") && !c.subtypes.contains("Wurm"));
}

/// Only what saddled it can be sacrificed, and its power counts twice.
#[test]
fn the_gitrog_ravenous_ride() {
    let mut t = setup(
        (
            &["The Gitrog, Ravenous Ride", "Craw Wurm", "Grizzly Bears"],
            &["Plains", "Island"],
        ),
        (&[], &[]),
    )
    .start();
    let saddle = t.activations("The Gitrog, Ravenous Ride")[0].clone();
    t.submit(saddle);
    while !t.has_priority() {
        match t.options().contains(&Choice::Done) {
            true => t.submit(Choice::Done),
            false => choose(&mut t, "Grizzly Bears"),
        }
    }
    t.resolve_all();
    t.go_to_attackers();
    t.attack(&["The Gitrog, Ravenous Ride"]);
    let (hand, lands) = (t.hand_size(A), t.game.battlefield().len());
    t.until(|t| t.life(B) < 20 && !t.has_priority());
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Grizzly Bears") && t.lives("Craw Wurm"));
    // Two cards, two lands, and the bears are gone.
    assert_eq!((t.hand_size(A), t.game.battlefield().len()), (hand, lands + 1));
}

/// Cast creatures do not count, returned ones do.
#[test]
fn preston_the_vanisher() {
    let mut s = setup_and(
        (&["Preston, the Vanisher"], &["Grizzly Bears", "Reanimate"]),
        (&[], &[]),
        &["Craw Wurm"],
    );
    s.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
    let wurm = dead(&t, A, "Craw Wurm");
    t.cast_and_resolve(A, "Reanimate", &[wurm]);
    let all = t.all_on_field("Craw Wurm");
    let mut sizes: Vec<_> = all
        .iter()
        .map(|id| t.game.characteristics(*id).unwrap().power)
        .collect();
    sizes.sort();
    assert_eq!(sizes, [Some(0), Some(6)]);
}

/// One trigger for everything that untaps in the untap step.
#[test]
fn the_millennium_calendar() {
    let mut t = duel((&["The Millennium Calendar"], &[]), (&[], &[]));
    for _ in 0..3 {
        tap_for_mana(&mut t, "Forest");
    }
    t.go_to_turn(3, Step::Draw);
    assert_eq!(counters(&t, "The Millennium Calendar", "time"), 3);
}

/// What costs too much goes to the hand.
#[test]
fn breaching_dragonstorm() {
    for (card, cast) in [("Craw Wurm", true), ("Emrakul, the Aeons Torn", false)] {
        let s = setup_and(
            (&[], &["Breaching Dragonstorm"]),
            (&[], &[]),
            &["Craw Wurm", "Emrakul, the Aeons Torn"],
        );
        let mut t = s.on_top(A, &["Forest", card]).start();
        t.cast(A, "Breaching Dragonstorm", &[]);
        finish(&mut t, true);
        assert_eq!((t.lives(card), t.holds(A, card)), (cast, !cast), "{card}");
        assert!(t.in_exile("Forest"));
    }
    // It may be left alone, and is not lost then.
    let s = setup_and((&[], &["Breaching Dragonstorm"]), (&[], &[]), &["Craw Wurm"]);
    let mut t = s.on_top(A, &["Craw Wurm"]).start();
    t.cast(A, "Breaching Dragonstorm", &[]);
    finish(&mut t, false);
    assert!(t.holds(A, "Craw Wurm"));
}

/// One more than what was sacrificed, among the seven.
#[test]
fn birthing_ritual() {
    let new = || {
        let s = setup_and(
            (&["Birthing Ritual", "Grizzly Bears"], &[]),
            (&[], &[]),
            &["Craw Wurm", "Hill Giant", "Gnarled Mass"],
        );
        s.on_top(A, &["Craw Wurm", "Hill Giant", "Gnarled Mass"]).start()
    };
    let mut t = new();
    t.until(|t| t.game.step() == Step::End && !t.has_priority());
    let mut asked = vec![];
    while !t.has_priority() {
        asked.push(t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count());
        t.submit(t.options()[0].clone());
    }
    assert!(
        t.in_graveyard(A, "Grizzly Bears") && t.lives("Gnarled Mass"),
        "{asked:?}"
    );
    assert!(!t.lives("Hill Giant") && !t.lives("Craw Wurm"));

    let mut t = new();
    t.until(|t| t.game.step() == Step::End && !t.has_priority());
    finish(&mut t, false);
    assert!(t.lives("Grizzly Bears") && !t.lives("Gnarled Mass"));
}

/// As many targets as cards, and only what is not a land counts.
#[test]
fn the_wise_mothman() {
    let s = setup_and(
        (
            &["The Wise Mothman", "Grizzly Bears", "Hill Giant", "Craw Wurm"],
            &["Tome Scour"],
        ),
        (&[], &[]),
        &["Forest", "Murder", "Divination"],
    );
    let mut t = s
        .on_top(B, &["Murder", "Forest", "Divination", "Forest", "Forest"])
        .start();
    let all = [t.target("Grizzly Bears"), t.target("Hill Giant")];
    t.cast(A, "Tome Scour", &[Target::Player(B)]);
    t.resolve();
    for x in all {
        t.submit(Choice::Target(x));
    }
    assert!(t.has_priority() || t.options() == [Choice::Done]);
    finish(&mut t, true);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((3, 3), (4, 4)));
}

/// The Equipment comes to the creature, whose controller chooses it.
#[test]
fn stonehewer_giant() {
    let s = setup_and(
        (&["Stonehewer Giant", "Grizzly Bears"], &[]),
        (&[], &[]),
        &["Bonesplitter"],
    );
    let mut t = s.on_top(A, &["Bonesplitter"]).start();
    t.activate(A, "Stonehewer Giant", &[]);
    t.resolve();
    choose(&mut t, "Bonesplitter");
    choose(&mut t, "Grizzly Bears");
    finish(&mut t, true);
    assert_eq!(t.pt("Grizzly Bears"), (4, 2));
}

/// One of each opponent, for nothing, and they do not come back.
#[test]
fn diluvian_primordial() {
    let mut s = setup_and(
        (&[], &["Diluvian Primordial"]),
        (&[], &[]),
        &["Divination", "Lightning Bolt", "Murder"],
    )
    .players(3);
    s.seat(A).graveyard = vec!["Murder".into()];
    s.seat(B).graveyard = vec!["Lightning Bolt".into(), "Murder".into()];
    s.seat(PlayerId(2)).graveyard = vec!["Divination".into()];
    let mut t = s.start();
    t.cast(A, "Diluvian Primordial", &[]);
    t.resolve();
    let bolt = dead(&t, B, "Lightning Bolt");
    t.submit(Choice::Target(bolt));
    // Nothing else of that player, and nothing of one's own.
    let left: Vec<_> = t
        .options()
        .iter()
        .filter(|c| matches!(c, Choice::Target(_)))
        .cloned()
        .collect();
    let divination = dead(&t, PlayerId(2), "Divination");
    assert_eq!(left, [Choice::Target(divination)]);
    t.submit(Choice::Target(divination));
    let hand = t.hand_size(A);
    while !t.game.stack().is_empty() || !t.has_priority() {
        match t.options().iter().find(|c| **c == at(B)).cloned() {
            Some(c) => t.submit(c),
            None if t.has_priority() => t.pass(),
            None => t.submit(t.options()[0].clone()),
        }
    }
    assert_eq!((t.life(B), t.hand_size(A)), (17, hand + 2));
    assert!(t.in_exile("Lightning Bolt") && t.in_exile("Divination"));
}

/// At most one card for each type.
#[test]
fn atraxa_grand_unifier() {
    let cards = [
        "Craw Wurm",
        "Grizzly Bears",
        "Murder",
        "Divination",
        "Forest",
        "Bonesplitter",
    ];
    let mut t = setup_and((&[], &["Atraxa, Grand Unifier"]), (&[], &[]), &cards)
        .on_top(A, &cards)
        .start();
    t.cast(A, "Atraxa, Grand Unifier", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Craw Wurm");
    let could = |t: &Table, n: &str| {
        t.options()
            .iter()
            .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == n))
    };
    assert!(!could(&t, "Grizzly Bears") && could(&t, "Murder"));
    for n in ["Murder", "Divination", "Forest", "Bonesplitter"] {
        choose(&mut t, n);
    }
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 5);
}

/// A copy for each other creature that could be the target.
#[test]
fn zada_hedron_grinder() {
    let mut t = duel(
        (
            &["Zada, Hedron Grinder", "Craw Wurm", "Grizzly Bears"],
            &["Giant Growth", "Giant Growth"],
        ),
        (&["Hill Giant"], &[]),
    );
    let zada = t.target("Zada, Hedron Grinder");
    t.cast_and_resolve(A, "Giant Growth", &[zada]);
    assert_eq!(
        (t.pt("Zada, Hedron Grinder"), t.pt("Craw Wurm"), t.pt("Grizzly Bears")),
        ((6, 6), (9, 7), (5, 5))
    );
    assert_eq!(t.pt("Hill Giant"), (3, 3));
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Giant Growth", &[wurm]);
    assert_eq!((t.pt("Zada, Hedron Grinder"), t.pt("Craw Wurm")), ((6, 6), (12, 10)));
}

/// Each player keeps one of their own, whoever controls most.
#[test]
fn divine_reckoning() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears"], &["Divine Reckoning"]),
        (&["Hill Giant", "Fugitive Wizard"], &[]),
    );
    t.cast(A, "Divine Reckoning", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    choose(&mut t, "Fugitive Wizard");
    finish(&mut t, true);
    assert!(t.lives("Craw Wurm") && t.lives("Fugitive Wizard"));
    assert!(!t.lives("Hill Giant") && !t.lives("Grizzly Bears"));
}

/// What costs more has to be paid for, or it is lost.
#[test]
fn transmute_artifact() {
    let new = || {
        let s = setup_and(
            (&["Bonesplitter"], &["Transmute Artifact"]),
            (&[], &[]),
            &["Sol Ring", "Icy Manipulator"],
        );
        s.on_top(A, &["Sol Ring", "Icy Manipulator"]).start()
    };
    for (card, pays) in [
        ("Sol Ring", None),
        ("Icy Manipulator", Some(true)),
        ("Icy Manipulator", Some(false)),
    ] {
        let mut t = new();
        t.cast(A, "Transmute Artifact", &[]);
        t.resolve();
        if t.asked() == "sacrifice" {
            choose(&mut t, "Bonesplitter");
        }
        choose(&mut t, card);
        assert_eq!(t.asked() == "may_pay", pays.is_some(), "{card}: {}", t.asked());
        finish(&mut t, pays != Some(false));
        assert_eq!(t.lives(card), pays != Some(false), "{card} {pays:?}");
        assert_eq!(t.in_graveyard(A, card), pays == Some(false));
        assert!(t.in_graveyard(A, "Bonesplitter"));
    }
}

/// What was milled before the payment can be taken after it.
#[test]
fn ripples_of_undeath() {
    let s = setup_and(
        (&["Ripples of Undeath"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Grizzly Bears", "Murder"],
    );
    let mut t = s.on_top(A, &["Craw Wurm", "Grizzly Bears", "Murder"]).start();
    t.resolve();
    t.yes();
    while !t.has_priority() {
        match t.asked().as_str() {
            "pick" => {
                assert_eq!(t.options().len(), 3);
                t.submit(t.options()[0].clone());
            }
            _ => t.submit(Choice::AutoPay),
        }
    }
    assert_eq!(t.life(A), 17);
    assert_eq!(t.game.player(A).graveyard.len(), 2);
}

/// Each one by the poison of its own controller.
#[test]
fn phyresis_outbreak() {
    let a = (&["Craw Wurm"][..], &["Phyresis Outbreak"][..]);
    let mut s = setup_and(a, (&["Hill Giant"], &[]), &["Grizzly Bears"]).players(3);
    s.seat(PlayerId(2)).battlefield = vec!["Grizzly Bears".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Phyresis Outbreak", &[]);
    assert_eq!(
        (t.pt("Hill Giant"), t.pt("Grizzly Bears"), t.pt("Craw Wurm")),
        ((2, 2), (1, 1), (6, 4))
    );
}

/// Only on one's own turn, and only what costs enough.
#[test]
fn bello_bard_of_the_brambles() {
    let mut t = duel(
        (
            &[
                "Bello, Bard of the Brambles",
                "Icy Manipulator",
                "Sol Ring",
                "Phyrexian Arena",
            ],
            &[],
        ),
        (&["Craw Wurm"], &[]),
    );
    assert!(
        t.now("Icy Manipulator").is_creature()
            && !t.now("Sol Ring").is_creature()
            && !t.now("Phyrexian Arena").is_creature()
    );
    assert_eq!(t.pt("Icy Manipulator"), (4, 4));
    t.go_to_attackers();
    t.attack(&["Icy Manipulator"]);
    let hand = t.hand_size(A);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(A)), (16, hand + 1));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.now("Icy Manipulator").is_creature());
}

/// Two Treasures, then damage for mana, but only this turn.
#[test]
fn rose_room_treasurer() {
    let bears = ["Grizzly Bears"; 3];
    let mut t = duel((&["Rose Room Treasurer"], &bears), (&[], &[]));
    for n in [1, 2] {
        t.cast_and_resolve(A, "Grizzly Bears", &[]);
        assert_eq!(mine(&t, A, "Treasure"), n);
    }
    t.cast(A, "Grizzly Bears", &[]);
    t.resolve();
    t.resolve();
    assert!(!t.has_priority());
    // As much as can be paid.
    let most = |c: &Choice| match c {
        Choice::Number(n) => *n,
        _ => 0,
    };
    while t.game.decision().is_some() && (!t.has_priority() || !t.game.stack().is_empty()) {
        if t.has_priority() {
            t.pass();
        } else if t.options().contains(&at(B)) {
            t.submit(at(B));
        } else {
            let best = t.options().iter().max_by_key(|c| most(c)).unwrap().clone();
            let best = if t.options().contains(&Choice::AutoPay) {
                Choice::AutoPay
            } else {
                best
            };
            let best = if t.options().contains(&Choice::Yes) {
                Choice::Yes
            } else {
                best
            };
            t.submit(best);
        }
    }
    // Everything went into it, the Treasures too.
    assert!(t.game.decision().is_none() && t.life(B) <= 0);
}

/// All cards of the hand can be cast for as long as they are exiled.
#[test]
fn elder_brain() {
    let mut t = duel(
        (&["Elder Brain"], &[]),
        (&[], &["Craw Wurm", "Murder", "Grizzly Bears"]),
    );
    t.go_to_attackers();
    t.attack(&["Elder Brain"]);
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm") && t.in_exile("Murder"));
    assert_eq!(t.hand_size(B), 3);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(open(&t, "Craw Wurm") && open(&t, "Grizzly Bears"));
    cast_from_anywhere(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// The biggest creature of each opponent.
#[test]
fn summon_valefor() {
    let mut t = duel(
        (&[], &["Summon: Valefor"]),
        (&["Craw Wurm", "Grizzly Bears", "Hill Giant"], &[]),
    );
    t.cast(A, "Summon: Valefor", &[]);
    finish(&mut t, true);
    assert!(t.holds(B, "Craw Wurm") && t.lives("Grizzly Bears") && t.lives("Hill Giant"));
}

/// Damage to it hits something else, and no life can be gained afterwards.
#[test]
fn screaming_nemesis() {
    let mut t = duel((&["Screaming Nemesis"], &["Lightning Bolt"]), (&[], &["Renewed Faith"]));
    let nemesis = t.target("Screaming Nemesis");
    t.cast(A, "Lightning Bolt", &[nemesis]);
    t.resolve();
    t.submit(at(B));
    finish(&mut t, true);
    assert_eq!(t.life(B), 17);
    t.cast(B, "Renewed Faith", &[]);
    finish(&mut t, true);
    assert_eq!(t.life(B), 17);
}

/// The chosen player attacks into it, and the enchanted creature is left out.
#[test]
fn martial_impetus() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears", "Hill Giant"], &["Martial Impetus"]),
        (&[], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Martial Impetus", &[wurm]);
    t.go_to_attackers();
    t.attack(&["Craw Wurm", "Grizzly Bears"]);
    t.resolve_all();
    assert_eq!(
        (t.pt("Craw Wurm"), t.pt("Grizzly Bears"), t.pt("Hill Giant")),
        ((7, 5), (3, 3), (3, 3))
    );
}

/// Its owner decides where in the library it goes.
#[test]
fn subtlety() {
    for top in [true, false] {
        let mut t = duel((&[], &["Craw Wurm"]), (&[], &["Subtlety"]));
        t.cast(A, "Craw Wurm", &[]);
        let wurm = Target::Object(t.game.stack()[0].id);
        t.cast(B, "Subtlety", &[]);
        t.resolve();
        t.submit(Choice::Target(wurm));
        while t.has_priority() {
            t.pass();
        }
        assert_eq!(t.player_to_act(), A);
        finish(&mut t, top);
        let library = &t.game.player(A).library;
        let at = |id: Option<&ObjectId>| t.game.name(*id.unwrap()) == "Craw Wurm";
        assert_eq!((at(library.last()), at(library.first())), (top, !top));
        assert!(!t.lives("Craw Wurm"));
    }
}

/// Any number of them, as long as they cost no more than 13 together.
#[test]
fn dance_with_calamity() {
    let deck = ["Craw Wurm", "Hill Giant", "Grizzly Bears", "Forest"];
    let new = |deck: &[&str]| {
        let s = setup_and((&[], &["Dance with Calamity"]), (&[], &[]), deck);
        let mut t = s.library_size(A, 0).on_top(A, deck).start();
        t.cast(A, "Dance with Calamity", &[]);
        t.resolve();
        t
    };
    // All four, 12 mana.
    let mut t = new(&deck);
    finish(&mut t, true);
    assert!(t.game.player(A).library.is_empty());
    assert!(t.lives("Craw Wurm") && t.lives("Hill Giant") && t.lives("Grizzly Bears"));
    assert!(t.in_exile("Forest"));
    // Three wurms are too much, two are not.
    let wurms = ["Craw Wurm"; 3];
    let mut t = new(&wurms);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 0);
    let mut t = new(&wurms);
    t.yes();
    t.yes();
    t.no();
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 2);
}

/// Only the first two parts of a kind of spell are looked for: the first
/// instant, the first sorcery and the first other Otter.
#[test]
fn alania_divergent_storm() {
    let mut t = duel(
        (&["Alania, Divergent Storm"], &["Lightning Bolt", "Shock", "Divination"]),
        (&[], &[]),
    );
    let hand = t.hand_size(B);
    t.cast(A, "Lightning Bolt", &[Target::Player(B); 2]);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.hand_size(B)), (14, hand + 1));
    // The second instant is nothing special.
    t.cast(A, "Shock", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.hand_size(B)), (12, hand + 1));
    let mine = t.hand_size(A);
    t.cast(A, "Divination", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (mine - 1 + 4, hand + 2));
}

/// It is always there for what the graveyard holds.
#[test]
fn rise_and_shine() {
    let mut t = duel(
        (&["Sol Ring", "Icy Manipulator", "Ornithopter"], &["Rise and Shine"]),
        (&["Bonesplitter"], &[]),
    );
    let ways = t.ways("Rise and Shine");
    assert!(ways.iter().any(|(_, w)| w.contains("overload")), "{ways:?}");
    t.cast_by(A, "Rise and Shine", "overload");
    finish(&mut t, true);
    let size = |t: &Table, n: &str| t.pt(n);
    assert_eq!(
        (
            size(&t, "Sol Ring"),
            size(&t, "Icy Manipulator"),
            size(&t, "Ornithopter")
        ),
        ((4, 4), (4, 4), (0, 2))
    );
    assert!(!t.now("Bonesplitter").is_creature());
}
