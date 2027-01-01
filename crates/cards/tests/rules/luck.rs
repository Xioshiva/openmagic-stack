//! Dice and coins together with other rules (705 and 706): rolls that are ignored or changed,
//! flips that nobody wins, and what is gone by the time that they matter.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// What was rolled so far: the numbers on the dice, and the results.
fn rolls(t: &Table) -> Vec<(u32, u32)> {
    let roll = |e: &Event| match e {
        Event::DiceRolled { natural, result, .. } => Some((*natural, *result)),
        _ => None,
    };
    t.log.iter().filter_map(roll).collect()
}
/// Whether each coin so far was won, or came up heads.
fn flips(t: &Table) -> Vec<bool> {
    let flip = |e: &Event| match e {
        Event::CoinFlipped { won, .. } => Some(*won),
        _ => None,
    };
    t.log.iter().filter_map(flip).collect()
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
/// Casts a spell with {X} in its cost.
fn cast_for(t: &mut Table, p: PlayerId, name: &str, x: u32, target: Option<Target>) {
    t.give_priority(p);
    let card = t.in_hand(p, name);
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => Choice::Target(target.unwrap()),
            "pay_mana" => Choice::AutoPay,
            other => panic!("{other}"),
        };
        t.submit(c);
    }
}

// ---- Dice ----

/// Two spells in response to each other: both times that player is dealt the damage, wherever
/// the Aura is by then.
#[test]
fn maddening_hex_and_two_spells() {
    let mut t = setup((&[], &["Maddening Hex"]), (&[], &["Shock", "Shock"]))
        .players(3)
        .start();
    t.cast_and_resolve(A, "Maddening Hex", &[Target::Player(B)]);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    let sum: u32 = rolls(&t).iter().map(|r| r.1).sum();
    assert_eq!(rolls(&t).len(), 2);
    assert_eq!([A, B, C].map(|p| t.life(p)), [16, 20 - sum as i32, 20]);
}

/// "If Maddening Hex is attached to your only opponent, it stays attached to that player."
#[test]
fn maddening_hex_and_one_opponent() {
    let mut t = duel((&[], &["Maddening Hex"]), (&[], &["Shock", "Shock"]));
    t.cast_and_resolve(A, "Maddening Hex", &[Target::Player(B)]);
    for n in 1..3 {
        t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
        let sum: u32 = rolls(&t).iter().map(|r| r.1).sum();
        assert_eq!((rolls(&t).len(), t.life(B)), (n, 20 - sum as i32));
    }
}

/// Each of these abilities adds a die, and the lowest ones were never rolled (rule 706.6): they
/// trigger nothing. The dice of an opponent don't change.
#[test]
fn several_extra_dice() {
    let play = |seed: u64, field: &[&str], other: &[&str]| {
        let mut t = setup((field, &[]), (other, &[])).start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&["Hoarding Ogre"]);
        t.resolve_all();
        let all = rolls(&t);
        assert_eq!(all.len(), 1, "{all:?}");
        let made = [1, 2, 3][(all[0].1 / 10) as usize];
        assert_eq!(t.all_on_field("Treasure").len(), made);
        (t, all[0].1)
    };
    let lucky = [
        "Hoarding Ogre",
        "Barbarian Class",
        "Pixie Guide",
        "Wyll, Blade of Frontiers",
        "Complaints Clerk",
    ];
    let (mut low, mut usual) = (0, 0);
    for seed in 0..40 {
        let (t, result) = play(seed, &lucky, &[]);
        assert_eq!(counters(&t, "Wyll, Blade of Frontiers", "+1/+1"), 1);
        assert_eq!(t.all_on_field("Clown Robot").len(), usize::from(result == 1));
        low += u32::from(result < 10);
        let (_, result) = play(seed, &["Hoarding Ogre"], &["Pixie Guide", "Pixie Guide"]);
        usual += u32::from(result < 10);
    }
    assert!(low < 6 && usual > 10, "{low} {usual}");
}

/// Dice that are ignored don't count, and several at once can include the third.
#[test]
fn the_third_die_each_turn() {
    let dino = "Resolute Veggiesaur";
    let ogres = ["Hoarding Ogre"; 4];
    let mut field = vec![dino, "Pixie Guide"];
    field.extend(ogres);
    let mut t = duel((&field, &[]), (&[], &[]));
    t.go_to_attackers();
    for ogre in t.all_on_field("Hoarding Ogre") {
        t.submit(Choice::Attack {
            attacker: ogre,
            defender: Target::Player(B),
        });
    }
    t.submit(Choice::Done);
    if t.asked() == "order_triggers" {
        t.whatever();
    }
    for n in 1..=4 {
        t.until(|t| rolls(t).len() == n && t.has_priority());
        if n == 3 {
            assert_eq!(t.game.stack().len(), 2, "one more ogre, and the counter");
        }
    }
    t.resolve_all();
    assert_eq!(counters(&t, dino, "+1/+1"), 1);

    let mut t = duel((&[dino], &["Clown Car"]), (&[], &[]));
    cast_for(&mut t, A, "Clown Car", 5, None);
    t.resolve_all();
    let odd = rolls(&t).iter().filter(|r| r.1 % 2 == 1).count();
    assert_eq!(rolls(&t).len(), 5);
    assert_eq!(t.all_on_field("Clown Robot").len(), odd);
    assert_eq!(counters(&t, "Clown Car", "+1/+1"), 5 - odd as u32);
    assert_eq!(counters(&t, dino, "+1/+1"), 1);
}

/// Only the two dice that count give something. A result that was changed to 7 gives nothing,
/// but two of them are doubles (rulings).
#[test]
fn celebr_8000() {
    let name = "Celebr-8000";
    let check = |t: &Table| {
        let all = rolls(t);
        assert_eq!(all.len(), 2, "{all:?}");
        let these = |n: u32| all.iter().filter(|r| r.1 == n).count() as i32;
        assert_eq!(t.pt(name), (3 + these(1), 3 + these(1)), "{all:?}");
        for (n, k) in [
            (2, Keyword::Menace),
            (3, Keyword::Vigilance),
            (4, Keyword::Lifelink),
            (5, Keyword::Flying),
            (6, Keyword::Indestructible),
        ] {
            assert_eq!(t.now(name).has(&k), these(n) > 0, "{all:?} {n}");
        }
        assert_eq!(t.now(name).has(&Keyword::DoubleStrike), all[0].1 == all[1].1);
        all[0].1 == all[1].1
    };
    each_kind(0..2, |seed| {
        let mut t = setup((&[name, "Pixie Guide"], &[]), (&[], &[])).start_with(seed);
        t.to(Step::BeginCombat);
        t.resolve_all();
        check(&t) as u32
    });
    // One more on the lower die makes doubles.
    each_kind(0..7, |seed| {
        let mut t = setup_and((&[name], &["Xenosquirrels"]), (&[], &[]), &[]).start_with(seed);
        t.cast_and_resolve(A, "Xenosquirrels", &[]);
        t.to(Step::BeginCombat);
        t.resolve();
        assert_eq!(t.asked(), "change_roll");
        let mut seen: Vec<u32> = match t.kind() {
            DecisionKind::ChangeRoll { rolls, .. } => rolls.clone(),
            _ => unreachable!(),
        };
        seen.sort();
        let more = |t: &mut Table, die: u32| {
            t.submit(Choice::Roll {
                die,
                to: RollTo::Number(die + 1),
            });
            while !t.has_priority() && t.asked() != "change_roll" {
                t.whatever();
            }
        };
        let twice = seen[0] == 6 && seen[1] == 6;
        if seen[0] + 1 == seen[1] || twice {
            let die = seen[0];
            more(&mut t, die);
        }
        if twice {
            more(&mut t, 6);
            assert_eq!(rolls(&t), [(6, 7), (6, 7)]);
        }
        while !t.has_priority() {
            t.submit(Choice::Done);
        }
        let doubles = check(&t);
        match twice {
            true => 0,
            false if seen[0] + 1 == seen[1] => {
                assert!(doubles);
                seen[1]
            }
            false => 1,
        }
    });
}

/// "Whenever you roll a die's highest natural result": the number on the die, whatever the
/// result became. The scry comes first.
#[test]
fn netherese_puzzle_ward() {
    let name = "Netherese Puzzle-Ward";
    each_kind(0..4, |seed| {
        let mut t = setup((&[name], &["Xenosquirrels"]), (&[], &[])).start_with(seed);
        t.cast_and_resolve(A, "Xenosquirrels", &[]);
        t.go_to_turn(3, Step::Upkeep);
        let hand = t.hand_size(A);
        t.resolve();
        assert_eq!(t.asked(), "change_roll");
        let DecisionKind::ChangeRoll { rolls, .. } = t.kind() else {
            unreachable!()
        };
        let natural = rolls[0];
        let to = if natural == 4 { 3 } else { natural + 1 };
        t.submit(Choice::Roll {
            die: natural,
            to: RollTo::Number(to),
        });
        assert_eq!(t.hand_size(A), hand);
        assert_ne!(t.asked(), "priority", "the scry is part of it");
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), hand + usize::from(natural == 4));
        natural - 1
    });
}

/// The spell's mana value has the X that it had on the stack. The card can be cast as long as it
/// is in exile, and only a 15 or more makes that free.
#[test]
fn gales_redirection() {
    each_kind(0..2, |seed| {
        let mut t = setup((&["Prodigal Sorcerer"], &["Gale's Redirection"]), (&[], &["Blaze"])).start_with(seed);
        t.go_to_turn(2, Step::PrecombatMain);
        cast_for(&mut t, B, "Blaze", 4, Some(Target::Player(A)));
        let blaze = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(A, "Gale's Redirection", &[blaze]);
        let (natural, result) = rolls(&t)[0];
        assert_eq!((result, t.life(A)), (natural + 5, 20));
        assert!(t.in_exile("Blaze"));
        t.go_to_turn(5, Step::PrecombatMain);
        cast_from_anywhere(&mut t, "Blaze");
        let mut paid = false;
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_x" => t.options().iter().find(|c| **c == Choice::Number(3)).unwrap().clone(),
                "choose_target" => at(B),
                _ => {
                    paid = true;
                    Choice::AutoPay
                }
            };
            t.submit(c);
        }
        t.resolve_all();
        assert_eq!(paid, result < 15);
        assert_eq!(t.life(B), if paid { 17 } else { 20 });
        u32::from(paid)
    });
}

/// Damage to several creatures at once is one trigger, and all of it counts.
#[test]
fn sword_of_hours() {
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&["Sword of Hours", "Craw Wurm"], &[]),
            (&["Hill Giant", "Serra Angel"], &[]),
        )
        .start_with(seed);
        let wurm = t.target("Craw Wurm");
        t.activate(A, "Sword of Hours", &[wurm]);
        t.resolve_all();
        t.attack(&["Craw Wurm"]);
        t.resolve_all();
        assert_eq!(counters(&t, "Craw Wurm", "+1/+1"), 1);
        t.block(&[("Hill Giant", "Craw Wurm")]);
        t.to(Step::EndCombat);
        assert_eq!(rolls(&t).len(), 1);
        let double = rolls(&t)[0].1 > 7;
        assert_eq!(counters(&t, "Craw Wurm", "+1/+1"), 1 + u32::from(double));
        // Two blockers: seven damage in two parts.
        t.go_to_turn(3, Step::BeginCombat);
        t.attack(&["Craw Wurm"]);
        t.resolve_all();
        let wurm = t.on_field("Craw Wurm");
        t.go_to_blockers();
        for b in t.all_on_field("Serra Angel") {
            t.submit(Choice::Block {
                blocker: b,
                attacker: wurm,
            });
        }
        t.to(Step::EndCombat);
        assert_eq!(rolls(&t).len(), 2);
        u32::from(double)
    });
}

/// Until the end of your next turn, not of this one.
#[test]
fn power_of_persuasion() {
    each_kind(0..4, |seed| {
        let mut t = setup((&[], &["Power of Persuasion"]), (&["Hill Giant"], &[])).start_with(seed);
        let giant = t.target("Hill Giant");
        t.cast(A, "Power of Persuasion", &[giant]);
        t.resolve();
        let result = rolls(&t)[0].1;
        if result < 10 {
            assert!(t.holds(B, "Hill Giant"));
            return 0;
        }
        if result < 20 {
            assert_eq!(t.asked_player(), B, "its owner's choice");
            let top = seed % 2 == 0;
            t.submit(if top { Choice::Yes } else { Choice::No });
            t.go_to_turn(2, Step::Draw);
            assert_eq!(t.holds(B, "Hill Giant"), top);
            return 1 + u32::from(top);
        }
        t.go_to_turn(3, Step::End);
        assert_eq!(t.now("Hill Giant").controller, A);
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(t.now("Hill Giant").controller, B);
        3
    });
}

/// Each time that Delina rolls again there is one more token. They aren't legendary, they were
/// not declared as attackers, and they are exiled at the end of combat.
#[test]
fn delina() {
    let name = "Delina, Wild Mage";
    each_kind(0..3, |seed| {
        let mut t = setup((&[name, "Hoarding Ogre", "Wyll, Blade of Frontiers"], &[]), (&[], &[])).start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&[name]);
        let ogre = t.target("Hoarding Ogre");
        t.submit(Choice::Target(ogre));
        finish(&mut t, true);
        let all = rolls(&t);
        let made = t.all_on_field("Hoarding Ogre").len() - 1;
        assert_eq!(made, all.len(), "{all:?}");
        assert!(t.all_on_field("Treasure").is_empty(), "nothing was declared");
        let wyll = counters(&t, "Wyll, Blade of Frontiers", "+1/+1");
        assert_eq!(wyll as usize, all.len(), "each time it rolls one or more dice");
        assert!(all.iter().rev().skip(1).all(|r| r.1 >= 15) && all.last().unwrap().1 < 15);
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), 20 - 3 - 3 * made as i32);
        t.resolve_all();
        assert_eq!(t.all_on_field("Hoarding Ogre").len(), 1);
        made as u32 - 1
    });
}

/// The rolls hurt it, and that makes a Dragon that is sacrificed once it deals damage.
#[test]
fn vrondiss() {
    let name = "Vrondiss, Rage of Ancients";
    let mut t = duel((&[name, "Hoarding Ogre"], &[]), (&[], &[]));
    t.to(Step::BeginCombat);
    t.attack(&["Hoarding Ogre"]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Dragon Spirit").len(), 1);
    assert_eq!(t.object(name).damage, 1);
    t.go_to_turn(3, Step::BeginCombat);
    t.attack(&["Dragon Spirit"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20 - 3 - 5);
    assert!(!t.lives("Dragon Spirit"));
}

/// "When you do": the targets are chosen once the result is known.
#[test]
fn ancient_bronze_dragon() {
    let name = "Ancient Bronze Dragon";
    let mut t = duel((&[name, "Grizzly Bears"], &[]), (&["Hill Giant"], &[]));
    t.to(Step::BeginCombat);
    t.attack(&[name]);
    t.until(|t| !rolls(t).is_empty());
    assert_eq!(t.asked(), "choose_target");
    choose(&mut t, "Grizzly Bears");
    choose(&mut t, name);
    while !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    let result = rolls(&t)[0].1;
    assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), result);
    assert_eq!(counters(&t, name, "+1/+1"), result);
}

/// Its controller sees all the dice that are left, and says which one never happened.
#[test]
fn bamboozling_beeble() {
    let name = "Bamboozling Beeble";
    let mut asked = 0;
    for seed in 0..10 {
        let mut t = setup((&["Hoarding Ogre", "Pixie Guide"], &[]), (&[name], &[])).start_with(seed);
        t.give_priority(B);
        t.activate(B, name, &[Target::Player(A)]);
        t.resolve_all();
        t.attack(&["Hoarding Ogre"]);
        t.resolve();
        if t.asked() == "change_roll" {
            assert_eq!(t.asked_player(), B);
            let DecisionKind::ChangeRoll { rolls: seen, .. } = t.kind() else {
                unreachable!()
            };
            assert_eq!(seen.len(), 2);
            let (high, low) = (*seen.iter().max().unwrap(), *seen.iter().min().unwrap());
            t.submit(Choice::Roll {
                die: high,
                to: RollTo::Ignored,
            });
            assert_eq!(rolls(&t), [(low, low)]);
            asked += 1;
        }
        assert_eq!(rolls(&t).len(), 1);
    }
    assert!(asked > 5);
}

// ---- Coins ----

/// Two of them flip four coins and ignore three. Those of an opponent don't help.
#[test]
fn two_thumbs() {
    let lost = |field: &[&str], other: &[&str]| {
        let mut lost = 0;
        for seed in 0..48 {
            let mut t = setup_and((field, &["Stitch in Time"]), (other, &[]), &[]).start_with(seed);
            t.cast_and_resolve(A, "Stitch in Time", &[]);
            t.whatever();
            assert_eq!(flips(&t).len(), 1);
            lost += u32::from(!flips(&t)[0]);
            t.go_to_turn(2, Step::Upkeep);
            assert_eq!(t.player_to_act(), if flips(&t)[0] { A } else { B });
        }
        lost
    };
    let two = lost(&["Mirror Gallery", "Krark's Thumb", "Krark's Thumb"], &[]);
    let one = lost(&["Krark's Thumb"], &[]);
    let none = lost(&[], &["Krark's Thumb"]);
    assert!(two < one && one < none, "{two} {one} {none}");
    assert!(two <= 6 && none >= 16, "{two} {one} {none}");
}

/// All the coins that are flipped at the same time are seen before one of each
/// pair is ignored.
#[test]
fn a_thumb_and_three_coins() {
    let mut mixed = 0;
    for seed in 0..12 {
        let mut t = setup((&["Goblin Traprunner", "Krark's Thumb"], &[]), (&[], &[])).start_with(seed);
        t.attack(&["Goblin Traprunner"]);
        t.pass();
        t.pass();
        let mut before: Vec<CoinsSeen> = vec![];
        while let DecisionKind::Choose { flips: seen, .. } = t.kind().clone() {
            assert!(flips(&t).is_empty() && !seen.is_empty() && seen.len() <= 3);
            assert!(seen.iter().all(|c| c.coins == 2) && seen[0].good == 1);
            assert!(before.is_empty() || before.ends_with(&seen), "{before:?} {seen:?}");
            let all = seen.iter().filter(|c| c.good == 1).count();
            mixed += all;
            before = seen;
            t.submit(Choice::Word("win".into()));
        }
        let won = flips(&t).iter().filter(|w| **w).count();
        assert_eq!(flips(&t).len(), 3);
        assert_eq!(t.all_on_field("Goblin").len(), won);
    }
    assert!(mixed > 6, "{mixed}");
}

/// "Until you lose a flip" with coins that are sure: only the first of them is.
#[test]
fn edgar_and_flipping_until_you_lose() {
    let mut kinds = [0; 2];
    for seed in 0..12 {
        let mut t = setup((&["Edgar, King of Figaro", "Zndrsplt, Eye of Wisdom"], &[]), (&[], &[])).start_with(seed);
        t.to(Step::BeginCombat);
        let hand = t.hand_size(A);
        t.resolve_all();
        let all = flips(&t);
        assert!(all[0] && !all.last().unwrap(), "{all:?}");
        assert_eq!(t.hand_size(A), hand + all.len() - 1);
        kinds[usize::from(all.len() > 2)] += 1;
    }
    assert!(kinds.iter().all(|k| *k > 0), "{kinds:?}");
}

/// Rule 705.3: "you win those flips" also makes a player win flips that nobody could win.
#[test]
fn edgar_and_heads_or_tails() {
    for edgar in [true, false] {
        let mut field = vec!["Two-Headed Giant", "Chance Encounter"];
        if edgar {
            field.push("Edgar, King of Figaro");
        }
        let mut t = duel((&field, &[]), (&[], &[]));
        t.to(Step::BeginCombat);
        t.attack(&["Two-Headed Giant"]);
        t.resolve_all();
        assert_eq!(flips(&t).len(), 2);
        let luck = counters(&t, "Chance Encounter", "luck");
        assert_eq!(luck, if edgar { 2 } else { 0 });
        if edgar {
            assert!(t.now("Two-Headed Giant").has(&Keyword::DoubleStrike));
        }
    }
}

/// "Whenever a player wins a coin flip" counts flips of an opponent, "whenever you win" doesn't,
/// and an opponent who loses one doesn't make you win.
#[test]
fn who_wins_a_flip() {
    let okaun = "Okaun, Eye of Chaos";
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&[okaun, "Zndrsplt, Eye of Wisdom", "Chance Encounter"], &["Shrink"]),
            (&[], &["Stitch in Time"]),
        )
        .start_with(seed);
        t.go_to_turn(2, Step::PrecombatMain);
        let (hand, luck) = (t.hand_size(A), counters(&t, "Chance Encounter", "luck"));
        let target = t.target(okaun);
        t.cast_and_resolve(A, "Shrink", &[target]);
        assert_eq!(t.pt(okaun), (-2, 3));
        t.cast_and_resolve(B, "Stitch in Time", &[]);
        let won = flips(&t).last().copied().unwrap();
        assert_eq!(t.hand_size(A), hand - 1 + usize::from(won));
        // Doubling a power below 0 makes it lower.
        assert_eq!(t.pt(okaun), if won { (-4, 6) } else { (-2, 3) });
        assert_eq!(counters(&t, "Chance Encounter", "luck"), luck);
        u32::from(won)
    });
}

/// If the spell was countered, the copy is still made, and the card isn't returned.
#[test]
fn krark_and_a_countered_spell() {
    let name = "Krark, the Thumbless";
    each_kind(0..4, |seed| {
        let answer = seed % 2 == 0;
        let mut t = setup((&[name], &["Lightning Bolt"]), (&[], &["Counterspell"])).start_with(seed);
        t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
        assert_eq!(t.game.stack().len(), 2);
        if answer {
            let bolt = Target::Object(t.game.stack()[0].id);
            t.cast(B, "Counterspell", &[bolt]);
            t.resolve();
        }
        finish(&mut t, false);
        let won = flips(&t)[0];
        let hits = i32::from(won) + i32::from(won && !answer);
        assert_eq!(t.life(B), 20 - 3 * hits);
        assert_eq!(t.holds(A, "Lightning Bolt"), !won && !answer);
        assert_eq!(t.in_graveyard(A, "Lightning Bolt"), won || answer);
        u32::from(won) * 2 + u32::from(answer)
    });
}

/// The copy has the same X. A card cast with flashback is exiled instead of being returned.
#[test]
fn krark_and_other_spells() {
    let name = "Krark, the Thumbless";
    each_kind(0..2, |seed| {
        let mut s = setup_and((&[name], &["Blaze"]), (&[], &[]), &["Firebolt"]);
        s.seat(A).graveyard = vec!["Firebolt".into()];
        let mut t = s.start_with(seed);
        cast_for(&mut t, A, "Blaze", 3, Some(Target::Player(B)));
        finish(&mut t, false);
        let won = flips(&t)[0];
        assert_eq!(t.life(B), if won { 14 } else { 20 });
        assert_eq!(t.holds(A, "Blaze"), !won);
        t.go_to_turn(3, Step::PrecombatMain);
        t.cast_by_at(A, "Firebolt", "flashback", &[Target::Player(B)]);
        finish(&mut t, false);
        assert!(t.in_exile("Firebolt") && !t.holds(A, "Firebolt"));
        u32::from(won)
    });
}

/// The creature that entered can be gone: what it was is copied.
#[test]
fn mirror_march() {
    each_kind(0..3, |seed| {
        let mut t = setup((&["Mirror March"], &["Hill Giant"]), (&[], &["Murder"])).start_with(seed);
        t.cast(A, "Hill Giant", &[]);
        t.resolve();
        let giant = t.target("Hill Giant");
        t.cast(B, "Murder", &[giant]);
        t.resolve_all();
        let all = flips(&t);
        assert!(!all.last().unwrap());
        assert_eq!(t.all_on_field("Hill Giant").len(), all.len() - 1);
        for one in t.all_on_field("Hill Giant") {
            assert!(t.game.characteristics(one).unwrap().has(&Keyword::Haste));
        }
        t.go_to_turn(2, Step::Upkeep);
        assert!(!t.lives("Hill Giant"));
        all.len() as u32 - 1
    });
}

/// Only the second spell. The reflexive trigger for a lost flip has a target then.
#[test]
fn breeches() {
    let name = "Breeches, the Blastmaker";
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&[name, "Ornithopter"], &["Shock", "Divination", "Shock"]),
            (&["Hill Giant"], &[]),
        )
        .start_with(seed);
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        assert!(t.lives("Ornithopter") && t.life(B) == 18);
        let hand = t.hand_size(A);
        t.cast(A, "Divination", &[]);
        t.resolve();
        t.yes();
        while t.asked() != "choose_target" && !t.has_priority() {
            t.whatever();
        }
        assert!(!t.lives("Ornithopter"));
        let won = flips(&t)[0];
        if t.asked() == "choose_target" {
            choose(&mut t, "Hill Giant");
        }
        finish(&mut t, true);
        assert_eq!(t.lives("Hill Giant"), won, "three damage");
        assert_eq!(t.hand_size(A), hand - 1 + if won { 4 } else { 2 });
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        assert_eq!((flips(&t).len(), t.life(B)), (1, 16));
        u32::from(won)
    });
}

/// "The next time that creature would deal combat damage": only the first of two strikes.
#[test]
fn impulsive_maneuvers() {
    each_kind(0..4, |seed| {
        let mut t = setup((&["Impulsive Maneuvers", "Fencing Ace", "Craw Wurm"], &[]), (&[], &[])).start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&["Fencing Ace", "Craw Wurm"]);
        t.resolve_all();
        let hit = |to: &Table, name: &str| -> Vec<u32> {
            let of = to.on_field(name);
            to.damage_by(of).iter().map(|d| d.1).collect()
        };
        t.to(Step::EndCombat);
        assert_eq!(flips(&t).len(), 2, "one for each creature");
        let ace: u32 = hit(&t, "Fencing Ace").iter().sum();
        let wurm: u32 = hit(&t, "Craw Wurm").iter().sum();
        assert!([1, 3].contains(&ace) && [0, 12].contains(&wurm), "{ace} {wurm}");
        u32::from(ace == 3) + 2 * u32::from(wurm == 12)
    });
}

/// A spell on the stack is a source too.
#[test]
fn desperate_gambit() {
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&["Prodigal Sorcerer"], &["Desperate Gambit", "Shock", "Shock"]),
            (&[], &[]),
        )
        .start_with(seed);
        t.cast(A, "Shock", &[Target::Player(B)]);
        t.cast(A, "Desperate Gambit", &[]);
        t.resolve();
        choose(&mut t, "Shock");
        t.resolve_all();
        let won = flips(&t)[0];
        assert_eq!(t.life(B), if won { 16 } else { 20 });
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        assert_eq!(t.life(B), if won { 14 } else { 18 });
        u32::from(won)
    });
}

/// Every player's own coin, and nobody wins or loses these flips.
#[test]
fn goblin_assassin() {
    let mut seen = [0; 2];
    for seed in 0..10 {
        let mut t = setup(
            (&["Chance Encounter", "Hill Giant"], &["Goblin Assassin"]),
            (&["Grizzly Bears"], &[]),
        )
        .players(3)
        .start_with(seed);
        t.cast(A, "Goblin Assassin", &[]);
        t.resolve();
        t.resolve();
        let all = flips(&t);
        assert_eq!(all.len(), 3);
        if !all[0] {
            choose(&mut t, "Hill Giant");
        }
        t.resolve_all();
        assert_eq!(t.lives("Hill Giant"), all[0]);
        assert!(t.lives("Goblin Assassin"));
        assert_eq!([B, C].map(|p| mine(&t, p, "Grizzly Bears") == 1), all[1..]);
        assert_eq!(counters(&t, "Chance Encounter", "luck"), 0);
        seen[usize::from(all[1])] += 1;
    }
    assert!(seen.iter().all(|n| *n > 0));
}

/// "If this permanent is on the battlefield": activated twice, there is only one flip.
#[test]
fn frenetic_sliver() {
    each_kind(0..2, |seed| {
        let mut t = setup((&["Frenetic Sliver"], &[]), (&[], &[])).start_with(seed);
        t.activate(A, "Frenetic Sliver", &[]);
        t.activate(A, "Frenetic Sliver", &[]);
        t.resolve_all();
        assert_eq!(flips(&t).len(), 1);
        let won = flips(&t)[0];
        assert!(!t.lives("Frenetic Sliver"));
        assert_eq!(t.in_graveyard(A, "Frenetic Sliver"), !won);
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.lives("Frenetic Sliver"), won);
        u32::from(won)
    });
}

/// Without that condition there are two flips, but it can't be sacrificed once it is phased out.
#[test]
fn frenetic_efreet() {
    each_kind(0..4, |seed| {
        let name = "Frenetic Efreet";
        let mut t = setup((&[name], &[]), (&[], &[])).start_with(seed);
        t.activate(A, name, &[]);
        t.activate(A, name, &[]);
        t.resolve_all();
        let all = flips(&t);
        assert_eq!(all.len(), 2);
        assert_eq!(t.in_graveyard(A, name), !all[0], "{all:?}");
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.lives(name), all[0], "{all:?}");
        u32::from(all[0]) * 2 + u32::from(all[1])
    });
}

/// It can't be sacrificed any more, but the cards are drawn (ruling).
#[test]
fn sorcerers_strongbox() {
    let name = "Sorcerer's Strongbox";
    each_kind(0..4, |seed| {
        let gone = seed % 2 == 0;
        let mut t = setup((&[name], &[]), (&[], &["Shatter"])).start_with(seed);
        let hand = t.hand_size(A);
        t.activate(A, name, &[]);
        if gone {
            let target = t.target(name);
            t.cast(B, "Shatter", &[target]);
        }
        t.resolve_all();
        let won = flips(&t)[0];
        assert_eq!(t.lives(name), !gone && !won);
        assert_eq!(t.hand_size(A), hand + if won { 3 } else { 0 });
        u32::from(won) * 2 + u32::from(gone)
    });
}

/// The flip is at the end of combat, and an opponent keeps it for good.
#[test]
fn fickle_efreet() {
    let name = "Fickle Efreet";
    each_kind(0..2, |seed| {
        let mut t = setup((&[name], &[]), (&[], &[])).players(3).start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&[name]);
        t.resolve_all();
        assert!(flips(&t).is_empty());
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), 15);
        finish(&mut t, true);
        let won = flips(&t)[0];
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.now(name).controller == A, won);
        u32::from(won)
    });
}

/// All of the combat damage of that time is dealt to you.
#[test]
fn goblin_psychopath() {
    let name = "Goblin Psychopath";
    each_kind(0..2, |seed| {
        let mut t = setup((&[name], &[]), (&["Hill Giant", "Grizzly Bears"], &[])).start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&[name]);
        t.resolve_all();
        t.block(&[("Hill Giant", name), ("Grizzly Bears", name)]);
        t.to(Step::EndCombat);
        let won = flips(&t)[0];
        assert_eq!(t.life(A), if won { 20 } else { 15 });
        assert_eq!(t.lives("Hill Giant") && t.lives("Grizzly Bears"), !won);
        u32::from(won)
    });
}

/// Damage from two blockers at the same time is one trigger. When that damage kills it, both
/// abilities still flip a coin.
#[test]
fn volatile_rig() {
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&["Volatile Rig"], &[]),
            (&["Hill Giant", "Grizzly Bears", "Craw Wurm"], &[]),
        )
        .start_with(seed);
        t.to(Step::BeginCombat);
        t.attack(&["Volatile Rig"]);
        t.block(&[("Hill Giant", "Volatile Rig"), ("Grizzly Bears", "Volatile Rig")]);
        t.to(Step::EndCombat);
        assert!(!t.lives("Volatile Rig"));
        let all = flips(&t);
        assert_eq!(all.len(), 2);
        // One of the two orders; they are the same for everything else.
        let boom = !t.lives("Craw Wurm");
        assert_eq!((t.life(A), t.life(B)), if boom { (16, 16) } else { (20, 20) });
        assert!(all.contains(&!boom));
        u32::from(boom)
    });
}

/// Control of a permanent spell means control of what it becomes; otherwise it is countered.
#[test]
fn invert_polarity() {
    each_kind(0..4, |seed| {
        let creature = seed % 2 == 0;
        let spell = if creature { "Hill Giant" } else { "Shock" };
        let mut t = setup((&[], &["Invert Polarity"]), (&[], &["Hill Giant", "Shock"])).start_with(seed);
        t.go_to_turn(2, Step::PrecombatMain);
        let targets = [Target::Player(A)];
        t.cast(B, spell, if creature { &[] } else { &targets });
        let on_stack = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Invert Polarity", &[on_stack]);
        t.resolve();
        let won = flips(&t)[0];
        while !t.has_priority() {
            let to_b = at(B);
            let c = if t.options().contains(&to_b) {
                to_b
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        t.resolve_all();
        match creature {
            true if won => assert_eq!(t.now(spell).controller, A),
            true => assert!(t.in_graveyard(B, spell)),
            false => assert_eq!((t.life(A), t.life(B)), (20, if won { 18 } else { 20 })),
        }
        u32::from(won) * 2 + u32::from(creature)
    });
}

/// "That player flips a coin": the coins of the player who cast the spell.
#[test]
fn planar_chaos() {
    each_kind(0..2, |seed| {
        let mut t = setup(
            (&["Planar Chaos", "Chance Encounter"], &[]),
            (&["Krark's Thumb"], &["Shock"]),
        )
        .start_with(seed);
        t.cast(B, "Shock", &[Target::Player(A)]);
        t.resolve();
        let asked = !t.has_priority();
        if asked {
            assert_eq!(t.asked_player(), B);
            t.submit(Choice::Word("win".into()));
        }
        t.resolve_all();
        assert_eq!(t.life(A), if flips(&t)[0] { 18 } else { 20 });
        assert_eq!(counters(&t, "Chance Encounter", "luck"), 0);
        u32::from(asked)
    });
}

/// Five coins that nobody calls, and an extra turn for each head.
#[test]
fn ral_zarek() {
    let name = "Ral Zarek";
    each_kind(1..4, |seed| {
        let mut t = setup((&[name, "Chance Encounter"], &[]), (&[], &[])).start_with(seed);
        for turn in [1, 3, 5] {
            t.go_to_turn(turn, Step::PrecombatMain);
            let up = t.activations(name)[0].clone();
            t.submit(up);
            finish(&mut t, true);
        }
        t.go_to_turn(7, Step::PrecombatMain);
        assert_eq!(counters(&t, name, "loyalty"), 7);
        let last = t.activations(name).last().unwrap().clone();
        t.submit(last);
        t.resolve_all();
        let heads = flips(&t).iter().filter(|h| **h).count() as u32;
        assert_eq!((flips(&t).len(), counters(&t, "Chance Encounter", "luck")), (5, 0));
        for turn in 8..8 + heads {
            t.go_to_turn(turn, Step::Upkeep);
            assert_eq!(t.player_to_act(), A);
        }
        t.go_to_turn(8 + heads, Step::Upkeep);
        assert_eq!(t.player_to_act(), B);
        heads
    });
}

/// The card is one of all those exiled with it, although it isn't there any more.
#[test]
fn negative_zone_portal() {
    let name = "Negative Zone Portal";
    each_kind(0..2, |seed| {
        let mut s = setup_and((&[name], &[]), (&[], &[]), &["Hill Giant"]);
        s.seat(B).graveyard = vec!["Hill Giant".into(); 4];
        let mut t = s.library_size(A, 30).library_size(B, 30).start_with(seed);
        for turn in [1, 3, 5, 7] {
            t.go_to_turn(turn, Step::PrecombatMain);
            let giant = dead(&t, B, "Hill Giant");
            t.activate(A, name, &[giant]);
            t.resolve_all();
        }
        t.go_to_turn(9, Step::Upkeep);
        t.resolve_all();
        let won = flips(&t)[0];
        assert_eq!((t.lives(name), t.holds(B, "Hill Giant")), (won, !won));
        u32::from(won)
    });
}
