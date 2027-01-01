//! Cards of popularity rank 14,000 to 20,000 whose definitions were written by
//! hand, where a rule or the order of things matters.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const YOU: Target = Target::Player(B);

fn exiled(t: &Table, name: &str) -> Target {
    let all = t.game.exile().iter();
    Target::Object(*all.clone().find(|id| t.game.name(**id) == name).unwrap())
}

fn tap_for_mana(t: &mut Table, land: ObjectId) {
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == land);
    let tap = t.options().iter().find(taps).unwrap().clone();
    t.submit(tap);
}

/// A copy for everything that the spell could target besides what it targets.
#[test]
fn radiate() {
    let mut t = duel(
        (&["Hill Giant"], &["Lightning Bolt", "Radiate"]),
        (&["Grizzly Bears", "Memnite", "Darksteel Ingot"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Lightning Bolt", &[bears]);
    let bolt = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Radiate", &[bolt]);
    t.resolve();
    // Two creatures and two players.
    assert_eq!(t.game.stack().len(), 5);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && !t.lives("Grizzly Bears") && !t.lives("Memnite"));
    assert_eq!((t.life(A), t.life(B)), (17, 17));
}

/// Only the strongest of several that die together.
#[test]
fn kraven_the_hunter() {
    let theirs = ["Craw Wurm", "Hill Giant", "Grizzly Bears"];
    let mut t = duel((&["Kraven the Hunter"], &["Doom Blade", "Plague Wind"]), (&theirs, &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Doom Blade", &[bears]);
    assert_eq!((t.hand_size(A), t.pt("Kraven the Hunter")), (1, (4, 3)));
    t.cast_and_resolve(A, "Plague Wind", &[]);
    assert_eq!((t.hand_size(A), t.pt("Kraven the Hunter")), (1, (5, 4)));
}

/// One of three piles of each player, chosen at random.
#[test]
fn whims_of_the_fates() {
    let mut gone = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let mut t = setup(
            (&["Hill Giant", "Craw Wurm"], &["Whims of the Fates"]),
            (&["Memnite"], &[]),
        )
        .start_with(seed);
        t.cast(A, "Whims of the Fates", &[]);
        t.resolve();
        for name in ["Hill Giant", "Craw Wurm"] {
            choose(&mut t, name);
            t.submit(Choice::Done);
        }
        finish(&mut t, false);
        let of_a = |id: &&ObjectId| t.game.controller(**id) == Some(A);
        let lands = t.game.battlefield().iter().filter(of_a).count() > 20;
        gone.insert((t.lives("Hill Giant"), t.lives("Craw Wurm"), lands));
        assert_eq!(
            [t.lives("Hill Giant"), t.lives("Craw Wurm"), lands]
                .iter()
                .filter(|x| !**x)
                .count(),
            1
        );
    }
    assert_eq!(gone.len(), 3);
}

/// What it was dealt before no longer counts.
#[test]
fn wolverine_fierce_fighter() {
    let mut t = duel(
        (&["Wolverine, Fierce Fighter"], &[]),
        (
            &[],
            &["Lightning Bolt", "Lightning Bolt", "Lightning Bolt", "Flame Slash"],
        ),
    );
    let him = t.target("Wolverine, Fierce Fighter");
    for _ in 0..3 {
        t.cast_and_resolve(B, "Lightning Bolt", &[him]);
        assert_eq!(t.game.object(him.object().unwrap()).unwrap().damage, 3);
    }
}

#[test]
fn protean_raider() {
    let mut t = duel(
        (&["Memnite"], &["Protean Raider", "Protean Raider"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast(A, "Protean Raider", &[]);
    t.resolve();
    assert!(t.has_priority() && t.pt("Protean Raider") == (2, 2));
    t.go_to_attackers();
    t.attack(&["Memnite"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    t.cast(A, "Protean Raider", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// It comes back as the artifact untaps, and not in the untap step before that.
#[test]
fn the_pandorica() {
    let mut t = duel((&["The Pandorica"], &[]), (&["Hill Giant"], &["Twiddle"]));
    let giant = t.target("Hill Giant");
    t.activate(A, "The Pandorica", &[giant]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.lives("Hill Giant"));
    let pandorica = t.target("The Pandorica");
    t.cast(B, "Twiddle", &[pandorica]);
    t.resolve();
    t.submit(Choice::Yes);
    assert!(t.lives("Hill Giant"));
}

/// As many cards as there were, and that player gets them.
#[test]
fn head_games() {
    let mut t = setup_and(
        (&[], &["Head Games"]),
        (&[], &["Hill Giant", "Craw Wurm"]),
        &["Memnite"],
    )
    .on_top(B, &["Memnite", "Memnite", "Memnite"])
    .start();
    t.cast(A, "Head Games", &[YOU]);
    t.resolve();
    while !t.has_priority() {
        let all = offered(&t);
        match all.iter().position(|o| o.contains("Memnite")) {
            Some(i) => t.submit(t.options()[i].clone()),
            None => t.submit(t.options()[0].clone()),
        }
    }
    assert!(t.hand_size(B) == 2 && t.holds(B, "Memnite") && !t.holds(B, "Craw Wurm"));
}

/// Pay for two, and choose up to two.
#[test]
fn hawkeye_master_marksman() {
    let mut t = duel((&["Hawkeye, Master Marksman"], &["Memnite"]), (&["Hill Giant"], &[]));
    t.go_to_attackers();
    t.attack(&["Hawkeye, Master Marksman"]);
    t.until(|t| t.asked() == "choose_x" || t.asked() == "may_pay");
    while t.asked() != "choose_modes" && t.asked() != "choose_mode" {
        match t.asked().as_str() {
            "choose_x" => {
                assert_eq!(t.options().iter().filter(|c| matches!(c, Choice::Number(_))).count(), 3);
                t.submit(Choice::Number(2));
            }
            "pay_mana" => t.submit(Choice::AutoPay),
            _ => t.submit(t.options()[0].clone()),
        }
    }
    t.submit(t.options()[0].clone());
    t.submit(t.options()[0].clone());
    // No third one.
    assert!(t.asked() == "choose_target", "{}", t.asked());
}

/// Once each turn, and they enter tapped under their owner's control.
#[test]
fn rinoa_angel_wing() {
    let mut t = duel(
        (&["Rinoa, Angel Wing", "Grizzly Bears", "Memnite"], &[]),
        (&["Craw Wurm", "Hill Giant"], &[]),
    );
    t.go_to_attackers();
    t.attack(&["Grizzly Bears", "Memnite"]);
    t.block(&[("Craw Wurm", "Grizzly Bears"), ("Hill Giant", "Memnite")]);
    t.until(|t| t.asked() == "may");
    t.submit(Choice::Yes);
    choose(&mut t, "Grizzly Bears");
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && !t.lives("Memnite"));
    assert_eq!(counters(&t, "Grizzly Bears", "flying"), 1);
    assert!(t.game.object(t.on_field("Grizzly Bears")).unwrap().tapped);
}

/// It goes on being able to become something else, as large as its counters.
#[test]
fn mimeoplasm_revered_one() {
    let all = ["Craw Wurm", "Serra Angel"];
    let mut s = setup_and((&[], &["Mimeoplasm, Revered One"]), (&[], &[]), &all);
    s.seat(A).graveyard = all.map(String::from).to_vec();
    let mut t = s.start();
    let id = t.in_hand(A, "Mimeoplasm, Revered One");
    t.submit(Choice::Cast(id));
    t.submit(Choice::Number(2));
    t.whatever();
    t.resolve();
    t.whatever();
    assert_eq!(t.pt("Mimeoplasm, Revered One"), (6, 6));
    let angel = exiled(&t, "Serra Angel");
    t.activate(A, "Mimeoplasm, Revered One", &[angel]);
    t.resolve_all();
    assert_eq!(t.pt("Serra Angel"), (6, 6));
    let wurm = exiled(&t, "Craw Wurm");
    t.activate(A, "Serra Angel", &[wurm]);
    t.resolve_all();
    assert_eq!(t.pt("Craw Wurm"), (6, 6));
}

#[test]
fn no_one_left_behind() {
    for (creature, cheap) in [("Hill Giant", false), ("Grizzly Bears", true)] {
        let mut s = real(&["No One Left Behind", "Swamp", creature])
            .field(A, &["Swamp", "Swamp"])
            .hand(A, &["No One Left Behind"]);
        s.seat(A).graveyard = vec![creature.into()];
        let mut t = s.start();
        assert_eq!(t.castable("No One Left Behind"), cheap);
        if cheap {
            let bears = dead(&t, A, creature);
            t.cast_and_resolve(A, "No One Left Behind", &[bears]);
            assert!(t.lives(creature));
        }
    }
}

/// Two damage to each player as it is played, and not before.
#[test]
fn fires_of_mount_doom() {
    for top in ["Mountain", "Shock"] {
        let mut t = setup_and((&["Fires of Mount Doom"], &[]), (&[], &[]), &[top])
            .on_top(A, &[top])
            .start();
        t.activate(A, "Fires of Mount Doom", &[]);
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (20, 20));
        cast_from_anywhere(&mut t, top);
        while !t.has_priority() {
            let you = t.options().iter().find(|c| **c == at(B)).cloned();
            t.submit(you.unwrap_or_else(|| t.options()[0].clone()));
        }
        t.resolve_all();
        let more = if top == "Shock" { 2 } else { 0 };
        assert_eq!((t.life(A), t.life(B)), (18, 18 - more));
    }
}

/// Whoever it was done to copies it, and then it goes on.
#[test]
fn barroom_brawl() {
    let mut t = duel(
        (&["Craw Wurm", "Hill Giant"], &["Barroom Brawl"]),
        (&["Grizzly Bears", "Serra Angel"], &[]),
    );
    let (wurm, bears) = (t.target("Craw Wurm"), t.target("Grizzly Bears"));
    t.cast(A, "Barroom Brawl", &[wurm, bears]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    t.submit(Choice::Yes);
    answer(&mut t, &["Hill Giant", "Serra Angel"]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.lives("Serra Angel"));
}

/// Nobody but them knows what the player exiled, and only they can play it.
#[test]
fn shared_fate() {
    let mut t = setup_and(
        (&["Shared Fate"], &["Divination"]),
        (&[], &[]),
        &["Memnite", "Ornithopter"],
    )
    .on_top(B, &["Memnite", "Ornithopter"])
    .start();
    t.cast_and_resolve(A, "Divination", &[]);
    assert_eq!(t.hand_size(A), 0);
    let open = |t: &Table| t.options().iter().filter(|c| matches!(c, Choice::Cast(_))).count();
    assert_eq!(open(&t), 2);
    let first = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(first);
    t.whatever();
    t.resolve_all();
    assert_eq!(mine(&t, A, "Memnite") + mine(&t, A, "Ornithopter"), 1);
    t.give_priority(B);
    assert!(!t.options().iter().any(|c| matches!(c, Choice::Cast(_))));
}

/// Seven cards, one of them for a draw if they like.
#[test]
fn parallel_thoughts() {
    let mut t = duel((&[], &["Parallel Thoughts", "Divination"]), (&[], &[]));
    t.cast(A, "Parallel Thoughts", &[]);
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    let pile = |t: &Table| t.game.exile().len();
    assert_eq!(pile(&t), 7);
    t.cast(A, "Divination", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    t.submit(Choice::Done);
    assert_eq!((pile(&t), t.hand_size(A)), (6, 2));
}

/// Coloured mana of lands becomes the colour; colourless mana doesn't.
#[test]
fn hall_of_gemstone() {
    let mut t = duel((&["Hall of Gemstone", "Mishra's Factory"], &[]), (&[], &[]));
    t.until(|t| t.game.turn() == 2 && t.asked() == "choose");
    assert_eq!(t.player_to_act(), B);
    t.submit(Choice::Color(Color::R));
    t.resolve_all();
    let pool = |t: &Table, p: PlayerId| t.game.player(p).mana.0;
    t.give_priority(A);
    let forest = t.all_on_field("Forest")[0];
    tap_for_mana(&mut t, forest);
    let factory = t.on_field("Mishra's Factory");
    tap_for_mana(&mut t, factory);
    assert_eq!(pool(&t, A), [0, 0, 0, 1, 0, 1]);
}

/// Cards from the hand, and permanents that their own spells exile.
#[test]
fn hero_of_bretagard() {
    let mut t = duel(
        (
            &["Hero of Bretagard"],
            &["Merciless Eviction", "Swords to Plowshares", "Memnite"],
        ),
        (&["Ornithopter", "Mox Ruby", "Hill Giant"], &["Swords to Plowshares"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Swords to Plowshares", &[giant]);
    assert_eq!(counters(&t, "Hero of Bretagard", "+1/+1"), 1);
    let bird = t.target("Ornithopter");
    t.cast_and_resolve(B, "Swords to Plowshares", &[bird]);
    assert_eq!(counters(&t, "Hero of Bretagard", "+1/+1"), 1);
}

/// A new type with each chapter.
#[test]
fn long_list_of_the_ents() {
    let mut t = duel(
        (&[], &["Long List of the Ents", "Grizzly Bears", "Memnite"]),
        (&[], &[]),
    );
    t.cast(A, "Long List of the Ents", &[]);
    t.resolve_all();
    t.until(|t| t.asked() == "choose");
    pick(&mut t, "Bear");
    t.cast_and_resolve(A, "Memnite", &[]);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Memnite")), ((3, 3), (1, 1)));
    t.until(|t| t.game.turn() == 3 && t.asked() == "choose");
    assert!(!t.options().contains(&Choice::Word("Bear".into())));
    assert!(t.options().contains(&Choice::Word("Elf".into())));
}

/// Two targets, two mana less.
#[test]
fn battlefield_thaumaturge() {
    let mut t = real(&[
        "Battlefield Thaumaturge",
        "Hill Giant",
        "Mountain",
        "Arc Trail",
        "Shock",
    ])
    .field(A, &["Battlefield Thaumaturge", "Mountain"])
    .hand(A, &["Arc Trail"])
    .field(B, &["Hill Giant"])
    .start();
    let (own, giant) = (t.target("Battlefield Thaumaturge"), t.target("Hill Giant"));
    t.cast(A, "Arc Trail", &[giant, own]);
    t.resolve_all();
    assert_eq!(t.object("Hill Giant").damage, 2);
}

/// The other way round, in a game with three players.
#[test]
fn aeon_engine() {
    let mut t = setup((&["Aeon Engine"], &[]), (&[], &[])).players(3).start();
    t.go_to_turn(4, Step::PrecombatMain);
    t.activate(A, "Aeon Engine", &[]);
    t.resolve_all();
    let mut order = vec![];
    for turn in 5..9 {
        t.until(|t| t.game.turn() == turn);
        order.push(t.game.active_player());
    }
    assert_eq!(order, [C, B, A, C]);
}

/// "Another" in the trigger doesn't matter, but the order of targets does.
#[test]
fn kaya_spirits_justice() {
    let mut t = duel(
        (
            &["Kaya, Spirits' Justice", "Serra Angel"],
            &["Raise the Alarm", "Swords to Plowshares"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    let angel = t.target("Serra Angel");
    t.cast(A, "Swords to Plowshares", &[angel]);
    t.resolve();
    answer(&mut t, &["Soldier", "Serra Angel"]);
    assert_eq!((mine(&t, A, "Serra Angel"), mine(&t, A, "Soldier")), (1, 1));
}

/// The new one is exiled, and the one before that comes back.
#[test]
fn mysterious_limousine() {
    let mut t = duel(
        (&["Serra Angel"], &["Mysterious Limousine"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    let (giant, wurm) = (t.target("Hill Giant"), t.target("Craw Wurm"));
    t.cast(A, "Mysterious Limousine", &[]);
    t.resolve();
    t.submit(Choice::Target(giant));
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Mysterious Limousine", &[]);
    t.resolve_all();
    t.go_to_attackers();
    t.attack(&["Mysterious Limousine"]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(wurm));
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Hill Giant") && !t.lives("Craw Wurm"));
}

/// The colour of the mana, not of the land.
#[test]
fn camp() {
    for (creature, junk) in [("Grizzly Bears", 1), ("Hill Giant", 0)] {
        let mut t = duel((&["C.A.M.P.", creature], &[]), (&[], &[]));
        let forest = t.all_on_field("Forest")[0];
        t.activate(A, "C.A.M.P.", &[Target::Object(forest)]);
        t.resolve_all();
        tap_for_mana(&mut t, forest);
        if !t.has_priority() {
            choose(&mut t, creature);
        }
        t.resolve_all();
        assert_eq!(counters(&t, creature, "+1/+1"), 1);
        assert_eq!(t.all_on_field("Junk").len(), junk);
    }
}

/// Only who discarded something of the same type.
#[test]
fn creeping_dread() {
    for (card, left) in [("Hill Giant", 17), ("Shock", 20)] {
        let mut t = duel((&["Creeping Dread"], &["Memnite"]), (&[], &[card]));
        t.until(|t| t.game.turn() == 3 && t.game.step() == Step::Upkeep && !t.game.stack().is_empty());
        answer(&mut t, &["Memnite", card]);
        assert_eq!((t.life(A), t.life(B)), (20, left));
    }
}

#[test]
fn surtland_flinger() {
    for (victim, damage) in [("Hill Giant", 6), ("Grizzly Bears", 2)] {
        let mut t = duel((&["Surtland Flinger", victim], &[]), (&[], &[]));
        t.go_to_attackers();
        t.attack(&["Surtland Flinger"]);
        t.until(|t| t.asked() == "may_pay" || t.asked() == "pay_cost" || t.asked() == "may");
        finish(&mut t, true);
        assert!(!t.lives(victim), "{damage}");
    }
}

/// What died comes back, with the Equipment on it.
#[test]
fn scythe_of_the_wretched() {
    let mut t = duel(
        (&["Hill Giant", "Scythe of the Wretched"], &[]),
        (&["Grizzly Bears"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.activate(A, "Scythe of the Wretched", &[giant]);
    t.resolve_all();
    t.go_to_attackers();
    t.attack(&["Hill Giant"]);
    t.block(&[("Grizzly Bears", "Hill Giant")]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((mine(&t, A, "Grizzly Bears"), t.pt("Grizzly Bears")), (1, (4, 4)));
}

/// Free, once each of your turns, and lands not at all.
#[test]
fn vision_spectral_synthezoid() {
    let mut t = real(&[
        "Vision, Spectral Synthezoid",
        "Divination",
        "Forest",
        "Hill Giant",
        "Shock",
    ])
    .field(A, &["Vision, Spectral Synthezoid"])
    .hand(A, &["Divination", "Hill Giant", "Shock"])
    .start();
    assert!(t.castable("Divination") && t.castable("Shock") && !t.castable("Hill Giant"));
    cast_from_anywhere(&mut t, "Divination");
    t.whatever();
    t.resolve_all();
    assert!(!t.castable("Shock"));
}

/// Only in its controller's main phase.
#[test]
fn canyon_vaulter() {
    for main in [true, false] {
        let mut t = duel((&["Canyon Vaulter", "Mysterious Limousine"], &[]), (&[], &[]));
        if !main {
            t.to(Step::BeginCombat);
        }
        t.activate(A, "Mysterious Limousine", &[]);
        t.whatever();
        t.resolve_all();
        let car = t.now("Mysterious Limousine");
        assert_eq!(car.keywords.contains(&Keyword::Flying), main);
    }
}

/// Two abilities for two eggs, and none for one without its egg.
#[test]
fn xira_the_golden_sting() {
    let mut t = duel(
        (&["Xira, the Golden Sting"], &["Doom Blade"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.go_to_attackers();
    t.attack(&["Xira, the Golden Sting"]);
    t.submit(Choice::Target(giant));
    t.resolve_all();
    assert_eq!(counters(&t, "Hill Giant", "egg"), 1);
    let cards = t.hand_size(A);
    t.cast_and_resolve(A, "Doom Blade", &[giant]);
    assert_eq!((t.hand_size(A), t.all_on_field("Insect").len()), (cards, 1));
}

/// It untaps, and the creature is destroyed whoever controls it.
#[test]
fn merieke_ri_berit() {
    let mut t = duel((&["Merieke Ri Berit"], &["Twiddle"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.activate(A, "Merieke Ri Berit", &[giant]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Merieke Ri Berit").tapped && t.lives("Hill Giant"));
    let merieke = t.target("Merieke Ri Berit");
    t.cast(A, "Twiddle", &[merieke]);
    t.resolve();
    t.submit(Choice::Yes);
    t.resolve_all();
    assert!(t.in_graveyard(B, "Hill Giant"));
}

/// Two damage for each card drawn this turn.
#[test]
fn niko_aris() {
    let mut t = duel(
        (&["Niko Aris", "Grizzly Bears"], &["Divination"]),
        (&["Craw Wurm"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Divination", &[]);
    let up = t.activations("Niko Aris")[0].clone();
    t.submit(up);
    t.submit(Choice::Target(bears));
    t.whatever();
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert!(t.life(B) == 18 && t.holds(A, "Grizzly Bears"));
}

#[test]
fn silvan_reveler() {
    for (card, lands) in [("Forest", 41), ("Shock", 40)] {
        let mut t = duel((&[], &["Silvan Reveler", card]), (&[], &[]));
        let before = t.all_on_field("Forest").len();
        t.cast(A, "Silvan Reveler", &[]);
        t.resolve();
        answer(&mut t, &[card]);
        assert_eq!(t.all_on_field("Forest").len(), before + lands - 40);
    }
}

/// Only those in the graveyard of the one who cast it come back.
#[test]
fn cleansing_meditation() {
    for cards in [6, 7] {
        let mut s = setup(
            (&["Glorious Anthem"], &["Cleansing Meditation"]),
            (&["Glorious Anthem"], &[]),
        );
        s.seat(A).graveyard = vec!["Forest".into(); cards];
        let mut t = s.start();
        t.cast_and_resolve(A, "Cleansing Meditation", &[]);
        assert_eq!(
            (mine(&t, A, "Glorious Anthem"), mine(&t, B, "Glorious Anthem")),
            (cards - 6, 0)
        );
    }
}

/// Five that attack and that vigilance left untapped.
#[test]
fn templar_knight() {
    let mut t = setup_and(
        (&["Templar Knight"; 6], &[]),
        (&[], &[]),
        &["Mox Ruby", "The Pandorica"],
    )
    .on_top(A, &["Mox Ruby", "The Pandorica"]);
    t.seat(B).life = Some(40);
    let mut t = t.start();
    let knights = t.all_on_field("Templar Knight");
    assert!(t.activations_of(knights[0]).is_empty());
    t.go_to_attackers();
    for attacker in knights.clone() {
        t.submit(Choice::Attack {
            attacker,
            defender: YOU,
        });
    }
    t.until(|t| t.has_priority());
    let one = t.activations_of(knights[0])[0].clone();
    t.submit(one);
    t.whatever();
    t.resolve();
    answer(&mut t, &["The Pandorica"]);
    assert!(t.lives("The Pandorica") && t.activations_of(knights[1]).is_empty());
}
