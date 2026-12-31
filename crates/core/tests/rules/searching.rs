//! Searching libraries (rule 701.23) with a `pick`, for cards that say more
//! about what was found than where it goes.

use crate::picking::*;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn library_of(who: Json) -> Json {
    json!({"cards_in": {"zone": "library", "who": who}})
}
fn with_spell(name: &str, targets: &[Json], effects: Json) -> Vec<Json> {
    let mut all = cards();
    all.push(instant(name, targets, effects));
    all
}
/// Whether a library was shuffled since the last time this was asked.
fn shuffled(t: &mut Table) -> bool {
    let events = std::mem::take(&mut t.log);
    events.iter().any(|e| matches!(e, Event::Shuffled { .. }))
}

/// "Search your library for up to two creature cards, reveal those cards, put
/// one onto the battlefield tapped and the other into your hand, then shuffle."
#[test]
fn one_here_and_one_there() {
    let effects = json!([
        {"pick": {"from": library_of(json!("you")), "what": {"type": "creature"}, "count": 2, "up_to": true,
                  "reveal": true, "search": true}},
        {"pick": {"from": "last"}},
        {"put_onto_battlefield": {"what": "last", "tapped": true}},
        {"return_to_hand": "rest"},
        {"shuffle": "you"}
    ]);
    let mut t = game(with_spell("Till", &[], effects))
        .on_top(A, &["Hut", "Bear", "Ox"])
        .hand(A, &["Till"])
        .start();
    begin(&mut t, "Till", &[]);
    assert_eq!(names(&t), ["Bear", "Ox"]);
    choose(&mut t, "Bear");
    choose(&mut t, "Ox");
    shuffled(&mut t);
    choose(&mut t, "Ox");
    assert!(t.object("Ox").tapped && t.holds(A, "Bear") && shuffled(&mut t));
}

/// "Search your library for three cards and reveal them. Target opponent
/// chooses one. Put that card into your hand and the rest into your graveyard."
/// Three cards that don't have to be anything special have to be found (rule
/// 701.23c), those with a quality don't (rule 701.23b).
#[test]
fn an_opponent_chooses() {
    for (what, stop) in [(json!("any"), false), (json!({"type": "creature"}), true)] {
        let effects = json!([
            {"pick": {"from": library_of(json!("you")), "what": what, "count": 3, "reveal": true, "search": true}},
            {"pick": {"from": "last", "who": {"target": 0}}},
            {"return_to_hand": "last"},
            {"put_into_graveyard": "rest"},
            {"shuffle": "you"}
        ]);
        let mut t = game(with_spell("Hunch", &[json!({"player": "opponent"})], effects))
            .on_top(A, &["Bear", "Ox", "Cow", "Hut"])
            .hand(A, &["Hunch"])
            .start();
        begin(&mut t, "Hunch", &[Target::Player(B)]);
        assert_eq!(t.options().contains(&Choice::Done), stop);
        for name in ["Bear", "Ox", "Cow"] {
            choose(&mut t, name);
        }
        assert_eq!((t.player_to_act(), names(&t).len()), (B, 3));
        choose(&mut t, "Cow");
        assert!(t.holds(A, "Cow") && t.in_graveyard(A, "Bear") && t.in_graveyard(A, "Ox"));
    }
}

/// "Search your library and/or graveyard for a creature card and put it into
/// your hand. If you search your library this way, shuffle."
#[test]
fn library_or_graveyard() {
    let graveyard = json!({"cards_in": {"zone": "graveyard", "who": "you"}});
    let effects = json!([
        {"mill": {"count": 1}},
        {"pick": {"from": {"together": [library_of(json!("you")), graveyard]}, "what": {"type": "creature"},
                  "search": true, "library_optional": true}},
        {"return_to_hand": "last"},
        {"shuffle": "searched"}
    ]);
    let mut all = with_spell("Trail", &[], effects);
    all.push(watcher("Eye", json!({"searches_library": "opponent"})));
    for both in [true, false] {
        let mut t = game(all.clone())
            .field(B, &["Eye"])
            .on_top(A, &["Cow", "Bear", "Ox"])
            .hand(A, &["Trail"])
            .start();
        begin(&mut t, "Trail", &[]);
        assert!(matches!(t.kind(), DecisionKind::SearchToo { .. }));
        shuffled(&mut t);
        t.submit(if both { Choice::Yes } else { Choice::No });
        assert_eq!(names(&t), if both { vec!["Bear", "Cow", "Ox"] } else { vec!["Cow"] });
        choose(&mut t, "Cow");
        t.resolve_all();
        assert!(t.holds(A, "Cow"));
        assert_eq!((shuffled(&mut t), t.life(B)), (both, if both { 21 } else { 20 }));
    }
}

/// "Whenever an opponent searches their library" is about their own library,
/// for every kind of search.
#[test]
fn seeing_others_search() {
    let mine = json!([{"search": {"what": {"type": "creature"}, "to": "hand"}}]);
    let yours = json!([
        {"pick": {"from": library_of(json!({"target": 0})), "search": true}},
        {"put_onto_battlefield": {"what": "last", "yours": true}},
        {"shuffle": {"target": 0}}
    ]);
    let mut all = with_spell("Find", &[], mine);
    all.push(instant("Steal", &[json!({"player": "opponent"})], yours));
    all.push(watcher("Eye", json!({"searches_library": "opponent"})));
    let mut t = game(all)
        .field(B, &["Eye"])
        .on_top(A, &["Bear"])
        .on_top(B, &["Ox"])
        .hand(A, &["Find", "Steal"])
        .start();
    begin(&mut t, "Find", &[]);
    choose(&mut t, "Bear");
    t.resolve_all();
    assert_eq!((t.holds(A, "Bear"), t.life(B)), (true, 21));
    begin(&mut t, "Steal", &[Target::Player(B)]);
    choose(&mut t, "Ox");
    t.resolve_all();
    assert_eq!((t.now("Ox").controller, t.life(B)), (A, 21));
}

/// Rule 701.23e: who can't search still does everything else. "If an opponent
/// would search a library, that player searches the top two cards instead."
#[test]
fn searching_less() {
    let graveyard = json!({"cards_in": {"zone": "graveyard", "who": "you"}});
    let effects = json!([
        {"mill": {"count": 1}},
        {"pick": {"from": {"together": [library_of(json!("you")), graveyard]}, "what": {"type": "creature"}, "search": true}},
        {"return_to_hand": "last"},
        {"shuffle": "you"}
    ]);
    let mut all = with_spell("Trail", &[], effects);
    all.push(instant(
        "Find",
        &[],
        json!([{"search": {"what": {"type": "creature"}, "to": "hand"}}]),
    ));
    for (name, rule) in [("Lock", json!("cant_search")), ("Blinders", json!({"searches_top": 2}))] {
        let rules = json!({"rules_for": {"who": "each_opponent", "rules": [rule]}});
        all.push(card(name, json!({"types": ["artifact"], "abilities": [rules]})));
    }
    for (name, trail, find) in [
        ("Lock", vec!["Cow"], vec![]),
        ("Blinders", vec!["Bear", "Cow", "Ox"], vec!["Bear", "Cow"]),
    ] {
        for (spell, seen) in [("Trail", trail), ("Find", find)] {
            let mut t = game(all.clone())
                .field(B, &[name])
                .on_top(A, &["Cow", "Bear", "Ox", "Ghost"])
                .hand(A, &[spell])
                .start();
            shuffled(&mut t);
            begin(&mut t, spell, &[]);
            assert_eq!(names(&t), seen, "{spell} with {name}");
            t.whatever();
            assert!(shuffled(&mut t));
        }
    }
}

/// "Search your library for two cards, then shuffle and put those cards on top
/// in any order", and "... third from the top".
#[test]
fn back_on_top() {
    let find = |n: u32| json!({"pick": {"from": library_of(json!("you")), "count": n, "search": true}});
    let mut all = with_spell(
        "Plan",
        &[],
        json!([find(2), {"put_on_library": {"what": "last", "shuffled": true}}]),
    );
    all.push(instant(
        "Wait",
        &[],
        json!([find(1), {"put_on_library": {"what": "last", "shuffled": true, "under": 2}}]),
    ));
    let mut t = game(all)
        .on_top(A, &["Cow", "Cow", "Cow", "Bear", "Ox"])
        .hand(A, &["Plan", "Wait"])
        .start();
    let size = library(&t, A).len();
    begin(&mut t, "Plan", &[]);
    choose(&mut t, "Bear");
    choose(&mut t, "Ox");
    shuffled(&mut t);
    choose(&mut t, "Bear");
    assert_eq!(library(&t, A)[..2], ["Ox".to_string(), "Bear".into()]);
    begin(&mut t, "Wait", &[]);
    choose(&mut t, "Ox");
    assert_eq!(library(&t, A)[2], "Ox");
    assert!(library(&t, A).len() == size && shuffled(&mut t));
}

/// "Each player may search their library for a creature card and put it onto
/// the battlefield. Then each player who searched their library this way
/// shuffles."
#[test]
fn only_those_who_searched_shuffle() {
    let effects = json!([
        {"may": {"who": "each_player", "do": [
            {"pick": {"from": library_of(json!("that_player")), "what": {"type": "creature"}, "who": "that_player", "search": true}},
            {"put_onto_battlefield": {"what": "last"}}
        ]}},
        {"shuffle": "searched"}
    ]);
    let mut t = game(with_spell("Call", &[], effects))
        .on_top(A, &["Bear"])
        .on_top(B, &["Ox"])
        .hand(A, &["Call"])
        .start();
    begin(&mut t, "Call", &[]);
    t.no();
    assert_eq!(t.player_to_act(), B);
    t.yes();
    t.log.clear();
    choose(&mut t, "Ox");
    assert_eq!(t.now("Ox").controller, B);
    let who = t.log.iter().filter_map(|e| match e {
        Event::Shuffled { player, .. } => Some(*player),
        _ => None,
    });
    assert_eq!(Vec::from_iter(who), [B]);
}
