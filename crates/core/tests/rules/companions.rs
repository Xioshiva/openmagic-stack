//! Companions (rules 103.2b and 702.139).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const FILL: u32 = 20;

/// A creature that wants such a deck.
fn friend(rule: Json) -> Json {
    with(creature("Friend", 2, 2), json!({"cost": "{G}", "companion": rule}))
}
fn cards(rule: Json) -> Vec<Json> {
    let paid = |name: &str, cost: &str| with(creature(name, 1, 1), json!({"cost": cost}));
    let does = json!([{"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]);
    vec![
        friend(rule),
        with(mana_rock("Stone", "{G}"), json!({"types": ["land"]})),
        paid("One", "{G}"),
        paid("Two", "{1}{G}"),
        paid("Double", "{G}{G}"),
        with(creature("Busy", 1, 1), json!({"cost": "{2}{G}", "abilities": does})),
        with(paid("Boss", "{3}{G}"), json!({"supertypes": ["legendary"]})),
        card(
            "Relic",
            json!({"types": ["artifact", "creature"], "power": 1, "toughness": 1}),
        ),
        card("Gem", json!({"types": ["artifact"], "cost": "{1}"})),
        halves("Alike", "{1}{R}", "{1}{U}"),
        halves("Unlike", "{1}{R}", "{2}{U}"),
    ]
}
fn halves(name: &str, left: &str, right: &str) -> Json {
    let half = |side: &str, cost: &str| json!({"name": format!("{name} {side}"), "cost": cost, "types": ["sorcery"], "spell": {"effects": [{"draw": {}}]}});
    json!({"name": name, "layout": "split", "types": [], "faces": [half("left", left), half("right", right)]})
}
/// A game in which A brings these cards, with the Friend outside the game.
fn begin(rule: Json, deck: &[(&str, u32)], leaders: &[&str], config: GameConfig) -> Table {
    let names = |all: &[(&str, u32)]| all.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let seat = |deck: &[(&str, u32)], leaders: &[&str], side: &[(&str, u32)]| SeatCards {
        deck: names(deck),
        commanders: leaders.iter().map(|n| n.to_string()).collect(),
        sideboard: names(side),
        ..SeatCards::default()
    };
    let seats = [
        seat(deck, leaders, &[("Friend", 2), ("One", 1)]),
        seat(
            &[("Stone", FILL)],
            if leaders.is_empty() { &[] } else { &["Boss"] },
            &[],
        ),
    ];
    let config = GameConfig {
        first_player: Some(A),
        ..config
    };
    let game = Game::with_seats(game(cards(rule)).db(), config, &seats, 1).unwrap();
    Table { game, log: vec![] }
}
fn offered(rule: Json, deck: &[(&str, u32)]) -> bool {
    begin(rule, deck, &[], GameConfig::default()).asked() == "companion"
}
fn special(t: &Table) -> Vec<Choice> {
    let is = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::Companion,
                ..
            }
        )
    };
    t.options().iter().filter(is).cloned().collect()
}

/// It is shown before anybody sees their cards. In a main phase of theirs its
/// owner pays {3} for it, once, and then has to cast it.
#[test]
fn shown_and_paid_for() {
    let mut t = begin(json!({"every": "any"}), &[("Stone", FILL)], &[], GameConfig::default());
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("companion", A));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 0));
    assert_eq!(t.options().len(), 2, "one of two that are the same, or none");
    t.submit(t.options()[0].clone());
    assert_eq!((t.hand_size(A), t.hand_size(B)), (7, 7));
    let seen = |t: &Table| t.game.view(B).players[0].companion.clone().map(|c| c.now.name.clone());
    assert_eq!(seen(&t).as_deref(), Some("Friend"), "everybody knows");
    let stone = t.game.db().find("Stone").unwrap();
    let guess = t.game.guess_decks(B, 1, &[vec![stone]]);
    assert_eq!(guess.view(B), t.game.view(B), "also in a guess of the rest");
    t.submit(Choice::Keep);
    t.submit(Choice::Keep);
    t.go_to_turn(1, Step::PrecombatMain);
    assert!(special(&t).is_empty(), "no mana");
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
        t.submit(t.options().iter().find(land).unwrap().clone());
    }
    assert_eq!(special(&t).len(), 1);
    t.go_to_turn(7, Step::Upkeep);
    assert!(special(&t).is_empty(), "only when they could cast a sorcery");
    t.to(Step::PrecombatMain);
    let all = special(&t);
    assert_eq!(all.len(), 1);
    t.submit(all[0].clone());
    t.whatever();
    assert!(t.holds(A, "Friend") && t.game.stack().is_empty());
    assert_eq!((seen(&t), special(&t).len()), (None, 0));
}

/// Without a companion, or if the player shows none, the game is as always.
#[test]
fn nobody_has_to() {
    let mut t = begin(json!({"every": "any"}), &[("Stone", FILL)], &[], GameConfig::default());
    t.submit(Choice::Done);
    assert_eq!(t.hand_size(A), 7);
    assert!(t.game.view(A).players[0].companion.is_none());
}

/// What the starting deck has to be like.
#[test]
fn the_deck_has_to_fit() {
    let creatures_with = |f: Json| json!({"every": {"any_of": [{"not": {"type": "creature"}}, f]}});
    let odd = json!({"odd": "mana_value"});
    assert!(offered(creatures_with(odd.clone()), &[("One", 10), ("Stone", 10)]));
    assert!(!offered(creatures_with(odd), &[("One", 10), ("Two", 1)]));

    let busy = creatures_with(json!("has_activated"));
    assert!(offered(busy.clone(), &[("Busy", 10), ("Stone", 10)]));
    assert!(!offered(busy, &[("Busy", 10), ("One", 1)]));

    let simple = json!({"every": {"not": "repeats_mana_symbol"}});
    assert!(offered(simple.clone(), &[("Two", 10), ("Gem", 10)]));
    assert!(!offered(simple.clone(), &[("Two", 10), ("Double", 1)]));
    // Rule 709.4b: a split card has the symbols of both halves.
    assert!(offered(simple.clone(), &[("Two", 10), ("Unlike", 1)]));
    assert!(!offered(simple, &[("Two", 10), ("Alike", 1)]));

    let single = json!({"different_names": {"not": {"type": "land"}}});
    assert!(offered(single.clone(), &[("One", 1), ("Two", 1), ("Stone", 9)]));
    assert!(!offered(single, &[("One", 2), ("Stone", 9)]));

    let same = json!({"shared_type": "any"});
    assert!(offered(same.clone(), &[("Relic", 5), ("Gem", 5)]));
    assert!(offered(same.clone(), &[("Relic", 5), ("One", 5)]));
    assert!(!offered(same, &[("Relic", 5), ("One", 5), ("Gem", 1)]));

    let larger = json!({"larger": 20});
    assert!(offered(larger.clone(), &[("One", 80)]));
    assert!(!offered(larger, &[("One", 79)]));
}

/// The commander is a part of the starting deck.
#[test]
fn the_commander_counts() {
    for (most, fits) in [(4, true), (3, false)] {
        let rule = json!({"every": {"mana_value_at_most": most}});
        let t = begin(rule, &[("One", FILL)], &["Boss"], GameConfig::commander());
        assert_eq!(t.asked() == "companion", fits);
    }
}
