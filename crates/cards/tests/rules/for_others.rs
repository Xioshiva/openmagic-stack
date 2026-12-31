//! Deciding or paying for somebody else, spells that come back every turn, and
//! companions, with real cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Who has to decide, and whose decision it is.
fn asked(t: &Table) -> (PlayerId, PlayerId) {
    (t.asked_player(), t.player_to_act())
}
fn answer(t: &mut Table, name: &str) {
    let is = |c: &&Choice| match c {
        Choice::Object(id) | Choice::Cast(id) => t.game.name(*id) == name,
        _ => false,
    };
    let c = t
        .options()
        .iter()
        .find(is)
        .unwrap_or_else(|| panic!("{name}: {:?}", t.options()));
    t.submit(c.clone());
}

/// The whole next turn of the other player, and not longer.
#[test]
fn mindslaver() {
    let mut t = duel((&["Mindslaver"], &[]), (&[], &["Lightning Bolt"]));
    t.activate(A, "Mindslaver", &[Target::Player(B)]);
    t.resolve_all();
    assert!(!t.lives("Mindslaver"));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(asked(&t), (A, B));
    assert_eq!(t.game.view(A).looking_at.len(), 2, "the hand of B");
    // B shoots themselves.
    t.cast_and_resolve(B, "Lightning Bolt", &[Target::Player(B)]);
    assert_eq!(t.life(B), 17);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(asked(&t), (B, B));
}

/// One turn of somebody else, and then they get one for themselves.
#[test]
fn emrakul_the_promised_end() {
    let mut s = setup_and(
        (&[], &["Emrakul, the Promised End"]),
        (&[], &[]),
        &["Shock", "Craw Wurm", "Sol Ring"],
    );
    s.seat(A).graveyard = ["Shock", "Craw Wurm", "Sol Ring"].map(String::from).to_vec();
    let mut t = s.start();
    t.cast(A, "Emrakul, the Promised End", &[Target::Player(B)]);
    let tapped = |t: &Table| {
        let all = t.game.battlefield().iter();
        all.filter(|id| t.game.object(**id).unwrap().tapped).count()
    };
    assert_eq!(tapped(&t), 10, "three card types in the graveyard");
    t.resolve_all();
    assert_eq!((t.pt("Emrakul, the Promised End"), t.life(B)), ((13, 13), 20));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(asked(&t), (A, B));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(asked(&t), (B, B), "the extra turn is their own");
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(asked(&t), (A, A));
}

/// A takes the best card of B's library and casts it.
#[test]
fn opposition_agent() {
    let others = ["Craw Wurm", "Grizzly Bears"];
    let s = setup_and((&["Opposition Agent"], &[]), (&[], &["Demonic Tutor"]), &others);
    let mut t = s.on_top(B, &["Grizzly Bears", "Craw Wurm"]).start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Demonic Tutor", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), asked(&t)), ("search", (A, B)));
    answer(&mut t, "Craw Wurm");
    assert_eq!(asked(&t), (B, B));
    assert!(t.in_exile("Craw Wurm") && !t.holds(B, "Craw Wurm"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_by(A, "Craw Wurm", "");
    t.resolve_all();
    assert_eq!(t.now("Craw Wurm").controller, A);
}

/// Assist: the opponent may pay for it, too.
#[test]
fn magma_hellion() {
    let cards = ["Magma Hellion", "Mountain", "Swamp"];
    let mut t = real(&cards)
        .players(3)
        .field(A, &["Mountain"; 3])
        .field(B, &["Swamp"; 8])
        .hand(A, &["Magma Hellion"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Magma Hellion")));
    assert_eq!(t.options(), [Choice::Done, Choice::Target(Target::Player(B))]);
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!((t.asked().as_str(), asked(&t)), ("assist", (B, B)));
    t.submit(Choice::Number(4));
    t.submit(Choice::AutoPay);
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert!(t.lives("Magma Hellion"));
    let left = t.all_on_field("Swamp").into_iter();
    assert_eq!(left.filter(|id| !t.game.object(*id).unwrap().tapped).count(), 4);
}

/// Epic: the copy digs again, and its damage is about the card that it finds.
#[test]
fn undying_flames() {
    let mut s = setup_and(
        (&[], &["Undying Flames", "Shock"]),
        (&[], &[]),
        &["Craw Wurm", "Grizzly Bears"],
    );
    let top = ["Forest", "Craw Wurm", "Forest", "Forest", "Grizzly Bears"];
    s.seat(A).library = [&top[..], &["Forest"; 6]]
        .concat()
        .iter()
        .map(|n| n.to_string())
        .collect();
    let mut t = s.start();
    t.cast_and_resolve(A, "Undying Flames", &[Target::Player(B)]);
    assert_eq!(t.life(B), 20 - 6);
    t.give_priority(A);
    assert!(!t.castable("Shock"));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert_eq!(t.asked(), "new_target");
    t.submit(Choice::Target(Target::Player(A)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20 - 2, 20 - 6));
    assert!(!t.castable("Shock"));
}

/// Paradigm: another one every turn, for free.
#[test]
fn decorum_dissertation() {
    let mut t = duel((&[], &["Decorum Dissertation"]), (&[], &[]));
    t.cast_and_resolve(A, "Decorum Dissertation", &[Target::Player(B)]);
    assert_eq!((t.life(B), t.in_exile("Decorum Dissertation")), (18, true));
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let before = t.life(A);
        t.resolve();
        assert_eq!(t.asked(), "may_cast");
        t.submit(t.options()[0].clone());
        t.submit(Choice::Target(Target::Player(A)));
        t.resolve_all();
        assert_eq!(t.life(A), before - 2);
    }
    assert!(t.in_exile("Decorum Dissertation"));
}

/// Cards are exiled until 20 mana worth of them are there. Lands count nothing.
#[test]
fn tashas_hideous_laughter() {
    let mut s = setup_and((&[], &["Tasha's Hideous Laughter"]), (&[], &[]), &["Craw Wurm"]);
    let deck = [
        "Craw Wurm",
        "Forest",
        "Craw Wurm",
        "Craw Wurm",
        "Forest",
        "Craw Wurm",
        "Forest",
        "Craw Wurm",
    ];
    s.seat(B).library = deck.map(String::from).to_vec();
    let mut t = s.start();
    t.cast_and_resolve(A, "Tasha's Hideous Laughter", &[]);
    assert_eq!(t.game.view(A).exile.len(), 6, "four Wurms and two Forests");
}

/// Everything comes back at the end of the turn, for its owner.
#[test]
fn yorion() {
    let mut t = duel(
        (&["Craw Wurm", "Sol Ring"], &["Yorion, Sky Nomad"]),
        (&["Grizzly Bears"], &[]),
    );
    t.cast(A, "Yorion, Sky Nomad", &[]);
    t.until(|t| t.asked() == "pick");
    answer(&mut t, "Craw Wurm");
    answer(&mut t, "Sol Ring");
    t.whatever();
    assert!(!t.lives("Craw Wurm") && !t.lives("Sol Ring"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.lives("Craw Wurm") && t.lives("Sol Ring"));
}

/// "Your team controls" is "you control" as long as there are no teams.
#[test]
fn pir_imaginative_rascal() {
    let hand = ["Battlegrowth"];
    let mut t = duel((&["Pir, Imaginative Rascal"], &hand), (&["Grizzly Bears"], &hand));
    let (pir, bears) = (t.target("Pir, Imaginative Rascal"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Battlegrowth", &[pir]);
    t.cast_and_resolve(B, "Battlegrowth", &[bears]);
    assert_eq!(counters(&t, "Pir, Imaginative Rascal", "+1/+1"), 2);
    assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), 1);
}

/// Which of the ten fit to a deck. Basic lands have a mana ability.
#[test]
fn companions() {
    let all = [
        "Gyruda, Doom of Depths",
        "Kaheera, the Orphanguard",
        "Keruga, the Macrosage",
        "Lurrus of the Dream-Den",
        "Lutri, the Spellchaser",
        "Obosh, the Preypiercer",
        "Umori, the Collector",
        "Yorion, Sky Nomad",
        "Zirda, the Dawnwaker",
    ];
    let fit = |deck: &[(&str, u32)]| -> Vec<String> {
        let names: Vec<&str> = deck.iter().map(|c| c.0).chain(all).collect();
        let list = |all: Vec<(&str, u32)>| all.into_iter().map(|(n, c)| (n.to_string(), c)).collect();
        let seat = |side: &[&str]| SeatCards {
            deck: list(deck.to_vec()),
            sideboard: list(side.iter().map(|n| (*n, 1)).collect()),
            ..SeatCards::default()
        };
        let config = GameConfig {
            first_player: Some(A),
            ..GameConfig::default()
        };
        let game = Game::with_seats(real(&names).db(), config, &[seat(&all), seat(&[])], 1).unwrap();
        let options = &game.decision().unwrap().options;
        let shown = options.iter().filter_map(|c| match c {
            Choice::Object(id) => Some(game.name(*id).split([',', ' ']).next().unwrap().to_string()),
            _ => None,
        });
        shown.collect()
    };
    let bears = fit(&[("Forest", 30), ("Grizzly Bears", 4)]);
    assert_eq!(bears, ["Gyruda", "Lurrus", "Umori"]);
    let mixed = fit(&[("Forest", 77), ("Craw Wurm", 1), ("Shock", 1), ("Llanowar Elves", 1)]);
    assert_eq!(mixed, ["Lutri", "Yorion"]);
    let elves = fit(&[("Forest", 30), ("Llanowar Elves", 4), ("Shock", 4)]);
    assert_eq!(elves, ["Lurrus", "Obosh", "Zirda"]);
    let wurms = fit(&[("Forest", 30), ("Craw Wurm", 2)]);
    assert_eq!(wurms, ["Gyruda", "Keruga", "Umori"]);
    assert_eq!(fit(&[("Forest", 40)]).len(), 8, "all but Yorion");
}
