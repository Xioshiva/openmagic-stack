//! Loyalty abilities (rule 606) together with older rules: who may use them and how often,
//! what they cost, and planeswalkers that aren't planeswalkers any more.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

fn loyalty(t: &Table, name: &str) -> u32 {
    counters(t, name, "loyalty")
}
/// Activates the `n`-th of the abilities that can be used now, and answers with `targets`.
fn use_one(t: &mut Table, name: &str, n: usize, targets: &[Target]) {
    let c = t.activations(name)[n].clone();
    t.submit(c);
    let mut targets = targets.iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => targets.next().map_or(Choice::Done, |x| Choice::Target(*x)),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}
fn use_all(t: &mut Table, name: &str, n: usize) {
    use_one(t, name, n, &[]);
    t.resolve_all();
}
fn how_many(t: &Table, name: &str) -> usize {
    t.activations(name).len()
}

/// It has the abilities of all the others, also of those that others control, but uses only one
/// of them each turn. What they cost is its own loyalty.
#[test]
fn nicol_bolas_dragon_god() {
    let bolas = "Nicol Bolas, Dragon-God";
    let mut t = duel(
        (&[bolas, "Jace Beleren"], &[]),
        (&["Liliana Vess", "Hill Giant"], &["Murder"]),
    );
    assert_eq!((loyalty(&t, bolas), loyalty(&t, "Jace Beleren")), (4, 3));
    // Its own +1 and -3, Jace's +2 and -1, Liliana's +1 and -2.
    assert_eq!((how_many(&t, bolas), how_many(&t, "Jace Beleren")), (6, 2));
    let ability = |t: &Table, up: u32| {
        // The one that Jace has: +2, each player draws a card.
        (0..how_many(t, bolas)).find(|i| {
            let mut copy = duel(
                (&[bolas, "Jace Beleren"], &[]),
                (&["Liliana Vess", "Hill Giant"], &["Murder"]),
            );
            let c = copy.activations(bolas)[*i].clone();
            copy.submit(c);
            loyalty(&copy, bolas) == 4 + up
        })
    };
    let jaces = ability(&t, 2).expect("a +2");
    let hand = t.hand_size(B);
    use_all(&mut t, bolas, jaces);
    assert_eq!((loyalty(&t, bolas), t.hand_size(B)), (6, hand + 1));
    assert_eq!((how_many(&t, bolas), how_many(&t, "Jace Beleren")), (0, 2));
}

/// Two that have the abilities of each other.
#[test]
fn two_nicol_bolas() {
    let bolas = "Nicol Bolas, Dragon-God";
    let t = duel((&[bolas], &[]), (&[bolas, "Jace Beleren"], &[]));
    let mine = t.all_on_field(bolas).into_iter();
    let mine = Vec::from_iter(mine.filter(|id| t.game.controller(*id) == Some(A)));
    // Its own +1 and -3, those of the other one, and Jace's +2 and -1.
    assert_eq!(t.activations_of(mine[0]).len(), 6);
}

/// "Each other planeswalker you control has the loyalty abilities of Kasmina", in addition to
/// its own. A copy made by Rings of Brighthearth has the same X.
#[test]
fn kasmina_and_rings_of_brighthearth() {
    let kasmina = "Kasmina, Enigma Sage";
    let mut t = duel(
        (&[kasmina, "Jace Beleren", "Rings of Brighthearth"], &[]),
        (&["Liliana Vess"], &[]),
    );
    assert_eq!(how_many(&t, "Jace Beleren"), 4);
    let start = loyalty(&t, kasmina);
    // -X, with an X of 2.
    let c = t.activations(kasmina)[1].clone();
    t.submit(c);
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    assert_eq!(most.max(), Some(start), "not more than it has");
    t.submit(Choice::Number(2));
    assert!(!t.lives(kasmina), "that was all of it");
    finish(&mut t, true);
    let fractals = t.all_on_field("Fractal");
    assert_eq!(fractals.len(), 2);
    for f in fractals {
        assert_eq!(t.game.object(f).unwrap().counters["+1/+1"], 2);
    }
    assert_eq!(how_many(&t, "Jace Beleren"), 2, "only its own, without her");
}

/// Loyalty abilities aren't mana abilities (rule 605.1a), so they use the stack and are copied.
#[test]
fn mana_from_a_loyalty_ability() {
    let chandra = "Chandra, Torch of Defiance";
    let mut t = duel((&[chandra, "Rings of Brighthearth"], &[]), (&[], &[]));
    use_one(&mut t, chandra, 1, &[]);
    assert_eq!((t.game.stack().len(), t.game.player(A).mana.total()), (2, 0));
    finish(&mut t, true);
    assert_eq!(t.game.player(A).mana.to_string(), "{R}{R}{R}{R}");
}

/// With Luxior it is a creature and not a planeswalker. Its loyalty abilities still work once
/// each turn (rule 606.3), and what is about planeswalkers does nothing to it.
#[test]
fn luxior() {
    let (luxior, ajani) = ("Luxior, Giada's Gift", "Ajani Goldmane");
    let mut t = duel((&[luxior, ajani], &[]), (&["Hill Giant"], &["Shock"]));
    assert_eq!(how_many(&t, luxior), 1, "only for planeswalkers, there is no creature");
    let it = t.target(ajani);
    t.activate(A, luxior, &[it]);
    t.resolve_all();
    assert_eq!(t.pt(ajani), (4, 4));
    assert!(!t.now(ajani).types.contains(&CardType::Planeswalker));
    use_all(&mut t, ajani, 0);
    assert_eq!((t.pt(ajani), t.life(A), how_many(&t, ajani)), ((5, 5), 22, 0));
    t.to(Step::BeginCombat);
    t.attack(&[ajani]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 15);
    t.cast_and_resolve(B, "Shock", &[it]);
    assert_eq!((loyalty(&t, ajani), t.object(ajani).damage), (5, 2));
    t.go_to_turn(3, Step::PrecombatMain);
    // −1: a counter on each creature you control, and it is one.
    use_all(&mut t, ajani, 1);
    assert_eq!((loyalty(&t, ajani), counters(&t, ajani, "+1/+1")), (4, 1));
    // Two kinds of counters: +5/+5, and one more for the +1/+1 counter itself.
    assert_eq!(t.pt(ajani), (6, 6));
}

/// "Planeswalkers' loyalty abilities": not those of something that is only a creature.
#[test]
#[ignore = "card: changes the costs for every permanent"]
fn only_those_of_planeswalkers() {
    let (luxior, ajani) = ("Luxior, Giada's Gift", "Ajani Goldmane");
    let mut t = duel((&[luxior, ajani, "The Immortal Sun"], &[]), (&[], &[]));
    assert_eq!(how_many(&t, ajani), 0);
    let it = t.target(ajani);
    t.activate(A, luxior, &[it]);
    t.resolve_all();
    assert_eq!(how_many(&t, ajani), 2);

    let mut t = duel((&[luxior, ajani, "Carth the Lion"], &[]), (&[], &[]));
    let c = t
        .activations(luxior)
        .into_iter()
        .find(|c| {
            let mut copy = duel((&[luxior, ajani, "Carth the Lion"], &[]), (&[], &[]));
            copy.submit(c.clone());
            copy.options().contains(&Choice::Target(copy.target(ajani)))
        })
        .unwrap();
    t.submit(c);
    let it = t.target(ajani);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(it),
            _ => Choice::AutoPay,
        };
        t.submit(c);
    }
    t.resolve_all();
    use_all(&mut t, ajani, 0);
    assert_eq!(loyalty(&t, ajani), 5, "it costs one, not two");
}

/// Twice each turn, and once more for The Chain Veil.
#[test]
fn oath_of_teferi_and_the_chain_veil() {
    let field = [
        "Mirror Gallery",
        "Oath of Teferi",
        "Oath of Teferi",
        "The Chain Veil",
        "Jace Beleren",
    ];
    let mut t = duel((&field, &[]), (&[], &[]));
    for _ in 0..2 {
        use_all(&mut t, "Jace Beleren", 0);
    }
    assert_eq!(how_many(&t, "Jace Beleren"), 0, "two Oaths don't add up");
    use_all(&mut t, "The Chain Veil", 0);
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!((how_many(&t, "Jace Beleren"), loyalty(&t, "Jace Beleren")), (0, 9));
}

/// "On any player's turn any time you could cast an instant", but still once each turn.
#[test]
fn teferi_temporal_archmage() {
    let teferi = "Teferi, Temporal Archmage";
    let mut t = setup((&[teferi, "Jace Beleren"], &[]), (&[], &["Shock"]))
        .library_size(A, 40)
        .library_size(B, 40)
        .start();
    for turn in [1, 3, 5, 7, 9] {
        t.go_to_turn(turn, Step::PrecombatMain);
        use_one(&mut t, teferi, 0, &[]);
        finish(&mut t, true);
    }
    t.go_to_turn(11, Step::PrecombatMain);
    let last = how_many(&t, teferi) - 1;
    use_all(&mut t, teferi, last);
    assert!(!t.lives(teferi), "ten were all it had");
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!(how_many(&t, "Jace Beleren"), 0);
    t.go_to_turn(12, Step::Upkeep);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.give_priority(A);
    use_one(&mut t, "Jace Beleren", 0, &[]);
    assert_eq!((t.game.stack().len(), how_many(&t, "Jace Beleren")), (2, 0));
    t.resolve_all();
    t.go_to_turn(13, Step::Upkeep);
    assert_eq!(how_many(&t, "Jace Beleren"), 2, "seven are too few for the last one");
}

/// Vorinclex also changes counters that are put on as a cost (606.4), after Carth has made it
/// one more (606.5). An opponent puts on half of them, and may do that with one, too.
#[test]
fn vorinclex_and_costs() {
    let vorinclex = "Vorinclex, Monstrous Raider";
    let mut t = duel((&[vorinclex, "Jace Beleren"], &[]), (&["Liliana Vess"], &[]));
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!(loyalty(&t, "Jace Beleren"), 7);
    t.go_to_turn(2, Step::PrecombatMain);
    use_one(&mut t, "Liliana Vess", 0, &[Target::Player(A)]);
    assert_eq!((loyalty(&t, "Liliana Vess"), t.game.stack().len()), (5, 1));

    let mut t = duel((&[vorinclex, "Carth the Lion", "Jace Beleren"], &[]), (&[], &[]));
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!(loyalty(&t, "Jace Beleren"), 3 + 2 * 3);
}

/// All of the loyalty counters that it enters with are doubled, the additional one too. What is
/// put on as a cost isn't an effect.
#[test]
fn doubling_season_and_spark_double() {
    let mut t = duel((&["Doubling Season", "Jace Beleren"], &["Spark Double"]), (&[], &[]));
    t.cast(A, "Spark Double", &[]);
    t.resolve();
    choose(&mut t, "Jace Beleren");
    let all = t.all_on_field("Jace Beleren");
    assert_eq!(all.len(), 2, "one of them isn't legendary");
    let of = |t: &Table| {
        let mut n = Vec::from_iter(all.iter().map(|id| t.game.object(*id).unwrap().counters["loyalty"]));
        n.sort();
        n
    };
    // The first one was there from the start.
    assert_eq!(of(&t), [3, 8]);
    for id in &all {
        let c = t.activations_of(*id)[0].clone();
        t.submit(c);
        t.resolve_all();
        assert!(t.activations_of(*id).is_empty());
    }
    assert_eq!(of(&t), [5, 10]);
}

/// Sources with that name: another planeswalker that has the same ability isn't one.
#[test]
fn pithing_needle_and_a_planeswalker() {
    let bolas = "Nicol Bolas, Dragon-God";
    let mut t = duel(
        (&["Jace Beleren"], &["Pithing Needle"]),
        (&[bolas, "Jace Beleren"], &[]),
    );
    t.cast(A, "Pithing Needle", &[]);
    t.resolve();
    t.submit(Choice::Word("Jace Beleren".into()));
    let of = |t: &Table, p: PlayerId| {
        let mut all = t.all_on_field("Jace Beleren").into_iter();
        let one = all.rfind(|id| t.game.controller(*id) == Some(p)).unwrap();
        t.activations_of(one).len()
    };
    assert_eq!(of(&t, A), 0);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((of(&t, B), how_many(&t, bolas)), (0, 4));
}

/// Rule 606.3: once each turn, whoever controls it. In the next turn its owner uses it again.
#[test]
fn a_planeswalker_for_a_turn() {
    let mut t = duel((&[], &["Zealous Conscripts"]), (&["Jace Beleren"], &[]));
    t.cast(A, "Zealous Conscripts", &[]);
    t.resolve();
    choose(&mut t, "Jace Beleren");
    t.resolve_all();
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!((how_many(&t, "Jace Beleren"), loyalty(&t, "Jace Beleren")), (0, 5));
    t.go_to_turn(2, Step::PrecombatMain);
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!((how_many(&t, "Jace Beleren"), loyalty(&t, "Jace Beleren")), (0, 7));
}

/// One that leaves and comes back is a new object, with new loyalty and unused abilities.
#[test]
fn a_planeswalker_that_comes_back() {
    let mut t = duel((&["Jace Beleren"], &["Felidar Guardian"]), (&[], &[]));
    use_all(&mut t, "Jace Beleren", 0);
    assert_eq!((how_many(&t, "Jace Beleren"), loyalty(&t, "Jace Beleren")), (0, 5));
    t.cast(A, "Felidar Guardian", &[]);
    t.resolve();
    choose(&mut t, "Jace Beleren");
    finish(&mut t, true);
    assert_eq!((how_many(&t, "Jace Beleren"), loyalty(&t, "Jace Beleren")), (2, 3));
}

/// Six results, one of which lets you use it two more times.
#[test]
fn comet_stellar_pup() {
    let comet = "Comet, Stellar Pup";
    let mut seen = [false; 7];
    for seed in 0..60 {
        let mut s = setup_and((&[comet], &[]), (&["Hill Giant"], &[]), &["Shock"]);
        s.seat(A).graveyard = vec!["Shock".into()];
        let mut t = s.start_with(seed);
        let roll = |t: &Table| {
            let last = t.log.iter().rev().find_map(|e| match e {
                Event::DiceRolled { result, .. } => Some(*result),
                _ => None,
            });
            last.unwrap()
        };
        let mut left = 1;
        while left > 0 && t.lives(comet) {
            assert_eq!(how_many(&t, comet), 1);
            let (before, life) = (loyalty(&t, comet), t.life(B));
            let had = t.holds(A, "Shock");
            use_one(&mut t, comet, 0, &[]);
            t.resolve();
            while !t.has_priority() {
                let answers = [Choice::Word("player".into()), Choice::Player(B), at(B)];
                let good = answers.iter().find(|c| t.options().contains(c)).cloned();
                let c = good.unwrap_or_else(|| t.options()[0].clone());
                t.submit(c);
            }
            left -= 1;
            let result = roll(&t);
            seen[result as usize] = true;
            let now = if t.lives(comet) { loyalty(&t, comet) } else { 0 };
            match result {
                1 | 2 => {
                    assert_eq!(now, before + 2);
                    let one = *t.all_on_field("Squirrel").last().unwrap();
                    assert!(t.game.characteristics(one).unwrap().has(&Keyword::Haste));
                }
                3 => {
                    assert_eq!(now, before - 1);
                    assert!(had || t.holds(A, "Shock"));
                }
                4 | 5 => assert_eq!((now, t.life(B)), (before.saturating_sub(2), life - before as i32)),
                _ => {
                    assert_eq!(now, before + 1);
                    left += 2;
                }
            }
        }
        if t.lives(comet) {
            assert_eq!(how_many(&t, comet), 0);
        }
    }
    assert!(seen[1..].iter().all(|s| *s), "{seen:?}");
}

/// It returns at the beginning of the next end step of its owner, not of any player.
#[test]
fn the_eternal_wanderer() {
    let name = "The Eternal Wanderer";
    let mut t = duel((&[name, "Grizzly Bears"], &[]), (&["Hill Giant", "Craw Wurm"], &[]));
    let giant = t.target("Hill Giant");
    use_one(&mut t, name, 0, &[giant]);
    t.resolve_all();
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    t.go_to_turn(2, Step::PostcombatMain);
    assert!(!t.lives("Hill Giant"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.lives("Hill Giant"));
    // −4: one creature of each player stays.
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(loyalty(&t, name), 6);
    use_one(&mut t, name, 2, &[]);
    t.resolve();
    while !t.has_priority() {
        let kept = ["Grizzly Bears", "Craw Wurm"].map(|n| {
            let is = |c: &Choice| matches!(c, Choice::Object(o) if t.game.name(*o) == n);
            t.options().iter().find(|c| is(c)).cloned()
        });
        let c = kept.into_iter().flatten().next();
        let c = c.unwrap_or_else(|| t.options()[0].clone());
        t.submit(c);
    }
    assert!(t.lives("Grizzly Bears") && t.lives("Craw Wurm") && !t.lives("Hill Giant"));
}

/// "No more than one creature can attack The Eternal Wanderer each combat."
#[test]
fn attacking_the_eternal_wanderer() {
    let name = "The Eternal Wanderer";
    let mut t = duel((&["Grizzly Bears", "Hill Giant"], &[]), (&[name], &[]));
    t.go_to_attackers();
    let it = t.target(name);
    let attack = |t: &Table, n: &str, defender: Target| Choice::Attack {
        attacker: t.on_field(n),
        defender,
    };
    let c = attack(&t, "Grizzly Bears", it);
    t.submit(c);
    let (same, player) = (
        attack(&t, "Hill Giant", it),
        attack(&t, "Hill Giant", Target::Player(B)),
    );
    assert!(!t.options().contains(&same) && t.options().contains(&player));
}

/// Every planeswalker has one more ability, and using it is using a loyalty ability.
#[test]
fn ichormoon_gauntlet() {
    let mut t = duel(
        (&["Ichormoon Gauntlet", "Jace Beleren", "Ajani Goldmane"], &[]),
        (&["Liliana Vess"], &[]),
    );
    assert_eq!((how_many(&t, "Jace Beleren"), how_many(&t, "Ajani Goldmane")), (3, 3));
    use_one(&mut t, "Jace Beleren", 2, &[]);
    t.resolve();
    assert_eq!(t.asked(), "proliferate");
    choose(&mut t, "Jace Beleren");
    choose(&mut t, "Ajani Goldmane");
    t.submit(Choice::Done);
    assert_eq!((loyalty(&t, "Jace Beleren"), loyalty(&t, "Ajani Goldmane")), (4, 5));
    assert_eq!((how_many(&t, "Jace Beleren"), how_many(&t, "Ajani Goldmane")), (0, 3));
}

/// Its power as it last existed, and only a Hamster draws cards. Without a legal target the
/// reflexive ability does nothing at all.
#[test]
fn minsc_and_boo() {
    let name = "Minsc & Boo, Timeless Heroes";
    for (what, saved) in [("Boo", false), ("Boo", true), ("Hill Giant", false)] {
        let mut t = duel((&["Hill Giant"], &[name]), (&["Craw Wurm"], &["Unsummon"]));
        t.cast(A, name, &[]);
        finish(&mut t, true);
        let boo = t.target("Boo");
        use_one(&mut t, name, 0, &[boo]);
        t.resolve_all();
        t.go_to_turn(3, Step::PrecombatMain);
        while t.all_on_field("Boo").len() > 1 {
            t.whatever();
        }
        let hand = t.hand_size(A);
        use_one(&mut t, name, 1, &[]);
        t.resolve();
        choose(&mut t, what);
        choose(&mut t, "Craw Wurm");
        if saved {
            let wurm = t.target("Craw Wurm");
            t.cast(B, "Unsummon", &[wurm]);
        }
        t.resolve_all();
        let power = if what == "Boo" { t.game.turn() + 1 } else { 3 };
        assert_eq!(t.lives("Craw Wurm"), what == "Hill Giant", "{what}");
        let drawn = usize::from(what == "Boo" && !saved) * power as usize;
        assert!(
            t.hand_size(A) - hand == drawn,
            "{what} {saved}: {}",
            t.hand_size(A) - hand
        );
    }
}

/// They phase out in the end step, can't be attacked, and come back with their loyalty.
#[test]
fn vronos() {
    let name = "Vronos, Masked Inquisitor";
    let mut t = duel((&[name, "Jace Beleren"], &[]), (&["Hill Giant"], &[]));
    use_all(&mut t, "Jace Beleren", 0);
    let jace = t.target("Jace Beleren");
    use_one(&mut t, name, 0, &[jace]);
    t.resolve_all();
    assert!(t.lives("Jace Beleren"));
    t.go_to_turn(2, Step::BeginCombat);
    assert!(!t.lives("Jace Beleren"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((loyalty(&t, "Jace Beleren"), how_many(&t, "Jace Beleren")), (5, 2));
}

/// Each player's own creatures, all of them at once, and she draws a card for each of yours.
#[test]
fn liliana_dreadhorde_general() {
    let name = "Liliana, Dreadhorde General";
    let mut t = setup(
        (&[name, "Hill Giant", "Craw Wurm", "Gray Ogre"], &[]),
        (&["Grizzly Bears"], &[]),
    )
    .players(3)
    .start();
    let hand = t.hand_size(A);
    use_one(&mut t, name, 1, &[]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Gray Ogre");
    t.resolve_all();
    assert!(t.lives("Craw Wurm") && !t.lives("Grizzly Bears"));
    assert_eq!(t.hand_size(A), hand + 2);
    assert_eq!([B, C].map(|p| mine(&t, p, "Grizzly Bears")), [0, 0]);
}

/// It triggers even if she has left, and for each of the two creatures.
#[test]
fn tamiyo_field_researcher() {
    let name = "Tamiyo, Field Researcher";
    let mut t = duel(
        (&[name, "Craw Wurm", "Hill Giant"], &["Shock"]),
        (&["Grizzly Bears", "Gray Ogre"], &["Lightning Bolt", "Lightning Bolt"]),
    );
    let two = [t.target("Craw Wurm"), t.target("Hill Giant")];
    use_one(&mut t, name, 0, &two);
    t.resolve_all();
    let it = t.target(name);
    t.cast_and_resolve(B, "Lightning Bolt", &[it]);
    t.cast_and_resolve(B, "Lightning Bolt", &[it]);
    assert!(!t.lives(name));
    let hand = t.hand_size(A);
    t.to(Step::BeginCombat);
    t.attack(&["Craw Wurm", "Hill Giant"]);
    // Damage to two blockers is one trigger.
    t.block(&[("Grizzly Bears", "Craw Wurm"), ("Gray Ogre", "Craw Wurm")]);
    t.to(Step::EndCombat);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 2);
}
