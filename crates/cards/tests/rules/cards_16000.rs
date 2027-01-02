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

/// Yes, and then everything with one of these names, as often as possible.
fn pick_these(t: &mut Table, names: &[&str]) {
    while !t.has_priority() {
        let is = |c: &&Choice| match c {
            Choice::Object(o) | Choice::Cast(o) | Choice::Target(Target::Object(o)) => {
                names.iter().any(|n| t.game.name(*o) == *n)
            }
            Choice::Yes => true,
            _ => false,
        };
        let c = t.options().iter().find(is).cloned();
        t.submit(c.unwrap_or(Choice::Done));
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
        let costs = vec!["sacrifice a creature, modified".into(), "sacrifice a creature".into()];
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

/// Attacks with these, and goes to the end of the combat.
fn hit(t: &mut Table, names: &[&str]) {
    t.attack(names);
    t.until(|t| t.game.step() == Step::CombatDamage);
}
fn others(t: &Table, p: PlayerId, name: &str) -> Vec<ObjectId> {
    let all = t.all_on_field(name).into_iter();
    all.filter(|o| t.game.controller(*o) == Some(p)).collect()
}

/// Under the library from everywhere, but no tokens.
#[test]
fn wheel_of_sun_and_moon() {
    let mut t = duel(
        (&[], &["Wheel of Sun and Moon", "Shock", "Murder", "Raise the Alarm"]),
        (&["Hill Giant"], &[]),
    );
    t.cast_and_resolve(A, "Wheel of Sun and Moon", &[Target::Player(B)]);
    let giant = t.target("Hill Giant");
    let size = t.game.player(B).library.len();
    t.cast_and_resolve(A, "Murder", &[giant]);
    assert_eq!(
        (graveyard(&t, A), graveyard(&t, B), t.game.player(B).library.len()),
        (1, 0, size + 1)
    );
    let last = t.game.player(B).library[0];
    assert_eq!(t.game.name(last), "Hill Giant");
}

/// As much as it took, whatever happened in between.
#[test]
fn soulgorger_orgg() {
    let mut t = duel((&[], &["Soulgorger Orgg", "Murder", "Shock"]), (&[], &[]));
    t.cast(A, "Soulgorger Orgg", &[]);
    finish(&mut t, true);
    assert_eq!(t.life(A), 1);
    let orgg = t.target("Soulgorger Orgg");
    t.cast_and_resolve(A, "Murder", &[orgg]);
    finish(&mut t, true);
    assert_eq!(t.life(A), 20);
}

#[test]
fn mossbridge_troll() {
    let mut t = duel(
        (&["Mossbridge Troll", "Craw Wurm", "Serra Angel"], &["Murder", "Murder"]),
        (&[], &[]),
    );
    let troll = t.target("Mossbridge Troll");
    t.activate(A, "Mossbridge Troll", &[]);
    finish(&mut t, true);
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!(t.pt("Mossbridge Troll"), (25, 25));
    assert!(t.object("Craw Wurm").tapped && t.object("Serra Angel").tapped);
    t.cast_and_resolve(A, "Murder", &[troll]);
    t.cast_and_resolve(A, "Murder", &[troll]);
    assert!(t.lives("Mossbridge Troll") && t.object("Mossbridge Troll").tapped);
}

/// One creature card of the player who was hit, and only in this turn.
#[test]
fn whispersteel_dagger() {
    let mut s = setup_and(
        (&["Whispersteel Dagger", "Grizzly Bears"], &[]),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm", "Shock"],
    );
    s.seat(B).graveyard = vec!["Hill Giant".into(), "Craw Wurm".into(), "Shock".into()];
    s.seat(A).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Whispersteel Dagger", &[bears]);
    t.resolve_all();
    hit(&mut t, &["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert!(t.castable("Hill Giant") && !t.castable("Shock"));
    assert_eq!(t.ways("Craw Wurm").len(), 1);
    cast_from_anywhere(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert!(!t.castable("Craw Wurm"));
}

#[test]
fn lucius_the_eternal() {
    let mut t = duel((&["Lucius the Eternal"], &["Murder", "Murder"]), (&["Hill Giant"], &[]));
    let (lucius, giant) = (t.target("Lucius the Eternal"), t.target("Hill Giant"));
    t.cast(A, "Murder", &[lucius]);
    t.resolve();
    if !t.has_priority() {
        t.submit(Choice::Target(giant));
    }
    t.resolve_all();
    assert!(t.in_exile("Lucius the Eternal"));
    t.cast_and_resolve(A, "Murder", &[giant]);
    assert!(t.lives("Lucius the Eternal"));
}

#[test]
fn assimilate_essence() {
    for pays in [true, false] {
        let mut t = duel((&[], &["Assimilate Essence"]), (&[], &["Grizzly Bears"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Grizzly Bears", &[]);
        let bears = Target::Object(t.game.stack().last().unwrap().id);
        t.cast(A, "Assimilate Essence", &[bears]);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        t.submit(if pays { Choice::Yes } else { Choice::No });
        finish(&mut t, true);
        assert_eq!(
            (t.lives("Grizzly Bears"), mine(&t, A, "Incubator")),
            (pays, pays as usize)
        );
    }
}

/// Whoever hits you takes it along.
#[test]
fn contested_game_ball() {
    let mut t = duel((&["Contested Game Ball"], &[]), (&["Hill Giant", "Craw Wurm"], &[]));
    t.activate(A, "Contested Game Ball", &[]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), counters(&t, "Contested Game Ball", "point")), (1, 1));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant", "Craw Wurm"]);
    t.to(Step::EndCombat);
    assert_eq!(mine(&t, B, "Contested Game Ball"), 1);
    assert!(!t.object("Contested Game Ball").tapped);
}

/// Each player looks for the name that they said themselves.
#[test]
fn conundrum_sphinx() {
    let s = setup_and((&["Conundrum Sphinx"], &[]), (&[], &[]), &["Shock", "Hill Giant"]);
    let mut t = s.on_top(A, &["Shock"]).on_top(B, &["Hill Giant"]).start();
    t.go_to_turn(3, Step::PrecombatMain);
    let (mine, theirs) = (t.hand_size(A), t.hand_size(B));
    t.attack(&["Conundrum Sphinx"]);
    t.resolve();
    let top = |t: &Table, p: PlayerId| t.game.name(*t.game.player(p).library.last().unwrap()).to_string();
    let (a, b) = (top(&t, A), top(&t, B));
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Word(b.clone()));
    t.submit(Choice::Word(b.clone()));
    assert_eq!((t.hand_size(A) - mine, t.hand_size(B) - theirs), ((a == b) as usize, 1));
}

#[test]
fn the_three_seasons() {
    let mut s = setup_and(
        (&["The Three Seasons"], &[]),
        (&[], &[]),
        &["Shock", "Hill Giant", "Craw Wurm"],
    );
    s.seat(B).graveyard = vec!["Shock".into(), "Hill Giant".into(), "Craw Wurm".into(), "Shock".into()];
    let mut t = s.start();
    let library = t.game.player(B).library.len();
    t.until(|t| counters(t, "The Three Seasons", "lore") == 3 || !t.lives("The Three Seasons"));
    t.resolve();
    t.until(|t| {
        t.options()
            .iter()
            .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == "Craw Wurm"))
    });
    assert_eq!(t.asked_player(), A);
    for name in ["Craw Wurm", "Shock", "Hill Giant"] {
        choose(&mut t, name);
    }
    finish(&mut t, true);
    assert_eq!(graveyard(&t, B), 1);
    assert!(t.game.player(B).library.len() + 3 > library);
}

/// Everything that was discarded at once, and it knows them as it dies.
#[test]
fn toluz() {
    let mut t = duel(
        (
            &["Toluz, Clever Conductor"],
            &["Steamcore Scholar", "Hill Giant", "Shock", "Murder"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Steamcore Scholar", &[]);
    t.resolve();
    t.resolve();
    // Two cards, or one instant.
    t.until(|t| !t.has_priority());
    t.no();
    choose(&mut t, "Shock");
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(t.in_exile("Hill Giant") && t.in_exile("Shock"));
    assert_eq!(graveyard(&t, A), 0);
    let toluz = t.target("Toluz, Clever Conductor");
    t.cast(A, "Murder", &[toluz]);
    finish(&mut t, true);
    assert!(t.holds(A, "Hill Giant") && t.holds(A, "Shock"));
}

#[test]
fn power_pack() {
    let mut s = setup_and((&["Power Pack"], &[]), (&[], &[]), &["Divination"]);
    s.seat(A).graveyard = vec!["Divination".into()];
    let mut t = s.start();
    hit(&mut t, &["Power Pack"]);
    t.to(Step::PostcombatMain);
    assert!(t.in_exile("Divination"));
    t.go_to_turn(3, Step::Upkeep);
    let hand = t.hand_size(A);
    t.resolve();
    cast_from_anywhere(&mut t, "Divination");
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 2);
    assert!(t.in_exile("Divination"));
}

#[test]
fn spiny_starfish() {
    let mut t = duel((&["Spiny Starfish"], &["Shock", "Shock"]), (&[], &[]));
    for _ in 0..2 {
        let it = t.target("Spiny Starfish");
        t.activate(A, "Spiny Starfish", &[]);
        t.resolve_all();
        t.cast_and_resolve(A, "Shock", &[it]);
    }
    assert!(t.lives("Spiny Starfish"));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(mine(&t, A, "Starfish"), 2);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(mine(&t, A, "Starfish"), 2);
}

/// To each player and creature as many as that side has.
#[test]
fn incite_rebellion() {
    let mut t = duel(
        (&["Craw Wurm"], &["Incite Rebellion"]),
        (&["Hill Giant", "Serra Angel", "Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Incite Rebellion", &[]);
    assert_eq!((t.life(A), t.life(B)), (19, 17));
    assert!(!t.lives("Hill Giant") && t.lives("Serra Angel") && t.lives("Craw Wurm"));
    assert_eq!((t.object("Serra Angel").damage, t.object("Craw Wurm").damage), (3, 1));
}

/// Its owner can block it, others can't.
#[test]
fn become_the_pilot() {
    for to in [B, PlayerId(2)] {
        let mut t = setup((&[], &["Become the Pilot"]), (&["Hill Giant", "Craw Wurm"], &[]))
            .players(3)
            .start();
        let giant = others(&t, B, "Hill Giant")[0];
        t.cast_and_resolve(A, "Become the Pilot", &[Target::Object(giant)]);
        assert_eq!(t.game.characteristics(giant).unwrap().power, Some(5));
        t.until(|t| t.game.turn() == 4 && *t.kind() == DecisionKind::DeclareAttackers);
        t.submit(Choice::Attack {
            attacker: giant,
            defender: Target::Player(to),
        });
        if *t.kind() == DecisionKind::DeclareAttackers {
            t.submit(Choice::Done);
        }
        t.until(|t| *t.kind() == DecisionKind::DeclareBlockers || t.game.step() == Step::EndCombat);
        assert_eq!(t.game.step() == Step::DeclareBlockers, to == B);
    }
}

#[test]
fn reweave() {
    let s = setup_and(
        (&[], &["Reweave"]),
        (&["Hill Giant"], &[]),
        &["Divination", "Sol Ring", "Ornithopter"],
    );
    let mut t = s.on_top(B, &["Divination", "Sol Ring", "Ornithopter"]).start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Reweave", &[giant]);
    assert!(t.in_graveyard(B, "Hill Giant") && !t.lives("Sol Ring"));
    assert_eq!(mine(&t, B, "Ornithopter"), 1);
}

#[test]
fn desdemona() {
    let mut s = setup_and(
        (&["Desdemona, Freedom's Edge"], &[]),
        (&[], &[]),
        &["Ornithopter", "Shock", "Craw Wurm"],
    );
    s.seat(A).graveyard = ["Ornithopter", "Shock", "Shock", "Craw Wurm"].map(String::from).into();
    let mut t = s.start();
    t.attack(&["Desdemona, Freedom's Edge"]);
    let bird = dead(&t, A, "Ornithopter");
    if !t.has_priority() {
        t.submit(Choice::Target(bird));
    }
    t.to(Step::PostcombatMain);
    cast_from_anywhere(&mut t, "Ornithopter");
    finish(&mut t, true);
    assert!(t.lives("Ornithopter"));
    assert_eq!(graveyard(&t, A), 1);
}

/// The sizes of the others follow from its power once, as it happens.
#[test]
fn sita_varma() {
    let mut t = duel(
        (&["Sita Varma, Masked Racer", "Craw Wurm"], &["Giant Growth"]),
        (&["Hill Giant"], &[]),
    );
    let card = t.activations("Sita Varma, Masked Racer")[0].clone();
    t.submit(card);
    while !t.has_priority() {
        let c = if matches!(t.kind(), DecisionKind::PayMana { .. }) {
            Choice::AutoPay
        } else {
            Choice::Number(3)
        };
        t.submit(c);
    }
    finish(&mut t, true);
    assert_eq!(
        (t.pt("Sita Varma, Masked Racer"), t.pt("Craw Wurm"), t.pt("Hill Giant")),
        ((5, 6), (5, 5), (3, 3))
    );
    let sita = t.target("Sita Varma, Masked Racer");
    t.cast_and_resolve(A, "Giant Growth", &[sita]);
    assert_eq!(t.pt("Craw Wurm"), (5, 5));
    assert!(t.activations("Sita Varma, Masked Racer").is_empty());
}

/// For each opponent another helper, and no more than its power.
#[test]
fn nihiloor() {
    let s = setup(
        (&["Hill Giant", "Craw Wurm"], &["Nihiloor", "Murder"]),
        (&["Serra Angel"], &[]),
    );
    let mut t = s.players(3).start();
    t.cast(A, "Nihiloor", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    // The giant is too weak for the first angel.
    assert_eq!(mine(&t, A, "Serra Angel"), 1);
    assert_eq!(others(&t, B, "Serra Angel").len(), 1);
    t.go_to_turn(4, Step::PrecombatMain);
    t.attack(&["Hill Giant"]);
    assert_eq!(t.life(A), 20);
    let angel = others(&t, A, "Serra Angel")[0];
    t.go_to_turn(7, Step::PrecombatMain);
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: angel,
        defender: Target::Player(B),
    });
    t.submit(Choice::Done);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(PlayerId(2))), (22, 18));
    let it = t.target("Nihiloor");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert_eq!(mine(&t, A, "Serra Angel"), 0);
}

#[test]
fn cheaper_on_other_turns() {
    for (name, mana) in [("Geyser Drake", 2), ("Naiad of Hidden Coves", 1)] {
        let mut t = duel((&[name], &["Divination", "Shock"]), (&["Hill Giant"], &[]));
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Divination", &[]);
        assert_eq!(tapped_lands(&t, A), 3, "{name}");
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        let before = tapped_lands(&t, A);
        t.cast_and_resolve(A, "Shock", &[giant]);
        assert_eq!(tapped_lands(&t, A) - before, 1, "{name} {mana}");
    }
}

#[test]
fn arachnoform_and_collision_course() {
    let mut t = duel(
        (&["Hill Giant", "Sky Skiff"], &["Arachnoform", "Collision Course"]),
        (&["Craw Wurm", "Sol Ring", "Grizzly Bears"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Arachnoform", &[giant]);
    assert_eq!(t.pt("Hill Giant"), (5, 5));
    assert!(t.now("Hill Giant").has(&Keyword::Reach) && t.now("Hill Giant").is_a("Goat"));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Collision Course", &[]);
    t.submit(Choice::Mode(0));
    t.submit(Choice::Target(bears));
    finish(&mut t, true);
    assert!(!t.lives("Grizzly Bears"));
}

#[test]
fn searing_blaze() {
    for land in [false, true] {
        let mut t = duel(
            (&[], &["Searing Blaze", "Mountain"]),
            (&["Hill Giant", "Craw Wurm"], &[]),
        );
        if land {
            let play = t
                .options()
                .iter()
                .find(|c| matches!(c, Choice::PlayLand { .. }))
                .unwrap()
                .clone();
            t.submit(play);
        }
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Searing Blaze", &[Target::Player(B), giant]);
        assert_eq!(
            (t.life(B), t.lives("Hill Giant")),
            if land { (17, false) } else { (19, true) }
        );
    }
}

#[test]
fn spinal_embrace() {
    let mut t = duel((&[], &["Spinal Embrace"]), (&["Craw Wurm"], &[]));
    assert!(!t.castable("Spinal Embrace"));
    t.to(Step::BeginCombat);
    t.give_priority(A);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Spinal Embrace", &[wurm]);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    t.attack(&["Craw Wurm"]);
    t.to(Step::End);
    t.resolve_all();
    assert!(t.in_graveyard(B, "Craw Wurm"));
    assert_eq!((t.life(A), t.life(B)), (24, 14));
}

#[test]
fn infernal_kirin() {
    let mut t = duel(
        (&["Infernal Kirin"], &["Thief of Hope"]),
        (&[], &["Divination", "Hill Giant", "Kird Ape", "Cancel"]),
    );
    t.cast(A, "Thief of Hope", &[Target::Player(B)]);
    t.resolve();
    assert!(!t.holds(B, "Divination") && !t.holds(B, "Cancel"));
    assert!(t.holds(B, "Hill Giant") && t.holds(B, "Kird Ape"));
}

#[test]
fn say_its_name() {
    let s = setup_and(
        (&[], &["Say Its Name"]),
        (&[], &[]),
        &["Altanak, the Thrice-Called", "Hill Giant"],
    );
    let mut s = s.on_top(A, &["Hill Giant"]);
    s.seat(A).graveyard = vec!["Say Its Name".into(), "Say Its Name".into()];
    s.seat(A).library.push("Altanak, the Thrice-Called".into());
    let mut t = s.start();
    t.cast(A, "Say Its Name", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(t.holds(A, "Hill Giant"));
    let Target::Object(say) = dead(&t, A, "Say Its Name") else {
        panic!()
    };
    let say = t.activations_of(say)[0].clone();
    t.submit(say);
    finish(&mut t, true);
    for _ in 0..4 {
        if t.lives("Altanak, the Thrice-Called") {
            break;
        }
        t.resolve();
        finish(&mut t, true);
    }
    assert!(t.lives("Altanak, the Thrice-Called"));
    assert_eq!(graveyard(&t, A), 2);
}

#[test]
fn empires() {
    let mut t = duel((&["Scepter of Empires", "Throne of Empires"], &[]), (&[], &[]));
    t.activate(A, "Scepter of Empires", &[Target::Player(B)]);
    t.activate(A, "Throne of Empires", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), mine(&t, A, "Soldier")), (19, 1));
}

/// The owner of the creature chooses between the two.
#[test]
fn a_price_to_pay() {
    for pays in [true, false] {
        let mut t = duel(
            (&["Dwarven Driller"], &["Blazing Salvo", "Molten Influence"]),
            (&["Hill Giant"], &["Divination"]),
        );
        let answer = |t: &mut Table| {
            while !t.has_priority() {
                let c = if pays { Choice::Yes } else { Choice::No };
                assert_eq!(t.player_to_act(), B);
                t.submit(c);
            }
        };
        let giant = t.target("Hill Giant");
        t.cast(A, "Blazing Salvo", &[giant]);
        t.resolve();
        answer(&mut t);
        assert_eq!(
            (t.life(B), t.lives("Hill Giant")),
            if pays { (15, true) } else { (20, false) }
        );
        let land = t.game.battlefield().iter().copied();
        let land = land.filter(|id| t.game.controller(*id) == Some(B));
        let mut land = land.filter(|id| t.game.characteristics(*id).unwrap().types.contains(&CardType::Land));
        let land = land.next_back().unwrap();
        t.activate(A, "Dwarven Driller", &[Target::Object(land)]);
        t.resolve();
        answer(&mut t);
        assert_eq!(
            (t.life(B), t.game.object(land).is_some()),
            if pays { (13, true) } else { (20, false) }
        );
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Divination", &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.give_priority(A);
        t.cast(A, "Molten Influence", &[spell]);
        t.resolve();
        answer(&mut t);
        let cards = t.hand_size(B);
        t.resolve_all();
        assert_eq!((t.life(B), t.hand_size(B) - cards), if pays { (9, 2) } else { (20, 0) });
    }
}

#[test]
fn getaway_barrel() {
    let s = setup_and((&["Getaway Barrel"], &["Shatter"]), (&[], &[]), &["Hill Giant"]);
    let mut t = s.on_top(A, &["Shatter", "Hill Giant"]).start();
    let barrel = t.target("Getaway Barrel");
    t.cast_and_resolve(A, "Shatter", &[barrel]);
    t.resolve_all();
    assert!(t.lives("Hill Giant"));
}

#[test]
fn souls_of_the_faultless() {
    let mut t = duel((&["Hill Giant"], &[]), (&["Souls of the Faultless"], &[]));
    t.attack(&["Hill Giant"]);
    t.block(&[("Souls of the Faultless", "Hill Giant")]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (17, 23));
}

#[test]
fn cannibalize() {
    let mut t = duel((&[], &["Cannibalize"]), (&["Hill Giant", "Craw Wurm"], &[]));
    let (giant, wurm) = (t.target("Hill Giant"), t.target("Craw Wurm"));
    t.cast(A, "Cannibalize", &[giant, wurm]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert!(t.in_exile("Craw Wurm"));
    assert_eq!(t.pt("Hill Giant"), (5, 5));
}

#[test]
fn qasali_ambusher() {
    let mut t = duel((&["Hill Giant"], &[]), (&[], &["Qasali Ambusher"]));
    t.go_to_attackers();
    t.attack(&["Hill Giant"]);
    t.give_priority(B);
    assert_eq!(t.ways("Qasali Ambusher").len(), 1);
    t.cast_by(B, "Qasali Ambusher", "other cost");
    t.resolve();
    assert!(t.lives("Qasali Ambusher"));
    assert_eq!(tapped_lands(&t, B), 0);
}

#[test]
fn skyway_robber() {
    let mut s = setup_and((&[], &[]), (&[], &[]), &["Skyway Robber", "Divination", "Hill Giant"]);
    s.seat(A).graveyard = [
        "Skyway Robber",
        "Divination",
        "Hill Giant",
        "Hill Giant",
        "Hill Giant",
        "Hill Giant",
    ]
    .map(Into::into)
    .to_vec();
    let mut t = s.start();
    cast_from_anywhere(&mut t, "Skyway Robber");
    finish(&mut t, true);
    for _ in 0..3 {
        if !t.lives("Skyway Robber") {
            t.resolve();
        }
    }
    assert!(t.lives("Skyway Robber") && t.in_exile("Divination"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Skyway Robber"]);
    t.until(|t| t.life(B) < 20);
    let cards = t.hand_size(A);
    t.until(|t| matches!(t.kind(), DecisionKind::MayCast { .. }));
    cast_from_anywhere(&mut t, "Divination");
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), cards + 2);
}

#[test]
fn bioessence_hydra() {
    let mut t = duel(
        (&["Chandra, Torch of Defiance"], &["Bioessence Hydra", "Ajani Goldmane"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Bioessence Hydra", &[]);
    assert_eq!(counters(&t, "Bioessence Hydra", "+1/+1"), 4);
    t.cast_and_resolve(A, "Ajani Goldmane", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Bioessence Hydra", "+1/+1"), 8);
}

#[test]
fn skeletal_swarming() {
    let mut t = duel((&["Skeletal Swarming"], &["Shock"]), (&["Grizzly Bears"], &[]));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Skeleton"), 1);
    assert_eq!(t.pt("Skeleton"), (1, 1));
    t.go_to_turn(3, Step::PrecombatMain);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    t.attack(&["Skeleton"]);
    t.to(Step::End);
    t.resolve_all();
    let all = others(&t, A, "Skeleton");
    assert_eq!(all.len(), 3);
    assert_eq!(t.game.characteristics(all[0]).unwrap().power, Some(3));
}

#[test]
fn trench_gorger() {
    let mut s = setup_and((&[], &["Trench Gorger"]), (&[], &[]), &["Hill Giant"]);
    let library = ["Forest", "Forest", "Hill Giant", "Mountain", "Hill Giant", "Hill Giant"];
    s.seat(A).library = library.map(Into::into).to_vec();
    let mut t = s.start();
    t.cast_and_resolve(A, "Trench Gorger", &[]);
    pick_these(&mut t, &["Forest", "Mountain"]);
    assert_eq!(t.pt("Trench Gorger"), (3, 3));
}

#[test]
fn sasaya() {
    let hand = ["Forest"; 7];
    let mut t = duel((&["Sasaya, Orochi Ascendant"], &hand), (&[], &[]));
    t.activate(A, "Sasaya, Orochi Ascendant", &[]);
    t.resolve_all();
    assert!(t.lives("Sasaya's Essence"));
    let forest = others(&t, A, "Forest");
    let tap = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::TapForMana { .. }) && format!("{c:?}").contains(&format!("{:?}", forest[0])));
    let tap = tap.unwrap().clone();
    t.submit(tap);
    assert_eq!(t.game.player(A).mana.total() as usize, forest.len());
}

#[test]
fn mirror_of_fate() {
    let s = setup(
        (&["Mirror of Fate", "Hill Giant"], &["Swords to Plowshares"]),
        (&[], &[]),
    );
    let mut t = s.library_size(A, 9).start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Swords to Plowshares", &[giant]);
    t.activate(A, "Mirror of Fate", &[]);
    t.resolve();
    while !t.has_priority() {
        let c = named(&t, "Hill Giant");
        let c = if t.options().contains(&c) { c } else { Choice::Done };
        t.submit(c);
    }
    assert_eq!(t.game.player(A).library.len(), 1);
    assert!(!t.in_exile("Hill Giant"));
}

#[test]
fn amulet_of_safekeeping() {
    let mut t = duel((&[], &["Shock", "Shock"]), (&["Amulet of Safekeeping"], &[]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve();
    if !t.has_priority() {
        t.submit(Choice::No);
    }
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    t.cast(A, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!(t.life(A), 18);
}

#[test]
fn possibility_technician() {
    let s = setup_and(
        (&[], &["Possibility Technician", "Lightning Bolt"]),
        (&[], &[]),
        &["Kird Ape"],
    );
    let mut t = s.on_top(A, &["Kird Ape"]).start();
    t.cast_and_resolve(A, "Possibility Technician", &[]);
    t.resolve_all();
    assert!(t.in_exile("Kird Ape") && t.castable("Kird Ape"));
    let who = t.target("Possibility Technician");
    t.cast_and_resolve(A, "Lightning Bolt", &[who]);
    assert!(!t.castable("Kird Ape"));
}

#[test]
fn savage_swipe() {
    for (who, lives) in [("Grizzly Bears", true), ("Hill Giant", false)] {
        let mut t = duel((&[who], &["Savage Swipe"]), (&["Centaur Courser"], &[]));
        let (me, it) = (t.target(who), t.target("Centaur Courser"));
        t.cast_and_resolve(A, "Savage Swipe", &[me, it]);
        assert_eq!(t.lives(who), lives);
        assert!(!t.lives("Centaur Courser"));
    }
}

#[test]
fn drain_life() {
    for (who, x, gains) in [("Hill Giant", 5, 3), ("Ajani Goldmane", 5, 4), ("", 2, 2)] {
        let s = setup((&[], &["Drain Life"]), (&["Hill Giant", "Ajani Goldmane"], &[]));
        let mut t = s.start();
        let to = if who.is_empty() {
            Target::Player(B)
        } else {
            t.target(who)
        };
        let before = t.life(A);
        t.cast(A, "Drain Life", &[]);
        while !t.has_priority() {
            let c = [Choice::Number(x), Choice::Target(to), Choice::AutoPay];
            let c = c.into_iter().find(|c| t.options().contains(c));
            t.submit(c.unwrap_or(Choice::Done));
        }
        t.resolve();
        assert_eq!(t.life(A) - before, gains, "{who}");
    }
}

#[test]
fn commander_spock() {
    for (top, lives, drawn) in [("Grizzly Bears", true, 0), ("Craw Wurm", false, 1), ("Forest", true, 0)] {
        let s = setup_and((&[], &["Commander Spock"]), (&[], &[]), &["Grizzly Bears", "Craw Wurm"]);
        let mut t = s.on_top(A, &[top]).start();
        let (cards, before) = (t.hand_size(A), t.all_on_field(top).len());
        t.cast_and_resolve(A, "Commander Spock", &[]);
        pick_these(&mut t, &[top]);
        t.resolve_all();
        assert_eq!(t.all_on_field(top).len() > before, lives, "{top}");
        assert_eq!(t.hand_size(A), cards - 1 + drawn);
    }
}

#[test]
fn kang() {
    let mut t = duel(
        (&["Kang the Conqueror", "Aerial Doombot"], &[]),
        (&["Aerial Doombot"], &[]),
    );
    t.activate(A, "Kang the Conqueror", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Kang the Conqueror"), (5, 6));
    let bot = others(&t, A, "Aerial Doombot")[0];
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.game.active_player(), A);
    assert!(t.activations_of(bot).is_empty());
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.activations_of(bot).len(), 1);
}

#[test]
fn shaun_and_rebecca() {
    let mut t = duel((&["Shaun & Rebecca, Agents"], &[]), (&[], &[]));
    let who = t.on_field("Shaun & Rebecca, Agents");
    let tap = t.activations_of(who).first().cloned();
    let tap = tap.or_else(|| {
        let id = format!("{who:?}");
        let mut all = t.options().iter();
        all.find(|c| matches!(c, Choice::TapForMana { .. }) && format!("{c:?}").contains(&id))
            .cloned()
    });
    t.submit(tap.unwrap());
    assert_eq!(t.game.player(A).mana.to_string(), "{C}");
    t.resolve_all();
    assert_eq!(graveyard(&t, A), 2);
}

#[test]
fn collision_of_realms() {
    let s = setup_and(
        (&["Hill Giant"], &["Collision of Realms"]),
        (&["Grizzly Bears", "Grizzly Bears"], &[]),
        &["Craw Wurm", "Shock"],
    );
    let mut t = s.library_size(A, 0).library_size(B, 0).start();
    t.cast_and_resolve(A, "Collision of Realms", &[]);
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, B, "Grizzly Bears")), (1, 1));
    assert_eq!(t.game.player(B).library.len(), 1);
}

#[test]
fn stangg() {
    for gear in [false, true] {
        let names: &[&str] = if gear {
            &["Stangg, Echo Warrior", "Bonesplitter"]
        } else {
            &["Stangg, Echo Warrior"]
        };
        let mut t = duel((names, &[]), (&[], &[]));
        if gear {
            let stangg = t.target("Stangg, Echo Warrior");
            t.activate(A, "Bonesplitter", &[stangg]);
            t.resolve_all();
        }
        t.attack(&["Stangg, Echo Warrior"]);
        t.resolve_all();
        assert_eq!(t.pt("Stangg Twin"), if gear { (5, 4) } else { (3, 4) });
        assert_eq!(t.all_on_field("Bonesplitter").len(), 2 * usize::from(gear));
        t.to(Step::End);
        t.resolve_all();
        assert!(t.lives("Stangg, Echo Warrior") && !t.lives("Stangg Twin"));
        assert_eq!(t.all_on_field("Bonesplitter").len(), usize::from(gear));
        assert_eq!(t.life(B), if gear { 10 } else { 14 });
    }
}

#[test]
fn absorbing_man() {
    let mut t = duel((&["Absorbing Man"], &[]), (&["Sol Ring"], &[]));
    t.go_to_turn(3, Step::Draw);
    let ring = t.target("Sol Ring");
    t.until(|t| matches!(t.kind(), DecisionKind::ChooseTarget { .. }));
    t.submit(Choice::Target(ring));
    t.resolve_all();
    let now = t.now("Absorbing Man");
    assert!(now.is(CardType::Artifact) && now.is(CardType::Creature) && now.is_a("Villain"));
    assert!(now.has(&Keyword::Vigilance));
    assert_eq!(t.pt("Absorbing Man"), (4, 4));
    t.go_to_turn(5, Step::Upkeep);
    assert!(!t.now("Absorbing Man").is(CardType::Artifact));
}

#[test]
fn viral_spawning() {
    let mut s = setup_and((&["Branchblight Stalker"], &[]), (&[], &[]), &["Viral Spawning"]);
    s.seat(A).graveyard = vec!["Viral Spawning".into()];
    let mut t = s.start();
    for turn in [1, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        hit(&mut t, &["Branchblight Stalker"]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.ways("Viral Spawning").len(), usize::from(turn == 3));
    }
    cast_from_anywhere(&mut t, "Viral Spawning");
    finish(&mut t, true);
    assert!(t.in_exile("Viral Spawning"));
    assert_eq!(mine(&t, A, "Phyrexian Beast"), 1);
}

#[test]
fn aetherborn_marauder() {
    let mut t = duel(
        (
            &["Hill Giant", "Craw Wurm"],
            &["Aetherborn Marauder", "Battlegrowth", "Battlegrowth"],
        ),
        (&[], &[]),
    );
    for name in ["Hill Giant", "Craw Wurm"] {
        let to = t.target(name);
        t.cast_and_resolve(A, "Battlegrowth", &[to]);
    }
    t.cast(A, "Aetherborn Marauder", &[]);
    t.resolve();
    t.resolve();
    while !t.has_priority() {
        let most = t.options().iter().rfind(|c| matches!(c, Choice::Number(_)));
        let c = most.cloned().unwrap_or_else(|| t.options()[0].clone());
        t.submit(c);
    }
    assert_eq!(counters(&t, "Aetherborn Marauder", "+1/+1"), 2);
    assert_eq!(t.pt("Hill Giant"), (3, 3));
}

#[test]
fn greenbelt_rampager() {
    let mut t = duel((&[], &["Greenbelt Rampager"]), (&[], &[]));
    for n in 1..=3 {
        t.cast_and_resolve(A, "Greenbelt Rampager", &[]);
        t.resolve_all();
        assert_eq!(t.lives("Greenbelt Rampager"), n == 3);
    }
}

#[test]
fn mercurial_transformation() {
    let mut t = duel((&[], &["Mercurial Transformation"]), (&["Serra Angel"], &[]));
    let angel = t.target("Serra Angel");
    t.cast(A, "Mercurial Transformation", &[angel]);
    t.resolve();
    t.submit(Choice::Word("1/1 Frog".into()));
    let now = t.now("Serra Angel");
    assert!(now.is_a("Frog") && !now.is_a("Angel") && !now.has(&Keyword::Flying));
    assert_eq!(t.pt("Serra Angel"), (1, 1));
}

#[test]
fn akim() {
    let mut t = duel(
        (&["Akim, the Soaring Wind"], &["Raise the Alarm", "Raise the Alarm"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Soldier"), mine(&t, A, "Bird")), (2, 1));
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Soldier"), mine(&t, A, "Bird")), (4, 1));
}

#[test]
fn allure_of_the_unknown() {
    let s = setup_and((&[], &["Allure of the Unknown"]), (&[], &[]), &["Divination", "Shock"]);
    let mut t = s
        .on_top(A, &["Divination", "Shock", "Forest", "Forest", "Forest", "Forest"])
        .start();
    t.cast(A, "Allure of the Unknown", &[]);
    t.resolve();
    let theirs = t.hand_size(B);
    assert_eq!(t.player_to_act(), B);
    choose(&mut t, "Divination");
    pick_these(&mut t, &["Divination"]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B) - theirs), (5, 2));
}

#[test]
fn starfleet_academy() {
    let mut t = duel(
        (&["Starfleet Academy", "Elvish Warrior", "Goblin Piker"], &[]),
        (&[], &[]),
    );
    let id = t.on_field("Starfleet Academy");
    let big = t.activations_of(id).last().cloned().unwrap();
    t.submit(big);
    while !t.has_priority() {
        let c = [Choice::AutoPay].into_iter().find(|c| t.options().contains(c));
        let c = c.unwrap_or_else(|| t.options()[0].clone());
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.to_string(), "{W}{W}{W}");
}

#[test]
fn elite_arcanist() {
    let mut t = duel((&[], &["Elite Arcanist", "Lightning Bolt"]), (&[], &[]));
    t.cast_and_resolve(A, "Elite Arcanist", &[]);
    pick_these(&mut t, &["Lightning Bolt"]);
    assert!(t.in_exile("Lightning Bolt"));
    t.go_to_turn(3, Step::PrecombatMain);
    let before = tapped_lands(&t, A);
    t.activate(A, "Elite Arcanist", &[]);
    assert_eq!(tapped_lands(&t, A), before + 1);
    t.resolve();
    while !t.has_priority() {
        let c = [at(B), Choice::Yes].into_iter().find(|c| t.options().contains(c));
        let c = c.unwrap_or_else(|| t.options()[0].clone());
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.life(B), 17);
    assert!(t.in_exile("Lightning Bolt"));
}

#[test]
fn vesuvan_doppelganger() {
    let mut t = duel((&[], &["Vesuvan Doppelganger"]), (&["Hill Giant", "Craw Wurm"], &[]));
    t.cast(A, "Vesuvan Doppelganger", &[]);
    t.resolve();
    pick_these(&mut t, &["Hill Giant"]);
    let copy = others(&t, A, "Hill Giant")[0];
    let blue: std::collections::BTreeSet<Color> = [Color::U].into();
    assert_eq!(t.game.characteristics(copy).unwrap().colors, blue);
    for (turn, name) in [(3, "Craw Wurm"), (5, "Hill Giant")] {
        t.until(|t| t.game.turn() == turn && matches!(t.kind(), DecisionKind::ChooseTarget { .. }));
        let to = target_of(&t, B, name);
        t.submit(Choice::Target(to));
        t.resolve();
        t.submit(Choice::Yes);
        assert_eq!(t.game.name(copy), name);
        assert_eq!(t.game.characteristics(copy).unwrap().colors, blue);
    }
}

#[test]
fn path_of_mettle() {
    let names = ["Serra Angel", "Raging Goblin", "Llanowar Elves"];
    let mut t = duel((&names, &["Path of Mettle"]), (&["Elvish Warrior"], &[]));
    t.cast_and_resolve(A, "Path of Mettle", &[]);
    t.resolve_all();
    assert!(!t.lives("Llanowar Elves") && t.lives("Raging Goblin"));
    t.attack(&["Serra Angel", "Raging Goblin"]);
    t.resolve_all();
    assert!(t.lives("Metzali, Tower of Triumph"));
}

#[test]
fn kaust() {
    let s = setup((&["Kaust, Eyes of the Glade"], &["Battering Craghorn"]), (&[], &[]));
    let mut t = s.start();
    let down = t.options().iter().find(|c| matches!(c, Choice::CastAs { .. })).cloned();
    t.submit(down.unwrap());
    finish(&mut t, true);
    t.go_to_turn(3, Step::PrecombatMain);
    let id = t
        .game
        .battlefield()
        .iter()
        .copied()
        .find(|id| t.game.object(*id).unwrap().face_down.is_some());
    let id = id.unwrap();
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: id,
        defender: Target::Player(B),
    });
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    t.activate(A, "Kaust, Eyes of the Glade", &[Target::Object(id)]);
    t.resolve_all();
    assert!(t.lives("Battering Craghorn"));
    let cards = t.hand_size(A);
    t.to(Step::PostcombatMain);
    assert_eq!(t.hand_size(A), cards + 1);
}

#[test]
fn the_fantastic_four() {
    let hand = [
        "The Fantastic Four",
        "Serra Angel",
        "Hill Giant",
        "Craw Wurm",
        "Grizzly Bears",
    ];
    let mut t = duel((&[], &hand), (&[], &[]));
    t.cast(A, "The Fantastic Four", &[]);
    t.resolve();
    t.submit(Choice::Mode(0));
    t.resolve();
    assert!(t.lives("Wall"));
    t.cast(A, "Serra Angel", &[]);
    assert!(!t.options().contains(&Choice::Mode(0)) && t.options().contains(&Choice::Mode(1)));
    t.submit(Choice::Mode(1));
    t.resolve_all();
    assert_eq!(t.life(B), 17);
    t.cast(A, "Hill Giant", &[]);
    assert!(matches!(t.kind(), DecisionKind::ChooseMode), "its mana value is 4");
    t.submit(Choice::Mode(3));
    t.resolve_all();
    t.cast(A, "Grizzly Bears", &[]);
    assert!(!matches!(t.kind(), DecisionKind::ChooseMode));
    t.resolve_all();
    t.cast(A, "Craw Wurm", &[]);
    assert!(t.options().contains(&Choice::Mode(2)), "its toughness is 4");
    assert!(!t.options().contains(&Choice::Mode(3)));
}

/// The two X are not the same: what was paid, and 2 without freerunning.
#[test]
fn monastery_raid() {
    let s = setup_and((&[], &["Monastery Raid"]), (&[], &[]), &["Shock", "Raging Goblin"]);
    let mut t = s.on_top(A, &["Shock", "Raging Goblin", "Forest"]).start();
    t.cast_and_resolve(A, "Monastery Raid", &[]);
    t.resolve_all();
    assert!(t.in_exile("Shock") && t.in_exile("Raging Goblin") && !t.in_exile("Forest"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Raging Goblin"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.castable("Raging Goblin"));
}

#[test]
fn agonizing_remorse() {
    let mut s = setup((&[], &["Agonizing Remorse"]), (&[], &["Forest", "Hill Giant"]));
    s.seat(B).graveyard = vec!["Forest".into()];
    let mut t = s.start();
    t.cast(A, "Agonizing Remorse", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(t.options().len(), 2, "not the land in the hand");
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(t.in_exile("Hill Giant"));
    assert_eq!(t.life(A), 19);
}

#[test]
fn faces_of_the_past() {
    let mut t = duel(
        (&["Faces of the Past", "Raging Goblin"], &["Shock"]),
        (&["Goblin Piker", "Hill Giant"], &[]),
    );
    let it = t.target("Raging Goblin");
    t.cast(A, "Shock", &[it]);
    t.resolve();
    t.resolve();
    t.submit(Choice::Word("tap".into()));
    assert!(t.object("Goblin Piker").tapped && !t.object("Hill Giant").tapped);
}

#[test]
fn slimefoots_survey() {
    let mut s = setup_and(
        (&["Mountain"], &["Slimefoot's Survey"]),
        (&[], &[]),
        &["Hill Giant", "Sol Ring"],
    );
    let library = [
        "Hill Giant",
        "Plains",
        "Island",
        "Hill Giant",
        "Hill Giant",
        "Hill Giant",
        "Hill Giant",
    ];
    s.seat(A).library = library.map(Into::into).to_vec();
    let mut t = s.start();
    let lands = t.game.battlefield().len();
    t.cast(A, "Slimefoot's Survey", &[]);
    t.resolve();
    for name in ["Plains", "Island"] {
        choose(&mut t, name);
    }
    while !t.has_priority() {
        let c = t.options()[0].clone();
        t.submit(c);
    }
    assert_eq!(t.game.battlefield().len(), lands + 2);
    assert_eq!(t.game.player(A).library.len(), 5);
}

#[test]
fn the_neutrinos() {
    let mut t = duel((&["The Neutrinos", "Elvish Visionary"], &[]), (&[], &[]));
    t.go_to_attackers();
    let elf = t.target("Elvish Visionary");
    t.attack(&["The Neutrinos"]);
    if matches!(t.kind(), DecisionKind::ChooseTarget { .. }) {
        t.submit(Choice::Target(elf));
    }
    let cards = t.hand_size(A);
    t.resolve_all();
    assert_eq!(t.pt("The Neutrinos"), (3, 4));
    assert_eq!(t.hand_size(A), cards + 1);
    assert!(t.object("Elvish Visionary").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20 - 3 - 1);
}

#[test]
fn whispering_snitch() {
    let mut t = duel((&["Whispering Snitch"], &["Consider", "Consider"]), (&[], &[]));
    for _ in 0..2 {
        t.cast(A, "Consider", &[]);
        finish(&mut t, false);
        assert_eq!((t.life(A), t.life(B)), (21, 19));
    }
}

#[test]
fn hellish_sideswipe() {
    for (paid, cards) in [("Sky Skiff", 1), ("Sol Ring", 0)] {
        let mut t = duel((&[paid], &["Hellish Sideswipe"]), (&["Smuggler's Copter"], &[]));
        let copter = t.target("Smuggler's Copter");
        t.cast(A, "Hellish Sideswipe", &[copter]);
        finish(&mut t, true);
        assert!(!t.lives("Smuggler's Copter") && !t.lives(paid));
        assert_eq!(t.hand_size(A), cards, "{paid}");
    }
}

#[test]
fn tetsuo() {
    for mode in [0, 1] {
        let names = ["Tetsuo, Imperial Champion", "Bonesplitter", "Leonin Scimitar"];
        let mut t = duel((&names, &["Shock", "Divination"]), (&[], &[]));
        t.go_to_attackers();
        t.attack(&["Tetsuo, Imperial Champion"]);
        assert!(t.has_priority(), "without Equipment nothing triggers");
        t.go_to_turn(3, Step::PrecombatMain);
        let who = t.target("Tetsuo, Imperial Champion");
        t.activate(A, "Bonesplitter", &[who]);
        t.resolve_all();
        t.attack(&["Tetsuo, Imperial Champion"]);
        t.submit(Choice::Mode(mode));
        let life = t.life(B);
        if mode == 0 {
            t.submit(at(B));
            t.resolve();
            assert_eq!(t.life(B), life - 1);
        } else {
            t.resolve();
            assert!(t.castable("Shock") && !t.castable("Divination"));
            t.submit(Choice::No);
        }
    }
}

#[test]
fn phylactery_lich() {
    let mut t = duel(
        (&["Sol Ring"], &["Phylactery Lich", "Phylactery Lich", "Shatter"]),
        (&[], &[]),
    );
    for _ in 0..2 {
        t.cast(A, "Phylactery Lich", &[]);
        finish(&mut t, true);
    }
    assert_eq!(counters(&t, "Sol Ring", "phylactery"), 2);
    assert_eq!(mine(&t, A, "Phylactery Lich"), 2);
    let ring = t.target("Sol Ring");
    t.cast_and_resolve(A, "Shatter", &[ring]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Phylactery Lich"), 0);
}

#[test]
fn muse_vortex() {
    let s = setup_and(
        (&[], &["Muse Vortex"]),
        (&[], &[]),
        &["Divination", "Craw Wurm", "Wrath of God"],
    );
    let mut t = s.on_top(A, &["Divination", "Craw Wurm", "Wrath of God"]).start();
    t.cast(A, "Muse Vortex", &[]);
    while !t.has_priority() {
        let c = [Choice::Number(3), Choice::AutoPay];
        let c = c.into_iter().find(|c| t.options().contains(c));
        t.submit(c.unwrap_or(Choice::Done));
    }
    t.resolve();
    assert!(t.castable("Divination") && !t.castable("Craw Wurm") && !t.castable("Wrath of God"));
    cast_from_anywhere(&mut t, "Divination");
    finish(&mut t, true);
    assert!(t.holds(A, "Wrath of God") && !t.holds(A, "Craw Wurm") && !t.in_exile("Craw Wurm"));
    assert_eq!(t.hand_size(A), 3);
}

/// Two of them: each has absorb twice.
#[test]
fn lymph_sliver() {
    let mut t = duel(
        (
            &["Lymph Sliver", "Metallic Sliver", "Hill Giant"],
            &["Shock", "Shock", "Lightning Bolt"],
        ),
        (&[], &[]),
    );
    let sliver = t.target("Metallic Sliver");
    t.cast_and_resolve(A, "Lightning Bolt", &[sliver]);
    assert!(!t.lives("Metallic Sliver"));
    let lymph = t.target("Lymph Sliver");
    for _ in 0..2 {
        t.cast_and_resolve(A, "Shock", &[lymph]);
    }
    assert_eq!(t.object("Lymph Sliver").damage, 2);
}

#[test]
fn aphetto_dredging() {
    let mut s = setup_and(
        (&[], &["Aphetto Dredging"]),
        (&[], &[]),
        &["Goblin Piker", "Raging Goblin", "Hill Giant"],
    );
    s.seat(A).graveyard = ["Goblin Piker", "Raging Goblin", "Hill Giant"].map(Into::into).to_vec();
    let mut t = s.start();
    let (a, b, giant) = (
        dead(&t, A, "Goblin Piker"),
        dead(&t, A, "Raging Goblin"),
        dead(&t, A, "Hill Giant"),
    );
    let spell = t.in_hand(A, "Aphetto Dredging");
    t.submit(Choice::Cast(spell));
    t.submit(Choice::Target(a));
    assert!(t.options().contains(&Choice::Target(b)) && !t.options().contains(&Choice::Target(giant)));
    t.submit(Choice::Target(b));
    finish(&mut t, false);
    assert!(t.holds(A, "Goblin Piker") && t.holds(A, "Raging Goblin"));
}

#[test]
fn thought_sponge() {
    let mut t = duel((&[], &["Thought Sponge", "Murder"]), (&[], &["Divination"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Divination", &[]);
    t.give_priority(A);
    t.cast_and_resolve(A, "Thought Sponge", &[]);
    assert_eq!(t.pt("Thought Sponge"), (4, 4));
    let (sponge, cards) = (t.target("Thought Sponge"), t.hand_size(A));
    t.give_priority(A);
    t.cast_and_resolve(A, "Murder", &[sponge]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), cards - 1 + 4);
}

#[test]
fn skullcage_and_skull_rend() {
    for (cards, hurt) in [(2, 2), (3, 0), (4, 0), (5, 2)] {
        let hand = vec!["Forest"; cards];
        let mut t = duel((&["Skullcage"], &["Skull Rend"]), (&[], &hand));
        t.go_to_turn(2, Step::Draw);
        assert_eq!(t.life(B), 20 - hurt, "{cards}");
        t.go_to_turn(3, Step::PrecombatMain);
        let (life, before) = (t.life(B), t.hand_size(B));
        t.cast_and_resolve(A, "Skull Rend", &[]);
        assert_eq!((t.life(B), t.hand_size(B)), (life - 2, before - 2));
    }
}

#[test]
fn hedonists_trove() {
    let mut s = setup_and((&[], &["Hedonist's Trove"]), (&[], &[]), &["Shock", "Sol Ring"]);
    s.seat(B).graveyard = ["Shock", "Shock", "Forest"].map(Into::into).to_vec();
    let mut t = s.start();
    t.cast_and_resolve(A, "Hedonist's Trove", &[]);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Shock") && t.in_exile("Forest"));
    let land = t.options().iter().filter(|c| matches!(c, Choice::PlayLand(_))).count();
    assert!(land > 0);
    cast_from_anywhere(&mut t, "Shock");
    while !t.has_priority() {
        let c = [at(B), Choice::AutoPay].into_iter().find(|c| t.options().contains(c));
        t.submit(c.unwrap());
    }
    t.resolve_all();
    assert_eq!(t.life(B), 18);
    assert!(!t.castable("Shock"));
}

/// The mana comes in the next main phase, which is the one after combat.
#[test]
fn conduit_of_storms() {
    let mut t = duel((&["Conduit of Storms"], &[]), (&[], &[]));
    t.attack(&["Conduit of Storms"]);
    t.to(Step::PostcombatMain);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.to_string(), "{R}");
}

#[test]
fn medomais_prophecy() {
    for early in [false, true] {
        let mut t = duel((&[], &["Medomai's Prophecy", "Shock", "Shock", "Shock"]), (&[], &[]));
        t.cast(A, "Medomai's Prophecy", &[]);
        finish(&mut t, true);
        t.until(|t| t.game.turn() == 3 && !t.game.stack().is_empty() && t.has_priority());
        t.resolve();
        t.submit(Choice::Word("Shock".into()));
        t.until(|t| t.game.turn() == 5 && !t.game.stack().is_empty() && t.has_priority());
        if early {
            t.give_priority(A);
            t.cast(A, "Shock", &[Target::Player(B)]);
        }
        t.resolve_all();
        let cards = t.hand_size(A);
        for _ in 0..1 {
            t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
            t.resolve_all();
        }
        assert_eq!(t.hand_size(A), cards - 1 + if early { 0 } else { 2 });
    }
}

#[test]
fn deem_inferior() {
    for bottom in [false, true] {
        let mut t = duel((&[], &["Deem Inferior", "Divination"]), (&["Hill Giant"], &[]));
        t.cast_and_resolve(A, "Divination", &[]);
        let (giant, before) = (t.target("Hill Giant"), tapped_lands(&t, A));
        t.cast(A, "Deem Inferior", &[giant]);
        assert_eq!(tapped_lands(&t, A) - before, 2);
        t.resolve();
        assert_eq!(t.player_to_act(), B);
        let word = if bottom { "bottom" } else { "second from the top" };
        t.submit(Choice::Word(word.into()));
        let library = &t.game.player(B).library;
        let place = if bottom { 0 } else { library.len() - 2 };
        assert_eq!(t.game.name(library[place]), "Hill Giant");
    }
}

#[test]
fn rhuk() {
    let names = ["Rhuk, Hexgold Nabber", "Hill Giant", "Bonesplitter", "Leonin Scimitar"];
    let mut t = duel((&names, &["Lightning Bolt"]), (&[], &[]));
    let giant = t.target("Hill Giant");
    for gear in ["Bonesplitter", "Leonin Scimitar"] {
        t.activate(A, gear, &[giant]);
        t.resolve_all();
    }
    assert_eq!(t.pt("Hill Giant"), (6, 4));
    t.cast(A, "Lightning Bolt", &[giant]);
    t.resolve_all();
    assert!(t.lives("Hill Giant"));
    t.attack(&["Hill Giant"]);
    finish(&mut t, true);
    assert_eq!(t.pt("Rhuk, Hexgold Nabber"), (5, 3));
}

#[test]
fn briarbridge_patrol() {
    let mut t = duel(
        (&["Briarbridge Patrol"], &["Craw Wurm"]),
        (&["Hill Giant", "Grizzly Bears"], &[]),
    );
    t.attack(&["Briarbridge Patrol"]);
    t.block(&[
        ("Hill Giant", "Briarbridge Patrol"),
        ("Grizzly Bears", "Briarbridge Patrol"),
    ]);
    t.until(|t| t.game.step() == Step::PostcombatMain && t.has_priority());
    assert_eq!(mine(&t, A, "Clue"), 1, "once for all of the creatures");
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.lives("Craw Wurm"));
}

#[test]
fn adipose_offspring() {
    for emerged in [false, true] {
        let mut t = duel((&["Craw Wurm"], &["Adipose Offspring"]), (&[], &[]));
        t.cast_by(A, "Adipose Offspring", if emerged { "emerge" } else { "" });
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Alien"), if emerged { 4 } else { 1 });
    }
}

#[test]
fn moonveil_regent() {
    let mut t = duel(
        (&["Moonveil Regent"], &["Lightning Helix", "Forest", "Forest", "Forest"]),
        (&[], &[]),
    );
    t.cast(A, "Lightning Helix", &[Target::Player(B)]);
    t.resolve();
    t.submit(Choice::Yes);
    assert_eq!((t.hand_size(A), graveyard(&t, A)), (2, 3));
}

#[test]
fn xathrid_gorgon() {
    let mut t = duel((&["Xathrid Gorgon"], &[]), (&["Prodigal Pyromancer"], &[]));
    let it = t.target("Prodigal Pyromancer");
    t.activate(A, "Xathrid Gorgon", &[it]);
    t.resolve_all();
    let now = t.now("Prodigal Pyromancer");
    assert!(now.is(CardType::Artifact) && now.is(CardType::Creature) && now.colors.is_empty());
    assert!(now.has(&Keyword::Defender));
    t.give_priority(B);
    assert!(t.activations("Prodigal Pyromancer").is_empty());
}

#[test]
fn ultra_magnus() {
    let mut t = duel((&["Ultra Magnus, Tactician"], &["Juggernaut"]), (&[], &[]));
    t.attack(&["Ultra Magnus, Tactician"]);
    t.resolve();
    pick_these(&mut t, &["Juggernaut"]);
    t.until(|t| t.game.step() == Step::PostcombatMain && t.has_priority());
    assert_eq!(t.life(B), 20 - 7 - 5);
    assert!(t.lives("Ultra Magnus, Armored Carrier"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Juggernaut"]);
    t.resolve_all();
    assert!(t.lives("Ultra Magnus, Armored Carrier"));
    t.go_to_turn(5, Step::PrecombatMain);
    t.attack(&["Ultra Magnus, Armored Carrier", "Juggernaut"]);
    t.resolve_all();
    assert!(t.lives("Ultra Magnus, Tactician"), "4 and 5 are enough");
}

#[test]
fn sauron_dino_devotee() {
    let mut t = duel((&["Hill Giant"], &["Sauron, Dino Devotee"]), (&[], &[]));
    let giant = t.target("Hill Giant");
    t.cast(A, "Sauron, Dino Devotee", &[]);
    t.resolve();
    t.submit(Choice::Mode(1));
    t.submit(Choice::Target(giant));
    t.resolve_all();
    let now = t.now("Hill Giant");
    assert!(now.is_a("Dinosaur") && !now.is_a("Giant") && now.colors == [Color::G].into());
    assert_eq!(t.pt("Hill Giant"), (5, 5));
}

/// What the player that was hit owns, and then something of the other one.
#[test]
fn neyam() {
    let others = ["Hill Giant", "Shock", "Craw Wurm"];
    let mut s = setup_and((&["Neyam Shai Murad"], &[]), (&[], &[]), &others);
    s.seat(A).graveyard = others.map(Into::into).to_vec();
    s.seat(B).graveyard = vec!["Hill Giant".into(), "Shock".into()];
    let mut t = s.start();
    t.attack(&["Neyam Shai Murad"]);
    t.until(|t| t.life(B) < 20 && !t.game.stack().is_empty());
    t.resolve();
    t.submit(Choice::Yes);
    assert!(t.holds(B, "Hill Giant"));
    assert_eq!((t.player_to_act(), t.options().len()), (B, 2));
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

#[test]
fn farragut() {
    let mut t = duel(
        (&["U.S.S. Farragut, Bold Explorer"], &["Forest", "Craw Wurm"]),
        (&[], &[]),
    );
    let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
    t.submit(land.unwrap());
    t.resolve();
    pick_these(&mut t, &["Craw Wurm"]);
    t.attack(&["Craw Wurm"]);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!((t.life(B), t.lives("Craw Wurm"), t.hand_size(A)), (14, false, 1));
    assert_eq!(t.game.name(t.game.player(A).library[0]), "Craw Wurm");
}

/// Only who shuffled draws, and the spell ends in exile.
#[test]
fn turtles_in_time() {
    let mut t = duel((&["Hill Giant"], &["Turtles in Time"]), (&["Craw Wurm"], &["Shock"]));
    t.cast(A, "Turtles in Time", &[]);
    t.resolve();
    t.submit(Choice::Yes);
    t.submit(Choice::No);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (7, 2));
    assert!(t.in_exile("Turtles in Time") && t.holds(B, "Craw Wurm"));
}

#[test]
fn swat_away() {
    let mut t = duel((&["Hill Giant"], &["Shock"]), (&[], &["Swat Away"]));
    t.attack(&["Hill Giant"]);
    t.cast(A, "Shock", &[Target::Player(B)]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.give_priority(B);
    let before = tapped_lands(&t, B);
    t.cast(B, "Swat Away", &[spell]);
    assert_eq!(tapped_lands(&t, B) - before, 2);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Yes);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    assert_eq!(t.game.name(*t.game.player(A).library.last().unwrap()), "Shock");
}

#[test]
fn incriminate() {
    let mut t = duel(
        (&[], &["Incriminate"]),
        (&["Hill Giant", "Craw Wurm", "Darksteel Myr"], &[]),
    );
    let (myr, wurm) = (t.target("Darksteel Myr"), t.target("Craw Wurm"));
    t.cast(A, "Incriminate", &[myr, wurm]);
    t.resolve();
    assert_eq!((t.player_to_act(), t.options().len()), (B, 2));
    choose(&mut t, "Darksteel Myr");
    assert!(t.lives("Craw Wurm") && t.in_graveyard(B, "Darksteel Myr"));
}

/// The same with the other one going back to the hand.
#[test]
fn barrins_spite() {
    let mut t = duel((&[], &["Barrin's Spite"]), (&["Hill Giant", "Craw Wurm"], &[]));
    let (giant, wurm) = (t.target("Hill Giant"), t.target("Craw Wurm"));
    t.cast(A, "Barrin's Spite", &[giant, wurm]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    assert!(t.in_graveyard(B, "Hill Giant") && t.holds(B, "Craw Wurm"));
}

#[test]
fn cybernetica_datasmith() {
    let mut t = duel((&["Cybernetica Datasmith"], &[]), (&[], &[]));
    t.activate(A, "Cybernetica Datasmith", &[Target::Player(A), Target::Player(B)]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), mine(&t, B, "Robot")), (1, 1));
}

#[test]
fn triumph_of_gerrard() {
    let mut t = duel((&["Hill Giant", "Craw Wurm"], &["Triumph of Gerrard"]), (&[], &[]));
    t.cast(A, "Triumph of Gerrard", &[]);
    t.resolve();
    if let DecisionKind::ChooseTarget { .. } = t.kind() {
        assert_eq!(t.options().len(), 1);
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert_eq!((t.pt("Craw Wurm"), t.pt("Hill Giant")), ((7, 5), (3, 3)));
}

#[test]
fn autarch_mammoth() {
    let mut t = duel((&["Autarch Mammoth", "Craw Wurm"], &[]), (&[], &[]));
    let saddle = t.activations("Autarch Mammoth")[0].clone();
    t.submit(saddle);
    finish(&mut t, true);
    t.attack(&["Autarch Mammoth"]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Elephant"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Autarch Mammoth"]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Elephant"), 1, "nobody saddled it");
}

#[test]
fn day_of_the_dragons() {
    let s = setup(
        (&["Hill Giant", "Craw Wurm"], &["Day of the Dragons", "Disenchant"]),
        (&["Serra Angel"], &[]),
    );
    let mut t = s.start();
    t.cast_and_resolve(A, "Day of the Dragons", &[]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Dragon"), t.in_exile("Hill Giant")), (2, true));
    let day = t.target("Day of the Dragons");
    t.cast_and_resolve(A, "Disenchant", &[day]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Dragon"), 0);
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, A, "Craw Wurm")), (1, 1));
}

#[test]
fn all_suns_dawn() {
    let mut s = setup_and(
        (&[], &["All Suns' Dawn"]),
        (&[], &[]),
        &["Lightning Helix", "Savannah Lions", "Shock", "Craw Wurm"],
    );
    let names = ["Lightning Helix", "Savannah Lions", "Shock", "Craw Wurm"];
    s.seat(A).graveyard = names.map(Into::into).to_vec();
    let mut t = s.start();
    let spell = t.in_hand(A, "All Suns' Dawn");
    t.submit(Choice::Cast(spell));
    // As the white one. Then it can't be the red one as well.
    let helix = dead(&t, A, "Lightning Helix");
    t.submit(Choice::Target(helix));
    assert!(!t.options().contains(&Choice::Target(helix)));
    for name in ["Shock", "Craw Wurm"] {
        let it = dead(&t, A, name);
        while !t.options().contains(&Choice::Target(it)) {
            t.submit(Choice::Done);
        }
        t.submit(Choice::Target(it));
    }
    finish(&mut t, false);
    assert!(names.iter().all(|n| t.holds(A, n) == (*n != "Savannah Lions")));
}

#[test]
fn rohirrim_chargers() {
    let s = setup_and((&["Rohirrim Chargers"], &[]), (&[], &[]), &["Bonesplitter", "Shock"]);
    let mut t = s.on_top(A, &["Shock", "Bonesplitter"]).start();
    t.go_to_attackers();
    t.attack(&["Rohirrim Chargers"]);
    while !t.has_priority() {
        let c = if t.options().contains(&Choice::Yes) {
            Choice::Yes
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    let host = t.object("Bonesplitter").attached_to;
    assert_eq!(host, Some(t.on_field("Rohirrim Chargers")));
}

/// What others choose is sacrificed by them, and not by who cast the spell.
#[test]
fn they_sacrifice_what_they_chose() {
    let (robot, land) = ("Darksteel Myr", "Hill Giant");
    let mut t = duel(
        (&[], &["Perilous Predicament", "Tariff"]),
        (&[robot, land, "Craw Wurm"], &[]),
    );
    t.cast(A, "Perilous Predicament", &[]);
    t.resolve();
    while !t.has_priority() {
        assert_eq!(t.player_to_act(), B);
        let c = named(&t, if t.options().len() == 1 { robot } else { land });
        t.submit(c);
    }
    assert!(!t.lives(robot) && !t.lives(land) && t.lives("Craw Wurm"));
    t.cast(A, "Tariff", &[]);
    t.resolve();
    while !t.has_priority() {
        let c = if t.options().contains(&Choice::No) {
            Choice::No
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    assert!(t.in_graveyard(B, "Craw Wurm"));

    let mut t = duel(
        (&["Sol Ring"], &["Catch // Release"]),
        (&["Sol Ring", "Hill Giant"], &[]),
    );
    t.cast_by(A, "Release", "");
    t.resolve();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert!(!t.lives("Sol Ring") && !t.lives("Hill Giant"));
}
