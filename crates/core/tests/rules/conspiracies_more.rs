//! Conspiracies (rules 315 and 702.106) with older rules: wishes, companions,
//! split second, controlled players, creatures on the stack and too small decks.

use crate::picking::choose;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn plot(name: &str, fields: Json) -> Json {
    with(
        card(name, json!({"types": ["conspiracy"], "cost": null, "colors": []})),
        fields,
    )
}
fn agenda(name: &str, ability: Json) -> Json {
    plot(name, json!({"keywords": ["hidden_agenda"], "abilities": [ability]}))
}
/// Your creatures with the chosen name.
fn mine() -> Json {
    json!({"all": [{"type": "creature"}, {"controller": "you"}, {"chosen": "name"}]})
}
fn grow(name: &str, by: i32) -> Json {
    agenda(
        name,
        json!({"static": {"affects": mine(), "gives": [{"add_pt": [by, 0]}]}}),
    )
}
/// "Each creature you control with the chosen name enters with an additional
/// +1/+1 counter on it."
fn ready() -> Json {
    let enters = json!({"enters_with": {"counters": [["+1/+1", 1]]}});
    agenda("Ready", json!({"static": {"affects": mine(), "gives": [enters]}}))
}
/// "Whenever you cast a spell with the chosen name, you gain 1 life."
fn gain() -> Json {
    let cast = json!({"casts_spell": {"what": {"chosen": "name"}}});
    agenda("Gain", trigger(cast, json!([{"gain_life": {"amount": 1}}])))
}
fn free(name: &str) -> Json {
    with(creature(name, 1, 1), json!({"cost": "{0}"}))
}
fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
fn keep_all(t: &mut Table) {
    while t.asked() == "mulligan" {
        t.submit(Choice::Keep);
    }
}
/// Everybody plays `deck`, and A has these cards in the sideboard.
fn begin_with(cards: Vec<Json>, deck: &[(&str, u32)], side: &[&str], players: usize) -> Table {
    let deck: Vec<(String, u32)> = deck.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let mut seats = vec![];
    for p in 0..players {
        let own = if p == 0 { side } else { &[] };
        seats.push(SeatCards {
            deck: deck.clone(),
            commanders: vec![],
            sideboard: own.iter().map(|n| (n.to_string(), 1)).collect(),
            ..SeatCards::default()
        });
    }
    let config = GameConfig {
        first_player: Some(A),
        ..GameConfig::default()
    };
    let game = Game::with_seats(game(cards).db(), config, &seats, 1).unwrap();
    Table { game, log: vec![] }
}
/// The same with all of these conspiracies in use, each of them for this name.
fn begin(mut cards: Vec<Json>, deck: &[(&str, u32)], plots: &[(&str, &str)]) -> Table {
    cards.extend([free("Bear"), free("Wolf")]);
    let side: Vec<&str> = plots.iter().map(|p| p.0).collect();
    let mut t = begin_with(cards, deck, &side, 2);
    for (plot, name) in plots {
        choose(&mut t, plot);
        word(&mut t, name);
    }
    keep_all(&mut t);
    t.to(Step::PrecombatMain);
    t
}
/// The conspiracy of A with this name, also if it is face down.
fn find(t: &Table, name: &str) -> ObjectId {
    let view = t.game.view(A);
    let is = |c: &&CardView| c.now.name == name || c.secret.is_some_and(|s| t.game.db().card(s).name == name);
    view.players[0].command.iter().find(is).unwrap().id
}
fn turn_up(t: &Table, name: &str) -> Option<Choice> {
    let id = find(t, name);
    let is = |c: &&Choice| matches!(c, Choice::Special { object, .. } if *object == id);
    t.options().iter().find(is).cloned()
}
fn reveal(t: &mut Table, name: &str) {
    let up = turn_up(t, name).expect("it can be turned face up");
    t.submit(up);
}

/// Rule 315.3: a conspiracy that wasn't put into the command zone can't be
/// brought into the game.
#[test]
fn wishes_dont_find_them() {
    let from = json!({"cards_in": {"zone": "outside", "who": "you", "filter": "any"}});
    let wish = instant(
        "Wish",
        &[],
        json!([{"pick": {"from": from, "up_to": true}}, {"return_to_hand": "last"}]),
    );
    let cards = vec![wish, grow("Secret", 1), free("Bear")];
    let mut t = begin_with(cards, &[("Wish", 20)], &["Secret", "Bear"], 2);
    t.submit(Choice::Done);
    keep_all(&mut t);
    t.to(Step::PrecombatMain);
    t.cast(A, "Wish", &[]);
    t.resolve();
    let options: Vec<String> = t.options().iter().map(|c| format!("{c:?}")).collect();
    assert_eq!(options.len(), 2, "only the Bear, or nothing: {options:?}");
    choose(&mut t, "Bear");
    assert!(t.holds(A, "Bear"));
}

/// Rule 607.2d: each of them knows only its own name, also two of the same kind.
#[test]
fn each_has_its_own_name() {
    let mut t = begin(
        vec![grow("One", 1), grow("Two", 2)],
        &[("Bear", 10), ("Wolf", 10)],
        &[("One", "Bear"), ("Two", "Wolf")],
    );
    for name in ["Bear", "Wolf"] {
        assert!(t.holds(A, name), "seed without a {name}");
        t.cast_and_resolve(A, name, &[]);
    }
    reveal(&mut t, "One");
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((2, 1), (1, 1)));
    // The other one is still a secret.
    let seen = t.game.view(B).players[0].command.clone();
    assert_eq!(seen.iter().filter(|c| c.chosen.is_some()).count(), 1);
    reveal(&mut t, "Two");
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((2, 1), (3, 1)));
}

/// Rule 116.2j: turning it up doesn't use the stack, so it is in time for a
/// creature that is still a spell, but too late for what triggers on casting it.
#[test]
fn while_the_spell_waits() {
    let mut t = begin(
        vec![ready(), gain()],
        &[("Bear", 20)],
        &[("Ready", "Bear"), ("Gain", "Bear")],
    );
    t.cast(A, "Bear", &[]);
    reveal(&mut t, "Gain");
    assert_eq!((t.game.stack().len(), t.life(A)), (1, 20));
    reveal(&mut t, "Ready");
    assert_eq!((t.player_to_act(), t.game.stack().len()), (A, 1));
    t.resolve();
    assert_eq!(t.pt("Bear"), (2, 2));
    t.cast(A, "Bear", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 702.61b: special actions are possible while a spell with split second
/// is on the stack.
#[test]
fn during_split_second() {
    let fast = with(
        instant("Fast", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"keywords": ["split_second"]}),
    );
    let mut t = begin(
        vec![fast, grow("Secret", 1)],
        &[("Fast", 10), ("Bear", 10)],
        &[("Secret", "Bear")],
    );
    t.cast_and_resolve(A, "Bear", &[]);
    t.cast(A, "Fast", &[]);
    assert!(!t.castable("Fast"));
    reveal(&mut t, "Secret");
    assert_eq!((t.pt("Bear"), t.game.stack().len()), ((2, 1), 1));
}

/// Rules 724.3 and 724.5: whoever controls a player sees what that player can
/// see, and decides about their special actions.
#[test]
fn under_somebody_elses_control() {
    let mind = instant(
        "Mind",
        &[json!({"player": "any"})],
        json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]),
    );
    let mut t = begin(
        vec![mind, grow("Secret", 1)],
        &[("Mind", 10), ("Bear", 10)],
        &[("Secret", "Bear")],
    );
    let id = find(&t, "Secret");
    let sees = |t: &Table| {
        let c = t.game.view(B).card(id).unwrap().clone();
        (c.secret.is_some(), c.chosen.is_some())
    };
    assert_eq!(sees(&t), (false, false));
    t.give_priority(B);
    t.cast_and_resolve(B, "Mind", &[Target::Player(A)]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.player_to_act(), t.asked_player()), (A, B));
    assert_eq!(sees(&t), (true, true));
    reveal(&mut t, "Secret");
    assert!(turn_up(&t, "Secret").is_none());
}

/// Rules 103.2b and 103.2e: companions are shown first, then conspiracies
/// start in the command zone, and then everybody draws.
#[test]
fn after_the_companion() {
    let friend = with(
        creature("Friend", 3, 3),
        json!({"companion": {"every": {"type": "creature"}}, "cost": "{3}"}),
    );
    let cards = vec![friend, grow("Secret", 1), free("Bear")];
    let mut t = begin_with(cards, &[("Bear", 20)], &["Friend", "Secret"], 2);
    assert_eq!(t.asked(), "companion");
    choose(&mut t, "Friend");
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("conspiracy", 0));
    choose(&mut t, "Secret");
    word(&mut t, "Bear");
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("mulligan", 7));
    assert!(t.game.view(B).players[0].companion.is_some());
}

/// Rule 702.106e: only the ones of the player who leaves are shown.
#[test]
fn when_somebody_leaves() {
    let cards = || vec![grow("Secret", 1), free("Bear")];
    let secret = |t: &Table| {
        let card = t.game.db().find("Secret").unwrap();
        t.log
            .iter()
            .any(|e| matches!(e, Event::Revealed { card: c, .. } if *c == card))
    };
    for (who, shown) in [(A, true), (B, false)] {
        let mut t = begin_with(cards(), &[("Bear", 20)], &["Secret"], 3);
        choose(&mut t, "Secret");
        word(&mut t, "Bear");
        keep_all(&mut t);
        t.to(Step::PrecombatMain);
        t.leave(who);
        assert!(t.game.result().is_none());
        assert_eq!(secret(&t), shown, "{who:?}");
    }
}

/// "If you have fewer cards in your deck than you must draw as the game begins,
/// you'll lose the game when state-based actions are checked during the upkeep
/// of the first turn."
#[test]
fn not_enough_cards() {
    let more = plot("More", json!({"beginning": {"more_hands": 1}}));
    let mut t = begin_with(vec![more, free("Bear")], &[("Bear", 13)], &["More"], 2);
    choose(&mut t, "More");
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("choose_pile", 13));
    word(&mut t, "the first pile");
    assert_eq!((t.hand_size(A), t.game.player(A).library.len()), (7, 6));
    while t.game.result().is_none() && t.asked() == "mulligan" {
        t.submit(Choice::Keep);
    }
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
}

/// It is no permanent: nothing that is about permanents touches it, and an
/// effect that looks at your permanents doesn't count it.
#[test]
fn no_permanent() {
    let calm = plot(
        "Calm",
        json!({"abilities": [{"rules_for": {"rules": [{"extra_lands": 1}]}}]}),
    );
    let sweep = instant(
        "Sweep",
        &[],
        json!([
            {"gain_life": {"amount": {"count": "any"}}},
            {"destroy": {"each": "any"}}
        ]),
    );
    let field = card("Field", json!({"types": ["land"]}));
    let cards = vec![calm, sweep, field, free("Bear")];
    let mut t = begin_with(cards, &[("Sweep", 10), ("Field", 10)], &["Calm"], 2);
    choose(&mut t, "Calm");
    keep_all(&mut t);
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Sweep", &[]);
    assert_eq!(t.life(A), 20);
    assert_eq!(t.game.name(find(&t, "Calm")), "Calm");
    // And it goes on acting.
    for _ in 0..2 {
        let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
        t.submit(land.expect("two lands each turn"));
    }
    assert!(!t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
}
