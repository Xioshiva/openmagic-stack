//! A game within a game (rule 730).

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn starts(t: &mut Table) {
    t.cast(A, "Shahrazad", &[]);
    t.resolve();
    assert_eq!(t.game.view(A).within, 1);
}

fn keep(t: &mut Table) {
    for _ in 0..2 {
        t.submit(Choice::Keep);
    }
}

fn library(t: &Table, p: PlayerId) -> usize {
    t.game.players()[p.0 as usize].library.len()
}

/// Whoever has too few cards loses it at once (rule 730.3), and then half of
/// their life in the main game.
#[test]
fn shahrazad() {
    let s = setup((&["Serra Angel"], &["Shahrazad"]), (&[], &["Shock"]));
    let mut t = s.library_size(A, 30).library_size(B, 5).life(B, 15).start();
    t.cast(A, "Shahrazad", &[]);
    let at = t.log.len();
    t.resolve();
    let view = t.game.view(B);
    assert_eq!((view.within, view.turn, view.players[1].life), (1, 0, 20));
    assert_eq!(
        (view.hand.len(), view.players[0].hand_size, view.players[0].library_size),
        (5, 7, 23)
    );
    assert!(view.battlefield.is_empty() && view.result.is_none());
    keep(&mut t);
    // The main game goes on right where it was.
    let view = t.game.view(B);
    assert_eq!((view.within, view.turn, view.hand.len()), (0, 1, 1));
    assert_eq!((t.life(A), t.life(B)), (20, 7));
    assert_eq!((library(&t, A), library(&t, B)), (30, 5));
    assert!(t.lives("Serra Angel") && t.in_graveyard(A, "Shahrazad"));
    let won = Event::SubgameEnded { winner: Some(A) };
    assert!(t.log[at..].contains(&won) && !t.log.iter().any(|e| matches!(e, Event::GameOver { .. })));
    let mut all: Vec<ObjectId> = t.game.players().iter().flat_map(|p| p.library.clone()).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 35);
}

/// Spells, taking back, giving up, and saving in the middle of it.
#[test]
fn playing_it() {
    let mut s = setup_and((&[], &["Shahrazad"]), (&[], &[]), &["Mons's Goblin Raiders", "Shock"]);
    for p in [A, B] {
        let cards = (0..40).map(|i| ["Mountain", "Mons's Goblin Raiders", "Shock", "Mountain"][i % 4].to_string());
        s.seat(p).library = cards.collect();
    }
    let db = s.db();
    let mut t = s.start();
    starts(&mut t);
    keep(&mut t);
    // Until somebody can cast something.
    let casts = |c: &Choice| matches!(c, Choice::Cast(_));
    while !t.options().iter().any(casts) || !t.has_priority() {
        let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
        t.submit(land.unwrap_or_else(|| t.options()[0].clone()));
    }
    let c = t.options().iter().find(|c| casts(c)).unwrap().clone();
    assert!(t.game.describe(&c).starts_with("Cast"));
    let save = |g: &Game| serde_json::to_string(g).unwrap();
    let before = save(&t.game);
    t.submit(c.clone());
    assert!(t.game.can_take_back());
    t.game.take_back().unwrap();
    assert!(before == save(&t.game), "all of the main game is as before, too");
    // A saved game is the same, also in there.
    let saved = save(&t.game);
    let mut loaded: Game = serde_json::from_str(&saved).unwrap();
    loaded.attach_db(db).unwrap();
    assert_eq!(loaded.view(A), t.game.view(A));
    t.submit(c.clone());
    loaded.submit(&c).unwrap();
    assert_eq!(loaded.view(B), t.game.view(B));
    t.game.concede(A).unwrap();
    assert_eq!((t.game.view(A).within, t.life(A), t.life(B)), (0, 10, 20));
    assert_eq!((library(&t, A), library(&t, B)), (40, 40));
    assert!(t.game.result().is_none());
    t.game.concede(A).unwrap();
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
}

/// Commanders in the command zone go along (rules 730.2c and 730.5c).
#[test]
fn commanders_of_a_subgame() {
    let lead = "Isamaru, Hound of Konda";
    let mut s = setup_and((&[], &["Shahrazad"]), (&[], &[]), &[lead]);
    for p in [A, B] {
        s.seat(p).commanders = vec![lead.into()];
        s.seat(p).library = vec!["Plains".into(); 30];
    }
    let mut t = s.start();
    starts(&mut t);
    keep(&mut t);
    while !t.options().iter().any(|c| matches!(c, Choice::Cast(_))) {
        let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
        t.submit(land.unwrap_or_else(|| t.options()[0].clone()));
    }
    let who = t.player_to_act();
    let c = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(c);
    while !t.has_priority() || t.game.view(who).stack.len() == 1 {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(
        t.game
            .view(who)
            .battlefield
            .iter()
            .filter(|c| c.now.name == lead)
            .count(),
        1
    );
    t.game.concede(who).unwrap();
    // It may go back to the command zone instead of the library.
    assert!(matches!(t.kind(), DecisionKind::CommandZone { .. }) && t.player_to_act() == who);
    t.submit(Choice::No);
    let pl = &t.game.players()[who.0 as usize];
    assert_eq!((pl.command.len(), pl.library.len(), pl.life), (0, 31, 10));
    let other = &t.game.players()[1 - who.0 as usize];
    assert_eq!((other.command.len(), other.library.len(), other.life), (1, 30, 20));
}
