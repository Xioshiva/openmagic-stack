//! More rules that single cards bring with them, together with other rules:
//! changed words, a full text, piles of blockers, and cards that are thrown.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

fn newest(t: &Table) -> ObjectId {
    *t.game.battlefield().last().unwrap()
}

fn colors(t: &Table, id: ObjectId) -> Vec<Color> {
    t.game.characteristics(id).unwrap().colors.iter().copied().collect()
}

fn swirl(t: &mut Table, color: &str) {
    t.cast(A, "Swirl the Mists", &[]);
    t.until(|t| !t.has_priority());
    pick(t, color);
    t.whatever();
    t.resolve_all();
}

// ---- Swirl the Mists ----

/// What a spell says about the tokens that it makes is changed, and so is a
/// permanent that speaks of a colour. What they are themselves isn't.
#[test]
fn swirling_tokens_and_lords() {
    let mut t = duel(
        (
            &["Bad Moon", "White Knight", "Scathe Zombies"],
            &["Swirl the Mists", "Raise the Alarm"],
        ),
        (&[], &[]),
    );
    assert_eq!((t.pt("White Knight"), t.pt("Scathe Zombies")), ((2, 2), (3, 3)));
    swirl(&mut t, "white");
    // Every colour word is white now, so Bad Moon helps white creatures.
    assert_eq!((t.pt("White Knight"), t.pt("Scathe Zombies")), ((3, 3), (2, 2)));
    assert_eq!(t.now("White Knight").name, "White Knight");
    let mut t = duel((&[], &["Swirl the Mists", "Raise the Alarm"]), (&[], &[]));
    swirl(&mut t, "green");
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    assert_eq!(colors(&t, newest(&t)), [Color::G]);
}

/// Fear is about black creatures, but the word isn't in the text of the
/// creature (rule 702.36b). A landwalk isn't about colours either.
#[test]
#[ignore = "engine: words in the definition of a keyword are changed as if they were in the text"]
fn swirling_keywords() {
    let mut t = duel(
        (&["Severed Legion"], &["Swirl the Mists"]),
        (&["Scathe Zombies", "Grizzly Bears"], &[]),
    );
    swirl(&mut t, "green");
    t.attack(&["Severed Legion"]);
    assert_eq!(blockable(&mut t, "Scathe Zombies"), ["Severed Legion"]);
    assert!(blockable(&mut t, "Grizzly Bears").is_empty());
}

/// Soulshift is about Spirits whatever the card says elsewhere, but "champion
/// an Elemental" has the word in its text.
#[test]
#[ignore = "engine: words in the definition of a keyword are changed as if they were in the text"]
fn words_behind_keywords() {
    let mut s = setup_and(
        (&["Thief of Hope"], &["Artificial Evolution"]),
        (&[], &["Shock"]),
        &["Lantern Kami", "Mons's Goblin Raiders"],
    );
    s.seat(A).graveyard = vec!["Lantern Kami".into(), "Mons's Goblin Raiders".into()];
    let mut t = s.start();
    let evolve = |t: &mut Table, what: Target, from: &str| {
        t.cast(A, "Artificial Evolution", &[what]);
        t.resolve();
        t.submit(Choice::Word(from.into()));
        t.submit(Choice::Word("Goblin".into()));
    };
    let thief = t.target("Thief of Hope");
    evolve(&mut t, thief, "Spirit");
    assert!(t.now("Thief of Hope").subtypes.iter().eq(["Goblin"]));
    let (kami, goblin) = (dead(&t, A, "Lantern Kami"), dead(&t, A, "Mons's Goblin Raiders"));
    t.cast(B, "Shock", &[thief]);
    t.resolve();
    t.until(|t| t.asked() == "choose_target" || t.has_priority());
    if !t.has_priority() {
        assert!(!t.options().contains(&Choice::Target(goblin)));
        t.submit(Choice::Target(kami));
    }
    t.resolve();
    t.yes();
    assert!(t.holds(A, "Lantern Kami") && !t.holds(A, "Mons's Goblin Raiders"));

    let mut t = duel(
        (
            &["Mons's Goblin Raiders"],
            &["Supreme Exemplar", "Artificial Evolution"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Supreme Exemplar", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    evolve(&mut t, spell, "Elemental");
    t.resolve_all();
    t.until(|t| t.has_priority() && t.game.stack().is_empty() || t.asked() != "priority");
    while !t.has_priority() || !t.game.stack().is_empty() {
        let c = match t.has_priority() {
            true => Choice::Pass,
            false => {
                let raiders = t.target("Mons's Goblin Raiders").object().map(Choice::Object);
                let yes = [Some(Choice::Yes), raiders]
                    .into_iter()
                    .flatten()
                    .find(|c| t.options().contains(c));
                yes.expect("a Goblin is a champion now")
            }
        };
        t.submit(c);
    }
    assert!(t.lives("Supreme Exemplar") && t.in_exile("Mons's Goblin Raiders"));
}

/// Rule 613.7: the later change works on what the earlier one made of it.
#[test]
fn swirling_words_twice() {
    let mut t = duel(
        (
            &["Bad Moon", "Grizzly Bears", "Hill Giant", "Scathe Zombies"],
            &["Swirl the Mists", "Mind Bend"],
        ),
        (&[], &["Disenchant"]),
    );
    swirl(&mut t, "green");
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
    let moon = t.target("Bad Moon");
    t.cast(A, "Mind Bend", &[moon]);
    t.resolve();
    pick(&mut t, "green");
    pick(&mut t, "red");
    t.whatever();
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((2, 2), (4, 4)));
    // Without the Mists it says black again, and no green any more.
    let mists = t.target("Swirl the Mists");
    t.cast_and_resolve(B, "Disenchant", &[mists]);
    assert_eq!((t.pt("Hill Giant"), t.pt("Scathe Zombies")), ((3, 3), (3, 3)));
}

/// An activated ability says the other word, too, and what an ability has
/// given before stays what it is (rule 612.3).
#[test]
fn swirling_abilities() {
    let mut t = duel(
        (
            &["Circle of Protection: Red", "Mother of Runes"],
            &["Swirl the Mists", "Terror"],
        ),
        (&["Hill Giant", "Merfolk Looter"], &["Lightning Bolt", "Doom Blade"]),
    );
    let mother = t.target("Mother of Runes");
    t.activate(A, "Mother of Runes", &[mother]);
    t.resolve();
    pick(&mut t, "black");
    t.whatever();
    swirl(&mut t, "blue");
    // Protection from black was given to her, so no black spell can target her.
    t.give_priority(B);
    let blade = t.in_hand(B, "Doom Blade");
    t.submit(Choice::Cast(blade));
    assert!(!t.options().contains(&Choice::Target(mother)));
    let giant = t.target("Hill Giant");
    t.submit(Choice::Target(giant));
    t.whatever();
    t.resolve_all();
    // The Circle is about blue sources now.
    t.activate(A, "Circle of Protection: Red", &[]);
    t.resolve();
    let all = offered(&t);
    assert!(all.iter().any(|x| x.contains("Merfolk Looter")), "{all:?}");
    assert!(!all.iter().any(|x| x.contains("Hill Giant")), "{all:?}");
}

/// Mana symbols aren't words (rule 612.2).
#[test]
fn swirling_mana_symbols() {
    let mut t = duel((&["Llanowar Elves"], &["Swirl the Mists", "Dark Ritual"]), (&[], &[]));
    swirl(&mut t, "red");
    t.cast_and_resolve(A, "Dark Ritual", &[]);
    assert_eq!(t.game.player(A).mana.0, [0, 0, 3, 0, 0, 0]);
    let elves = t.on_field("Llanowar Elves");
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == elves);
    assert!(
        matches!(t.options().iter().find(of), Some(Choice::TapForMana { mana, .. }) if mana.0 == [0, 0, 0, 0, 1, 0])
    );
}

// ---- Volrath's Shapeshifter ----

fn shifter(graveyard: &[&str], hand: &[&str], theirs: (&[&str], &[&str]), others: &[&str]) -> (Table, ObjectId) {
    let all: Vec<&str> = graveyard.iter().chain(others).copied().collect();
    let mut s = setup_and((&["Volrath's Shapeshifter"], hand), theirs, &all);
    s.seat(A).graveyard = graveyard.iter().map(|n| n.to_string()).collect();
    let t = s.start();
    let id = (t.game.battlefield().iter().copied())
        .find(|id| {
            t.game.object(*id).unwrap().owner == A && t.game.characteristics(*id).unwrap().is(CardType::Creature)
        })
        .unwrap();
    (t, id)
}

/// Counters and other effects stay on top of it (layer 3 comes first), and so
/// does a number that the other card defines (rule 613.4a).
#[test]
fn a_shifter_with_counters() {
    let (mut t, id) = shifter(
        &["Tarmogoyf"],
        &["Battlegrowth", "Giant Growth", "Shock"],
        (&[], &[]),
        &[],
    );
    let pt = |t: &Table| {
        let c = t.game.characteristics(id).unwrap();
        (c.pow(), c.tough())
    };
    // Only creatures are in the graveyards.
    assert_eq!((pt(&t), colors(&t, id)), ((1, 2), vec![Color::G]));
    t.cast(A, "Battlegrowth", &[Target::Object(id)]);
    t.resolve();
    // An instant is on top now, so it is itself again, with the counter.
    assert_eq!((pt(&t), colors(&t, id)), ((1, 2), vec![Color::U]));
    assert_eq!(t.game.characteristics(id).unwrap().name, "Volrath's Shapeshifter");
}

/// Rule 614.12: the other card's text already counts as it enters, so what it
/// says about entering happens, and its triggers see it.
#[test]
#[ignore = "engine: how it enters is only looked up in its own text"]
fn a_shifter_enters_as_something() {
    let mut s = setup_and(
        (&[], &["Volrath's Shapeshifter"]),
        (&["Grizzly Bears"], &[]),
        &["Triskelion"],
    );
    s.seat(A).graveyard = vec!["Triskelion".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Volrath's Shapeshifter", &[]);
    assert_eq!(t.pt("Triskelion"), (4, 4));
    let mut s = setup_and(
        (&[], &["Volrath's Shapeshifter"]),
        (&["Grizzly Bears"], &[]),
        &["Flametongue Kavu"],
    );
    s.seat(A).graveyard = vec!["Flametongue Kavu".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Volrath's Shapeshifter", &[]);
    t.whatever();
    t.resolve_all();
    t.whatever();
    assert!(!t.lives("Grizzly Bears") || t.object("Grizzly Bears").damage == 4);
}

/// Another card on top doesn't make anything enter.
#[test]
fn a_shifter_changes_without_entering() {
    let (mut t, id) = shifter(&["Grizzly Bears"], &["Flametongue Kavu"], (&["Hill Giant"], &[]), &[]);
    let discard = t.activations_of(id)[0].clone();
    t.submit(discard);
    t.whatever();
    t.resolve_all();
    t.whatever();
    assert_eq!(t.game.characteristics(id).unwrap().name, "Flametongue Kavu");
    assert!(t.game.stack().is_empty() && t.object("Hill Giant").damage == 0);
}

/// Leaves-the-battlefield abilities look back (rule 603.10a).
#[test]
fn a_shifter_dies_as_something() {
    let (mut t, id) = shifter(&["Doomed Traveler"], &[], (&[], &["Shock"]), &[]);
    t.cast(B, "Shock", &[Target::Object(id)]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Volrath's Shapeshifter"));
    let spirits = t
        .game
        .battlefield()
        .iter()
        .filter(|id| t.game.object(**id).unwrap().token);
    assert_eq!(spirits.count(), 1);
}

/// What is copied is what is printed on it (rule 707.2), and the copy looks at
/// the graveyard of its own controller.
#[test]
fn a_copy_of_a_shifter() {
    let mut s = setup_and(
        (&["Volrath's Shapeshifter"], &[]),
        (&[], &["Clone"]),
        &["Serra Angel", "Hill Giant"],
    );
    s.seat(A).graveyard = vec!["Serra Angel".into()];
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Clone", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    assert_eq!(t.pt("Serra Angel"), (4, 4));
    assert_eq!(t.pt("Hill Giant"), (3, 3));
    assert_eq!(t.game.controller(t.on_field("Hill Giant")), Some(B));
    assert_eq!(t.activations("Hill Giant").len(), 1);
}

/// A token or a copy of a legend: two with the same name, and one has to go
/// (rule 704.5j).
#[test]
fn a_shifter_and_its_legend() {
    let legend = "Isamaru, Hound of Konda";
    let (t, id) = shifter(&[legend], &[], (&[], &[]), &[]);
    assert!(t
        .game
        .characteristics(id)
        .unwrap()
        .supertypes
        .contains(&Supertype::Legendary));
    let mut s = setup_and((&["Volrath's Shapeshifter", legend], &[legend]), (&[], &[]), &[]);
    s.seat(A).graveyard = vec!["Grizzly Bears".into()];
    let mut s2 = setup_and(
        (&["Volrath's Shapeshifter", legend], &[legend]),
        (&[], &[]),
        &["Grizzly Bears"],
    );
    *s2.seat(A) = s.seat(A).clone();
    let mut t = s2.start();
    let bears = t
        .all_on_field("Grizzly Bears")
        .into_iter()
        .next()
        .expect("it looks like one");
    let discard = t.activations_of(bears)[0].clone();
    t.submit(discard);
    t.whatever();
    t.until(|t| !t.has_priority());
    assert_eq!(t.asked_player(), A);
    assert_eq!(t.options().len(), 2);
}

/// Level up and its numbers are part of the text (rule 711), and so is the
/// mana cost, from which the mana value comes.
#[test]
fn the_rest_of_a_full_text() {
    let (mut t, id) = shifter(&["Student of Warfare"], &[], (&[], &[]), &[]);
    let pt = |t: &Table| {
        let c = t.game.characteristics(id).unwrap();
        (c.pow(), c.tough())
    };
    assert_eq!(pt(&t), (1, 1));
    for _ in 0..2 {
        let level = |c: &Choice| t.game.describe(c).contains("{W}");
        let c = t.activations_of(id).into_iter().find(level).unwrap();
        t.submit(c);
        t.whatever();
        t.resolve();
    }
    assert_eq!(pt(&t), (3, 3));
    assert!(t.game.characteristics(id).unwrap().has(&Keyword::FirstStrike));

    let (mut t, id) = shifter(&["Craw Wurm"], &[], (&["Grizzly Bears"], &["Smother"]), &[]);
    t.give_priority(B);
    let smother = t.in_hand(B, "Smother");
    t.submit(Choice::Cast(smother));
    assert!(!t.options().contains(&Choice::Target(Target::Object(id))));
}

// ---- Camouflage ----

/// One that can block two can be in two piles, and a pile of one can't block a
/// creature with menace.
#[test]
fn piles_and_evasion() {
    let mut blocks = vec![];
    for seed in 0..10 {
        let mine = ["Hill Giant", "Grizzly Bears"];
        let s = setup((&mine, &["Camouflage"]), (&["Palace Guard"], &[]));
        let mut t = s.start_with(seed);
        t.attack(&mine);
        t.cast_and_resolve(A, "Camouflage", &[]);
        for pile in [1, 2] {
            t.until(|t| !t.has_priority());
            assert_eq!(t.asked(), "put_into_pile");
            t.submit(Choice::Number(pile));
        }
        let all = &t.game.combat().unwrap().attackers;
        assert!(all.iter().all(|a| a.blockers.len() == 1));

        let mine = ["Hill Giant", "Boggart Brute"];
        let s = setup((&mine, &["Camouflage"]), (&["Craw Wurm"], &[]));
        let mut t = s.start_with(seed);
        t.attack(&mine);
        t.cast_and_resolve(A, "Camouflage", &[]);
        t.until(|t| !t.has_priority());
        t.submit(Choice::Number(1));
        let (brute, giant) = (t.on_field("Boggart Brute"), t.on_field("Hill Giant"));
        let of = |id| {
            let all = &t.game.combat().unwrap().attackers;
            all.iter().find(|a| a.id == id).unwrap().blockers.len()
        };
        assert_eq!(of(brute), 0);
        blocks.push(of(giant));
    }
    assert!(blocks.contains(&0) && blocks.contains(&1));
}

/// Each defending player makes piles for the creatures that attack them, and
/// what triggers on blocking still does.
#[test]
fn piles_of_two_players() {
    let mine = ["Hill Giant", "Serra Angel", "Grizzly Bears"];
    let mut s = setup((&mine, &["Camouflage"]), (&["Craw Wurm", "Ohran Viper"], &[])).players(3);
    s.seat(C).battlefield = lands_and(&["Scathe Zombies"]).iter().map(|n| n.to_string()).collect();
    let mut t = setup_and(
        (&mine, &["Camouflage"]),
        (&["Craw Wurm", "Ohran Viper"], &[]),
        &["Scathe Zombies"],
    )
    .players(3);
    *t.seat(C) = s.seat(C).clone();
    let mut t = t.start();
    t.go_to_attackers();
    for (name, whom) in [("Hill Giant", B), ("Serra Angel", B), ("Grizzly Bears", C)] {
        let attacker = t.on_field(name);
        let defender = Target::Player(whom);
        t.submit(Choice::Attack { attacker, defender });
    }
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.cast_and_resolve(A, "Camouflage", &[]);
    let mut asked = vec![];
    t.until(|t| !t.has_priority());
    while t.asked() == "put_into_pile" {
        let DecisionKind::PutIntoPile { creature, piles } = t.kind() else {
            panic!()
        };
        asked.push((t.asked_player(), t.game.name(*creature).to_string(), *piles));
        t.submit(Choice::Number(1));
    }
    let names = |p: PlayerId| {
        let all = asked.iter().filter(|x| x.0 == p);
        all.map(|x| (x.1.as_str(), x.2)).collect::<Vec<_>>()
    };
    assert_eq!(names(B), [("Craw Wurm", 2), ("Ohran Viper", 2)]);
    assert_eq!(names(C), [("Scathe Zombies", 1)]);
    let bears = t.on_field("Grizzly Bears");
    let all = &t.game.combat().unwrap().attackers;
    assert_eq!(all.iter().find(|a| a.id == bears).unwrap().blockers.len(), 1);
}

// ---- Thrown cards ----

/// It isn't targeted, and a destroyed Orb can't be thrown.
#[test]
fn an_orb_that_was_shattered() {
    let mut t = duel((&["Chaos Orb"], &[]), (&["Troll Ascetic"], &["Shatter"]));
    let u = t.clone();
    t.activate(A, "Chaos Orb", &[]);
    let orb = t.target("Chaos Orb");
    t.cast(B, "Shatter", &[orb]);
    t.resolve_all();
    assert!(t.has_priority() && t.lives("Troll Ascetic"));
    assert!(!t.log.iter().any(|e| matches!(e, Event::CardFlipped { .. })));
    let mut t = u;
    let troll = t.on_field("Troll Ascetic");
    t.activate(A, "Chaos Orb", &[]);
    t.resolve();
    assert!(t.options().contains(&Choice::Object(troll)));
}

/// What isn't dealt damage isn't tapped.
#[test]
fn a_star_falls_on_protection() {
    let mut hit = 0;
    for seed in 0..20 {
        let s = setup((&[], &["Falling Star"]), (&["White Knight", "Paladin en-Vec"], &[]));
        let mut t = s.start_with(seed);
        t.cast(A, "Falling Star", &[]);
        t.resolve();
        choose(&mut t, "Paladin en-Vec");
        t.whatever();
        let touched = t.log.iter().any(
            |e| matches!(e, Event::CardFlipped { touched, .. } if touched.contains(&t.on_field("Paladin en-Vec"))),
        );
        hit += touched as u32;
        let paladin = t.object("Paladin en-Vec");
        assert!(!paladin.tapped && paladin.damage == 0);
    }
    assert!(hit > 3);
}
