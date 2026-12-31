//! What happens instead of drawing a card, and as one is drawn (rules 121,
//! 614.11, 702.52 and 702.94).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn draw(name: &str, n: u32) -> Json {
    instant(name, &[], json!([{"draw": {"count": n}}]))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// "If you would draw a card, ... instead."
fn instead(name: &str, change: Json) -> Json {
    enchantment(name, json!([{"rules_for": {"rules": [{ "instead_of_draw": change }]}}]))
}
fn thug(name: &str, n: u32) -> Json {
    with(creature(name, 1, 1), json!({"keywords": [{ "dredge": n }]}))
}
fn dump() -> Json {
    instant("Dump", &[], json!([{"mill": {"count": 1}}]))
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} among {:?}", t.options())));
}
fn offered(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Object(id) => t.game.name(*id),
        c => format!("{c:?}"),
    };
    t.options().iter().map(name).collect()
}
fn library(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).library.len()
}

/// Rules 702.52a, 614.11a: each card of a draw is replaced on its own, and
/// what was just milled can be dredged for the next one.
#[test]
fn dredge() {
    let mut t = game(vec![thug("Thug", 3), thug("Imp", 2), dump(), draw("Think", 3)])
        .library_size(A, 20)
        .on_top(A, &["Thug", "Imp"])
        .hand(A, &["Dump", "Think"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    assert!(t.in_graveyard(A, "Thug"));
    t.cast(A, "Think", &[]);
    t.resolve();
    assert_eq!(
        (t.asked().as_str(), offered(&t)),
        ("instead_of_draw", vec!["Thug".into(), "Done".into()])
    );
    choose(&mut t, "Thug");
    assert!(t.holds(A, "Thug"));
    assert_eq!(library(&t, A), 21 - 3);
    assert_eq!(offered(&t), ["Imp", "Done"]);
    t.submit(Choice::Done);
    assert_eq!(library(&t, A), 21 - 4);
    choose(&mut t, "Imp");
    assert_eq!(t.asked(), "priority");
    assert_eq!((library(&t, A), t.hand_size(A)), (21 - 6, 3));
}

/// Rule 702.52b: there have to be enough cards. The draw step can be replaced too.
#[test]
fn dredge_needs_cards() {
    let mut t = game(vec![thug("Thug", 3), dump(), draw("Think", 1)])
        .library_size(A, 3)
        .on_top(A, &["Thug"])
        .hand(A, &["Dump", "Think"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    t.until(|t| t.asked() == "instead_of_draw");
    assert_eq!((t.game.turn(), t.game.step()), (3, Step::Draw));
    t.submit(Choice::Done);
    assert_eq!((t.game.step(), library(&t, A)), (Step::Draw, 2));
    t.cast(A, "Think", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), library(&t, A)), ("priority", 1));
}

/// Rules 614.5, 616.1f: two of them make four cards out of one, and nothing
/// is asked. The first card of the draw step is not doubled.
#[test]
fn doubled() {
    let twice = json!({"do": [{"draw": {"count": 2}}], "except_first_in_draw_step": true});
    let mut t = game(vec![instead("Mind", twice), draw("Think", 1)])
        .library_size(A, 20)
        .field(A, &["Mind", "Mind"])
        .hand(A, &["Think"])
        .start();
    t.cast_and_resolve(A, "Think", &[]);
    assert_eq!((t.hand_size(A), t.asked()), (4, "priority".into()));
    t.go_to_turn(3, Step::Draw);
    assert_eq!(t.hand_size(A), 5);
}

/// Rule 616.1: the player who draws chooses the order. Doubled first, each
/// card can be dredged. Dredged first, there is nothing left to double.
#[test]
fn doubled_and_dredged() {
    let twice = json!({"do": [{"draw": {"count": 2}}]});
    let start = || {
        let mut t = game(vec![
            instead("Mind", twice.clone()),
            thug("Thug", 1),
            thug("Imp", 1),
            dump(),
            draw("Think", 1),
        ])
        .library_size(A, 20)
        .on_top(A, &["Thug", "Imp"])
        .field(A, &["Mind"])
        .hand(A, &["Dump", "Dump", "Think"])
        .start();
        t.cast_and_resolve(A, "Dump", &[]);
        t.cast_and_resolve(A, "Dump", &[]);
        t.cast(A, "Think", &[]);
        t.resolve();
        assert_eq!(offered(&t).len(), 3);
        t
    };
    let mut t = start();
    choose(&mut t, "Mind");
    choose(&mut t, "Thug");
    choose(&mut t, "Imp");
    assert_eq!((t.hand_size(A), t.asked()), (2, "priority".into()));
    let mut t = start();
    choose(&mut t, "Thug");
    assert_eq!((t.hand_size(A), t.asked()), (1, "priority".into()));
}

/// "If an opponent would draw a card except the first one they draw in each of
/// their draw steps, instead that player skips that draw and you draw a card."
#[test]
fn stolen_cards() {
    let thief = enchantment(
        "Thief",
        json!([{"rules_for": {"who": "each_opponent", "rules": [{"instead_of_draw": {
            "except_first_in_draw_step": true, "do": [{"draw": {}}]
        }}]}}]),
    );
    let mut t = game(vec![thief, draw("Think", 2)])
        .library_size(A, 20)
        .library_size(B, 20)
        .field(A, &["Thief"])
        .field(B, &["Thief"])
        .hand(B, &["Think"])
        .start();
    // It comes back, as each of the two changes it once.
    t.cast_and_resolve(B, "Think", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 2));
    t.go_to_turn(2, Step::Draw);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 3));
}

/// Rules 121.6a, 104.2b: also without a card in the library.
#[test]
fn an_empty_library() {
    let empty = json!({"count_sel": {"cards_in": {"zone": "library", "who": "you"}}});
    let wins = enchantment(
        "Maniac",
        json!([{"rules_for": {
            "rules": [{"instead_of_draw": {"do": ["win_game"]}}],
            "if": {"at_least": [0, empty]}
        }}]),
    );
    let mut t = game(vec![wins, draw("Think", 2)])
        .library_size(A, 1)
        .field(A, &["Maniac"])
        .hand(A, &["Think"])
        .start();
    t.cast(A, "Think", &[]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// "The next time you would draw a card this turn, this deals 2 damage to any
/// target instead": once each, and only this turn.
#[test]
fn the_next_time() {
    let word = json!([{"activated": {"cost": [], "do": {
        "targets": [{"what": "any_target"}],
        "effects": [{"rules_for": {"until": "end_of_turn", "rules": [{"instead_of_draw": {
            "once": true, "do": [{"damage": {"to": {"target": 0}, "amount": 2}}]
        }}]}}]
    }}}]);
    let mut t = game(vec![enchantment("Word", word), draw("Think", 3), draw("Peek", 1)])
        .library_size(A, 20)
        .field(A, &["Word"])
        .hand(A, &["Think", "Peek", "Peek"])
        .start();
    for _ in 0..2 {
        t.activate(A, "Word", &[Target::Player(B)]);
        t.resolve();
    }
    // It is the same for both, so there is nothing to choose.
    t.cast(A, "Think", &[]);
    t.resolve();
    assert_eq!(t.asked(), "priority");
    assert_eq!((t.life(B), t.hand_size(A)), (16, 3));
    // Now it is not.
    for p in [B, A] {
        t.activate(A, "Word", &[Target::Player(p)]);
        t.resolve();
    }
    t.cast(A, "Peek", &[]);
    t.resolve();
    assert_eq!(t.asked(), "instead_of_draw");
    assert_eq!(t.options().len(), 2);
    let second = t.options()[1].clone();
    t.submit(second);
    assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (18, 16, 2));
    t.go_to_turn(2, Step::Upkeep);
    t.cast_and_resolve(A, "Peek", &[]);
    assert_eq!((t.life(B), t.hand_size(A)), (16, 2));
}

/// Rules 121.2a, 616.1g: "if you would draw one or more cards, you draw that
/// many plus one instead" is about all of them, and comes before the others.
#[test]
fn all_at_once() {
    let more = json!({"at_least": 2, "do": [{"draw": {"count": {"plus": ["that_much", 1]}}}]});
    let twice = json!({"do": [{"draw": {"count": 2}}]});
    let mut t = game(vec![
        instead("Riddler", more),
        instead("Mind", twice),
        draw("Think", 2),
        draw("Peek", 1),
    ])
    .library_size(A, 30)
    .field(A, &["Riddler"])
    .hand(A, &["Think", "Peek", "Think"])
    .start();
    t.cast_and_resolve(A, "Think", &[]);
    assert_eq!(t.hand_size(A), 2 + 3);
    t.cast_and_resolve(A, "Peek", &[]);
    assert_eq!(t.hand_size(A), 1 + 3 + 1);
}

/// "The first time you would draw a card each turn, you draw three instead."
#[test]
fn the_first_time() {
    let first =
        |apart: bool| json!({"first": true, "except_first_in_draw_step": apart, "do": [{"draw": {"count": 3}}]});
    for (apart, cards) in [(false, [1, 3, 3 + 3 + 1]), (true, [3, 4, 4 + 1 + 3])] {
        let mut t = game(vec![instead("Reed", first(apart)), draw("Peek", 1)])
            .library_size(A, 30)
            .field(A, &["Reed"])
            .hand(A, &["Peek", "Peek", "Peek"])
            .start();
        t.cast_and_resolve(A, "Peek", &[]);
        let _ = cards;
        assert_eq!(t.hand_size(A), 2 + 3);
        t.cast_and_resolve(A, "Peek", &[]);
        assert_eq!(t.hand_size(A), 1 + 3 + 1);
        t.go_to_turn(3, Step::Draw);
        assert_eq!(t.hand_size(A), 5 + if apart { 1 } else { 3 });
        t.cast_and_resolve(A, "Peek", &[]);
        assert_eq!(t.hand_size(A), 5 - 1 + 1 + 3);
    }
}

/// Rule 614.17: a draw that can't happen isn't replaced.
#[test]
fn draws_that_cannot_happen() {
    let limit = enchantment("Limit", json!([{"rules_for": {"rules": [{"draw_limit": 1}]}}]));
    let mut t = game(vec![limit, thug("Thug", 1), dump(), draw("Think", 2)])
        .library_size(A, 9)
        .on_top(A, &["Thug"])
        .field(A, &["Limit"])
        .hand(A, &["Dump", "Think"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    t.cast(A, "Think", &[]);
    t.resolve();
    t.submit(Choice::Done);
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 1));
}

/// Rule 702.94a: only the first card drawn in a turn, as it is drawn, and it is
/// cast while the ability resolves.
#[test]
fn miracle() {
    let wonder = with(
        instant("Wonder", &[], json!([{"gain_life": {"amount": 5}}])),
        json!({"cost": "{7}", "keywords": [{"miracle": "{0}"}]}),
    );
    let start = |deck: &[&str]| {
        game(vec![wonder.clone(), draw("Think", 2)])
            .library_size(A, 9)
            .on_top(A, deck)
            .hand(A, &["Think"])
            .start()
    };
    let mut t = start(&["Wonder", "Wonder"]);
    t.cast(A, "Think", &[]);
    t.resolve();
    // The second card is drawn after the question about the first.
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("may", 1));
    t.yes();
    assert_eq!(
        (t.asked().as_str(), t.hand_size(A), t.game.stack().len()),
        ("priority", 2, 1)
    );
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (25, 1));

    let mut t = start(&["Think", "Wonder"]);
    t.cast(A, "Think", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 2));

    let mut t = start(&["Wonder"]);
    t.cast(A, "Think", &[]);
    t.resolve();
    t.no();
    assert_eq!((t.asked().as_str(), t.game.stack().len()), ("priority", 0));
    assert!(!t.castable("Wonder"));
}

/// "Reveal the first card you draw each turn. Whenever you reveal a creature
/// card this way, draw a card."
#[test]
fn shown_as_it_is_drawn() {
    let etchings = json!([{"as_drawn": {"first": true, "do": [
        {"reveal": "that"},
        {"if": {"is": {"matches": ["that", {"type": "creature"}]}, "then": [
            {"when_you_do": {"effects": [{"draw": {}}]}}
        ]}}
    ]}}]);
    let mut t = game(vec![
        enchantment("Etchings", etchings),
        creature("Bear", 2, 2),
        draw("Peek", 1),
    ])
    .library_size(A, 9)
    .on_top(A, &["Bear", "Bear"])
    .field(A, &["Etchings"])
    .hand(A, &["Peek"])
    .start();
    t.cast_and_resolve(A, "Peek", &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
}
