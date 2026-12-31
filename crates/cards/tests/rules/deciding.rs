//! Real cards that let you decide about attacks, blocks and loyalty abilities, that say what
//! they are as they enter, and that flip coins.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Resolves everything, with yes or the first answer to each question.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        while !t.has_priority() {
            let yes = t.options().contains(&Choice::Yes);
            t.submit(if yes { Choice::Yes } else { t.options()[0].clone() });
        }
    }
}
fn word(w: &str) -> Choice {
    Choice::Word(w.to_string())
}
fn flips(t: &Table) -> Vec<bool> {
    let flip = |e: &Event| match e {
        Event::CoinFlipped { won, .. } => Some(*won),
        _ => None,
    };
    t.log.iter().filter_map(flip).collect()
}

// ---- As it enters ----

/// A copy of it is what it became, and also chooses for itself (rulings).
#[test]
fn primal_clay() {
    let sizes = [
        ("3/3", (3, 3), None),
        ("2/2", (2, 2), Some(Keyword::Flying)),
        ("1/6", (1, 6), Some(Keyword::Defender)),
    ];
    for (w, size, has) in sizes {
        let mut t = duel((&[], &["Primal Clay", "Clone"]), (&[], &[]));
        t.cast(A, "Primal Clay", &[]);
        t.resolve();
        assert_eq!(t.asked_player(), A);
        t.submit(word(w));
        finish(&mut t);
        assert_eq!(t.pt("Primal Clay"), size);
        assert!(has.iter().all(|k| t.now("Primal Clay").has(k)));
        assert_eq!(t.now("Primal Clay").subtypes.iter().any(|s| s == "Wall"), w == "1/6");
        t.cast(A, "Clone", &[]);
        t.resolve();
        t.submit(Choice::Object(t.on_field("Primal Clay")));
        assert_eq!(t.options().len(), 3);
        t.submit(word("2/2"));
        finish(&mut t);
        let both = t.all_on_field("Primal Clay");
        let pt = |id: ObjectId| {
            let c = t.game.characteristics(id).unwrap();
            (c.power.unwrap(), c.toughness.unwrap())
        };
        assert_eq!((pt(both[0]), pt(both[1])), (size, (2, 2)));
    }
}

/// Something that becomes a copy of it later has the same size.
#[test]
fn a_copy_that_does_not_enter() {
    let mut t = duel((&["Hill Giant"], &["Primal Plasma", "Augmenter Pugilist"]), (&[], &[]));
    t.cast(A, "Primal Plasma", &[]);
    t.resolve();
    t.submit(word("1/6"));
    finish(&mut t);
    let giant = t.on_field("Hill Giant");
    t.cast_by_at(A, "Echoing Equation", "", &[t.target("Primal Plasma")]);
    t.resolve();
    let c = t.game.characteristics(giant).unwrap();
    assert_eq!(
        (c.power, c.toughness, c.has(&Keyword::Defender)),
        (Some(1), Some(6), true)
    );
}

#[test]
fn aquamorph_entity() {
    let mut t = duel((&[], &["Aquamorph Entity"]), (&[], &[]));
    t.cast_by(A, "Aquamorph Entity", "morph");
    finish(&mut t);
    let id = *t.game.battlefield().last().unwrap();
    let pt = |t: &Table| {
        let c = t.game.characteristics(id).unwrap();
        (c.power.unwrap(), c.toughness.unwrap())
    };
    assert_eq!(pt(&t), (2, 2));
    let up = t.options().iter().find(|c| matches!(c, Choice::Special { .. }));
    t.submit(up.unwrap().clone());
    while !t.has_priority() {
        let five = word("5/1");
        let c = if t.options().contains(&five) {
            five
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    assert_eq!(pt(&t), (5, 1));
}

// ---- Coins ----

/// Heads is a 5/2 with haste, tails a 2/5 with defender.
#[test]
fn molten_sentry() {
    let mut seen = [false; 2];
    for seed in 0..20 {
        let mut t = setup((&[], &["Molten Sentry"]), (&[], &[])).start_with(seed);
        t.cast(A, "Molten Sentry", &[]);
        finish(&mut t);
        let heads = flips(&t)[0];
        let size = if heads { (5, 2) } else { (2, 5) };
        assert_eq!(t.pt("Molten Sentry"), size);
        assert_eq!(t.now("Molten Sentry").has(&Keyword::Haste), heads);
        assert_eq!(t.now("Molten Sentry").has(&Keyword::Defender), !heads);
        seen[heads as usize] = true;
    }
    assert_eq!(seen, [true; 2]);
}

/// A coin for each creature that isn't a Demon, Devil or Imp; tails destroys it.
#[test]
fn rakdos_the_showstopper() {
    let (mut lost, mut kept) = (0, 0);
    for seed in 0..10 {
        let mut t = setup(
            (&["Hill Giant"], &["Rakdos, the Showstopper"]),
            (&["Grizzly Bears", "Craw Wurm", "Foul Imp"], &[]),
        )
        .start_with(seed);
        t.cast(A, "Rakdos, the Showstopper", &[]);
        finish(&mut t);
        let heads = flips(&t).iter().filter(|w| **w).count();
        assert_eq!(flips(&t).len(), 3);
        let alive = ["Hill Giant", "Grizzly Bears", "Craw Wurm"]
            .iter()
            .filter(|n| t.lives(n))
            .count();
        assert_eq!(alive, heads);
        assert!(t.lives("Foul Imp") && t.lives("Rakdos, the Showstopper"));
        lost += 3 - alive;
        kept += alive;
    }
    assert!(lost > 0 && kept > 0);
}

/// Each player whose coin comes up tails takes 1 damage, until both come up heads.
#[test]
fn mana_clash() {
    for seed in 0..10 {
        let mut t = setup((&[], &["Mana Clash"]), (&[], &[])).start_with(seed);
        t.cast(A, "Mana Clash", &[Target::Player(B)]);
        finish(&mut t);
        let all = flips(&t);
        assert_eq!(all.len() % 2, 0);
        let rounds: Vec<_> = all.chunks(2).collect();
        let (last, before) = rounds.split_last().unwrap();
        assert_eq!(*last, [true, true]);
        assert!(before.iter().all(|r| *r != [true, true]));
        let tails = |i: usize| all.iter().skip(i).step_by(2).filter(|w| !**w).count() as i32;
        assert_eq!((t.life(A), t.life(B)), (20 - tails(0), 20 - tails(1)));
    }
}

/// With heads it counters the spell, with tails there is another one.
#[test]
fn odds() {
    let mut seen = [false; 2];
    for seed in 0..12 {
        let mut t = setup((&[], &["Odds // Ends"]), (&[], &["Lightning Bolt"])).start_with(seed);
        t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
        let bolt = Target::Object(t.game.stack()[0].id);
        t.cast_by_at(A, "Odds", "", &[bolt]);
        t.resolve();
        let heads = flips(&t)[0];
        while !t.has_priority() {
            let at_b = Choice::Target(Target::Player(B));
            let c = if t.options().contains(&at_b) {
                at_b
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        finish(&mut t);
        let lives = if heads { (20, 20) } else { (17, 17) };
        assert_eq!((t.life(A), t.life(B)), lives);
        seen[heads as usize] = true;
    }
    assert_eq!(seen, [true; 2]);
}

/// It comes back with its other side up, and has as many counters as spells were cast.
#[test]
fn ral_monsoon_mage() {
    let mut seen = [false; 2];
    for seed in 0..12 {
        let ral = "Ral, Monsoon Mage";
        let mut t = setup((&[ral], &["Shock", "Opt"]), (&[], &[])).start_with(seed);
        t.cast(A, "Shock", &[Target::Player(B)]);
        t.cast(A, "Opt", &[]);
        t.resolve();
        let won = flips(&t)[0];
        seen[won as usize] = true;
        if !won {
            assert_eq!(t.life(A), 19);
            continue;
        }
        t.yes();
        finish(&mut t);
        assert!(t.lives("Ral, Leyline Prodigy"));
        assert_eq!(counters(&t, "Ral, Leyline Prodigy", "loyalty"), 4, "two more");
    }
    assert_eq!(seen, [true; 2]);
}

/// The first time each turn, all coins win.
#[test]
fn edgar_king_of_figaro() {
    for seed in 0..5 {
        let mut t = setup((&["Edgar, King of Figaro"], &["Mana Clash", "Mana Clash"]), (&[], &[])).start_with(seed);
        t.cast(A, "Mana Clash", &[Target::Player(B)]);
        finish(&mut t);
        assert!(flips(&t)[0]);
        assert_eq!(t.life(A) >= 20, flips(&t).iter().step_by(2).all(|w| *w));
    }
}

// ---- Loyalty ----

/// {4}, tap: each planeswalker once more this turn. Using none costs 2 life.
#[test]
fn the_chain_veil() {
    let mut t = duel((&["The Chain Veil", "Jace Beleren", "Liliana Vess"], &[]), (&[], &[]));
    let use_it = |t: &mut Table, n: &str| {
        let c = t.activations(n)[0].clone();
        t.submit(c);
        finish(t);
    };
    use_it(&mut t, "Jace Beleren");
    assert!(t.activations("Jace Beleren").is_empty());
    use_it(&mut t, "The Chain Veil");
    use_it(&mut t, "Jace Beleren");
    assert!(t.activations("Jace Beleren").is_empty());
    use_it(&mut t, "Liliana Vess");
    use_it(&mut t, "Liliana Vess");
    assert!(t.activations("Liliana Vess").is_empty());
    let life = t.life(A);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(A), life, "a loyalty ability was used");
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.life(A), life - 2);
}

/// The first ability of each planeswalker costs one more loyalty counter to gain.
#[test]
fn carth_the_lion() {
    let mut t = duel((&["Carth the Lion", "Jace Beleren"], &[]), (&[], &[]));
    let before = counters(&t, "Jace Beleren", "loyalty");
    // +2: each player draws a card.
    let up = t.activations("Jace Beleren")[0].clone();
    t.submit(up);
    finish(&mut t);
    assert_eq!(counters(&t, "Jace Beleren", "loyalty"), before + 3);
}

/// "Players can't activate planeswalkers' loyalty abilities."
#[test]
fn the_immortal_sun() {
    let t = duel(
        (&["The Immortal Sun", "Jace Beleren", "Prodigal Sorcerer"], &[]),
        (&[], &[]),
    );
    assert!(t.activations("Jace Beleren").is_empty());
    assert!(!t.activations("Prodigal Sorcerer").is_empty());
}

/// The opposite: everything but loyalty and mana abilities, and only for one player.
#[test]
fn overwhelming_splendor() {
    let mut t = duel(
        (&[], &["Overwhelming Splendor"]),
        (&["Prodigal Sorcerer", "Jace Beleren", "Mind Stone"], &[]),
    );
    t.cast_and_resolve(A, "Overwhelming Splendor", &[Target::Player(B)]);
    assert_eq!(t.pt("Prodigal Sorcerer"), (1, 1));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.activations("Jace Beleren").is_empty());
    assert!(t.activations("Prodigal Sorcerer").is_empty());
    let stone = t.on_field("Mind Stone");
    let mana = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == stone);
    assert!(t.options().iter().any(mana) && t.activations("Mind Stone").is_empty());
}

/// The turn it came in, its abilities can be used in the opponent's turn.
#[test]
fn the_wandering_emperor() {
    let name = "The Wandering Emperor";
    let mut t = duel((&[], &[name]), (&["Hill Giant"], &[]));
    t.go_to_turn(2, Step::BeginCombat);
    t.go_to_attackers();
    let defender = Target::Player(A);
    t.submit(Choice::Attack {
        attacker: t.on_field("Hill Giant"),
        defender,
    });
    t.cast(A, name, &[]);
    finish(&mut t);
    t.give_priority(A);
    let exile = t.activations(name).last().unwrap().clone();
    t.submit(exile);
    while !t.has_priority() {
        t.submit(Choice::Target(t.target("Hill Giant")));
    }
    finish(&mut t);
    assert!(!t.lives("Hill Giant") && t.life(A) == 22);
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.activations(name).is_empty());
    t.go_to_turn(4, Step::PrecombatMain);
    t.give_priority(A);
    assert!(t.activations(name).is_empty(), "not in later turns");
}

#[test]
fn teferi_master_of_time() {
    let mut t = duel((&["Teferi, Master of Time"], &[]), (&["Hill Giant"], &[]));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(
        t.activations("Teferi, Master of Time").len(),
        2,
        "+1 and -3 at any time"
    );
}

/// Copies the ability twice, and each copy can have other targets.
#[test]
fn repeated_reverberation() {
    let mut t = duel((&["Chandra Nalaar"], &["Repeated Reverberation"]), (&[], &[]));
    t.cast_and_resolve(A, "Repeated Reverberation", &[]);
    let plus = t.activations("Chandra Nalaar")[0].clone();
    t.submit(plus);
    while !t.has_priority() {
        t.submit(Choice::Target(Target::Player(B)));
    }
    finish(&mut t);
    assert_eq!(t.life(B), 17);
}

// ---- Attacks and blocks ----

#[test]
fn master_warcraft() {
    let mut t = duel(
        (&["Hill Giant", "Craw Wurm"], &[]),
        (&["Grizzly Bears"], &["Master Warcraft"]),
    );
    t.cast(B, "Master Warcraft", &[]);
    t.resolve_all();
    t.go_to_attackers();
    assert_eq!((t.asked_player(), t.player_to_act()), (B, A));
    t.submit(Choice::Attack {
        attacker: t.on_field("Hill Giant"),
        defender: Target::Player(B),
    });
    t.submit(Choice::Done);
    t.go_to_blockers();
    assert_eq!(t.asked_player(), B);
    t.submit(Choice::Done);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 17);
}

/// "You choose which creatures block this combat and how", when it attacks with three others.
#[test]
fn odric_master_tactician() {
    let crew = ["Odric, Master Tactician", "Hill Giant", "Craw Wurm", "Serra Angel"];
    for with_all in [true, false] {
        let mut t = duel((&crew, &[]), (&["Grizzly Bears"], &[]));
        t.to(Step::BeginCombat);
        t.attack(if with_all { &crew } else { &crew[..3] });
        finish(&mut t);
        t.go_to_blockers();
        let who = if with_all { A } else { B };
        assert_eq!((t.asked_player(), t.player_to_act()), (who, B));
    }
}

/// Untaps the attackers that weren't blocked and takes them out of combat.
#[test]
fn melee() {
    let mut t = duel((&["Hill Giant", "Craw Wurm"], &["Melee"]), (&["Grizzly Bears"], &[]));
    t.to(Step::BeginCombat);
    t.cast_and_resolve(A, "Melee", &[]);
    t.attack(&["Hill Giant", "Craw Wurm"]);
    t.go_to_blockers();
    assert_eq!((t.asked_player(), t.player_to_act()), (A, B));
    let blocker = t.on_field("Grizzly Bears");
    t.submit(Choice::Block {
        blocker,
        attacker: t.on_field("Craw Wurm"),
    });
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    finish(&mut t);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20);
    assert!(!t.lives("Grizzly Bears") && !t.object("Hill Giant").tapped && t.object("Craw Wurm").tapped);
}

/// A 15 or more, and you choose the blocks; less, and the chosen creatures have to block.
#[test]
fn berserkers_frenzy() {
    let mut seen = [false; 2];
    for seed in 0..12 {
        let mut t = setup(
            (&["Hill Giant", "Craw Wurm"], &["Berserker's Frenzy"]),
            (&["Grizzly Bears", "Serra Angel"], &[]),
        )
        .start_with(seed);
        t.cast(A, "Berserker's Frenzy", &[]);
        t.resolve();
        let dice = t.log.iter().filter_map(|e| match e {
            Event::DiceRolled { result, .. } => Some(*result),
            _ => None,
        });
        let high = dice.max().unwrap() >= 15;
        while !t.has_priority() {
            let bears = Choice::Object(t.on_field("Grizzly Bears"));
            let c = if t.options().contains(&bears) {
                bears
            } else {
                Choice::Done
            };
            t.submit(c);
        }
        t.to(Step::BeginCombat);
        t.attack(&["Hill Giant"]);
        t.go_to_blockers();
        assert_eq!(t.asked_player(), if high { A } else { B });
        assert_eq!(t.options().contains(&Choice::Done), high, "the Bears must block");
        seen[high as usize] = true;
    }
    assert_eq!(seen, [true; 2]);
}

/// "For each opponent you attacked this turn", and only those.
#[test]
fn players_that_were_attacked() {
    let mut t = setup((&["Hill Giant", "Craw Wurm"], &["Pack Attack"]), (&[], &[]))
        .players(3)
        .start();
    t.to(Step::BeginCombat);
    t.go_to_attackers();
    for (n, p) in [("Hill Giant", B), ("Craw Wurm", C)] {
        t.submit(Choice::Attack {
            attacker: t.on_field(n),
            defender: Target::Player(p),
        });
    }
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, "Pack Attack", &[]);
    assert_eq!(
        (t.pt("Hill Giant"), t.pt("Craw Wurm"), t.hand_size(A)),
        ((5, 3), (8, 4), hand)
    );
}

// ---- Sizes ----

/// It counts the defending player's Forests while it attacks.
#[test]
fn gaeas_liege() {
    let mut t = real(&["Gaea's Liege", "Forest", "Mountain"])
        .field(A, &["Gaea's Liege", "Forest", "Forest", "Mountain"])
        .field(B, &["Forest", "Forest", "Forest", "Mountain"])
        .start();
    assert_eq!(t.pt("Gaea's Liege"), (2, 2));
    t.to(Step::BeginCombat);
    t.attack(&["Gaea's Liege"]);
    assert_eq!(t.pt("Gaea's Liege"), (3, 3));
    t.go_to_turn(3, Step::PrecombatMain);
    let mountains = t.all_on_field("Mountain");
    t.activate(A, "Gaea's Liege", &[Target::Object(mountains[0])]);
    t.resolve();
    assert_eq!(t.pt("Gaea's Liege"), (3, 3), "one more of yours");
}

#[test]
fn two_different_sizes() {
    let mut s = setup_and(
        (&["Yavimaya Kavu", "Hill Giant", "Grizzly Bears", "Llanowar Elves"], &[]),
        (&[], &[]),
        &["Shock", "Craw Wurm", "Mind Stone"],
    );
    s.seat(A).graveyard = ["Shock", "Craw Wurm", "Mind Stone"].map(String::from).to_vec();
    let t = s.start();
    // It is red and green itself.
    assert_eq!(t.pt("Yavimaya Kavu"), (2, 3));
}

/// Every creature that enters this turn is tapped, also with an ability that says so later.
#[test]
fn due_respect() {
    let mut t = duel((&[], &["Due Respect"]), (&["Grizzly Bears"], &["Hill Giant"]));
    t.cast_and_resolve(A, "Due Respect", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Hill Giant", &[]);
    assert!(!t.object("Hill Giant").tapped, "only that turn");
}
