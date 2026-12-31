//! Cards from outside the game (rule 400.11) with older rules: several faces, abilities that
//! work everywhere, copies of wishes, draws that are replaced, and cards in exile.

use crate::picking::{begin, choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// "You may reveal a [kind of] card you own from outside the game and put it into your hand.
/// Exile this spell."
fn wish(name: &str, kind: Json) -> Json {
    instant(
        name,
        &[],
        json!([
            {"pick": {"from": {"cards_in": {"zone": "outside", "who": "you", "filter": kind}}, "up_to": true, "reveal": true}},
            {"return_to_hand": "last"},
            {"exile": "this"}
        ]),
    )
}
fn with_sideboard(cards: Vec<Json>, side: &[&str]) -> Setup {
    let mut s = game(cards);
    s.seat(A).sideboard = side.iter().map(|n| n.to_string()).collect();
    s
}
fn outside(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).outside.len()
}
/// What a wish for these cards offers.
fn offered(kind: Json, cards: Vec<Json>, field: &[&str]) -> Vec<String> {
    let of = |c: &Json| c["name"].as_str().unwrap().to_string();
    let side: Vec<String> = cards.iter().map(of).collect();
    let side: Vec<&str> = side.iter().map(|n| n.as_str()).filter(|n| !field.contains(n)).collect();
    let mut all = cards.clone();
    all.push(wish("Wish", kind));
    let mut t = with_sideboard(all, &side).field(A, field).hand(A, &["Wish"]).start();
    begin(&mut t, "Wish", &[]);
    let found = names(&t);
    if t.has_priority() {
        assert!(found.is_empty());
    }
    found
}

/// Rules 604.3, 702.73a and 702.114a: changeling, devoid and a power that counts something work
/// out there. What changes other cards doesn't reach them (rule 400.11c).
#[test]
fn abilities_that_work_everywhere() {
    let cards = || {
        vec![
            with(
                keywords(creature("Shifter", 1, 1), &["changeling"]),
                json!({"cost": "{G}"}),
            ),
            with(
                keywords(creature("Void", 1, 1), &["devoid"]),
                json!({"cost": "{U}", "subtypes": ["Eldrazi"]}),
            ),
            with(creature("Bear", 2, 2), json!({"cost": "{G}", "subtypes": ["Bear"]})),
            with(
                creature("Counter", 0, 1),
                json!({"cost": "{G}", "abilities": [{"static": {"affects": "this", "gives": [
                    {"define_pt": [{"count": {"all": [{"type": "artifact"}, {"controller": "you"}]}}, 1]}]}}]}),
            ),
            card(
                "Paint",
                json!({"types": ["artifact"], "abilities": [{"static": {"affects": {"type": "creature"},
                    "gives": [{"set_colors": []}, {"add_subtype": "Elf"}]}}]}),
            ),
            card("Box", json!({"types": ["artifact"]})),
        ]
    };
    let field = ["Paint", "Box", "Box", "Box"];
    let got = |kind| offered(kind, cards(), &field);
    assert_eq!(got(json!({"subtype": "Elf"})), ["Shifter"]);
    assert_eq!(got(json!({"all": [{"type": "creature"}, "colorless"]})), ["Void"]);
    assert_eq!(got(json!({"power_at_least": 3})), ["Counter"]);
}

/// Rules 709.4, 712.6a and 720.4: both halves of a split card count, but only the front of a card
/// with two sides, and only the creature of one with an Adventure.
#[test]
fn several_faces() {
    let sorcery = |name: &str, cost: &str| json!({"name": name, "cost": cost, "types": ["sorcery"], "spell": {"effects": [{"draw": {}}]}});
    let front = |name: &str| with(creature(name, 2, 2), json!({"cost": "{G}"}));
    let cards = || {
        vec![
            json!({"name": "Fire Water", "layout": "split", "faces": [sorcery("Fire", "{1}{R}"), sorcery("Water", "{3}{U}")]}),
            with(
                front("Knight"),
                json!({"layout": "adventure", "faces": [sorcery("Quest", "{U}")]}),
            ),
            with(
                front("Turner"),
                json!({"layout": "modal", "faces": [sorcery("Turned", "{U}")]}),
            ),
            with(
                front("Werewolf"),
                json!({"layout": "transform", "faces": [creature("Wolf", 5, 5)]}),
            ),
        ]
    };
    let got = |kind| offered(kind, cards(), &[]);
    assert_eq!(got(json!({"type": "sorcery"})), ["Fire Water"]);
    assert_eq!(got(json!({"color": "U"})), ["Fire Water"]);
    assert_eq!(
        got(json!({"all": [{"color": "R"}, {"mana_value_at_least": 6}]})),
        ["Fire Water"]
    );
    assert_eq!(got(json!({"power_at_least": 3})), Vec::<String>::new());
    assert_eq!(got(json!({"type": "creature"})), ["Knight", "Turner", "Werewolf"]);
}

/// Rules 108.3 and 707.10a: whoever controls the copy of a wish chooses among their own cards.
/// The copy is exiled, and the wish itself too.
#[test]
fn a_copied_wish() {
    let twice = instant(
        "Twice",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let cards = vec![
        wish("Wish", json!("any")),
        twice,
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
    ];
    let mut t = with_sideboard(cards, &["Bear", "Ox"])
        .hand(A, &["Wish", "Twice"])
        .start();
    t.cast(A, "Wish", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Twice", &[spell]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Bear");
    t.resolve();
    assert_eq!(names(&t), ["Ox"]);
    choose(&mut t, "Ox");
    assert!(t.holds(A, "Bear") && t.holds(A, "Ox") && outside(&t, A) == 0);
    assert_eq!(t.game.exile().len(), 1);
}

/// Rule 614.11: "The next time you would draw a card this turn, instead put a card you own from
/// outside the game into your hand." Only the first card, also without any card outside.
#[test]
fn instead_of_a_draw() {
    let ring = instant(
        "Ring",
        &[],
        json!([{"rules_for": {"until": "end_of_turn", "rules": [{"instead_of_draw": {"once": true, "do": [
            {"pick": {"from": {"cards_in": {"zone": "outside", "who": "you", "filter": "any"}}}},
            {"return_to_hand": "last"}]}}]}}]),
    );
    let two = instant("Two", &[], json!([{"draw": {"count": 2}}]));
    let bear = creature("Bear", 2, 2);
    for side in [&["Bear"][..], &[]] {
        let cards = vec![ring.clone(), two.clone(), bear.clone()];
        let mut t = with_sideboard(cards, side).hand(A, &["Ring", "Two", "Two"]).start();
        t.cast_and_resolve(A, "Ring", &[]);
        let library = t.game.player(A).library.len();
        t.cast_and_resolve(A, "Two", &[]);
        t.whatever();
        assert_eq!(t.hand_size(A), 2 + side.len());
        assert_eq!(library - t.game.player(A).library.len(), 1);
        assert_eq!(t.holds(A, "Bear"), side.len() == 1);
        t.cast_and_resolve(A, "Two", &[]);
        assert_eq!(library - t.game.player(A).library.len(), 3);
    }
}

/// "From outside the game, or a face-up one you own in exile": also one that an opponent exiled,
/// but no card that lies face down, and none that belongs to somebody else.
#[test]
fn or_from_exile() {
    let from = json!({"together": [
        {"cards_in": {"zone": "outside", "who": "you", "filter": {"type": "creature"}}},
        {"cards_in": {"zone": "exile", "who": "each_player",
            "filter": {"all": [{"type": "creature"}, {"owner": "you"}, {"not": "face_down"}]}}}]});
    let coax = instant(
        "Coax",
        &[],
        json!([{"pick": {"from": from, "up_to": true, "reveal": true}}, {"return_to_hand": "last"}]),
    );
    let away = instant("Away", &[a_creature()], json!([{"exile": {"target": 0}}]));
    let hide = instant(
        "Hide",
        &[],
        json!([{"exile_face_down": {"what": {"top_cards": {}}, "seen_by": "you"}}]),
    );
    let mut t = with_sideboard(
        vec![
            coax,
            away,
            hide,
            creature("Bear", 2, 2),
            creature("Ox", 3, 3),
            creature("Cow", 1, 1),
            creature("Hen", 1, 1),
        ],
        &["Bear"],
    )
    .field(A, &["Ox"])
    .field(B, &["Cow"])
    .hand(A, &["Coax", "Hide"])
    .hand(B, &["Away", "Away"])
    .on_top(A, &["Hen"])
    .start();
    t.cast_and_resolve(A, "Hide", &[]);
    for name in ["Ox", "Cow"] {
        t.cast(B, "Away", &[t.target(name)]);
        t.resolve();
    }
    assert_eq!(t.game.exile().len(), 3);
    begin(&mut t, "Coax", &[]);
    assert_eq!(names(&t), ["Bear", "Ox"]);
    choose(&mut t, "Ox");
    assert!(t.holds(A, "Ox") && outside(&t, A) == 1);
}

/// Rule 400.11b: it stays in the game. Shuffled into the library it can be drawn, and the next
/// wish doesn't find it.
#[test]
fn it_goes_into_the_library() {
    let back = instant(
        "Back",
        &[],
        json!([{"put_on_library": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "creature"}}}}},
            {"draw": {}}]),
    );
    let cards = vec![wish("Wish", json!({"type": "creature"})), back, creature("Bear", 2, 2)];
    let mut t = with_sideboard(cards, &["Bear"])
        .hand(A, &["Wish", "Wish", "Back"])
        .start();
    begin(&mut t, "Wish", &[]);
    choose(&mut t, "Bear");
    t.cast_and_resolve(A, "Back", &[]);
    t.whatever();
    assert!(t.holds(A, "Bear"));
    begin(&mut t, "Wish", &[]);
    assert!(names(&t).is_empty());
}

/// Rule 701.20a: everybody sees what was revealed, and nobody what stays outside.
#[test]
fn it_is_revealed() {
    let cards = vec![wish("Wish", json!("any")), creature("Bear", 2, 2), creature("Ox", 3, 3)];
    let mut t = with_sideboard(cards, &["Bear", "Ox"]).hand(A, &["Wish"]).start();
    let (bear, ox) = (t.game.player(A).outside[0], t.game.player(A).outside[1]);
    let sees = |t: &Table, id| t.game.view(B).card(id).is_some();
    assert!(!sees(&t, bear) && !sees(&t, ox));
    begin(&mut t, "Wish", &[]);
    assert!(!sees(&t, bear) && !sees(&t, ox));
    choose(&mut t, "Bear");
    t.whatever();
    let revealed = t.log.iter().filter(|e| matches!(e, Event::Revealed { .. })).count();
    assert_eq!(revealed, 1);
    assert!(!sees(&t, ox));
}
