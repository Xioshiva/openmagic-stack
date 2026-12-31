//! One effect for several players that is not the same for each of them: "each
//! player loses 1 life for each creature they control", "each opponent who has
//! no cards in hand", "half their life". And offers nobody can take.

use crate::picking::{begin, choose};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn spell(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
/// How many creatures "they" control.
fn theirs() -> Json {
    json!({"count": {"all": [{"type": "creature"}, {"controlled_by": "whom"}]}})
}
fn half(of: Json, rounded_up: bool) -> Json {
    json!({"half": {"of": of, "rounded_up": rounded_up}})
}
fn lives(t: &Table) -> [i32; 3] {
    [A, B, C].map(|p| t.life(p))
}

/// Two creatures for A, one for B and none for C.
fn table(cards: Vec<Json>, hand: &[&str]) -> Setup {
    let bears = [creature("Bear", 2, 2), creature("Wolf", 3, 3), creature("Elk", 4, 4)];
    game([cards, bears.to_vec()].concat())
        .players(3)
        .field(A, &["Bear", "Wolf"])
        .field(B, &["Elk"])
        .hand(A, hand)
}

#[test]
fn amounts_that_differ() {
    let toll = spell(
        "Toll",
        json!([
            {"damage": {"to": "each_player", "amount": theirs()}},
            {"lose_life": {"who": "each_player", "amount": {"times": [2, theirs()]}}},
            {"gain_life": {"who": "each_opponent", "amount": {"plus": [1, theirs()]}}}
        ]),
    );
    let mut t = table(vec![toll], &["Toll"]).start();
    t.cast_and_resolve(A, "Toll", &[]);
    assert_eq!(lives(&t), [14, 19, 21]);
}

#[test]
fn cards_and_tokens_that_differ() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let gift = spell(
        "Gift",
        json!([
            {"create_token": {"token": "Imp", "who": "each_player", "count": theirs()}},
            {"draw": {"who": "each_player", "count": theirs()}},
            {"mill": {"who": "each_player", "count": theirs()}}
        ]),
    );
    let mut t = table(vec![imp, gift], &["Gift"]).start();
    t.cast_and_resolve(A, "Gift", &[]);
    assert_eq!([A, B, C].map(|p| t.hand_size(p)), [4, 2, 0]);
    let buried = [A, B, C].map(|p| t.game.player(p).graveyard.len());
    assert_eq!(buried, [5, 2, 0], "with the spell itself");
}

/// "Each player loses half their life, then discards half the cards in their
/// hand, then sacrifices half the creatures they control." The amounts are
/// known before anybody chooses (rule 608.2h).
#[test]
fn half_of_it() {
    for up in [true, false] {
        let hand = json!({"hand_size_of": "whom"});
        let plague = spell(
            "Plague",
            json!([
                {"lose_life": {"who": "each_player", "amount": half(json!({"life_of": "whom"}), up)}},
                {"discard": {"who": "each_player", "count": half(hand, up)}},
                {"sacrifice": {"who": "each_player", "what": {"type": "creature"}, "count": half(theirs(), up)}}
            ]),
        );
        let mut t = table(vec![plague], &["Plague"])
            .life(B, 7)
            .hand(B, &["Bear", "Bear", "Bear"])
            .hand(C, &["Bear"])
            .start();
        begin(&mut t, "Plague", &[]);
        assert_eq!(lives(&t), [10, if up { 3 } else { 4 }, 10]);
        t.until(|t| t.player_to_act() == A);
        choose(&mut t, "Wolf");
        assert_eq!(t.lives("Elk"), !up);
        assert_eq!((t.lives("Bear"), t.lives("Wolf")), (true, false));
        let hands = [t.hand_size(B), t.hand_size(C)];
        assert_eq!(hands, if up { [1, 0] } else { [2, 1] });
    }
}

/// "Each opponent who controls a creature", "the number of opponents who
/// control fewer creatures than you".
#[test]
fn players_who() {
    let has = json!({"at_least": [theirs(), 1]});
    let none = json!({"not": has});
    let judge = spell(
        "Judge",
        json!([
            {"lose_life": {"who": {"players_who": ["each_opponent", has]}, "amount": 3}},
            {"gain_life": {"who": {"players_who": ["each_player", none]}, "amount": 5}},
            {"draw": {"count": {"count_sel": {"players_who": ["each_opponent",
                {"at_least": [{"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}, {"plus": [theirs(), 1]}]}
            ]}}}}
        ]),
    );
    let mut t = table(vec![judge], &["Judge"]).start();
    t.cast_and_resolve(A, "Judge", &[]);
    assert_eq!(lives(&t), [20, 17, 25]);
    assert_eq!(t.hand_size(A), 2);
}

/// "Each opponent who was dealt damage this turn", and how much life they
/// lost.
#[test]
fn what_happened_to_them() {
    let hurt = |total: bool| json!({"happened_to": {"what": {"loses_life": "any"}, "who": "whom", "total": total}});
    let echo = spell(
        "Echo",
        json!([
            {"draw": {"who": {"players_who": ["each_player", {"at_least": [hurt(false), 2]}]}}},
            {"lose_life": {"who": "each_opponent", "amount": hurt(true)}}
        ]),
    );
    let sting = |name: &str, who: &str, n: u32| spell(name, json!([{"lose_life": {"who": who, "amount": n}}]));
    let cards = vec![
        echo,
        sting("Sting", "each_opponent", 1),
        sting("Ache", "each_player", 2),
    ];
    let mut t = table(cards, &["Echo", "Sting", "Ache"]).start();
    for name in ["Sting", "Ache", "Echo"] {
        t.cast_and_resolve(A, name, &[]);
    }
    assert_eq!(lives(&t), [18, 14, 14]);
    assert_eq!([A, B, C].map(|p| t.hand_size(p)), [0, 1, 1]);
}

/// Rule 608.2d: nobody can choose to discard more than they have.
#[test]
fn an_impossible_offer() {
    let offer = spell(
        "Offer",
        json!([
            {"may": {
                "who": "each_opponent",
                "do": [{"discard": {"who": "that_player", "count": 2}}],
                "otherwise": [{"lose_life": {"who": "that_player", "amount": 3}}]
            }}
        ]),
    );
    let mut t = table(vec![offer], &["Offer"])
        .hand(B, &["Bear"])
        .hand(C, &["Bear", "Wolf"])
        .start();
    begin(&mut t, "Offer", &[]);
    assert_eq!((t.player_to_act(), t.life(B)), (C, 17), "B was not asked");
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(C), t.hand_size(B), t.hand_size(C)), (20, 1, 0));
}

/// "Each player may put a creature card from their hand onto the battlefield":
/// all of them choose, and then the cards enter together.
#[test]
fn everybody_may_put_one() {
    let show = spell(
        "Show",
        json!([
            {"pick": {
                "who": "each_player",
                "from": {"cards_in": {"zone": "hand", "who": "that_player"}},
                "what": {"type": "creature"},
                "up_to": true
            }},
            {"put_onto_battlefield": {"what": "picked"}},
            {"draw": {"who": {"except": ["each_opponent", {"owner_of": "picked"}]}}}
        ]),
    );
    let deer = creature("Deer", 1, 1);
    let mut t = table(vec![show, deer], &["Show", "Deer"])
        .hand(B, &["Deer"])
        .hand(C, &["Deer"])
        .start();
    begin(&mut t, "Show", &[]);
    choose(&mut t, "Deer");
    assert!(!t.lives("Deer"), "the others have not chosen yet");
    choose(&mut t, "Deer");
    t.submit(Choice::Done);
    let mine = t.all_on_field("Deer").into_iter();
    let who: Vec<_> = mine.map(|id| t.game.characteristics(id).unwrap().controller).collect();
    assert_eq!(who, [A, B]);
    assert_eq!([B, C].map(|p| t.hand_size(p)), [0, 2]);
}
