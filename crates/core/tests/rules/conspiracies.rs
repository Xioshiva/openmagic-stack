//! Conspiracies (rules 315, 702.106 and 905.4).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn plot(name: &str, fields: Json) -> Json {
    with(
        card(name, json!({"types": ["conspiracy"], "cost": null, "colors": []})),
        fields,
    )
}
/// "Hidden agenda. Creatures you control with the chosen name get +1/+0."
fn secret() -> Json {
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}, {"chosen": "name"}]});
    let grow = json!({"static": {"affects": mine, "gives": [{"add_pt": [1, 0]}]}});
    plot("Secret", json!({"keywords": ["hidden_agenda"], "abilities": [grow]}))
}
/// "Whenever you cast a spell, you gain 1 life."
fn open() -> Json {
    let gain = trigger(
        json!({"casts_spell": {"what": "any"}}),
        json!([{"gain_life": {"amount": 1}}]),
    );
    plot("Open", json!({"abilities": [gain]}))
}
fn cards(more: Vec<Json>) -> Vec<Json> {
    let free = |name: &str| with(creature(name, 1, 1), json!({"cost": "{0}"}));
    let basic = json!({"types": ["land"], "supertypes": ["basic"]});
    let mut all = vec![
        free("Bear"),
        free("Wolf"),
        with(mana_rock("Forest", "{G}"), basic.clone()),
        with(mana_rock("Island", "{U}"), basic),
    ];
    all.extend(more);
    all
}

/// Everybody plays the same deck. These cards are in the sideboards of A and B.
fn begin(more: Vec<Json>, deck: &[(&str, u32)], side: [&[(&str, u32)]; 2], seed: u64) -> Table {
    let names = |all: &[(&str, u32)]| all.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let seats = side.map(|side| SeatCards {
        deck: names(deck),
        sideboard: names(side),
        ..SeatCards::default()
    });
    let config = GameConfig {
        first_player: Some(A),
        ..GameConfig::default()
    };
    let game = Game::with_seats(game(cards(more)).db(), config, &seats, seed).unwrap();
    Table { game, log: vec![] }
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
fn keep_all(t: &mut Table) {
    while t.asked() == "mulligan" {
        t.submit(Choice::Keep);
    }
}
const BEARS: &[(&str, u32)] = &[("Bear", 10), ("Wolf", 10)];

/// Any number of them start in the command zone, and the others stay outside.
#[test]
fn chosen_before_the_game() {
    let mut t = begin(
        vec![open(), secret()],
        BEARS,
        [&[("Open", 2), ("Bear", 1)], &[("Open", 1)]],
        1,
    );
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("conspiracy", A));
    assert_eq!(t.hand_size(A), 0);
    choose(&mut t, "Open");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("conspiracy", A));
    choose(&mut t, "Open");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("conspiracy", B));
    t.submit(Choice::Done);
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("mulligan", 7));
    keep_all(&mut t);
    let commands = |p: usize| t.game.view(A).players[p].command.len();
    assert_eq!((commands(0), commands(1)), (2, 0));
    t.to(Step::PrecombatMain);
    let bear = if t.holds(A, "Bear") { "Bear" } else { "Wolf" };
    t.cast_and_resolve(A, bear, &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 20));
}

#[test]
fn never_in_a_deck() {
    let deck = vec![("Open".to_string(), 1)];
    let db = game(cards(vec![open()])).db();
    let err = Game::new(db, GameConfig::default(), &[deck.clone(), deck], 1).unwrap_err();
    assert!(err.contains("Open"), "{err}");
}

/// The name is a secret, and so is the card. Nothing happens until it is turned
/// face up, which its owner may do whenever they have priority.
#[test]
fn hidden_agenda() {
    let mut t = begin(vec![secret()], BEARS, [&[("Secret", 1)], &[]], 1);
    choose(&mut t, "Secret");
    assert_eq!(t.asked(), "choose");
    word(&mut t, "Bear");
    keep_all(&mut t);
    let seen_by = |t: &Table, p: PlayerId| t.game.view(p).players[0].command[0].clone();
    let (own, other) = (seen_by(&t, A), seen_by(&t, B));
    assert!(own.secret.is_some() && own.chosen.is_some());
    assert!(other.secret.is_none() && other.chosen.is_none());
    assert_eq!(other.now.name, "");
    // Nobody could read it in what happened.
    assert!(!t.log.iter().any(|e| format!("{e:?}").contains("Bear")));

    t.to(Step::PrecombatMain);
    t.until(|t| t.holds(A, "Bear") && t.game.active_player() == A && t.has_priority());
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.pt("Bear"), (1, 1));
    t.pass();
    assert_eq!(t.player_to_act(), B);
    let turn_up = |t: &Table| {
        let is = |c: &&Choice| {
            matches!(
                c,
                Choice::Special {
                    action: SpecialAction::TurnFaceUp,
                    ..
                }
            )
        };
        t.options().iter().find(is).cloned()
    };
    assert_eq!(turn_up(&t), None);
    t.until(|t| t.has_priority() && t.player_to_act() == A);
    let up = turn_up(&t).expect("A can turn it face up");
    t.submit(up);
    assert_eq!(t.player_to_act(), A);
    assert_eq!(t.pt("Bear"), (2, 1));
    let other = seen_by(&t, B);
    assert_eq!((other.now.name.as_str(), other.chosen.is_some()), ("Secret", true));
    assert_eq!(turn_up(&t), None);
}

/// Double agenda: two different names.
#[test]
fn double_agenda() {
    let both = with(secret(), json!({"name": "Both", "keywords": ["double_agenda"]}));
    let mut t = begin(vec![both], BEARS, [&[("Both", 1)], &[]], 1);
    choose(&mut t, "Both");
    word(&mut t, "Bear");
    assert!(!t.options().contains(&Choice::Word("Bear".into())));
    word(&mut t, "Wolf");
    keep_all(&mut t);
    let chosen = t.game.view(A).players[0].command[0].chosen.clone().unwrap();
    assert_eq!(chosen.names, ["Bear", "Wolf"]);
}

/// Rule 702.106e: everybody sees them at the end.
#[test]
fn shown_at_the_end() {
    let mut t = begin(vec![secret()], BEARS, [&[("Secret", 1)], &[]], 1);
    choose(&mut t, "Secret");
    word(&mut t, "Bear");
    keep_all(&mut t);
    let card = t.game.db().find("Secret").unwrap();
    t.leave(A);
    let shown = |e: &Event| matches!(e, Event::Revealed { card: c, .. } if *c == card);
    assert!(t.log.iter().any(shown));
}

/// "You are the starting player." If both say so, one of them is, at random.
#[test]
fn power_play() {
    let first = || plot("First", json!({"beginning": {"starts": true}}));
    let mut t = begin(vec![first()], BEARS, [&[], &[("First", 1)]], 1);
    choose(&mut t, "First");
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("mulligan", B));
    keep_all(&mut t);
    assert_eq!((t.game.active_player(), t.game.turn()), (B, 1));

    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let mut t = begin(vec![first()], BEARS, [&[("First", 1)], &[("First", 1)]], seed);
        choose(&mut t, "First");
        choose(&mut t, "First");
        seen.insert(t.player_to_act());
    }
    assert_eq!(seen.len(), 2);
}

/// Another hand of seven cards. One is kept, and the other goes back before
/// mulligans.
#[test]
fn backup_plan() {
    let more = plot("More", json!({"beginning": {"more_hands": 1}}));
    let mut t = begin(vec![more], BEARS, [&[("More", 2)], &[]], 1);
    choose(&mut t, "More");
    choose(&mut t, "More");
    // Three hands: two of them are compared, and then the better one with the last.
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("choose_pile", 20));
    word(&mut t, "the second pile");
    assert_eq!(t.asked(), "choose_pile");
    word(&mut t, "the first pile");
    assert_eq!((t.asked().as_str(), t.hand_size(A), t.hand_size(B)), ("mulligan", 7, 7));
    assert_eq!(t.game.player(A).library.len(), 13);
}

/// "Your starting deck can't have basic land cards and your starting hand size
/// is five. Exile a card from your hand: This turn, you may play basic lands
/// from outside the game."
#[test]
fn realm() {
    let basic = json!({"all": [{"supertype": "basic"}, {"type": "land"}]});
    let may = json!({"may_play": {"from": "outside", "what": basic}});
    let exile = json!({"activated": {"cost": [{"exile": {"from": "hand"}}], "from": "command", "do": {"effects": [
        {"rules_for": {"rules": [may], "until": "end_of_turn"}}
    ]}}});
    let begins = json!({"deck": {"every": {"not": basic}}, "hand": 5, "endless": ["Forest", "Island"]});
    let realm = || plot("Realm", json!({"beginning": begins, "abilities": [exile]}));
    let lands = begin(vec![realm()], &[("Forest", 1), ("Bear", 20)], [&[("Realm", 1)], &[]], 1);
    assert_eq!(lands.asked(), "mulligan");

    let mut t = begin(vec![realm()], BEARS, [&[("Realm", 1)], &[]], 1);
    choose(&mut t, "Realm");
    assert_eq!((t.hand_size(A), t.hand_size(B)), (5, 7));
    // Mulligans go down from there.
    t.submit(Choice::Mulligan);
    t.submit(Choice::Keep);
    assert_eq!((t.player_to_act(), t.hand_size(A)), (A, 5));
    t.submit(Choice::Keep);
    let c = t.options()[0].clone();
    t.submit(c);
    t.to(Step::PrecombatMain);
    assert_eq!(t.hand_size(A), 4);
    let land = |t: &Table, name: &str| {
        let is = |c: &&Choice| matches!(c, Choice::PlayLand(id) if t.game.name(*id) == name);
        t.options().iter().find(is).cloned()
    };
    assert_eq!(land(&t, "Forest"), None);
    let id = t.in_command(A, "Realm").unwrap();
    let use_it = t.activations_of(id).pop().expect("it works from the command zone");
    t.submit(use_it);
    while t.asked() != "priority" {
        t.whatever();
    }
    t.resolve();
    let forest = land(&t, "Forest").expect("a basic land from outside the game");
    assert!(land(&t, "Island").is_some());
    t.submit(forest);
    t.resolve_all();
    assert!(t.lives("Forest"));
    // There are as many as they need, but only one can be played each turn.
    let outside = &t.game.player(A).outside;
    let forests = outside.iter().filter(|id| t.game.name(**id) == "Forest").count();
    assert_eq!((forests, land(&t, "Island")), (1, None));
}

/// "At the beginning of your first upkeep", "each other player's first upkeep"
/// and "the first upkeep" of the game.
#[test]
fn first_upkeeps() {
    let at = |whose: &str, who: &str, amount: u32| {
        json!({"triggered": {"when": {"step_begins": {"step": "upkeep", "whose": whose}}, "while": {"first_upkeep": who},
            "do": {"effects": [{"gain_life": {"amount": amount}}]}}})
    };
    let all = json!([
        at("you", "you", 1),
        at("opponent", "that_player", 10),
        at("any", "each_player", 100)
    ]);
    let plots = plot("Dawn", json!({"abilities": all}));
    let mut t = begin(vec![plots], &[("Bear", 40)], [&[("Dawn", 1)], &[]], 1);
    choose(&mut t, "Dawn");
    keep_all(&mut t);
    while t.asked() != "priority" {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.life(A), 121);
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.life(A), 131);
    t.go_to_turn(4, Step::Draw);
    assert_eq!(t.life(A), 131);
}

/// "As long as every card in your card pool started the game in your library or
/// in the command zone": basic lands are not part of a card pool.
#[test]
fn the_whole_pool() {
    let grow = json!({"static": {"affects": {"controller": "you"}, "if": "pool_used", "gives": [{"add_pt": [1, 0]}]}});
    let knit = || plot("Knit", json!({"abilities": [grow]}));
    for (side, power) in [
        (&[("Knit", 1), ("Forest", 3)][..], 2),
        (&[("Knit", 1), ("Wolf", 1)][..], 1),
    ] {
        let mut t = begin(vec![knit()], &[("Bear", 40)], [side, &[]], 1);
        choose(&mut t, "Knit");
        keep_all(&mut t);
        t.to(Step::PrecombatMain);
        t.cast_and_resolve(A, "Bear", &[]);
        assert_eq!(t.pt("Bear"), (power, 1));
    }
}

/// A saved game goes on as before, with the secret.
#[test]
fn saved_with_an_agenda() {
    let mut t = begin(vec![secret()], BEARS, [&[("Secret", 1)], &[]], 1);
    choose(&mut t, "Secret");
    word(&mut t, "Wolf");
    let saved = serde_json::to_string(&t.game).unwrap();
    let mut again: Game = serde_json::from_str(&saved).unwrap();
    again.attach_db(t.game.db().clone()).unwrap();
    assert_eq!(serde_json::to_string(&again).unwrap(), saved);
    assert_eq!(again.view(A), t.game.view(A));
}
