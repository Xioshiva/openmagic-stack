//! Gifts (rule 702.174) with older rules: copies, other ways to cast, targets that are gone,
//! players who left, and creatures that come back.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gift() -> Json {
    json!([{"name": "gift", "cost": ["promise_opponent"]}])
}
/// The opponent gets a card first.
fn given() -> Json {
    json!({"if": {"is": {"paid": "gift"}, "then": [{"draw": {"who": "promised"}}, {"does": {"who": "you", "word": "gives a gift"}}]}})
}
/// "Gift a card. Destroy target creature. If the gift was promised, you gain 3 life."
fn smite(more: Json) -> Json {
    let more_life = json!({"if": {"is": {"paid": "gift"}, "then": [{"gain_life": {"amount": 3}}]}});
    let body =
        json!({"targets": [{"what": a_creature()}], "effects": [given(), {"destroy": {"target": 0}}, more_life]});
    with(
        card(
            "Smite",
            json!({"types": ["instant"], "optional_costs": gift(), "spell": body}),
        ),
        more,
    )
}
/// "When this enters, if its gift was promised, ..." and "if it wasn't promised, ...".
fn guest() -> Json {
    let enters = |cond: Json, effects: Json| json!({"triggered": {"when": {"enters": "this"}, "if": cond, "do": {"effects": effects}}});
    let promised = json!({"paid": "gift"});
    let gives = json!([{"draw": {"who": "promised"}}, {"does": {"who": "you", "word": "gives a gift"}}]);
    with(
        creature("Guest", 2, 2),
        json!({"optional_costs": gift(), "abilities": [
            enters(promised.clone(), gives),
            enters(json!({"not": promised}), json!([{"lose_life": {"amount": 1}}]))
        ]}),
    )
}
fn things() -> Vec<Json> {
    vec![
        smite(json!({})),
        guest(),
        creature("Bear", 2, 2),
        watcher("Joy", json!({"does": {"who": "you", "word": "gives a gift"}})),
        instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        instant(
            "Twice",
            &[json!({"spell": "any"})],
            json!([{"copy_spell": {"what": {"target": 0}}}]),
        ),
        instant(
            "Blink",
            &[a_creature()],
            json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
        ),
    ]
}
/// Casts it with the gift for this player.
fn promise(t: &mut Table, by: PlayerId, name: &str, to: PlayerId, target: Option<Target>) {
    t.give_priority(by);
    let id = t.in_hand(by, name);
    t.submit(Choice::Cast(id));
    said_yes(t, to, target);
}
fn said_yes(t: &mut Table, to: PlayerId, target: Option<Target>) {
    while !t.has_priority() {
        let c = match (t.asked().as_str(), target) {
            ("pay_extra", _) => Choice::Yes,
            ("choose_target", Some(target)) => Choice::Target(target),
            _ if t.options().contains(&Choice::Player(to)) => Choice::Player(to),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}
fn hands(t: &Table) -> [usize; 3] {
    [A, B, C].map(|p| t.hand_size(p))
}

/// "The gift was also promised to the same opponent for the copy" (ruling), also if somebody
/// else copies it.
#[test]
fn a_copy_of_an_instant() {
    let mut t = game(things())
        .players(3)
        .field(A, &["Bear", "Joy"])
        .hand(A, &["Smite"])
        .hand(B, &["Twice"])
        .start();
    let bear = t.target("Bear");
    promise(&mut t, A, "Smite", C, Some(bear));
    let smite = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Twice", &[smite]);
    t.resolve();
    t.resolve();
    // The copy of B: C gets the card, and it is B who gives and gains.
    assert_eq!((hands(&t), t.life(A), t.life(B)), ([0, 0, 1], 20, 23));
    assert!(!t.lives("Bear"));
    // The original has no legal target anymore, so nobody gets anything.
    t.resolve_all();
    assert_eq!((hands(&t), t.life(A)), ([0, 0, 1], 20));
}

/// Without a legal target nothing happens, not even the gift (ruling).
#[test]
fn no_legal_target_anymore() {
    let mut t = game(things())
        .field(A, &["Joy"])
        .field(B, &["Bear"])
        .hand(A, &["Smite"])
        .hand(B, &["Kill"])
        .start();
    let bear = t.target("Bear");
    promise(&mut t, A, "Smite", B, Some(bear));
    t.cast_and_resolve(B, "Kill", &[bear]);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(B)), (20, 0));
}

/// It is an additional cost, so it can be paid for a spell that costs nothing else, and for one
/// that is cast from the graveyard (rule 118.9d).
#[test]
fn with_other_ways_to_cast_it() {
    let free = json!([{"cast": {"what": {"cards_in": {"zone": "hand", "who": "you"}}, "free": true}}]);
    let cards = || {
        let mut all = things();
        all[0] = smite(json!({"cost": "{9}", "keywords": [{"flashback": "{0}"}]}));
        all.push(instant("Free", &[], free.clone()));
        all
    };
    let mut t = game(cards())
        .players(3)
        .field(A, &["Bear"])
        .hand(A, &["Smite", "Free"])
        .start();
    t.cast(A, "Free", &[]);
    t.resolve();
    let smite = t.in_hand(A, "Smite");
    t.submit(Choice::Cast(smite));
    let bear = t.target("Bear");
    said_yes(&mut t, C, Some(bear));
    t.resolve_all();
    assert_eq!((hands(&t), t.life(A), t.lives("Bear")), ([0, 0, 1], 23, false));

    let mut s = game(cards()).players(3).field(A, &["Bear"]);
    s.seat(A).graveyard = vec!["Smite".into()];
    let mut t = s.start();
    let bear = t.target("Bear");
    t.cast_by_at(A, "Smite", "flashback", &[]);
    said_yes(&mut t, B, Some(bear));
    t.resolve_all();
    assert_eq!((hands(&t), t.life(A)), ([0, 1, 0], 23));
    assert!(t.in_exile("Smite"));
}

/// The opponent can leave before they get it. The rest happens as promised.
#[test]
fn the_opponent_has_left() {
    let mut t = game(things())
        .players(3)
        .field(A, &["Bear"])
        .hand(A, &["Smite", "Guest"])
        .start();
    let bear = t.target("Bear");
    promise(&mut t, A, "Guest", C, None);
    promise(&mut t, A, "Smite", C, Some(bear));
    t.leave(C);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.hand_size(B)), (23, 20, 0));
    assert!(t.lives("Guest") && !t.lives("Bear"));
}

/// The promise is about the spell: a creature that comes back is a new object, and one that was
/// never cast has no promise either. One that died before still gives its gift.
#[test]
fn a_guest_comes_and_goes() {
    let mut t = game(things()).hand(A, &["Guest", "Blink"]).hand(B, &["Kill"]).start();
    promise(&mut t, A, "Guest", B, None);
    t.resolve();
    // The trigger is on the stack as it leaves and comes back.
    assert_eq!(t.game.stack().len(), 1);
    let guest = t.target("Guest");
    t.cast(A, "Blink", &[guest]);
    t.resolve();
    assert_eq!((t.lives("Guest"), t.game.stack().len()), (true, 2));
    t.resolve();
    assert_eq!((t.life(A), t.hand_size(B)), (19, 1));
    t.resolve();
    assert_eq!((t.life(A), t.hand_size(B)), (19, 2));

    let mut t = game(things()).hand(A, &["Guest"]).hand(B, &["Kill"]).start();
    promise(&mut t, A, "Guest", B, None);
    t.resolve();
    let guest = t.target("Guest");
    t.cast(B, "Kill", &[guest]);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(B)), (20, 1));
}

/// Somebody else controls the player who makes the promise: they say yes or no, and that
/// player's opponents are the ones to choose from. A hexproof opponent can get a gift.
#[test]
fn a_promise_for_somebody_else() {
    let mind = json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]);
    let shy = card(
        "Veil",
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": ["hexproof"]}}]}),
    );
    let mut cards = things();
    cards.extend([instant("Mind", &[json!({"player": "any"})], mind), shy]);
    let mut t = game(cards)
        .players(3)
        .field(A, &["Bear", "Veil"])
        .hand(A, &["Mind"])
        .hand(B, &["Smite"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    let before = hands(&t);
    let smite = t.in_hand(B, "Smite");
    t.submit(Choice::Cast(smite));
    assert_eq!((t.asked().as_str(), t.asked_player()), ("pay_extra", A));
    t.yes();
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Target(t.target("Bear")));
    assert_eq!(t.options(), [C, A].map(Choice::Player));
    t.submit(Choice::Player(A));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 23));
    assert_eq!(hands(&t), [before[0] + 1, before[1] - 1, before[2]]);
}

/// "Gift an extra turn", and a token as a gift: it is the opponent's, not yours.
#[test]
fn a_turn_and_a_fish() {
    let present = |name: &str, what: Json| {
        let body = json!({"effects": [{"if": {"is": {"paid": "gift"}, "then": [what]}}]});
        card(
            name,
            json!({"types": ["sorcery"], "optional_costs": gift(), "spell": body}),
        )
    };
    let fish = with(creature("Fish", 1, 1), json!({"colors": ["U"], "token": true}));
    let cards = vec![
        present("Hour", json!({"extra_turn": "promised"})),
        present(
            "Catch",
            json!({"create_token": {"token": "Fish", "who": "promised", "tapped": true}}),
        ),
        fish,
    ];
    let mut t = game(cards).players(3).hand(A, &["Hour", "Catch"]).start();
    promise(&mut t, A, "Catch", B, None);
    t.resolve_all();
    let fish = t.object("Fish");
    assert_eq!((fish.owner, fish.tapped, t.now("Fish").controller), (B, true, B));
    promise(&mut t, A, "Hour", C, None);
    t.resolve_all();
    let mut whose = vec![];
    for turn in 2..=4 {
        t.go_to_turn(turn, Step::Upkeep);
        whose.push(t.game.active_player());
    }
    assert_eq!(whose, [C, B, C]);
}
