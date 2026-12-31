//! What an effect did, for the effects after it: "for each creature destroyed
//! this way", "the life lost this way", "excess damage". And choices of several
//! players that happen at once.

use crate::picking::{begin, choose};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn spell(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn imp() -> Json {
    with(creature("Imp", 1, 1), json!({"token": true}))
}
fn moved(what: Json) -> Json {
    json!({"among": {"those": "moved", "what": what}})
}

/// Tokens count as well, but not what stays (rule 701.8b). Whoever controlled
/// the creature is "its controller", not its owner.
#[test]
fn what_was_destroyed() {
    let all = json!({"each": {"type": "creature"}});
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        keywords(creature("Rock", 1, 1), &["indestructible"]),
        imp(),
        with(creature("Queen", 1, 1), json!({"token": true})),
        spell("Imps", json!([{"create_token": {"token": "Imp", "count": 2}}])),
        instant(
            "Take",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
        ),
        spell(
            "Wipe",
            json!([
                {"destroy": all},
                {"gain_life": {"amount": {"count_sel": "moved"}}},
                {"for_each": {"of": moved(json!({"not": "token"})), "do": [
                    {"create_token": {"token": "Queen", "who": {"controller_of": "that"}}}
                ]}}
            ]),
        ),
    ])
    .field(A, &["Bear"])
    .field(B, &["Wolf", "Rock"])
    .hand(A, &["Imps", "Take", "Wipe"])
    .start();
    t.cast_and_resolve(A, "Imps", &[]);
    t.cast_and_resolve(A, "Take", &[t.target("Wolf")]);
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!(t.life(A), 24, "two cards and two tokens");
    let queens = t.all_on_field("Queen").into_iter();
    let whose: Vec<_> = queens
        .map(|id| t.game.characteristics(id).unwrap().controller)
        .collect();
    assert_eq!(whose, [A, A]);
}

/// Something that is exiled instead was not put into a graveyard this way.
#[test]
fn where_it_went() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        instant(
            "Doom",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"rule": "exiled_instead_of_dying"}]}}]),
        ),
        spell(
            "Wipe",
            json!([
                {"destroy": {"each": {"type": "creature"}}},
                {"gain_life": {"amount": {"count_sel": {"moved_to": "graveyard"}}}},
                {"gain_life": {"amount": {"times": [10, {"count_sel": {"moved_to": "exile"}}]}}}
            ]),
        ),
    ])
    .field(B, &["Bear", "Wolf"])
    .hand(A, &["Doom", "Wipe"])
    .start();
    t.cast_and_resolve(A, "Doom", &[t.target("Wolf")]);
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!(t.life(A), 31);
}

/// "When you do" and "if you do" are true for a token, too.
#[test]
fn a_token_was_destroyed() {
    let mut t = game(vec![
        imp(),
        spell("Imps", json!([{"create_token": {"token": "Imp"}}])),
        instant(
            "Doom",
            &[a_creature()],
            json!([{"destroy": {"target": 0}}, {"when_you_do": {"effects": [{"gain_life": {"amount": 5}}]}}]),
        ),
    ])
    .hand(A, &["Imps", "Doom"])
    .start();
    t.cast_and_resolve(A, "Imps", &[]);
    t.cast_and_resolve(A, "Doom", &[t.target("Imp")]);
    assert_eq!(t.life(A), 25);
}

/// "You gain life equal to the life lost this way": what they really lost.
#[test]
fn life_lost_this_way() {
    let firm = json!([{"rules_for": {"who": "you", "rules": ["cant_lose_life"]}}]);
    let mut t = game(vec![
        card("Firm", json!({"types": ["enchantment"], "abilities": firm})),
        spell(
            "Drain",
            json!([
                {"lose_life": {"who": "each_opponent", "amount": 3}},
                {"gain_life": {"amount": {"done_to": "affected"}}},
                // That was about the life gained.
                {"draw": {"count": {"count_sel": "affected"}}}
            ]),
        ),
        spell(
            "Twice",
            json!([
                {"lose_life": {"who": "each_opponent", "amount": 3}},
                {"for_each": {"of": "affected", "do": [
                    {"gain_life": {"amount": {"times": [2, {"done_to": "that_player"}]}}}
                ]}}
            ]),
        ),
    ])
    .players(4)
    .field(C, &["Firm"])
    .hand(A, &["Drain", "Twice"])
    .start();
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!((t.life(A), t.life(B), t.life(C)), (26, 17, 20));
    assert_eq!(t.hand_size(A), 2, "Twice and the new card");
    t.cast_and_resolve(A, "Twice", &[]);
    assert_eq!((t.life(A), t.life(B), t.life(C)), (38, 14, 20));
}

/// "For each opponent who drew a card this way", with an empty library.
#[test]
fn cards_drawn_this_way() {
    let mut t = game(vec![spell(
        "Deal",
        json!([
            {"draw": {"who": "each_opponent", "count": 2}},
            {"gain_life": {"amount": {"count_sel": "affected"}}},
            {"lose_life": {"amount": 0}},
            {"gain_life": {"amount": {"count_sel": "affected"}}}
        ]),
    )])
    .players(4)
    .library_size(C, 0)
    .library_size(D, 1)
    .hand(A, &["Deal"])
    .start();
    t.cast_and_resolve(A, "Deal", &[]);
    // B and D did, although D is out of the game for it now.
    assert_eq!((t.life(A), t.hand_size(B)), (22, 2));
}

/// Rule 120.10: with the damage it has already, and from a source with
/// deathtouch all but 1.
#[test]
fn excess_damage() {
    let bolt = |name: &str, n: i32, more: Json| {
        let effects = json!([
            {"damage": {"amount": n, "to": {"target": 0}}},
            {"gain_life": {"amount": {"excess_on": "affected"}}}
        ]);
        with(instant(name, &[json!("any_target")], effects), more)
    };
    let table = || {
        game(vec![
            creature("Bear", 2, 5),
            bolt("Bolt", 7, json!({})),
            bolt("Spark", 3, json!({})),
            bolt("Venom", 4, json!({"keywords": ["deathtouch"]})),
        ])
        .field(B, &["Bear"])
        .hand(A, &["Bolt", "Spark", "Venom"])
        .start()
    };
    let mut t = table();
    t.cast_and_resolve(A, "Bolt", &[t.target("Bear")]);
    assert_eq!(t.life(A), 22);
    let mut t = table();
    t.cast_and_resolve(A, "Spark", &[t.target("Bear")]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Bolt", &[t.target("Bear")]);
    assert_eq!(t.life(A), 25);
    let mut t = table();
    t.cast_and_resolve(A, "Venom", &[t.target("Bear")]);
    assert_eq!(t.life(A), 23);
    let mut t = table();
    t.cast_and_resolve(A, "Bolt", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B)), (20, 13));
}

/// Rule 101.4: everyone chooses in turn order, and then all the creatures are
/// sacrificed at the same time, so that each one sees the others die.
#[test]
fn sacrificed_at_the_same_time() {
    let mourner = |name: &str| {
        with(
            creature(name, 1, 1),
            json!({"abilities": [trigger(
                json!({"dies": {"type": "creature"}}),
                json!([{"gain_life": {"amount": 1}}])
            )]}),
        )
    };
    let mut t = game(vec![
        mourner("Ghost"),
        mourner("Widow"),
        creature("Bear", 2, 2),
        spell(
            "Edict",
            json!([
                {"sacrifice": {"who": "each_player", "what": {"type": "creature"}}},
                {"draw": {"count": {"count_sel": "moved"}}}
            ]),
        ),
    ])
    .field(A, &["Ghost", "Bear"])
    .field(B, &["Widow", "Bear"])
    .hand(A, &["Edict"])
    .start();
    begin(&mut t, "Edict", &[]);
    assert_eq!(t.player_to_act(), A);
    choose(&mut t, "Ghost");
    assert_eq!(t.player_to_act(), B);
    assert!(t.lives("Ghost"), "B has not chosen yet");
    choose(&mut t, "Widow");
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 22));
    assert_eq!(t.hand_size(A), 2);
}

/// The same for cards: "each player discards two cards", and how many the
/// player with the most of them discarded.
#[test]
fn discarded_at_the_same_time() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Elk", 4, 4),
        spell(
            "Empty",
            json!([
                {"discard": {"who": "each_player", "count": 2}},
                {"gain_life": {"amount": {"count_sel": "last"}}},
                {"lose_life": {"who": "each_opponent", "amount": {"alike": {"of": "last", "what": "owner"}}}}
            ]),
        ),
    ])
    .hand(A, &["Empty", "Bear"])
    .hand(B, &["Bear", "Wolf", "Elk"])
    .start();
    begin(&mut t, "Empty", &[]);
    assert_eq!(t.player_to_act(), B);
    assert!(t.holds(A, "Bear"), "B has not chosen yet");
    choose(&mut t, "Elk");
    choose(&mut t, "Wolf");
    assert!(t.in_graveyard(A, "Bear") && t.in_graveyard(B, "Elk"));
    assert_eq!((t.life(A), t.life(B)), (23, 18));
}

/// "For each creature you control, create a token that's a copy of it": they
/// enter together and see each other.
#[test]
fn copies_that_enter_together() {
    let greeter = |name: &str| {
        with(
            creature(name, 1, 1),
            json!({"abilities": [trigger(
                json!({"enters": {"all": ["other", {"type": "creature"}]}}),
                json!([{"gain_life": {"amount": 1}}])
            )]}),
        )
    };
    let mut t = game(vec![
        greeter("Host"),
        greeter("Usher"),
        spell(
            "Twins",
            json!([
                {"create_copy": {"of": {"each": {"type": "creature"}}}},
                {"draw": {"count": {"count_sel": "last"}}}
            ]),
        ),
    ])
    .field(A, &["Host", "Usher"])
    .hand(A, &["Twins"])
    .start();
    t.cast_and_resolve(A, "Twins", &[]);
    t.resolve_all();
    // Two for each of the old ones, one for each of the new ones.
    assert_eq!((t.life(A), t.hand_size(A)), (26, 2));
}

/// "For each opponent, create a token that's attacking that player": all of
/// them are created at once, and "twice that many" and "plus one" are for the
/// whole number.
#[test]
fn tokens_for_each_opponent() {
    let counter = with(
        card("Crowd", json!({"types": ["enchantment"]})),
        json!({"abilities": [
            {"triggered": {"when": {"enters": "token"}, "one_or_more": true, "do": {"effects": [{"gain_life": {"amount": 1}}]}}},
            {"change_tokens": {"plus": 1}}
        ]}),
    );
    let army = json!([{"for_each": {"of": "each_opponent", "do": [
        {"create_token": {"token": "Imp", "tapped": true, "attacking": {"player": "that_player"}}}
    ]}}, {"draw": {"count": {"count_sel": "last"}}}]);
    let mut t = game(vec![imp(), counter, creature("Bear", 2, 2), spell("Army", army)])
        .players(4)
        .field(A, &["Crowd", "Bear"])
        .hand(A, &["Army"])
        .start();
    t.attack(&["Bear"]);
    t.cast_and_resolve(A, "Army", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (21, 4));
    let mut attacked: Vec<_> = t.game.combat().unwrap().attackers.iter().map(|a| a.defender).collect();
    attacked.sort();
    assert_eq!(attacked, [B, B, B, C, D].map(Target::Player));
}

/// "Each opponent may ... For each opponent who doesn't, ..."
#[test]
fn who_took_the_offer() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        spell(
            "Offer",
            json!([
                {"pay": {"who": "each_opponent", "cost": [{"sacrifice": {"what": {"type": "creature"}}}]}},
                {"for_each": {"of": {"except": ["each_opponent", "agreed"]}, "do": [
                    {"lose_life": {"who": "that_player", "amount": 2}}
                ]}},
                {"draw": {"count": {"count_sel": "agreed"}}}
            ]),
        ),
    ])
    .players(4)
    .field(B, &["Bear"])
    .field(D, &["Bear"])
    .hand(A, &["Offer"])
    .start();
    begin(&mut t, "Offer", &[]);
    // B pays, C can't, and D doesn't want to.
    assert_eq!(t.player_to_act(), B);
    while t.player_to_act() == B {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.player_to_act(), D);
    t.no();
    assert_eq!((t.life(B), t.life(C), t.life(D)), (20, 18, 18));
    assert_eq!(t.hand_size(A), 1);
}
