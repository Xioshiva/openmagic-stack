//! What rarely played cards need: permanents under the control of others, the
//! bottom of a library, counters that are distributed, everything on the
//! stack, and abilities that outlive their source.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn dead(t: &Table, p: PlayerId, name: &str) -> Target {
    let all = &t.game.player(p).graveyard;
    Target::Object(*all.iter().find(|id| t.game.name(**id) == name).unwrap())
}

fn of(t: &Table, p: PlayerId, name: &str) -> usize {
    let all = t.all_on_field(name).into_iter();
    all.filter(|o| t.game.controller(*o) == Some(p)).count()
}

fn plus(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("+1/+1").copied().unwrap_or(0)
}

fn activated(cost: Json, targets: &[Json], effects: Json) -> Json {
    let targets: Vec<Json> = targets.iter().map(|t| json!({ "what": t })).collect();
    json!({"activated": {"cost": cost, "do": {"targets": targets, "effects": effects}}})
}

/// Rule 110.2a: an effect can put a permanent onto the battlefield under the
/// control of another player. Nobody gets it if there is no such player.
#[test]
fn under_their_control() {
    let gift = |name: &str, under: Json| {
        instant(
            name,
            &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
            json!([{"put_onto_battlefield": {"what": {"target": 0}, "under": under}}]),
        )
    };
    let empty_handed = json!({"players_who": ["each_player", {"at_least": [0, {"life_of": "whom"}]}]});
    let cards = vec![
        gift("Gift", json!("each_opponent")),
        gift("Offer", empty_handed),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards).hand(A, &["Gift", "Offer"]);
    t.seat(A).graveyard = vec!["Bear".into(); 2];
    let mut t = t.start();
    let bear = dead(&t, A, "Bear");
    t.cast_and_resolve(A, "Offer", &[bear]);
    assert!(!t.lives("Bear") && t.in_graveyard(A, "Bear"));
    t.cast_and_resolve(A, "Gift", &[bear]);
    assert_eq!((of(&t, A, "Bear"), of(&t, B, "Bear")), (0, 1));
    assert_eq!(t.object("Bear").owner, A);
}

/// Rule 401.2: a library has an order, and its bottom can be used as well. An
/// empty one has no card there.
#[test]
fn the_bottom_of_a_library() {
    let dig = instant(
        "Dig",
        &[json!({"player": "any"})],
        json!([{"put_into_graveyard": {"bottom_cards": {"who": {"target": 0}, "count": 2}}},
               {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": "last", "what": {"type": "creature"}}}}, 1]},
                       "then": [{"gain_life": {"amount": 3}}]}}]),
    );
    let mut t = game(vec![
        dig,
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Top", 1, 1),
    ])
    .hand(A, &["Dig", "Dig", "Dig"]);
    t.seat(B).library = ["Top", "Wolf", "Bear"].map(String::from).to_vec();
    let mut t = t.start();
    t.cast_and_resolve(A, "Dig", &[Target::Player(B)]);
    assert!(t.in_graveyard(B, "Bear") && t.in_graveyard(B, "Wolf") && !t.in_graveyard(B, "Top"));
    t.cast_and_resolve(A, "Dig", &[Target::Player(B)]);
    assert_eq!((t.game.player(B).library.len(), t.life(A)), (0, 26));
    t.cast_and_resolve(A, "Dig", &[Target::Player(B)]);
    assert_eq!(t.life(A), 26);
}

/// Rule 608.2d: how counters are distributed is chosen as the effect is
/// carried out, without targets. Some can get none, and all are put at once.
#[test]
fn counters_are_distributed() {
    let mine = json!({"each": {"all": [{"type": "creature"}, {"controller": "you"}]}});
    let share = instant(
        "Share",
        &[],
        json!([{"distribute_counters": {"among": mine, "kind": "+1/+1", "count": 4}}]),
    );
    let all = vec![
        share,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Fox", 2, 2),
    ];
    let mut t = game(all.clone())
        .field(A, &["Bear", "Wolf", "Fox"])
        .field(B, &["Bear"])
        .hand(A, &["Share"])
        .start();
    t.cast_and_resolve(A, "Share", &[]);
    assert_eq!(t.asked(), "divide");
    let numbers = |t: &Table| t.options().len();
    assert_eq!(numbers(&t), 5);
    t.submit(Choice::Number(3));
    assert!(t
        .game
        .battlefield()
        .iter()
        .all(|o| t.game.object(*o).unwrap().counters.is_empty()));
    assert_eq!(numbers(&t), 2);
    t.submit(Choice::Number(0));
    let of_mine = |n: &str| {
        let it = t
            .all_on_field(n)
            .into_iter()
            .find(|o| t.game.controller(*o) == Some(A))
            .unwrap();
        t.game.object(it).unwrap().counters.get("+1/+1").copied().unwrap_or(0)
    };
    assert_eq!((of_mine("Bear"), of_mine("Wolf"), of_mine("Fox")), (3, 0, 1));
    // Without creatures nothing happens, and a single one gets all of them.
    let mut t = game(all.clone()).hand(A, &["Share"]).start();
    t.cast_and_resolve(A, "Share", &[]);
    assert!(t.has_priority());
    let mut t = game(all).field(A, &["Fox"]).hand(A, &["Share"]).start();
    t.cast_and_resolve(A, "Share", &[]);
    assert!(t.has_priority() && plus(&t, "Fox") == 4);
}

/// Rule 601.2f: what a cost is reduced by can depend on the spell itself.
#[test]
fn cheaper_by_what_it_is() {
    let locket = card(
        "Locket",
        json!({"types": ["artifact"], "abilities": [{"change_cost": {"spells": "any", "by": {"times": [-1,
            {"count_sel": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"shares": {"what": "name", "with": "that"}}}}}]}}}]}),
    );
    let spell = |name: &str| with(creature(name, 1, 1), json!({"cost": "{3}"}));
    let mut t = game(vec![locket, spell("Bear"), spell("Wolf"), mana_rock("Rock", "{C}")])
        .field(A, &["Locket", "Rock", "Rock"])
        .hand(A, &["Bear", "Wolf"]);
    t.seat(A).graveyard = ["Bear", "Bear", "Wolf"].map(String::from).to_vec();
    t.seat(B).graveyard = vec!["Wolf".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(
        t.all_on_field("Rock")
            .iter()
            .filter(|o| t.game.object(**o).unwrap().tapped)
            .count(),
        1
    );
    assert!(!t.castable("Wolf"));
}

/// Rule 400.7j: an ability can find its source where it went as its own cost
/// was paid, but not once it has gone on from there.
#[test]
fn back_from_its_own_cost() {
    let back = |cost: &str| activated(json!([cost]), &[], json!([{"put_onto_battlefield": {"what": "this"}}]));
    let phoenix = with(
        creature("Phoenix", 2, 2),
        json!({"abilities": [back("sacrifice_this")]}),
    );
    let ghost = with(creature("Ghost", 2, 2), json!({"abilities": [back("exile_this")]}));
    let move_on = instant(
        "Dig Up",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let mut t = game(vec![phoenix, ghost, move_on])
        .field(A, &["Phoenix", "Ghost"])
        .hand(A, &["Dig Up"])
        .start();
    for n in ["Phoenix", "Ghost"] {
        let before = t.on_field(n);
        t.activate(A, n, &[]);
        assert!(!t.lives(n));
        t.resolve_all();
        assert_ne!(t.on_field(n), before);
    }
    t.activate(A, "Phoenix", &[]);
    let bird = dead(&t, A, "Phoenix");
    t.cast_and_resolve(A, "Dig Up", &[bird]);
    assert!(!t.lives("Phoenix") && t.holds(A, "Phoenix"));
}

/// Rule 113.7a: an ability was activated in the graveyard even if its card
/// has left it to pay for that.
#[test]
fn abilities_in_the_graveyard() {
    let from_there =
        json!({"activated": {"cost": ["exile_this"], "from": "graveyard", "do": {"effects": [{"draw": {}}]}}});
    let cat = with(creature("Cat", 1, 1), json!({"abilities": [from_there]}));
    let dog = with(
        creature("Dog", 1, 1),
        json!({"abilities": [activated(json!(["sacrifice_this"]), &[], json!([{"draw": {}}]))]}),
    );
    let cards = vec![
        cat,
        dog,
        watcher("Watcher", json!({"activates": {"from": "graveyard"}})),
    ];
    let mut t = game(cards).field(A, &["Dog", "Watcher"]);
    t.seat(A).graveyard = vec!["Cat".into()];
    let mut t = t.start();
    t.activate(A, "Dog", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    let cat = dead(&t, A, "Cat").object().unwrap();
    let it = t.activations_of(cat)[0].clone();
    t.submit(it);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (21, 2));
}

/// Rule 701.6a: every spell and ability on the stack can be countered at once,
/// copies as well.
#[test]
fn everything_on_the_stack() {
    let hush = instant("Hush", &[], json!([{"counter": {"on_stack": {"ability": "any"}}}]));
    let stop = instant("Stop", &[], json!([{"exile": {"on_stack": {"spell": "any"}}}]));
    let twice = instant(
        "Twice",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let bolt = instant(
        "Bolt",
        &[],
        json!([{"lose_life": {"who": "each_opponent", "amount": 3}}]),
    );
    let imp = with(
        creature("Imp", 1, 1),
        json!({"abilities": [activated(json!([]), &[], json!([{"lose_life": {"who": "each_opponent", "amount": 1}}]))]}),
    );
    for (answer, left) in [("Hush", 14), ("Stop", 19)] {
        let mut t = game(vec![
            hush.clone(),
            stop.clone(),
            twice.clone(),
            bolt.clone(),
            imp.clone(),
        ])
        .field(A, &["Imp"])
        .hand(A, &["Bolt", "Twice"])
        .hand(B, &[answer])
        .start();
        t.activate(A, "Imp", &[]);
        t.cast(A, "Bolt", &[]);
        let bolt = Target::Object(t.game.stack().last().unwrap().id);
        t.cast(A, "Twice", &[bolt]);
        t.resolve();
        assert_eq!(t.game.stack().len(), 3);
        t.cast_and_resolve(B, answer, &[]);
        assert_eq!(t.life(B), left);
    }
}

/// Rule 601.2c: how many targets there can be may depend on one that is chosen
/// before, and it isn't counted again later.
#[test]
fn as_many_as_they_have() {
    let many = card(
        "Many",
        json!({"types": ["instant"], "spell": {"targets": [
            {"what": {"player": "any"}},
            {"what": {"card_in": {"zone": "graveyard", "filter": {"owner": "you"}}}, "min": 0,
             "max": {"count": {"all": [{"type": "creature"}, {"controlled_by": {"target": 0}}]}}}],
            "effects": [{"return_to_hand": {"target": 1}}]}}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    for (whom, n) in [(A, 1), (B, 2)] {
        let mut t = game(vec![
            many.clone(),
            kill.clone(),
            creature("Bear", 2, 2),
            creature("Wolf", 2, 2),
        ])
        .field(A, &["Bear"])
        .field(B, &["Wolf", "Wolf"])
        .hand(A, &["Many"])
        .hand(B, &["Kill"]);
        t.seat(A).graveyard = vec!["Wolf".into(); 4];
        let mut t = t.start();
        t.submit(Choice::Cast(t.in_hand(A, "Many")));
        t.submit(Choice::Target(Target::Player(whom)));
        for _ in 0..n {
            let card = |c: &&Choice| matches!(c, Choice::Target(Target::Object(_)));
            t.submit(t.options().iter().find(card).unwrap().clone());
        }
        assert!(t.has_priority());
        let first = t.all_on_field(if whom == A { "Bear" } else { "Wolf" })[0];
        t.cast_and_resolve(B, "Kill", &[Target::Object(first)]);
        assert_eq!(t.hand_size(A), n);
    }
}

/// Rule 603.3c: modes that were chosen stay chosen for the other triggers of a
/// permanent that is gone. One without a mode left is removed.
#[test]
fn modes_of_what_has_left() {
    let gain = |n: i32| json!({"effects": [{"gain_life": {"amount": n}}]});
    let sage = with(
        creature("Sage", 1, 1),
        json!({"abilities": [{"triggered": {"when": {"dies": {"type": "creature"}},
            "do": {"unchosen": "this_turn", "modes": [gain(1), gain(10)]}}}]}),
    );
    let end = instant("End", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![sage, end, creature("Bear", 2, 2)])
        .field(A, &["Sage", "Bear", "Bear"])
        .hand(A, &["End"])
        .start();
    t.cast_and_resolve(A, "End", &[]);
    t.whatever();
    t.resolve_all();
    while !t.has_priority() {
        t.whatever();
        t.resolve_all();
    }
    assert_eq!(t.life(A), 31);
}

/// Rule 608.2g: a spell that has to be cast if possible can only be refused if
/// it costs mana. Without a legal target it can't be cast.
#[test]
fn casts_it_if_able() {
    let machine = |taxed: bool| {
        let all = json!({"rules_for": {"who": "each_player", "rules": [{"change_cost": {"spells": "any", "who": "any", "more": "{1}"}}]}});
        let cards = vec![
            instant(
                "Push",
                &[],
                json!([{"pick": {"from": {"cards_in": {"zone": "hand", "who": "you"}}}},
                       {"cast": {"what": "picked", "count": 1, "must": true}}]),
            ),
            instant("Slay", &[a_creature()], json!([{"destroy": {"target": 0}}])),
            creature("Bear", 2, 2),
            card("Tax", json!({"types": ["enchantment"], "abilities": [all]})),
        ];
        game(cards).field(A, if taxed { &["Tax"] } else { &[] })
    };
    let pushed = |mut t: Table, card: &str| {
        t.cast(A, "Push", &[]);
        t.resolve();
        if !t.has_priority() && t.asked() != "may_cast" {
            t.submit(Choice::Object(t.in_hand(A, card)));
        }
        t
    };
    let mut t = pushed(machine(false).hand(A, &["Push", "Bear"]).start(), "Bear");
    assert!(!t.options().contains(&Choice::No));
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(t.lives("Bear"));
    let t = pushed(machine(false).hand(A, &["Push", "Slay"]).start(), "Slay");
    assert!(t.has_priority() && t.holds(A, "Slay"));
}

/// Rule 601.2h: any number of cards can be exiled for a cost that says what
/// they have to be together, but not fewer than that takes.
#[test]
fn a_cost_for_cards_together() {
    let many = json!([{"exile": {"what": {"not": {"type": "land"}},
        "until": {"at_least": [{"kinds": {"of": "last", "what": "card_type"}}, 2]}}}]);
    let cards = vec![
        card(
            "Tomb",
            json!({"types": ["artifact"], "abilities": [activated(many, &[], json!([{"draw": {}}]))]}),
        ),
        creature("Bear", 2, 2),
        card("Rock", json!({"types": ["artifact"]})),
        card("Field", json!({"types": ["land"]})),
    ];
    let with = |graveyard: &[&str]| {
        let mut t = game(cards.clone()).field(A, &["Tomb"]);
        t.seat(A).graveyard = graveyard.iter().map(|n| n.to_string()).collect();
        t.start()
    };
    assert!(with(&["Bear", "Bear", "Field"]).activations("Tomb").is_empty());
    let mut t = with(&["Bear", "Bear", "Rock"]);
    t.submit(t.activations("Tomb")[0].clone());
    for _ in 0..2 {
        assert!(!t.options().contains(&Choice::Done));
        let Target::Object(bear) = dead(&t, A, "Bear") else {
            unreachable!()
        };
        let next = t.options().iter().find(|c| **c == Choice::Object(bear)).cloned();
        t.submit(next.unwrap_or_else(|| t.options()[0].clone()));
    }
    // Two creatures are not enough, and the third card completes it.
    let Target::Object(rock) = dead(&t, A, "Rock") else {
        unreachable!()
    };
    if t.options().contains(&Choice::Object(rock)) {
        t.submit(Choice::Object(rock));
    }
    t.resolve_all();
    assert!(t.game.player(A).graveyard.len() <= 1 && !t.in_graveyard(A, "Rock"));
}

/// Three artifacts, legendary permanents or Sagas at the same time are enough
/// for the rest of the game, for any number of players.
#[test]
fn an_enduring_story() {
    let bard = json!({"types": ["creature"], "power": 1, "toughness": 1, "keywords": ["storied"], "abilities": [
        {"static": {"affects": "this", "gives": [{"add_pt": [2, 0]}], "if": {"has_title": {"title": "enduring_story"}}}}]});
    let cards = vec![
        card("Bard", bard),
        card("Rock", json!({"types": ["artifact"]})),
        card(
            "Tale",
            json!({"types": ["enchantment"], "subtypes": ["Saga"], "abilities": [{"triggered": {
            "when": {"chapter": [3]}, "do": {"effects": [{"draw": {}}]}}}]}),
        ),
        card("King", json!({"types": ["enchantment"], "supertypes": ["legendary"]})),
        instant(
            "Sweep",
            &[],
            json!([{"destroy": {"each": {"not": {"type": "creature"}}}}]),
        ),
    ];
    let mut t = game(cards)
        .hand(A, &["King", "Sweep"])
        .field(A, &["Bard", "Rock", "Tale"])
        .start();
    assert_eq!(t.pt("Bard"), (1, 1));
    t.cast_and_resolve(A, "King", &[]);
    assert_eq!(t.pt("Bard"), (3, 1));
    t.cast_and_resolve(A, "Sweep", &[]);
    assert!(!t.lives("King") && t.pt("Bard") == (3, 1));
}

/// Rule 701.27: what can't transform stays as it is. The other side of a
/// planeswalker may have no loyalty of its own.
#[test]
fn what_cant_transform() {
    let cards = vec![
        card(
            "Moon",
            json!({"types": ["planeswalker"], "loyalty": 3, "layout": "transform", "faces": [
                {"name": "Sun", "types": ["planeswalker"], "colors": ["W"]}]}),
        ),
        instant(
            "Turn",
            &[json!({"permanent": "any"})],
            json!([{"transform": {"target": 0}}]),
        ),
        instant(
            "Stay",
            &[json!({"permanent": "any"})],
            json!([
            {"modify": {"what": {"target": 0}, "gives": [{"rule": "cant_transform"}]}}]),
        ),
    ];
    let mut t = game(cards)
        .hand(A, &["Turn", "Stay", "Turn"])
        .field(A, &["Moon"])
        .start();
    let it = t.target("Moon");
    t.cast_and_resolve(A, "Stay", &[it]);
    t.cast_and_resolve(A, "Turn", &[it]);
    assert!(t.lives("Moon"));
    t.go_to_turn(2, Step::Upkeep);
    t.cast_and_resolve(A, "Turn", &[it]);
    assert!(t.lives("Sun") && t.object("Sun").counters["loyalty"] == 3);
}
