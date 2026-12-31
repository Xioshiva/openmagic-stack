//! Life that is exchanged, villainous choices, modes for different players, targets that are
//! changed and cards that can be played for a while: newer parts of the engine with older rules.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Gives the first answer to one question.
fn once(t: &mut Table) {
    let c = t.options()[0].clone();
    t.submit(c);
}

/// Counters count on top of the new power (613.4c), and nothing happens if somebody who can't
/// gain or lose life would have to (119.7, 119.8).
#[test]
fn evra() {
    let name = "Evra, Halcyon Witness";
    let mut t = duel((&[name], &["Dub"]), (&[], &[]));
    let evra = t.target(name);
    t.cast_and_resolve(A, "Dub", &[evra]);
    t.activate(A, name, &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.pt(name)), (6, (22, 6)));
    // Back again: 22 life, and 6 and 2.
    t.activate(A, name, &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.pt(name)), (22, (8, 6)));

    for (stops, life) in [("Forsaken Wastes", 2), ("Platinum Emperion", 20), ("", 2)] {
        let mut field = vec![name];
        if !stops.is_empty() {
            field.push(stops);
        }
        let mut t = setup((&field, &[]), (&[], &["Murder"])).life(A, life).start();
        t.activate(A, name, &[]);
        t.resolve_all();
        let now = if stops.is_empty() { (4, (2, 4)) } else { (life, (4, 4)) };
        assert_eq!((t.life(A), t.pt(name)), now, "{stops}");
        // Without Evra there is no exchange.
        t.activate(A, name, &[]);
        let evra = t.target(name);
        t.cast_and_resolve(B, "Murder", &[evra]);
        assert_eq!(t.life(A), now.0);
    }
}

/// Each chosen card is another one, and there can be too few of them.
#[test]
fn rejoin_the_fight() {
    for creatures in 0..4 {
        let names = ["Hill Giant", "Craw Wurm", "Gray Ogre"];
        let mut s = setup_and((&[], &["Rejoin the Fight"]), (&[], &[]), &names)
            .on_top(A, &["Plains", "Plains", "Plains"])
            .players(3);
        s.seat(A).graveyard = names[..creatures].iter().map(|n| n.to_string()).collect();
        let mut t = s.start();
        t.cast(A, "Rejoin the Fight", &[]);
        t.resolve();
        if creatures > 1 {
            assert_eq!(t.asked_player(), B);
            choose(&mut t, "Craw Wurm");
        }
        if creatures > 2 {
            assert_eq!(t.asked_player(), C);
            let again = |c: &Choice| matches!(c, Choice::Object(o) if t.game.name(*o) == "Craw Wurm");
            assert!(!t.options().iter().any(again));
            choose(&mut t, "Hill Giant");
        }
        t.resolve_all();
        let back = names.iter().filter(|n| mine(&t, A, n) == 1).count();
        assert_eq!(back, creatures.min(2));
    }
}

/// Three players: one permanent for each of them, and never one of their own.
#[test]
fn fortunate_few() {
    let mut t = setup(
        (&["Hill Giant", "Serra Angel"], &["Fortunate Few"]),
        (&["Craw Wurm", "Mind Stone"], &[]),
    )
    .players(3)
    .start();
    t.cast(A, "Fortunate Few", &[]);
    t.resolve();
    let mut asked = vec![];
    while !t.has_priority() {
        let p = t.asked_player();
        let owned = |c: &Choice| matches!(c, Choice::Object(o) if t.game.controller(*o) == Some(p));
        assert!(!t.options().iter().any(owned), "{p}");
        asked.push(p);
        once(&mut t);
    }
    assert_eq!(asked, [A, B, C]);
    let left = t.game.battlefield().iter();
    let left = left.filter(|id| !t.game.characteristics(**id).unwrap().types.contains(&CardType::Land));
    assert_eq!(left.count(), 3);
}

/// "Each mode must target a different player": with one opponent there is only one mode, and
/// with two not more than two. A mode without a legal target can't be chosen (700.2b).
#[test]
#[ignore = "engine: offers more modes than there are players, and the first ones do nothing"]
fn balor() {
    for players in [2, 3] {
        let mut t = setup((&["Balor"], &[]), (&["Mind Stone"], &["Shock", "Shock"]))
            .players(players)
            .start();
        t.to(Step::BeginCombat);
        t.attack(&["Balor"]);
        let mut modes = 0;
        while !t.has_priority() {
            match t.asked().as_str() {
                "choose_mode" | "choose_modes" => {
                    let c = t.options().iter().find(|c| matches!(c, Choice::Mode(_))).cloned();
                    modes += u32::from(c.is_some());
                    t.submit(c.unwrap_or(Choice::Done));
                }
                _ => once(&mut t),
            }
        }
        assert_eq!(modes as usize, players - 1);
    }
}

/// "Until your next end step" is over as this turn's begins, if it is yours, and otherwise
/// lasts until your own turn.
#[test]
fn until_your_next_end_step() {
    let card = |yours: bool| {
        let mut t = setup_and((&["Craw Wurm"], &["Haste Magic"]), (&[], &[]), &["Shock"])
            .on_top(A, &["Shock"])
            .start();
        if !yours {
            t.go_to_turn(2, Step::Upkeep);
        }
        let wurm = t.target("Craw Wurm");
        t.cast_and_resolve(A, "Haste Magic", &[wurm]);
        t.give_priority(A);
        assert!(open(&t, "Shock"));
        t
    };
    let mut t = card(true);
    t.to(Step::PostcombatMain);
    assert!(open(&t, "Shock"));
    t.to(Step::End);
    assert!(!open(&t, "Shock"));
    let mut t = card(false);
    t.to(Step::End);
    t.give_priority(A);
    assert!(open(&t, "Shock"));
    t.go_to_turn(3, Step::PostcombatMain);
    assert!(open(&t, "Shock"));
    t.to(Step::End);
    assert!(!open(&t, "Shock"));
}

/// "Until that player's next end step": the turn of the player who may play it.
#[test]
fn casey_and_raph() {
    let name = "Casey & Raph, Hotheads";
    let mut t = setup_and((&[], &[name]), (&[], &[]), &["Craw Wurm"])
        .on_top(B, &["Craw Wurm", "Plains"])
        .start();
    t.cast(A, name, &[]);
    t.resolve();
    // The first mode for the opponent, and the second for you.
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" if t.options().contains(&at(B)) => at(B),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm"));
    assert_eq!(mine(&t, A, "Treasure"), 2);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.player_to_act(), B);
    assert!(open(&t, "Craw Wurm"));
    cast_from_anywhere(&mut t, "Craw Wurm");
    assert!(t.has_priority(), "it costs nothing");
    t.resolve_all();
    assert_eq!(mine(&t, B, "Craw Wurm"), 1);
}

/// "You may play one of those cards": a land counts, and so does a spell that is countered.
#[test]
fn unlucky_witness() {
    let mut t = setup_and(
        (&["Unlucky Witness"], &["Shock"]),
        (&[], &["Counterspell"]),
        &["Hill Giant", "Forest"],
    )
    .on_top(A, &["Hill Giant", "Forest"])
    .start();
    let it = t.target("Unlucky Witness");
    t.cast_and_resolve(A, "Shock", &[it]);
    t.resolve_all();
    let land = |t: &Table| {
        let there = |o: &ObjectId| t.game.object(*o).unwrap().zone == Zone::Exile;
        t.options().iter().any(|c| matches!(c, Choice::PlayLand(o) if there(o)))
    };
    assert!(open(&t, "Hill Giant") && land(&t));
    cast_from_anywhere(&mut t, "Hill Giant");
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    let giant = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "Counterspell", &[giant]);
    t.give_priority(A);
    assert!(!land(&t));
}

/// Each opponent makes the choice and does what was chosen before the next one, and with The
/// Valeyard each of them does that twice.
#[test]
fn the_valeyard() {
    let mut t = setup_and(
        (&["The Valeyard"], &["Ensnared by the Mara"]),
        (&[], &[]),
        &["Hill Giant"],
    )
    .on_top(B, &["Hill Giant"; 9])
    .players(3)
    .start();
    let library = |t: &Table, p: PlayerId| t.game.player(p).library.len();
    let before = [B, C].map(|p| library(&t, p));
    t.cast(A, "Ensnared by the Mara", &[]);
    t.resolve();
    let mut asked = vec![];
    while !t.has_priority() {
        if t.asked_player() != A {
            asked.push(t.asked_player());
            let yes = asked.len() % 2 == 1;
            t.submit(if yes { Choice::Yes } else { Choice::No });
        } else {
            // "You may cast that card."
            t.no();
        }
    }
    assert_eq!(asked, [B, B, C, C]);
    let now = [B, C].map(|p| library(&t, p));
    assert_eq!(before[0] - now[0], 5, "one card, then four");
    assert_eq!(t.life(B), 20 - 4 * 4);
    assert!(before[1] - now[1] >= 5);
}

/// What is impossible can be chosen (rule 701.55b), and an artifact creature that becomes a
/// "1/1 white Human creature" isn't an artifact any more (205.1a).
#[test]
#[ignore = "card: keeps the other card types"]
fn hunted_by_the_family() {
    let mut t = duel((&[], &["Hunted by The Family"]), (&["Ornithopter", "Serra Angel"], &[]));
    let two = [t.target("Ornithopter"), t.target("Serra Angel")];
    t.cast(A, "Hunted by The Family", &two);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.yes();
    assert_eq!(t.asked_player(), B);
    t.no();
    t.resolve_all();
    assert_eq!(mine(&t, A, "Serra Angel"), 1);
    assert_eq!(t.pt("Ornithopter"), (1, 1));
    assert!(!t.now("Ornithopter").has(&Keyword::Flying));
    assert_eq!(t.now("Ornithopter").types, [CardType::Creature].into());
}

/// With an empty hand, the cards that can't be discarded are chosen all the same.
#[test]
fn great_intelligences_plan() {
    let name = "Great Intelligence's Plan";
    let mut t = duel((&[], &[name, "Craw Wurm"]), (&[], &[]));
    let hand = t.hand_size(A);
    t.cast(A, name, &[Target::Player(B)]);
    t.resolve();
    assert_eq!((t.asked_player(), t.hand_size(B)), (B, 0));
    t.yes();
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.lives("Craw Wurm")), (hand + 2, false));
}

/// "With a single target": a spell that targets the same creature three times has three of them,
/// but it "targets only a single creature", and then all three are changed (rulings).
#[test]
fn the_same_target_three_times() {
    let seeds = |t: &mut Table, names: [&str; 3]| {
        let targets = names.map(|n| t.target(n));
        t.cast(A, "Seeds of Strength", &targets);
    };
    for (names, only) in [
        (["Hill Giant"; 3], true),
        (["Hill Giant", "Hill Giant", "Gray Ogre"], false),
    ] {
        let mut t = duel(
            (&["Hill Giant", "Gray Ogre"], &["Seeds of Strength"]),
            (&["Ivy, Gleeful Spellthief"], &["Muck Drubb", "Bolt Bend"]),
        );
        seeds(&mut t, names);
        if t.game.stack().len() > 1 {
            assert!(only, "Ivy sees a single creature");
            t.resolve();
            t.no();
        } else {
            assert!(!only);
        }
        t.give_priority(B);
        assert!(!t.castable("Bolt Bend"));
        t.cast(B, "Muck Drubb", &[]);
        t.resolve();
        if only {
            let spell = Target::Object(t.game.stack()[0].id);
            if !t.has_priority() {
                t.submit(Choice::Target(spell));
            }
            t.resolve_all();
            assert_eq!((t.pt("Muck Drubb"), t.pt("Hill Giant")), ((6, 6), (3, 3)));
        } else {
            t.resolve_all();
            assert_eq!((t.pt("Hill Giant"), t.pt("Gray Ogre")), ((5, 5), (3, 3)));
        }
    }
}

/// It can't be changed to something illegal. Without another legal target it stays, and life is
/// lost either way. A counterspell can be made to target the spell that changes it.
#[test]
fn imps_mischief() {
    let mut t = duel((&["Hill Giant"], &["Murder"]), (&["White Knight"], &["Imp's Mischief"]));
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    let murder = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Imp's Mischief", &[murder]);
    t.resolve();
    while !t.has_priority() {
        once(&mut t);
    }
    assert_eq!(t.life(B), 17);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.lives("White Knight"));

    let mut t = duel((&[], &["Shock"]), (&[], &["Counterspell", "Imp's Mischief"]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    let shock = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Counterspell", &[shock]);
    let counter = Target::Object(t.game.stack()[1].id);
    t.cast(B, "Imp's Mischief", &[counter]);
    let mischief = Target::Object(t.game.stack()[2].id);
    t.resolve();
    if !t.has_priority() {
        assert_eq!(t.options(), [Choice::Target(mischief)], "not itself, and not the same");
        t.submit(Choice::Target(mischief));
    }
    t.resolve_all();
    assert_eq!(t.life(B), 16, "two for the Counterspell, and the Shock");
}

/// Paid for twice, there are two counters and two cards; the counters come first.
#[test]
fn bloodthirsty_adversary() {
    let name = "Bloodthirsty Adversary";
    let mut s = setup_and((&[], &[name]), (&[], &[]), &["Shock", "Lightning Bolt", "Lava Spike"]);
    s.seat(A).graveyard = ["Shock", "Lightning Bolt", "Lava Spike"].map(String::from).to_vec();
    let mut t = s.start();
    t.cast(A, name, &[]);
    t.resolve();
    t.until(|t| t.asked() != "priority");
    while t.asked() != "choose_target" {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(2),
            "may_pay" => Choice::Yes,
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    choose(&mut t, "Shock");
    choose(&mut t, "Lightning Bolt");
    assert!(t.has_priority(), "not more than two");
    t.resolve();
    assert_eq!(counters(&t, name, "+1/+1"), 2);
    while !t.has_priority() {
        let c = if t.options().contains(&at(B)) {
            at(B)
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.life(B), 15);
    assert!(t.in_exile("Shock") && t.in_exile("Lightning Bolt") && t.in_graveyard(A, "Lava Spike"));
}

/// "The greatest toughness among creatures you control", whichever of them is blighted.
#[test]
fn soul_immolation() {
    let name = "Soul Immolation";
    let mut t = duel(
        (&["Hill Giant", "Craw Wurm"], &[name]),
        (&["Serra Angel", "Grizzly Bears"], &[]),
    );
    let card = t.in_hand(A, name);
    t.submit(Choice::Cast(card));
    let mut most = None;
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => {
                most = t
                    .options()
                    .iter()
                    .filter_map(|c| if let Choice::Number(n) = c { Some(*n) } else { None })
                    .max();
                Choice::Number(4)
            }
            "pay_mana" => Choice::AutoPay,
            _ => named(&t, "Hill Giant"),
        };
        t.submit(c);
    }
    assert_eq!(most, Some(4));
    assert!(!t.lives("Hill Giant"), "it had only three");
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    assert!(!t.lives("Serra Angel") && !t.lives("Grizzly Bears") && t.lives("Craw Wurm"));
}

/// Put onto the battlefield tapped, a land enters untapped all the same. That is not true for
/// something that enters at the same time as this.
#[test]
fn archelos() {
    let name = "Archelos, Lagoon Mystic";
    for tapped in [false, true] {
        let mut t = setup_and(
            (&[name], &["Rampant Growth", "Temple of Silence", "Twiddle"]),
            (&[], &["Hill Giant"]),
            &[],
        )
        .on_top(A, &["Hill Giant", "Forest"])
        .start();
        if tapped {
            let it = t.target(name);
            t.cast(A, "Twiddle", &[it]);
            finish(&mut t, true);
        }
        let new = |t: &Table, before: &[ObjectId]| {
            let mut now = t.game.battlefield().iter();
            let new = now.find(|id| !before.contains(id)).copied().unwrap();
            t.game.object(new).unwrap().tapped
        };
        let before = t.game.battlefield().to_vec();
        t.cast(A, "Rampant Growth", &[]);
        t.resolve();
        choose(&mut t, "Forest");
        finish(&mut t, true);
        assert_eq!(new(&t, &before), tapped);
        let before = t.game.battlefield().to_vec();
        cast_from_anywhere(&mut t, "Temple of Silence");
        assert_eq!(new(&t, &before), tapped);
        finish(&mut t, true);
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast_and_resolve(B, "Hill Giant", &[]);
        assert_eq!(t.object("Hill Giant").tapped, tapped);
    }
}
