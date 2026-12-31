//! Real cards that roll dice, and those that change or watch the rolls.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// What was rolled so far: the numbers on the dice, and the results.
fn rolls(t: &Table) -> Vec<(u32, u32)> {
    let roll = |e: &Event| match e {
        Event::DiceRolled { natural, result, .. } => Some((*natural, *result)),
        _ => None,
    };
    t.log.iter().filter_map(roll).collect()
}
/// The only roll so far.
fn result(t: &Table) -> u32 {
    let all = rolls(t);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].1
}
/// Resolves everything. Says yes to each question, or gives the first answer.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        while !t.has_priority() {
            let yes = t.options().contains(&Choice::Yes);
            t.submit(if yes { Choice::Yes } else { t.options()[0].clone() });
        }
    }
}
/// Resolves everything, with the last answer to each question.
fn finish_last(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        while !t.has_priority() {
            t.submit(t.options().last().unwrap().clone());
        }
    }
}
/// Plays the same game with other seeds until each of these kinds of results was there.
fn each_kind(kinds: std::ops::Range<u32>, mut play: impl FnMut(u64) -> u32) {
    let mut left = Vec::from_iter(kinds);
    for seed in 0..400 {
        let kind = play(seed);
        left.retain(|k| *k != kind);
        if left.is_empty() {
            return;
        }
    }
    panic!("never saw {left:?}");
}
/// The usual three rows of a table for a d20: 1 to 9, 10 to 19, and 20.
fn row(result: u32) -> u32 {
    match result {
        0..=9 => 0,
        10..=19 => 1,
        _ => 2,
    }
}
fn permanents(t: &Table, p: PlayerId) -> usize {
    let all = t.game.battlefield().iter();
    all.filter(|id| t.game.controller(**id) == Some(p)).count()
}
fn seat(s: &mut Setup, p: PlayerId, graveyard: &[&str]) {
    s.seat(p).graveyard = graveyard.iter().map(|n| n.to_string()).collect();
}

// ---- Tables ----

#[test]
fn iron_mastiff() {
    each_kind(0..3, |seed| {
        let mut t = setup((&["Iron Mastiff"], &[]), (&[], &[])).start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&["Iron Mastiff"]);
        finish(&mut t);
        let kind = row(result(&t));
        let lives = [(16, 20), (20, 16), (20, 16)][kind as usize];
        assert_eq!((t.life(A), t.life(B)), lives);
        kind
    });
}

/// One die for each player that is attacked, and only the highest result counts.
#[test]
fn iron_mastiff_and_two_players() {
    each_kind(0..3, |seed| {
        let mut t = setup((&["Iron Mastiff", "Hill Giant"], &[]), (&[], &[]))
            .players(3)
            .start_with(seed);
        t.to(Step::BeginCombat);
        t.go_to_attackers();
        let c = Target::Player(PlayerId(2));
        t.submit(Choice::Attack {
            attacker: t.on_field("Hill Giant"),
            defender: c,
        });
        t.submit(Choice::Attack {
            attacker: t.on_field("Iron Mastiff"),
            defender: Target::Player(B),
        });
        finish(&mut t);
        assert_eq!(rolls(&t).len(), 1, "the other one is ignored");
        let kind = row(result(&t));
        let lives = [(16, 20, 20), (20, 16, 20), (20, 16, 16)][kind as usize];
        assert_eq!((t.life(A), t.life(B), t.life(PlayerId(2))), lives);
        kind
    });
}

/// The toughness of the creature that you sacrificed is added. The creatures that come back
/// are among those that were sacrificed.
#[test]
fn danse_macabre() {
    each_kind(0..2, |seed| {
        let mut s = setup_and(
            (&["Craw Wurm"], &["Danse Macabre"]),
            (&["Grizzly Bears"], &[]),
            &["Serra Angel"],
        );
        seat(&mut s, A, &["Serra Angel"]);
        let mut t = s.start_with(seed);
        t.cast(A, "Danse Macabre", &[]);
        t.resolve();
        assert_eq!(t.asked(), "choose", "{:#?}", t.log);
        assert!(!t.lives("Craw Wurm") && !t.lives("Grizzly Bears"));
        let offered = t.options().iter().filter(|c| matches!(c, Choice::Object(_)));
        assert_eq!(offered.count(), 2, "not the Angel");
        finish(&mut t);
        let (natural, result) = rolls(&t)[0];
        assert_eq!(result, natural + 4);
        let back = [t.lives("Craw Wurm"), t.lives("Grizzly Bears")];
        let mine = |n: &str| !t.lives(n) || t.now(n).controller == A;
        assert!(mine("Craw Wurm") && mine("Grizzly Bears"));
        let back = back.iter().filter(|b| **b).count();
        assert_eq!(back, if result < 15 { 1 } else { 2 }, "{result}");
        (result >= 15) as u32
    });
}

#[test]
fn deck_of_many_things() {
    each_kind(0..4, |seed| {
        let mut s = setup_and(
            (&["The Deck of Many Things"], &["Shock", "Murder", "Divination"]),
            (&["Hill Giant"], &[]),
            &["Serra Angel", "Lightning Bolt"],
        );
        seat(&mut s, A, &["Lightning Bolt"]);
        seat(&mut s, B, &["Serra Angel"]);
        let mut t = s.start_with(seed);
        t.activate(A, "The Deck of Many Things", &[]);
        finish(&mut t);
        let (natural, result) = rolls(&t)[0];
        assert_eq!(result, natural.saturating_sub(3));
        // A natural 20 is 17 here.
        let kind = if natural <= 3 { 0 } else { row(result) + 1 };
        let hand = [0, 4, 5][kind as usize];
        assert_eq!(t.hand_size(A), hand, "{natural}");
        assert_eq!(t.holds(A, "Lightning Bolt"), kind == 1);
        if kind == 2 {
            return 2 + (seed % 2) as u32;
        }
        kind
    });
}

/// "When that creature dies, its owner loses the game."
#[test]
fn deck_of_many_things_and_a_twenty() {
    each_kind(2..3, |seed| {
        let mut s = setup_and(
            (&["The Deck of Many Things"], &[]),
            (&[], &["Murder"]),
            &["Serra Angel"],
        );
        seat(&mut s, B, &["Serra Angel"]);
        let mut t = s.start_with(seed);
        t.activate(A, "The Deck of Many Things", &[]);
        finish(&mut t);
        let kind = row(result(&t));
        assert_eq!(t.lives("Serra Angel"), kind == 2);
        if kind == 2 {
            assert_eq!(t.now("Serra Angel").controller, A);
            t.cast(B, "Murder", &[t.target("Serra Angel")]);
            t.resolve_all();
            assert_eq!(t.game.result(), Some(GameResult::Won(A)));
        }
        kind
    });
}

/// Each opponent exiles cards up to an instant or sorcery card, and the others go back.
#[test]
fn wand_of_wonder() {
    each_kind(0..3, |seed| {
        let mut t = setup_and(
            (&["Wand of Wonder"], &[]),
            (&[], &[]),
            &["Shock", "Hill Giant", "Divination", "Lava Spike"],
        )
        .players(4)
        .on_top(B, &["Hill Giant", "Hill Giant", "Shock"])
        .on_top(PlayerId(2), &["Divination", "Shock"])
        .on_top(PlayerId(3), &["Hill Giant", "Lava Spike"])
        .start_with(seed);
        t.activate(A, "Wand of Wonder", &[]);
        t.resolve();
        let kind = row(result(&t));
        let mut cast = 0;
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "may_cast" => {
                    let options = t.options();
                    if options.len() == 1 {
                        break;
                    }
                    cast += 1;
                    options[0].clone()
                }
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        assert_eq!(cast, kind + 1, "{:?} {:#?}", t.asked(), t.log);
        assert!(t.game.exile().iter().all(|id| t.game.name(*id) != "Hill Giant"));
        kind
    });
}

#[test]
fn six_sided_comet() {
    each_kind(1..7, |seed| {
        let mut s = setup_and(
            (&["Comet, Stellar Pup"], &[]),
            (&["Hill Giant"], &[]),
            &["Shock", "Craw Wurm"],
        );
        seat(&mut s, A, &["Shock", "Craw Wurm"]);
        let mut t = s.start_with(seed);
        t.activate(A, "Comet, Stellar Pup", &[]);
        t.resolve();
        let kind = result(&t);
        finish(&mut t);
        let loyalty = counters(&t, "Comet, Stellar Pup", "loyalty");
        let again = !t.activations("Comet, Stellar Pup").is_empty();
        assert_eq!(again, kind == 6);
        match kind {
            1 | 2 => {
                assert_eq!((loyalty, t.all_on_field("Squirrel").len()), (7, 2));
                let squirrel = t.all_on_field("Squirrel")[0];
                assert!(t.game.characteristics(squirrel).unwrap().has(&Keyword::Haste));
            }
            3 => assert!(loyalty == 4 && t.holds(A, "Shock") && !t.holds(A, "Craw Wurm")),
            // Five damage, and then two counters less.
            4 | 5 => {
                assert_eq!(loyalty, 3);
                assert!(!t.lives("Hill Giant") || t.life(A) + t.life(B) == 35);
            }
            _ => {
                assert_eq!(loyalty, 6);
                for left in [true, false] {
                    t.activate(A, "Comet, Stellar Pup", &[]);
                    t.resolve();
                    if rolls(&t).last().unwrap().1 == 6 {
                        return 6;
                    }
                    finish(&mut t);
                    if !t.lives("Comet, Stellar Pup") {
                        return 6;
                    }
                    assert_eq!(!t.activations("Comet, Stellar Pup").is_empty(), left);
                }
            }
        }
        kind
    });
}

/// The two lands are chosen first, and the table says where they go.
#[test]
fn druid_of_the_emerald_grove() {
    each_kind(0..3, |seed| {
        let mut t = setup((&[], &["Druid of the Emerald Grove"]), (&[], &[]))
            .on_top(A, &["Plains", "Swamp"])
            .start_with(seed);
        let lands = permanents(&t, A);
        t.cast(A, "Druid of the Emerald Grove", &[]);
        finish(&mut t);
        let kind = row(result(&t));
        assert_eq!(permanents(&t, A), lands + 1 + kind as usize);
        assert_eq!(t.hand_size(A), 2 - kind as usize);
        kind
    });
}

/// "Those cards" are what died this turn, and nothing else in the graveyard.
#[test]
fn revivify() {
    each_kind(0..2, |seed| {
        let mut s = setup_and(
            (&["Hill Giant", "Grizzly Bears"], &["Revivify"]),
            (&[], &["Pyroclasm", "Wrath of God"]),
            &["Serra Angel"],
        );
        seat(&mut s, A, &["Serra Angel"]);
        let mut t = s.start_with(seed);
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Wrath of God", &[]);
        t.resolve_all();
        t.cast(A, "Revivify", &[]);
        finish(&mut t);
        let (natural, result) = rolls(&t)[0];
        assert_eq!(result, natural + 2);
        let high = result >= 15;
        for n in ["Hill Giant", "Grizzly Bears"] {
            assert_eq!((t.lives(n), t.holds(A, n)), (high, !high), "{n}");
        }
        assert!(t.in_graveyard(A, "Serra Angel"));
        high as u32
    });
}

/// They come back, leave again, and come back in the end step; or just the last of that.
#[test]
fn laezels_acrobatics() {
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&["Hill Giant", "Elvish Visionary"], &["Lae'zel's Acrobatics"]),
            (&["Grizzly Bears"], &[]),
        )
        .start_with(seed);
        let hand = t.hand_size(A) - 1;
        t.cast(A, "Lae'zel's Acrobatics", &[]);
        finish(&mut t);
        let high = result(&t) >= 10;
        assert!(!t.lives("Hill Giant") && !t.lives("Elvish Visionary") && t.lives("Grizzly Bears"));
        assert_eq!(
            t.hand_size(A),
            hand + high as usize,
            "the Visionary was here for a moment"
        );
        t.to(Step::End);
        finish(&mut t);
        assert!(t.lives("Hill Giant") && t.lives("Elvish Visionary"));
        assert_eq!(t.hand_size(A), hand + 1 + high as usize);
        high as u32
    });
}

/// The copy can have other targets than the spell.
#[test]
fn wylls_reversal() {
    each_kind(0..2, |seed| {
        let mut t = duel_with(seed, (&["Craw Wurm"], &["Wyll's Reversal"]), (&[], &["Lightning Bolt"]));
        t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
        let bolt = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Wyll's Reversal", &[bolt]);
        t.resolve();
        let (natural, result) = rolls(&t)[0];
        assert_eq!(result, natural + 6);
        while !t.has_priority() || !t.game.stack().is_empty() {
            if t.has_priority() {
                t.resolve();
                continue;
            }
            let at_b = Choice::Target(Target::Player(B));
            let c = if t.options().contains(&Choice::Yes) {
                Choice::Yes
            } else if t.options().contains(&at_b) {
                at_b
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        let high = result >= 15;
        assert_eq!((t.life(A), t.life(B)), (20, if high { 14 } else { 17 }));
        high as u32
    });
}
fn duel_with(seed: u64, a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    setup(a, b).start_with(seed)
}

/// It exiles more cards each turn, and a 20 copies every one of them.
#[test]
fn wizards_spellbook() {
    each_kind(0..3, |seed| {
        let mut s = setup_and(
            (&["Wizard's Spellbook"], &[]),
            (&[], &[]),
            &["Lava Spike", "Divination"],
        );
        seat(&mut s, A, &["Lava Spike", "Divination"]);
        let mut t = s.start_with(seed);
        let card = |t: &Table, n: &str| {
            let yard = &t.game.player(A).graveyard;
            Target::Object(*yard.iter().find(|id| t.game.name(**id) == n).unwrap())
        };
        let spike = card(&t, "Lava Spike");
        t.activate(A, "Wizard's Spellbook", &[spike]);
        finish(&mut t);
        assert_eq!(t.life(A) + t.life(B), 37, "one copy for each result");
        assert!(t.in_exile("Lava Spike"));
        t.go_to_turn(3, Step::PrecombatMain);
        let hand = t.hand_size(A);
        let divination = card(&t, "Divination");
        t.activate(A, "Wizard's Spellbook", &[divination]);
        finish(&mut t);
        let kind = row(rolls(&t)[1].1);
        let spikes = 1 + (kind == 2) as i32;
        assert_eq!(t.life(A) + t.life(B), 40 - 3 * spikes);
        assert_eq!(t.hand_size(A), hand + 2);
        kind
    });
}

#[test]
fn journey_to_the_lost_city() {
    each_kind(0..3, |seed| {
        let mut t = setup_and(
            (&["Journey to the Lost City"], &[]),
            (&[], &[]),
            &["Hill Giant", "Shock"],
        )
        .on_top(A, &["Swamp", "Hill Giant", "Shock", "Hill Giant", "Hill Giant"])
        .start_with(seed);
        t.go_to_turn(3, Step::Upkeep);
        let before = permanents(&t, A);
        finish(&mut t);
        let kind = row(result(&t));
        assert_eq!(t.lives("Journey to the Lost City"), kind != 2);
        match kind {
            0 => assert_eq!((permanents(&t, A), t.lives("Hill Giant")), (before + 1, false)),
            1 => assert_eq!(t.pt("Wolf"), (4, 4)),
            _ => {
                assert_eq!(t.all_on_field("Hill Giant").len(), 2);
                assert_eq!(permanents(&t, A), before + 2);
            }
        }
        kind
    });
}

// ---- Numbers ----

#[test]
fn neverwinter_hydra() {
    let mut t = duel((&[], &["Neverwinter Hydra"]), (&[], &[]));
    t.submit(Choice::Cast(t.in_hand(A, "Neverwinter Hydra")));
    t.submit(Choice::Number(3));
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    finish(&mut t);
    let all = rolls(&t);
    let sum: u32 = all.iter().map(|r| r.1).sum();
    assert_eq!((all.len(), t.pt("Neverwinter Hydra")), (3, (sum as i32, sum as i32)));
}

/// A result of 6 makes both tokens. Each mana from a Treasure is one more die.
#[test]
fn mr_house() {
    let house = "Mr. House, President and CEO";
    each_kind(0..2, |seed| {
        let mut t = duel_with(seed, (&[house], &[]), (&[], &[]));
        t.activate(A, house, &[]);
        finish(&mut t);
        let (robots, treasures) = (t.all_on_field("Robot").len(), t.all_on_field("Treasure").len());
        let r = result(&t);
        assert_eq!((robots, treasures), ((r >= 4) as usize, (r == 6) as usize));
        (r == 6) as u32
    });
}

#[test]
fn mr_house_and_treasures() {
    let house = "Mr. House, President and CEO";
    let mut t = real(&[house, "Strike It Rich", "Mountain"])
        .field(A, &[house, "Mountain", "Mountain", "Mountain"])
        .hand(A, &["Strike It Rich"])
        .start();
    t.cast_and_resolve(A, "Strike It Rich", &[]);
    assert!(
        t.activations(house).is_empty(),
        "two Mountains and a Treasure are three mana"
    );
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, house, &[]);
    t.resolve();
    assert_eq!(rolls(&t).len(), 2, "all of the four mana, with one from the Treasure");
}

/// "Return up to X cards from among cards exiled with this artifact."
#[test]
fn bag_of_devouring() {
    let mut t = duel((&["Bag of Devouring", "Hill Giant", "Mind Stone"], &[]), (&[], &[]));
    let bag = t.activations("Bag of Devouring");
    assert_eq!(bag.len(), 2);
    t.submit(bag[0].clone());
    while !t.has_priority() {
        let giant = Choice::Object(t.on_field("Hill Giant"));
        let c = if t.options().contains(&giant) {
            giant
        } else {
            Choice::AutoPay
        };
        t.submit(c);
    }
    let hand = t.hand_size(A);
    finish(&mut t);
    assert!(t.in_exile("Hill Giant"), "it was sacrificed as a cost");
    assert_eq!(t.hand_size(A), hand + 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let bag = t.activations("Bag of Devouring");
    t.submit(bag[1].clone());
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    assert!(!t.lives("Bag of Devouring"));
    finish(&mut t);
    assert!(t.holds(A, "Hill Giant"), "{:?}", rolls(&t));
}

/// The cost is a roll, and the creature becomes as big as it says.
#[test]
fn clay_golem() {
    let mut t = duel((&["Clay Golem"], &[]), (&["Hill Giant"], &[]));
    let golem = t.activations("Clay Golem");
    t.submit(golem[0].clone());
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    let n = result(&t);
    assert!(n <= 8 && !t.game.stack().is_empty(), "rolled as it is activated");
    t.resolve();
    assert_eq!(counters(&t, "Clay Golem", "+1/+1"), n);
    while !t.has_priority() {
        t.submit(Choice::Target(t.target("Hill Giant")));
    }
    finish(&mut t);
    assert!(!t.lives("Hill Giant"));
}

#[test]
fn vexing_puzzlebox() {
    let mut t = duel((&["Vexing Puzzlebox"], &[]), (&[], &[]));
    assert!(t.activations("Vexing Puzzlebox").is_empty(), "no hundred counters yet");
    let puzzlebox = t.on_field("Vexing Puzzlebox");
    let mana = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == puzzlebox);
    let mana = t.options().iter().find(mana).unwrap().clone();
    t.submit(mana);
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.game.player(A).mana.total(), 1, "a mana ability");
    let n = result(&t);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(counters(&t, "Vexing Puzzlebox", "charge"), n);
}

/// Three rolls give it trample, and each of them a counter.
#[test]
fn the_space_family_goblinson() {
    let name = "The Space Family Goblinson";
    let mut t = duel((&[name], &["Neverwinter Hydra", "Valiant Endeavor"]), (&[], &[]));
    assert!(!t.now(name).has(&Keyword::Trample));
    t.cast(A, "Valiant Endeavor", &[]);
    finish_last(&mut t);
    assert!(!t.lives(name) || (t.pt(name), t.now(name).has(&Keyword::Trample)) == ((3, 3), false));
}

// ---- Changes ----

/// The payment, and one more or less.
#[test]
fn night_shift_of_the_living_dead() {
    let shift = "Night Shift of the Living Dead";
    each_kind(0..2, |seed| {
        let mut t = duel_with(seed, (&[shift, "Luck Bobblehead"], &[]), (&[], &[]));
        let bobble = t.activations("Luck Bobblehead");
        t.submit(bobble.last().unwrap().clone());
        while !t.has_priority() {
            t.submit(Choice::AutoPay);
        }
        t.resolve();
        let DecisionKind::ChangeRoll { rolls: seen, .. } = t.kind().clone() else {
            panic!("{:?}", t.kind())
        };
        if seen[0] != 5 {
            return 0;
        }
        t.submit(Choice::Roll {
            die: 5,
            to: RollTo::Number(6),
        });
        finish(&mut t);
        assert_eq!(rolls(&t), [(5, 6)]);
        assert_eq!(t.life(A), 19);
        assert!(t.lives("Zombie Employee") && t.lives("Treasure"));
        1
    });
}

/// Its own two rolls can't be exchanged with anything, later ones can.
#[test]
fn vedalken_squirrel_whacker() {
    let whacker = "Vedalken Squirrel-Whacker";
    let mut t = duel((&["Luck Bobblehead"], &[whacker]), (&[], &[]));
    t.cast(A, whacker, &[]);
    t.resolve();
    let two = rolls(&t);
    assert_eq!(two.len(), 2);
    let (p, h) = (two[0].1 as i32, two[1].1 as i32);
    assert_eq!(t.pt(whacker), (p, h));
    let bobble = t.activations("Luck Bobblehead");
    t.submit(bobble.last().unwrap().clone());
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve();
    let DecisionKind::ChangeRoll { rolls: seen, .. } = t.kind().clone() else {
        panic!("{:?}", t.kind())
    };
    let power = t.options().iter().find(|c| {
        matches!(
            c,
            Choice::Roll {
                to: RollTo::Power(_),
                ..
            }
        )
    });
    let power = power.unwrap().clone();
    t.submit(power);
    finish(&mut t);
    assert_eq!(rolls(&t)[2].1, p as u32);
    assert_eq!(t.pt(whacker), (seen[0] as i32, h));
}

/// "This creature can't attack those players": who rolled the most, if it wasn't you.
#[test]
fn chaos_dragon() {
    each_kind(0..2, |seed| {
        let mut t = setup((&["Chaos Dragon"], &[]), (&[], &[])).players(3).start_with(seed);
        t.to(Step::BeginCombat);
        finish(&mut t);
        let all: Vec<u32> = rolls(&t).iter().map(|r| r.1).collect();
        assert_eq!(all.len(), 3);
        let most = *all.iter().max().unwrap();
        t.go_to_attackers();
        let can: Vec<Target> = t
            .options()
            .iter()
            .filter_map(|c| match c {
                Choice::Attack { defender, .. } => Some(*defender),
                _ => None,
            })
            .collect();
        let free = |p: usize| all[p] < most;
        let wanted: Vec<Target> = (1..3)
            .filter(|p| free(*p))
            .map(|p| Target::Player(PlayerId(p as u8)))
            .collect();
        assert_eq!(can, wanted, "{all:?}");
        (all[0] == most) as u32
    });
}

/// Five results are stored, and the most frequent one counts.
#[test]
fn centaur_of_attention() {
    let centaur = "Centaur of Attention";
    let mut t = duel((&[], &[centaur]), (&[], &[]));
    t.cast(A, centaur, &[]);
    finish(&mut t);
    let alike = |all: &[u32]| {
        let times = |n: u32| all.iter().filter(|x| **x == n).count() as i32;
        (1..7).map(times).max().unwrap()
    };
    let all: Vec<u32> = rolls(&t).iter().map(|r| r.1).collect();
    assert_eq!(all.len(), 5);
    assert_eq!(t.pt(centaur), (3 + alike(&all), 3 + alike(&all)));
    t.to(Step::BeginCombat);
    t.resolve();
    assert!(!t.has_priority(), "may reroll any of them");
    finish(&mut t);
    let stored: Vec<u32> = t.object(centaur).stored.iter().map(|d| d.1).collect();
    assert_eq!(stored.len(), 5);
    assert_eq!(t.pt(centaur), (3 + alike(&stored), 3 + alike(&stored)));
}

/// "Do this only once each turn", and only cards that are cheaper than the result.
#[test]
fn priority_boarding() {
    each_kind(0..2, |seed| {
        let mut t = setup_and(
            (&["Priority Boarding", "Luck Bobblehead"], &[]),
            (&[], &[]),
            &["Hill Giant"],
        )
        .on_top(A, &["Hill Giant"])
        .start_with(seed);
        let bobble = t.activations("Luck Bobblehead");
        t.submit(bobble.last().unwrap().clone());
        while !t.has_priority() {
            t.submit(Choice::AutoPay);
        }
        finish(&mut t);
        let n = result(&t);
        assert_eq!(t.in_exile("Hill Giant"), n > 4, "{n}");
        assert_eq!(t.castable("Hill Giant"), n > 4);
        (n > 4) as u32
    });
}

#[test]
fn treasure_chest() {
    each_kind(0..4, |seed| {
        let mut t = setup_and((&["Treasure Chest"], &[]), (&[], &[]), &["Sol Ring"])
            .on_top(A, &["Island", "Island", "Island", "Sol Ring"])
            .start_with(seed);
        let hand = t.hand_size(A);
        t.activate(A, "Treasure Chest", &[]);
        t.resolve();
        while !t.has_priority() {
            let ring = t.options().iter().position(|c| match c {
                Choice::Object(id) => t.game.name(*id) == "Sol Ring",
                Choice::Yes => true,
                _ => false,
            });
            t.submit(t.options()[ring.unwrap_or(0)].clone());
        }
        let kind = match result(&t) {
            1 => 0,
            n => row(n) + 1,
        };
        let now = (
            t.life(A),
            t.all_on_field("Treasure").len(),
            t.hand_size(A) - hand,
            t.lives("Sol Ring"),
        );
        let wanted = [
            (17, 0, 0, false),
            (20, 5, 0, false),
            (23, 0, 3, false),
            (20, 0, 0, true),
        ];
        assert_eq!(now, wanted[kind as usize]);
        kind
    });
}
