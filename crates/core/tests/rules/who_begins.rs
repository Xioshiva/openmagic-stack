//! A player who decides who takes the first turn (rule 103.1), as between the games of a match.

use crate::table::*;
use rules_core::*;
use serde_json::json;

const C: PlayerId = PlayerId(2);

fn begin(config: GameConfig, players: usize) -> Result<Table, String> {
    let plot = json!({"types": ["conspiracy"], "cost": null, "colors": [], "beginning": {"starts": true}});
    let db = game(vec![creature("Bear", 2, 2), card("First", plot)]).db();
    let seat = SeatCards {
        deck: vec![("Bear".into(), 20)],
        ..SeatCards::default()
    };
    let mut seats = vec![seat; players];
    // Only the last player has it, and only some tests use it.
    seats[players - 1].sideboard = vec![("First".into(), 1)];
    Ok(Table {
        game: Game::with_seats(db, config, &seats, 1)?,
        log: vec![],
    })
}
fn chosen_by(p: PlayerId, players: usize) -> Table {
    let config = GameConfig {
        chooses_first: Some(p),
        ..GameConfig::default()
    };
    begin(config, players).unwrap()
}
fn skip_conspiracies(t: &mut Table) {
    while t.asked() == "conspiracy" {
        t.submit(Choice::Done);
    }
}
fn began(events: &[Event]) -> Vec<PlayerId> {
    let first = |e: &Event| match e {
        Event::GameStarted { first } => Some(*first),
        _ => None,
    };
    events.iter().filter_map(first).collect()
}

/// They are asked before anything else, and the other player can begin as well.
#[test]
fn the_choice() {
    for first in [A, B] {
        let mut t = chosen_by(B, 2);
        assert!(began(&t.game.take_events()).is_empty());
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("first_turn", B));
        assert_eq!(t.options(), [Choice::Player(B), Choice::Player(A)]);
        assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 0));
        t.submit(Choice::Player(first));
        assert_eq!(began(&t.log), [first]);
        skip_conspiracies(&mut t);
        // The first player decides first about a mulligan, and draws no card in the first turn.
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("mulligan", first));
        while t.asked() == "mulligan" {
            t.submit(Choice::Keep);
        }
        t.to(Step::PrecombatMain);
        assert_eq!((t.game.active_player(), t.hand_size(first)), (first, 7));
    }
}

/// A card that says who starts counts afterwards (rule 103.1c).
#[test]
fn a_card_that_says_something_else() {
    let mut t = chosen_by(A, 2);
    t.submit(Choice::Player(A));
    let card = t.options()[0].clone();
    t.submit(card);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("mulligan", B));
}

/// Whoever has left neither chooses nor begins.
#[test]
fn players_who_leave() {
    let mut t = chosen_by(B, 3);
    assert_eq!(t.options().len(), 3);
    t.leave(A);
    assert_eq!(t.options(), [Choice::Player(B), Choice::Player(C)]);
    let mut t = chosen_by(B, 3);
    t.leave(B);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("first_turn", C));
    assert_eq!(t.options(), [Choice::Player(C), Choice::Player(A)]);
    let mut t = chosen_by(B, 2);
    t.leave(B);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

#[test]
fn what_the_configuration_says() {
    let config = |first, chooser| GameConfig {
        first_player: first,
        chooses_first: chooser,
        ..GameConfig::default()
    };
    let t = begin(config(Some(B), Some(A)), 2).unwrap();
    assert_eq!((t.game.active_player(), t.asked().as_str()), (B, "conspiracy"));
    assert!(begin(config(None, Some(C)), 2).is_err());
    assert!(begin(config(Some(C), None), 2).is_err());
    // Old saves don't know it, and new ones only have it if it is used.
    let text = serde_json::to_string(&GameConfig::default()).unwrap();
    assert!(!text.contains("chooses_first"));
}
