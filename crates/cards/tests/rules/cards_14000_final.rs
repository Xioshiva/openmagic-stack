//! The last cards of popularity rank 14,000 to 20,000, which are written by
//! hand in `tools/cardgen/hand_14000.py`.
use crate::by_hand_more::*;
use crate::by_text_alone::cast_x;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// His power counts three times, for both.
#[test]
fn sulu() {
    for (name, can) in [("Sulu, Heroic Helmsman", true), ("Hill Giant", false)] {
        let t = duel((&["Consulate Dreadnought", name], &[]), (&[], &[]));
        assert_eq!(!t.activations("Consulate Dreadnought").is_empty(), can);
    }
    let mut t = duel((&["Galvanizing Sawship", "Sulu, Heroic Helmsman"], &[]), (&[], &[]));
    t.activate(A, "Galvanizing Sawship", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, "Galvanizing Sawship", "charge"), 6);
}

/// Both have to be exiled, for a Doctor.
#[test]
fn fugitive_of_the_judoon() {
    let s = setup_and(
        (&["Mind Stone"], &["Fugitive of the Judoon"]),
        (&[], &[]),
        &["Arcade Gannon"],
    );
    let mut t = s.start();
    t.cast_and_resolve(A, "Fugitive of the Judoon", &[]);
    answer(&mut t, &[]);
    assert_eq!((t.pt("Human"), t.pt("Alien Rhino")), ((1, 1), (4, 4)));
    assert!(t.now("Human").keywords.iter().any(|k| matches!(k, Keyword::Ward(_))));
    t.go_to_turn(3, Step::PrecombatMain);
    answer(&mut t, &[]);
    assert!(t.lives("Clue"));
    t.go_to_turn(5, Step::PrecombatMain);
    answer(&mut t, &["Yes", "Pay", "Mind Stone", "Human"]);
    assert!(!t.lives("Human") && t.in_exile("Mind Stone") && t.lives("Clue"));
}

/// Once, or twice if it was kicked, for the next small spell.
#[test]
fn sea_gate_stormcaller() {
    for (kicked, left) in [(false, 11), (true, 8)] {
        let mut t = duel(
            (&[], &["Sea Gate Stormcaller", "Lightning Bolt", "Lightning Bolt"]),
            (&[], &[]),
        );
        let id = t.in_hand(A, "Sea Gate Stormcaller");
        t.submit(Choice::Cast(id));
        while !t.has_priority() {
            let extra = t
                .options()
                .iter()
                .find(|c| kicked && matches!(c, Choice::Yes | Choice::Number(1)))
                .cloned();
            let no = t
                .options()
                .iter()
                .find(|c| matches!(c, Choice::No | Choice::AutoPay))
                .cloned();
            t.submit(extra.or(no).unwrap_or_else(|| t.options()[0].clone()));
        }
        t.resolve_all();
        for _ in 0..2 {
            t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
            answer(&mut t, &[]);
        }
        assert_eq!(t.life(B), left);
    }
}

/// Theirs, for you; the others go to their graveyard.
#[test]
fn telemin_performance() {
    let top = ["Shock", "Opt", "Hill Giant"];
    let s = setup_and((&[], &["Telemin Performance"]), (&[], &[]), &top);
    let mut t = s.on_top(B, &top).start();
    t.cast_and_resolve(A, "Telemin Performance", &[Target::Player(B)]);
    assert!(t.in_graveyard(B, "Shock") && t.in_graveyard(B, "Opt"));
    assert_eq!(t.game.controller(t.on_field("Hill Giant")), Some(A));
}

/// Each gets what the other one had.
#[test]
fn serene_master() {
    let mut t = duel((&["Serene Master"], &["Giant Growth"]), (&["Craw Wurm"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Craw Wurm"]);
    t.block(&[("Serene Master", "Craw Wurm")]);
    answer(&mut t, &["Craw Wurm"]);
    assert_eq!((t.pt("Serene Master"), t.pt("Craw Wurm")), ((6, 2), (0, 4)));
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.pt("Serene Master"), t.lives("Craw Wurm")), ((0, 2), false));
}

/// One of the creatures, or two of them.
#[test]
fn gather_the_pack() {
    for (dead, got) in [(1, 1), (2, 2)] {
        let top = ["Hill Giant", "Grizzly Bears", "Craw Wurm", "Sol Ring", "Mind Stone"];
        let mut s = setup_and(
            (&[], &["Gather the Pack"]),
            (&[], &[]),
            &[&top[..], &["Shock"]].concat(),
        );
        s.seat(A).graveyard = vec!["Shock".into(); dead];
        let mut t = s.on_top(A, &top).start();
        t.cast(A, "Gather the Pack", &[]);
        t.resolve();
        while !t.has_priority() {
            let all = offered(&t);
            let at = all
                .iter()
                .position(|o| o.contains("Hill") || o.contains("Bears") || o.contains("Wurm"));
            let c = t.options()[at.unwrap_or(0)].clone();
            t.submit(c);
        }
        assert_eq!(t.hand_size(A), got);
        assert!(t.in_graveyard(A, "Sol Ring"));
    }
}

/// The black card is worth X.
#[test]
fn sickening_shoal() {
    let mut t = duel((&[], &["Sickening Shoal", "Gurmag Angler"]), (&["Craw Wurm"], &[]));
    let ways = t.ways("Sickening Shoal");
    assert!(ways.len() == 2, "{ways:?}");
    let wurm = t.target("Craw Wurm");
    let id = t.in_hand(A, "Sickening Shoal");
    let other = |c: &&Choice| matches!(c, Choice::CastAs { object, .. } if *object == id);
    let c = t.options().iter().find(other).unwrap().clone();
    t.submit(c);
    assert_eq!(t.options(), [Choice::Number(7)]);
    t.submit(Choice::Number(7));
    t.submit(Choice::Target(wurm));
    choose(&mut t, "Gurmag Angler");
    t.resolve_all();
    assert!(!t.lives("Craw Wurm") && t.in_exile("Gurmag Angler"));
}

/// Once each turn, for any number of Humans.
#[test]
fn cloaked_cadet() {
    let mut t = duel(
        (
            &["Cloaked Cadet", "Elite Vanguard", "Grizzly Bears"],
            &["Ajani's Welcome", "Increasing Savagery"],
        ),
        (&[], &[]),
    );
    let hand = t.hand_size(A);
    let vanguard = t.target("Elite Vanguard");
    t.cast_and_resolve(A, "Increasing Savagery", &[vanguard]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand);
}

/// A copy of it, for its mana cost.
#[test]
fn nashi() {
    let mut s = setup_and(
        (&["Nashi, Moon's Legacy"], &[]),
        (&[], &[]),
        &["Yargle, Glutton of Urborg", "Hill Giant"],
    );
    s.seat(A).graveyard = vec!["Yargle, Glutton of Urborg".into(), "Hill Giant".into()];
    let mut t = s.start();
    t.attack(&["Nashi, Moon's Legacy"]);
    let all = offered(&t);
    assert!(!all.iter().any(|o| o.contains("Hill Giant")), "{all:?}");
    answer(&mut t, &["Cast Yargle", "Yargle", "Pay"]);
    assert!(t.in_exile("Yargle, Glutton of Urborg") && t.lives("Yargle, Glutton of Urborg"));
}

/// The token is a card's double, which grows.
#[test]
fn ral_and_the_implicit_maze() {
    let s = setup_and(
        (&[], &["Ral and the Implicit Maze", "Shock", "Opt", "Opt"]),
        (&["Grizzly Bears"], &[]),
        &["Spellgorger Weird"],
    );
    let mut t = s.start();
    t.cast_and_resolve(A, "Ral and the Implicit Maze", &[]);
    answer(&mut t, &[]);
    assert!(!t.lives("Grizzly Bears"));
    t.go_to_turn(3, Step::PrecombatMain);
    answer(&mut t, &["Yes", "Shock"]);
    assert_eq!(t.game.exile().len(), 2);
    t.go_to_turn(5, Step::PrecombatMain);
    answer(&mut t, &[]);
    assert_eq!(t.pt("Spellgorger Weird"), (2, 2));
    t.cast(A, "Opt", &[]);
    answer(&mut t, &[]);
    assert_eq!(t.pt("Spellgorger Weird"), (3, 3));
}

/// From both places, and once.
#[test]
fn firemane_angel() {
    for dead in [false, true] {
        let field: &[&str] = if dead { &[] } else { &["Firemane Angel"] };
        let mut s = setup_and((field, &[]), (&[], &[]), &["Firemane Angel"]);
        if dead {
            s.seat(A).graveyard = vec!["Firemane Angel".into()];
        }
        let mut t = s.start();
        t.go_to_turn(3, Step::Upkeep);
        answer(&mut t, &["Yes"]);
        assert_eq!(t.life(A), 21);
    }
}

/// What they blocked stays tapped.
#[test]
fn triton_tactics() {
    let mut t = duel(
        (&["Wall of Stone"], &["Triton Tactics"]),
        (&["Hill Giant", "Grizzly Bears"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant", "Grizzly Bears"]);
    t.block(&[("Wall of Stone", "Hill Giant")]);
    t.give_priority(A);
    let wall = t.target("Wall of Stone");
    t.cast(A, "Triton Tactics", &[wall]);
    answer(&mut t, &[]);
    assert_eq!(t.pt("Wall of Stone"), (0, 11));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(
        (t.object("Hill Giant").tapped, t.object("Grizzly Bears").tapped),
        (true, false)
    );
}

/// One of each size, if there are both.
#[test]
fn distended_mindbender() {
    let mut t = duel(
        (&[], &["Distended Mindbender"]),
        (&[], &["Opt", "Craw Wurm", "Forest", "Shock"]),
    );
    t.cast(A, "Distended Mindbender", &[Target::Player(B)]);
    answer(&mut t, &["Shock", "Craw Wurm"]);
    assert!(t.in_graveyard(B, "Shock") && t.in_graveyard(B, "Craw Wurm"));
    assert!(t.holds(B, "Opt") && t.holds(B, "Forest"));
}

/// Theirs, at you: you point it somewhere else, once.
#[test]
fn emissary_of_grudges() {
    let mut t = duel((&[], &["Emissary of Grudges"]), (&["Hill Giant"], &["Shock", "Shock"]));
    t.cast_and_resolve(A, "Emissary of Grudges", &[]);
    answer(&mut t, &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.give_priority(A);
    let c = t.activations("Emissary of Grudges")[0].clone();
    t.submit(c);
    t.whatever();
    let giant = t.target("Hill Giant");
    t.pass();
    t.pass();
    while !t.has_priority() {
        let c = [Choice::Target(giant)].into_iter().find(|c| t.options().contains(c));
        t.submit(c.unwrap_or_else(|| t.options()[0].clone()));
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.object("Hill Giant").damage), (20, 2));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.give_priority(A);
    assert!(t.activations("Emissary of Grudges").is_empty());
}

/// Each of them pays its controller.
#[test]
fn seeds_of_innocence() {
    let mut t = duel(
        (&["Mind Stone", "Darksteel Ingot"], &["Seeds of Innocence"]),
        (&["Sol Ring", "Nevinyrral's Disk", "Memnite"], &[]),
    );
    t.cast_and_resolve(A, "Seeds of Innocence", &[]);
    assert!(!t.lives("Mind Stone") && t.lives("Darksteel Ingot") && !t.lives("Sol Ring"));
    assert_eq!((t.life(A), t.life(B)), (25, 25));
}

/// Two for each full graveyard.
#[test]
fn masters_councillors() {
    let mut s = setup_and((&["Master's Councillors"], &[]), (&[], &[]), &["Opt"]);
    s.seat(A).graveyard = vec!["Opt".into(); 7];
    s.seat(B).graveyard = vec!["Opt".into(); 6];
    let t = s.start();
    assert_eq!(t.pt("Master's Councillors"), (3, 3));
}

/// Cheaper for what is in the graveyard.
#[test]
fn fugitive_codebreaker() {
    for (dead, price) in [(0, 6), (3, 3), (7, 1)] {
        let mut s = setup_and((&[], &["Fugitive Codebreaker"]), (&[], &[]), &["Shock"]);
        s.seat(A).graveyard = vec!["Shock".into(); dead];
        let mut t = s.start();
        let (face, by) = t
            .ways("Fugitive Codebreaker")
            .into_iter()
            .find(|w| w.1.contains("disguise"))
            .unwrap();
        t.cast_by(A, &face, &by);
        t.whatever();
        t.resolve_all();
        let turns = |c: &&Choice| {
            matches!(
                c,
                Choice::Special {
                    action: SpecialAction::TurnFaceUp,
                    ..
                }
            )
        };
        let c = t.options().iter().find(turns).unwrap().clone();
        let tapped = |t: &Table| {
            t.game
                .battlefield()
                .iter()
                .filter(|id| t.game.object(**id).unwrap().tapped)
                .count()
        };
        let before = tapped(&t);
        t.submit(c);
        t.whatever();
        assert_eq!(tapped(&t) - before, price);
        answer(&mut t, &[]);
        assert_eq!(t.hand_size(A), 3);
    }
}

/// What gave its body away comes back in its place.
#[test]
fn the_master_formed_anew() {
    let mut t = duel((&["Hill Giant"], &["The Master, Formed Anew"]), (&[], &[]));
    t.cast(A, "The Master, Formed Anew", &[]);
    answer(&mut t, &["Yes", "Hill Giant", "copy"]);
    assert!(t.in_exile("Hill Giant") && t.lives("Hill Giant") && !t.lives("The Master, Formed Anew"));
}

/// Both of them, for each blocker.
#[test]
fn dead_iron_sledge() {
    let mut t = duel(
        (&["Dead-Iron Sledge", "Grizzly Bears"], &[]),
        (&["Craw Wurm", "Hill Giant"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Dead-Iron Sledge", &[bears]);
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.block(&[("Craw Wurm", "Grizzly Bears")]);
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears") && !t.lives("Craw Wurm") && t.lives("Hill Giant"));
}

/// Any card of their library.
#[test]
fn rootwater_thief() {
    let s = setup_and((&["Rootwater Thief"], &[]), (&[], &[]), &["Craw Wurm"]);
    let mut t = s.on_top(B, &["Craw Wurm"]).start();
    t.attack(&["Rootwater Thief"]);
    t.until(|t| t.game.step() == Step::CombatDamage);
    answer(&mut t, &["Craw Wurm", "Pay", "Yes"]);
    assert!(t.in_exile("Craw Wurm"));
}

/// The fourth time is too much.
#[test]
fn dragon_whelp() {
    for (times, lives) in [(3, true), (4, false)] {
        let mut t = duel((&["Dragon Whelp"], &[]), (&[], &[]));
        for _ in 0..times {
            t.activate(A, "Dragon Whelp", &[]);
            t.resolve_all();
        }
        assert_eq!(t.pt("Dragon Whelp"), (2 + times, 3));
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.lives("Dragon Whelp"), lives);
    }
}

/// A Dragon in hand or on the battlefield.
#[test]
fn dragons_disciple() {
    for (field, hand, n) in [
        (&["Shivan Dragon"][..], "Opt", 1),
        (&[], "Shivan Dragon", 1),
        (&[], "Opt", 0),
    ] {
        let mut t = duel((field, &["Dragon's Disciple", hand]), (&[], &[]));
        t.cast(A, "Dragon's Disciple", &[]);
        answer(&mut t, &["Reveal", "Pay", "Yes"]);
        assert_eq!(counters(&t, "Dragon's Disciple", "+1/+1"), n);
    }
}

/// All Deserts are Islands for a while.
#[test]
fn vision_charm() {
    let mut t = duel(
        (&[], &["Vision Charm", "Vision Charm"]),
        (&["Desert", "Mind Stone"], &[]),
    );
    let c = pick_mode(&mut t, "Vision Charm", 1);
    assert!(c);
    answer(&mut t, &["Desert", "Island"]);
    assert!(t.now("Desert").is_a("Island") && !t.now("Desert").is_a("Desert"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.now("Desert").is_a("Desert"));
}

fn pick_mode(t: &mut Table, name: &str, n: usize) -> bool {
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    let mut found = false;
    while !t.has_priority() {
        let c = t
            .options()
            .iter()
            .find(|c| !found && matches!(c, Choice::Mode(m) if *m == n))
            .cloned();
        found |= c.is_some();
        let done = t.options().iter().find(|c| **c == Choice::Done).cloned();
        t.submit(c.or(done).unwrap_or_else(|| t.options()[0].clone()));
    }
    found
}

/// The second time it also has to attack, when its controller's turn comes.
#[test]
fn sizzling_soloist() {
    let mut t = duel(
        (&["Sizzling Soloist"], &["Memnite", "Ornithopter"]),
        (&["Hill Giant"], &[]),
    );
    let giant = t.target("Hill Giant");
    for name in ["Memnite", "Ornithopter"] {
        t.cast(A, name, &[]);
        t.resolve();
        t.submit(Choice::Target(giant));
        t.resolve_all();
    }
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done), "{:?}", offered(&t));
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    t.go_to_turn(4, Step::PrecombatMain);
    t.go_to_attackers();
    assert!(t.options().contains(&Choice::Done));
}

/// As many as it has counters, all come back together.
#[test]
fn quarantine_field() {
    let mut t = duel(
        (&[], &["Quarantine Field", "Naturalize"]),
        (&["Hill Giant", "Craw Wurm", "Grizzly Bears"], &[]),
    );
    cast_x(&mut t, "Quarantine Field", 2, &[]);
    answer(&mut t, &["Hill Giant", "Craw Wurm"]);
    assert!(t.in_exile("Hill Giant") && t.in_exile("Craw Wurm") && t.lives("Grizzly Bears"));
    let it = t.target("Quarantine Field");
    t.cast_and_resolve(A, "Naturalize", &[it]);
    assert!(t.lives("Hill Giant") && t.lives("Craw Wurm"));
}

/// Their graveyard for their spell.
#[test]
fn grip_of_amnesia() {
    for pays in [true, false] {
        let mut s = setup_and((&[], &["Grip of Amnesia"]), (&[], &["Shock"]), &["Opt"]);
        s.seat(B).graveyard = vec!["Opt".into(), "Opt".into()];
        let mut t = s.start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Shock", &[Target::Player(A)]);
        t.give_priority(A);
        let shock = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Grip of Amnesia", &[shock]);
        t.resolve();
        finish(&mut t, pays);
        t.resolve_all();
        assert_eq!(t.life(A), if pays { 18 } else { 20 });
        assert_eq!(t.game.exile().len(), if pays { 2 } else { 0 });
    }
}

/// A new hand, for the same number of cards, any time a mulligan is possible.
#[test]
fn serum_powder() {
    let names = ["Serum Powder", "Hill Giant", "Opt"];
    let deck = vec![("Serum Powder".to_string(), 30), ("Hill Giant".to_string(), 30)];
    let db = real(&names).db();
    let mut game = Game::new(db, GameConfig::default(), &[deck.clone(), deck], 3).unwrap();
    let powder = |g: &Game| {
        g.decision()
            .unwrap()
            .options
            .iter()
            .position(|c| matches!(c, Choice::Special { .. }))
    };
    while powder(&game).is_none() {
        game.choose(1).unwrap();
    }
    let player = game.decision().unwrap().player;
    let before = game.player(player).hand.clone();
    game.choose(powder(&game).unwrap()).unwrap();
    let after = &game.player(player).hand;
    assert!(after.len() == before.len() && game.exile().len() == before.len());
    assert!(after.iter().all(|c| !before.contains(c)));
    assert_eq!(game.decision().unwrap().player, player);
}

/// The one who reveals the greatest card may change the targets.
#[test]
fn psychic_battle() {
    for (theirs, changed) in [("Craw Wurm", true), ("Opt", false)] {
        let s = setup_and(
            (&["Psychic Battle"], &["Shock"]),
            (&["Hill Giant"], &[]),
            &["Opt", theirs],
        );
        let mut t = s.on_top(A, &["Opt"]).on_top(B, &[theirs]).start();
        t.cast(A, "Shock", &[Target::Player(B)]);
        t.resolve();
        if changed {
            assert_eq!(t.asked_player(), B);
            t.yes();
            choose(&mut t, "Hill Giant");
        }
        // It is not about what Psychic Battle itself changes.
        assert_eq!((t.has_priority(), t.game.stack().len()), (true, 1));
        t.resolve_all();
        assert_eq!(t.life(B), if changed { 20 } else { 18 });
    }
}

/// It comes back with the same targets when nobody remembers it.
#[test]
fn ertais_meddling() {
    let mut t = duel((&[], &["Ertai's Meddling"]), (&[], &["Lava Spike", "Hill Giant"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Lava Spike", &[Target::Player(A)]);
    t.give_priority(A);
    let spike = Target::Object(t.game.stack()[0].id);
    cast_x(&mut t, "Ertai's Meddling", 2, &[spike]);
    t.resolve_all();
    assert!(t.in_exile("Lava Spike") && t.life(A) == 20);
    t.go_to_turn(4, Step::PrecombatMain);
    answer(&mut t, &[]);
    assert!(t.in_exile("Lava Spike") && t.life(A) == 20);
    t.go_to_turn(6, Step::PrecombatMain);
    answer(&mut t, &[]);
    assert!(t.in_graveyard(B, "Lava Spike") && t.life(A) == 17);
    t.go_to_turn(8, Step::PrecombatMain);
    assert_eq!(t.life(A), 17);
}

/// Lands come back tapped, all at the same time.
#[test]
fn silver_surfer() {
    let mut t = duel(
        (&["Hill Giant", "Desert"], &["Silver Surfer, Cosmic Voyager"]),
        (&[], &[]),
    );
    t.cast(A, "Silver Surfer, Cosmic Voyager", &[]);
    t.resolve();
    for name in ["Hill Giant", "Desert"] {
        let it = t.target(name);
        t.submit(Choice::Target(it));
    }
    answer(&mut t, &[]);
    assert!(t.in_exile("Hill Giant") && t.in_exile("Desert"));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(
        (t.object("Hill Giant").tapped, t.object("Desert").tapped),
        (false, true)
    );
}

/// As many of the same kind, and only for their own creatures.
#[test]
fn bold_plagiarist() {
    let mut t = duel(
        (&["Bold Plagiarist"], &[]),
        (&["Hill Giant"], &["Increasing Savagery", "Shock"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let giant = t.target("Hill Giant");
    t.cast(B, "Increasing Savagery", &[giant]);
    answer(&mut t, &[]);
    assert_eq!(counters(&t, "Bold Plagiarist", "+1/+1"), 5);
}

/// You choose the card, and everything about it.
#[test]
fn word_of_command() {
    let mut t = duel(
        (&["Hill Giant"], &["Word of Command"]),
        (&["Mind Stone"], &["Lightning Bolt", "Opt"]),
    );
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    t.cast(A, "Word of Command", &[Target::Player(B)]);
    t.resolve();
    // First they see the cards.
    t.submit(Choice::Done);
    choose(&mut t, "Lightning Bolt");
    // There is no way not to.
    while !t.has_priority() {
        assert_eq!(t.asked_player(), A);
        assert!(!t.options().contains(&Choice::No));
        assert!(
            !offered(&t).iter().any(|o| o.contains("Mind Stone")),
            "{:?}",
            offered(&t)
        );
        let c = [Choice::Target(Target::Player(B)), Choice::AutoPay];
        let c = c.into_iter().find(|c| t.options().contains(c));
        t.submit(c.unwrap_or_else(|| t.options()[0].clone()));
    }
    assert!(t.in_graveyard(A, "Word of Command") && t.game.stack().len() == 1);
    // They are on their own again.
    t.give_priority(B);
    assert_eq!(t.asked_player(), B);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 17));
}

/// Everybody decides first (rule 101.4), and then it happens to all who didn't
/// pay at the same time.
#[test]
fn each_of_them_unless_they_pay() {
    let s = setup((&["Bellowing Mauler", "Blood Artist"], &[]), (&["Hill Giant"], &[]));
    let mut t = s.players(3).start();
    t.go_to_turn(1, Step::End);
    t.resolve();
    // The Mauler, the Giant, and nothing.
    t.yes();
    choose(&mut t, "Bellowing Mauler");
    assert!(t.lives("Bellowing Mauler") && t.asked_player() == B);
    t.yes();
    choose(&mut t, "Hill Giant");
    assert!(t.lives("Bellowing Mauler") && mine(&t, B, "Hill Giant") == 1);
    assert_eq!(t.asked_player(), C);
    t.no();
    assert!(!t.lives("Bellowing Mauler") && t.lives("Blood Artist"));
    assert_eq!((mine(&t, B, "Hill Giant"), mine(&t, C, "Hill Giant")), (0, 1));
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20, 20, 16));
    let mut t = setup((&[], &["Torment of Hailfire"]), (&["Memnite"], &["Shock"]))
        .players(3)
        .start();
    cast_x(&mut t, "Torment of Hailfire", 2, &[]);
    answer(&mut t, &["Yes", "Memnite", "Shock"]);
    assert!(!t.lives("Memnite") && t.in_graveyard(B, "Shock") && t.in_graveyard(C, "Shock"));
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20, 20, 20));
}

/// A Warrior gets more.
#[test]
fn relic_axe() {
    for (name, pt) in [
        ("Grizzly Bears", (3, 3)),
        ("Jackal Familiar", (3, 3)),
        ("Bloodrage Brawler", (6, 4)),
    ] {
        let mut t = duel((&[name], &["Relic Axe"]), (&[], &[]));
        t.cast(A, "Relic Axe", &[]);
        answer(&mut t, &[name]);
        assert_eq!(t.pt(name), pt, "{name}");
    }
}
