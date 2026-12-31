//! Real cards that let somebody decide for another player (rule 724), companions, epic and
//! paradigm, with cards that search, die, cost X or come back.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Resolves everything, with the first answer to each question.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        t.whatever();
    }
}
fn names(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Object(id) => Some(t.game.name(*id)),
        _ => None,
    };
    let mut all: Vec<String> = t.options().iter().filter_map(name).collect();
    all.sort();
    all
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", names(t))));
}
/// Cards in libraries.
const OTHERS: [&str; 4] = ["Hill Giant", "Glorious Anthem", "Shock", "Grizzly Bears"];

/// Whose decision it is, and who makes it.
fn both_of(t: &Table) -> (PlayerId, PlayerId) {
    (t.player_to_act(), t.asked_player())
}
fn may_play(t: &Table, p: PlayerId, name: &str) -> bool {
    let view = t.game.view(p);
    view.may_play.iter().any(|(id, _)| t.game.name(*id) == name)
}

/// Whatever would have happened to the cards that are found: they are exiled, and the rest of
/// the spell happens (rulings on Opposition Agent).
#[test]
fn opposition_agent_and_a_tutor() {
    let mut t = setup_and(
        (&["Opposition Agent"], &[]),
        (&[], &["Vampiric Tutor", "Cultivate"]),
        &OTHERS,
    )
    .on_top(B, &["Hill Giant", "Forest", "Plains"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Vampiric Tutor", &[]);
    t.resolve();
    assert_eq!(both_of(&t), (B, A));
    assert!(!t.options().contains(&Choice::Done), "any card has to be found");
    let first = t.options()[0].clone();
    t.submit(first);
    assert_eq!((t.life(B), t.game.view(A).exile.len()), (18, 1));
    t.cast(B, "Cultivate", &[]);
    t.resolve();
    let mut found = 0;
    while !t.has_priority() {
        assert_eq!(both_of(&t), (B, A), "{}", t.asked());
        let land = t.options()[0].clone();
        found += matches!(land, Choice::Object(_)) as usize;
        t.submit(land);
    }
    assert!(found > 0);
    assert_eq!(t.game.view(A).exile.len(), 1 + found);
}

/// A land that was found is played with the land for the turn, and the card can't be
/// fetched twice.
#[test]
fn opposition_agent_and_a_land() {
    let mut t = setup_and(
        (&["Opposition Agent"], &["Island"]),
        (&["Evolving Wilds"], &[]),
        &OTHERS,
    )
    .on_top(B, &["Hill Giant", "Forest"])
    .start();
    t.activate(B, "Evolving Wilds", &[]);
    t.resolve();
    assert_eq!((both_of(&t), names(&t)), ((B, A), vec!["Forest".to_string()]));
    choose(&mut t, "Forest");
    assert!(t.in_exile("Forest") && may_play(&t, A, "Forest"));
    t.go_to_turn(1, Step::PrecombatMain);
    t.give_priority(A);
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(id) if t.game.object(*id).unwrap().zone == Zone::Exile);
    let land = t.options().iter().find(land).unwrap().clone();
    t.submit(land);
    assert!(!t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
    let forest = *t.game.battlefield().last().unwrap();
    let o = t.game.object(forest).unwrap();
    assert_eq!(
        (t.game.name(forest), o.owner, t.game.controller(forest)),
        ("Forest".into(), B, Some(A))
    );
}

/// "They'll exile all cards they find in any of the zones" (ruling).
#[test]
fn opposition_agent_and_two_zones() {
    let mut t =
        setup_and((&["Opposition Agent"], &[]), (&[], &["Finale of Devastation"]), &OTHERS).on_top(B, &["Hill Giant"]);
    t.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = t.start();
    t.go_to_turn(2, Step::PrecombatMain);
    let hand = t.in_hand(B, "Finale of Devastation");
    t.submit(Choice::Cast(hand));
    t.submit(Choice::Number(4));
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve();
    if t.asked() == "search_too" {
        t.yes();
    }
    assert_eq!(both_of(&t), (B, A));
    let dead = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.object(*id).unwrap().zone == Zone::Graveyard);
    let dead = t.options().iter().find(dead).unwrap().clone();
    t.submit(dead);
    finish(&mut t);
    assert!(t.in_exile("Hill Giant") && !t.lives("Hill Giant"));
    assert!(may_play(&t, A, "Hill Giant"));
}

/// Eternal Dominion searches the library of somebody else, so the Agent has no say; and with
/// Enduring Ideal it takes what every copy finds.
#[test]
fn opposition_agent_and_epic() {
    let mut t = setup_and((&["Opposition Agent"], &[]), (&[], &["Eternal Dominion"]), &OTHERS)
        .on_top(A, &["Hill Giant"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Eternal Dominion", &[Target::Player(A)]);
    t.resolve();
    assert_eq!(both_of(&t), (B, B));
    choose(&mut t, "Hill Giant");
    assert_eq!(t.now("Hill Giant").controller, B);

    let mut t = setup_and((&["Opposition Agent"], &[]), (&[], &["Enduring Ideal"]), &OTHERS)
        .on_top(B, &["Glorious Anthem"; 6])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Enduring Ideal", &[]);
    for n in 1..=2 {
        if n == 2 {
            t.go_to_turn(4, Step::Upkeep);
            t.resolve();
        }
        t.resolve();
        assert_eq!((both_of(&t), t.asked().as_str()), ((B, A), "search"));
        choose(&mut t, "Glorious Anthem");
        let exile = &t.game.view(A).exile;
        assert_eq!(exile.iter().filter(|c| c.now.name == "Glorious Anthem").count(), n);
    }
}

/// The trigger is about casting it, so it works for a countered one too. After the turn that
/// A controls there is one of B alone.
#[test]
fn emrakul() {
    let mut t = duel(
        (&["Sol Ring"], &["Emrakul, the Promised End"]),
        (&[], &["Counterspell", "Shock"]),
    );
    t.cast(A, "Emrakul, the Promised End", &[Target::Player(B)]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Counterspell", &[spell]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Emrakul, the Promised End"));
    for (turn, active, by) in [(2, B, A), (3, B, B), (4, A, B)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!(
            (t.game.active_player(), t.game.master_of(B)),
            (active, by),
            "turn {turn}"
        );
    }
}

/// B attacks as A wants, and their Shivan Dragon grows with their mana.
#[test]
fn mindslaver() {
    let mut t = setup((&["Mindslaver"], &[]), (&["Hill Giant"], &["Shock", "Divination"]))
        .players(3)
        .field(C, &["Forest"])
        .start();
    t.activate(A, "Mindslaver", &[Target::Player(B)]);
    t.resolve_all();
    assert!(!t.lives("Mindslaver"));
    t.go_to_turn(2, Step::PrecombatMain);
    let shock = t.in_hand(B, "Shock");
    t.submit(Choice::Cast(shock));
    assert_eq!(both_of(&t), (B, A));
    t.submit(Choice::Target(Target::Player(B)));
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve_all();
    assert_eq!(t.life(B), 18);
    t.attack_what(Target::Player(C), &["Hill Giant"]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.life(A), t.life(C)), (20, 17));
    assert_eq!(both_of(&t), (C, C));
}

/// "For spells with {X}, use the value chosen for X" (ruling on Lurrus): {X}{X} with X 1 is
/// a spell with mana value 2. Once each turn.
#[test]
fn lurrus_and_a_walker() {
    let dead = ["Hangarback Walker", "Grizzly Bears", "Hill Giant"];
    let mut t = setup_and((&["Lurrus of the Dream-Den"], &[]), (&[], &[]), &dead);
    t.seat(A).graveyard = dead.iter().map(|n| n.to_string()).collect();
    let mut t = t.start();
    assert!(!t.castable("Hill Giant") && t.castable("Grizzly Bears"));
    let view = t.game.view(A);
    let mut all = view.casting.iter();
    let w = all.find(|w| t.game.name(w.object) == "Hangarback Walker").unwrap();
    let is = |c: &&Choice| match c {
        Choice::Cast(id) => *id == w.object,
        Choice::CastAs { object, .. } => *object == w.object,
        _ => false,
    };
    let c = t.options().iter().find(is).unwrap().clone();
    t.submit(c);
    assert_eq!(t.asked(), "choose_x");
    assert_eq!(t.options(), [Choice::Number(0), Choice::Number(1)]);
    t.submit(Choice::Number(1));
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve_all();
    assert_eq!(counters(&t, "Hangarback Walker", "+1/+1"), 1);
    assert!(!t.castable("Grizzly Bears"));
}

/// Among the milled cards there may be no creature with an even mana value.
#[test]
fn gyruda() {
    for (card, comes) in [("Grizzly Bears", true), ("Llanowar Elves", false)] {
        let mut t = setup_and((&[], &["Gyruda, Doom of Depths"]), (&[], &[]), &[card]);
        t.seat(B).library = vec![card.to_string(); 6];
        let mut t = t.start();
        t.cast_and_resolve(A, "Gyruda, Doom of Depths", &[]);
        finish(&mut t);
        assert_eq!(t.lives(card), comes, "{card}");
        assert!(t.in_graveyard(B, card));
        let fields = t.game.battlefield().len();
        assert_eq!(fields, 80 + 1 + comes as usize);
    }
}

/// What it exiles comes back at the next end step: not the token, and the Aura is gone.
#[test]
fn yorion() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Gravedigger"],
            &["Yorion, Sky Nomad", "Dragon Fodder", "Hyena Umbra"],
        ),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Hyena Umbra", &[bears]);
    t.cast_and_resolve(A, "Dragon Fodder", &[]);
    t.cast(A, "Yorion, Sky Nomad", &[]);
    t.resolve();
    t.resolve();
    while !t.has_priority() {
        let one = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) != "Hyena Umbra");
        let c = t.options().iter().find(one).cloned().unwrap_or(Choice::Done);
        t.submit(c);
    }
    assert!(!t.lives("Grizzly Bears") && !t.lives("Goblin") && t.lives("Yorion, Sky Nomad"));
    assert!(t.in_graveyard(A, "Hyena Umbra"));
    t.to(Step::End);
    finish(&mut t);
    assert!(t.lives("Grizzly Bears") && t.lives("Gravedigger") && !t.lives("Goblin"));
}

/// "Can't reduce the mana in that cost to less than one mana", and colored mana stays.
#[test]
fn zirda() {
    let cost = |with: bool, name: &str| {
        let field: &[&str] = if with { &["Zirda, the Dawnwaker", name] } else { &[name] };
        let mut t = duel((field, &[]), (&[], &[]));
        let all = t.activations(name);
        t.submit(all[all.len() - 1].clone());
        while !t.has_priority() {
            let c = if t.options().contains(&Choice::AutoPay) {
                Choice::AutoPay
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        let tapped = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
        t.game.battlefield().iter().filter(tapped).count()
    };
    for (name, before, after) in [("Shivan Dragon", 1, 1), ("Mindslaver", 4, 2)] {
        assert_eq!((cost(false, name), cost(true, name)), (before, after), "{name}");
    }
}

/// A source with an odd mana value, and for spells X counts (rulings).
#[test]
fn obosh() {
    let hand = ["Shock", "Blaze", "Blaze"];
    let mut t = duel((&["Obosh, the Preypiercer", "Hill Giant"], &hand), (&[], &[]));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert_eq!(t.life(B), 16);
    for (x, damage) in [(1, 1), (2, 4)] {
        let before = t.life(B);
        let card = t.in_hand(A, "Blaze");
        t.submit(Choice::Cast(card));
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_x" => Choice::Number(x),
                "choose_target" => Choice::Target(Target::Player(B)),
                _ => Choice::AutoPay,
            };
            t.submit(c);
        }
        t.resolve_all();
        assert_eq!(before - t.life(B), damage, "X is {x}");
    }
    let before = t.life(B);
    t.attack(&["Hill Giant", "Obosh, the Preypiercer"]);
    t.to(Step::PostcombatMain);
    assert_eq!(before - t.life(B), 3 + 6);
}

/// A Wrath that also destroys the Aura.
#[test]
fn hyena_umbra() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Hyena Umbra", "Akroma's Vengeance"]),
        (&["Hill Giant"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Hyena Umbra", &[bears]);
    t.cast_and_resolve(A, "Akroma's Vengeance", &[]);
    assert!(t.lives("Grizzly Bears") && !t.lives("Hill Giant") && !t.lives("Hyena Umbra"));
}

/// Cards until their mana values are 4 together, and those can be cast. The copy of the
/// next turns does the same.
#[test]
fn improvisation_capstone() {
    let others = [&OTHERS[..], &["Divination"]].concat();
    let mut t = setup_and((&[], &["Improvisation Capstone"]), (&[], &[]), &others)
        .on_top(
            A,
            &[
                "Shock",
                "Grizzly Bears",
                "Divination",
                "Hill Giant",
                "Shock",
                "Hill Giant",
            ],
        )
        .start();
    t.cast(A, "Improvisation Capstone", &[]);
    t.resolve();
    // Shock (1), Bears (2), Divination (3).
    assert_eq!(t.game.view(A).exile.len(), 3);
    let castable: Vec<String> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Cast(id) => Some(t.game.name(*id)),
            Choice::CastAs { object, .. } => Some(t.game.name(*object)),
            _ => None,
        })
        .collect();
    assert_eq!(castable.len(), 3, "{castable:?}");
    while !t.has_priority() {
        let first = t.options()[0].clone();
        t.submit(first);
    }
    assert!(t.in_exile("Improvisation Capstone"));
    assert_eq!(t.game.stack().len(), 3);
    finish(&mut t);
    assert!(t.lives("Grizzly Bears") && t.in_graveyard(A, "Shock"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.game.stack().len(), 1);
}

/// Without cards enough the whole library is exiled.
#[test]
fn tashas_hideous_laughter() {
    let mut t = setup((&[], &["Tasha's Hideous Laughter"]), (&[], &[])).players(3);
    t.seat(B).library = vec!["Emrakul, the Promised End".into(); 4];
    t.seat(C).library = vec!["Shock".into(); 12];
    let mut s = setup_and(
        (&[], &["Tasha's Hideous Laughter"]),
        (&[], &[]),
        &["Emrakul, the Promised End", "Shock"],
    )
    .players(3);
    for p in [B, C] {
        s.seat(p).library = t.seat(p).library.clone();
    }
    let mut t = s.start();
    t.cast_and_resolve(A, "Tasha's Hideous Laughter", &[]);
    assert_eq!([B, C].map(|p| t.game.player(p).library.len()), [2, 0]);
    assert_eq!(t.life(C), 20);
}

/// Instead of the combat phase it is the whole turn, if the additional cost was paid.
#[test]
fn secret_of_bloodbending() {
    for paid in [false, true] {
        let mut t = duel((&[], &["Secret of Bloodbending"]), (&["Hill Giant"], &[]));
        let card = t.in_hand(A, "Secret of Bloodbending");
        t.submit(Choice::Cast(card));
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_target" => Choice::Target(Target::Player(B)),
                "pay_mana" => Choice::AutoPay,
                _ if t.options().contains(&Choice::Yes) => {
                    if paid {
                        Choice::Yes
                    } else {
                        Choice::No
                    }
                }
                other => panic!("{other}: {:?}", t.options()),
            };
            t.submit(c);
        }
        t.resolve_all();
        assert!(t.in_exile("Secret of Bloodbending"));
        t.go_to_turn(2, Step::PrecombatMain);
        assert_eq!(t.game.master_of(B), if paid { A } else { B });
        t.to(Step::BeginCombat);
        assert_eq!(t.game.master_of(B), A);
        t.to(Step::PostcombatMain);
        assert_eq!(t.game.master_of(B), if paid { A } else { B });
    }
}

/// {15} less the power of the creature, and it is exiled for it.
#[test]
fn the_dominion_bracelet() {
    let mut t = duel((&["The Dominion Bracelet", "Hill Giant"], &[]), (&[], &[]));
    let giant = t.target("Hill Giant");
    t.activate(A, "The Dominion Bracelet", &[giant]);
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    let lands = |t: &Table| {
        let tapped = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
        t.game.battlefield().iter().filter(tapped).count()
    };
    let before = lands(&t);
    t.activate(A, "Hill Giant", &[Target::Player(B)]);
    t.whatever();
    assert_eq!(lands(&t) - before, 11);
    assert!(t.in_exile("The Dominion Bracelet"));
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.master_of(B), A);
}

/// Its copies in later turns return other cards.
#[test]
fn restoration_seminar() {
    let dead = ["Grizzly Bears", "Hill Giant"];
    let mut t = setup_and((&[], &["Restoration Seminar"]), (&[], &[]), &dead);
    t.seat(A).graveyard = dead.iter().map(|n| n.to_string()).collect();
    let mut t = t.start();
    let bears = Target::Object(t.game.player(A).graveyard[0]);
    t.cast_and_resolve(A, "Restoration Seminar", &[bears]);
    assert!(t.lives("Grizzly Bears") && t.in_exile("Restoration Seminar"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve();
    let c = t.options()[0].clone();
    t.submit(c);
    let giant = Target::Object(t.game.player(A).graveyard[0]);
    t.submit(Choice::Target(giant));
    t.resolve_all();
    assert!(t.lives("Hill Giant"));
    // Nothing is left to return, so the copy can't be cast.
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve_all();
    assert!(t.has_priority());
}
