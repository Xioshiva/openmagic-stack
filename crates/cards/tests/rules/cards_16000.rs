//! Cards from the 16,000th place on: small turns of the rules that only one or
//! two cards take.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn graveyard(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).graveyard.len()
}
fn number(t: &mut Table, n: u32) {
    t.submit(Choice::Number(n));
}
fn tapped_lands(t: &Table, p: PlayerId) -> usize {
    let lands = BASICS.iter().flat_map(|b| t.all_on_field(b));
    lands
        .filter(|id| t.game.controller(*id) == Some(p) && t.game.object(*id).unwrap().tapped)
        .count()
}
fn target_of(t: &Table, p: PlayerId, name: &str) -> Target {
    let mut all = t.all_on_field(name).into_iter();
    Target::Object(all.find(|id| t.game.controller(*id) == Some(p)).expect(name))
}
/// Yes to everything that can be paid on top, and the first answer otherwise.
fn with_yes(t: &mut Table) {
    while !t.has_priority() {
        let c = [Choice::Yes, Choice::AutoPay]
            .into_iter()
            .find(|c| t.options().contains(c));
        let c = c.unwrap_or_else(|| t.options()[0].clone());
        t.submit(c);
    }
}

/// What a creature crewed or saddled is what its ability is about.
#[test]
fn whoever_crews() {
    let crew = ["Sky Skiff", "Gearshift Ace", "Veteran Motorist", "Reckless Velocitaur"];
    for (helper, size, first) in [
        ("Gearshift Ace", (2, 3), true),
        ("Veteran Motorist", (3, 4), false),
        ("Reckless Velocitaur", (4, 3), false),
    ] {
        let mut t = duel((&crew, &[]), (&[], &[]));
        let crew = t.activations("Sky Skiff")[0].clone();
        t.submit(crew);
        choose(&mut t, helper);
        if !t.has_priority() {
            t.submit(Choice::Done);
        }
        finish(&mut t, true);
        assert_eq!(t.pt("Sky Skiff"), size, "{helper}");
        assert_eq!(t.now("Sky Skiff").has(&Keyword::FirstStrike), first);
        assert_eq!(t.pt("Gearshift Ace"), (2, 1));
    }
    // Not during combat.
    let mut t = duel((&["Sky Skiff", "Reckless Velocitaur"], &[]), (&[], &[]));
    t.to(Step::BeginCombat);
    t.give_priority(A);
    let crew = t.activations("Sky Skiff")[0].clone();
    t.submit(crew);
    finish(&mut t, true);
    assert_eq!(t.pt("Sky Skiff"), (2, 3));
}

#[test]
fn noetic_scales() {
    let mut t = duel(
        (&["Noetic Scales"], &[]),
        (&["Grizzly Bears", "Craw Wurm"], &["Shock", "Shock", "Shock"]),
    );
    t.go_to_turn(2, Step::Draw);
    assert!(t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
    assert!(t.holds(B, "Craw Wurm"));
}

/// Only who tapped a land for mana, and only a Plains hurts.
#[test]
fn desolation() {
    for (land, life) in [("Plains", 18), ("Island", 20)] {
        let mut t = duel((&["Desolation"], &["Divination"]), (&[], &[]));
        t.cast_and_resolve(A, "Divination", &[]);
        t.until(|t| t.game.step() == Step::End && !t.has_priority());
        choose(&mut t, land);
        assert_eq!((t.life(A), t.life(B)), (life, 20));
        assert_eq!((mine(&t, A, land), mine(&t, B, land)), (7, 8));
    }
}

/// Each time it was kicked, before it is there.
#[test]
fn urborg_lhurgoyf() {
    let mut s = setup_and((&[], &["Urborg Lhurgoyf"]), (&[], &[]), &["Craw Wurm", "Hill Giant"]);
    s = s.on_top(
        A,
        &[
            "Craw Wurm",
            "Hill Giant",
            "Craw Wurm",
            "Craw Wurm",
            "Hill Giant",
            "Craw Wurm",
            "Craw Wurm",
        ],
    );
    let mut t = s.start();
    let card = t.in_hand(A, "Urborg Lhurgoyf");
    t.submit(Choice::Cast(card));
    with_yes(&mut t);
    finish(&mut t, true);
    assert_eq!(graveyard(&t, A), 6);
    assert_eq!(t.pt("Urborg Lhurgoyf"), (6, 7));
}

#[test]
fn deaths_oasis() {
    let mut s = setup_and(
        (&["Death's Oasis", "Hill Giant"], &["Lightning Bolt"]),
        (&[], &[]),
        &["Craw Wurm", "Nessian Courser"],
    );
    s.seat(A).graveyard = vec!["Craw Wurm".into(), "Nessian Courser".into()];
    let mut t = s.start();
    let giant = t.target("Hill Giant");
    t.cast(A, "Lightning Bolt", &[giant]);
    finish(&mut t, true);
    assert!(t.holds(A, "Nessian Courser") && !t.holds(A, "Hill Giant"));
    assert_eq!(graveyard(&t, A), 2 + 1 + 1 + 1);
}

/// It costs more for the other creature cards only.
#[test]
fn risen_executioner() {
    let mut s = setup_and((&[], &[]), (&[], &[]), &["Risen Executioner", "Hill Giant", "Shock"]);
    s.seat(A).graveyard = ["Risen Executioner", "Hill Giant", "Hill Giant", "Shock"]
        .map(String::from)
        .into();
    let mut t = s.start();
    cast_from_anywhere(&mut t, "Risen Executioner");
    finish(&mut t, true);
    assert!(t.lives("Risen Executioner"));
    assert_eq!(tapped_lands(&t, A), 6);
}

#[test]
fn callous_oppressor() {
    let mut t = duel((&[], &["Callous Oppressor"]), (&["Hill Giant", "Craw Wurm"], &[]));
    t.cast(A, "Callous Oppressor", &[]);
    t.resolve();
    while t.options().iter().any(|c| matches!(c, Choice::Target(_))) {
        t.whatever();
    }
    assert_eq!(t.asked_player(), B);
    t.submit(Choice::Word("Giant".into()));
    t.go_to_turn(3, Step::PrecombatMain);
    let (giant, wurm) = (t.target("Hill Giant"), t.target("Craw Wurm"));
    let it = t.activations("Callous Oppressor")[0].clone();
    t.submit(it);
    assert!(t.options().contains(&Choice::Target(wurm)) && !t.options().contains(&Choice::Target(giant)));
}

/// Counted for each attacker by itself.
#[test]
fn jurin_leading_the_charge() {
    let mut t = duel(
        (&["Jurin, Leading the Charge", "Grizzly Bears", "Soul Warden"], &[]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.attack(&["Jurin, Leading the Charge", "Grizzly Bears"]);
    finish(&mut t, true);
    assert_eq!(t.pt("Jurin, Leading the Charge"), (6, 6));
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Soul Warden")), ((4, 2), (1, 1)));
}

#[test]
fn mercadias_downfall() {
    let mut t = duel(
        (&["Grizzly Bears", "Soul Warden"], &["Mercadia's Downfall"]),
        (&["Ash Barrens", "Evolving Wilds"], &[]),
    );
    t.attack(&["Grizzly Bears"]);
    t.cast_and_resolve(A, "Mercadia's Downfall", &[]);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Soul Warden")), ((4, 2), (1, 1)));
}

/// Without a hand there is no upkeep.
#[test]
fn gibbering_descent() {
    for (hand, lost) in [(&[][..], 0), (&["Shock", "Shock"][..], 1)] {
        let mut t = duel((&["Gibbering Descent"], hand), (&[], &["Shock", "Shock"]));
        t.go_to_turn(2, Step::Draw);
        assert_eq!(t.life(B), 19);
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.life(A), 20 - lost);
    }
}

#[test]
fn coward_and_killer() {
    let mut t = duel(
        (&["Hill Giant"], &["Coward // Killer"]),
        (&["Lowland Giant", "Highland Giant", "Craw Wurm"], &[]),
    );
    let giant = t.target("Lowland Giant");
    t.cast_by_at(A, "Killer", "", &[giant]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && !t.lives("Lowland Giant") && t.lives("Craw Wurm"));
    assert_eq!(t.object("Highland Giant").damage, 3);
}

#[test]
fn give_and_take() {
    let mut t = duel((&["Grizzly Bears"], &["Give // Take", "Give // Take"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_by_at(A, "Give", "", &[bears]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (5, 5));
    t.cast_by_at(A, "Take", "", &[bears]);
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), t.hand_size(A)), ((2, 2), 3));
}

/// It costs mana, and is exiled only after it was cast.
#[test]
fn helmut_zemo() {
    for cast in [true, false] {
        let mut s = setup_and(
            (&["Helmut Zemo, Mastermind"], &[]),
            (&[], &[]),
            &["Shock", "Divination"],
        );
        s.seat(A).graveyard = vec!["Shock".into(), "Divination".into()];
        let mut t = s.start();
        t.attack(&["Helmut Zemo, Mastermind"]);
        // Divination costs more than its power.
        let shock = dead(&t, A, "Shock");
        if !t.has_priority() {
            t.submit(Choice::Target(shock));
        }
        t.resolve();
        if !cast {
            t.no();
            t.resolve_all();
            assert_eq!((t.life(B), counters(&t, "Helmut Zemo, Mastermind", "+1/+1")), (20, 0));
            continue;
        }
        cast_from_anywhere(&mut t, "Shock");
        t.submit(at(B));
        finish(&mut t, true);
        assert_eq!((t.life(B), counters(&t, "Helmut Zemo, Mastermind", "+1/+1")), (18, 1));
        assert!(t.in_exile("Shock"));
        assert_eq!(tapped_lands(&t, A), 1);
    }
}

#[test]
fn truce() {
    for name in ["Truce", "Temporary Truce"] {
        let mut t = duel((&[], &[name]), (&[], &[]));
        t.cast(A, name, &[]);
        t.resolve();
        assert_eq!(t.asked_player(), A);
        number(&mut t, 2);
        assert_eq!(t.asked_player(), B);
        number(&mut t, 0);
        assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 0));
        assert_eq!((t.life(A), t.life(B)), (20, 24));
    }
}

#[test]
fn peace_in_our_time() {
    let mut t = duel((&["Peace in Our Time", "Hill Giant"], &[]), (&[], &[]));
    t.until(|t| t.options().contains(&Choice::Yes));
    t.yes();
    assert_eq!((t.hand_size(A), counters(&t, "Peace in Our Time", "peace")), (1, 1));
    t.until(|t| *t.kind() == DecisionKind::DeclareAttackers || t.game.step() == Step::PostcombatMain);
    let attacks = |c: &Choice| matches!(c, Choice::Attack { .. });
    assert!(!t.options().iter().any(attacks));
}

#[test]
fn cobra_trap() {
    for (who, cheap) in [(B, true), (A, false)] {
        let mut t = duel((&[], &["Cobra Trap", "Stone Rain"]), (&[], &["Stone Rain"]));
        if who == B {
            t.go_to_turn(2, Step::PrecombatMain);
        }
        let island = target_of(&t, A, "Island");
        t.cast_and_resolve(who, "Stone Rain", &[island]);
        t.give_priority(A);
        let ways = t.ways("Cobra Trap");
        assert_eq!(ways.iter().any(|(_, by)| by == "other cost"), cheap);
    }
}

/// For nothing once an opponent countered a creature spell, not another one.
#[test]
fn summoning_trap() {
    for (spell, cheap) in [("Grizzly Bears", true), ("Divination", false)] {
        let s = setup_and(
            (&[], &["Summoning Trap", spell]),
            (&[], &["Counterspell"]),
            &["Craw Wurm"],
        );
        let mut t = s.on_top(A, &["Craw Wurm"]).start();
        t.cast(A, spell, &[]);
        let it = Target::Object(t.game.stack().last().unwrap().id);
        t.cast_and_resolve(B, "Counterspell", &[it]);
        t.give_priority(A);
        let ways = t.ways("Summoning Trap");
        assert_eq!(ways.iter().any(|(_, by)| by == "other cost"), cheap);
        t.cast(A, "Summoning Trap", &[]);
        t.resolve();
        choose(&mut t, "Craw Wurm");
        finish(&mut t, true);
        assert!(t.lives("Craw Wurm"));
    }
}

#[test]
fn lethal_throwdown() {
    for (way, given, cards) in [(0, "Hill Giant", 1), (1, "Craw Wurm", 0)] {
        let mut t = duel(
            (&["Hill Giant", "Craw Wurm"], &["Holy Strength", "Lethal Throwdown"]),
            (&["Serra Angel"], &[]),
        );
        let (giant, angel) = (t.target("Hill Giant"), t.target("Serra Angel"));
        t.cast_and_resolve(A, "Holy Strength", &[giant]);
        let card = t.in_hand(A, "Lethal Throwdown");
        t.submit(Choice::Cast(card));
        let costs = vec!["sacrifice 1, modified".into(), "sacrifice 1".into()];
        assert_eq!(*t.kind(), DecisionKind::ChooseCost { costs });
        t.submit(Choice::Mode(way));
        t.submit(Choice::Target(angel));
        finish(&mut t, true);
        assert!(!t.lives("Serra Angel") && !t.lives(given));
        assert_eq!(t.hand_size(A), cards);
    }
}

#[test]
fn molten_rain() {
    for (land, life) in [("Evolving Wilds", 18), ("Island", 20)] {
        let mut t = duel((&[], &["Molten Rain"]), (&["Evolving Wilds"], &[]));
        let land = target_of(&t, B, land);
        t.cast_and_resolve(A, "Molten Rain", &[land]);
        assert_eq!((t.life(B), graveyard(&t, B)), (life, 1));
    }
}

/// Each card by itself.
#[test]
fn moonlight_bargain() {
    let mut s = setup_and(
        (&[], &["Moonlight Bargain"]),
        (&[], &[]),
        &["Shock", "Hill Giant", "Craw Wurm"],
    );
    s = s.on_top(A, &["Shock", "Hill Giant", "Shock", "Craw Wurm", "Shock", "Shock"]);
    let mut t = s.start();
    t.cast(A, "Moonlight Bargain", &[]);
    t.resolve();
    for paid in [true, false, false, true, false] {
        while !t.options().contains(&Choice::Yes) {
            t.submit(t.options()[0].clone());
        }
        t.submit(if paid { Choice::Yes } else { Choice::No });
    }
    assert_eq!((t.life(A), t.hand_size(A), graveyard(&t, A)), (16, 2, 3 + 1));
}

#[test]
fn truth_or_tale() {
    let mut s = setup_and(
        (&[], &["Truth or Tale"]),
        (&[], &[]),
        &["Shock", "Hill Giant", "Craw Wurm", "Divination"],
    );
    s = s.on_top(
        A,
        &["Shock", "Hill Giant", "Craw Wurm", "Island", "Forest", "Divination"],
    );
    let mut t = s.start();
    t.cast(A, "Truth or Tale", &[]);
    t.resolve();
    choose(&mut t, "Shock");
    choose(&mut t, "Craw Wurm");
    t.submit(Choice::Done);
    assert_eq!(t.asked_player(), B);
    t.submit(Choice::Word("the first pile".into()));
    assert_eq!(t.asked_player(), A);
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert_eq!((t.holds(A, "Craw Wurm"), t.hand_size(A)), (true, 1));
    let library = &t.game.player(A).library;
    assert_eq!(library.len(), 15);
    let top: Vec<_> = library
        .iter()
        .take(1)
        .chain(library.last())
        .map(|o| t.game.name(*o))
        .collect();
    assert!(top.iter().any(|n| *n == "Divination"), "{top:?}");
}

/// The whole next turn of that player, however far away, and no other.
#[test]
fn empty_city_ruse() {
    let mut t = duel((&[], &["Empty City Ruse"]), (&["Hill Giant"], &[]));
    t.cast_and_resolve(A, "Empty City Ruse", &[Target::Player(B)]);
    t.go_to_turn(3, Step::PrecombatMain);
    let fights = |t: &Table| t.steps().iter().filter(|s| **s == Step::BeginCombat).count();
    assert_eq!(fights(&t), 1);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(fights(&t), 3);
}

/// All of them or none, as it resolves.
#[test]
fn predatory_focus() {
    for (yes, life) in [(true, 11), (false, 20)] {
        let mut t = duel(
            (&["Hill Giant", "Craw Wurm"], &["Predatory Focus"]),
            (&["Grizzly Bears", "Giant Spider"], &[]),
        );
        t.cast(A, "Predatory Focus", &[]);
        finish(&mut t, yes);
        t.attack(&["Hill Giant", "Craw Wurm"]);
        t.block(&[("Grizzly Bears", "Hill Giant"), ("Giant Spider", "Craw Wurm")]);
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), life);
        assert_eq!(t.lives("Giant Spider"), yes);
    }
}

#[test]
fn outmaneuver() {
    let mut t = duel(
        (&["Hill Giant", "Craw Wurm"], &["Outmaneuver"]),
        (&["Grizzly Bears", "Giant Spider"], &[]),
    );
    t.attack(&["Hill Giant", "Craw Wurm"]);
    t.block(&[("Grizzly Bears", "Hill Giant"), ("Giant Spider", "Craw Wurm")]);
    t.give_priority(A);
    let (card, wurm) = (t.in_hand(A, "Outmaneuver"), t.target("Craw Wurm"));
    t.submit(Choice::Cast(card));
    number(&mut t, 1);
    t.submit(Choice::Target(wurm));
    with_yes(&mut t);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 14);
    assert!(t.lives("Giant Spider") && !t.lives("Grizzly Bears"));
}

/// Lands and equal costs don't count, and from the graveyard it counts itself.
#[test]
fn embodiment_of_agonies() {
    let rest = [
        "Hill Giant",
        "Craw Wurm",
        "Hill Giant",
        "Evolving Wilds",
        "Fire // Ice",
        "Shock",
    ];
    let hand = ["Embodiment of Agonies", "Reanimate"];
    for returned in [true, false] {
        let mut s = setup_and(
            (&[], &hand[usize::from(returned)..]),
            (&[], &[]),
            &[&hand[..], &rest[..]].concat(),
        );
        s.seat(A).graveyard = rest.iter().map(|n| n.to_string()).collect();
        if returned {
            s.seat(A).graveyard.push("Embodiment of Agonies".into());
        }
        let mut t = s.start();
        if returned {
            let it = dead(&t, A, "Embodiment of Agonies");
            t.cast_and_resolve(A, "Reanimate", &[it]);
        } else {
            t.cast_and_resolve(A, "Embodiment of Agonies", &[]);
        }
        let n = 4 + i32::from(returned);
        assert_eq!(t.pt("Embodiment of Agonies"), (n, n));
    }
}

/// Other things to do with the cards, from the hand and from the graveyard.
#[test]
fn instead_of_casting_them() {
    let mut s = setup_and(
        (&["Grizzly Bears"], &["Elemental Masterpiece", "Visionary's Dance"]),
        (&[], &[]),
        &["Wither and Bloom", "Shock", "Hill Giant"],
    );
    s = s.on_top(A, &["Shock", "Hill Giant", "Shock"]);
    s.seat(A).graveyard = vec!["Wither and Bloom".into()];
    let mut t = s.start();
    let use_it = |t: &mut Table, name: &str| {
        let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == name);
        let one = t.options().iter().find(of).unwrap_or_else(|| panic!("{name}")).clone();
        t.submit(one);
    };
    use_it(&mut t, "Elemental Masterpiece");
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Treasure"), t.hand_size(A)), (1, 1));
    use_it(&mut t, "Visionary's Dance");
    with_yes(&mut t);
    t.resolve();
    if t.options() == [Choice::Done] {
        t.submit(Choice::Done);
    }
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(t.holds(A, "Hill Giant") && t.in_graveyard(A, "Shock"));
    use_it(&mut t, "Wither and Bloom");
    choose(&mut t, "Grizzly Bears");
    finish(&mut t, true);
    assert!(t.in_exile("Wither and Bloom"));
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
}

/// It comes back in the third upkeep of its owner.
#[test]
fn darigaaz_reincarnated() {
    let mut t = duel((&["Darigaaz Reincarnated"], &[]), (&[], &["Murder"]));
    let dragon = t.target("Darigaaz Reincarnated");
    t.cast_and_resolve(B, "Murder", &[dragon]);
    assert!(t.in_exile("Darigaaz Reincarnated"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(t.in_exile("Darigaaz Reincarnated"));
    t.go_to_turn(7, Step::PrecombatMain);
    assert_eq!(mine(&t, A, "Darigaaz Reincarnated"), 1);
}

#[test]
fn whoever_hurt_you() {
    for (name, gone) in [("Giltspire Avenger", false), ("Reciprocate", true)] {
        let mut t = duel(
            (&["Giltspire Avenger"], &["Reciprocate"]),
            (&["Hill Giant", "Craw Wurm"], &[]),
        );
        t.until(|t| t.game.turn() == 2 && *t.kind() == DecisionKind::DeclareAttackers);
        let attacker = t.on_field("Hill Giant");
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(A),
        });
        t.to(Step::PostcombatMain);
        t.give_priority(A);
        let giant = t.target("Hill Giant");
        if name == "Reciprocate" {
            let card = t.in_hand(A, name);
            t.submit(Choice::Cast(card));
        } else {
            let it = t.activations(name)[0].clone();
            t.submit(it);
        }
        let aims: Vec<_> = t
            .options()
            .iter()
            .filter(|c| matches!(c, Choice::Target(_)))
            .cloned()
            .collect();
        assert_eq!(aims, [Choice::Target(giant)]);
        t.submit(Choice::Target(giant));
        with_yes(&mut t);
        t.resolve_all();
        assert_eq!(t.in_exile("Hill Giant"), gone);
        assert_eq!(t.in_graveyard(B, "Hill Giant"), !gone);
    }
}

/// Its power with counters as it left, its toughness without them as it is back.
#[test]
fn vanish_into_memory() {
    let mut t = duel((&["Hill Giant"], &["Holy Strength", "Vanish into Memory"]), (&[], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Holy Strength", &[giant]);
    assert_eq!(t.pt("Hill Giant"), (4, 5));
    t.cast_and_resolve(A, "Vanish into Memory", &[giant]);
    assert_eq!(t.hand_size(A), 4);
    t.go_to_turn(3, Step::Draw);
    assert!(t.lives("Hill Giant"));
    assert_eq!(t.hand_size(A), 4 - 3 + 1);
}

/// Without a hand nothing prevents it, and a dying creature is exiled.
#[test]
fn demonfire() {
    let guard = [
        "Spirit of Resistance",
        "Hill Giant",
        "Wind Drake",
        "Typhoid Rats",
        "Grizzly Bears",
    ];
    for (hand, life) in [(&["Demonfire"][..], 18), (&["Demonfire", "Shock"][..], 20)] {
        let mut t = duel((&[], hand), (&guard, &[]));
        let card = t.in_hand(A, "Demonfire");
        t.submit(Choice::Cast(card));
        number(&mut t, 2);
        t.submit(at(B));
        with_yes(&mut t);
        t.resolve_all();
        assert_eq!(t.life(B), life);
    }
    let mut t = duel((&[], &["Demonfire"]), (&["Grizzly Bears"], &[]));
    let (card, bears) = (t.in_hand(A, "Demonfire"), t.target("Grizzly Bears"));
    t.submit(Choice::Cast(card));
    number(&mut t, 2);
    t.submit(Choice::Target(bears));
    with_yes(&mut t);
    t.resolve_all();
    assert!(t.in_exile("Grizzly Bears"));
}

/// Five colors, counted together.
#[test]
fn spirit_of_resistance() {
    let all = [
        "Spirit of Resistance",
        "Hill Giant",
        "Wind Drake",
        "Typhoid Rats",
        "Grizzly Bears",
    ];
    for (names, life) in [(&all[..], 20), (&all[..4], 18)] {
        let mut t = duel((names, &[]), (&[], &["Shock"]));
        t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
        assert_eq!(t.life(A), life);
    }
}

#[test]
fn craters_claws() {
    for (creature, life) in [("Hill Giant", 19), ("Craw Wurm", 17)] {
        let mut t = duel((&[creature], &["Crater's Claws"]), (&[], &[]));
        let card = t.in_hand(A, "Crater's Claws");
        t.submit(Choice::Cast(card));
        number(&mut t, 1);
        t.submit(at(B));
        with_yes(&mut t);
        t.resolve_all();
        assert_eq!(t.life(B), life);
    }
}

/// What is not in the chosen pile, or came later, stays at home.
#[test]
fn fight_or_flight() {
    let mut t = duel(
        (&["Fight or Flight"], &[]),
        (&["Hill Giant", "Craw Wurm", "Grizzly Bears"], &["Lightning Elemental"]),
    );
    t.until(|t| t.game.turn() == 2 && t.game.step() == Step::BeginCombat && !t.has_priority());
    assert_eq!(t.asked_player(), A);
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    assert_eq!(t.asked_player(), B);
    t.submit(Choice::Word("the second pile".into()));
    t.go_to_attackers();
    let attackers: std::collections::BTreeSet<_> = { t.options().iter() }
        .filter_map(|c| match c {
            Choice::Attack { attacker, .. } => Some(t.game.name(*attacker).to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(
        attackers.into_iter().collect::<Vec<_>>(),
        ["Craw Wurm", "Grizzly Bears"]
    );
}

/// The next turn may be anybody's.
#[test]
fn lat_nams_legacy() {
    let mut t = duel((&[], &["Lat-Nam's Legacy", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Lat-Nam's Legacy", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 0);
    assert_eq!(t.game.player(A).library.len(), 11);
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.hand_size(A), 2);
    // Without a card there is nothing to shuffle and nothing to draw.
    let mut t = duel((&[], &["Lat-Nam's Legacy"]), (&[], &[]));
    t.cast_and_resolve(A, "Lat-Nam's Legacy", &[]);
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.hand_size(A), 0);
}

#[test]
fn stabwhisker() {
    let mut t = duel((&["Nezumi Shortfang"], &[]), (&[], &["Shock"]));
    t.activate(A, "Nezumi Shortfang", &[Target::Player(B)]);
    finish(&mut t, true);
    assert!(t.lives("Stabwhisker the Odious"));
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.life(B), 17);
}

/// Each opponent decides, and you get one more for each of them who took it.
#[test]
fn tempt_with_glory() {
    let s = setup(
        (&["Hill Giant"], &["Tempt with Glory"]),
        (&["Craw Wurm", "Grizzly Bears"], &[]),
    );
    let mut t = s.players(3).start();
    t.cast(A, "Tempt with Glory", &[]);
    while t.has_priority() {
        t.pass();
    }
    t.yes();
    t.no();
    assert_eq!(t.pt("Hill Giant"), (5, 5));
    let sizes: i32 = t
        .all_on_field("Craw Wurm")
        .iter()
        .map(|o| t.game.characteristics(*o).unwrap().power.unwrap())
        .sum();
    assert_eq!(sizes, 7 + 6);
}

#[test]
fn false_cure() {
    let mut t = duel((&[], &["False Cure", "Arashin Cleric"]), (&[], &[]));
    t.cast_and_resolve(A, "False Cure", &[]);
    t.cast(A, "Arashin Cleric", &[]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (20 + 3 - 6, 20));
}

#[test]
fn vizkopa_guildmage() {
    let mut t = duel((&["Vizkopa Guildmage"], &["Arashin Cleric"]), (&[], &[]));
    let drains = t.activations("Vizkopa Guildmage").last().unwrap().clone();
    t.submit(drains);
    t.whatever();
    t.resolve_all();
    t.cast_and_resolve(A, "Arashin Cleric", &[]);
    assert_eq!((t.life(A), t.life(B)), (23, 17));
}

/// The cards come back, and while they are away it is larger for each of them.
#[test]
fn lumbering_battlement() {
    let mut t = duel(
        (&["Hill Giant", "Craw Wurm", "Grizzly Bears"], &["Lumbering Battlement"]),
        (&[], &["Murder"]),
    );
    t.cast(A, "Lumbering Battlement", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    t.submit(Choice::Done);
    assert_eq!(t.pt("Lumbering Battlement"), (8, 9));
    assert!(t.in_exile("Hill Giant") && t.lives("Grizzly Bears"));
    let it = t.target("Lumbering Battlement");
    t.cast_and_resolve(B, "Murder", &[it]);
    assert!(t.lives("Hill Giant") && t.lives("Craw Wurm"));
}

#[test]
fn quest_for_the_holy_relic() {
    let mut s = setup_and(
        (&["Quest for the Holy Relic", "Hill Giant"], &["Grizzly Bears"; 5]),
        (&[], &[]),
        &["Short Sword"],
    );
    s = s.on_top(A, &["Short Sword"]);
    let mut t = s.start();
    for _ in 0..5 {
        t.cast(A, "Grizzly Bears", &[]);
        finish(&mut t, true);
    }
    t.activate(A, "Quest for the Holy Relic", &[]);
    t.resolve();
    choose(&mut t, "Short Sword");
    while !t.has_priority() {
        choose(&mut t, "Hill Giant");
    }
    assert_eq!(t.pt("Hill Giant"), (4, 4));
}

/// The hand and the top card, and the chosen one goes to the bottom.
#[test]
fn psychotic_episode() {
    let mut s = setup_and((&[], &["Psychotic Episode"]), (&[], &["Shock"]), &["Hill Giant"]);
    s = s.on_top(B, &["Hill Giant"]);
    let mut t = s.start();
    t.cast(A, "Psychotic Episode", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    named(&t, "Shock");
    choose(&mut t, "Hill Giant");
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.holds(B, "Shock") && !t.holds(B, "Hill Giant"));
}

/// Landcycling is cycling, too (rule 702.29f).
#[test]
fn zenith_flare() {
    let mut s = setup_and(
        (&[], &["Zenith Flare"]),
        (&[], &[]),
        &["Absorb Vis", "Rooting Moloch", "Shock"],
    );
    s.seat(A).graveyard = ["Absorb Vis", "Rooting Moloch", "Shock"].map(String::from).into();
    let mut t = s.start();
    t.cast_and_resolve(A, "Zenith Flare", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B)), (22, 18));
}

#[test]
fn in_the_turns_of_others() {
    let mut t = duel(
        (
            &[
                "Mesa Lynx",
                "Midnight Mangler",
                "Glory of Warfare",
                "Warden of the Wall",
            ],
            &[],
        ),
        (&[], &[]),
    );
    assert_eq!(t.pt("Mesa Lynx"), (4, 1));
    assert!(!t.now("Midnight Mangler").is_creature());
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Mesa Lynx"), (2, 5));
    assert_eq!((t.pt("Midnight Mangler"), t.pt("Warden of the Wall")), ((3, 5), (2, 5)));
}

/// The lands that came are sacrificed at your next end step, and no others.
#[test]
fn will_riker() {
    let mut s = setup_and(
        (&["Will Riker, First in the Field"], &[]),
        (&[], &[]),
        &["Shock", "Evolving Wilds", "Ash Barrens"],
    );
    s = s.on_top(A, &["Shock", "Evolving Wilds", "Shock", "Ash Barrens", "Shock"]);
    let mut t = s.start();
    t.to(Step::EndCombat);
    assert!(t.lives("Evolving Wilds") && t.lives("Ash Barrens"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Evolving Wilds") && !t.lives("Ash Barrens"));
    assert_eq!((graveyard(&t, A), t.all_on_field("Island").len()), (2, 16));
}

/// The creature that wears it is the one they have to block.
#[test]
fn noble_quarry() {
    let mut t = duel(
        (&["Hill Giant", "Craw Wurm"], &["Noble Quarry"]),
        (&["Grizzly Bears"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_by_at(A, "Noble Quarry", "bestow", &[giant]);
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    t.attack(&["Hill Giant", "Craw Wurm"]);
    t.go_to_blockers();
    let giant = t.on_field("Hill Giant");
    let blocks = |t: &Table, a| {
        t.options()
            .iter()
            .any(|c| matches!(c, Choice::Block { attacker, .. } if *attacker == a))
    };
    assert!(blocks(&t, giant) && !t.options().contains(&Choice::Done));
}

#[test]
fn ian_the_reckless() {
    for (aura, life) in [(true, (17, 15)), (false, (20, 18))] {
        let mut t = duel((&["Ian the Reckless"], &["Holy Strength"]), (&[], &[]));
        let ian = t.target("Ian the Reckless");
        if aura {
            t.cast_and_resolve(A, "Holy Strength", &[ian]);
        }
        t.attack(&["Ian the Reckless"]);
        if aura {
            t.submit(at(B));
        }
        finish(&mut t, true);
        t.to(Step::EndCombat);
        assert_eq!(t.life(A), life.0);
        assert_eq!(t.life(B), if aura { 20 - 3 - 3 } else { life.1 });
    }
}

/// Twice for each discarded card.
#[test]
fn tamiyo_meets_the_story_circle() {
    let mut t = duel(
        (&[], &["Tamiyo Meets the Story Circle", "Shock", "Shock", "Shock"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Tamiyo Meets the Story Circle", &[]);
    t.until(|t| t.game.turn() == 3 && !t.has_priority());
    choose(&mut t, "Shock");
    choose(&mut t, "Shock");
    t.submit(Choice::Done);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Clue"), graveyard(&t, A)), (4, 2));
}

#[test]
fn myr_incubator() {
    let mut s = setup_and(
        (&["Myr Incubator"], &[]),
        (&[], &[]),
        &["Short Sword", "Sky Skiff", "Shock"],
    );
    s = s.on_top(A, &["Short Sword", "Shock", "Sky Skiff", "Short Sword"]);
    let mut t = s.start();
    t.activate(A, "Myr Incubator", &[]);
    t.resolve();
    choose(&mut t, "Short Sword");
    choose(&mut t, "Sky Skiff");
    t.submit(Choice::Done);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Myr"), 2);
    assert!(t.in_exile("Short Sword") && t.in_exile("Sky Skiff"));
}

/// Who controlled it gets the Treasure.
#[test]
fn vraska_the_cutting_glare() {
    let mut t = duel((&[], &["Vraska, the Cutting Glare"]), (&["Hill Giant"], &[]));
    t.cast(A, "Vraska, the Cutting Glare", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(!t.lives("Hill Giant"));
    assert_eq!((mine(&t, A, "Treasure"), mine(&t, B, "Treasure")), (0, 1));
}

/// Draws for each player who was hit, as the second main phase begins.
#[test]
fn viviens_stampede() {
    let mut t = duel((&["Hill Giant"], &["Vivien's Stampede"]), (&[], &[]));
    t.cast_and_resolve(A, "Vivien's Stampede", &[]);
    assert_eq!(t.hand_size(A), 0);
    t.attack(&["Hill Giant"]);
    t.to(Step::PostcombatMain);
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (16, 1));
}

#[test]
fn izzet_staticaster() {
    let mut t = duel(
        (&["Izzet Staticaster"], &[]),
        (&["Elvish Mystic", "Elvish Mystic", "Soul Warden"], &[]),
    );
    let elf = Target::Object(t.all_on_field("Elvish Mystic")[0]);
    t.activate(A, "Izzet Staticaster", &[elf]);
    t.resolve_all();
    assert!(t.all_on_field("Elvish Mystic").is_empty() && t.lives("Soul Warden"));
}

/// Three green mana keep it alive in the fight.
#[test]
fn outmuscle() {
    for (lands, lives) in [(["Forest"; 3], true), (["Mountain", "Island", "Swamp"], false)] {
        let mut t = duel((&["Hill Giant"], &["Outmuscle"]), (&["Serra Angel"], &[]));
        let both = [t.target("Hill Giant"), t.target("Serra Angel")];
        for land in lands {
            let of = |c: &&Choice| match c {
                Choice::TapForMana { object, .. } => {
                    t.game.name(*object) == land && t.game.controller(*object) == Some(A)
                }
                _ => false,
            };
            let tap = t.options().iter().find(of).unwrap().clone();
            t.submit(tap);
        }
        t.cast(A, "Outmuscle", &both);
        finish(&mut t, true);
        // 4/4 against 4/4.
        assert!(!t.lives("Serra Angel"));
        assert_eq!(t.lives("Hill Giant"), lives);
    }
}

/// -2/-2, or -5/-5 and not both.
#[test]
fn precipitous_drop() {
    let mut t = duel((&["Craw Wurm"], &["Precipitous Drop"]), (&[], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Precipitous Drop", &[wurm]);
    finish(&mut t, true);
    assert_eq!(t.pt("Craw Wurm"), (4, 2));
}

#[test]
fn credit_voucher() {
    let mut t = duel((&["Credit Voucher"], &["Shock", "Shock", "Hill Giant"]), (&[], &[]));
    let library = t.game.player(A).library.len();
    t.activate(A, "Credit Voucher", &[]);
    t.resolve();
    choose(&mut t, "Shock");
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), t.game.player(A).library.len()), (3, library));
    assert!(t.in_graveyard(A, "Credit Voucher"));
}

/// Instants and sorceries to the hand, and anything to the graveyard.
#[test]
fn the_biblioplex() {
    for (top, yes, hand, dead) in [
        ("Shock", true, 1, 0),
        ("Shock", false, 0, 0),
        ("Hill Giant", true, 0, 1),
    ] {
        let s = setup_and((&["The Biblioplex"], &[]), (&[], &[]), &["Shock", "Hill Giant"]);
        let mut t = s.on_top(A, &[top]).start();
        let look = t.activations("The Biblioplex").last().unwrap().clone();
        t.submit(look);
        finish(&mut t, yes);
        assert_eq!((t.hand_size(A), graveyard(&t, A)), (hand, dead), "{top} {yes}");
    }
    // One card in hand is neither none nor seven.
    let t = duel((&["The Biblioplex"], &["Shock"]), (&[], &[]));
    assert!(t.activations("The Biblioplex").is_empty());
}

#[test]
fn sentinel_of_lost_lore() {
    let mut t = duel(
        (&[], &["Sentinel of Lost Lore", "Bonecrusher Giant"]),
        (&[], &["Bonecrusher Giant", "Shock"]),
    );
    for (p, other) in [(A, B), (B, A)] {
        t.cast_by_at(p, "Stomp", "", &[Target::Player(other)]);
        t.resolve_all();
    }
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    t.give_priority(A);
    t.cast(A, "Sentinel of Lost Lore", &[]);
    t.resolve();
    for n in 0..3 {
        t.submit(Choice::Mode(n));
    }
    if t.options().contains(&Choice::Done) {
        t.submit(Choice::Done);
    }
    while !t.has_priority() {
        let other = at(B);
        let one = if t.options().contains(&other) {
            other
        } else {
            t.options()[0].clone()
        };
        t.submit(one);
    }
    finish(&mut t, true);
    assert!(t.holds(A, "Bonecrusher Giant") && !t.in_exile("Bonecrusher Giant"));
    let last = *t.game.player(B).library.first().unwrap();
    assert_eq!(t.game.name(last), "Bonecrusher Giant");
    assert_eq!(graveyard(&t, B), 0);
}

/// Any two creature cards from any graveyards, without targets.
#[test]
fn liliana_the_necromancer() {
    let mut s = setup_and(
        (&["Liliana, the Necromancer"], &[]),
        (&["Serra Angel"], &[]),
        &["Hill Giant", "Craw Wurm", "Shock"],
    );
    s.seat(A).graveyard = vec!["Hill Giant".into(), "Shock".into()];
    s.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let drain = t.activations("Liliana, the Necromancer")[0].clone();
        t.submit(drain);
        t.submit(at(B));
        t.resolve_all();
    }
    assert_eq!(t.life(B), 14);
    t.go_to_turn(7, Step::PrecombatMain);
    let last = t.activations("Liliana, the Necromancer").last().unwrap().clone();
    t.submit(last);
    let angel = t.target("Serra Angel");
    t.submit(Choice::Target(angel));
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.resolve();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert!(!t.lives("Serra Angel") && !t.lives("Liliana, the Necromancer"));
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, A, "Craw Wurm")), (1, 1));
}

/// A land makes an Ox, anything else may be cast.
#[test]
fn bruse_tarl() {
    let s = setup_and((&[], &["Bruse Tarl, Roving Rancher"]), (&[], &[]), &["Shock", "Island"]);
    let mut t = s.on_top(A, &["Island", "Forest", "Shock"]).start();
    t.cast(A, "Bruse Tarl, Roving Rancher", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Ox"), 1);
    assert!(t.now("Ox").has(&Keyword::DoubleStrike));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Bruse Tarl, Roving Rancher"]);
    finish(&mut t, true);
    assert!(t.in_exile("Shock"));
    t.to(Step::PostcombatMain);
    cast_from_anywhere(&mut t, "Shock");
    t.submit(at(B));
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Shock"));
}

#[test]
fn the_fifteenth_doctor() {
    let s = setup_and(
        (&["Ornithopter", "The Fifteenth Doctor"], &["Divination"]),
        (&[], &[]),
        &["Mind Stone", "Ornithopter", "Shock"],
    );
    let mut t = s.on_top(A, &["Mind Stone", "Ornithopter", "Shock"]).start();
    t.attack(&["The Fifteenth Doctor"]);
    t.resolve();
    choose(&mut t, "Mind Stone");
    finish(&mut t, true);
    assert!(t.holds(A, "Mind Stone"));
    assert_eq!(graveyard(&t, A), 2);
}

#[test]
fn corrupted_grafstone() {
    let mut s = setup_and(
        (&["Corrupted Grafstone"], &[]),
        (&[], &[]),
        &["Shock", "Counterspell", "Mind Stone"],
    );
    s.seat(A).graveyard = vec!["Shock".into(), "Counterspell".into(), "Mind Stone".into()];
    let mut t = s.start();
    t.go_to_turn(3, Step::PrecombatMain);
    let all = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if t.game.name(*object) == "Corrupted Grafstone" => {
            Some(mana.to_string())
        }
        _ => None,
    });
    let mut all: Vec<_> = all.collect();
    all.sort();
    assert_eq!(all, ["{R}", "{U}"]);
}

#[test]
fn hundred_handed_one() {
    let mut t = duel((&["Hundred-Handed One"], &[]), (&[], &[]));
    assert!(!t.now("Hundred-Handed One").has(&Keyword::Reach));
    t.activate(A, "Hundred-Handed One", &[]);
    finish(&mut t, true);
    assert_eq!(t.pt("Hundred-Handed One"), (6, 8));
    assert!(t.now("Hundred-Handed One").has(&Keyword::Reach));
}

#[test]
fn small_ones() {
    // Both halves of the discount.
    let both: [&str; 2] = ["Mind Stone", "Pestilence"];
    for n in 0..3 {
        let mut t = duel((&both[..n], &["Assassin's Ink"]), (&["Serra Angel"], &[]));
        let angel = t.target("Serra Angel");
        t.cast_and_resolve(A, "Assassin's Ink", &[angel]);
        assert_eq!(tapped_lands(&t, A), 4 - n);
        assert!(t.in_graveyard(B, "Serra Angel"));
    }
    // It is exiled when it would die.
    let mut t = duel((&[], &["Threaten", "Disintegrate"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Threaten", &[giant]);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert!(t.now("Hill Giant").has(&Keyword::Haste));
    let card = t.in_hand(A, "Disintegrate");
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let c = match t.kind() {
            DecisionKind::ChooseTarget { .. } => Choice::Target(giant),
            DecisionKind::PayMana { .. } => Choice::AutoPay,
            _ => Choice::Number(3),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(t.in_exile("Hill Giant"));
    // Larger in your own turn, and weaker in others.
    let mut t = duel((&["Vibrating Sphere", "Craw Wurm"], &[]), (&["Hill Giant"], &[]));
    assert_eq!((t.pt("Craw Wurm"), t.pt("Hill Giant")), ((8, 4), (3, 3)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Craw Wurm"), (6, 2));
    // Only what is tapped, and only in the turns of others.
    let mut t = duel((&["Oak Street Innkeeper", "Craw Wurm"], &[]), (&[], &[]));
    let safe = |t: &Table, name: &str| t.now(name).has(&Keyword::Hexproof);
    t.attack(&["Craw Wurm"]);
    t.to(Step::PostcombatMain);
    assert!(!safe(&t, "Craw Wurm"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(safe(&t, "Craw Wurm") && !safe(&t, "Oak Street Innkeeper"));
}

#[test]
fn moment_of_glory() {
    for again in [false, true] {
        let names = ["Moment of Glory"];
        let mut s = setup_and(
            (&["Hill Giant", "Craw Wurm"], if again { &[] } else { &names }),
            (&["Serra Angel"], &[]),
            &names,
        );
        if again {
            s.seat(A).graveyard = vec![names[0].into()];
        }
        let mut t = s.start();
        cast_from_anywhere(&mut t, names[0]);
        let giant = t.target("Hill Giant");
        t.submit(Choice::Target(giant));
        finish(&mut t, true);
        let sizes = (t.pt("Hill Giant"), t.pt("Craw Wurm"), t.pt("Serra Angel"));
        assert_eq!(sizes, ((4, 4), if again { (7, 5) } else { (6, 4) }, (4, 4)));
    }
}

/// Another player draws too, and nobody takes damage for it.
#[test]
fn splinter_aging_champion() {
    let mut t = duel(
        (&["Ecstatic Awakener"], &["Splinter, Aging Champion"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Splinter, Aging Champion", &[]);
    finish(&mut t, true);
    // Only what is tapped.
    assert!(t.lives("Hill Giant"));
    t.activate(A, "Ecstatic Awakener", &[]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Splinter, Aging Champion") && t.lives("Awoken Demon"));
    assert_eq!((t.hand_size(A), t.hand_size(B), t.pt("Awoken Demon")), (2, 1, (4, 4)));
}
