//! Looking at, revealing and picking cards, mixed with older rules: searching,
//! drawing, playing lands, Auras, cards with two faces, players who leave.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn top(n: u32) -> Json {
    json!({"top_cards": {"count": n}})
}
fn hut() -> Json {
    card("Hut", json!({"types": ["land"]}))
}
fn gains(name: &str, when: Json) -> Json {
    watcher(name, when)
}
fn begin(t: &mut Table, name: &str, targets: &[Target]) {
    t.cast(A, name, targets);
    t.resolve();
}
fn names(t: &Table) -> Vec<String> {
    let objects = t.options().iter().filter_map(|c| match c {
        Choice::Object(id) => Some(t.game.name(*id)),
        _ => None,
    });
    let mut all: Vec<String> = objects.collect();
    all.sort();
    all
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", names(t))));
}
/// "Look at the top two cards. Put one into your hand and the rest into your
/// graveyard."
fn dig(what: Json) -> Json {
    instant(
        "Dig",
        &[],
        json!([
            {"pick": {"from": top(3), "what": what, "up_to": true}},
            {"return_to_hand": "last"},
            {"put_into_graveyard": "rest"}
        ]),
    )
}

/// Rules 121.5, 701.23, 701.20: looking at the top cards is no search, and
/// putting one of them into the hand is no draw.
#[test]
fn neither_a_search_nor_a_draw() {
    let calm = card(
        "Calm",
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": "each_player", "rules": ["cant_search", {"draw_limit": 0}]}}]}),
    );
    let mut t = game(vec![
        calm,
        dig(json!("any")),
        hut(),
        creature("Bear", 2, 2),
        gains("Draws", json!({"draws": "you"})),
    ])
    .field(A, &["Calm", "Draws"])
    .on_top(A, &["Bear", "Hut", "Bear"])
    .hand(A, &["Dig"])
    .start();
    begin(&mut t, "Dig", &[]);
    assert_eq!(names(&t), ["Bear", "Bear", "Hut"]);
    choose(&mut t, "Hut");
    t.resolve_all();
    assert!(t.holds(A, "Hut") && t.in_graveyard(A, "Bear"));
    assert_eq!(t.life(A), 20);
}

/// Rules 712.8a, 709.4, 202.3e: a card in a library has only its front face, or
/// both halves of a split card together, and X is 0.
#[test]
fn faces_in_a_library() {
    let mage = with(
        creature("Mage", 2, 2),
        json!({"cost": "{3}", "layout": "modal", "faces": [{"name": "Tower", "types": ["land"]}]}),
    );
    let half =
        |name: &str, cost: &str| json!({"name": name, "cost": cost, "types": ["instant"], "spell": {"effects": []}});
    let both =
        json!({"name": "Fire Water", "layout": "split", "faces": [half("Fire", "{1}{R}"), half("Water", "{3}{U}")]});
    let flood = with(instant("Flood", &[], json!([])), json!({"cost": "{X}{X}{U}"}));
    let see = |what: Json| {
        let mut t = game(vec![mage.clone(), both.clone(), flood.clone(), dig(what)])
            .on_top(A, &["Mage", "Fire Water", "Flood"])
            .hand(A, &["Dig"])
            .start();
        begin(&mut t, "Dig", &[]);
        names(&t)
    };
    assert_eq!(see(json!({"type": "land"})), [""; 0]);
    assert_eq!(see(json!({"mana_value_at_most": 2})), ["Flood"]);
    assert_eq!(see(json!({"mana_value_at_least": 6})), ["Fire Water"]);
    assert_eq!(see(json!({"all": [{"color": "R"}, {"color": "U"}]})), ["Fire Water"]);
}

/// Rules 305.4, 401.5: a land that an effect puts onto the battlefield was not
/// played, and an instant card stays where it is (rule 304.4).
#[test]
fn putting_cards_onto_the_battlefield() {
    let down = instant(
        "Down",
        &[],
        json!([{"pick": {"from": top(3), "count": 2}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![
        down,
        hut(),
        creature("Bear", 2, 2),
        gains("Lands", json!({"plays_land": {}})),
    ])
    .field(A, &["Lands"])
    .on_top(A, &["Hut", "Down", "Bear"])
    .hand(A, &["Down", "Hut"])
    .start();
    let library = t.game.player(A).library.len();
    begin(&mut t, "Down", &[]);
    choose(&mut t, "Hut");
    choose(&mut t, "Down");
    t.resolve_all();
    assert!(t.lives("Hut"));
    assert_eq!((t.life(A), t.game.player(A).library.len()), (20, library - 1));
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    t.submit(t.options().iter().find(land).expect("the land for this turn").clone());
    t.resolve_all();
    assert_eq!((t.all_on_field("Hut").len(), t.life(A)), (2, 21));
}

/// Rules 303.4f, 303.4g: an Aura from the library is put onto something that its
/// controller chooses, without targeting. If there is nothing, it stays.
#[test]
fn auras_from_the_library() {
    let wings = json!({"name": "Wings", "cost": "{1}", "types": ["enchantment"], "subtypes": ["Aura"],
        "enchant": {"type": "creature"}, "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]});
    let down = instant(
        "Down",
        &[],
        json!([{"pick": {"from": top(2), "what": {"type": "enchantment"}}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let ghost = keywords(creature("Ghost", 1, 1), &["hexproof"]);
    for (field, there) in [(vec!["Ghost"], true), (vec![], false)] {
        let mut t = game(vec![wings.clone(), down.clone(), hut(), ghost.clone()])
            .field(B, &field)
            .on_top(A, &["Hut", "Wings"])
            .hand(A, &["Down"])
            .start();
        begin(&mut t, "Down", &[]);
        t.whatever();
        t.resolve_all();
        assert_eq!(t.lives("Wings"), there);
        if there {
            assert_eq!(t.pt("Ghost"), (2, 2));
        } else {
            let library = &t.game.player(A).library;
            assert_eq!(t.game.name(library[library.len() - 2]), "Wings");
        }
    }
}

/// Rule 614.6: "put the rest into your graveyard" while something exiles them
/// instead.
#[test]
fn the_rest_goes_somewhere_else() {
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [{"instead_of_graveyard": {"what": "any", "to": "exile"}}]}),
    );
    for field in [vec!["Void"], vec![]] {
        let mut t = game(vec![
            void.clone(),
            dig(json!({"type": "land"})),
            hut(),
            creature("Bear", 2, 2),
        ])
        .field(A, &field)
        .on_top(A, &["Bear", "Hut", "Bear"])
        .hand(A, &["Dig"])
        .start();
        begin(&mut t, "Dig", &[]);
        choose(&mut t, "Hut");
        t.resolve_all();
        assert_eq!(
            (t.in_exile("Bear"), t.in_graveyard(A, "Bear")),
            (!field.is_empty(), field.is_empty())
        );
        assert_eq!(t.life(A), 20);
    }
}

/// Rule 800.4a: the player who has to choose leaves the game. The spell goes on
/// without the choice.
#[test]
fn the_one_who_chooses_leaves() {
    let hand = json!({"cards_in": {"zone": "hand", "who": "that_player"}});
    let tribute = instant(
        "Tribute",
        &[],
        json!([
            {"pick": {"who": "each_opponent", "from": hand}},
            {"discard_cards": "last"},
            {"gain_life": {"amount": 1}}
        ]),
    );
    let mut t = game(vec![tribute, hut(), creature("Bear", 2, 2)])
        .players(3)
        .hand(A, &["Tribute"])
        .hand(B, &["Bear", "Hut"])
        .hand(C, &["Bear", "Hut"])
        .start();
    begin(&mut t, "Tribute", &[]);
    assert_eq!(t.player_to_act(), B);
    t.leave(B);
    assert_eq!(
        (t.player_to_act(), names(&t)),
        (C, vec!["Bear".to_string(), "Hut".into()])
    );
    choose(&mut t, "Hut");
    t.resolve_all();
    assert!(t.in_graveyard(C, "Hut") && t.holds(C, "Bear"));
    assert_eq!(t.life(A), 21);
}

/// Rules 701.20a, 701.20b: a revealed hand is seen by everyone while the spell
/// needs it. A hand that one player looks at is seen by nobody else.
#[test]
fn who_sees_a_hand() {
    let hand = json!({"cards_in": {"zone": "hand", "who": {"target": 0}}});
    let spell = |name: &str, how: &str| {
        instant(
            name,
            &[json!({"player": "opponent"})],
            json!([{ how: hand }, {"pick": {"from": "last"}}, {"discard_cards": "last"}]),
        )
    };
    let seen = |t: &Table, p| t.game.view(p).looking_at.len();
    for (name, others) in [("Pry", 2), ("Peek", 0)] {
        let mut t = game(vec![
            spell("Pry", "reveal"),
            spell("Peek", "look_at"),
            hut(),
            creature("Bear", 2, 2),
        ])
        .players(3)
        .hand(A, &[name])
        .hand(B, &["Bear", "Hut"])
        .start();
        begin(&mut t, name, &[Target::Player(B)]);
        if t.asked() == "look" {
            assert_eq!((seen(&t, A), seen(&t, C)), (2, others));
            t.submit(Choice::Done);
        }
        assert_eq!((t.player_to_act(), names(&t).len()), (A, 2));
        assert_eq!((seen(&t, A), seen(&t, C)), (2, others));
        choose(&mut t, "Bear");
        t.resolve_all();
        assert!(t.in_graveyard(B, "Bear"));
        assert_eq!((seen(&t, A), seen(&t, C)), (0, 0));
    }
}

/// Rule 604.3: what defines the power of a creature works in every zone.
#[test]
fn power_of_a_card_in_a_library() {
    let field = json!({"count": {"all": [{"type": "land"}, {"controller": "you"}]}});
    let golem = with(
        creature("Golem", 0, 4),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"define_pt": [field, null]}]}}]}),
    );
    for (huts, there) in [(2, true), (3, false)] {
        let mut t = game(vec![
            golem.clone(),
            hut(),
            dig(json!({"all": [{"type": "creature"}, {"power_at_most": 2}]})),
        ])
        .field(A, &vec!["Hut"; huts])
        .on_top(A, &["Golem"])
        .hand(A, &["Dig"])
        .start();
        begin(&mut t, "Dig", &[]);
        assert_eq!(names(&t).len(), there as usize);
    }
}
