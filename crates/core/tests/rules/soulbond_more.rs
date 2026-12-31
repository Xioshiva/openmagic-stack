//! Soulbond (rule 702.95) together with copies, control, phasing, face-down
//! creatures and creatures that die at the same time.

use crate::picking::choose;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn on_it(name: &str, effects: Json) -> Json {
    instant(name, &[a_creature()], effects)
}
/// "As long as Twin is paired with another creature, each of those creatures ..."
fn bound(name: &str, gives: Json) -> Json {
    let both = json!({"any_of": ["this", {"is": {"partner_of": "this"}}]});
    let give = json!({"static": {"affects": both, "gives": [gives], "if": {"matches": ["this", "paired"]}}});
    with(
        keywords(creature(name, 2, 2), &["soulbond"]),
        json!({"abilities": [give]}),
    )
}
fn table() -> Setup {
    let creatures = json!({"each": {"type": "creature"}});
    let dead = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
    game(vec![
        bound("Twin", json!({"add_pt": [1, 1]})),
        bound(
            "Weaver",
            json!({"add_ability": trigger(json!({"dies": "this"}), json!([{"draw": {"count": 1}}]))}),
        ),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        with(keywords(creature("Cat", 1, 1), &["flash"]), json!({"cost": "{0}"})),
        on_it("Kill", json!([{"destroy": {"target": 0}}])),
        instant("Sweep", &[], json!([{"destroy": creatures}])),
        instant(
            "Rebel",
            &[],
            json!([{"modify": {"what": creatures, "gives": ["gain_control"]}}]),
        ),
        on_it(
            "Borrow",
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
        ),
        on_it(
            "Blank",
            json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}]),
        ),
        on_it(
            "Blink",
            json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
        ),
        instant("Raise", &[], json!([{"put_onto_battlefield": {"what": dead}}])),
        instant("Vanish", &[], json!([{"phase_out": {"what": creatures}}])),
    ])
}
fn partner(t: &Table, name: &str) -> Option<String> {
    t.object(name).paired_with.map(|id| t.game.name(id))
}
/// `first` waits on the battlefield, and `second` is cast and paired with it.
fn pair(t: &mut Table, second: &str, first: &str) {
    t.cast_and_resolve(A, second, &[]);
    if t.asked() == "pick" {
        choose(t, first);
    } else {
        t.yes();
    }
    assert_eq!(partner(t, first).as_deref(), Some(second));
}

/// Rule 702.95e: "another player gains control of it". That both of them go to
/// the same player at the same time doesn't keep them together.
#[test]
#[ignore = "engine: they stay paired, because both have the same controller again"]
fn both_change_hands_at_once() {
    let mut t = table()
        .field(A, &["Bear"])
        .hand(A, &["Twin"])
        .hand(B, &["Rebel"])
        .start();
    pair(&mut t, "Twin", "Bear");
    t.cast_and_resolve(B, "Rebel", &[]);
    assert_eq!(t.now("Bear").controller, B);
    assert_eq!((partner(&t, "Bear"), partner(&t, "Twin")), (None, None));
    assert_eq!(t.pt("Bear"), (2, 2));
}

/// Losing soulbond doesn't end it: they stay paired as long as both are
/// creatures of the same player (rule 702.95e).
#[test]
fn without_soulbond() {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin", "Blank"]).start();
    pair(&mut t, "Twin", "Bear");
    let twin = t.target("Twin");
    t.cast_and_resolve(A, "Blank", &[twin]);
    assert_eq!((partner(&t, "Bear").as_deref(), t.pt("Bear")), (Some("Twin"), (2, 2)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.pt("Bear"), t.pt("Twin")), ((3, 3), (3, 3)));
}

/// Two creatures with soulbond that are paired with each other.
#[test]
fn two_of_a_kind() {
    let mut t = table().field(A, &["Weaver"]).hand(A, &["Twin", "Sweep"]).start();
    t.cast(A, "Twin", &[]);
    t.resolve();
    // Both of them trigger, and one of the two abilities has nothing left to do.
    while !(t.has_priority() && t.game.stack().is_empty()) {
        match t.asked().as_str() {
            "pick" => choose(&mut t, "Weaver"),
            "may" => t.yes(),
            "order_triggers" => t.whatever(),
            _ => t.resolve(),
        }
    }
    assert_eq!(partner(&t, "Twin").as_deref(), Some("Weaver"));
    assert_eq!((t.pt("Twin"), t.pt("Weaver")), ((3, 3), (3, 3)));
    // Rule 603.10a: both had the ability when they died together.
    let hand = t.hand_size(A);
    t.cast(A, "Sweep", &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand - 1 + 2);
}

/// Rule 603.10a, once more: only one of them dies, and only that one had to.
#[test]
fn one_dies() {
    for (name, other) in [("Weaver", "Bear"), ("Bear", "Weaver")] {
        let mut t = table().field(A, &["Bear"]).hand(A, &["Weaver", "Kill", "Kill"]).start();
        pair(&mut t, "Weaver", "Bear");
        let it = t.target(name);
        t.cast_and_resolve(A, "Kill", &[it]);
        t.resolve_all();
        assert_eq!(t.hand_size(A), 2, "{name}");
        // The other one is alone now.
        let it = t.target(other);
        t.cast_and_resolve(A, "Kill", &[it]);
        t.resolve_all();
        assert_eq!(t.hand_size(A), 1, "{other}");
    }
}

/// A creature of another player that is there only until end of turn.
#[test]
fn with_a_borrowed_one() {
    let mut t = table().field(B, &["Bear"]).hand(A, &["Twin", "Borrow"]).start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Borrow", &[bear]);
    pair(&mut t, "Twin", "Bear");
    assert_eq!(t.pt("Bear"), (3, 3));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((partner(&t, "Twin"), partner(&t, "Bear")), (None, None));
    assert_eq!((t.pt("Twin"), t.pt("Bear")), ((2, 2), (2, 2)));
}

/// Who has the creature with soulbond now can use it for their own creatures.
#[test]
fn a_borrowed_soulbond() {
    let mut t = table().field(A, &["Twin", "Wolf"]).hand(B, &["Borrow", "Cat"]).start();
    let twin = t.target("Twin");
    t.cast_and_resolve(B, "Borrow", &[twin]);
    t.cast_and_resolve(B, "Cat", &[]);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", B));
    t.yes();
    assert_eq!((partner(&t, "Cat").as_deref(), t.pt("Cat")), (Some("Twin"), (2, 2)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((partner(&t, "Cat"), partner(&t, "Twin")), (None, None));
}

/// Rule 400.7: it comes back as another object that is paired with nothing, and
/// its soulbond triggers again.
#[test]
fn there_and_back() {
    let mut t = table().field(A, &["Bear", "Wolf"]).hand(A, &["Twin", "Blink"]).start();
    pair(&mut t, "Twin", "Bear");
    let twin = t.target("Twin");
    t.cast(A, "Blink", &[twin]);
    t.resolve();
    assert_eq!((partner(&t, "Bear"), t.pt("Bear")), (None, (2, 2)));
    t.resolve();
    choose(&mut t, "Wolf");
    assert_eq!(
        (partner(&t, "Wolf").as_deref(), partner(&t, "Bear")),
        (Some("Twin"), None)
    );
}

/// Creatures that enter at the same time see each other. It triggers for itself
/// and for each of the others, and pairs with one of them.
#[test]
fn all_at_once() {
    let mut s = table().hand(A, &["Raise"]);
    s.seat(A).graveyard = ["Twin", "Bear", "Wolf"].map(String::from).to_vec();
    let mut t = s.start();
    t.cast(A, "Raise", &[]);
    t.resolve();
    while t.asked() == "order_triggers" {
        t.whatever();
    }
    assert_eq!(t.game.stack().len(), 3);
    t.resolve();
    // Whichever comes first: the first pair is made, and the rest does nothing.
    match t.asked().as_str() {
        "pick" => choose(&mut t, "Wolf"),
        _ => t.yes(),
    }
    let with = partner(&t, "Twin").unwrap();
    while !t.game.stack().is_empty() {
        assert!(t.has_priority(), "{}", t.asked());
        t.resolve();
    }
    assert_eq!(partner(&t, "Twin"), Some(with));
}

/// Rule 603.4: a creature that came in response is as good as the one that was
/// there.
#[test]
fn another_one_in_time() {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin", "Cat", "Kill"]).start();
    t.cast(A, "Twin", &[]);
    t.resolve();
    let bear = t.target("Bear");
    t.cast(A, "Kill", &[bear]);
    t.resolve();
    t.cast(A, "Cat", &[]);
    t.resolve();
    // Twin triggers for the Cat, too. That one is declined here.
    t.resolve();
    t.no();
    t.resolve();
    assert_eq!(t.asked(), "pick");
    choose(&mut t, "Cat");
    assert_eq!(partner(&t, "Twin").as_deref(), Some("Cat"));
}

/// Rule 707.2: a copy has soulbond as it enters.
#[test]
fn a_copy_of_it() {
    let clone = with(
        creature("Clone", 0, 0),
        json!({"cost": "{0}", "abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let twin = bound("Twin", json!({"add_pt": [1, 1]}));
    let mut t = game(vec![clone, twin, creature("Bear", 2, 2)])
        .field(B, &["Twin"])
        .field(A, &["Bear"])
        .hand(A, &["Clone"])
        .start();
    t.cast(A, "Clone", &[]);
    t.resolve();
    let twin = t.on_field("Twin");
    let copy = t
        .options()
        .iter()
        .find(|c| format!("{c:?}").contains(&format!("{twin:?}")));
    let copy = copy.cloned().expect("it can copy Twin");
    t.submit(copy);
    t.resolve();
    choose(&mut t, "Bear");
    let with = t.object("Bear").paired_with.unwrap();
    assert_eq!(
        (t.game.name(with), t.game.object(with).unwrap().owner),
        ("Twin".into(), A)
    );
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rules 702.26b and 702.26f: phased-out creatures aren't there, so it's over,
/// even if both go and come back together.
#[test]
#[ignore = "engine: they are still paired when both phase in"]
fn phased_out_together() {
    let mut t = table().field(A, &["Bear"]).hand(A, &["Twin", "Vanish"]).start();
    pair(&mut t, "Twin", "Bear");
    t.cast_and_resolve(A, "Vanish", &[]);
    assert!(!t.lives("Bear"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((partner(&t, "Bear"), t.pt("Bear")), (None, (2, 2)));
    // Phasing in is not entering (rule 702.26d), so nothing pairs them again.
    assert!(t.game.stack().is_empty());
}

/// A face-down creature is a creature like any other, and turning it up changes
/// nothing about the pair.
#[test]
fn with_a_face_down_one() {
    let spy = with(
        keywords(creature("Spy", 4, 4), &[]),
        json!({"keywords": [{"morph": "{0}"}], "cost": "{9}"}),
    );
    let twin = bound("Twin", json!({"add_pt": [1, 1]}));
    let rock = mana_rock("Rock", "{C}{C}{C}");
    let mut t = game(vec![spy, twin, rock])
        .field(A, &["Twin", "Rock"])
        .hand(A, &["Spy"])
        .start();
    let down = t
        .options()
        .iter()
        .find(|c| format!("{c:?}").contains("face_down: true"));
    let down = down.cloned().or_else(|| {
        let ways = t.ways("Spy");
        assert_eq!(ways.len(), 1, "{ways:?}");
        t.options()
            .iter()
            .find(|c| matches!(c, Choice::Cast { .. } | Choice::CastAs { .. }))
            .cloned()
    });
    t.submit(down.unwrap());
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve();
    t.resolve();
    t.yes();
    let twin = t.object("Twin").paired_with.expect("paired with it");
    let pt = |t: &Table| {
        let c = t.game.view(A).card(twin).unwrap().now.clone();
        (c.power.unwrap(), c.toughness.unwrap())
    };
    assert_eq!(pt(&t), (3, 3));
    let up = t.options().iter().find(|c| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::TurnFaceUp,
                ..
            }
        )
    });
    let up = up.cloned().unwrap();
    t.submit(up);
    assert_eq!(pt(&t), (5, 5));
    assert!(t.game.stack().is_empty() && t.object("Twin").paired_with == Some(twin));
}

/// A land that is a creature this turn.
#[test]
fn with_an_animated_land() {
    let field = card("Field", json!({"types": ["land"]}));
    let wake = instant(
        "Wake",
        &[json!({"permanent": {"type": "land"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [1, 1]}]}}]),
    );
    let twin = bound("Twin", json!({"add_pt": [1, 1]}));
    let mut t = game(vec![field, wake, twin])
        .field(A, &["Field"])
        .hand(A, &["Wake", "Twin"])
        .start();
    let field = t.target("Field");
    t.cast_and_resolve(A, "Wake", &[field]);
    pair(&mut t, "Twin", "Field");
    assert_eq!((t.pt("Field"), t.pt("Twin")), ((2, 2), (3, 3)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((partner(&t, "Twin"), t.pt("Twin")), (None, (2, 2)));
}

/// Rule 730.2: a merged permanent is still the one that was paired.
#[test]
fn merged_with_something() {
    let beast = with(
        creature("Beast", 5, 5),
        json!({"cost": "{9}", "keywords": [{"mutate": "{0}"}]}),
    );
    let twin = bound("Twin", json!({"add_pt": [1, 1]}));
    let mut t = game(vec![beast, twin, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Twin", "Beast"])
        .start();
    pair(&mut t, "Twin", "Bear");
    let bear = t.target("Bear");
    t.cast_by_at(A, "Beast", "mutate", &[bear]);
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    let merged = bear.object().unwrap();
    assert_eq!(t.object("Twin").paired_with, Some(merged));
    let now = t.game.view(A).card(merged).unwrap().now.clone();
    let expected = if now.name == "Beast" { Some(6) } else { Some(3) };
    assert_eq!(now.power, expected);
}
