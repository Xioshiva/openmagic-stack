//! Cards that are played a little less. Most of their definitions are written
//! by hand, and here is what could go wrong with them.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
fn grave(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).graveyard.len()
}
fn stack(t: &Table) -> usize {
    t.game.stack().len()
}
fn hits(t: &mut Table, names: &[&str], whom: PlayerId) {
    t.attack_what(Target::Player(whom), names);
}
/// To the combat damage, without any blocks.
fn unblocked(t: &mut Table) {
    let now = t.game.turn();
    t.until(|t| t.game.turn() != now || t.game.step() == Step::CombatDamage);
}

fn pay(t: &mut Table) {
    t.submit(Choice::AutoPay);
}

fn untapped(t: &Table, p: PlayerId) -> usize {
    let all = t
        .game
        .battlefield()
        .iter()
        .filter(|o| t.game.controller(**o) == Some(p));
    all.filter(|o| !t.game.object(**o).unwrap().tapped).count()
}

/// Any answers until something asks for a target.
fn to_targets(t: &mut Table) {
    while !t.options().iter().any(|c| matches!(c, Choice::Target(_))) {
        let first = t.options()[0].clone();
        t.submit(first);
    }
}

/// Being tapped to attack doesn't count, but being tapped while attacking does.
#[test]
fn verity_circle() {
    let mut t = duel((&["Hill Giant", "Alaborn Grenadier"], &[]), (&["Verity Circle"], &[]));
    t.attack(&["Hill Giant", "Alaborn Grenadier"]);
    assert_eq!(stack(&t), 0);
    let it = t.target("Alaborn Grenadier");
    t.activate(B, "Verity Circle", &[it]);
    t.resolve();
    assert_eq!(stack(&t), 1);
    t.resolve();
    t.yes();
    assert_eq!(t.hand_size(B), 1);
}

#[test]
fn burning_rune_demon() {
    let mut t = setup_and(
        (&[], &["Burning-Rune Demon"]),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm", "Burning-Rune Demon"],
    )
    .library_size(A, 0)
    .on_top(A, &["Hill Giant", "Hill Giant", "Craw Wurm", "Burning-Rune Demon"])
    .start();
    t.cast(A, "Burning-Rune Demon", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    assert_eq!(t.asked_player(), B);
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(t.holds(A, "Hill Giant") && t.in_graveyard(A, "Craw Wurm"));
    assert_eq!(t.game.player(A).library.len(), 2);
}

/// One more card than this is not enough: exactly two, or nothing.
#[test]
fn burning_rune_demon_finds_only_one() {
    let mut t = setup_and((&[], &["Burning-Rune Demon"]), (&[], &[]), &["Hill Giant"])
        .library_size(A, 0)
        .on_top(A, &["Hill Giant", "Hill Giant"])
        .start();
    t.cast(A, "Burning-Rune Demon", &[]);
    t.resolve();
    t.resolve();
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), grave(&t, A)), (0, 0));
}

#[test]
fn preacher_of_the_schism() {
    for (mine, theirs, tokens, life) in [(20, 20, 1, 19), (10, 20, 1, 10), (20, 10, 0, 19)] {
        let mut t = setup((&["Preacher of the Schism"], &[]), (&[], &[]))
            .life(A, mine)
            .life(B, theirs)
            .start();
        t.attack(&["Preacher of the Schism"]);
        t.resolve_all();
        assert_eq!((t.all_on_field("Vampire").len(), t.life(A)), (tokens, life));
    }
}

/// Mine, and theirs if it is cheaper than mine.
#[test]
fn triple_triad() {
    for (theirs, allowed) in [("Hill Giant", true), ("Craw Wurm", false)] {
        let mut t = setup_and(
            (&["Triple Triad"], &[]),
            (&[], &[]),
            &["Hill Giant", "Craw Wurm", "Serra Angel", "Goblin Piker"],
        )
        .on_top(A, &["Serra Angel", "Goblin Piker"])
        .on_top(B, &["Goblin Piker", theirs])
        .start();
        t.go_to_turn(3, Step::Upkeep);
        t.resolve_all();
        t.to(Step::PrecombatMain);
        t.give_priority(A);
        assert!(open(&t, "Serra Angel"));
        assert_eq!(open(&t, theirs), allowed);
        cast_from_anywhere(&mut t, "Serra Angel");
        t.resolve_all();
        assert!(t.lives("Serra Angel"));
    }
}

/// It is about that turn, and not about this one.
#[test]
fn faramir_prince_of_ithilien() {
    for attacks in [true, false] {
        let mut t = duel((&["Faramir, Prince of Ithilien"], &[]), (&["Hill Giant"], &[]));
        t.to(Step::End);
        t.resolve();
        assert_eq!(stack(&t), 0);
        let before = t.hand_size(A);
        t.go_to_turn(2, Step::PrecombatMain);
        if attacks {
            hits(&mut t, &["Hill Giant"], A);
        }
        t.to(Step::End);
        t.resolve_all();
        let soldiers = t.all_on_field("Human Soldier").len();
        assert_eq!(
            (soldiers, t.hand_size(A) - before),
            if attacks { (3, 0) } else { (0, 1) }
        );
    }
}

#[test]
fn reflector_mage() {
    let mut t = duel(
        (&[], &["Reflector Mage"]),
        (&["Hill Giant"], &["Hill Giant", "Craw Wurm"]),
    );
    t.cast(A, "Reflector Mage", &[]);
    t.resolve();
    let it = t.target("Hill Giant");
    t.submit(Choice::Target(it));
    t.resolve_all();
    assert_eq!(t.hand_size(B), 3);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(t.castable("Craw Wurm") && !t.castable("Hill Giant"));
    t.go_to_turn(4, Step::PrecombatMain);
    t.give_priority(B);
    assert!(t.castable("Hill Giant"));
}

/// Both apply to the same sorcery, also if it is cast at the usual time.
#[test]
fn quicken() {
    let mut t = duel((&[], &["Quicken", "Divination", "Divination"]), (&[], &[]));
    t.cast_and_resolve(A, "Quicken", &[]);
    t.to(Step::BeginCombat);
    t.give_priority(A);
    t.cast(A, "Divination", &[]);
    assert!(!t.castable("Divination"));
    t.resolve_all();
    assert!(!t.castable("Divination"));

    let mut t = duel((&[], &["Quicken", "Divination", "Divination"]), (&[], &[]));
    t.cast_and_resolve(A, "Quicken", &[]);
    t.cast(A, "Divination", &[]);
    assert!(!t.castable("Divination"));
}

#[test]
fn progenitors_icon() {
    let mut t = duel(
        (&["Progenitor's Icon"], &["Hill Giant", "Craw Wurm", "Shock"]),
        (&[], &[]),
    );
    t.to(Step::BeginCombat);
    assert!(!t.castable("Hill Giant"));
    let mut t = duel(
        (&[], &["Progenitor's Icon", "Hill Giant", "Craw Wurm", "Shock"]),
        (&[], &[]),
    );
    t.cast(A, "Progenitor's Icon", &[]);
    t.resolve();
    word(&mut t, "Giant");
    t.to(Step::BeginCombat);
    t.give_priority(A);
    let all = t.activations("Progenitor's Icon");
    t.submit(all.last().unwrap().clone());
    t.resolve_all();
    assert!(t.castable("Hill Giant") && !t.castable("Craw Wurm"));
}

#[test]
fn doors_of_durin() {
    let mut t = setup_and(
        (&["Doors of Durin", "Hill Giant", "Dwarven Priest"], &[]),
        (&[], &[]),
        &["Craw Wurm"],
    )
    .on_top(A, &["Craw Wurm", "Craw Wurm", "Craw Wurm", "Craw Wurm"])
    .start();
    t.attack(&["Hill Giant"]);
    t.resolve();
    finish(&mut t, true);
    assert!(t.object("Craw Wurm").tapped);
    assert!(t.now("Craw Wurm").has(&Keyword::Trample) && !t.now("Craw Wurm").has(&Keyword::Hexproof));
    unblocked(&mut t);
    assert_eq!(t.life(B), 11);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.now("Craw Wurm").has(&Keyword::Trample));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.now("Craw Wurm").has(&Keyword::Trample));
}

/// A proliferation for each land that is missing.
#[test]
fn expand_the_sphere() {
    for lands in 0..3 {
        let mut top = vec!["Hill Giant"; 8];
        top[2..2 + lands].fill("Swamp");
        let mut t = setup_and(
            (&["Sab-Sunen, Luxa Embodied"], &["Expand the Sphere"]),
            (&[], &[]),
            &["Hill Giant"],
        )
        .on_top(A, &top)
        .start();
        t.resolve_all();
        t.cast(A, "Expand the Sphere", &[]);
        t.resolve();
        while !t.has_priority() {
            let first = t.options().iter().find(|c| !matches!(c, Choice::Done));
            let c = first.unwrap_or(&Choice::Done).clone();
            t.submit(c);
        }
        assert_eq!(counters(&t, "Sab-Sunen, Luxa Embodied", "+1/+1") as usize, 3 - lands);
    }
}

/// An odd number of counters keeps it at home.
#[test]
fn sab_sunen() {
    let mut t = duel((&["Sab-Sunen, Luxa Embodied"], &[]), (&[], &[]));
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
    t.to(Step::BeginCombat);
    t.until(|t| t.game.step() > Step::BeginCombat);
    assert_ne!(*t.kind(), DecisionKind::DeclareAttackers);
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand);
    t.attack(&["Sab-Sunen, Luxa Embodied"]);
}

/// Only who was attacked draws and discards, and a planeswalker is nobody.
#[test]
fn zurzoth_chaos_rider() {
    let mut t = setup_and(
        (&["Zurzoth, Chaos Rider", "Forge Devil", "Tibalt's Rager"], &[]),
        (&[], &[]),
        &[],
    )
    .players(3)
    .start();
    t.go_to_attackers();
    for (name, whom) in [("Forge Devil", B), ("Tibalt's Rager", B)] {
        let attacker = t.on_field(name);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(whom),
        });
    }
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    assert_eq!([A, B, PlayerId(2)].map(|p| grave(&t, p)), [1, 1, 0]);
}

/// A copy of the card for each creature that deals damage.
#[test]
fn surge_to_victory() {
    let mut t = setup_and(
        (&["Hill Giant", "Goblin Piker"], &["Surge to Victory"]),
        (&[], &[]),
        &["Divination"],
    );
    t.seat(A).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    let it = dead(&t, A, "Divination");
    t.cast_and_resolve(A, "Surge to Victory", &[it]);
    assert_eq!(t.pt("Hill Giant"), (6, 3));
    t.attack(&["Hill Giant", "Goblin Piker"]);
    unblocked(&mut t);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.hand_size(A)), (9, 4));
    assert!(t.in_exile("Divination"));
}

/// Its chapters copy an enchantment, and a Saga gets on with its story.
#[test]
fn esper_terra() {
    let mut t = setup_and(
        (&["Terra, Magical Adept", "The Birth of Meletis"], &[]),
        (&[], &[]),
        &[],
    )
    .start();
    finish(&mut t, true);
    t.activate(A, "Terra, Magical Adept", &[]);
    t.resolve();
    let saga = t.target("The Birth of Meletis");
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(saga));
    t.resolve();
    t.until(|t| t.options().contains(&Choice::Number(3)));
    t.submit(Choice::Number(1));
    let all = t.all_on_field("The Birth of Meletis");
    assert_eq!(all.len(), 2);
    let lore = |t: &Table, id: &ObjectId| {
        t.game
            .object(*id)
            .map_or(0, |o| o.counters.get("lore").copied().unwrap_or(0))
    };
    assert_eq!(lore(&t, all.last().unwrap()), 2);
    finish(&mut t, true);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.all_on_field("The Birth of Meletis").len(), 1);
}

#[test]
fn doomsday() {
    let mut t = setup_and((&[], &["Doomsday"]), (&[], &[]), &["Divination", "Hill Giant"])
        .library_size(A, 3)
        .on_top(A, &["Divination", "Divination", "Divination"]);
    t.seat(A).graveyard = vec!["Hill Giant".into(), "Hill Giant".into(), "Hill Giant".into()];
    let mut t = t.life(A, 15).start();
    t.cast(A, "Doomsday", &[]);
    t.resolve();
    for name in ["Divination", "Divination", "Divination", "Hill Giant", "Hill Giant"] {
        choose(&mut t, name);
    }
    t.until(|t| t.has_priority());
    assert_eq!((t.game.player(A).library.len(), t.life(A)), (5, 7));
    assert_eq!(t.game.exile().len(), 4);
    assert_eq!(grave(&t, A), 1);
}

/// Any number of them, but each only up to that much.
#[test]
fn kotis_the_fangkeeper() {
    let mut t = setup_and(
        (&["Kotis, the Fangkeeper", "Glorious Anthem"], &[]),
        (&[], &[]),
        &["Goblin Piker", "Hill Giant", "Shock"],
    )
    .on_top(B, &["Goblin Piker", "Hill Giant", "Shock", "Shock"])
    .start();
    t.attack(&["Kotis, the Fangkeeper"]);
    unblocked(&mut t);
    t.resolve();
    assert_eq!(t.game.exile().len(), 3);
    cast_from_anywhere(&mut t, "Goblin Piker");
    t.until(|t| t.has_priority());
    assert!(t.in_exile("Hill Giant"));
    t.resolve_all();
    assert_eq!(mine(&t, A, "Goblin Piker"), 1);
}

#[test]
fn angelic_arbiter() {
    let mut t = duel(
        (&["Angelic Arbiter"], &[]),
        (&["Hill Giant"], &["Shock", "Goblin Piker"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    t.until(|t| t.game.step() > Step::BeginCombat);
    assert!(!matches!(t.kind(), DecisionKind::DeclareAttackers));
    assert!(!t.log.iter().any(|e| matches!(e, Event::AttackersDeclared { .. })));
    let mut t = duel(
        (&["Angelic Arbiter"], &[]),
        (&["Hill Giant"], &["Shock", "Goblin Piker"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.castable("Shock"));
    hits(&mut t, &["Hill Giant"], A);
    t.give_priority(B);
    assert!(!t.castable("Shock"));
    t.to(Step::PostcombatMain);
    assert!(!t.castable("Goblin Piker"));
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(B);
    assert!(t.castable("Shock"));
}

/// Only what was exiled this turn, and only one of them.
#[test]
fn maralen_fae_ascendant() {
    let mut t = setup_and(
        (&[], &["Maralen, Fae Ascendant", "Llanowar Elves"]),
        (&[], &[]),
        &["Shock", "Goblin Piker"],
    )
    .on_top(B, &["Shock", "Goblin Piker", "Shock", "Shock"])
    .start();
    t.cast(A, "Maralen, Fae Ascendant", &[]);
    t.resolve();
    t.submit(at(B));
    t.resolve_all();
    assert!(open(&t, "Shock") && !open(&t, "Goblin Piker"));
    t.cast(A, "Llanowar Elves", &[]);
    t.resolve();
    t.submit(at(B));
    t.resolve_all();
    assert!(open(&t, "Shock") && open(&t, "Goblin Piker"));
    cast_from_anywhere(&mut t, "Goblin Piker");
    t.resolve_all();
    assert_eq!(mine(&t, A, "Goblin Piker"), 1);
    assert!(!open(&t, "Shock"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!open(&t, "Shock"));
}

#[test]
fn champions_of_minas_tirith() {
    for pays in [true, false] {
        let mut t = duel(
            (&["Champions of Minas Tirith"], &["Dawnglade Regent"]),
            (&["Hill Giant"], &["Shock", "Shock"]),
        );
        t.cast(A, "Dawnglade Regent", &[]);
        t.resolve_all();
        t.go_to_turn(2, Step::BeginCombat);
        let hand = t.hand_size(B);
        assert_eq!(hand, 3);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        if pays {
            t.yes();
            t.until(|t| t.has_priority());
        } else {
            t.no();
        }
        let tapped = t
            .game
            .battlefield()
            .iter()
            .filter(|o| t.game.object(**o).unwrap().tapped)
            .count();
        assert_eq!(tapped, if pays { 10 } else { 7 });
        t.until(|t| t.game.step() > Step::BeginCombat);
        assert_eq!(matches!(t.kind(), DecisionKind::DeclareAttackers), pays);
    }
}

/// It comes back when the enchantment leaves, and never goes without one.
#[test]
fn calix_destinys_hand() {
    for early in [false, true] {
        let mut t = duel(
            (&["Calix, Destiny's Hand", "Glorious Anthem"], &[]),
            (&["Hill Giant"], &["Disenchant"]),
        );
        t.give_priority(A);
        let all = t.activations("Calix, Destiny's Hand");
        t.submit(all[1].clone());
        let (giant, anthem) = (t.target("Hill Giant"), t.target("Glorious Anthem"));
        t.submit(Choice::Target(giant));
        t.submit(Choice::Target(anthem));
        if early {
            t.cast(B, "Disenchant", &[anthem]);
            t.resolve();
            t.resolve_all();
            assert!(t.lives("Hill Giant"));
            continue;
        }
        t.resolve_all();
        assert!(t.in_exile("Hill Giant"));
        t.cast_and_resolve(B, "Disenchant", &[anthem]);
        assert!(t.lives("Hill Giant"));
    }
}

/// One of the permanents that it targets, if they are mine and not Orvar.
#[test]
fn orvar_the_all_form() {
    let mut t = duel(
        (
            &["Orvar, the All-Form", "Hill Giant"],
            &["Giant Growth", "Giant Growth"],
        ),
        (&["Goblin Piker"], &[]),
    );
    let (orvar, giant) = (t.target("Orvar, the All-Form"), t.target("Hill Giant"));
    t.cast(A, "Giant Growth", &[orvar]);
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    t.cast(A, "Giant Growth", &[giant]);
    assert_eq!(stack(&t), 2);
    t.resolve();
    t.until(|t| t.has_priority());
    assert_eq!(t.all_on_field("Hill Giant").len(), 2);
}

#[test]
fn mariposa_military_base() {
    for yes in [true, false] {
        let mut t = duel((&[], &["Mariposa Military Base"]), (&[], &[]));
        cast_from_anywhere(&mut t, "Mariposa Military Base");
        t.submit(if yes { Choice::Yes } else { Choice::No });
        assert_eq!(t.object("Mariposa Military Base").tapped, yes);
        assert_eq!(
            t.game.player(A).counters.get("rad").copied().unwrap_or(0),
            if yes { 2 } else { 0 }
        );
    }
}

#[test]
fn dream_harvest() {
    let mut t = setup_and(
        (&[], &["Dream Harvest"]),
        (&[], &[]),
        &["Hill Giant", "Goblin Piker", "Shock"],
    )
    .on_top(B, &["Goblin Piker", "Shock", "Hill Giant", "Shock"])
    .start();
    t.cast_and_resolve(A, "Dream Harvest", &[]);
    t.until(|t| t.has_priority());
    assert_eq!(t.game.exile().len(), 3);
    assert!(open(&t, "Hill Giant") && open(&t, "Goblin Piker") && open(&t, "Shock"));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(!open(&t, "Shock"));
}

#[test]
fn greymond_avacyns_stalwart() {
    let mut t = duel((&["Elite Vanguard"], &["Greymond, Avacyn's Stalwart"]), (&[], &[]));
    t.cast(A, "Greymond, Avacyn's Stalwart", &[]);
    t.resolve();
    word(&mut t, "vigilance");
    word(&mut t, "lifelink");
    t.until(|t| t.has_priority());
    let has = |k: Keyword| t.now("Elite Vanguard").has(&k);
    assert!(has(Keyword::Vigilance) && has(Keyword::Lifelink) && !has(Keyword::FirstStrike));
}

#[test]
fn star_athlete() {
    for gives in [true, false] {
        let mut t = duel((&["Star Athlete"], &[]), (&["Hill Giant"], &[]));
        t.attack(&["Star Athlete"]);
        let it = t.target("Hill Giant");
        t.submit(Choice::Target(it));
        t.resolve();
        assert_eq!(t.asked_player(), B);
        t.submit(if gives { Choice::Yes } else { Choice::No });
        assert_eq!(
            (t.lives("Hill Giant"), t.life(B)),
            (!gives, if gives { 20 } else { 15 })
        );
    }
}

/// The counter is for the token, whatever was milled.
#[test]
fn grist_the_plague_swarm() {
    for (top, counter) in [("Hill Giant", 0), ("Dark Ritual", 1)] {
        let mut t =
            setup_and((&[], &["Reanimate"]), (&[], &[]), &[top, "Grist, Voracious Larva"]).on_top(A, &[top, top]);
        t.seat(A).graveyard = vec!["Grist, Voracious Larva".into()];
        let mut t = t.start();
        let it = dead(&t, A, "Grist, Voracious Larva");
        t.cast(A, "Reanimate", &[it]);
        finish(&mut t, true);
        let all = t.activations("Grist, the Plague Swarm");
        t.submit(all[0].clone());
        t.resolve_all();
        assert_eq!(counters(&t, "Insect", "deathtouch"), counter);
    }
}

/// One of the two cards, and only if there are any.
#[test]
fn evercoat_ursine() {
    let mut t = setup_and((&[], &["Evercoat Ursine", "Fling"]), (&[], &[]), &["Hill Giant"])
        .on_top(A, &["Hill Giant"; 10])
        .start();
    t.cast(A, "Evercoat Ursine", &[]);
    finish(&mut t, true);
    assert_eq!(t.game.exile().len(), 2);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Evercoat Ursine"]);
    unblocked(&mut t);
    finish(&mut t, true);
    assert_eq!((t.game.exile().len(), t.all_on_field("Hill Giant").len()), (1, 1));
}

/// Damage to another opponent counts, whoever of them deals it.
#[test]
fn nelly_borca() {
    let mut t = setup_and((&["Nelly Borca, Impulsive Accuser"], &[]), (&["Hill Giant"], &[]), &[])
        .players(3)
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    let before = [A, B, PlayerId(2)].map(|p| t.hand_size(p));
    t.go_to_attackers();
    let attacker = t
        .game
        .battlefield()
        .iter()
        .copied()
        .find(|o| t.game.name(*o) == "Hill Giant" && t.game.controller(*o) == Some(B))
        .unwrap();
    t.submit(Choice::Attack {
        attacker,
        defender: Target::Player(PlayerId(2)),
    });
    unblocked(&mut t);
    t.resolve_all();
    let after = [A, B, PlayerId(2)].map(|p| t.hand_size(p));
    assert_eq!(after, [before[0] + 1, before[1] + 1, before[2]]);
}

#[test]
fn elspeth_resplendent() {
    let mut t = duel((&["Elspeth Resplendent", "Hill Giant"], &[]), (&[], &[]));
    t.give_priority(A);
    let all = t.activations("Elspeth Resplendent");
    t.submit(all[0].clone());
    let it = t.target("Hill Giant");
    t.submit(Choice::Target(it));
    t.resolve();
    word(&mut t, "first strike");
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    assert!(t.now("Hill Giant").has(&Keyword::FirstStrike));
}

/// Who was hurt pays, or who controls what was hurt, and then it is their copy.
#[test]
fn chain_lightning() {
    let mut t = duel((&[], &["Chain Lightning", "Chain Lightning"]), (&["Hill Giant"], &[]));
    t.cast(A, "Chain Lightning", &[Target::Player(B)]);
    t.resolve();
    assert_eq!((t.life(B), t.asked_player()), (17, B));
    t.yes();
    t.until(|t| t.has_priority() || t.asked() == "choose_target" || t.options().contains(&Choice::Yes));
    while !t.has_priority() {
        let c = if t.options().contains(&at(A)) {
            at(A)
        } else {
            Choice::Yes
        };
        t.submit(c);
    }
    t.resolve();
    assert_eq!((t.life(A), t.asked_player()), (17, A));
    t.no();
    assert_eq!(stack(&t), 0);

    let it = t.target("Hill Giant");
    t.cast(A, "Chain Lightning", &[it]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.no();
    assert!(t.has_priority() && !t.lives("Hill Giant"));
}

fn cost(t: &Table, name: &str) -> u32 {
    let view = t.game.view(t.player_to_act());
    let all = view.casting.iter().filter(|w| t.game.name(w.object) == name);
    all.map(|w| w.mana.mana_value()).min().unwrap()
}

/// One for each type that it shares with any of the exiled cards.
#[test]
fn cemetery_prowler() {
    let mut t = setup_and(
        (&[], &["Cemetery Prowler", "Filigree Familiar", "Craw Wurm", "Shock"]),
        (&[], &[]),
        &["Ornithopter"],
    );
    t.seat(B).graveyard = vec!["Ornithopter".into()];
    let mut t = t.start();
    let costs = |t: &Table| ["Filigree Familiar", "Craw Wurm", "Shock"].map(|n| cost(t, n));
    assert_eq!(costs(&t), [3, 6, 1]);
    t.cast(A, "Cemetery Prowler", &[]);
    finish(&mut t, true);
    assert_eq!(costs(&t), [1, 5, 1]);
}

#[test]
fn crypt_rats() {
    let mut t = duel((&["Crypt Rats", "Hill Giant"], &[]), (&[], &[]));
    t.give_priority(A);
    let it = t.activations("Crypt Rats")[0].clone();
    t.submit(it);
    // Eight Swamps and nothing else.
    assert!(t.options().contains(&Choice::Number(8)) && !t.options().contains(&Choice::Number(9)));
    t.submit(Choice::Number(3));
    t.until(|t| t.has_priority());
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 17));
    assert!(!t.lives("Hill Giant"));
}

#[test]
fn loyal_inventor() {
    for (helper, hand) in [("Brotherhood Spy", 1), ("Hill Giant", 0)] {
        let mut t = setup_and((&[helper], &["Loyal Inventor"]), (&[], &[]), &["Ornithopter"])
            .on_top(A, &["Mountain", "Ornithopter"])
            .start();
        t.cast(A, "Loyal Inventor", &[]);
        t.resolve();
        t.resolve();
        t.yes();
        choose(&mut t, "Ornithopter");
        assert_eq!(t.hand_size(A), hand);
        if hand == 0 {
            let top = *t.game.player(A).library.last().unwrap();
            assert_eq!(t.game.name(top), "Ornithopter");
            continue;
        }
        assert_eq!(t.game.name(t.game.player(A).hand[0]), "Ornithopter");
    }
}

/// With X = 10 each of them is copied twice, and the cards are exiled.
#[test]
fn finale_of_promise() {
    let mut t = setup_and(
        (&["Mountain"; 12], &["Finale of Promise"]),
        (&[], &[]),
        &["Shock", "Divination"],
    );
    t.seat(A).graveyard = vec!["Shock".into(), "Divination".into()];
    let mut t = t.start();
    t.give_priority(A);
    let card = t.in_hand(A, "Finale of Promise");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Number(10));
    let (a, b) = (dead(&t, A, "Shock"), dead(&t, A, "Divination"));
    t.submit(Choice::Target(a));
    if t.options().contains(&Choice::Done) && t.asked() == "choose_target" && !t.options().contains(&Choice::Target(b))
    {
        t.submit(Choice::Done);
    }
    t.submit(Choice::Target(b));
    t.until(|t| t.has_priority());
    t.resolve();
    for _ in 0..40 {
        if t.has_priority() {
            break;
        }
        let c = t
            .options()
            .iter()
            .find(|c| **c == at(B))
            .unwrap_or(&t.options()[0])
            .clone();
        t.submit(c);
    }
    assert_eq!(stack(&t), 6);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.hand_size(A)), (14, 6));
    assert!(t.in_exile("Shock") && t.in_exile("Divination"));
}

#[test]
fn sword_of_the_meek() {
    let mut t = setup_and(
        (&["Thopter Foundry"], &["Hill Giant", "Llanowar Elves"]),
        (&[], &[]),
        &["Sword of the Meek"],
    );
    t.seat(A).graveyard = vec!["Sword of the Meek".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert!(t.in_graveyard(A, "Sword of the Meek"));
    t.cast(A, "Llanowar Elves", &[]);
    finish(&mut t, true);
    assert_eq!(t.pt("Llanowar Elves"), (2, 3));
}

/// Only the first time, and then as many as there were.
#[test]
fn rielle_the_everwise() {
    let mut t = duel(
        (
            &["Rielle, the Everwise"],
            &[
                "Faithless Looting",
                "Faithless Looting",
                "Shock",
                "Craw Wurm",
                "Hill Giant",
                "Hill Giant",
            ],
        ),
        (&[], &[]),
    );
    t.cast(A, "Faithless Looting", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    // Five were left: two more, two fewer, two more.
    assert_eq!(t.hand_size(A), 7);
    t.cast(A, "Faithless Looting", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 6);
}

#[test]
fn world_war_hulk() {
    let mut t = duel(
        (&[], &["World War Hulk", "Craw Wurm", "Hill Giant", "Serra Angel"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "World War Hulk", &[]);
    assert_eq!(
        ["Craw Wurm", "Hill Giant", "Serra Angel"].map(|n| cost(&t, n)),
        [0, 0, 5]
    );
    let giant = t.in_hand(A, "Hill Giant");
    let free = |c: &&Choice| matches!(c, Choice::CastAs { object, .. } if *object == giant);
    let it = t.options().iter().find(free).unwrap().clone();
    t.submit(it);
    assert_eq!(
        t.game
            .battlefield()
            .iter()
            .filter(|o| t.game.object(**o).unwrap().tapped)
            .count(),
        5
    );
    t.resolve_all();
    assert_eq!(cost(&t, "Craw Wurm"), 6);
}

#[test]
fn hex_parasite() {
    let mut t = duel((&["Hex Parasite", "Elspeth Resplendent"], &[]), (&[], &[]));
    let walker = t.target("Elspeth Resplendent");
    t.give_priority(A);
    let it = t.activations("Hex Parasite")[0].clone();
    t.submit(it);
    t.submit(Choice::Number(3));
    t.submit(Choice::Target(walker));
    t.until(|t| t.has_priority());
    t.resolve();
    while !t.has_priority() {
        let c = t.options().last().unwrap().clone();
        t.submit(c);
    }
    let left = counters(&t, "Elspeth Resplendent", "loyalty") as i32;
    assert_eq!((left, t.pt("Hex Parasite").0), (5 - 3, 4));
}

#[test]
fn mind_grind() {
    let mut t = setup_and((&[], &["Mind Grind"]), (&[], &[]), &["Hill Giant"])
        .library_size(B, 3)
        .on_top(B, &["Hill Giant", "Mountain", "Hill Giant", "Mountain", "Hill Giant"])
        .start();
    t.give_priority(A);
    let card = t.in_hand(A, "Mind Grind");
    t.submit(Choice::Cast(card));
    assert!(!t.options().contains(&Choice::Number(0)));
    t.submit(Choice::Number(2));
    t.until(|t| t.has_priority());
    t.resolve_all();
    assert_eq!(grave(&t, B), 4);
}

/// Equipment that can still be sacrificed for mana, with two prices.
#[test]
fn gemcutter_buccaneer() {
    let mut t = duel((&["Hill Giant"], &["Gemcutter Buccaneer"]), (&[], &[]));
    t.cast_and_resolve(A, "Gemcutter Buccaneer", &[]);
    assert!(t.object("Treasure").tapped);
    let all = t.activations("Treasure");
    assert_eq!(all.len(), 2);
    for one in all {
        t.submit(one);
        let targets = t.options().iter().filter(|c| matches!(c, Choice::Target(_))).count();
        if targets == 2 {
            let it = t.target("Hill Giant");
            t.submit(Choice::Target(it));
        }
        t.until(|t| t.has_priority());
        t.resolve_all();
    }
    assert_eq!(t.pt("Hill Giant").0 + t.pt("Gemcutter Buccaneer").0, 6);
}

#[test]
fn acererak_the_archlich() {
    let mut t = duel((&[], &["Acererak the Archlich"]), (&[], &[]));
    t.cast(A, "Acererak the Archlich", &[]);
    finish(&mut t, true);
    assert!(t.holds(A, "Acererak the Archlich"));

    let mut t = duel(
        (&["Acererak the Archlich"], &[]),
        (&["Hill Giant", "Goblin Piker"], &[]),
    );
    t.attack(&["Acererak the Archlich"]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.no();
    assert_eq!(t.all_on_field("Zombie").len(), 1);
}

/// It is counted once: what comes later doesn't matter.
#[test]
fn will_scion_of_peace() {
    let mut t = duel(
        (
            &["Will, Scion of Peace"],
            &["Angel of Mercy", "Serra Angel", "Craw Wurm"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Angel of Mercy", &[]);
    t.activate(A, "Will, Scion of Peace", &[]);
    t.resolve_all();
    assert_eq!((cost(&t, "Serra Angel"), cost(&t, "Craw Wurm")), (2, 6));
}

#[test]
fn shriekwood_devourer() {
    let mut t = duel(
        (&["Shriekwood Devourer", "Hill Giant", "Goblin Piker"], &["Hill Giant"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Hill Giant", &[]);
    t.to(Step::BeginCombat);
    t.go_to_attackers();
    let attacker = t.on_field("Goblin Piker");
    t.submit(Choice::Attack {
        attacker,
        defender: Target::Player(B),
    });
    t.submit(Choice::Done);
    t.resolve();
    for _ in 0..2 {
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Object(o) if t.game.object(*o).unwrap().tapped));
        let c = c.unwrap().clone();
        t.submit(c);
    }
    t.until(|t| t.has_priority());
    let tapped = t
        .game
        .battlefield()
        .iter()
        .filter(|o| t.game.object(**o).unwrap().tapped)
        .count();
    assert_eq!(tapped, 2 + 1);
}

#[test]
fn owlbear_cub() {
    let mut t = setup_and((&["Owlbear Cub"], &[]), (&[], &[]), &["Hill Giant"])
        .on_top(A, &["Hill Giant"; 9])
        .start();
    t.attack(&["Owlbear Cub"]);
    t.resolve();
    finish(&mut t, true);
    unblocked(&mut t);
    assert_eq!(t.life(B), 14);
}

/// Everyone keeps what has a type in common with their chosen creature.
#[test]
fn winnowing() {
    let mut t = duel(
        (&["Hill Giant", "Goblin Piker", "Goblin Chieftain"], &["Winnowing"]),
        (&["Craw Wurm", "Serra Angel"], &[]),
    );
    t.cast(A, "Winnowing", &[]);
    t.until(|t| t.has_priority());
    t.resolve();
    choose(&mut t, "Goblin Piker");
    choose(&mut t, "Serra Angel");
    t.until(|t| t.has_priority());
    let lives = [
        "Hill Giant",
        "Goblin Piker",
        "Goblin Chieftain",
        "Craw Wurm",
        "Serra Angel",
    ]
    .map(|n| t.lives(n));
    assert_eq!(lives, [false, true, true, false, true]);
}

#[test]
fn vren_the_relentless() {
    let mut t = duel(
        (&["Vren, the Relentless"], &["Shock", "Shock"]),
        (&["Goblin Piker", "Llanowar Elves"], &[]),
    );
    for name in ["Goblin Piker", "Llanowar Elves"] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Shock", &[it]);
    }
    t.to(Step::End);
    t.resolve_all();
    let rats = t.all_on_field("Rat");
    assert_eq!(rats.len(), 2);
    assert_eq!(t.game.characteristics(rats[0]).unwrap().power, Some(3));
}

#[test]
fn campfire() {
    let mut t = setup_and((&["Campfire"], &[]), (&[], &[]), &["Hill Giant", "Craw Wurm"]).commanders(A, &["Craw Wurm"]);
    t.seat(A).graveyard = vec!["Hill Giant".into(); 3];
    let mut t = t.start();
    t.give_priority(A);
    let all = t.activations("Campfire");
    t.submit(all[1].clone());
    t.until(|t| t.has_priority());
    t.resolve();
    // It could stay in the command zone.
    t.no();
    assert!(t.holds(A, "Craw Wurm"));
    assert_eq!((grave(&t, A), t.game.player(A).library.len()), (0, 13));
}

/// Whoever controlled it manifests, incubates and discovers for themselves.
#[test]
fn others_do_it() {
    let mut t = duel(
        (&[], &["Unwanted Remake", "Excise the Imperfect"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "Unwanted Remake", &[giant]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.until(|t| t.has_priority());
    let down = |t: &Table| {
        t.game
            .battlefield()
            .iter()
            .filter(|o| t.game.object(**o).unwrap().face_down.is_some())
            .count()
    };
    assert_eq!((down(&t), grave(&t, B)), (1, 2));
    let it = t
        .game
        .battlefield()
        .iter()
        .copied()
        .find(|o| t.game.object(*o).unwrap().face_down.is_some())
        .unwrap();
    assert_eq!(t.game.controller(it), Some(B));
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Excise the Imperfect", &[wurm]);
    assert_eq!((mine(&t, B, "Incubator"), counters(&t, "Incubator", "+1/+1")), (1, 6));
}

#[test]
fn zoyowas_justice() {
    let mut t = setup_and((&[], &["Zoyowa's Justice"]), (&["Craw Wurm"], &[]), &["Hill Giant"])
        .on_top(B, &["Hill Giant"; 9])
        .library_size(B, 0)
        .start();
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Zoyowa's Justice", &[wurm]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.no();
    assert_eq!((t.hand_size(B), t.hand_size(A)), (1, 0));
}

#[test]
fn unidentified_hovership_and_fear_of_impostors() {
    let mut t = duel((&[], &["Unidentified Hovership", "Disenchant"]), (&["Hill Giant"], &[]));
    t.cast(A, "Unidentified Hovership", &[]);
    t.resolve();
    let giant = t.target("Hill Giant");
    t.submit(Choice::Target(giant));
    t.resolve_all();
    assert!(t.in_exile("Hill Giant"));
    let ship = t.target("Unidentified Hovership");
    t.cast(A, "Disenchant", &[ship]);
    t.resolve();
    t.resolve();
    assert_eq!(t.asked_player(), B);

    let mut t = duel((&[], &["Hill Giant"]), (&[], &["Fear of Impostors"]));
    t.cast(A, "Hill Giant", &[]);
    t.cast(B, "Fear of Impostors", &[]);
    t.resolve();
    let spell = Target::Object(t.game.stack()[0].id);
    t.submit(Choice::Target(spell));
    t.resolve();
    assert_eq!(t.asked_player(), A);
    assert!(t.in_graveyard(A, "Hill Giant"));
}

/// One of each player, and each of them gets a card for it.
#[test]
fn unexplained_absence() {
    let mut t = duel((&["Goblin Piker"], &["Unexplained Absence"]), (&["Hill Giant"], &[]));
    let (piker, giant) = (t.target("Goblin Piker"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Unexplained Absence", &[piker, giant]);
    let of = |p| {
        let mut all = t.game.battlefield().iter();
        all.any(|o| t.game.object(*o).unwrap().face_down.is_some() && t.game.controller(*o) == Some(p))
    };
    assert!(of(A) && of(B));
}

#[test]
fn vial_smasher_the_fierce() {
    let mut t = duel(
        (&["Vial Smasher the Fierce"], &["Hill Giant", "Craw Wurm"]),
        (&["Elspeth Resplendent"], &[]),
    );
    t.cast(A, "Hill Giant", &[]);
    t.resolve();
    choose(&mut t, "Elspeth Resplendent");
    assert_eq!((counters(&t, "Elspeth Resplendent", "loyalty"), t.life(B)), (1, 20));
    t.resolve_all();
    t.cast(A, "Craw Wurm", &[]);
    assert_eq!(stack(&t), 1);
}

/// The type is still known after it was given up.
#[test]
fn dawn_blessed_pennant() {
    let mut t = setup_and(
        (&[], &["Dawn-Blessed Pennant"]),
        (&[], &[]),
        &["Goblin Piker", "Hill Giant"],
    );
    t.seat(A).graveyard = vec!["Goblin Piker".into(), "Hill Giant".into()];
    let mut t = t.start();
    t.cast(A, "Dawn-Blessed Pennant", &[]);
    t.resolve();
    word(&mut t, "Goblin");
    let it = dead(&t, A, "Goblin Piker");
    t.activate(A, "Dawn-Blessed Pennant", &[it]);
    t.resolve_all();
    assert!(t.holds(A, "Goblin Piker"));
}

/// Overloaded it counters all that others cast, but not what can't be countered.
#[test]
fn counterflux() {
    let mut t = duel(
        (&[], &["Counterflux", "Shock"]),
        (&[], &["Divination", "Shock", "Dovin's Veto"]),
    );
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.cast(B, "Shock", &[Target::Player(A)]);
    let shock = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(B, "Dovin's Veto", &[shock]);
    t.cast_by(A, "Counterflux", "overload");
    t.resolve();
    assert_eq!((stack(&t), grave(&t, B)), (2, 1));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 18));
}

/// Abilities count as well, and what couldn't be countered doesn't.
#[test]
fn glen_elendras_answer() {
    let mut t = duel(
        (&["Prodigal Sorcerer"], &["Glen Elendra's Answer"]),
        (&["Prodigal Sorcerer"], &["Shock", "Dovin's Veto"]),
    );
    t.cast(B, "Shock", &[Target::Player(A)]);
    let shock = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(B, "Dovin's Veto", &[shock]);
    let hers = t
        .all_on_field("Prodigal Sorcerer")
        .into_iter()
        .find(|o| t.game.controller(*o) == Some(B))
        .unwrap();
    t.give_priority(B);
    let ping = t.activations_of(hers)[0].clone();
    t.submit(ping);
    t.submit(at(A));
    t.cast(A, "Glen Elendra's Answer", &[]);
    t.resolve();
    assert_eq!((stack(&t), mine(&t, A, "Faerie")), (1, 2));
}

/// Its caster's own spells too, but not itself.
#[test]
fn swift_silence() {
    let mut t = duel((&[], &["Swift Silence", "Shock"]), (&[], &["Shock"]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.cast(A, "Swift Silence", &[]);
    t.resolve();
    assert_eq!((stack(&t), t.hand_size(A), t.life(A), t.life(B)), (0, 2, 20, 20));
}

#[test]
fn summary_dismissal() {
    let mut t = duel((&[], &["Summary Dismissal"]), (&["Prodigal Sorcerer"], &["Shock"]));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.activate(B, "Prodigal Sorcerer", &[Target::Player(A)]);
    t.cast(A, "Summary Dismissal", &[]);
    t.resolve();
    assert_eq!(
        (stack(&t), t.in_exile("Shock"), grave(&t, A), t.life(A)),
        (0, true, 1, 20)
    );
}

/// Each of them is paid for on its own.
#[test]
fn whirlwind_denial() {
    let mut t = duel((&[], &["Whirlwind Denial"]), (&["Prodigal Sorcerer"], &["Shock"]));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.activate(B, "Prodigal Sorcerer", &[Target::Player(A)]);
    t.cast(A, "Whirlwind Denial", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.yes();
    t.submit(Choice::AutoPay);
    t.no();
    assert_eq!(stack(&t), 1);
}

/// As many as were looked at, not as many as the scrying was for.
#[test]
fn elvish_mariner() {
    for (library, most) in [(5, 2), (1, 1)] {
        let mut t = setup_and(
            (&["Elvish Mariner"], &["Preordain"]),
            (&["Hill Giant", "Craw Wurm"], &[]),
            &[],
        )
        .library_size(A, library)
        .start();
        t.cast(A, "Preordain", &[]);
        t.resolve();
        to_targets(&mut t);
        choose(&mut t, "Hill Giant");
        if most == 2 {
            choose(&mut t, "Craw Wurm");
        }
        finish(&mut t, true);
        assert_eq!(
            (t.object("Hill Giant").tapped, t.object("Craw Wurm").tapped),
            (true, most == 2)
        );
    }
}

#[test]
fn elrond_master_of_healing() {
    let mut t = duel(
        (&["Elrond, Master of Healing", "Hill Giant"], &["Preordain"]),
        (&[], &["Shock", "Shock"]),
    );
    t.cast(A, "Preordain", &[]);
    t.resolve();
    to_targets(&mut t);
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    finish(&mut t, true);
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    let hand = t.hand_size(A);
    for (name, more) in [("Elrond, Master of Healing", 0), ("Hill Giant", 1)] {
        let it = t.target(name);
        t.cast(B, "Shock", &[it]);
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), hand + more);
    }
}

/// Three mana are three cards to look at, and no mana is no card.
#[test]
fn karn_living_legacy() {
    for x in [0, 3] {
        let mut t = duel((&["Karn, Living Legacy"], &[]), (&[], &[]));
        t.give_priority(A);
        let it = t.activations("Karn, Living Legacy").pop().unwrap();
        t.submit(it);
        t.resolve();
        match x {
            0 => t.no(),
            _ => {
                t.yes();
                t.submit(Choice::Number(x));
            }
        }
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), (x > 0) as usize);
    }
}

/// Another player's Warrior gives that player the token.
#[test]
fn najeela_the_blade_blossom() {
    let mut t = duel(
        (&["Najeela, the Blade-Blossom"], &[]),
        (&["Goblin Piker", "Hill Giant"], &[]),
    );
    t.go_to_turn(2, Step::BeginCombat);
    hits(&mut t, &["Goblin Piker", "Hill Giant"], A);
    assert_eq!(stack(&t), 1);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.yes();
    assert_eq!(mine(&t, B, "Warrior"), 1);
    unblocked(&mut t);
    assert_eq!(t.life(A), 20 - 2 - 3 - 1);
}

#[test]
fn niv_mizzet_ghost_counsel() {
    let mut t = duel((&["Niv-Mizzet, Ghost Counsel"], &["Angel's Mercy"]), (&[], &[]));
    t.cast(A, "Angel's Mercy", &[]);
    t.resolve();
    assert_eq!(t.life(A), 27);
    t.resolve();
    t.yes();
    assert_eq!((t.life(A), t.hand_size(A)), (20, 7));
}

/// Only what was milled this turn, and only one of them.
#[test]
fn raul_trouble_shooter() {
    let mut t =
        setup_and((&["Raul, Trouble Shooter"], &[]), (&[], &[]), &["Shock", "Divination"]).on_top(A, &["Shock"]);
    t.seat(A).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    let castable = |t: &Table| {
        t.options()
            .iter()
            .filter(|c| matches!(c, Choice::CastAs { .. } | Choice::Cast(_)))
            .count()
    };
    assert_eq!(castable(&t), 0);
    t.activate(A, "Raul, Trouble Shooter", &[]);
    t.resolve_all();
    t.give_priority(A);
    cast_from_anywhere(&mut t, "Shock");
    t.submit(at(B));
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(B), castable(&t)), (18, 0));
}

/// Two life for each time before, and never more mana.
#[test]
fn liesa_shroud_of_dusk() {
    let mut t = setup_and((&[], &[]), (&[], &["Murder"]), &["Liesa, Shroud of Dusk"])
        .commanders(A, &["Liesa, Shroud of Dusk"])
        .start();
    let life = t.life(A);
    let tapped = |t: &Table| {
        t.game
            .battlefield()
            .iter()
            .filter(|o| t.game.object(**o).unwrap().tapped)
            .count()
    };
    t.cast_commander(A, "Liesa, Shroud of Dusk");
    assert_eq!((t.life(A), tapped(&t)), (life, 5));
    t.resolve_all();
    let it = t.target("Liesa, Shroud of Dusk");
    t.cast(B, "Murder", &[it]);
    finish(&mut t, true);
    let before = tapped(&t);
    t.cast_commander(A, "Liesa, Shroud of Dusk");
    assert_eq!((t.life(A), tapped(&t)), (life - 2, before + 5));
}

/// The card comes from the other library, and its owner pays for its death.
#[test]
fn thieving_amalgam() {
    let mut t = setup_and((&["Thieving Amalgam"], &["Murder"]), (&[], &[]), &["Hill Giant"])
        .on_top(B, &["Hill Giant"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    let it = *t
        .game
        .battlefield()
        .iter()
        .find(|o| t.game.object(**o).unwrap().face_down.is_some())
        .unwrap();
    assert_eq!((t.game.controller(it), t.game.object(it).unwrap().owner), (Some(A), B));
    t.cast(A, "Murder", &[Target::Object(it)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.in_graveyard(B, "Hill Giant")), (22, 18, true));
}

#[test]
fn copycrook() {
    let mut t = duel((&[], &["Copycrook", "Murder"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast(A, "Copycrook", &[]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    t.cast(A, "Murder", &[giant]);
    t.resolve_all();
    t.go_to_turn(3, Step::BeginCombat);
    hits(&mut t, &["Hill Giant"], B);
    assert_eq!(stack(&t), 1);
}

/// What it exiled pays for the one ability or comes back with the other.
#[test]
fn shelob_dread_weaver() {
    let mut t = duel(
        (&["Shelob, Dread Weaver"], &["Murder", "Shock"]),
        (&["Hill Giant", "Goblin Piker"], &[]),
    );
    for (spell, name) in [("Murder", "Hill Giant"), ("Shock", "Goblin Piker")] {
        let it = t.target(name);
        t.cast(A, spell, &[it]);
        t.resolve_all();
        assert!(t.in_exile(name));
    }
    let all = t.activations("Shelob, Dread Weaver");
    t.submit(all[0].clone());
    choose(&mut t, "Goblin Piker");
    pay(&mut t);
    t.resolve_all();
    assert_eq!(
        (
            t.in_graveyard(B, "Goblin Piker"),
            t.pt("Shelob, Dread Weaver"),
            t.hand_size(A)
        ),
        (true, (5, 5), 1)
    );
    let last = t.activations("Shelob, Dread Weaver").pop().unwrap();
    t.submit(last);
    t.submit(Choice::Number(4));
    let it = t.options()[0].clone();
    assert!(matches!(it, Choice::Target(_)) && t.options().len() == 1);
    t.submit(it);
    pay(&mut t);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Hill Giant"), t.object("Hill Giant").tapped), (1, true));
}

/// A loyalty counter of any planeswalker is a card.
#[test]
fn chandra_legacy_of_fire() {
    let mut t = duel(
        (&["Chandra, Legacy of Fire", "Elspeth Resplendent", "Hill Giant"], &[]),
        (&[], &[]),
    );
    t.give_priority(A);
    let zero = t.activations("Chandra, Legacy of Fire").pop().unwrap();
    t.submit(zero);
    t.resolve();
    let walkers = t.options().iter().filter(|c| **c != Choice::Done).count();
    assert_eq!(walkers, 2);
    choose(&mut t, "Chandra, Legacy of Fire");
    choose(&mut t, "Elspeth Resplendent");
    t.until(|t| t.has_priority());
    assert_eq!(counters(&t, "Elspeth Resplendent", "loyalty"), 4);
    assert!(t.in_exile("Pebble") && t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
}

/// Cards put there from anywhere, but no tokens and no other kinds of cards.
#[test]
fn the_mycotyrant() {
    let mut t = duel(
        (
            &["The Mycotyrant", "Goblin Piker", "Hill Giant"],
            &["Shock", "Shock", "Divination"],
        ),
        (&["Craw Wurm"], &["Murder"]),
    );
    assert_eq!(t.pt("The Mycotyrant"), (1, 1));
    let piker = t.target("Goblin Piker");
    t.cast(A, "Shock", &[piker]);
    t.resolve_all();
    let giant = t.target("Hill Giant");
    t.cast(B, "Murder", &[giant]);
    t.resolve_all();
    t.go_to_turn(1, Step::End);
    t.resolve_all();
    assert_eq!((t.all_on_field("Fungus").len(), t.pt("The Mycotyrant")), (2, (3, 3)));
}

#[test]
fn mindblade_render() {
    let mut t = duel((&["Mindblade Render", "Goblin Piker"], &[]), (&[], &[]));
    t.attack(&["Mindblade Render", "Goblin Piker"]);
    unblocked(&mut t);
    t.resolve_all();
    // Both are Warriors, and there is one card.
    assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (19, 17, 1));
}

/// Spells are sources as well, and each source counts.
#[test]
fn michiko_konda() {
    let mut t = duel((&["Michiko Konda, Truth Seeker"], &[]), (&["Hill Giant"], &["Shock"]));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve();
    assert_eq!(stack(&t), 1);
    t.resolve();
    assert_eq!((t.asked_player(), t.asked().as_str()), (B, "sacrifice"));
    choose(&mut t, "Hill Giant");
    assert!(!t.lives("Hill Giant"));
}

/// The other one is weaker after the card has been discarded.
#[test]
fn kamiz_obscura_oculus() {
    let mut t = duel(
        (
            &["Kamiz, Obscura Oculus", "Hill Giant", "Goblin Piker", "Craw Wurm"],
            &["Shock"],
        ),
        (&[], &[]),
    );
    t.attack(&["Kamiz, Obscura Oculus", "Hill Giant", "Goblin Piker", "Craw Wurm"]);
    choose(&mut t, "Kamiz, Obscura Oculus");
    t.resolve();
    choose(&mut t, "Shock");
    // Kamiz is 3/5 now, which leaves only the 2/1.
    t.until(|t| t.has_priority());
    unblocked(&mut t);
    assert_eq!(t.life(B), 20 - 3 - 3 - 6 - 2 * 2);
}

/// One after the other: 2, 4, 8, 16.
#[test]
fn exponential_growth() {
    let mut t = duel((&["Goblin Piker"], &["Exponential Growth"]), (&[], &[]));
    t.give_priority(A);
    let card = t.in_hand(A, "Exponential Growth");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Number(3));
    choose(&mut t, "Goblin Piker");
    pay(&mut t);
    t.resolve();
    assert_eq!(t.pt("Goblin Piker"), (16, 1));
}

/// Whoever has to pay for the X of a spell doesn't choose what it is.
#[test]
fn unless_they_pay_x() {
    for (name, mode, x, price) in [
        ("Thassa's Intervention", Some(1), 2, 4),
        ("Clash of Wills", None, 3, 3),
        ("Syncopate", None, 3, 3),
        ("Syncopate", None, 0, 0),
        ("Thassa's Intervention", Some(1), 15, 30),
    ] {
        let mut t = duel((&[], &[name]), (&[], &["Shock"]));
        t.cast(B, "Shock", &[Target::Player(A)]);
        let before = untapped(&t, B);
        t.give_priority(A);
        let card = t.in_hand(A, name);
        t.submit(Choice::Cast(card));
        if let Some(mode) = mode {
            t.submit(Choice::Mode(mode));
        }
        t.submit(Choice::Number(x));
        choose(&mut t, "Shock");
        pay(&mut t);
        t.resolve();
        let pays = price <= before;
        assert!(!t.options().iter().any(|c| matches!(c, Choice::Number(_))));
        if pays {
            t.yes();
            if price > 0 {
                pay(&mut t);
            }
            assert_eq!(untapped(&t, B), before - price);
        }
        t.resolve_all();
        assert_eq!(t.life(A), if pays { 18 } else { 20 }, "{name} {x}");
    }
}

/// All of that name, each of them once.
#[test]
fn rat_king_verminister() {
    let mut t = setup_and(
        (
            &[
                "Rat King, Verminister",
                "Ravenous Rats",
                "Ravenous Rats",
                "Typhoid Rats",
            ],
            &[],
        ),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm"],
    );
    t.seat(A).graveyard = ["Hill Giant", "Craw Wurm", "Hill Giant"].map(String::from).to_vec();
    let mut t = t.start();
    t.go_to_turn(3, Step::PrecombatMain);
    let it = dead(&t, A, "Hill Giant");
    t.give_priority(A);
    let all = t.activations("Rat King, Verminister");
    t.submit(all[0].clone());
    t.submit(Choice::Target(it));
    for name in ["Ravenous Rats", "Ravenous Rats", "Typhoid Rats"] {
        choose(&mut t, name);
    }
    t.resolve_all();
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, A, "Craw Wurm")), (2, 0));
    assert!(t
        .all_on_field("Hill Giant")
        .iter()
        .all(|o| t.game.object(*o).unwrap().tapped));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Rat"), t.pt("Rat King, Verminister")), (1, (2, 2)));
}

/// One of each opponent, and the power of them all.
#[test]
fn havoc_eater() {
    let mut t = setup_and(
        (&[], &["Havoc Eater"]),
        (&["Hill Giant", "Goblin Piker"], &[]),
        &["Craw Wurm"],
    )
    .players(3)
    .field(PlayerId(2), &["Craw Wurm"])
    .start();
    t.cast(A, "Havoc Eater", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    assert!(!t
        .options()
        .iter()
        .any(|c| *c == Choice::Target(Target::Object(t.on_field("Goblin Piker")))));
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!(counters(&t, "Havoc Eater", "+1/+1"), 9);
}

#[test]
fn lily_bowen() {
    let mut t = duel((&["Lily Bowen, Raging Grandma"], &[]), (&[], &[]));
    for (turn, size, life) in [(3, 4, 20), (5, 8, 20), (7, 16, 20), (9, 32, 20), (11, 1, 51)] {
        t.go_to_turn(turn, Step::Upkeep);
        t.resolve_all();
        assert_eq!((t.pt("Lily Bowen, Raging Grandma").0, t.life(A)), (size, life));
    }
}

/// The card is replaced only if one is chosen.
#[test]
fn vendilion_clique() {
    for takes in [true, false] {
        let mut t = duel((&[], &["Vendilion Clique"]), (&[], &["Shock"]));
        t.cast(A, "Vendilion Clique", &[]);
        t.resolve();
        t.submit(at(B));
        t.resolve();
        let seen = t.options()[0].clone();
        t.submit(seen);
        match takes {
            true => choose(&mut t, "Shock"),
            false => t.submit(Choice::Done),
        }
        t.until(|t| t.has_priority());
        assert_eq!((t.hand_size(B), t.holds(B, "Shock")), (1, !takes));
    }
}

#[test]
fn slime_against_humanity() {
    let mut t = setup_and(
        (&[], &["Slime Against Humanity", "Slime Against Humanity"]),
        (&[], &[]),
        &["Scavenging Ooze"],
    );
    t.seat(A).graveyard = vec!["Scavenging Ooze".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Slime Against Humanity", &[]);
    assert_eq!(t.pt("Ooze"), (3, 3));
    t.cast_and_resolve(A, "Slime Against Humanity", &[]);
    let mut all: Vec<i32> = t
        .all_on_field("Ooze")
        .iter()
        .map(|o| t.game.object(*o).unwrap().counters["+1/+1"] as i32)
        .collect();
    all.sort();
    assert_eq!(all, [3, 4]);
}

#[test]
fn guiltfeeder() {
    let mut t = setup_and((&["Guiltfeeder"], &[]), (&[], &[]), &["Shock"]);
    t.seat(B).graveyard = vec!["Shock".into(); 3];
    let mut t = t.start();
    t.attack(&["Guiltfeeder"]);
    unblocked(&mut t);
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

#[test]
fn nissa_of_shadowed_boughs() {
    let mut t = setup_and((&["Nissa of Shadowed Boughs"], &["Forest"]), (&[], &[]), &["Craw Wurm"]);
    t.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    let forest = t.in_hand(A, "Forest");
    t.submit(Choice::PlayLand(forest));
    t.resolve_all();
    assert_eq!(counters(&t, "Nissa of Shadowed Boughs", "loyalty"), 5);
    t.give_priority(A);
    let last = t.activations("Nissa of Shadowed Boughs").pop().unwrap();
    t.submit(last);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.until(|t| t.has_priority());
    assert_eq!(t.pt("Craw Wurm"), (8, 6));
}

/// Even as the last ability of a planeswalker that had to wait for it.
#[test]
fn dack_fayden() {
    let mut t = duel(
        (&["Dack Fayden", "Hill Giant"], &["Expand the Sphere", "Shock"]),
        (&["Craw Wurm"], &[]),
    );
    for _ in 0..3 {
        t.give_priority(A);
        let up = t.activations("Dack Fayden")[0].clone();
        t.submit(up);
        t.submit(at(B));
        t.resolve_all();
        let turn = t.game.turn();
        t.go_to_turn(turn + 2, Step::PrecombatMain);
    }
    let last = t.activations("Dack Fayden").pop().unwrap();
    t.submit(last);
    t.resolve_all();
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Shock", &[wurm]);
    t.resolve();
    assert_eq!((mine(&t, A, "Craw Wurm"), stack(&t)), (1, 1));
}

/// Whoever is the target gets the mana, in the colour that was chosen.
#[test]
fn radiant_lotus() {
    let mut t = duel((&["Radiant Lotus", "Ornithopter"], &[]), (&[], &[]));
    t.give_priority(A);
    let it = t.activations("Radiant Lotus")[0].clone();
    t.submit(it);
    assert!(!t.options().contains(&Choice::Number(0)));
    t.submit(Choice::Number(2));
    t.submit(at(B));
    finish(&mut t, true);
    assert_eq!(t.game.player(B).mana.total(), 6);
}

/// The shaman protects one spell.
#[test]
fn vexing_shusher() {
    let mut t = duel((&["Vexing Shusher"], &["Shock"]), (&[], &["Dovin's Veto"]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    let shock = Target::Object(t.game.stack().last().unwrap().id);
    t.activate(A, "Vexing Shusher", &[shock]);
    t.resolve();
    t.cast(B, "Dovin's Veto", &[shock]);
    t.resolve_all();
    assert_eq!(t.life(B), 18);
}

#[test]
fn leonin_shikari() {
    let mut t = duel((&["Leonin Shikari", "Bonesplitter"], &[]), (&[], &["Shock"]));
    let it = t.target("Leonin Shikari");
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.activate(A, "Bonesplitter", &[it]);
    t.resolve();
    assert_eq!(t.pt("Leonin Shikari"), (4, 2));
}

/// Out of the graveyard, and only for the legendary ones.
#[test]
fn kaya_the_inexorable() {
    let mut t = setup_and(
        (&["Kaya the Inexorable"], &[]),
        (&[], &[]),
        &["Michiko Konda, Truth Seeker", "Hill Giant"],
    );
    t.seat(A).graveyard = vec!["Michiko Konda, Truth Seeker".into(), "Hill Giant".into()];
    let mut t = t.start();
    for _ in 0..2 {
        t.give_priority(A);
        let up = t.activations("Kaya the Inexorable")[0].clone();
        t.submit(up);
        finish(&mut t, true);
        let turn = t.game.turn();
        t.go_to_turn(turn + 2, Step::PrecombatMain);
    }
    let last = t.activations("Kaya the Inexorable").pop().unwrap();
    t.submit(last);
    t.resolve_all();
    let turn = t.game.turn();
    t.go_to_turn(turn + 2, Step::Upkeep);
    t.resolve();
    finish(&mut t, true);
    assert!(t.lives("Michiko Konda, Truth Seeker") && !t.lives("Hill Giant"));
}

/// The creature is known by what it did this turn.
#[test]
fn spear_of_heliod() {
    let mut t = duel((&["Spear of Heliod"], &[]), (&["Hill Giant", "Goblin Piker"], &[]));
    t.go_to_turn(2, Step::BeginCombat);
    hits(&mut t, &["Hill Giant"], A);
    unblocked(&mut t);
    t.give_priority(A);
    let it = t.activations("Spear of Heliod")[0].clone();
    t.submit(it);
    assert_eq!(t.options().len(), 1);
    choose(&mut t, "Hill Giant");
    pay(&mut t);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
}

/// The switch is for all creatures, and the other spells are all countered.
#[test]
fn reverse_the_polarity() {
    for mode in [0, 1, 2] {
        let mut t = duel(
            (&["Hill Giant", "Goblin Piker"], &["Reverse the Polarity"]),
            (&[], &["Shock"]),
        );
        t.cast(B, "Shock", &[Target::Player(A)]);
        t.give_priority(A);
        let card = t.in_hand(A, "Reverse the Polarity");
        t.submit(Choice::Cast(card));
        t.submit(Choice::Mode(mode));
        while !t.has_priority() {
            let last = t.options()[0].clone();
            t.submit(last);
        }
        t.resolve();
        assert_eq!(
            (stack(&t), t.pt("Goblin Piker")),
            (1 - (mode == 0) as usize, if mode == 1 { (1, 2) } else { (2, 1) })
        );
    }
}

/// For nothing if it is odd, and otherwise a card. Saying no is a card too.
#[test]
fn yennett() {
    for (name, yes, hand, size) in [
        ("Goblin Piker", true, 1, 0),
        ("Serra Angel", true, 0, 1),
        ("Serra Angel", false, 1, 0),
    ] {
        let mut t = setup_and(
            (&["Yennett, Cryptic Sovereign"], &[]),
            (&[], &[]),
            &["Goblin Piker", "Serra Angel"],
        )
        .on_top(A, &[name])
        .start();
        t.attack(&["Yennett, Cryptic Sovereign"]);
        t.resolve();
        finish(&mut t, yes);
        assert_eq!((t.hand_size(A), mine(&t, A, name)), (hand, size), "{name} {yes}");
    }
}

/// Every card with such a counter, also those of an earlier time.
#[test]
fn altair_ibn_laahad() {
    let mut t = setup_and(
        (&["Altaïr Ibn-La'Ahad"], &[]),
        (&[], &[]),
        &["Brotherhood Spy", "Combustion Man"],
    );
    t.seat(A).graveyard = vec!["Brotherhood Spy".into(), "Combustion Man".into()];
    let mut t = t.start();
    for (turn, name, many) in [(1, "Brotherhood Spy", 1), (3, "Combustion Man", 2)] {
        t.go_to_turn(turn, Step::BeginCombat);
        hits(&mut t, &["Altaïr Ibn-La'Ahad"], B);
        choose(&mut t, name);
        t.resolve();
        let tokens = |t: &Table| mine(t, A, "Brotherhood Spy") + mine(t, A, "Combustion Man");
        t.until(|t| t.has_priority());
        assert_eq!(tokens(&t), many);
        t.to(Step::PostcombatMain);
        assert_eq!(tokens(&t), 0);
    }
}

/// Damage from everywhere this turn, and not only what killed it.
#[test]
fn tangled_colony() {
    let mut t = duel(
        (&["Tangled Colony", "Glorious Anthem"], &["Shock", "Shock"]),
        (&[], &[]),
    );
    let it = t.target("Tangled Colony");
    for _ in 0..2 {
        t.cast(A, "Shock", &[it]);
        t.resolve();
    }
    t.resolve_all();
    assert_eq!(mine(&t, A, "Rat"), 4);
}

#[test]
fn needle_drop() {
    let mut t = duel((&[], &["Shock", "Needle Drop"]), (&["Hill Giant", "Goblin Piker"], &[]));
    let giant = t.target("Hill Giant");
    assert!(!t.castable("Needle Drop"));
    t.cast(A, "Shock", &[giant]);
    t.resolve_all();
    t.give_priority(A);
    let card = t.in_hand(A, "Needle Drop");
    t.submit(Choice::Cast(card));
    assert_eq!(t.options(), &[Choice::Target(giant)]);
    t.submit(Choice::Target(giant));
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.lives("Hill Giant"), t.hand_size(A)), (false, 1));

    let mut t = duel((&[], &["Shock", "Needle Drop"]), (&[], &[]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    t.cast(A, "Needle Drop", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// Only from libraries and only this turn, whoever owned them.
#[test]
fn coram_the_undertaker() {
    let mut t = setup_and(
        (&["Coram, the Undertaker"], &[]),
        (&[], &[]),
        &["Shock", "Craw Wurm", "Divination"],
    )
    .on_top(B, &["Shock"]);
    t.seat(B).graveyard = vec!["Divination".into(), "Craw Wurm".into()];
    let mut t = t.start();
    assert_eq!(t.pt("Coram, the Undertaker"), (6, 5));
    t.attack(&["Coram, the Undertaker"]);
    t.resolve_all();
    t.to(Step::PostcombatMain);
    cast_from_anywhere(&mut t, "Shock");
    t.submit(at(B));
    pay(&mut t);
    t.resolve_all();
    let others = t
        .options()
        .iter()
        .filter(|c| matches!(c, Choice::Cast(_) | Choice::CastAs { .. }))
        .count();
    let lands = t.options().iter().filter(|c| matches!(c, Choice::PlayLand(_))).count();
    assert_eq!((others, lands), (0, 1));
}

/// The card comes back only if it went into the graveyard of whoever controls Saffi.
#[test]
fn saffi_eriksdotter() {
    for (name, back) in [("Hill Giant", true), ("Craw Wurm", false)] {
        let mut t = duel(
            (&["Saffi Eriksdotter", "Hill Giant"], &["Murder"]),
            (&["Craw Wurm"], &[]),
        );
        let it = t.target(name);
        t.activate(A, "Saffi Eriksdotter", &[it]);
        t.resolve();
        t.cast(A, "Murder", &[it]);
        t.resolve_all();
        assert_eq!(t.lives(name), back);
    }
}

#[test]
fn vraska_the_unseen() {
    let mut t = duel((&["Vraska the Unseen"], &[]), (&["Hill Giant", "Goblin Piker"], &[]));
    let walker = t.target("Vraska the Unseen");
    t.give_priority(A);
    let up = t.activations("Vraska the Unseen")[0].clone();
    t.submit(up);
    t.resolve_all();
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(walker, &["Hill Giant"]);
    unblocked(&mut t);
    t.resolve_all();
    assert_eq!((t.lives("Hill Giant"), t.lives("Goblin Piker")), (false, true));
    assert_eq!(counters(&t, "Vraska the Unseen", "loyalty"), 3);
}

/// Three life and a card on top of the mana.
#[test]
fn demonic_embrace() {
    let mut t = setup_and((&["Hill Giant"], &["Shock"]), (&[], &[]), &["Demonic Embrace"]);
    t.seat(A).graveyard = vec!["Demonic Embrace".into()];
    let mut t = t.start();
    let before = untapped(&t, A);
    cast_from_anywhere(&mut t, "Demonic Embrace");
    while !t.has_priority() {
        let first = t.options()[0].clone();
        t.submit(first);
    }
    t.resolve_all();
    assert_eq!(
        (t.life(A), t.hand_size(A), untapped(&t, A), t.pt("Hill Giant")),
        (17, 0, before - 2, (6, 4))
    );
}

/// Two of the modes, and one of them goes on next turn.
#[test]
fn season_of_the_bold() {
    let mut t = duel((&[], &["Season of the Bold", "Divination"]), (&["Goblin Piker"], &[]));
    t.give_priority(A);
    let card = t.in_hand(A, "Season of the Bold");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Mode(1));
    t.submit(Choice::Mode(2));
    while !t.has_priority() {
        let first = t.options()[0].clone();
        t.submit(first);
    }
    t.resolve();
    assert!(t.in_exile("Pebble") && t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
    let piker = t.target("Goblin Piker");
    t.cast(A, "Divination", &[piker]);
    t.resolve();
    assert!(!t.lives("Goblin Piker"));
}

/// The bigger of the two until the end of the turn.
#[test]
fn scion_of_the_ur_dragon() {
    let mut t = setup_and((&["Scion of the Ur-Dragon"], &[]), (&[], &[]), &["Shivan Dragon"])
        .on_top(A, &["Shivan Dragon"])
        .start();
    t.activate(A, "Scion of the Ur-Dragon", &[]);
    t.resolve();
    choose(&mut t, "Shivan Dragon");
    t.until(|t| t.has_priority());
    assert!(t.lives("Shivan Dragon") && t.in_graveyard(A, "Shivan Dragon"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.lives("Scion of the Ur-Dragon"));
}

/// Its controller decides between the damage and the permanent.
#[test]
fn combustion_man() {
    for pays in [true, false] {
        let mut t = duel((&["Combustion Man"], &[]), (&["Hill Giant"], &[]));
        t.attack(&["Combustion Man"]);
        choose(&mut t, "Hill Giant");
        t.resolve();
        assert_eq!(t.asked_player(), B);
        if pays {
            t.yes()
        } else {
            t.no()
        }
        assert_eq!(
            (t.life(B), t.lives("Hill Giant")),
            if pays { (16, true) } else { (20, false) }
        );
    }
}

#[test]
fn katilda_and_what_becomes_of_her() {
    let mut t = duel(
        (
            &["Katilda, Dawnhart Martyr", "Glorious Anthem", "Hill Giant"],
            &["Murder"],
        ),
        (&[], &[]),
    );
    assert_eq!(t.pt("Katilda, Dawnhart Martyr"), (3, 3));
    let it = t.target("Katilda, Dawnhart Martyr");
    t.cast(A, "Murder", &[it]);
    t.resolve_all();
    let giant = t.target("Hill Giant");
    t.cast_by_at(A, "Katilda's Rising Dawn", "disturb", &[giant]);
    t.resolve_all();
    // The Aura, which is an enchantment, and the Anthem, which helps as well.
    assert_eq!(t.pt("Hill Giant"), (6, 6));
}

#[test]
fn gerrards_hourglass_pendant() {
    let mut t = setup_and(
        (&["Gerrard's Hourglass Pendant", "Hill Giant"], &["Murder"]),
        (&[], &[]),
        &["Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    t.resolve_all();
    t.activate(A, "Gerrard's Hourglass Pendant", &[]);
    t.resolve_all();
    assert_eq!(
        (
            t.lives("Hill Giant"),
            t.lives("Craw Wurm"),
            t.in_exile("Gerrard's Hourglass Pendant")
        ),
        (true, false, true)
    );
}

#[test]
fn battle_for_bretagard() {
    let mut t = duel((&[], &["Battle for Bretagard"]), (&[], &[]));
    t.cast_and_resolve(A, "Battle for Bretagard", &[]);
    t.resolve_all();
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve();
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Human Warrior"), mine(&t, A, "Elf Warrior")), (2, 2));
}

#[test]
fn sidequest_catch_a_fish() {
    for (name, found) in [("Ornithopter", true), ("Shock", false)] {
        let mut t = setup_and(
            (&["Sidequest: Catch a Fish"], &[]),
            (&[], &[]),
            &["Ornithopter", "Shock"],
        )
        .on_top(A, &[name])
        .start();
        t.go_to_turn(2, Step::Upkeep);
        t.go_to_turn(3, Step::Upkeep);
        t.resolve();
        finish(&mut t, true);
        assert_eq!(
            (t.holds(A, name), t.all_on_field("Food").len()),
            (found, found as usize)
        );
        assert_eq!(t.lives("Cooking Campsite"), found);
    }
}

/// Two snow mana are enough for a card of two.
#[test]
fn blood_on_the_snow() {
    let snow = ["Snow-Covered Swamp"; 2];
    let mut t = setup_and(
        (&snow, &["Blood on the Snow"]),
        (&["Hill Giant"], &[]),
        &["Goblin Piker", "Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Goblin Piker".into(), "Craw Wurm".into()];
    let mut t = t.start();
    t.give_priority(A);
    for swamp in t.all_on_field("Snow-Covered Swamp") {
        let tap = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::TapForMana { object, .. } if *object == swamp))
            .unwrap()
            .clone();
        t.submit(tap);
    }
    let card = t.in_hand(A, "Blood on the Snow");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Mode(0));
    pay(&mut t);
    t.resolve();
    finish(&mut t, true);
    assert_eq!(
        (t.lives("Hill Giant"), t.lives("Goblin Piker"), t.lives("Craw Wurm")),
        (false, true, false)
    );
}

/// Out of the graveyard of the player that was hit, and into the attack.
#[test]
fn shark_shredder() {
    let mut t = setup_and(
        (&["Shark Shredder, Killer Clone"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant"],
    );
    t.seat(A).graveyard = vec!["Hill Giant".into()];
    t.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    t.attack(&["Shark Shredder, Killer Clone"]);
    t.until(|t| t.options().iter().any(|c| matches!(c, Choice::Target(_))));
    assert_eq!(t.options().iter().filter(|c| matches!(c, Choice::Target(_))).count(), 1);
    choose(&mut t, "Craw Wurm");
    t.resolve();
    assert_eq!((mine(&t, A, "Craw Wurm"), t.object("Craw Wurm").tapped), (1, true));
    // The first strike is over, so it deals its damage as well.
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20 - 4 - 6);
}

/// A creature that is an enchantment joins the attack.
#[test]
fn summoners_grimoire() {
    for (name, attacks) in [("Nyxborn Rollicker", true), ("Hill Giant", false)] {
        let mut t = duel((&["Goblin Piker", "Summoner's Grimoire"], &[name]), (&[], &[]));
        let piker = t.target("Goblin Piker");
        t.activate(A, "Summoner's Grimoire", &[piker]);
        t.resolve();
        t.attack(&["Goblin Piker"]);
        t.resolve();
        choose(&mut t, name);
        t.until(|t| t.has_priority());
        assert_eq!((t.lives(name), t.object(name).tapped), (true, attacks));
    }
}

#[test]
fn hourglass_of_the_lost() {
    let mut t = setup_and(
        (&["Hourglass of the Lost"], &[]),
        (&[], &[]),
        &["Ornithopter", "Shock", "Hill Giant"],
    );
    t.seat(A).graveyard = ["Ornithopter", "Hill Giant", "Ornithopter", "Shock"]
        .map(String::from)
        .to_vec();
    let mut t = t.start();
    t.give_priority(A);
    let it = t.activations("Hourglass of the Lost").pop().unwrap();
    t.submit(it);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Ornithopter"), t.lives("Hill Giant")), (2, false));
}

/// Another creature has to die first, and it doesn't count itself.
#[test]
fn ebondeath_dracolich() {
    let mut t = setup_and(
        (&["Hill Giant", "Ebondeath, Dracolich"], &["Murder", "Murder"]),
        (&[], &[]),
        &[],
    );
    t.seat(A).graveyard = vec![];
    let mut t = t.start();
    let castable = |t: &Table| {
        let it = |c: &Choice| match c {
            Choice::Cast(o) | Choice::CastAs { object: o, .. } => t.game.name(*o).starts_with("Ebondeath"),
            _ => false,
        };
        t.options().iter().any(it)
    };
    for (name, can) in [("Ebondeath, Dracolich", false), ("Hill Giant", true)] {
        let it = t.target(name);
        t.cast(A, "Murder", &[it]);
        t.resolve_all();
        t.give_priority(A);
        assert_eq!(castable(&t), can);
    }
}

#[test]
fn varchild() {
    let mut t = setup((&["Varchild, Betrayer of Kjeldor"], &["Murder"]), (&[], &[]))
        .players(3)
        .start();
    hits(&mut t, &["Varchild, Betrayer of Kjeldor"], B);
    unblocked(&mut t);
    t.resolve_all();
    assert_eq!(mine(&t, B, "Survivor"), 3);
    t.go_to_turn(2, Step::BeginCombat);
    t.go_to_attackers();
    let others = |c: &Choice| matches!(c, Choice::Attack { defender, .. } if *defender == Target::Player(PlayerId(2)));
    assert_eq!(
        t.options()
            .iter()
            .filter(|c| matches!(c, Choice::Attack { .. }))
            .count(),
        3
    );
    assert_eq!(t.options().iter().filter(|c| others(c)).count(), 3);
    t.submit(Choice::Done);
    let it = t.target("Varchild, Betrayer of Kjeldor");
    t.cast(A, "Murder", &[it]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Survivor"), mine(&t, B, "Survivor")), (3, 0));
}

/// Each mode once, and the last one turns her over.
#[test]
fn henrika_domnathi() {
    let mut t = duel((&["Henrika Domnathi"], &[]), (&["Hill Giant"], &[]));
    let is_mode = |c: &Choice| matches!(c, Choice::Mode(_));
    for (turn, mode, left) in [(1, 1, 3), (3, 2, 2), (5, 0, 0)] {
        t.go_to_turn(turn, Step::PrecombatMain);
        while t.game.step() == Step::PrecombatMain || !t.has_priority() && !t.options().iter().any(is_mode) {
            t.pass();
        }
        assert_eq!(t.options().iter().filter(|c| is_mode(c)).count(), left);
        if left > 0 {
            t.submit(Choice::Mode(mode));
            t.resolve_all();
        }
    }
    assert!(t.lives("Henrika, Infernal Seer") && t.lives("Hill Giant"));
    assert_eq!(t.life(A), 19);
}

/// Two creatures die, and she still turns over only once.
#[test]
fn archangel_avacyn() {
    let mut t = duel(
        (
            &["Archangel Avacyn", "Hill Giant", "Goblin Piker"],
            &["Shock", "Murder"],
        ),
        (&["Ornithopter"], &[]),
    );
    for (spell, name) in [("Shock", "Goblin Piker"), ("Murder", "Hill Giant")] {
        let it = t.target(name);
        t.cast(A, spell, &[it]);
        t.resolve_all();
    }
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    assert!(t.lives("Avacyn, the Purifier") && !t.lives("Ornithopter"));
    assert_eq!(t.life(B), 17);
}

/// By the power that each player lost.
#[test]
fn oversimplify() {
    let mut t = duel(
        (&["Hill Giant", "Goblin Piker"], &["Oversimplify"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Oversimplify", &[]);
    let size = |p| {
        let all = t
            .all_on_field("Fractal")
            .into_iter()
            .filter(|o| t.game.controller(*o) == Some(p));
        all.map(|o| t.game.object(o).unwrap().counters["+1/+1"])
            .collect::<Vec<_>>()
    };
    assert_eq!((size(A), size(B)), (vec![5], vec![6]));
}

#[test]
fn cosmic_rebirth() {
    for (name, asked, yes, lives) in [
        ("Goblin Piker", true, true, true),
        ("Goblin Piker", true, false, false),
        ("Craw Wurm", false, false, false),
    ] {
        let mut t = setup_and((&[], &["Cosmic Rebirth"]), (&[], &[]), &[name]);
        t.seat(A).graveyard = vec![name.into()];
        let mut t = t.start();
        let it = dead(&t, A, name);
        t.cast(A, "Cosmic Rebirth", &[it]);
        t.resolve();
        assert_eq!(t.options().contains(&Choice::Yes), asked);
        if asked {
            if yes {
                t.yes()
            } else {
                t.no()
            }
        }
        assert_eq!((t.lives(name), t.holds(A, name), t.life(A)), (lives, !lives, 23));
    }
}

#[test]
fn lost_in_the_maze() {
    let mut t = duel(
        (&["Goblin Piker"], &["Lost in the Maze"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.give_priority(A);
    let card = t.in_hand(A, "Lost in the Maze");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Number(2));
    pay(&mut t);
    t.resolve();
    choose(&mut t, "Goblin Piker");
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(t.object("Goblin Piker").tapped && t.object("Hill Giant").tapped && !t.object("Craw Wurm").tapped);
    assert_eq!(
        (counters(&t, "Goblin Piker", "stun"), counters(&t, "Hill Giant", "stun")),
        (0, 1)
    );
}

/// The title makes creatures possible as well.
#[test]
fn court_of_bounty() {
    for monarch in [true, false] {
        let mut t = duel(
            (&[], &["Court of Bounty", "Hill Giant", "Forest"]),
            (&["Goblin Piker"], &[]),
        );
        t.cast_and_resolve(A, "Court of Bounty", &[]);
        t.resolve_all();
        t.go_to_turn(2, Step::BeginCombat);
        if !monarch {
            hits(&mut t, &["Goblin Piker"], A);
            unblocked(&mut t);
            t.resolve_all();
        }
        t.go_to_turn(3, Step::Upkeep);
        t.resolve();
        let giant = t.in_hand(A, "Hill Giant");
        assert_eq!(t.options().contains(&Choice::Object(giant)), monarch);
    }
}

#[test]
fn caustic_bronco() {
    for saddled in [true, false] {
        let mut t = setup_and((&["Caustic Bronco", "Hill Giant"], &[]), (&[], &[]), &["Craw Wurm"])
            .on_top(A, &["Craw Wurm"])
            .start();
        if saddled {
            t.give_priority(A);
            let it = t.activations("Caustic Bronco")[0].clone();
            t.submit(it);
            choose(&mut t, "Hill Giant");
            t.until(|t| t.has_priority());
            t.resolve_all();
        }
        t.attack(&["Caustic Bronco"]);
        t.resolve();
        assert_eq!(
            (t.life(A), t.life(B), t.holds(A, "Craw Wurm")),
            if saddled { (20, 14, true) } else { (14, 20, true) }
        );
    }
}

/// The other player's artifact creature is that player's search.
#[test]
fn arcum_dagsson() {
    let mut t = setup_and((&["Arcum Dagsson"], &[]), (&["Ornithopter"], &[]), &["Bonesplitter"])
        .on_top(B, &["Bonesplitter"])
        .start();
    let it = t.target("Ornithopter");
    t.activate(A, "Arcum Dagsson", &[it]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.yes();
    choose(&mut t, "Bonesplitter");
    t.until(|t| t.has_priority());
    assert_eq!((t.lives("Ornithopter"), mine(&t, B, "Bonesplitter")), (false, 1));
}

#[test]
fn erebos_s_intervention() {
    let mut t = setup_and((&[], &["Erebos's Intervention"]), (&[], &[]), &["Shock"]);
    t.seat(A).graveyard = vec!["Shock".into(); 2];
    t.seat(B).graveyard = vec!["Shock".into(); 3];
    let mut t = t.start();
    t.give_priority(A);
    let card = t.in_hand(A, "Erebos's Intervention");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Mode(1));
    t.submit(Choice::Number(2));
    for _ in 0..4 {
        let first = t.options()[0].clone();
        assert!(matches!(first, Choice::Target(_)));
        t.submit(first);
    }
    pay(&mut t);
    t.resolve_all();
    assert_eq!(grave(&t, A) + grave(&t, B), 2);
}

/// Once each turn, for every color.
#[test]
fn ancient_cornucopia() {
    let mut t = duel(
        (
            &["Ancient Cornucopia"],
            &["Counterflux", "Dovin's Veto", "Shock", "Ornithopter"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Ornithopter", &[]);
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    t.cast(A, "Shock", &[Target::Player(B)]);
    let shock = Target::Object(t.game.stack()[0].id);
    t.resolve();
    t.no();
    t.cast(A, "Dovin's Veto", &[shock]);
    t.resolve();
    t.yes();
    assert_eq!(t.life(A), 22);
}

#[test]
fn fear_of_burning_alive() {
    let mut t = setup_and(
        (&[], &["Fear of Burning Alive"]),
        (&["Craw Wurm"], &[]),
        &["Shock", "Divination", "Hill Giant", "Forest"],
    );
    t.seat(A).graveyard = ["Shock", "Divination", "Hill Giant", "Forest"]
        .map(String::from)
        .to_vec();
    let mut t = t.start();
    t.cast(A, "Fear of Burning Alive", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!((t.life(B), t.lives("Craw Wurm")), (16, false));
}

#[test]
fn melek_izzet_paragon() {
    let mut t = setup_and((&["Melek, Izzet Paragon"], &["Shock"]), (&[], &[]), &[])
        .on_top(A, &["Shock"])
        .start();
    t.cast(A, "Shock", &[Target::Player(B)]);
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    t.give_priority(A);
    cast_from_anywhere(&mut t, "Shock");
    t.submit(at(B));
    pay(&mut t);
    finish(&mut t, true);
    assert!(t.life(B) <= 16);
}

/// The copies may stay, the first one is still legendary.
#[test]
fn aeve_progenitor_ooze() {
    let mut t = duel((&[], &["Aeve, Progenitor Ooze", "Shock"]), (&[], &[]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    t.cast(A, "Aeve, Progenitor Ooze", &[]);
    t.resolve_all();
    let mut all: Vec<u32> = t
        .all_on_field("Aeve, Progenitor Ooze")
        .iter()
        .map(|o| t.game.object(*o).unwrap().counters.get("+1/+1").copied().unwrap_or(0))
        .collect();
    all.sort();
    assert_eq!(all, [0, 1]);
}

#[test]
fn killian_and_what_enchants() {
    let mut t = duel(
        (&["Killian, Decisive Mentor", "Hill Giant"], &["Demonic Embrace"]),
        (&["Craw Wurm"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "Demonic Embrace", &[giant]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert!(t.object("Craw Wurm").tapped);
    t.attack(&["Hill Giant", "Killian, Decisive Mentor"]);
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
}

#[test]
fn balan_wandering_knight() {
    let mut t = duel(
        (&["Balan, Wandering Knight", "Bonesplitter", "Bonesplitter"], &[]),
        (&[], &[]),
    );
    t.activate(A, "Balan, Wandering Knight", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Balan, Wandering Knight"), (7, 3));
    t.attack(&["Balan, Wandering Knight"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20 - 14);
}

#[test]
fn hooded_blightfang() {
    let mut t = duel((&["Hooded Blightfang"], &[]), (&["Elspeth Resplendent"], &[]));
    let walker = t.target("Elspeth Resplendent");
    t.attack_what(walker, &["Hooded Blightfang"]);
    t.resolve_all();
    unblocked(&mut t);
    t.resolve_all();
    assert!(!t.lives("Elspeth Resplendent"));
}

/// For good, and its first spell already counts.
#[test]
fn great_hall_of_the_biblioplex() {
    let mut t = duel((&["Great Hall of the Biblioplex"], &["Shock"]), (&[], &[]));
    for _ in 0..2 {
        t.give_priority(A);
        let it = t.activations("Great Hall of the Biblioplex").pop().unwrap();
        t.submit(it);
        t.until(|t| t.has_priority());
        t.resolve_all();
    }
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.pt("Great Hall of the Biblioplex"), (3, 4));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Great Hall of the Biblioplex"), (2, 4));
}

/// The strongest of each opponent, which that player picks if there is a tie.
#[test]
fn gixs_command() {
    let mut t = duel(
        (&["Goblin Piker"], &["Gix's Command"]),
        (&["Hill Giant", "Craw Wurm", "Goblin Piker"], &[]),
    );
    t.give_priority(A);
    let card = t.in_hand(A, "Gix's Command");
    t.submit(Choice::Cast(card));
    t.submit(Choice::Mode(1));
    t.submit(Choice::Mode(3));
    pay(&mut t);
    t.resolve();
    t.until(|t| t.has_priority());
    assert_eq!(
        (
            t.lives("Hill Giant"),
            t.lives("Craw Wurm"),
            t.all_on_field("Goblin Piker").len()
        ),
        (true, false, 0)
    );
}

/// The second spell of the turn and every one after it. Each Zombie counts
/// those that came before.
#[test]
fn geralf_the_fleshwright() {
    let mut t = duel((&["Geralf, the Fleshwright"], &["Shock", "Shock", "Shock"]), (&[], &[]));
    for sizes in [vec![], vec![2], vec![2, 3]] {
        t.cast(A, "Shock", &[Target::Player(B)]);
        t.resolve_all();
        let all = t.all_on_field("Zombie Rogue").into_iter();
        let mut now: Vec<i32> = all
            .map(|o| 2 + t.game.object(o).unwrap().counters.get("+1/+1").copied().unwrap_or(0) as i32)
            .collect();
        now.sort();
        assert_eq!(now, sizes);
    }
}

#[test]
fn wolverine_best_there_is() {
    for blocked in [true, false] {
        let mut t = duel((&["Wolverine, Best There Is"], &[]), (&["Craw Wurm"], &[]));
        t.attack(&["Wolverine, Best There Is"]);
        if blocked {
            t.give_priority(A);
            let it = t.activations("Wolverine, Best There Is")[0].clone();
            t.submit(it);
            t.until(|t| t.has_priority());
            t.resolve_all();
            t.block(&[("Craw Wurm", "Wolverine, Best There Is")]);
        }
        t.to(Step::End);
        t.resolve_all();
        // Four damage to either of them.
        assert_eq!(
            (t.life(B), t.lives("Craw Wurm")),
            if blocked { (20, false) } else { (16, true) }
        );
        assert_eq!(counters(&t, "Wolverine, Best There Is", "+1/+1"), blocked as u32);
    }
}

/// Free if it is cheap enough, and otherwise, or if that isn't wanted, into the hand.
#[test]
fn solstice_revelations() {
    for (name, yes, lives) in [
        ("Goblin Piker", true, true),
        ("Goblin Piker", false, false),
        ("Craw Wurm", true, false),
    ] {
        let mut t = setup_and(
            (&["Mountain"; 3], &["Solstice Revelations"]),
            (&[], &[]),
            &["Goblin Piker", "Craw Wurm", "Forest"],
        )
        .on_top(A, &["Forest", name])
        .start();
        t.cast(A, "Solstice Revelations", &[]);
        t.resolve();
        finish(&mut t, yes);
        let cheap = name == "Goblin Piker";
        let mountains = t.all_on_field("Mountain").len();
        let free = lives && cheap || name == "Craw Wurm" && mountains > 6;
        assert_eq!(
            (t.lives(name), t.holds(A, name), t.in_exile("Forest")),
            (free, !free, true),
            "{name} {mountains}"
        );
    }
}

/// It was enchanted or equipped when it died.
#[test]
fn koll_the_forgemaster() {
    let mut t = duel(
        (
            &["Koll, the Forgemaster", "Hill Giant", "Goblin Piker", "Bonesplitter"],
            &["Murder", "Murder"],
        ),
        (&[], &[]),
    );
    let (giant, piker) = (t.target("Hill Giant"), t.target("Goblin Piker"));
    t.activate(A, "Bonesplitter", &[giant]);
    t.resolve_all();
    for it in [giant, piker] {
        t.cast(A, "Murder", &[it]);
        t.resolve_all();
    }
    assert_eq!((t.holds(A, "Hill Giant"), t.holds(A, "Goblin Piker")), (true, false));
}

#[test]
fn drana_the_last_bloodchief() {
    let mut t = setup_and(
        (&["Drana, the Last Bloodchief"], &[]),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm", "Combustion Man"],
    );
    t.seat(A).graveyard = ["Hill Giant", "Craw Wurm", "Combustion Man"].map(String::from).to_vec();
    let mut t = t.start();
    t.attack(&["Drana, the Last Bloodchief"]);
    t.resolve();
    assert_eq!((t.asked_player(), t.options().len()), (B, 2));
    choose(&mut t, "Hill Giant");
    t.until(|t| t.has_priority());
    assert_eq!((t.pt("Hill Giant"), mine(&t, A, "Hill Giant")), ((4, 4), 1));
    assert!(t.now("Hill Giant").subtypes.iter().any(|s| s == "Vampire"));
}

/// The spell changes hands at once.
#[test]
fn transcendent_dragon() {
    let mut t = duel((&[], &["Transcendent Dragon"]), (&[], &["Craw Wurm"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Craw Wurm", &[]);
    t.cast(A, "Transcendent Dragon", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.resolve();
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// Half of the lands, rounded up.
#[test]
fn tectonic_split() {
    for more in [0, 1] {
        let mut t = duel((&vec!["Forest"; more], &["Tectonic Split"]), (&[], &[]));
        let lands = mine_of_all(&t);
        t.cast(A, "Tectonic Split", &[]);
        finish(&mut t, true);
        assert!(t.lives("Tectonic Split"));
        assert_eq!(mine_of_all(&t), lands / 2 + 1);
    }
}

fn mine_of_all(t: &Table) -> usize {
    let all = t.game.battlefield().iter();
    all.filter(|o| t.game.controller(**o) == Some(A)).count()
}

#[test]
fn waltz_of_rage() {
    let mut t = duel(
        (&["Craw Wurm", "Hill Giant", "Goblin Piker"], &["Waltz of Rage"]),
        (&["Serra Angel"], &[]),
    );
    let it = t.target("Craw Wurm");
    t.cast(A, "Waltz of Rage", &[it]);
    t.resolve_all();
    assert_eq!(
        (t.lives("Craw Wurm"), t.lives("Serra Angel"), t.lives("Hill Giant")),
        (true, false, false)
    );
    assert_eq!(
        t.options().iter().filter(|c| matches!(c, Choice::PlayLand(_))).count(),
        2
    );
}

/// Only for more than the counters that are there already.
#[test]
fn mizzix_of_the_izmagnus() {
    let mut t = duel(
        (&["Mizzix of the Izmagnus"], &["Shock", "Shock", "Divination"]),
        (&[], &[]),
    );
    let mut have = vec![];
    for name in ["Shock", "Shock", "Divination"] {
        let to = Target::Player(B);
        t.cast(
            A,
            name,
            if name == "Shock" {
                std::slice::from_ref(&to)
            } else {
                &[]
            },
        );
        have.push(stack(&t) - 1);
        t.resolve_all();
    }
    assert_eq!(have, [1, 0, 1]);
}

#[test]
fn curious_colossus() {
    let mut t = duel((&["Craw Wurm"], &["Curious Colossus"]), (&["Serra Angel"], &[]));
    t.cast(A, "Curious Colossus", &[]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!((t.pt("Serra Angel"), t.pt("Craw Wurm")), ((1, 1), (6, 4)));
    assert!(t.now("Serra Angel").keywords.is_empty());
}

#[test]
fn legions_initiative() {
    let mut t = duel((&["Legion's Initiative", "Hill Giant"], &[]), (&["Goblin Piker"], &[]));
    assert_eq!(t.pt("Hill Giant"), (4, 3));
    t.activate(A, "Legion's Initiative", &[]);
    t.resolve_all();
    assert!(t.in_exile("Hill Giant") && t.lives("Goblin Piker"));
    t.go_to_attackers();
    assert!(t.lives("Hill Giant"));
    t.attack(&["Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// The third creature with such a counter is the last one.
#[test]
fn etrata_the_silencer() {
    let mut t = duel(
        (&["Etrata, the Silencer"], &[]),
        (&["Hill Giant", "Craw Wurm", "Goblin Piker"], &[]),
    );
    t.attack(&["Etrata, the Silencer"]);
    t.until(|t| t.options().iter().any(|c| matches!(c, Choice::Target(_))));
    choose(&mut t, "Craw Wurm");
    t.resolve();
    assert!(t.in_exile("Craw Wurm") && !t.lives("Etrata, the Silencer"));
    assert!(!t.in_graveyard(A, "Etrata, the Silencer"));
    assert_eq!(t.game.player(A).library.len(), 11);
}

#[test]
fn cacophony_unleashed() {
    let mut t = duel(
        (&["Hill Giant"], &["Cacophony Unleashed", "Glorious Anthem"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast(A, "Cacophony Unleashed", &[]);
    t.resolve();
    finish(&mut t, true);
    assert!(!t.lives("Hill Giant") && !t.lives("Craw Wurm"));
    assert_eq!(t.pt("Cacophony Unleashed"), (6, 6));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Glorious Anthem", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Cacophony Unleashed"), (7, 7));
}

#[test]
fn command_the_dreadhorde() {
    let mut t = setup_and(
        (&[], &["Command the Dreadhorde"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Karn, Living Legacy"],
    );
    t.seat(A).graveyard = vec!["Hill Giant".into()];
    t.seat(B).graveyard = vec!["Craw Wurm".into(), "Karn, Living Legacy".into()];
    let mut t = t.start();
    let (wurm, karn) = (dead(&t, B, "Craw Wurm"), dead(&t, B, "Karn, Living Legacy"));
    t.cast(A, "Command the Dreadhorde", &[wurm, karn]);
    t.resolve_all();
    assert_eq!(
        (t.life(A), mine(&t, A, "Craw Wurm"), mine(&t, A, "Karn, Living Legacy")),
        (10, 1, 1)
    );
}

/// A card for a creature that has a counter already.
#[test]
fn marcus_mutant_mayor() {
    let mut t = duel((&["Marcus, Mutant Mayor"], &[]), (&[], &[]));
    for (turn, size, cards) in [(1, 5, 0), (3, 5, 2)] {
        t.go_to_turn(turn, Step::BeginCombat);
        hits(&mut t, &["Marcus, Mutant Mayor"], B);
        t.to(Step::PostcombatMain);
        assert_eq!((t.pt("Marcus, Mutant Mayor").0, t.hand_size(A)), (size, cards));
    }
}

/// The creature that hurts the planeswalker, and no spell that does.
#[test]
fn lilianas_talent() {
    let mut t = duel(
        (&["Karn, Living Legacy"], &["Liliana's Talent"]),
        (&["Craw Wurm", "Hill Giant"], &["Shock"]),
    );
    let karn = t.target("Karn, Living Legacy");
    t.cast(A, "Liliana's Talent", &[karn]);
    t.resolve_all();
    t.cast(B, "Shock", &[karn]);
    t.resolve();
    assert_eq!(stack(&t), 0);
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(karn, &["Craw Wurm"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.lives("Craw Wurm"), t.lives("Hill Giant")), (false, true));
}

/// The choice can also be none of them.
#[test]
fn ripples_of_potential() {
    for stays in [true, false] {
        let mut t = duel((&["Karn, Living Legacy"], &["Ripples of Potential"]), (&[], &[]));
        t.cast(A, "Ripples of Potential", &[]);
        t.resolve();
        choose(&mut t, "Karn, Living Legacy");
        while !t.has_priority() {
            match stays || !t.options().iter().any(|c| matches!(c, Choice::Object(_))) {
                true => t.submit(Choice::Done),
                false => choose(&mut t, "Karn, Living Legacy"),
            }
        }
        let there = t.game.battlefield().iter().any(|o| t.game.name(*o).starts_with("Karn"));
        assert_eq!(there, stays);
    }
}
