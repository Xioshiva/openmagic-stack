//! Cards for playing for ante, and the rules for it (rule 407).

use crate::real::*;
use crate::table::*;
use rules_core::*;

const YOU: Target = Target::Player(B);

fn stakes(t: &Table, p: PlayerId) -> Vec<String> {
    let all = &t.game.players()[p.0 as usize].ante;
    all.iter().map(|id| t.game.name(*id)).collect()
}

fn owner(t: &Table, name: &str) -> PlayerId {
    let id = t.target(name).object().unwrap();
    t.game.object(id).unwrap().owner
}

/// Everybody puts one card at stake before drawing, and the winner gets them
/// all. Without ante the cards that are about it are removed.
#[test]
fn a_game_for_ante() {
    let deck = vec![("Forest".to_string(), 50), ("Contract from Below".to_string(), 10)];
    let db = setup_and((&[], &[]), (&[], &[]), &["Contract from Below"]).db();
    let new = |ante| {
        let config = GameConfig {
            ante,
            ..GameConfig::default()
        };
        Game::new(db.clone(), config, &[deck.clone(), deck.clone()], 7).unwrap()
    };
    let g = new(false);
    assert!(g.players().iter().all(|p| p.ante.is_empty() && p.library.len() == 43));
    let mut g = new(true);
    assert!(g.players().iter().all(|p| p.ante.len() == 1 && p.library.len() == 52));
    assert_eq!(g.view(A).players[1].ante.len(), 1);
    let events = g.concede(B).unwrap();
    let won = |e: &&Event| matches!(e, Event::OwnerChanged { to, .. } if *to == A);
    assert_eq!(events.iter().filter(won).count(), 1);
    assert_eq!((g.players()[0].ante.len(), g.players()[1].ante.len()), (2, 0));
}

#[test]
fn putting_cards_at_stake() {
    let hand = ["Contract from Below", "Demonic Attorney", "Rebirth", "Shock"];
    let others = ["Shivan Dragon", "Serra Angel", "Craw Wurm"];
    let mut s = setup_and((&["Jeweled Bird"], &hand), (&[], &[]), &others);
    s.seat(A).library = ["Shivan Dragon", "Plains"].map(Into::into).to_vec();
    s.seat(B).library = ["Serra Angel", "Craw Wurm"].map(Into::into).to_vec();
    let mut s = s.library_size(A, 20);
    s.seat(B).life = Some(5);
    let mut t = s.start();
    t.cast_and_resolve(A, "Demonic Attorney", &[]);
    assert_eq!(
        (stakes(&t, A).len(), stakes(&t, B)),
        (1, vec!["Serra Angel".to_string()])
    );
    t.cast(A, "Rebirth", &[]);
    t.resolve();
    t.submit(Choice::No);
    t.submit(Choice::Yes);
    assert_eq!((t.life(A), t.life(B), stakes(&t, B).len()), (20, 20, 2));
    t.cast_and_resolve(A, "Contract from Below", &[]);
    assert!(t.in_graveyard(A, "Shock") && stakes(&t, A).len() == 2);
    assert_eq!(t.game.players()[0].hand.len(), 7);
    // The bird is enough for both of them.
    t.activate(A, "Jeweled Bird", &[]);
    t.resolve();
    assert_eq!(stakes(&t, A), ["Jeweled Bird"]);
    assert_eq!(t.game.players()[0].hand.len(), 8);
}

#[test]
fn darkpact() {
    let mut s = setup_and((&[], &["Darkpact"]), (&[], &[]), &["Craw Wurm", "Serra Angel"]).on_top(A, &["Craw Wurm"]);
    s.seat(B).ante = vec!["Serra Angel".into()];
    let mut t = s.start();
    let angel = Target::Object(t.game.players()[1].ante[0]);
    t.cast_and_resolve(A, "Darkpact", &[angel]);
    assert_eq!((stakes(&t, A), stakes(&t, B)), (vec!["Craw Wurm".to_string()], vec![]));
    let top = *t.game.players()[0].library.last().unwrap();
    assert!(t.game.name(top).starts_with("Serra Angel") && t.game.object(top).unwrap().owner == A);
}

/// It is theirs for good, unless they pay.
#[test]
fn bronze_tablet() {
    for pays in [true, false] {
        let s = setup((&["Bronze Tablet"], &[]), (&["Serra Angel"], &[]));
        let mut t = s.library_size(A, 9).library_size(B, 9).start();
        t.go_to_turn(3, Step::PrecombatMain);
        let angel = t.target("Serra Angel");
        t.activate(A, "Bronze Tablet", &[angel]);
        t.resolve();
        t.submit(if pays { Choice::Yes } else { Choice::No });
        t.whatever();
        assert_eq!(t.life(B), if pays { 10 } else { 20 });
        assert_eq!(t.in_graveyard(A, "Bronze Tablet"), pays);
        let of = |p| {
            let all = t
                .game
                .exile()
                .iter()
                .filter(|id| t.game.object(**id).unwrap().owner == p);
            all.map(|id| t.game.name(*id)).collect::<Vec<_>>()
        };
        match pays {
            true => assert_eq!((of(A), of(B)), (vec![], vec!["Serra Angel".to_string()])),
            false => assert_eq!(
                (of(A), of(B)),
                (vec!["Serra Angel".to_string()], vec!["Bronze Tablet".to_string()])
            ),
        }
    }
}

#[test]
fn tempest_efreet() {
    let mut t = duel((&["Tempest Efreet"], &[]), (&[], &["Serra Angel"]));
    t.activate(A, "Tempest Efreet", &[YOU]);
    t.resolve();
    t.submit(Choice::No);
    t.whatever();
    assert!(t.holds(A, "Serra Angel") && t.game.players()[1].hand.is_empty());
    assert!(t.in_graveyard(B, "Tempest Efreet") && !t.in_graveyard(A, "Tempest Efreet"));
    let angel = t.in_hand(A, "Serra Angel");
    assert_eq!(t.game.object(angel).unwrap().owner, A);
}

#[test]
fn timmerian_fiends() {
    for antes in [true, false] {
        let mut s = setup((&["Timmerian Fiends"], &[]), (&["Howling Mine"], &[]));
        s.seat(B).library = vec!["Plains".into()];
        let mut t = s.start();
        let mine = t.target("Howling Mine");
        t.activate(A, "Timmerian Fiends", &[mine]);
        t.resolve();
        t.submit(if antes { Choice::Yes } else { Choice::No });
        t.whatever();
        assert_eq!(stakes(&t, B).len(), antes as usize);
        assert_eq!(t.in_graveyard(A, "Howling Mine"), !antes);
        assert_eq!(t.in_graveyard(B, "Timmerian Fiends"), !antes);
        assert!(!antes || owner(&t, "Howling Mine") == B);
    }
}

/// Without a card in the library there is nothing to put at stake.
#[test]
fn amulet_of_quoz() {
    let mut s = setup((&["Amulet of Quoz"], &[]), (&[], &[]));
    s.seat(B).library = vec!["Plains".into()];
    let mut t = s.library_size(A, 9).start();
    assert!(t.activations("Amulet of Quoz").is_empty());
    t.go_to_turn(3, Step::Upkeep);
    t.activate(A, "Amulet of Quoz", &[YOU]);
    while t.game.result().is_none() {
        t.submit(t.options()[0].clone());
    }
    assert!(matches!(t.game.result(), Some(GameResult::Won(_))));
}
