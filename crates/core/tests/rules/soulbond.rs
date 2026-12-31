//! Soulbond (rule 702.95) and piles of face-down cards.

use crate::table::*;
use rules_core::*;
use serde_json::json;

fn partners() -> serde_json::Value {
    with(
        keywords(creature("Twin", 2, 2), &["soulbond"]),
        json!({"abilities": [{"static": {
            "affects": {"any_of": ["this", {"is": {"partner_of": "this"}}]},
            "gives": [{"add_pt": [1, 1]}],
            "if": {"matches": ["this", "paired"]}
        }}]}),
    )
}
fn on_it(name: &str, effect: serde_json::Value) -> serde_json::Value {
    instant(name, &[a_creature()], json!([effect]))
}
fn table() -> Setup {
    game(vec![
        partners(),
        creature("Bear", 2, 2),
        on_it("Kill", json!({"destroy": {"target": 0}})),
        on_it(
            "Take",
            json!({"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}),
        ),
        on_it(
            "Petrify",
            json!({"modify": {"what": {"target": 0}, "gives": [{"remove_type": "creature"}, {"add_type": "artifact"}]}}),
        ),
        on_it("Hide", json!({"phase_out": {"what": {"target": 0}}})),
    ])
}
fn paired(t: &Table, a: &str, b: &str) -> bool {
    let (one, other) = (t.object(a), t.object(b));
    one.paired_with == Some(other.id) && other.paired_with == Some(one.id)
}
/// Pairs the creature that just entered, if there is a choice, with `name`.
fn pair_with(t: &mut Table, name: &str) {
    let id = t.on_field(name);
    t.submit(Choice::Object(id));
}

/// As the creature with soulbond enters, it can be paired with one that is there.
#[test]
fn as_it_enters() {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin"]).start();
    t.cast_and_resolve(A, "Twin", &[]);
    assert_eq!(t.asked(), "pick");
    pair_with(&mut t, "Bear");
    assert!(paired(&t, "Twin", "Bear"));
    assert_eq!((t.pt("Twin"), t.pt("Bear")), ((3, 3), (3, 3)));
}

/// Nobody has to pair anything.
#[test]
fn not_at_all() {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin"]).start();
    t.cast_and_resolve(A, "Twin", &[]);
    t.submit(Choice::Done);
    assert_eq!((t.object("Twin").paired_with, t.pt("Twin")), (None, (2, 2)));
}

/// Later creatures can be paired with it, too, but not somebody else's.
#[test]
fn as_another_enters() {
    let mut t = table().field(A, &["Twin"]).hand(A, &["Bear"]).start();
    t.cast_and_resolve(A, "Bear", &[]);
    t.yes();
    assert!(paired(&t, "Twin", "Bear"));

    let mut t = table().field(A, &["Twin"]).hand(B, &["Bear"]).start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Bear", &[]);
    assert!(t.has_priority() && t.object("Twin").paired_with.is_none());
}

/// A creature is paired with one other creature at most (rule 702.95d), and
/// nothing triggers without another one that is free.
#[test]
fn only_one() {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin", "Twin"]).start();
    t.cast_and_resolve(A, "Twin", &[]);
    pair_with(&mut t, "Bear");
    let first = t.on_field("Twin");
    t.cast_and_resolve(A, "Twin", &[]);
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert_eq!(t.object("Bear").paired_with, Some(first));
}

/// Nothing is paired if one of the two is gone when the ability resolves (rule 702.95c).
#[test]
fn gone_in_time() {
    let mut t = table()
        .field(A, &["Twin"])
        .hand(A, &["Bear"])
        .hand(B, &["Kill"])
        .start();
    t.cast(A, "Bear", &[]);
    t.resolve();
    let twin = t.target("Twin");
    t.cast(B, "Kill", &[twin]);
    t.resolve_all();
    assert!(t.has_priority() && t.object("Bear").paired_with.is_none());
}

fn a_pair(more: &str) -> Table {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin"]).hand(B, &[more]).start();
    t.cast_and_resolve(A, "Twin", &[]);
    pair_with(&mut t, "Bear");
    t
}

/// The pair ends once one of them leaves, has another controller or is no
/// creature any more, and doesn't come back (rule 702.95e).
#[test]
fn what_ends_it() {
    for (spell, other) in [
        ("Kill", "Twin"),
        ("Take", "Twin"),
        ("Petrify", "Twin"),
        ("Hide", "Twin"),
    ] {
        let mut t = a_pair(spell);
        let bear = t.target("Bear");
        t.cast_and_resolve(B, spell, &[bear]);
        assert_eq!((t.object(other).paired_with, t.pt(other)), (None, (2, 2)), "{spell}");
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.object(other).paired_with, None, "{spell}");
    }
}

/// Two creatures that change their controller one after the other are not paired
/// any more, even if the same player has both in the end.
#[test]
fn under_another_player() {
    let mut t = table()
        .field(A, &["Bear"])
        .hand(A, &["Twin"])
        .hand(B, &["Take", "Take"])
        .start();
    t.cast_and_resolve(A, "Twin", &[]);
    pair_with(&mut t, "Bear");
    for name in ["Bear", "Twin"] {
        let one = t.target(name);
        t.cast_and_resolve(B, "Take", &[one]);
    }
    assert_eq!(
        (t.object("Twin").paired_with, t.object("Bear").paired_with),
        (None, None)
    );
}

/// A face-down pile that was shuffled doesn't tell which card is which.
#[test]
fn shuffled_piles() {
    let mix = json!([
        {"exile_face_down": {"what": {"together": [{"each": {"named": "Bear"}}, {"top_cards": {"count": 3}}]}}},
        {"shuffle_pile": "last"},
        {"manifest": {"what": "last", "tapped": true}}
    ]);
    let cards = vec![instant("Mix", &[], mix), creature("Bear", 2, 2)];
    let mut places = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let mut t = game(cards.clone())
            .field(A, &["Bear"])
            .hand(A, &["Mix"])
            .start_with(seed);
        t.cast_and_resolve(A, "Mix", &[]);
        let down: Vec<ObjectId> = (t.game.battlefield().iter().copied())
            .filter(|id| t.game.object(*id).unwrap().face_down.is_some())
            .collect();
        assert_eq!(down.len(), 4);
        // Its controller may look at each of them, the other player at none.
        let (mine, theirs) = (t.game.view(A), t.game.view(B));
        assert!(down.iter().all(|id| theirs.card(*id).unwrap().secret.is_none()));
        assert!(down.iter().all(|id| mine.card(*id).unwrap().tapped));
        let bear = |id: &ObjectId| {
            let secret = mine.card(*id).unwrap().secret.unwrap();
            t.game.db().card(secret).name == "Bear"
        };
        assert_eq!(down.iter().filter(|id| bear(id)).count(), 1);
        places.insert(down.iter().position(bear).unwrap());
    }
    assert!(places.len() > 1, "always the same place: {places:?}");
}
