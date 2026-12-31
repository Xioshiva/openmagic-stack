//! What other players choose and what everybody does, with older rules: new targets, ward,
//! controlled players, permanents that are phased out or leave together, and steps that wait
//! for each other (rules 101.4, 115.7, 601.2c and 608.2e).

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn bear(name: &str) -> Json {
    creature(name, 2, 2)
}
/// An instant with whole target entries.
fn spell(name: &str, targets: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["instant"], "spell": {"targets": targets, "effects": effects}}),
    )
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
/// "Target creature an opponent of your choice controls, of that player's choice."
fn of_their_choice() -> Json {
    let theirs = json!({"permanent": {"all": [{"type": "creature"}, {"controlled_by": "chosen_player"}]}});
    json!([{"what": theirs, "chosen_by": "each_opponent"}])
}
fn begin(t: &mut Table, by: PlayerId, name: &str) {
    t.give_priority(by);
    let id = t.in_hand(by, name);
    t.submit(Choice::Cast(id));
}
fn aim(t: &mut Table, who: PlayerId, name: &str) {
    assert_eq!((t.asked().as_str(), t.asked_player()), ("choose_target", who));
    t.submit(Choice::Target(t.target(name)));
}
fn targets(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Target(Target::Object(id)) => t.game.name(*id).to_string(),
        c => format!("{c:?}"),
    };
    let mut all: Vec<String> = t.options().iter().map(name).collect();
    all.sort();
    all
}
fn mind() -> Json {
    let how = json!({"control_player": {"who": {"target": 0}, "during": "next_turn"}});
    instant("Mind", &[json!({"player": "any"})], json!([how]))
}

/// "If the ability's target is changed somehow, the new target must be a creature controlled by
/// the chosen opponent" (ruling on Preacher). Who changes it chooses it.
#[test]
fn a_new_target() {
    let turn = json!([{"new_targets": {"target": 0}}]);
    let cards = || {
        vec![
            bear("Bob"),
            bear("Ben"),
            bear("Cat"),
            spell("Fall", of_their_choice(), json!([{"destroy": {"target": 0}}])),
            instant("Turn", &[json!({"spell": "any"})], turn.clone()),
            instant(
                "Twice",
                &[json!({"spell": "any"})],
                json!([{"copy_spell": {"what": {"target": 0}, "new_targets": true}}]),
            ),
        ]
    };
    for name in ["Turn", "Twice"] {
        let mut t = game(cards())
            .players(3)
            .field(A, &["Bob"])
            .field(B, &["Bob", "Ben"])
            .field(C, &["Cat"])
            .hand(A, &["Fall", name])
            .start();
        begin(&mut t, A, "Fall");
        t.submit(Choice::Player(B));
        aim_first(&mut t, B, "Bob");
        let fall = Target::Object(t.game.stack()[0].id);
        t.cast(A, name, &[fall]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.asked_player()), ("new_target", A), "{name}");
        assert_eq!(targets(&t), ["Ben", "Bob"], "{name}");
        t.submit(Choice::Target(t.target("Ben")));
        t.resolve_all();
        assert!(!t.lives("Ben") && t.lives("Cat"), "{name}");
        assert_eq!(t.all_on_field("Bob").len(), if name == "Turn" { 2 } else { 1 });
    }
}
/// Two have the name, and only one is an option.
fn aim_first(t: &mut Table, who: PlayerId, name: &str) {
    assert_eq!((t.asked().as_str(), t.asked_player()), ("choose_target", who));
    let is = |c: &&Choice| matches!(c, Choice::Target(Target::Object(id)) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned().unwrap();
    t.submit(c);
}

/// "If the target isn't a creature controlled by the chosen opponent" as it resolves, nothing
/// happens. Being chosen by its controller, a creature with ward is still the target of a spell
/// that an opponent controls.
#[test]
fn it_is_a_target_like_any_other() {
    let cards = vec![
        bear("Bob"),
        with(bear("Shell"), json!({"keywords": [{"ward": {"pay_life": 3}}]})),
        bear("Ann"),
        spell("Fall", of_their_choice(), json!([{"destroy": {"target": 0}}])),
        instant(
            "Take",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
        ),
    ];
    let mut t = game(cards.clone())
        .field(B, &["Bob", "Shell"])
        .hand(A, &["Fall", "Take"])
        .start();
    begin(&mut t, A, "Fall");
    aim(&mut t, B, "Bob");
    let bob = t.target("Bob");
    t.cast(A, "Take", &[bob]);
    t.resolve_all();
    assert!(t.lives("Bob"));
    assert_eq!(t.now("Bob").controller, A);

    let mut t = game(cards).field(B, &["Bob", "Shell"]).hand(A, &["Fall"]).start();
    begin(&mut t, A, "Fall");
    aim(&mut t, B, "Shell");
    // Ward.
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.no();
    t.resolve_all();
    assert!(t.lives("Shell") && t.life(A) == 20);
}

/// Who controls a player makes that player's choices, also the choice of a target for the spell
/// of somebody else (rule 724.3).
#[test]
fn chosen_for_somebody_else() {
    let cards = vec![
        mind(),
        bear("Bob"),
        bear("Ben"),
        spell("Fall", of_their_choice(), json!([{"destroy": {"target": 0}}])),
        free(
            "Keep",
            json!([
                {"pick": {"from": {"each": {"all": [{"type": "creature"}, {"controlled_by": "that_player"}]}}, "who": "each_player"}},
                {"destroy": {"except": [{"each": {"type": "creature"}}, "picked"]}}
            ]),
        ),
    ];
    let mut t = game(cards)
        .players(3)
        .field(B, &["Bob", "Ben"])
        .field(C, &["Bob", "Ben"])
        .hand(A, &["Mind", "Fall", "Keep"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    begin(&mut t, A, "Fall");
    t.submit(Choice::Player(B));
    assert_eq!((t.player_to_act(), t.asked_player()), (B, A));
    aim_first(&mut t, A, "Bob");
    t.resolve_all();
    t.cast(A, "Keep", &[]);
    t.resolve();
    // B has only one creature left. C chooses alone.
    if t.player_to_act() == B {
        assert_eq!(t.asked_player(), A);
        choose(&mut t, "Ben");
    }
    assert_eq!((t.player_to_act(), t.asked_player()), (C, C));
    choose(&mut t, "Bob");
    t.resolve_all();
    let left = [t.all_on_field("Bob"), t.all_on_field("Ben")].concat();
    let of = |id: &ObjectId| (t.game.name(*id).to_string(), t.game.controller(*id).unwrap());
    let mut left: Vec<_> = left.iter().map(of).collect();
    left.sort();
    assert_eq!(left, [("Ben".into(), B), ("Bob".into(), C)]);
}

/// "For each opponent, target ... that player controls": who has none that can be a target is
/// left out, and one that is no legal target anymore doesn't save the others.
#[test]
fn as_many_as_there_can_be() {
    let what = json!({"permanent": {"all": [{"type": "creature"}, {"controller": "opponent"}]}});
    let raid = json!([{
        "what": what, "min": 1, "max": {"count_sel": "each_opponent"},
        "limit": {"different": "controller"}, "as_many_as_possible": true
    }]);
    let cards = || {
        vec![
            spell("Raid", raid.clone(), json!([{"destroy": {"target": 0}}])),
            bear("Bob"),
            bear("Cat"),
            keywords(bear("Shy"), &["hexproof"]),
            keywords(bear("Dan"), &["indestructible"]),
            instant(
                "Hide",
                &[a_creature()],
                json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "hexproof"}], "until": "end_of_turn"}}]),
            ),
        ]
    };
    let mut t = game(cards())
        .players(4)
        .field(B, &["Bob"])
        .field(C, &["Cat", "Shy"])
        .field(D, &["Shy", "Dan"])
        .hand(A, &["Raid"])
        .hand(B, &["Hide"])
        .start();
    begin(&mut t, A, "Raid");
    let mut asked = 0;
    while !t.has_priority() {
        asked += 1;
        assert!(asked < 9 && !t.options().contains(&Choice::Done));
        t.submit(t.options()[0].clone());
    }
    let raid = t.game.stack().last().unwrap().clone();
    let aimed: usize = raid.targets().count();
    assert_eq!(aimed, 3);
    let bob = t.target("Bob");
    t.cast(B, "Hide", &[bob]);
    t.resolve_all();
    assert!(t.lives("Bob") && t.lives("Dan") && !t.lives("Cat"));
}

/// All that is sacrificed leaves together, so what dies sees everything else die (603.10a).
/// What is phased out isn't there (rule 702.26b).
#[test]
fn they_leave_together() {
    let artist = with(
        creature("Artist", 1, 1),
        json!({"abilities": [trigger(json!({"dies": {"type": "creature"}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let all = json!({"cards_in": {"zone": "battlefield", "who": "each_player", "filter": "any"}});
    let pick = json!({"pick": {"from": {"each": {"controlled_by": "that_player"}}, "who": "each_player", "limit": {"each_of": [{"type": "creature"}, {"type": "land"}]}}});
    let cards = vec![
        artist,
        bear("Bob"),
        bear("Ann"),
        card("Hill", json!({"types": ["land"]})),
        free(
            "Flood",
            json!([pick, {"controller_sacrifices": {"except": [all, "picked"]}}]),
        ),
        instant("Fade", &[a_creature()], json!([{"phase_out": {"what": {"target": 0}}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Artist", "Artist", "Ann", "Hill", "Hill"])
        .field(B, &["Bob", "Artist"])
        .hand(A, &["Flood"])
        .hand(B, &["Fade"])
        .start();
    let bob = t.target("Bob");
    t.cast_and_resolve(B, "Fade", &[bob]);
    t.cast(A, "Flood", &[]);
    t.resolve();
    choose(&mut t, "Ann");
    choose(&mut t, "Hill");
    t.whatever();
    // B's only creature is the artist, which stays, and the other one is phased out.
    t.resolve_all();
    // Two artists die and see each other: 4 for A. The artist of B sees both.
    assert_eq!((t.life(A), t.life(B)), (24, 22));
    assert_eq!(t.all_on_field("Artist").len(), 1);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.lives("Bob"));
}

/// Everybody finishes a step before anybody begins the next one (rule 608.2e): cards that were
/// discarded by all are in the graveyards as the first player draws or returns something.
#[test]
fn step_by_step() {
    let wheel = json!([
        {"discard": {"who": "each_player", "count": {"hand_size_of": "whom"}}},
        {"draw": {"who": "each_player", "count": {"count_sel": {"cards_in": {"zone": "graveyard", "who": "each_player", "filter": {"type": "creature"}}}}}}
    ]);
    let cards = vec![free("Wheel", wheel), bear("Ann"), bear("Bob"), bear("Cat")];
    let mut t = game(cards)
        .players(3)
        .hand(A, &["Wheel", "Ann"])
        .hand(B, &["Bob", "Bob"])
        .hand(C, &["Cat"])
        .start();
    t.cast_and_resolve(A, "Wheel", &[]);
    assert_eq!([A, B, C].map(|p| t.hand_size(p)), [4, 4, 4]);
}

/// "Each player chooses ..., starting with you": whoever is asked knows what the players before
/// them chose (rule 101.4b), and on another player's turn the active player begins otherwise.
#[test]
fn in_turn_order() {
    let tap = |who: Json| json!([{"pick": {"from": {"each": {"type": "creature"}}, "who": who, "apart": true}}, {"tap": "picked"}]);
    let cards = vec![
        free("Yours", tap(json!({"starting_with": "you"}))),
        free("Theirs", tap(json!("each_player"))),
        bear("Ann"),
        bear("Bob"),
        bear("Cat"),
        bear("Dan"),
    ];
    let mut t = game(cards)
        .players(3)
        .field(A, &["Ann", "Bob", "Cat", "Dan"])
        .hand(B, &["Yours", "Theirs"])
        .start();
    for (name, order) in [("Yours", [B, C, A]), ("Theirs", [A, B, C])] {
        t.cast(B, name, &[]);
        t.resolve();
        let mut open = vec!["Ann", "Bob", "Cat", "Dan"];
        for p in order {
            assert_eq!(
                (t.asked_player(), names(&t)),
                (p, open.iter().map(|n| n.to_string()).collect())
            );
            choose(&mut t, open.remove(0));
        }
        let tapped = |n: &&str| t.object(n).tapped;
        assert_eq!(["Ann", "Bob", "Cat", "Dan"].iter().filter(|n| tapped(n)).count(), 3);
        t.go_to_turn(t.game.turn(), Step::PrecombatMain);
    }
}

/// One permanent after the other for as long as somebody puts one there: each sees the ones
/// after it enter, but their abilities wait until the spell has resolved.
#[test]
fn until_nobody_wants_to() {
    let from = json!({"cards_in": {"zone": "hand", "who": "that_player"}});
    let one = json!({"for_each": {"of": "each_player", "do": [
        {"pick": {"who": "that_player", "from": from, "what": {"type": "creature"}, "up_to": true}},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"put_onto_battlefield": {"what": "picked"}}, {"note": "one"}]}}
    ]}});
    let again = json!({"if": {"is": {"chose": "one"}, "then": ["again"]}});
    let find = json!([{"repeat": {"do": [{"note": "none"}, one, again]}}]);
    let host = with(
        creature("Host", 1, 1),
        json!({"abilities": [trigger(json!({"enters": {"all": ["other", {"type": "creature"}]}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let cards = vec![free("Find", find), host, bear("Ann"), bear("Bob")];
    let mut t = game(cards)
        .hand(A, &["Find", "Host", "Ann"])
        .hand(B, &["Bob", "Bob"])
        .start();
    t.cast(A, "Find", &[]);
    t.resolve();
    choose(&mut t, "Host");
    assert_eq!(t.asked_player(), B);
    choose(&mut t, "Bob");
    assert!(t.game.stack().len() <= 1);
    choose(&mut t, "Ann");
    t.submit(Choice::Done);
    // B stopped, but A did put one there, so both are asked once more.
    while !t.has_priority() && t.asked() != "order_triggers" {
        assert_eq!(t.asked_player(), B);
        t.submit(Choice::Done);
    }
    assert_eq!((t.life(A), t.hand_size(A), t.hand_size(B)), (20, 0, 1));
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}
