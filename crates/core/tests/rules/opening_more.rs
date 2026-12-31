//! Cards that do something from the opening hand (rule 103.6) with older rules: mulligans, the
//! legend rule, triggers before the first turn, and creatures that can attack at once.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};
use std::sync::Arc;

fn begins() -> Json {
    json!({"opening_hand": {"do": [{"put_onto_battlefield": {"what": "this"}}]}})
}
fn leyline(name: &str, more: Json) -> Json {
    let mut all = vec![begins()];
    all.extend(more.as_array().unwrap().iter().cloned());
    json!({"name": name, "cost": "{4}", "types": ["enchantment"], "abilities": all})
}
/// The hands are the whole decks but for these cards that stay in the library.
fn begin(cards: Vec<Json>, decks: &[&[&str]], hand: u32) -> Table {
    let mut db = CardDb::new();
    for c in cards {
        db.add(serde_json::from_value(c).unwrap()).unwrap();
    }
    let config = GameConfig {
        first_player: Some(A),
        starting_hand: hand,
        ..Default::default()
    };
    let deck = |h: &&[&str]| h.iter().map(|c| (c.to_string(), 1)).collect::<Vec<_>>();
    let decks: Vec<_> = decks.iter().map(deck).collect();
    let game = Game::new(Arc::new(db), config, &decks, 1).unwrap();
    Table { game, log: vec![] }
}
fn keep(t: &mut Table) {
    while t.options().contains(&Choice::Keep) {
        t.submit(Choice::Keep);
    }
}
fn about(t: &Table) -> (PlayerId, String) {
    match t.kind() {
        DecisionKind::May { source, .. } => (t.asked_player(), t.game.name(*source).to_string()),
        k => panic!("{k:?}"),
    }
}

/// What went to the bottom for a mulligan is not in the opening hand (rules 103.5 and 103.6),
/// and what is drawn later has no such chance.
#[test]
fn only_what_was_kept() {
    let cards = vec![
        leyline("Line", json!([])),
        leyline("Path", json!([])),
        creature("Bear", 2, 2),
    ];
    let mut t = begin(cards, &[&["Line", "Path", "Bear"], &["Bear"; 4]], 3);
    t.submit(Choice::Mulligan);
    while t.player_to_act() == B {
        t.submit(Choice::Keep);
    }
    t.submit(Choice::Keep);
    // One card goes to the bottom.
    let line = t.in_hand(A, "Line");
    t.submit(Choice::Object(line));
    keep(&mut t);
    assert_eq!(about(&t), (A, "Path".into()));
    t.yes();
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 1));
    t.go_to_turn(3, Step::Draw);
    assert!(t.holds(A, "Line") && t.has_priority());
}

/// "The legend rule won't put the extras into that player's graveyard until just before the
/// starting player gets priority during the game's first upkeep" (ruling on Gemstone Caverns).
/// Each player can have one of their own.
#[test]
fn two_of_a_legend() {
    let cave = with(leyline("Cave", json!([])), json!({"supertypes": ["legendary"]}));
    let mut t = begin(vec![cave], &[&["Cave", "Cave"], &["Cave", "Cave"]], 2);
    keep(&mut t);
    t.yes();
    t.yes();
    assert_eq!(t.all_on_field("Cave").len(), 2);
    t.yes();
    t.no();
    // A chooses which of the two stays.
    assert_eq!((t.asked().as_str(), t.asked_player()), ("keep_legend", A));
    t.submit(t.options()[0].clone());
    assert_eq!((t.asked().as_str(), t.game.step()), ("priority", Step::Upkeep));
    assert_eq!(t.all_on_field("Cave").len(), 2);
    assert!(t.in_graveyard(A, "Cave"));
}

/// A creature that begins the game on the battlefield has been there since the turn began, so it
/// can attack in the first turn and use abilities with {T} (rule 302.6).
#[test]
fn no_summoning_sickness() {
    let runner = with(
        creature("Runner", 2, 1),
        json!({"abilities": [begins(), {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    let cards = vec![runner, creature("Bear", 2, 2)];
    let mut t = begin(cards, &[&["Runner", "Bear"], &["Runner", "Bear"]], 2);
    keep(&mut t);
    t.yes();
    t.yes();
    let ids = t.all_on_field("Runner");
    let own = |id: &&ObjectId| t.game.controller(**id) == Some(A);
    let attacker = *ids.iter().find(own).unwrap();
    assert_eq!(t.activations_of(attacker).len(), 1);
    t.go_to_attackers();
    let defender = Target::Player(B);
    t.submit(Choice::Attack { attacker, defender });
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

/// A trigger from before the first turn waits for the first priority, as everything does that
/// triggers while nobody has priority (rule 603.3).
#[test]
fn triggers_before_the_first_turn() {
    let when = json!({"enters": {"type": "enchantment"}});
    let watch = trigger(when, json!([{"gain_life": {"amount": 1}}]));
    let cards = vec![leyline("Watch", json!([watch])), leyline("Line", json!([]))];
    let mut t = begin(cards, &[&["Watch", "Line"], &["Line", "Line"]], 2);
    keep(&mut t);
    let first = about(&t).1;
    if first == "Line" {
        t.no();
    }
    assert_eq!(about(&t), (A, "Watch".into()));
    t.yes();
    for _ in 0..3 {
        t.yes();
    }
    assert_eq!((t.game.turn(), t.game.step()), (1, Step::Upkeep));
    t.resolve_all();
    assert_eq!(t.life(A), 24);
}

/// Static abilities work at once: what is exiled instead, and what costs more, from the first
/// turn on. "At the beginning of your upkeep" happens in the first turn.
#[test]
fn it_works_from_the_first_turn_on() {
    let up = trigger(
        json!({"step_begins": {"step": "upkeep", "whose": "you"}}),
        json!([{"gain_life": {"amount": 1}}]),
    );
    let dear = json!({"change_cost": {"spells": "any", "by": 1, "who": "any"}});
    let cards = vec![
        leyline("Spring", json!([up])),
        leyline("Tax", json!([dear])),
        with(
            instant("Free", &[], json!([{"gain_life": {"amount": 5}}])),
            json!({"cost": "{0}"}),
        ),
    ];
    let mut t = begin(cards, &[&["Spring", "Free"], &["Tax", "Free"]], 2);
    keep(&mut t);
    assert_eq!(about(&t), (A, "Spring".into()));
    t.yes();
    t.yes();
    assert_eq!(t.game.stack().len(), 1);
    assert!(!t.castable("Free"));
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Two copies are two chances: each can be revealed once, and each ability that waits triggers.
#[test]
fn two_of_the_same() {
    let later = json!({"later": {"when": {"casts_spell": {"who": "opponent"}}, "do": [{"lose_life": {"who": "that_player", "amount": 1}}]}});
    let annex = with(
        creature("Annex", 5, 6),
        json!({"abilities": [{"opening_hand": {"do": [{"reveal": "this"}, later]}}]}),
    );
    let free = with(
        instant("Free", &[], json!([{"gain_life": {"amount": 5}}])),
        json!({"cost": "{0}"}),
    );
    let mut t = begin(vec![annex, free], &[&["Annex", "Annex"], &["Free", "Free"]], 2);
    keep(&mut t);
    let asked = |t: &Table| match t.kind() {
        DecisionKind::May { source, .. } => *source,
        k => panic!("{k:?}"),
    };
    let first = asked(&t);
    t.yes();
    assert_ne!(asked(&t), first);
    t.yes();
    assert_eq!(t.asked(), "priority");
    t.cast(B, "Free", &[]);
    assert_eq!(t.asked(), "order_triggers");
    t.resolve_all();
    assert_eq!(t.life(B), 23);
    // Only the first spell of the game.
    t.cast_and_resolve(B, "Free", &[]);
    assert_eq!(t.life(B), 28);
}

/// The question is about cards in the hand of somebody who isn't controlled by anybody yet, and
/// the card is known to everybody once it was revealed.
#[test]
fn everybody_sees_it() {
    let show = with(
        creature("Show", 5, 6),
        json!({"abilities": [{"opening_hand": {"do": [{"reveal": "this"}]}}]}),
    );
    let mut t = begin(vec![show, creature("Bear", 2, 2)], &[&["Bear"], &["Show"]], 1);
    keep(&mut t);
    assert_eq!(about(&t), (B, "Show".into()));
    let from = t.log.len();
    t.yes();
    let told = |e: &Event| matches!(e, Event::Revealed { .. });
    assert!(t.log[from..].iter().any(told));
}
