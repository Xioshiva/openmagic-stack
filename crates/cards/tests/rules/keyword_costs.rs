//! Keyword abilities about casting and paying (rule 702), each with a card
//! that has it.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const D: PlayerId = PlayerId(3);

/// Chooses the option whose description contains `text`.
fn pick(t: &mut Table, text: &str) {
    let of = |c: &&Choice| t.game.describe(c).contains(text);
    let found = t.options().iter().find(of).cloned();
    let c = found.unwrap_or_else(|| panic!("no {text} in {:?}: {:?}", t.kind(), t.options()));
    t.submit(c);
}

/// The same, if there is more than one thing to choose from.
fn pick_if_asked(t: &mut Table, text: &str) {
    if t.asked() != "priority" {
        pick(t, text);
    }
}

/// Starts the only ability of a card that is not on the battlefield.
fn use_card(t: &mut Table) {
    let outside = |id: &ObjectId| t.game.object(*id).unwrap().zone != Zone::Battlefield;
    let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if outside(object));
    let found: Vec<Choice> = t.options().iter().filter(of).cloned().collect();
    assert_eq!(found.len(), 1);
    t.submit(found[0].clone());
}

/// Pays what is asked for, and answers yes to extra costs.
fn pay_all(t: &mut Table) {
    loop {
        match t.kind() {
            DecisionKind::PayMana { .. } => t.submit(Choice::AutoPay),
            DecisionKind::PayExtra { .. } => t.yes(),
            _ => break,
        }
    }
}

fn hand(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).hand.len()
}

/// Rule 702.41a: only generic mana becomes less.
#[test]
fn affinity() {
    let mut t = real(&["Frogmite", "Ornithopter"])
        .field(A, &["Ornithopter"; 5])
        .hand(A, &["Frogmite"])
        .start();
    t.cast_and_resolve(A, "Frogmite", &[]);
    assert!(t.lives("Frogmite"));
}

/// Rule 702.125a: for each opponent who is still there.
#[test]
fn undaunted() {
    let mut t = real(&["Sublime Exhalation"])
        .players(4)
        .field(A, &["Plains"; 4])
        .hand(A, &["Sublime Exhalation"])
        .start();
    assert!(t.castable("Sublime Exhalation"));
    t.leave(D);
    assert!(!t.castable("Sublime Exhalation"), "it costs {{4}}{{W}}");
}

/// Rules 702.88a, 707.10: the spell is cast again in the next upkeep, once.
/// A copy was not cast from a hand.
#[test]
fn rebound() {
    let mut t = duel(
        (&[], &["Faithless Salvaging", "Memnite", "Memnite", "Memnite"]),
        (&[], &["Twincast", "Memnite"]),
    );
    t.cast(A, "Faithless Salvaging", &[]);
    t.cast(B, "Twincast", &[Target::Object(t.game.stack()[0].id)]);
    t.resolve();
    t.resolve();
    pick_if_asked(&mut t, "Memnite");
    assert_eq!(hand(&t, B), 1);
    t.resolve();
    pick_if_asked(&mut t, "Memnite");
    assert!(t.in_exile("Faithless Salvaging"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.until(|t| t.asked() == "may_cast");
    assert_eq!((t.game.turn(), t.player_to_act()), (3, A));
    t.submit(t.options()[0].clone());
    t.resolve_all();
    pick_if_asked(&mut t, "Memnite");
    assert!(t.in_graveyard(A, "Faithless Salvaging"));
}

/// Rules 118.8, 702.27a, 702.33: a spell that is countered does not come back.
#[test]
fn buyback() {
    for countered in [false, true] {
        let mut t = duel((&[], &["Mystic Speculation"]), (&[], &["Cancel"]));
        t.give_priority(A);
        pick(&mut t, "Mystic Speculation");
        pay_all(&mut t);
        if countered {
            t.cast(B, "Cancel", &[Target::Object(t.game.stack()[0].id)]);
            t.resolve();
            assert!(t.in_graveyard(A, "Mystic Speculation"));
        } else {
            t.resolve();
            t.submit(Choice::Done);
            t.whatever();
            assert!(t.holds(A, "Mystic Speculation"));
        }
    }
}

/// Rules 603.7, 702.109a: the spell itself makes sure that the creature goes
/// back to the hand, so it does so without any abilities.
#[test]
fn dash() {
    let mut t = duel((&[], &["Mardu Scout"]), (&[], &["Dress Down"]));
    t.cast_by(A, "Mardu Scout", "dash");
    t.resolve_all();
    t.go_to_attackers();
    t.attack(&["Mardu Scout"]);
    t.to(Step::End);
    t.resolve_all();
    assert!(t.holds(A, "Mardu Scout"));

    let mut t = duel((&[], &["Mardu Scout"]), (&[], &["Dress Down"]));
    t.cast(B, "Dress Down", &[]);
    t.resolve_all();
    t.cast_by(A, "Mardu Scout", "dash");
    t.resolve_all();
    assert!(t.game.stack().is_empty());
    t.to(Step::End);
    t.resolve_all();
    assert!(t.holds(A, "Mardu Scout"));
}

/// Rules 603.7, 702.152a: it is sacrificed without any abilities too. Dress
/// Down is gone by then, because its trigger resolves first (603.3b).
#[test]
fn blitz() {
    for (hush, cards) in [("", 1), ("Dress Down", 1), ("Mystic Subdual", 0)] {
        let mut t = duel(
            (&[], &["Riveteers Requisitioner"]),
            (
                &[],
                if hush.is_empty() {
                    &[]
                } else {
                    std::slice::from_ref(&hush)
                },
            ),
        );
        if hush == "Dress Down" {
            t.cast(B, hush, &[]);
            t.resolve_all();
        }
        t.cast_by(A, "Riveteers Requisitioner", "blitz");
        t.resolve_all();
        if hush == "Mystic Subdual" {
            t.cast_and_resolve(B, hush, &[t.target("Riveteers Requisitioner")]);
        }
        t.to(Step::End);
        t.resolve_all();
        assert!(t.in_graveyard(A, "Riveteers Requisitioner"), "{hush}");
        assert_eq!(hand(&t, A), cards, "{hush}");
    }
}

/// Rules 702.74a, 707.10d: evoke is about how a spell was cast. A copy of the
/// creature stays.
#[test]
fn evoke() {
    let mut t = duel((&[], &["Mulldrifter"]), (&["Memnite"], &["Clone"]));
    t.cast_by(A, "Mulldrifter", "evoke");
    t.resolve();
    t.whatever();
    assert_eq!(t.game.stack().len(), 2, "drawing and sacrificing");
    t.resolve_all();
    assert!(t.in_graveyard(A, "Mulldrifter") && hand(&t, A) == 2);

    let mut t = duel((&[], &["Mulldrifter", "Clone"]), (&[], &[]));
    t.cast_and_resolve(A, "Mulldrifter", &[]);
    let original = t.on_field("Mulldrifter");
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(original));
    t.resolve_all();
    assert_eq!((t.all_on_field("Mulldrifter").len(), hand(&t, A)), (2, 4));
}

/// Rules 702.176a, 205.1b: not a creature until the last counter is gone.
#[test]
fn impending() {
    let mut t = duel((&[], &["Overlord of the Floodpits"]), (&[], &[]));
    t.cast_by(A, "Overlord of the Floodpits", "impending");
    t.resolve_all();
    t.whatever();
    for left in [4, 3, 2, 1] {
        assert_eq!(counters(&t, "Overlord of the Floodpits", "time"), left);
        assert!(!t.now("Overlord of the Floodpits").types.contains(&CardType::Creature));
        let next = t.game.turn() + 2;
        t.go_to_turn(next, Step::PrecombatMain);
    }
    assert!(t.now("Overlord of the Floodpits").types.contains(&CardType::Creature));
}

/// Rules 702.153a, 707.10c: the copy has the same X, although nothing is paid
/// for it.
#[test]
fn casualty() {
    let mut t = duel((&["Hill Giant"], &["Cut of the Profits"]), (&[], &[]));
    t.give_priority(A);
    pick(&mut t, "Cut of the Profits");
    while t.asked() != "priority" {
        match t.kind() {
            DecisionKind::ChooseX => t.submit(Choice::Number(2)),
            DecisionKind::PayExtra { .. } => t.yes(),
            DecisionKind::PayMana { .. } => t.submit(Choice::AutoPay),
            _ => pick(&mut t, "Hill Giant"),
        }
    }
    assert!(t.in_graveyard(A, "Hill Giant"));
    t.resolve_all();
    assert_eq!((hand(&t, A), t.life(A)), (4, 16));
}

/// Rules 302.6, 702.78a: creatures that came this turn can be tapped for it.
#[test]
fn conspire() {
    let mut t = duel(
        (&["Stitched Assistant"], &["Ghastly Discovery", "Stitched Assistant"]),
        (&[], &[]),
    );
    t.cast(A, "Stitched Assistant", &[]);
    t.resolve_all();
    t.no();
    t.give_priority(A);
    pick(&mut t, "Ghastly Discovery");
    while t.asked() != "priority" {
        if t.asked() == "pay_with" {
            pick(&mut t, "Stitched Assistant");
        } else {
            pay_all(&mut t);
        }
    }
    for id in t.all_on_field("Stitched Assistant") {
        assert!(t.game.object(id).unwrap().tapped);
    }
    assert_eq!(t.game.stack().len(), 2);
    for _ in 0..2 {
        t.resolve_all();
        t.whatever();
        t.resolve_all();
    }
    t.whatever();
    assert_eq!((hand(&t, A), t.game.stack().len()), (2, 0));
}

/// Rules 702.56a, 707.10: a copy for each payment; copies are not cast.
#[test]
fn replicate() {
    let mut t = duel((&[], &["Train of Thought"]), (&[], &[]));
    t.give_priority(A);
    pick(&mut t, "Train of Thought");
    let mut paid = 0;
    while t.asked() != "priority" {
        match t.kind() {
            DecisionKind::PayExtra { .. } if paid == 3 => t.no(),
            DecisionKind::PayExtra { .. } => {
                paid += 1;
                t.yes();
            }
            _ => t.submit(Choice::AutoPay),
        }
    }
    t.resolve_all();
    assert_eq!(hand(&t, A), 4);
}

/// Rule 702.59a: the card is exiled if nobody pays.
#[test]
fn recover() {
    for pay in [true, false] {
        let mut t = duel((&["Memnite"], &["Sun's Bounty", "Shock"]), (&["Memnite"], &["Shock"]));
        t.cast_and_resolve(A, "Sun's Bounty", &[]);
        let theirs = t.all_on_field("Memnite")[1];
        t.cast_and_resolve(B, "Shock", &[Target::Object(theirs)]);
        assert_eq!(t.asked(), "priority", "it was not my graveyard");
        t.cast_and_resolve(A, "Shock", &[t.target("Memnite")]);
        assert_eq!(t.asked(), "may_pay");
        if pay {
            t.yes();
            pay_all(&mut t);
            assert!(t.holds(A, "Sun's Bounty"));
        } else {
            t.no();
            assert!(t.in_exile("Sun's Bounty"));
        }
    }
}

/// Rule 702.110b: the creature exploits only while it is on the battlefield.
#[test]
fn exploit() {
    for gone in [false, true] {
        let mut t = duel((&["Memnite"], &["Stitched Assistant"]), (&[], &["Murder"]));
        t.cast(A, "Stitched Assistant", &[]);
        t.resolve();
        if gone {
            t.cast(B, "Murder", &[t.target("Stitched Assistant")]);
            t.resolve();
        }
        t.resolve_all();
        t.yes();
        pick_if_asked(&mut t, "Memnite");
        t.resolve_all();
        t.whatever();
        t.resolve_all();
        assert_eq!(hand(&t, A), usize::from(!gone), "gone: {gone}");
    }
}

/// Rule 702.123a: without counters there are tokens, also when the creature
/// cannot get counters any more.
#[test]
fn fabricate() {
    let mut t = duel((&[], &["Glint-Sleeve Artisan"]), (&[], &["Shock"]));
    t.cast(A, "Glint-Sleeve Artisan", &[]);
    t.resolve();
    t.cast(B, "Shock", &[t.target("Glint-Sleeve Artisan")]);
    t.resolve();
    t.resolve_all();
    if t.asked() == "may" {
        t.yes();
    }
    assert_eq!(t.all_on_field("Servo").len(), 1);
}

/// Rules 122.1b, 702.147a: a decayed counter gives the ability.
#[test]
#[ignore = "engine: the counter does nothing"]
fn decayed() {
    let mut t = duel((&["Hill Giant"], &["Rot-Curse Rakshasa", "Murder"]), (&[], &[]));
    t.cast_and_resolve(A, "Rot-Curse Rakshasa", &[]);
    t.cast_and_resolve(A, "Murder", &[t.target("Rot-Curse Rakshasa")]);
    use_card(&mut t);
    t.submit(Choice::Number(1));
    t.submit(Choice::Target(t.target("Hill Giant")));
    pay_all(&mut t);
    t.resolve_all();
    assert_eq!(counters(&t, "Hill Giant", "decayed"), 1);
    t.go_to_attackers();
    t.attack(&["Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
    assert!(t.in_graveyard(A, "Hill Giant"));
}

/// Rules 202.3b, 702.53a: the discarded card has the mana value of its own cost.
#[test]
fn transmute() {
    let mut t = real(&["Drift of Phantasms", "Counterspell", "Cancel"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Drift of Phantasms"])
        .on_top(A, &["Pebble", "Counterspell", "Cancel", "Counterspell"])
        .start();
    use_card(&mut t);
    pay_all(&mut t);
    t.resolve_all();
    assert_eq!(t.options().len(), 2, "Cancel or nothing");
    pick(&mut t, "Cancel");
    assert!(t.holds(A, "Cancel") && !t.holds(A, "Counterspell"));
}

/// Rules 608.2b, 702.113a: with awaken the spell has a target, and does
/// nothing at all when that land is gone.
#[test]
fn awaken() {
    for gone in [false, true] {
        let mut t = duel((&[], &["Coastal Discovery"]), (&[], &["Boomerang"]));
        let land = t.all_on_field("Island")[0];
        t.cast_by_at(A, "Coastal Discovery", "awaken", &[Target::Object(land)]);
        if gone {
            t.cast(B, "Boomerang", &[Target::Object(land)]);
            t.resolve();
            t.resolve_all();
            assert!(t.in_graveyard(A, "Coastal Discovery"));
            assert_eq!(hand(&t, A), 1, "only the land");
        } else {
            t.resolve_all();
            let c = t.game.characteristics(land).unwrap();
            assert_eq!((c.power, c.toughness), (Some(4), Some(4)));
            assert!(c.types.contains(&CardType::Land) && hand(&t, A) == 2);
        }
    }
}

/// Rule 702.165a: only another creature gets the other abilities.
#[test]
fn backup() {
    let mut t = duel((&["Memnite"], &["Golden-Scale Aeronaut"]), (&[], &[]));
    t.cast(A, "Golden-Scale Aeronaut", &[]);
    t.resolve();
    t.submit(Choice::Target(t.target("Memnite")));
    t.resolve_all();
    assert_eq!(t.pt("Memnite"), (2, 2));
    assert!(t.now("Memnite").keywords.contains(&Keyword::Flying));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Memnite"), (2, 2));
    assert!(!t.now("Memnite").keywords.contains(&Keyword::Flying));
}

/// Rules 602.5b, 702.142a: after attacking, once each turn.
#[test]
fn boast() {
    let mut t = duel((&["Usher of the Fallen"], &[]), (&[], &[]));
    let boasts = |t: &Table| t.activations("Usher of the Fallen").len();
    assert_eq!(boasts(&t), 0);
    t.go_to_attackers();
    t.attack(&["Usher of the Fallen"]);
    assert_eq!(boasts(&t), 1);
    t.activate(A, "Usher of the Fallen", &[]);
    t.resolve_all();
    assert_eq!((boasts(&t), t.all_on_field("Human Warrior").len()), (0, 1));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(boasts(&t), 0, "it did not attack this turn");
}

/// Rules 400.7, 702.177a: a creature that left and came back may do it again.
#[test]
fn exhaust() {
    let mut t = duel((&["Skystreak Engineer"], &["Ephemerate"]), (&[], &[]));
    t.activate(A, "Skystreak Engineer", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Skystreak Engineer"), (3, 5));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.activations("Skystreak Engineer").is_empty());
    t.cast_and_resolve(A, "Ephemerate", &[t.target("Skystreak Engineer")]);
    assert_eq!(t.pt("Skystreak Engineer"), (1, 3));
    assert_eq!(t.activations("Skystreak Engineer").len(), 1);
}

/// Rule 702.36b: black or artifact creatures can block it.
#[test]
fn fear() {
    let blockers = ["Grizzly Bears", "Memnite", "Nezumi Ronin"];
    let mut t = duel((&["Razortooth Rats"], &[]), (&blockers, &[]));
    t.go_to_attackers();
    t.attack(&["Razortooth Rats"]);
    t.go_to_blockers();
    let can = |n: &str| t.options().iter().any(|c| t.game.describe(c).contains(n));
    assert_eq!(blockers.map(can), [false, true, true]);
}

/// Rule 702.57a: the card is shown and stays in the hand, once in each of my
/// upkeeps.
#[test]
fn forecast() {
    let mut t = duel((&["Memnite"], &["Plumes of Peace"]), (&[], &[]));
    let forecast = |t: &Table| t.options().iter().any(|c| matches!(c, Choice::Activate { .. }));
    assert!(!forecast(&t));
    t.go_to_turn(3, Step::Upkeep);
    let c = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .unwrap();
    t.submit(c.clone());
    pay_all(&mut t);
    t.whatever();
    t.resolve_all();
    assert!(t.object("Memnite").tapped && t.holds(A, "Plumes of Peace"));
    assert!(!forecast(&t));
}

/// Rules 702.133a: it is exiled whatever happens to the spell.
#[test]
fn jump_start() {
    let mut t = duel((&[], &["Radical Idea", "Memnite"]), (&[], &["Cancel"]));
    t.cast_and_resolve(A, "Radical Idea", &[]);
    t.cast_by(A, "Radical Idea", "jump-start");
    while t.asked() != "priority" {
        if t.asked() == "discard" {
            pick(&mut t, "Memnite");
        } else {
            t.submit(Choice::AutoPay);
        }
    }
    t.cast(B, "Cancel", &[Target::Object(t.game.stack()[0].id)]);
    t.resolve();
    assert!(t.in_exile("Radical Idea") && t.in_graveyard(A, "Memnite"));
}

/// Rules 115.6, 702.96a: with overload there are no targets.
#[test]
fn overload() {
    let mut t = duel(
        (&[], &["Mind Rake", "Memnite"]),
        (&[], &["Memnite", "Memnite", "Memnite"]),
    );
    t.cast_by(A, "Mind Rake", "overload");
    t.resolve();
    while t.asked() == "discard" {
        t.submit(t.options()[0].clone());
    }
    assert_eq!((hand(&t, A), hand(&t, B)), (0, 1));
}

/// Rules 718.3b, 718.4: a prototyped card is small and red on the battlefield
/// and big elsewhere.
#[test]
fn prototype() {
    let mut t = duel((&[], &["Blitz Automaton"]), (&[], &["Doom Blade"]));
    let small = t.options().iter().find(|c| matches!(c, Choice::CastAs { .. })).cloned();
    t.submit(small.unwrap());
    pay_all(&mut t);
    t.resolve_all();
    let c = t.now("Blitz Automaton");
    assert_eq!((c.power, c.mana_value, c.colors.len()), (Some(3), 3, 1));
    t.cast_and_resolve(B, "Doom Blade", &[t.target("Blitz Automaton")]);
    let card = t.game.player(A).graveyard[0];
    let c = t.game.characteristics(card).unwrap();
    assert_eq!((c.power, c.mana_value, c.colors.len()), (Some(6), 7, 0));
}

/// Rule 702.76a: what counts is what the creature was when it hit.
#[test]
fn prowl() {
    for hit_by in ["Zulaport Cutthroat", "Nezumi Cutthroat"] {
        let mut t = duel((&[hit_by], &["Latchkey Faerie", "Murder"]), (&[], &[]));
        t.go_to_attackers();
        t.attack(&[hit_by]);
        t.to(Step::PostcombatMain);
        t.cast_and_resolve(A, "Murder", &[t.target(hit_by)]);
        let rogue = hit_by == "Zulaport Cutthroat";
        let ways = t.ways("Latchkey Faerie");
        assert_eq!(ways.iter().any(|w| w.1 == "prowl"), rogue, "{hit_by}");
        if rogue {
            t.cast_by(A, "Latchkey Faerie", "prowl");
            t.resolve_all();
            assert_eq!(hand(&t, A), 1);
        }
    }
}

/// Rule 702.156a: X counters, and a card if X is 5 or more.
#[test]
fn ravenous() {
    for (x, cards) in [(4, 0), (5, 1)] {
        let mut t = duel((&[], &["Zoanthrope"]), (&[], &[]));
        pick(&mut t, "Zoanthrope");
        t.submit(Choice::Number(x));
        pay_all(&mut t);
        t.resolve();
        while t.asked() != "priority" {
            match t.kind() {
                DecisionKind::ChooseTarget { .. } => t.submit(Choice::Target(Target::Player(B))),
                _ => t.submit(t.options()[0].clone()),
            }
        }
        t.resolve_all();
        assert_eq!(t.pt("Zoanthrope"), (x as i32, x as i32));
        assert_eq!((hand(&t, A), t.life(B)), (cards, 20 - x as i32));
    }
}

/// Rule 702.81a: it goes back to the graveyard and can be cast again.
#[test]
fn retrace() {
    let mut t = duel((&[], &["Savage Conception", "Forest", "Memnite"]), (&[], &[]));
    t.cast_and_resolve(A, "Savage Conception", &[]);
    t.cast_by(A, "Savage Conception", "retrace");
    pick_if_asked(&mut t, "Forest");
    pay_all(&mut t);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Savage Conception") && t.in_graveyard(A, "Forest"));
    assert_eq!(t.all_on_field("Beast").len(), 2);
}

/// Rules 702.97a: the power of the card, in the zone it was exiled from.
#[test]
fn scavenge() {
    let mut t = duel((&["Slitherhead", "Memnite"], &["Murder"]), (&[], &[]));
    t.cast_and_resolve(A, "Murder", &[t.target("Slitherhead")]);
    use_card(&mut t);
    let memnite = t.target("Memnite");
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(memnite));
    }
    pay_all(&mut t);
    t.resolve_all();
    assert_eq!(t.pt("Memnite"), (2, 2));
    assert!(t.in_exile("Slitherhead"));
}

/// Rules 702.117a, 702.137a: an earlier spell of mine, and life that an
/// opponent lost.
#[test]
fn surge_and_spectacle() {
    let mut t = duel(
        (&[], &["Jwar Isle Avenger", "Spikewheel Acrobat", "Shock"]),
        (&[], &["Memnite"]),
    );
    let can = |t: &Table, name: &str, by: &str| t.ways(name).iter().any(|w| w.1 == by);
    assert!(!can(&t, "Jwar Isle Avenger", "surge") && !can(&t, "Spikewheel Acrobat", "spectacle"));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert!(can(&t, "Jwar Isle Avenger", "surge") && can(&t, "Spikewheel Acrobat", "spectacle"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!can(&t, "Jwar Isle Avenger", "surge") && !can(&t, "Spikewheel Acrobat", "spectacle"));
}

/// Rules 700.2h, 702.172a, 702.183a: each mode has its own cost, which is
/// paid on top.
#[test]
fn modes_with_costs() {
    let mut t = real(&["Unfortunate Accident", "Memnite"])
        .field(A, &["Swamp", "Swamp", "Swamp"])
        .hand(A, &["Unfortunate Accident"])
        .field(B, &["Memnite"])
        .start();
    pick(&mut t, "Unfortunate Accident");
    assert_eq!(t.asked(), "choose_mode");
    assert_eq!(t.options().len(), 1, "three lands only pay for the second one");
    t.whatever();
    t.resolve_all();
    assert_eq!((t.all_on_field("Mercenary").len(), t.lives("Memnite")), (1, true));

    let mut t = real(&["Fire Magic", "Hill Giant"])
        .field(A, &["Mountain", "Mountain", "Mountain"])
        .hand(A, &["Fire Magic"])
        .field(B, &["Hill Giant"])
        .start();
    pick(&mut t, "Fire Magic");
    assert_eq!(t.options().len(), 2, "{{5}} is too much");
}

/// Rules 702.157a, 707.2: the tokens are copies, and nothing was paid for them.
#[test]
fn squad() {
    let mut t = duel((&[], &["Galadhrim Brigade", "Clone"]), (&[], &[]));
    pick(&mut t, "Galadhrim Brigade");
    for _ in 0..2 {
        assert_eq!(t.asked(), "pay_extra");
        t.yes();
    }
    if t.asked() == "pay_extra" {
        t.no();
    }
    pay_all(&mut t);
    t.resolve_all();
    assert_eq!(t.all_on_field("Galadhrim Brigade").len(), 3);
    let one = t.all_on_field("Galadhrim Brigade")[0];
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(one));
    t.resolve_all();
    assert_eq!(t.all_on_field("Galadhrim Brigade").len(), 4);
}

/// Rules 702.29a, 702.29e: typecycling is cycling.
#[test]
fn typecycling() {
    let mut t = duel((&["Drannith Stinger"], &["Lórien Revealed"]), (&[], &[]));
    let cycle = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .cloned();
    t.submit(cycle.unwrap());
    pay_all(&mut t);
    t.whatever();
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!(t.life(B), 19);
}

/// Rule 702.33d: once for each time it was kicked.
#[test]
fn multikicker() {
    let mut t = duel((&[], &["Gnarlid Pack"]), (&[], &[]));
    pick(&mut t, "Gnarlid Pack");
    for _ in 0..3 {
        assert_eq!(t.asked(), "pay_extra");
        t.yes();
    }
    if t.asked() == "pay_extra" {
        t.no();
    }
    pay_all(&mut t);
    t.resolve_all();
    assert_eq!(t.pt("Gnarlid Pack"), (5, 5));
}

/// Rule 122.1j: a hone counter on an Equipment gives the creature +1/+0.
#[test]
#[ignore = "engine: the counter does nothing"]
fn hone_counters() {
    let mut t = duel((&["Memnite"], &["Flayer Husk", "Dwalin, Weaponmaster"]), (&[], &[]));
    t.cast_and_resolve(A, "Flayer Husk", &[]);
    t.cast_and_resolve(A, "Dwalin, Weaponmaster", &[]);
    assert_eq!(counters(&t, "Flayer Husk", "hone"), 1);
    assert_eq!(t.pt("Phyrexian Germ"), (2, 1));
}

/// Rule 122.1d: a stun counter is removed instead of untapping.
#[test]
fn stun_counters() {
    let mut t = duel((&["Jessica Jones, Private Eye"], &[]), (&[], &[]));
    t.activate(A, "Jessica Jones, Private Eye", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Jessica Jones, Private Eye", "stun"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(counters(&t, "Jessica Jones, Private Eye", "stun"), 0);
    assert!(t.object("Jessica Jones, Private Eye").tapped);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.object("Jessica Jones, Private Eye").tapped);
}

/// Rules 702.138a, 702.138b: five other cards, and the spell goes back to the
/// graveyard afterwards.
#[test]
fn escape() {
    for others in [4, 5] {
        let mut start = real(&["Glimpse of Freedom", "Memnite"]).field(A, &lands_and(&[]));
        start.seat(A).graveyard = vec!["Memnite".into(); others];
        start.seat(A).graveyard.push("Glimpse of Freedom".into());
        let mut t = start.start();
        assert_eq!(t.castable("Glimpse of Freedom"), others == 5);
        if others == 5 {
            t.cast_by(A, "Glimpse of Freedom", "escape");
            t.whatever();
            t.resolve_all();
            assert_eq!((t.game.exile().len(), hand(&t, A)), (5, 1));
            assert!(t.in_graveyard(A, "Glimpse of Freedom"));
        }
    }
}

/// Rules 608.2c, 702.42a, 702.148a: both modes in the printed order, and a
/// text without the words in brackets.
#[test]
fn entwine_and_cleave() {
    let mut t = duel((&[], &["One Dozen Eyes", "Path of Peril"]), (&["Memnite"], &[]));
    pick(&mut t, "One Dozen Eyes");
    while t.asked() != "priority" {
        pay_all(&mut t);
        if t.asked() == "choose_mode" {
            t.whatever();
        }
    }
    t.resolve_all();
    let made = (t.all_on_field("Beast").len(), t.all_on_field("Insect").len());
    assert_eq!(made, (1, 5));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_by(A, "Path of Peril", "cleave");
    t.resolve_all();
    assert!(t.all_on_field("Beast").is_empty() && !t.lives("Memnite"));
}

/// Rules 702.166a, 702.166b: a token pays for it.
#[test]
fn bargain() {
    let mut t = duel(
        (&["Hill Giant"], &["Raise the Alarm", "Candy Grapple"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    pick(&mut t, "Candy Grapple");
    while t.asked() != "priority" {
        match t.kind() {
            DecisionKind::ChooseTarget { .. } => t.submit(Choice::Target(t.target("Craw Wurm"))),
            DecisionKind::PayExtra { .. } => t.yes(),
            DecisionKind::PayMana { .. } => t.submit(Choice::AutoPay),
            _ => pick(&mut t, "Soldier"),
        }
    }
    t.resolve_all();
    assert!(t.in_graveyard(B, "Craw Wurm"));
    assert_eq!(t.all_on_field("Soldier").len(), 1);
}
