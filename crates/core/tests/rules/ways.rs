//! Cards with more than one face, and other ways to cast a card.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn sorcery(name: &str, n: i32) -> Json {
    card(name, json!({"types": ["sorcery"], "spell": {"effects": gain(n)}}))
}
fn forest(name: &str) -> Json {
    json!({"name": name, "types": ["land"], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}
    ]})
}
fn two_faced(front: Json, back: Json, layout: &str) -> Json {
    with(front, json!({"layout": layout, "faces": [back]}))
}

// ---- Double-faced cards ----

fn werewolf() -> Json {
    let turn = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"transform": "this"}]}}});
    two_faced(
        with(
            creature("Villager", 1, 1),
            json!({"cost": "{1}{G}", "abilities": [turn]}),
        ),
        json!({"name": "Beast", "types": ["creature"], "colors": ["G"], "power": 5, "toughness": 4,
               "keywords": ["trample"]}),
        "transform",
    )
}

/// Rules 712.8, 712.9, 202.3b: the back has its own characteristics and the
/// mana value of the front. It is the same object, so damage stays.
#[test]
fn transforming() {
    let ping = instant(
        "Ping",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let pump = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![werewolf(), ping, pump])
        .field(A, &["Villager"])
        .hand(A, &["Ping", "Grow"])
        .start();
    let id = t.on_field("Villager");
    t.cast_and_resolve(A, "Grow", &[Target::Object(id)]);
    t.cast_and_resolve(A, "Ping", &[Target::Object(id)]);
    t.activate(A, "Villager", &[]);
    t.resolve_all();
    let o = t.object("Beast");
    assert_eq!((o.id, o.damage), (id, 1));
    assert_eq!(t.pt("Beast"), (6, 5));
    assert_eq!(t.now("Beast").mana_value, 2);
    assert!(t.now("Beast").has(&Keyword::Trample));
    assert!(t.activations("Beast").is_empty(), "the back has no such ability");
}

/// Rule 712.8a: everywhere but on the battlefield and the stack only the front
/// counts, so it returns as the front.
#[test]
fn transformed_card_goes_back_to_its_front() {
    let bounce = instant("Bounce", &[a_creature()], json!([{"return_to_hand": {"target": 0}}]));
    let mut t = game(vec![werewolf(), bounce])
        .field(A, &["Villager"])
        .hand(A, &["Bounce"])
        .start();
    t.activate(A, "Villager", &[]);
    t.resolve_all();
    let beast = t.target("Beast");
    t.cast_and_resolve(A, "Bounce", &[beast]);
    assert!(t.holds(A, "Villager"));
}

/// Rule 701.27e, 712.10: a card without a back does nothing, and "enters
/// transformed" puts it onto the battlefield with the back up.
#[test]
fn entering_transformed() {
    let turn = instant("Turn", &[a_creature()], json!([{"transform": {"target": 0}}]));
    let back = instant(
        "Return",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}, "transformed": true}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![werewolf(), creature("Bear", 2, 2), turn, back, kill])
        .field(A, &["Villager", "Bear"])
        .hand(A, &["Turn", "Return", "Return", "Kill", "Kill"])
        .start();
    let (bear, villager) = (t.target("Bear"), t.target("Villager"));
    t.cast_and_resolve(A, "Turn", &[bear]);
    assert!(t.lives("Bear"));
    t.cast_and_resolve(A, "Kill", &[bear]);
    t.cast_and_resolve(A, "Kill", &[villager]);
    let dead = |t: &Table, name: &str| {
        let ids = &t.game.player(A).graveyard;
        Target::Object(*ids.iter().find(|i| t.game.name(**i) == name).unwrap())
    };
    let villager = dead(&t, "Villager");
    t.cast_and_resolve(A, "Return", &[villager]);
    assert!(t.lives("Beast"));
    let bear = dead(&t, "Bear");
    t.cast_and_resolve(A, "Return", &[bear]);
    assert!(
        !t.lives("Bear"),
        "a card without a back stays where it is (rule 712.14a)"
    );
}

/// Rule 712.11b: a modal double-faced card is cast or played as either side.
#[test]
fn modal_double_faced_cards() {
    let c = two_faced(sorcery("Song", 3), forest("Song Glade"), "modal");
    let mut t = game(vec![c]).hand(A, &["Song", "Song"]).start();
    let land = |c: &&Choice| matches!(c, Choice::PlayLandAs { side: 1, .. });
    assert_eq!(t.ways("Song").len(), 2);
    let play = t.options().iter().find(land).expect("the back is a land").clone();
    t.submit(play);
    assert!(t.lives("Song Glade"));
    assert!(!t.options().iter().any(|c| land(&c)), "one land a turn");
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!(t.life(A), 23);
    assert!(t.in_graveyard(A, "Song"));
}

/// Rule 710: a flipped permanent keeps its cost and never flips back.
#[test]
fn flip_cards() {
    let flip = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"transform": "this"}]}}});
    let c = two_faced(
        with(
            creature("Student", 1, 1),
            json!({"cost": "{1}{U}", "abilities": [flip]}),
        ),
        json!({"name": "Master", "types": ["creature"], "power": 4, "toughness": 4, "abilities": [flip]}),
        "flip",
    );
    let mut t = game(vec![c]).field(A, &["Student"]).start();
    t.activate(A, "Student", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Master"), (4, 4));
    assert_eq!(t.now("Master").mana_value, 2);
    assert!(t.now("Master").colors.contains(&Color::U));
    t.activate(A, "Master", &[]);
    t.resolve_all();
    assert!(t.lives("Master"));
}

// ---- Split cards ----

fn split(layout: &str) -> Json {
    json!({"name": "Fire Water", "layout": layout, "faces": [
        with(sorcery("Fire", 1), json!({"cost": "{0}", "colors": ["R"]})),
        with(sorcery("Water", 10), json!({"cost": "{3}", "colors": ["U"]}))
    ]})
}

/// Rules 709.3, 709.4: one half is cast, and only it is on the stack. In
/// other zones the card has the characteristics of both.
#[test]
fn split_cards() {
    let mut t = game(vec![split("split"), mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Fire Water", "Fire Water"])
        .start();
    let card = t.game.view(A).hand[0].now.clone();
    assert_eq!(card.mana_value, 3);
    assert_eq!(card.colors.len(), 2);
    assert_eq!(t.ways("Fire Water").len(), 4);
    t.cast_by(A, "Water", "");
    let on_stack = t.game.view(A).stack[0].clone();
    assert_eq!(on_stack.name, "Water");
    t.resolve_all();
    assert_eq!(t.life(A), 30);
    assert!(t.in_graveyard(A, "Fire Water"));
}

/// Rule 702.102: with fuse both halves are cast as one spell, left half first,
/// but only from the hand.
#[test]
fn fuse() {
    let mut t = game(vec![split("fuse"), mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Fire Water"])
        .start();
    t.cast_by(A, "Fire Water", "");
    let s = &t.game.view(A).stack[0];
    assert_eq!(s.parts.len(), 2);
    t.resolve_all();
    assert_eq!(t.life(A), 31);
}

/// Rule 702.127: the second half of an aftermath card is only cast from the
/// graveyard, and then exiled.
#[test]
fn aftermath() {
    let c = json!({"name": "Dusk Dawn", "layout": "aftermath", "faces": [sorcery("Dusk", 1), sorcery("Dawn", 10)]});
    let mut t = game(vec![c]).hand(A, &["Dusk Dawn"]).start();
    assert_eq!(t.ways("Dusk Dawn").len(), 1);
    t.cast_and_resolve(A, "Dusk Dawn", &[]);
    assert_eq!(t.life(A), 21);
    assert!(t.in_graveyard(A, "Dusk Dawn"));
    let found = t.ways("Dusk Dawn");
    assert_eq!(found.len(), 1, "{found:?}");
    t.cast_by(A, "Dawn", "aftermath");
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    assert!(!t.in_graveyard(A, "Dusk Dawn"));
    assert_eq!(t.game.view(A).exile.len(), 1);
}

// ---- Adventures and the like ----

/// Rule 715: the Adventure is exiled as it resolves and the creature can be
/// cast from there. A countered Adventure goes to the graveyard.
#[test]
fn adventure() {
    let c = two_faced(
        creature("Knight", 3, 3),
        with(sorcery("Quest", 2), json!({"subtypes": ["Adventure"]})),
        "adventure",
    );
    let counter = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![c, counter])
        .hand(A, &["Knight", "Knight"])
        .hand(B, &["No"])
        .start();
    t.cast_by(A, "Quest", "");
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    let exiled = t.game.view(A).exile[0].id;
    let view = t.game.view(A);
    let from_exile: Vec<u8> = view
        .casting
        .iter()
        .filter(|w| w.object == exiled)
        .map(|w| w.side)
        .collect();
    assert_eq!(from_exile, [0], "only the creature");
    t.submit(Choice::Cast(exiled));
    t.resolve_all();
    assert!(t.lives("Knight"));

    t.cast_by(A, "Quest", "");
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[spell]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Knight"));
}

/// Rule 718: a prototyped permanent keeps the other cost, colour, power and
/// toughness, and everything else.
#[test]
fn prototype() {
    let c = with(
        creature("Golem", 6, 6),
        json!({"types": ["artifact", "creature"], "cost": "{7}", "keywords": ["vigilance"], "layout": "prototype",
               "faces": [{"name": "Golem", "types": ["artifact", "creature"], "cost": "{G}", "power": 2, "toughness": 2,
                          "keywords": ["vigilance"]}]}),
    );
    let mut t = game(vec![c, mana_rock("Rock", "{G}")])
        .field(A, &["Rock"])
        .hand(A, &["Golem"])
        .start();
    let found = t.ways("Golem");
    assert_eq!(found.len(), 1);
    t.cast_by(A, "Golem", "");
    t.resolve_all();
    assert_eq!(t.pt("Golem"), (2, 2));
    assert_eq!(t.now("Golem").mana_value, 1);
    assert!(t.now("Golem").colors.iter().eq([&Color::G]));
}

// ---- Other ways to cast ----

/// Rule 702.34: flashback with a cost that is not only mana.
#[test]
fn flashback_with_any_cost() {
    let c = with(
        sorcery("Echo", 4),
        json!({"flashback": [{"mana": "{1}"}, {"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2), mana_rock("Rock", "{C}")])
        .field(A, &["Bear", "Rock"])
        .hand(A, &["Echo"])
        .start();
    t.cast_and_resolve(A, "Echo", &[]);
    t.cast_by(A, "Echo", "flashback");
    t.whatever();
    assert!(!t.lives("Bear"));
    t.resolve_all();
    assert_eq!(t.life(A), 28);
    assert_eq!(t.game.view(A).exile.len(), 1);
    assert!(t.ways("Echo").is_empty());
}

/// Rule 702.138: escape exiles other cards from the graveyard, and what
/// escaped remembers it.
#[test]
fn escape() {
    let c = with(
        creature("Phoenix", 2, 2),
        json!({"ways": [{"name": "escape", "from": "graveyard", "cost": [{"mana": "{0}"}, {"exile": {"count": 2}}]}],
               "abilities": [{"enters_with": {"counters": [["+1/+1", 1]], "if": {"cast_as": "escape"}}}]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![c, kill, sorcery("One", 1)])
        .hand(A, &["Phoenix", "Kill", "One"])
        .start();
    t.cast_and_resolve(A, "Phoenix", &[]);
    assert_eq!(t.pt("Phoenix"), (2, 2));
    let bird = t.target("Phoenix");
    t.cast_and_resolve(A, "Kill", &[bird]);
    assert!(t.ways("Phoenix").is_empty(), "one other card is not enough");
    t.cast_and_resolve(A, "One", &[]);
    t.cast_by(A, "Phoenix", "escape");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Phoenix"), (3, 3));
    assert_eq!(t.game.view(A).exile.len(), 2);
}

/// Rule 702.74: evoke is a cheaper way, and the permanent is sacrificed.
#[test]
fn evoke() {
    let c = with(
        creature("Whale", 5, 5),
        json!({"cost": "{6}", "ways": [{"name": "evoke", "cost": "{0}"}], "abilities": [
            trigger(json!({"enters": "this"}), gain(3)),
            {"triggered": {"when": {"enters": "this"}, "if": {"cast_as": "evoke"},
                           "do": {"effects": [{"sacrifice_objects": "this"}]}}}
        ]}),
    );
    let mut t = game(vec![c]).hand(A, &["Whale"]).start();
    t.cast_by(A, "Whale", "evoke");
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    assert!(t.in_graveyard(A, "Whale"));
}

/// Rule 702.96: overload replaces "target" by "each", so there are no targets.
#[test]
fn overload() {
    let c = card(
        "Gust",
        json!({"types": ["instant"], "cost": "{0}",
               "spell": {"targets": [{"what": a_creature()}], "effects": [{"return_to_hand": {"target": 0}}]},
               "ways": [{"name": "overload", "cost": "{0}",
                         "spell": {"effects": [{"return_to_hand": {"each": {"type": "creature"}}}]}}]}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2), creature("Ogre", 3, 3)])
        .field(B, &["Bear", "Ogre"])
        .hand(A, &["Gust"])
        .start();
    t.cast_by(A, "Gust", "overload");
    t.resolve_all();
    assert!(!t.lives("Bear") && !t.lives("Ogre"));
}

/// Rule 118.9: an alternative cost can depend on the situation.
#[test]
fn alternative_cost_with_a_condition() {
    let c = with(
        sorcery("Gift", 4),
        json!({"cost": "{9}", "ways": [{"name": "free", "cost": "{0}",
               "if": {"at_least": [{"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}, 1]}}]}),
    );
    let mut t = game(vec![c, creature("Bear", 2, 2)]).hand(A, &["Gift", "Bear"]).start();
    assert!(t.ways("Gift").is_empty());
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.ways("Gift").len(), 1);
}

/// Rule 401.5, 116.2: a permanent that shows the top card and lets its
/// controller play from there.
#[test]
fn playing_from_the_top_of_the_library() {
    let oracle = card(
        "Oracle",
        json!({"types": ["enchantment"], "abilities": [
            {"see_top_card": {"everyone": false}},
            {"play_from": {"zone": "library", "what": {"type": "creature"}}}
        ]}),
    );
    let mut t = game(vec![oracle, creature("Bear", 2, 2), sorcery("One", 1)])
        .field(A, &["Oracle"])
        .on_top(A, &["Bear", "One"])
        .start();
    assert_eq!(t.game.view(A).looking_at[0].now.name, "Bear");
    assert!(t.game.view(B).looking_at.is_empty());
    let top = t.game.view(A).looking_at[0].id;
    t.submit(Choice::Cast(top));
    t.resolve_all();
    assert!(t.lives("Bear"));
    assert_eq!(t.game.view(A).looking_at[0].now.name, "One");
    assert!(t.ways("One").is_empty());
}
