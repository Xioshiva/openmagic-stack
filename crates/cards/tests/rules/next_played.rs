//! Cards about untapping, unspent mana, damage by several creatures at once,
//! damage that is divided, and cards of other players.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const LANDS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

fn tapped_lands(t: &Table, p: PlayerId) -> usize {
    let of = |n: &&str| {
        let all = t.all_on_field(n).into_iter();
        all.filter(|id| t.game.controller(*id) == Some(p) && t.game.object(*id).unwrap().tapped)
            .count()
    };
    LANDS.iter().map(of).sum()
}

fn tap_for(t: &mut Table, land: &str, n: usize) {
    for _ in 0..n {
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == land);
        let one = t
            .options()
            .iter()
            .find(of)
            .unwrap_or_else(|| panic!("{land}: {:?}", t.options()))
            .clone();
        t.submit(one);
    }
}

/// A share of divided damage.
fn share(t: &mut Table, n: u32) {
    assert_eq!(t.asked(), "divide");
    t.submit(Choice::Number(n));
}

/// Answers for a spell that is being cast: X, then targets, then shares.
fn aim(t: &mut Table, x: u32, targets: &[Target], shares: &[u32]) {
    let (mut targets, mut shares) = (targets.iter(), shares.iter());
    loop {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => targets.next().map_or(Choice::Done, |x| Choice::Target(*x)),
            "divide" => Choice::Number(*shares.next().unwrap()),
            "pay_mana" => Choice::AutoPay,
            _ => return,
        };
        t.submit(c);
    }
}

/// One land each time, and everything while the Orb is tapped.
#[test]
fn winter_orb() {
    let mut t = duel(
        (&["Winter Orb"], &["Craw Wurm"]),
        (&["Icy Manipulator"], &["Craw Wurm"]),
    );
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    assert_eq!(tapped_lands(&t, A), 6);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(tapped_lands(&t, A), 5);
    t.go_to_turn(4, Step::End);
    let orb = t.target("Winter Orb");
    t.activate(B, "Icy Manipulator", &[orb]);
    t.resolve_all();
    let before = tapped_lands(&t, B);
    assert!(before > 0);
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!((tapped_lands(&t, A), tapped_lands(&t, B)), (0, before));
}

/// Two limits hold together: two permanents, and only one of them a land.
#[test]
fn both_orbs() {
    let mut t = setup(
        (
            &["Winter Orb", "Static Orb", "Llanowar Elves", "Grizzly Bears"],
            &["Craw Wurm"],
        ),
        (&[], &[]),
    )
    .start();
    t.go_to_attackers();
    t.attack(&["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    tap_for(&mut t, "Llanowar Elves", 1);
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    let creatures = |t: &Table| {
        ["Llanowar Elves", "Grizzly Bears"]
            .iter()
            .filter(|n| t.object(n).tapped)
            .count()
    };
    let (lands, small) = (tapped_lands(&t, A), creatures(&t));
    assert_eq!((lands, small), (5, 2));
    t.go_to_turn(3, Step::Upkeep);
    let (lands, small) = (lands - tapped_lands(&t, A), small - creatures(&t));
    assert!(lands <= 1 && lands + small == 2, "{lands} {small}");
}

/// It grows with green mana, which stays from one step to the next.
#[test]
fn omnath_locus_of_mana() {
    let mut t = duel((&["Omnath, Locus of Mana"], &[]), (&[], &[]));
    tap_for(&mut t, "Forest", 3);
    tap_for(&mut t, "Island", 1);
    assert_eq!(t.pt("Omnath, Locus of Mana"), (4, 4));
    t.go_to_attackers();
    t.attack(&["Omnath, Locus of Mana"]);
    assert_eq!(
        (t.pt("Omnath, Locus of Mana"), t.game.player(A).mana.total()),
        ((4, 4), 3)
    );
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.game.player(A).mana.total()), (16, 3));
}

/// Twice as much of each type.
#[test]
fn doubling_cube() {
    let mut t = duel((&["Doubling Cube"], &[]), (&[], &[]));
    tap_for(&mut t, "Forest", 4);
    tap_for(&mut t, "Mountain", 2);
    tap_for(&mut t, "Island", 1);
    let cube = t.on_field("Doubling Cube");
    let act = t.options().iter().find(|c| match c {
        Choice::TapForMana { object, .. } => *object == cube,
        c => t.activations_of(cube).contains(c),
    });
    let act = act.expect("a mana ability").clone();
    t.submit(act);
    while !t.has_priority() {
        t.whatever();
    }
    assert!(t.game.stack().is_empty());
    let mana = t.game.player(A).mana.0;
    assert_eq!(mana.iter().sum::<u32>(), 8, "{mana:?}");
    assert!(mana.iter().all(|n| n % 2 == 0), "{mana:?}");
}

/// Combat damage that is prevented becomes counters.
#[test]
fn selfless_squire() {
    let mut t = duel((&["Craw Wurm", "Grizzly Bears"], &[]), (&[], &["Selfless Squire"]));
    t.go_to_attackers();
    t.attack(&["Craw Wurm", "Grizzly Bears"]);
    t.cast(B, "Selfless Squire", &[]);
    finish(&mut t, true);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), counters(&t, "Selfless Squire", "+1/+1")), (20, 8));
}

/// Life for an opponent instead of mana, if that player can gain life.
#[test]
fn invigorate() {
    let mut t = duel((&["Grizzly Bears"], &["Invigorate"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_by_at(A, "Invigorate", "other cost", &[bears]);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.pt("Grizzly Bears"), tapped_lands(&t, A)), (23, (6, 6), 0));

    let t = duel((&["Grizzly Bears", "Sulfuric Vortex"], &["Invigorate"]), (&[], &[]));
    assert!(
        !t.ways("Invigorate").iter().any(|(_, by)| by == "other cost"),
        "{:?}",
        t.ways("Invigorate")
    );
}

/// Swamps pay for a white card out of the other player's graveyard.
#[test]
fn tinybones_the_pickpocket() {
    let mut t = real(&["Tinybones, the Pickpocket", "Serra Angel", "Shock"]).field(
        A,
        &["Tinybones, the Pickpocket", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"],
    );
    t.seat(B).graveyard = vec!["Serra Angel".into(), "Shock".into()];
    let mut t = t.start();
    t.go_to_attackers();
    t.attack(&["Tinybones, the Pickpocket"]);
    t.until(|t| t.asked() == "choose_target");
    assert_eq!(t.options().len(), 1);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Serra Angel"), tapped_lands(&t, A)), (1, 5));
}

/// The spell is exiled afterwards.
#[test]
fn quistis_trepe() {
    let mut t = setup_and((&[], &["Quistis Trepe"]), (&[], &[]), &["Divination"]);
    t.seat(B).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    t.cast(A, "Quistis Trepe", &[]);
    finish(&mut t, true);
    assert!(t.in_exile("Divination"));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 0));
}

/// The life is that of the card in the graveyard, whatever it becomes.
#[test]
fn reanimate_a_clone() {
    let mut t = setup_and((&[], &["Reanimate"]), (&["Craw Wurm"], &[]), &["Clone"]);
    t.seat(B).graveyard = vec!["Clone".into()];
    let mut t = t.start();
    let clone = dead(&t, B, "Clone");
    t.cast(A, "Reanimate", &[clone]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Craw Wurm"), t.life(A)), (1, 16));
}

/// Divided evenly and rounded down, only among those that are still there.
#[test]
fn fireball() {
    for gone in [false, true] {
        let mut t = duel((&["Craw Wurm"], &["Fireball"]), (&["Serra Angel"], &["Unsummon"]));
        let (wurm, angel) = (t.target("Craw Wurm"), t.target("Serra Angel"));
        t.cast(A, "Fireball", &[]);
        aim(&mut t, 5, &[wurm, angel, Target::Player(B)], &[]);
        // Two targets beyond the first cost {2} more.
        assert_eq!(tapped_lands(&t, A), 8);
        if gone {
            t.give_priority(B);
            t.cast_and_resolve(B, "Unsummon", &[wurm]);
        }
        t.resolve_all();
        let each = if gone { 2 } else { 1 };
        assert_eq!((t.object("Serra Angel").damage, t.life(B)), (each, 20 - each as i32));
    }
}

/// Its damage is divided, and those that it hit hit back, dead or not.
#[test]
fn living_inferno() {
    let mut t = duel((&["Living Inferno"], &[]), (&["Grizzly Bears", "Hill Giant"], &[]));
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    t.activate(A, "Living Inferno", &[bears, giant]);
    share(&mut t, 7);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Grizzly Bears") && t.lives("Hill Giant"));
    assert!(t.in_graveyard(A, "Living Inferno"));
}

/// Each deals its own damage, and one that is gone deals none.
#[test]
fn band_together() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Grizzly Bears", "Hill Giant"], &["Band Together"]),
            (&["Colossal Dreadmaw"], &["Unsummon"]),
        );
        let (bears, giant, wurm) = (
            t.target("Grizzly Bears"),
            t.target("Hill Giant"),
            t.target("Colossal Dreadmaw"),
        );
        t.cast(A, "Band Together", &[bears, giant, wurm]);
        if gone {
            t.give_priority(B);
            t.cast_and_resolve(B, "Unsummon", &[giant]);
        }
        t.resolve_all();
        assert_eq!(
            (t.object("Colossal Dreadmaw").damage, t.object("Grizzly Bears").damage),
            (if gone { 2 } else { 5 }, 0)
        );
        let of = |n: &str| t.damage_by(t.on_field(n));
        assert_eq!(of("Grizzly Bears"), [(wurm, 2)]);
    }
}

/// The creature that got the counter counts, too.
#[test]
fn signature_slam() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Signature Slam"]),
        (&["Craw Wurm"], &[]),
    );
    let (bears, wurm) = (t.target("Grizzly Bears"), t.target("Craw Wurm"));
    t.cast_and_resolve(A, "Signature Slam", &[bears, wurm]);
    assert_eq!(t.object("Craw Wurm").damage, 3);
}

/// What was not cast goes back into the graveyards.
#[test]
fn mnemonic_betrayal() {
    let mut t = setup_and(
        (&[], &["Mnemonic Betrayal"]),
        (&[], &[]),
        &["Craw Wurm", "Serra Angel", "Island"],
    );
    t.seat(B).graveyard = vec!["Craw Wurm".into(), "Serra Angel".into(), "Island".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Mnemonic Betrayal", &[]);
    assert!(t.in_exile("Mnemonic Betrayal"));
    assert!(open(&t, "Craw Wurm") && open(&t, "Serra Angel") && !open(&t, "Island"));
    cast_from_anywhere(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_graveyard(B, "Serra Angel") && t.in_graveyard(B, "Island") && !t.in_graveyard(B, "Craw Wurm"));
}

/// The Treasure only if nothing was cast, and counters for spells of others.
#[test]
fn vaan_street_thief() {
    for cast in [true, false] {
        let mut t = setup_and((&["Vaan, Street Thief"], &[]), (&[], &[]), &["Divination"])
            .on_top(B, &["Divination"])
            .start();
        t.go_to_attackers();
        t.attack(&["Vaan, Street Thief"]);
        t.until(|t| !t.game.stack().is_empty());
        finish(&mut t, cast);
        assert_eq!(t.hand_size(A), if cast { 2 } else { 0 });
        assert_eq!(t.all_on_field("Treasure").len(), if cast { 0 } else { 1 });
        assert_eq!(counters(&t, "Vaan, Street Thief", "+1/+1"), cast as u32);
    }
}

/// Face down for the others, and cheaper because it belongs to someone else.
#[test]
fn gonti_canny_acquisitor() {
    let mut t = setup_and(
        (&["Gonti, Canny Acquisitor", "Grizzly Bears"], &[]),
        (&[], &[]),
        &["Craw Wurm"],
    )
    .on_top(B, &["Craw Wurm", "Craw Wurm"])
    .start();
    t.go_to_attackers();
    t.attack(&["Gonti, Canny Acquisitor", "Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    finish(&mut t, true);
    assert_eq!(t.game.player(B).library.len(), 11);
    let hidden = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(hidden);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Craw Wurm"), tapped_lands(&t, A)), (1, 5));
}

/// Only for as long as you control the Warlock.
#[test]
fn taster_of_wares() {
    let mut t = duel(
        (&[], &["Taster of Wares"]),
        (&[], &["Divination", "Unsummon", "Craw Wurm"]),
    );
    t.cast(A, "Taster of Wares", &[]);
    t.until(|t| t.asked_player() == B && !t.has_priority());
    // One Goblin, so one card, and the opponent chooses which.
    assert_eq!((t.asked_player(), t.options().len()), (B, 3));
    choose(&mut t, "Divination");
    finish(&mut t, true);
    assert!(t.in_exile("Divination") && open(&t, "Divination"));
    let taster = t.target("Taster of Wares");
    t.give_priority(B);
    t.cast_and_resolve(B, "Unsummon", &[taster]);
    t.give_priority(A);
    assert!(!open(&t, "Divination"));
}

/// One card of each opponent, and any of them later without paying.
#[test]
fn tasha_the_witch_queen() {
    let mut t = setup_and(
        (&["Tasha, the Witch Queen"], &[]),
        (&[], &[]),
        &["Divination", "Shock", "Craw Wurm"],
    );
    t.seat(B).graveyard = vec!["Divination".into(), "Shock".into(), "Craw Wurm".into()];
    let mut t = t.start();
    let (one, two) = (dead(&t, B, "Divination"), dead(&t, B, "Shock"));
    let plus = t.activations("Tasha, the Witch Queen")[0].clone();
    t.submit(plus);
    assert!(t.options().contains(&Choice::Target(one)) && t.options().contains(&Choice::Target(two)));
    t.submit(Choice::Target(one));
    assert!(!t.options().contains(&Choice::Target(two)));
    finish(&mut t, true);
    assert!(t.in_exile("Divination"));
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    let minus = t.activations("Tasha, the Witch Queen")[1].clone();
    t.submit(minus);
    finish(&mut t, true);
    assert_eq!(
        (t.hand_size(A), t.all_on_field("Demon").len(), tapped_lands(&t, A)),
        (hand + 2, 1, 0)
    );
}

/// X damage for its madness cost, all of it divided while it is cast.
#[test]
fn avacyns_judgment() {
    let mut t = duel((&[], &["Avacyn's Judgment", "Tormenting Voice"]), (&["Craw Wurm"], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Tormenting Voice", &[]);
    t.until(|t| ["choose_x", "choose_target"].contains(&t.asked().as_str()));
    aim(&mut t, 6, &[wurm, Target::Player(B)], &[3]);
    finish(&mut t, true);
    assert_eq!((t.object("Craw Wurm").damage, t.life(B)), (3, 17));
}

/// An opponent that doesn't sacrifice loses life, but only if you did.
#[test]
fn braids_arisen_nightmare() {
    for yes in [true, false] {
        let mut t = duel(
            (&["Braids, Arisen Nightmare", "Grizzly Bears"], &[]),
            (&["Craw Wurm"], &[]),
        );
        t.until(|t| t.game.step() == Step::End && !t.game.stack().is_empty());
        t.pass();
        t.pass();
        while !t.has_priority() {
            let mine = t.asked_player() == A;
            let no = [Choice::No, Choice::Done].into_iter().find(|c| t.options().contains(c));
            match no {
                Some(no) if !mine || !yes => t.submit(no),
                _ => t.submit(t.options()[0].clone()),
            }
        }
        assert_eq!((t.life(B), t.hand_size(A)), if yes { (18, 1) } else { (20, 0) });
        assert!(t.lives("Craw Wurm"));
    }
}

/// Each deals damage at once, so that both sides die.
#[test]
fn alpha_brawl() {
    let mut t = duel(
        (&[], &["Alpha Brawl"]),
        (&["Craw Wurm", "Grizzly Bears", "Hill Giant", "Serra Angel"], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Alpha Brawl", &[wurm]);
    assert!(["Craw Wurm", "Grizzly Bears", "Hill Giant", "Serra Angel"]
        .iter()
        .all(|n| t.in_graveyard(B, n)));
}

/// Seven cards in the graveyard open the exiled one.
#[test]
fn null_summoner() {
    for n in [6, 7] {
        let mut t = setup_and((&[], &["Null Summoner"]), (&[], &["Craw Wurm", "Island"]), &["Shock"]);
        t.seat(A).graveyard = vec!["Shock".into(); n];
        let mut t = t.start();
        t.cast(A, "Null Summoner", &[]);
        finish(&mut t, true);
        assert!(t.in_exile("Craw Wurm"));
        assert_eq!(open(&t, "Craw Wurm"), n == 7);
    }
}

/// They pay life, and the damage of a creature comes back from the commander.
#[test]
fn judgment_of_alexander() {
    let mut t = setup_and(
        (&["Colossal Dreadmaw"], &[]),
        (&[], &["Judgment of Alexander"]),
        &["Serra Angel"],
    )
    .commanders(B, &["Serra Angel"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, "Serra Angel");
    finish(&mut t, true);
    t.go_to_turn(3, Step::BeginCombat);
    t.go_to_attackers();
    t.attack(&["Colossal Dreadmaw"]);
    t.cast(B, "Judgment of Alexander", &[]);
    finish(&mut t, true);
    t.to(Step::PostcombatMain);
    finish(&mut t, true);
    assert_eq!(
        (t.life(B), t.object("Colossal Dreadmaw").damage),
        (40.min(t.life(B)), 4)
    );
}

/// The dead creature's power, from its owner's library.
#[test]
fn dead_mans_chest() {
    let mut t = setup_and(
        (&[], &["Dead Man's Chest", "Murder"]),
        (&["Craw Wurm"], &[]),
        &["Serra Angel"],
    )
    .on_top(B, &["Serra Angel"])
    .start();
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Dead Man's Chest", &[wurm]);
    t.cast(A, "Murder", &[wurm]);
    finish(&mut t, true);
    assert_eq!(t.game.player(B).library.len(), 11 - 6);
    assert!(open(&t, "Serra Angel"));
}

/// The damage is divided on the way, seven red mana hit everything in full.
#[test]
fn sundering_stroke() {
    let mut t = real(&["Sundering Stroke", "Craw Wurm", "Serra Angel"])
        .field(A, &["Mountain"; 7])
        .hand(A, &["Sundering Stroke"])
        .field(B, &["Craw Wurm", "Serra Angel"])
        .start();
    let (wurm, angel) = (t.target("Craw Wurm"), t.target("Serra Angel"));
    t.cast(A, "Sundering Stroke", &[wurm, angel, Target::Player(B)]);
    while t.asked() == "divide" {
        t.whatever();
    }
    t.resolve_all();
    assert!(t.in_graveyard(B, "Craw Wurm") && t.in_graveyard(B, "Serra Angel"));
    assert_eq!(t.life(B), 13);
}

/// Creatures and players that it hit, each in their way.
#[test]
fn aurelias_fury() {
    let mut t = duel(
        (&[], &["Aurelia's Fury"]),
        (&["Craw Wurm"], &["Shock", "Grizzly Bears"]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Aurelia's Fury", &[]);
    aim(&mut t, 3, &[wurm, Target::Player(B)], &[1]);
    t.resolve_all();
    assert!(t.object("Craw Wurm").tapped);
    assert_eq!((t.object("Craw Wurm").damage, t.life(B)), (1, 18));
    t.give_priority(B);
    assert!(!t.castable("Shock"));
}

/// The creature comes back and goes with the Aura.
#[test]
fn animate_dead() {
    let mut t = setup_and(
        (&[], &["Animate Dead"]),
        (&[], &["Disenchant"]),
        &["Craw Wurm", "Shock"],
    );
    t.seat(B).graveyard = vec!["Craw Wurm".into(), "Shock".into()];
    let mut t = t.start();
    let wurm = dead(&t, B, "Craw Wurm");
    t.cast(A, "Animate Dead", &[wurm]);
    t.resolve();
    // It is attached to the card in the graveyard for now.
    assert_eq!(t.object("Animate Dead").attached_to, wurm.object());
    t.resolve_all();
    assert_eq!(t.object("Animate Dead").attached_to, Some(t.on_field("Craw Wurm")));
    assert_eq!((mine(&t, A, "Craw Wurm"), t.pt("Craw Wurm")), (1, (5, 4)));
    let aura = t.target("Animate Dead");
    t.give_priority(B);
    t.cast(B, "Disenchant", &[aura]);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Craw Wurm") && t.in_graveyard(A, "Animate Dead"));
}

/// Nothing comes back if the Aura or the card is gone before.
#[test]
fn animate_dead_too_late() {
    for spell in ["Disenchant", "Shred Memory"] {
        let mut t = setup_and((&[], &["Animate Dead"]), (&[], &[spell]), &["Craw Wurm"]);
        t.seat(B).graveyard = vec!["Craw Wurm".into()];
        let mut t = t.start();
        let wurm = dead(&t, B, "Craw Wurm");
        t.cast(A, "Animate Dead", &[wurm]);
        t.resolve();
        let at = if spell == "Disenchant" {
            t.target("Animate Dead")
        } else {
            wurm
        };
        t.give_priority(B);
        t.cast(B, spell, &[at]);
        finish(&mut t, true);
        assert!(!t.lives("Craw Wurm") && t.in_graveyard(A, "Animate Dead"), "{spell}");
    }
}

/// It can't stay on a creature with protection from black, which is
/// sacrificed then.
#[test]
fn animate_dead_with_protection() {
    let mut t = setup_and((&[], &["Animate Dead"]), (&[], &[]), &["White Knight"]);
    t.seat(A).graveyard = vec!["White Knight".into()];
    let mut t = t.start();
    let knight = dead(&t, A, "White Knight");
    t.cast(A, "Animate Dead", &[knight]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Animate Dead") && t.in_graveyard(A, "White Knight"));
}

/// Without being cast it goes to a card of your choice.
#[test]
fn animate_dead_comes_back_itself() {
    let mut t = setup_and(
        (&[], &["Replenish"]),
        (&["Craw Wurm"], &[]),
        &["Animate Dead", "Serra Angel"],
    );
    t.seat(A).graveyard = vec!["Animate Dead".into()];
    t.seat(B).graveyard = vec!["Serra Angel".into()];
    let mut t = t.start();
    t.cast(A, "Replenish", &[]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Serra Angel"), mine(&t, B, "Craw Wurm")), (1, 1));
    assert_eq!(t.object("Animate Dead").attached_to, Some(t.on_field("Serra Angel")));
}

/// It only becomes an Aura as the creature comes back, and in combat it stays
/// for a turn.
#[test]
fn necromancy() {
    for early in [true, false] {
        let mut t = setup_and((&[], &["Necromancy"]), (&["Grizzly Bears"], &[]), &["Craw Wurm"]);
        t.seat(A).graveyard = vec!["Craw Wurm".into()];
        let mut t = t.start();
        if !early {
            t.go_to_turn(2, Step::PrecombatMain);
            t.give_priority(A);
        }
        let wurm = dead(&t, A, "Craw Wurm");
        match early {
            true => t.cast(A, "Necromancy", &[]),
            false => t.cast_by(A, "Necromancy", "flash"),
        }
        t.resolve();
        assert_eq!(t.object("Necromancy").attached_to, None);
        aim(&mut t, 0, &[wurm], &[]);
        t.resolve_all();
        assert_eq!(t.object("Necromancy").attached_to, Some(t.on_field("Craw Wurm")));
        assert!(t.now("Necromancy").subtypes.contains("Aura"));
        let turn = if early { 2 } else { 3 };
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((t.lives("Craw Wurm"), t.lives("Necromancy")), (early, early));
    }
}

/// The instant that it enchants is copied, and another one is next.
#[test]
fn spellweaver_volute() {
    let mut t = setup_and(
        (&[], &["Spellweaver Volute", "Divination", "Divination"]),
        (&[], &[]),
        &["Shock", "Lightning Bolt"],
    );
    t.seat(B).graveyard = vec!["Shock".into(), "Lightning Bolt".into()];
    let mut t = t.start();
    let shock = dead(&t, B, "Shock");
    t.cast_and_resolve(A, "Spellweaver Volute", &[shock]);
    for life in [18, 15] {
        t.cast(A, "Divination", &[]);
        while !t.has_priority() || !t.game.stack().is_empty() {
            let c = match t.asked().as_str() {
                "choose_target" => at(B),
                _ if t.has_priority() => Choice::Pass,
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        assert_eq!(t.life(B), life);
        assert_eq!(t.lives("Spellweaver Volute"), life == 18);
    }
    assert!(t.in_exile("Shock") && t.in_exile("Lightning Bolt"));
}

/// Its own controller pays for the creature, and only then it untaps.
#[test]
fn paralyze() {
    for pays in [true, false] {
        let mut t = duel((&[], &["Paralyze"]), (&["Craw Wurm"], &[]));
        let wurm = t.target("Craw Wurm");
        t.cast_and_resolve(A, "Paralyze", &[wurm]);
        assert!(t.object("Craw Wurm").tapped);
        t.until(|t| t.asked_player() == B && t.options().contains(&Choice::No));
        t.submit(if pays { Choice::Yes } else { Choice::No });
        finish(&mut t, true);
        assert_eq!(
            (t.object("Craw Wurm").tapped, tapped_lands(&t, B)),
            (!pays, if pays { 4 } else { 0 })
        );
    }
}
