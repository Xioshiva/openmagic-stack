//! Changed draws, dredge and miracle together with older rules: who draws,
//! order and turn order, triggers, limits, costs, lost abilities and players
//! who are gone (rules 121, 614.5, 614.11, 616.1, 702.52, 702.94).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn draw(name: &str, n: u32) -> Json {
    instant(name, &[], json!([{"draw": {"count": n}}]))
}
/// "Each player draws this many cards."
fn wheel(n: u32) -> Json {
    instant("Wheel", &[], json!([{"draw": {"who": "each_player", "count": n}}]))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// "If you would draw a card, ... instead."
fn instead(name: &str, change: Json) -> Json {
    enchantment(name, json!([{"rules_for": {"rules": [{ "instead_of_draw": change }]}}]))
}
fn mind() -> Json {
    instead("Mind", json!({"do": [{"draw": {"count": 2}}]}))
}
/// "The first time you would draw a card each turn, you draw four instead."
fn reed() -> Json {
    instead("Reed", json!({"first": true, "do": [{"draw": {"count": 4}}]}))
}
/// "If an opponent would draw a card except the first one they draw in each of
/// their draw steps, instead you draw a card."
fn thief(name: &str) -> Json {
    enchantment(
        name,
        json!([{"rules_for": {"who": "each_opponent", "rules": [{"instead_of_draw": {
            "except_first_in_draw_step": true, "do": [{"draw": {}}]
        }}]}}]),
    )
}
fn thug(name: &str, n: u32) -> Json {
    with(creature(name, 1, 1), json!({"keywords": [{ "dredge": n }]}))
}
fn dump() -> Json {
    instant("Dump", &[], json!([{"mill": {"count": 1}}]))
}
/// "You gain 5 life", with miracle.
fn wonder(cost: &str) -> Json {
    with(
        instant("Wonder", &[], json!([{"gain_life": {"amount": 5}}])),
        json!({"cost": "{9}", "types": ["sorcery"], "keywords": [{"miracle": cost}]}),
    )
}
fn law(name: &str, who: &str, rule: Json) -> Json {
    enchantment(name, json!([{"rules_for": {"who": who, "rules": [rule]}}]))
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} for {} among {:?}", t.asked(), t.options())));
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
fn begin(t: &mut Table, p: PlayerId, name: &str) {
    t.cast(p, name, &[]);
    t.resolve();
}
/// Who drew the cards so far, one after the other.
fn drawn(t: &Table) -> Vec<PlayerId> {
    let who = |e: &Event| match e {
        Event::Drew { player, .. } => Some(*player),
        _ => None,
    };
    t.log.iter().filter_map(who).collect()
}
fn quiet(t: &Table) -> bool {
    t.asked() == "priority" && t.game.stack().is_empty()
}

// ---- Several changes ----

/// Rule 614.11: a card that is drawn in place of one of an opponent is the first
/// one that this player would draw this turn.
#[test]
#[ignore = "engine: a card drawn instead of one of an opponent is not counted as the first time"]
fn the_first_time_is_a_stolen_card() {
    let mut t = game(vec![thief("Thief"), reed(), draw("Peek", 1)])
        .library_size(A, 20)
        .field(A, &["Thief", "Reed"])
        .hand(A, &["Peek"])
        .hand(B, &["Peek"])
        .start();
    t.cast_and_resolve(B, "Peek", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (1 + 4, 0));
    t.cast_and_resolve(A, "Peek", &[]);
    assert_eq!(t.hand_size(A), 1 + 4 - 1 + 1);
}

/// "The first time you would draw a card each turn" is only one of the two cards
/// that another effect made out of one.
#[test]
#[ignore = "engine: both cards count as the first time"]
fn the_first_time_after_doubling() {
    for (first, cards) in [("Mind", 4 + 1), ("Reed", 4 * 2)] {
        let mut t = game(vec![mind(), reed(), draw("Peek", 1)])
            .library_size(A, 20)
            .field(A, &["Mind", "Reed"])
            .hand(A, &["Peek"])
            .start();
        begin(&mut t, A, "Peek");
        choose(&mut t, first);
        t.whatever();
        assert_eq!(t.hand_size(A), cards, "{first}");
    }
}

/// Rule 121.6b: only the first of three cards is changed, and the other two are
/// drawn after everything that became of it.
#[test]
fn the_first_of_three() {
    let mut t = game(vec![reed(), draw("Think", 3)])
        .library_size(A, 20)
        .field(A, &["Reed"])
        .hand(A, &["Think"])
        .start();
    t.cast_and_resolve(A, "Think", &[]);
    assert_eq!(t.hand_size(A), 4 + 2);
}

/// Rule 616.1: the player who draws chooses which "next time" is used up, also
/// when both are from the same permanent.
#[test]
#[ignore = "engine: both choices stand for the older one, as they name only the permanent"]
fn which_next_time() {
    let word = json!([{"activated": {"cost": [], "do": {
        "targets": [{"what": "any_target"}],
        "effects": [{"rules_for": {"until": "end_of_turn", "rules": [{"instead_of_draw": {
            "once": true, "do": [{"damage": {"to": {"target": 0}, "amount": 2}}]
        }}]}}]
    }}}]);
    let mut seen = vec![];
    for n in 0..2 {
        let mut t = game(vec![enchantment("Word", word.clone()), draw("Peek", 1)])
            .library_size(A, 20)
            .field(A, &["Word"])
            .hand(A, &["Peek"])
            .start();
        for p in [A, B] {
            t.activate(A, "Word", &[Target::Player(p)]);
            t.resolve();
        }
        begin(&mut t, A, "Peek");
        assert_eq!((t.asked().as_str(), t.options().len()), ("instead_of_draw", 2));
        t.submit(t.options()[n].clone());
        seen.push((t.life(A), t.life(B)));
    }
    seen.sort();
    assert_eq!(seen, [(18, 20), (20, 18)]);
}

/// "If you would draw a card while you have no cards in hand, instead you draw
/// two cards and you lose 1 life": the second one changes one of the two cards.
#[test]
fn two_scriveners() {
    let scrivener = enchantment(
        "Scrivener",
        json!([{"rules_for": {
            "rules": [{"instead_of_draw": {"do": [{"draw": {"count": 2}}, {"lose_life": {"amount": 1}}]}}],
            "if": {"not": {"at_least": [{"hand_size_of": "you"}, 1]}}
        }}]),
    );
    let two: &[&str] = &["Scrivener", "Scrivener"];
    for (field, card, cards, life) in [
        (&two[..1], "Peek", 2, 19),
        (&two[..1], "Think", 3, 19),
        (two, "Peek", 3, 18),
        (two, "Think", 4, 18),
    ] {
        let mut t = game(vec![scrivener.clone(), draw("Peek", 1), draw("Think", 2)])
            .library_size(A, 20)
            .field(A, field)
            .hand(A, &[card])
            .start();
        begin(&mut t, A, card);
        t.whatever();
        assert_eq!((t.hand_size(A), t.life(A)), (cards, life), "{field:?} {card}");
    }
}

/// Rule 616.1g: two changes of all the cards at once are both used, before the
/// change of each card.
#[test]
fn two_riddlers() {
    let riddler = instead(
        "Riddler",
        json!({"at_least": 1, "do": [{"draw": {"count": {"plus": ["that_much", 1]}}}]}),
    );
    for (field, cards) in [
        (vec!["Riddler"], 3),
        (vec!["Riddler", "Riddler"], 4),
        (vec!["Riddler", "Mind"], 6),
        (vec!["Mind", "Riddler", "Riddler"], 8),
    ] {
        let mut t = game(vec![riddler.clone(), mind(), draw("Think", 2)])
            .library_size(A, 20)
            .field(A, &field)
            .hand(A, &["Think"])
            .start();
        begin(&mut t, A, "Think");
        t.whatever();
        assert_eq!((t.asked(), t.hand_size(A)), ("priority".into(), cards), "{field:?}");
    }
}

fn collector() -> Json {
    enchantment(
        "Collector",
        json!([{"rules_for": {"who": "each_opponent", "rules": [{"instead_of_draw": {
            "at_least": 2, "do": [{"draw": {}}, {"draw": {"who": "that_player"}}]
        }}]}}]),
    )
}

/// "If an opponent would draw two or more cards, instead you and that player each
/// draw a card": two players with one each draw two cards from a wheel.
#[test]
fn two_collectors() {
    let mut t = game(vec![collector(), wheel(7)])
        .library_size(A, 20)
        .library_size(B, 20)
        .field(A, &["Collector"])
        .field(B, &["Collector"])
        .hand(A, &["Wheel"])
        .start();
    begin(&mut t, A, "Wheel");
    assert_eq!((t.asked().as_str(), t.hand_size(A), t.hand_size(B)), ("priority", 2, 2));
}

/// A third player chooses which of two opponents gets a card.
#[test]
fn one_of_two_collectors() {
    for who in [A, B] {
        let mut t = game(vec![collector(), draw("Think", 3)])
            .players(3)
            .library_size(C, 20)
            .field(A, &["Collector"])
            .field(B, &["Collector"])
            .field(C, &[])
            .hand(C, &["Think"])
            .start();
        begin(&mut t, C, "Think");
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("instead_of_draw", C));
        let mine =
            |c: &&Choice| matches!(c, Choice::Object(id) if t.game.characteristics(*id).unwrap().controller == who);
        let c = t.options().iter().find(mine).cloned().unwrap();
        t.submit(c);
        assert_eq!(t.asked(), "priority");
        assert_eq!((t.hand_size(who), t.hand_size(C)), (1, 1));
        assert_eq!(t.hand_size(A) + t.hand_size(B), 1);
    }
}

/// Two thieves and a third player: that one chooses a thief, and then the card
/// goes on to the other thief, but not back.
#[test]
#[ignore = "engine: effects of several players that look the same are not asked about"]
fn stolen_from_the_thief() {
    let mut t = game(vec![thief("Thief"), draw("Peek", 1)])
        .players(3)
        .library_size(C, 20)
        .field(A, &["Thief"])
        .field(B, &["Thief"])
        .field(C, &[])
        .hand(C, &["Peek"])
        .start();
    begin(&mut t, C, "Peek");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("instead_of_draw", C));
    let mine = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.characteristics(*id).unwrap().controller == A);
    let c = t.options().iter().find(mine).cloned().unwrap();
    t.submit(c);
    assert_eq!(t.asked(), "priority");
    assert_eq!((t.hand_size(A), t.hand_size(B), t.hand_size(C)), (0, 1, 0));
}

/// Rule 616.1: who would draw decides between dredging and losing the card to a
/// thief. Only when the thief has it can the thief dredge.
#[test]
fn a_thief_and_a_dredger() {
    let start = || {
        let mut t = game(vec![
            thief("Thief"),
            thug("Thug", 2),
            thug("Imp", 3),
            dump(),
            draw("Peek", 1),
        ])
        .library_size(A, 20)
        .library_size(B, 20)
        .on_top(A, &["Imp"])
        .on_top(B, &["Thug"])
        .field(A, &["Thief"])
        .hand(A, &["Dump"])
        .hand(B, &["Dump", "Peek"])
        .start();
        t.cast_and_resolve(A, "Dump", &[]);
        t.cast_and_resolve(B, "Dump", &[]);
        begin(&mut t, B, "Peek");
        assert_eq!((t.player_to_act(), offered(&t).len()), (B, 2));
        t
    };
    let mut t = start();
    choose(&mut t, "Thug");
    assert!(t.holds(B, "Thug"));
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 0));
    let mut t = start();
    choose(&mut t, "Thief");
    assert_eq!((t.player_to_act(), offered(&t)), (A, vec!["Imp".into(), "Done".into()]));
    choose(&mut t, "Imp");
    assert!(t.holds(A, "Imp"));
    assert_eq!((t.asked().as_str(), t.hand_size(B)), ("priority", 0));
}

// ---- What counts as drawing ----

/// Rule 121.2c: the active player finishes all cards first, whatever happens
/// instead of them, and then the next player begins.
#[test]
fn one_player_after_the_other() {
    let mut t = game(vec![thug("Thug", 2), mind(), dump(), wheel(2)])
        .library_size(A, 20)
        .library_size(B, 20)
        .on_top(A, &["Thug"])
        .on_top(B, &["Thug"])
        .field(B, &["Mind"])
        .hand(A, &["Dump", "Wheel"])
        .hand(B, &["Dump"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    t.cast_and_resolve(B, "Dump", &[]);
    begin(&mut t, A, "Wheel");
    assert_eq!(
        (t.player_to_act(), offered(&t)),
        (A, vec!["Thug".into(), "Done".into()])
    );
    t.submit(Choice::Done);
    assert_eq!((t.player_to_act(), drawn(&t)), (A, vec![A]));
    choose(&mut t, "Thug");
    assert_eq!((t.player_to_act(), drawn(&t)), (B, vec![A]));
    choose(&mut t, "Mind");
    assert_eq!(offered(&t), ["Thug", "Done"]);
    choose(&mut t, "Thug");
    // The rest of the doubled card, and then two for the second card.
    assert_eq!(t.asked(), "priority");
    assert_eq!(drawn(&t), [A, B, B, B]);
}

/// Dredging is not drawing: nothing triggers, and the next card is the first
/// one that is drawn this turn.
#[test]
fn dredging_is_not_drawing() {
    let mut t = game(vec![
        thug("Thug", 1),
        dump(),
        draw("Think", 2),
        wonder("{0}"),
        watcher("Watch", json!({"draws": "you"})),
    ])
    .library_size(A, 20)
    .on_top(A, &["Thug", "Dump", "Wonder"])
    .field(A, &["Watch"])
    .hand(A, &["Dump", "Think"])
    .start();
    t.cast_and_resolve(A, "Dump", &[]);
    begin(&mut t, A, "Think");
    choose(&mut t, "Thug");
    // The Wonder is the second card of the spell, but the first that is drawn.
    assert_eq!(t.asked(), "may");
    t.no();
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (21, 2));
}

/// "You draw two cards and gain life equal to the cards drawn this way."
fn toll() -> Json {
    instant(
        "Toll",
        &[],
        json!([{"draw": {"count": 2}}, {"gain_life": {"amount": {"done_to": "affected"}}}]),
    )
}

/// Rule 614.6: four cards are drawn, so there are four cards drawn this way.
#[test]
#[ignore = "engine: cards that another effect added are not counted"]
fn cards_drawn_this_way() {
    let mut t = game(vec![toll(), mind()])
        .library_size(A, 20)
        .field(A, &["Mind"])
        .hand(A, &["Toll"])
        .start();
    t.cast_and_resolve(A, "Toll", &[]);
    assert_eq!((t.hand_size(A), t.life(A)), (4, 24));
}

/// Neither dredged cards nor those that a thief has drawn are "drawn this way".
#[test]
fn cards_not_drawn_this_way() {
    let mut t = game(vec![toll(), thief("Thief")])
        .field(B, &["Thief"])
        .hand(A, &["Toll"])
        .start();
    t.cast_and_resolve(A, "Toll", &[]);
    assert_eq!((t.hand_size(B), t.life(A)), (2, 20));
    let mut t = game(vec![toll(), thug("Thug", 1), dump()])
        .on_top(A, &["Thug"])
        .hand(A, &["Toll", "Dump"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    begin(&mut t, A, "Toll");
    choose(&mut t, "Thug");
    assert_eq!((t.asked().as_str(), t.life(A)), ("priority", 21));
}

/// From the rulings for Narset: a draw that was replaced did not happen, so it
/// does not use up the one card that a player can draw.
#[test]
fn a_limit_after_a_dredge() {
    let mut t = game(vec![
        thug("Thug", 1),
        dump(),
        draw("Think", 3),
        law("Limit", "each_player", json!({"draw_limit": 1})),
    ])
    .on_top(A, &["Thug"])
    .field(B, &["Limit"])
    .hand(A, &["Dump", "Think"])
    .start();
    t.cast_and_resolve(A, "Dump", &[]);
    begin(&mut t, A, "Think");
    choose(&mut t, "Thug");
    assert_eq!((t.asked().as_str(), drawn(&t).len()), ("priority", 1));
}

/// Rule 611.2a: "the next time you would draw a card this turn" also happens
/// when what it came from is gone.
#[test]
fn the_word_is_gone() {
    let word = json!([{"activated": {"cost": ["sacrifice_this"], "do": {"effects": [
        {"rules_for": {"until": "end_of_turn", "rules": [{"instead_of_draw": {
            "once": true, "do": [{"gain_life": {"amount": 5}}]
        }}]}}
    ]}}}]);
    let mut t = game(vec![enchantment("Word", word), draw("Think", 2)])
        .field(A, &["Word"])
        .hand(A, &["Think"])
        .start();
    t.activate(A, "Word", &[]);
    t.resolve();
    assert!(!t.lives("Word"));
    t.cast_and_resolve(A, "Think", &[]);
    assert_eq!((t.life(A), t.hand_size(A)), (25, 1));
}

/// Rules 103.5, 702.94a: the cards of the opening hand are not drawn in a turn, so
/// the first card after them can be a miracle.
#[test]
fn a_miracle_after_the_opening_hand() {
    let card = with(
        instant("Peek", &[], json!([{"draw": {}}])),
        json!({"keywords": [{"miracle": "{0}"}]}),
    );
    let mut db = CardDb::new();
    db.add(serde_json::from_value(card).unwrap()).unwrap();
    let config = GameConfig {
        first_player: Some(A),
        ..Default::default()
    };
    let deck = vec![("Peek".to_string(), 40)];
    let game = Game::new(std::sync::Arc::new(db), config, &[deck.clone(), deck], 1).unwrap();
    let mut t = Table { game, log: vec![] };
    t.submit(Choice::Keep);
    t.submit(Choice::Keep);
    assert_eq!((t.game.turn(), t.asked().as_str()), (1, "priority"));
    begin(&mut t, A, "Peek");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
    t.no();
    begin(&mut t, A, "Peek");
    assert_eq!(t.asked(), "priority");
    t.until(|t| t.asked() == "may");
    assert_eq!((t.game.turn(), t.player_to_act()), (2, B));
}

/// A card that is dredged in the draw step was not drawn, so the next one is
/// still "the first one you draw in each of your draw steps".
#[test]
fn the_first_card_after_a_dredge() {
    let twice = json!({"do": [{"draw": {"count": 2}}], "except_first_in_draw_step": true});
    let mut t = game(vec![instead("Mind", twice), thug("Thug", 1), dump(), draw("Peek", 1)])
        .library_size(A, 20)
        .library_size(B, 20)
        .on_top(A, &["Thug"])
        .field(A, &["Mind"])
        .hand(A, &["Dump", "Peek", "Peek"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    t.until(|t| t.asked() == "instead_of_draw");
    choose(&mut t, "Thug");
    assert_eq!((t.game.step(), t.hand_size(A)), (Step::Draw, 3));
    t.cast_and_resolve(A, "Peek", &[]);
    assert_eq!(t.hand_size(A), 3);
    t.cast_and_resolve(A, "Peek", &[]);
    assert_eq!(t.hand_size(A), 4);
}

/// "Draw a card, then discard a card": only the draw is taken away.
#[test]
fn a_thief_leaves_the_discard() {
    let loot = instant("Loot", &[], json!([{"draw": {}}, {"discard": {}}]));
    let mut t = game(vec![thief("Thief"), loot, creature("Bear", 2, 2)])
        .field(A, &["Thief"])
        .hand(B, &["Loot", "Bear"])
        .start();
    begin(&mut t, B, "Loot");
    t.whatever();
    assert!(t.in_graveyard(B, "Bear"));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (1, 0));
}

/// Rule 118.12: "you may draw a card. If you do" is about the choice, whatever
/// happens instead of the draw.
#[test]
fn if_you_do_with_a_dredge() {
    let offer = instant(
        "Offer",
        &[],
        json!([{"may": {"do": [{"draw": {}}, {"lose_life": {"amount": 3}}]}}]),
    );
    let mut t = game(vec![offer, thug("Thug", 1), dump()])
        .library_size(A, 20)
        .on_top(A, &["Thug"])
        .hand(A, &["Dump", "Offer"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    begin(&mut t, A, "Offer");
    t.yes();
    choose(&mut t, "Thug");
    assert_eq!((t.asked().as_str(), t.life(A)), ("priority", 17));
}

/// Rule 121.3: who can't draw can't choose to, not even for what comes with it.
/// An empty library is no reason to refuse.
#[test]
#[ignore = "engine: the offer can be taken, and the rest of it happens"]
fn an_offer_to_draw() {
    let offer = instant(
        "Offer",
        &[],
        json!([{"may": {"do": [{"draw": {}}, {"gain_life": {"amount": 3}}]}}]),
    );
    let start = |field: &[&str]| {
        let mut t = game(vec![
            offer.clone(),
            law("Limit", "each_player", json!({"draw_limit": 0})),
        ])
        .library_size(A, 0)
        .field(B, field)
        .hand(A, &["Offer"])
        .start();
        begin(&mut t, A, "Offer");
        t
    };
    let mut t = start(&[]);
    t.yes();
    assert_eq!(t.life(A), 23);
    let mut t = start(&["Limit"]);
    if t.asked() == "may" {
        t.yes();
    }
    assert_eq!((t.asked().as_str(), t.life(A)), ("priority", 20));
}

/// Rule 121.2b: with a limit of one card nobody can choose to draw two.
#[test]
#[ignore = "engine: the offer can be taken, and the rest of it happens"]
fn an_offer_of_two_cards() {
    let offer = instant(
        "Offer",
        &[],
        json!([{"may": {"do": [{"draw": {"count": 2}}, {"gain_life": {"amount": 3}}]}}]),
    );
    let mut t = game(vec![offer, law("Limit", "each_player", json!({"draw_limit": 1}))])
        .field(B, &["Limit"])
        .hand(A, &["Offer"])
        .start();
    begin(&mut t, A, "Offer");
    if t.asked() == "may" {
        t.yes();
    }
    assert_eq!((t.asked().as_str(), t.life(A), t.hand_size(A)), ("priority", 20, 0));
}

/// Rule 101.2: a thief can't take a card that would not be drawn, and doesn't get
/// one when it can't draw itself.
#[test]
fn a_thief_and_a_limit() {
    for who in ["you", "each_opponent"] {
        let mut t = game(vec![
            thief("Thief"),
            law("Limit", who, json!({"draw_limit": 0})),
            draw("Peek", 1),
        ])
        .field(A, &["Thief", "Limit"])
        .hand(B, &["Peek"])
        .start();
        begin(&mut t, B, "Peek");
        assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 0), "{who}");
    }
}

/// From the rulings for Laboratory Maniac: who can't win does not lose either,
/// because nothing was drawn from the empty library.
#[test]
fn no_card_and_no_win() {
    let wins = enchantment(
        "Maniac",
        json!([{"rules_for": {
            "rules": [{"instead_of_draw": {"do": ["win_game"]}}],
            "if": {"at_least": [0, {"count_sel": {"cards_in": {"zone": "library", "who": "you"}}}]}
        }}]),
    );
    let mut t = game(vec![
        wins,
        law("Angel", "each_opponent", json!("cant_win")),
        draw("Think", 2),
    ])
    .library_size(A, 0)
    .field(A, &["Maniac"])
    .field(B, &["Angel"])
    .hand(A, &["Think"])
    .start();
    begin(&mut t, A, "Think");
    assert_eq!((t.asked().as_str(), t.game.result()), ("priority", None));
    assert!(!t.game.player(A).lost);
}

/// Two players win when they would draw from an empty library: the one whose turn
/// it is draws first.
#[test]
fn who_wins_first() {
    let wins = enchantment(
        "Maniac",
        json!([{"rules_for": {
            "rules": [{"instead_of_draw": {"do": ["win_game"]}}],
            "if": {"at_least": [0, {"count_sel": {"cards_in": {"zone": "library", "who": "you"}}}]}
        }}]),
    );
    for (turn, winner) in [(1, A), (2, B)] {
        let mut t = game(vec![wins.clone(), wheel(3)])
            .library_size(A, 1)
            .library_size(B, 2)
            .field(A, &["Maniac"])
            .field(B, &["Maniac"])
            .hand(A, &["Wheel"])
            .start();
        t.go_to_turn(turn, Step::PrecombatMain);
        begin(&mut t, A, "Wheel");
        assert_eq!(t.game.result(), Some(GameResult::Won(winner)));
    }
}

// ---- Dredge ----

/// Rule 113.6: a card in the graveyard that has lost its abilities can't be
/// dredged.
#[test]
#[ignore = "engine: a static ability that works in the graveyard is not lost there"]
fn dredge_without_abilities() {
    let jailer = enchantment(
        "Jailer",
        json!([{"static": {"in": ["graveyard"], "affects": "any", "gives": ["lose_all_abilities"]}}]),
    );
    let mut t = game(vec![jailer, thug("Thug", 1), dump(), draw("Peek", 1)])
        .library_size(A, 20)
        .on_top(A, &["Thug"])
        .field(B, &["Jailer"])
        .hand(A, &["Dump", "Peek"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    begin(&mut t, A, "Peek");
    assert_eq!((t.asked().as_str(), library(&t, A)), ("priority", 19));
}

/// Rules 614.6, 702.52a: the milled cards can go somewhere else. The dredged card
/// comes back all the same.
#[test]
fn dredge_and_exile() {
    let peace = enchantment(
        "Peace",
        json!([{"instead_of_graveyard": {"what": "any", "to": "exile"}}]),
    );
    let mut t = game(vec![
        with(peace, json!({"cost": "{0}"})),
        thug("Thug", 2),
        dump(),
        draw("Peek", 1),
    ])
    .library_size(A, 20)
    .on_top(A, &["Thug"])
    .hand(A, &["Dump", "Peek", "Peace"])
    .start();
    t.cast_and_resolve(A, "Dump", &[]);
    t.cast_and_resolve(A, "Peace", &[]);
    begin(&mut t, A, "Peek");
    choose(&mut t, "Thug");
    assert!(t.holds(A, "Thug"));
    // Two milled cards and the spell itself.
    assert_eq!((t.game.exile().len(), library(&t, A)), (3, 18));
}

/// Rule 605.1a: an ability that adds mana and draws a card uses the stack, and
/// that card can be dredged.
#[test]
fn mana_and_a_card() {
    let sphere = card(
        "Sphere",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}, {"draw": {}}]}}}
        ]}),
    );
    let mut t = game(vec![sphere, thug("Thug", 1), dump()])
        .library_size(A, 20)
        .on_top(A, &["Thug"])
        .field(A, &["Sphere"])
        .hand(A, &["Dump"])
        .start();
    t.cast_and_resolve(A, "Dump", &[]);
    t.activate(A, "Sphere", &[]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve();
    choose(&mut t, "Thug");
    assert!(t.holds(A, "Thug"));
    assert_eq!(t.game.player(A).mana.total(), 1);
}

/// A player who leaves while being asked: the others go on (rule 800.4a).
#[test]
fn leaving_instead_of_drawing() {
    let mut t = game(vec![thug("Thug", 1), dump(), wheel(1)])
        .players(3)
        .library_size(A, 9)
        .library_size(B, 9)
        .library_size(C, 9)
        .on_top(B, &["Thug"])
        .hand(A, &["Wheel"])
        .hand(B, &["Dump"])
        .hand(C, &[])
        .start();
    t.cast_and_resolve(B, "Dump", &[]);
    begin(&mut t, A, "Wheel");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("instead_of_draw", B));
    t.leave(B);
    assert_eq!((t.hand_size(A), t.hand_size(C)), (1, 1));
    assert_eq!(t.asked(), "priority");
}

// ---- Miracle ----

/// Rule 702.94a: also in the turn of an opponent, and a sorcery (rule 608.2g).
/// Taxes are added to the miracle cost (rule 118.9d).
#[test]
fn a_taxed_miracle() {
    let tax = enchantment(
        "Tax",
        json!([{"change_cost": {"spells": "any", "who": "any", "by": 1}}]),
    );
    for (rocks, works) in [(&["Rock", "Rock"][..], true), (&["Rock"][..], false)] {
        let mut t = game(vec![
            wonder("{1}"),
            tax.clone(),
            draw("Peek", 1),
            mana_rock("Rock", "{C}"),
        ])
        .library_size(A, 20)
        .library_size(B, 20)
        .on_top(A, &["Wonder"])
        .field(A, &[rocks, &["Rock"]].concat())
        .field(B, &["Tax"])
        .hand(A, &["Peek"])
        .start();
        t.go_to_turn(2, Step::Upkeep);
        begin(&mut t, A, "Peek");
        t.yes();
        t.until(|t| t.asked() != "priority" || t.game.stack().is_empty());
        if t.asked() == "may_cast" && !t.options().is_empty() {
            t.submit(t.options()[0].clone());
            t.whatever();
        }
        t.resolve_all();
        assert_eq!(t.life(A) == 25, works, "{rocks:?}");
        assert_eq!(t.holds(A, "Wonder"), !works);
    }
}

/// From the rulings: a card that leaves the hand before the ability resolves
/// can't be cast for its miracle cost.
#[test]
fn a_miracle_that_was_discarded() {
    let waste = instant("Waste", &[], json!([{"discard": {"count": 1}}]));
    let mut t = game(vec![wonder("{0}"), waste, draw("Peek", 1)])
        .library_size(A, 20)
        .on_top(A, &["Wonder"])
        .hand(A, &["Peek", "Waste"])
        .start();
    begin(&mut t, A, "Peek");
    t.yes();
    t.cast(A, "Waste", &[]);
    t.resolve();
    t.whatever();
    assert!(t.in_graveyard(A, "Wonder"));
    t.until(quiet);
    assert_eq!(t.life(A), 20);
    assert!(t.in_graveyard(A, "Wonder"));
}

/// Two cards for one, and the first of them is a miracle: the question comes
/// before the second card is drawn. For a stolen card, too.
#[test]
fn a_miracle_from_a_changed_draw() {
    let mut t = game(vec![wonder("{0}"), mind(), draw("Peek", 1)])
        .library_size(A, 20)
        .on_top(A, &["Wonder", "Wonder"])
        .field(A, &["Mind"])
        .hand(A, &["Peek"])
        .start();
    begin(&mut t, A, "Peek");
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("may", 1));
    t.no();
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 2));

    let mut t = game(vec![wonder("{0}"), thief("Thief"), draw("Peek", 1)])
        .library_size(A, 20)
        .on_top(A, &["Wonder"])
        .field(A, &["Thief"])
        .hand(B, &["Peek"])
        .start();
    begin(&mut t, B, "Peek");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
    t.yes();
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 25);
}

/// Rule 702.61a: with a split second spell on the stack the miracle still
/// triggers, but nobody can cast it while that is there.
#[test]
fn a_miracle_in_the_hand_of_someone_who_cannot_cast() {
    let mut t = game(vec![
        wonder("{0}"),
        law("Silence", "each_opponent", json!({"cant_cast": {}})),
        draw("Peek", 1),
    ])
    .library_size(B, 20)
    .on_top(B, &["Wonder"])
    .field(A, &["Silence"])
    .start();
    t.until(|t| t.asked() == "may");
    assert_eq!((t.game.turn(), t.game.step()), (2, Step::Draw));
    t.yes();
    t.until(|t| quiet(t) || t.asked() == "may_cast");
    assert_ne!(t.asked(), "may_cast");
    assert!(t.holds(B, "Wonder"));
}

/// Rule 702.94a: a creature with miracle shows itself, and an enchantment that
/// watches the first card sees the same card.
#[test]
fn shown_twice() {
    let etchings = json!([{"as_drawn": {"first": true, "do": [
        {"reveal": "that"},
        {"if": {"is": {"matches": ["that", {"type": "sorcery"}]}, "then": [
            {"when_you_do": {"effects": [{"draw": {}}]}}
        ]}}
    ]}}]);
    let mut t = game(vec![enchantment("Etchings", etchings), wonder("{0}"), draw("Peek", 1)])
        .library_size(A, 20)
        .on_top(A, &["Wonder", "Wonder"])
        .field(A, &["Etchings", "Etchings"])
        .hand(A, &["Peek"])
        .start();
    begin(&mut t, A, "Peek");
    assert_eq!(t.asked(), "may");
    t.yes();
    t.until(|t| t.asked() == "may_cast" || quiet(t));
    assert_eq!(t.asked(), "may_cast");
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (25, 2));
}

/// Rules 702.94a, 709.4: miracle given to instant cards in the hand lets a player
/// cast either half of a split card.
#[test]
fn a_split_miracle() {
    let half = |name: &str, n: i32| {
        with(
            instant(name, &[], json!([{"gain_life": {"amount": n}}])),
            json!({"cost": "{9}"}),
        )
    };
    let split = json!({"name": "Two", "layout": "split", "faces": [half("Left", 1), half("Right", 2)]});
    let historian = enchantment(
        "Historian",
        json!([{"static": {"in": ["hand"], "affects": {"all": [{"type": "instant"}, {"controller": "you"}]},
            "gives": [{"add_keyword": {"miracle": "{0}"}}]}}]),
    );
    for (n, life) in [(0, 21), (1, 22)] {
        let mut t = game(vec![split.clone(), historian.clone(), draw("Peek", 1)])
            .on_top(A, &["Two"])
            .field(A, &["Historian"])
            .hand(A, &["Peek"])
            .start();
        begin(&mut t, A, "Peek");
        t.yes();
        t.until(|t| t.asked() == "may_cast" || quiet(t));
        // Each half, or neither.
        assert_eq!(
            (t.asked().as_str(), t.options().len()),
            ("may_cast", 3),
            "{:?}",
            t.options()
        );
        t.submit(t.options()[n].clone());
        t.whatever();
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// Rule 118.9d: kicker can be paid on top of the miracle cost.
#[test]
fn a_kicked_miracle() {
    let kicked = with(
        instant(
            "Wonder",
            &[],
            json!([{"gain_life": {"amount": 1}}, {"if": {"is": "kicked", "then": [{"gain_life": {"amount": 4}}]}}]),
        ),
        json!({"cost": "{9}", "kicker": "{1}", "keywords": [{"miracle": "{1}"}]}),
    );
    let mut t = game(vec![kicked, draw("Peek", 1), mana_rock("Rock", "{C}")])
        .on_top(A, &["Wonder"])
        .field(A, &["Rock", "Rock"])
        .hand(A, &["Peek"])
        .start();
    begin(&mut t, A, "Peek");
    t.yes();
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 25);
}
