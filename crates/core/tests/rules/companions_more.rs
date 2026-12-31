//! Companions (rule 702.139) with older rules: wishes, controlled players, taxes, several
//! players, players who leave, and cards that are a companion for only a part of the deck.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn free(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn wish() -> Json {
    let outside = json!({"cards_in": {"zone": "outside", "who": "you", "filter": "any"}});
    let effects = json!([
        {"pick": {"from": outside, "up_to": true, "reveal": true}}, {"return_to_hand": "picked"}]);
    free("Wish", &[], effects)
}
fn cards(rule: Json) -> Vec<Json> {
    let more = json!({"change_cost": {"spells": "any", "by": 5}});
    let control = json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]);
    let discard = json!([{"discard": {"who": {"target": 0}, "count": 9}}]);
    vec![
        with(
            creature("Friend", 2, 2),
            json!({"cost": "{1}", "companion": rule, "keywords": ["flash"]}),
        ),
        with(mana_rock("Vault", "{3}"), json!({"types": ["land"]})),
        wish(),
        free("Mind", &[json!({"player": "any"})], control),
        free("Rot", &[json!({"player": "any"})], discard),
        card(
            "Tax",
            json!({"types": ["enchantment"], "keywords": ["flash"], "abilities": [more]}),
        ),
        creature("Bear", 2, 2),
        keywords(creature("Shifter", 2, 2), &["changeling"]),
        with(creature("Cat", 2, 2), json!({"subtypes": ["Cat"]})),
    ]
}
/// The Friend is outside the game for each of these players.
fn begin(rule: Json, decks: &[&[(&str, u32)]], owners: &[PlayerId]) -> Table {
    let seat = |(i, deck): (usize, &&[(&str, u32)])| SeatCards {
        deck: deck.iter().map(|(n, c)| (n.to_string(), *c)).collect(),
        sideboard: if owners.contains(&PlayerId(i as u8)) {
            vec![("Friend".to_string(), 1)]
        } else {
            vec![]
        },
        ..SeatCards::default()
    };
    let seats: Vec<_> = decks.iter().enumerate().map(seat).collect();
    let config = GameConfig {
        first_player: Some(A),
        ..GameConfig::default()
    };
    let game = Game::with_seats(game(cards(rule)).db(), config, &seats, 1).unwrap();
    Table { game, log: vec![] }
}
/// Everybody shows theirs and keeps, and it is the first main phase.
fn all_show(t: &mut Table) {
    while t.asked() == "companion" {
        t.submit(t.options()[0].clone());
    }
    while t.asked() == "mulligan" {
        t.submit(Choice::Keep);
    }
    t.to(Step::PrecombatMain);
}
fn play_a_vault(t: &mut Table) {
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    let land = t.options().iter().find(land).unwrap().clone();
    t.submit(land);
}
fn special(t: &Table) -> Option<Choice> {
    let is = |c: &&Choice| {
        let companion = SpecialAction::Companion;
        matches!(c, Choice::Special { action, .. } if *action == companion)
    };
    t.options().iter().find(is).cloned()
}
fn take_it(t: &mut Table) {
    let c = special(t).expect("they can pay for it");
    t.submit(c);
    while t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}
fn shown(t: &Table, p: PlayerId) -> bool {
    t.game.view(B).players[p.0 as usize].companion.is_some()
}
fn any() -> Json {
    json!({"every": "any"})
}

/// It is still outside the game: a wish can bring it, and then there is nothing to pay for.
#[test]
fn a_wish_for_the_companion() {
    let deck: &[(&str, u32)] = &[("Vault", 10), ("Wish", 10)];
    let mut t = begin(any(), &[deck, deck], &[A]);
    all_show(&mut t);
    play_a_vault(&mut t);
    assert!(special(&t).is_some());
    t.cast(A, "Wish", &[]);
    t.resolve();
    let c = t.options()[0].clone();
    assert!(matches!(c, Choice::Object(id) if t.game.name(id) == "Friend"));
    t.submit(c);
    assert!(t.holds(A, "Friend") && special(&t).is_none() && !shown(&t, A));
}

/// Rule 702.139a: once during the game, wherever the card goes afterwards.
#[test]
fn only_once() {
    let deck: &[(&str, u32)] = &[("Vault", 10), ("Rot", 10)];
    let mut t = begin(any(), &[deck, deck], &[A]);
    all_show(&mut t);
    play_a_vault(&mut t);
    take_it(&mut t);
    assert!(t.object("Vault").tapped);
    t.cast(A, "Rot", &[Target::Player(A)]);
    t.resolve();
    assert!(t.in_graveyard(A, "Friend"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(special(&t).is_none() && !shown(&t, A));
}

/// It is a special action and no spell, so it costs {3} whatever spells cost.
#[test]
fn a_tax_on_spells() {
    let deck: &[(&str, u32)] = &[("Vault", 10), ("Tax", 10)];
    let mut t = begin(any(), &[deck, deck], &[A]);
    all_show(&mut t);
    t.cast_and_resolve(A, "Tax", &[]);
    play_a_vault(&mut t);
    take_it(&mut t);
    assert!(t.holds(A, "Friend"));
}

/// Only in their own main phase with an empty stack, even if the card has flash.
#[test]
fn when_they_can_take_it() {
    let deck: &[(&str, u32)] = &[("Vault", 10), ("Bear", 10)];
    let mut t = begin(any(), &[deck, deck], &[A, B]);
    all_show(&mut t);
    assert!(shown(&t, A) && shown(&t, B));
    play_a_vault(&mut t);
    let me = special(&t).unwrap();
    assert!(matches!(&me, Choice::Special { object, .. } if t.game.object(*object).unwrap().owner == A));
    t.cast(A, "Bear", &[]);
    assert!(special(&t).is_none(), "something is on the stack");
    t.resolve();
    assert!(special(&t).is_some());
    t.to(Step::BeginCombat);
    assert!(special(&t).is_none());
    t.to(Step::PostcombatMain);
    assert!(special(&t).is_some());
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(special(&t).is_none(), "the turn of B");
}

/// Rule 724.5: it is an action that the player could take, so whoever controls them can,
/// with their mana. The card is known to everybody (724.4 is about other cards).
#[test]
fn for_a_controlled_player() {
    let mine: &[(&str, u32)] = &[("Vault", 10), ("Mind", 10)];
    let theirs: &[(&str, u32)] = &[("Vault", 20)];
    let mut t = begin(any(), &[mine, theirs], &[B]);
    all_show(&mut t);
    t.cast(A, "Mind", &[Target::Player(B)]);
    t.resolve();
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((t.player_to_act(), t.asked_player()), (B, A));
    play_a_vault(&mut t);
    take_it(&mut t);
    assert!(t.holds(B, "Friend") && !t.holds(A, "Friend"));
}

/// Rule 103.2b: the first player shows theirs first, and everybody can say no.
#[test]
fn one_after_the_other() {
    let deck: &[(&str, u32)] = &[("Vault", 20)];
    let mut t = begin(any(), &[deck, deck, deck], &[A, B, C]);
    for (p, shows) in [(A, false), (B, true), (C, false)] {
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("companion", p));
        let c = if shows { t.options()[0].clone() } else { Choice::Done };
        t.submit(c);
    }
    assert_eq!([A, B, C].map(|p| shown(&t, p)), [false, true, false]);
    assert_eq!([A, B, C].map(|p| t.hand_size(p)), [7, 7, 7]);
}

/// Somebody who leaves takes theirs with them (rule 800.4a), and also before the game the
/// others go on.
#[test]
fn somebody_leaves() {
    let deck: &[(&str, u32)] = &[("Vault", 20)];
    let mut t = begin(any(), &[deck, deck, deck], &[A, B, C]);
    t.submit(t.options()[0].clone());
    t.leave(B);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("companion", C));
    t.submit(t.options()[0].clone());
    all_show(&mut t);
    assert_eq!(t.game.active_player(), A);
    play_a_vault(&mut t);
    take_it(&mut t);
    assert!(t.holds(A, "Friend"));
}

/// Every card has the creature types of changeling also in the deck (rule 702.73a).
#[test]
fn a_deck_with_a_changeling() {
    let cats = json!({"every": {"any_of": [{"not": {"type": "creature"}}, {"subtype": "Cat"}]}});
    let fits: &[(&str, u32)] = &[("Vault", 10), ("Cat", 5), ("Shifter", 5)];
    let t = begin(cats.clone(), &[fits, fits], &[A]);
    assert_eq!(t.asked(), "companion");
    let not: &[(&str, u32)] = &[("Vault", 10), ("Cat", 5), ("Bear", 1), ("Shifter", 4)];
    let t = begin(cats, &[not, not], &[A]);
    assert_ne!(t.asked(), "companion");
}

/// The rule is only about the starting deck, not about the sideboard or the companion
/// itself (rule 702.139b), and it does nothing in the deck.
#[test]
fn only_the_starting_deck() {
    let lands = json!({"every": {"type": "land"}});
    let deck: &[(&str, u32)] = &[("Vault", 20)];
    let t = begin(lands.clone(), &[deck, deck], &[A]);
    assert_eq!(t.asked(), "companion");
    let deck: &[(&str, u32)] = &[("Friend", 20), ("Bear", 10)];
    let t = begin(lands, &[deck, deck], &[]);
    assert_eq!(t.asked(), "mulligan");
}
