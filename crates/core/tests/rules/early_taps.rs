//! Tapping for mana before it is needed, taking that back, and what an
//! interface can tell about unspent mana and waiting triggers.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn land(name: &str, effects: Json) -> Json {
    json!({"name": name, "types": ["land"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": effects}}}]})
}
fn green(name: &str) -> Json {
    land(name, json!([{"add_mana": {"mana": ["{G}"]}}]))
}
/// Hurts its controller.
fn thorns() -> Json {
    land(
        "Thorns",
        json!([{"add_mana": {"mana": ["{G}"]}}, {"damage": {"amount": 1, "to": "you"}}]),
    )
}
fn tap(t: &mut Table, name: &str) {
    let id = t.on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
}
fn bolt() -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    )
}
fn mana(t: &Table) -> u32 {
    t.game.player(A).mana.total()
}
fn save(g: &Game) -> String {
    serde_json::to_string(g).unwrap()
}

/// Lands that are tapped early untap again, the last one first, and what their
/// abilities did besides is undone too.
#[test]
fn one_after_the_other() {
    let mut t = game(vec![green("Woods"), thorns(), creature("Bear", 2, 2)])
        .field(A, &["Woods", "Thorns"])
        .hand(A, &["Bear"])
        .start();
    assert!(!t.game.can_take_back() && t.game.take_back().is_err());
    let start = save(&t.game);
    tap(&mut t, "Woods");
    let one = save(&t.game);
    tap(&mut t, "Thorns");
    assert_eq!((mana(&t), t.life(A)), (2, 19));

    let events = t.game.take_back().unwrap();
    assert_eq!(events, [Event::ActionTakenBack { player: A }]);
    assert_eq!((mana(&t), t.life(A)), (1, 20));
    assert!(t.object("Woods").tapped && !t.object("Thorns").tapped);
    assert_eq!(save(&t.game), one);
    assert!(t.game.can_take_back());
    t.game.take_back().unwrap();
    assert_eq!(save(&t.game), start);
    assert!(!t.game.can_take_back());
    // What was undone can be done again.
    tap(&mut t, "Thorns");
    assert_eq!((mana(&t), t.game.history().len()), (1, 1));
}

/// A spell that is taken back leaves the lands before it as they are. Once it
/// is cast, or anything else has happened, they stay tapped.
#[test]
fn not_after_something_else() {
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{G}"}));
    let setup = |hand: &[&str]| {
        game(vec![green("Woods"), thorns(), bear.clone(), bolt()])
            .field(A, &["Woods", "Thorns"])
            .hand(A, hand)
            .start()
    };
    let mut t = setup(&["Bolt"]);
    tap(&mut t, "Woods");
    let one = save(&t.game);
    let id = t.in_hand(A, "Bolt");
    t.submit(Choice::Cast(id));
    assert_eq!(t.asked(), "choose_target");
    t.game.take_back().unwrap();
    assert_eq!(save(&t.game), one);
    t.game.take_back().unwrap();
    assert!(!t.object("Woods").tapped && !t.game.can_take_back());

    let mut t = setup(&["Bear"]);
    tap(&mut t, "Woods");
    t.cast(A, "Bear", &[]);
    assert!(!t.game.can_take_back());
    let mut t = setup(&["Bear"]);
    tap(&mut t, "Woods");
    t.pass();
    assert!(!t.game.can_take_back());
    // The other player gives up, so the game is not the same any more.
    let mut t = game(vec![green("Woods")]).players(3).field(A, &["Woods"]).start();
    tap(&mut t, "Woods");
    t.game.concede(B).unwrap();
    assert!(!t.game.can_take_back());
}

/// Not if it triggered something or showed a card, and then the ones before it
/// stay tapped as well.
#[test]
fn not_if_it_did_more() {
    let watch = watcher("Watch", json!({"becomes_tapped": {"named": "Rock"}}));
    let mut t = game(vec![green("Woods"), mana_rock("Rock", "{C}"), watch])
        .field(A, &["Woods", "Rock", "Watch"])
        .start();
    tap(&mut t, "Woods");
    assert!(t.game.can_take_back());
    tap(&mut t, "Rock");
    assert!(!t.game.can_take_back());

    // Rule 708.9: a face-down permanent is shown as it leaves.
    let altar = card(
        "Altar",
        json!({"types": ["artifact"], "abilities": [{"activated": {
            "cost": [{"sacrifice": {"what": {"type": "creature"}}}],
            "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]}),
    );
    let moth = with(
        creature("Moth", 4, 4),
        json!({"cost": "{4}{U}", "keywords": [{"morph": "{1}"}]}),
    );
    let mut t = game(vec![altar, moth, creature("Bear", 2, 2), mana_rock("Rock", "{C}")])
        .field(A, &["Altar", "Bear", "Rock", "Rock", "Rock"])
        .hand(A, &["Moth"])
        .start();
    let use_altar = |t: &mut Table, with: ObjectId| {
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { with: Some(w), .. } if *w == with);
        let c = t.options().iter().find(of).unwrap().clone();
        t.submit(c);
    };
    let bear = t.on_field("Bear");
    use_altar(&mut t, bear);
    assert!(t.game.can_take_back());
    t.game.take_back().unwrap();
    assert!(t.lives("Bear"));
    t.cast_by(A, "Moth", "morph");
    t.resolve();
    let hidden = *t.game.battlefield().last().unwrap();
    use_altar(&mut t, hidden);
    assert!(t.in_graveyard(A, "Moth") && !t.game.can_take_back());
}

/// A saved game can still be taken back.
#[test]
fn saved_in_between() {
    let setup = game(vec![green("Woods"), thorns()]).field(A, &["Woods", "Thorns"]);
    let db = setup.db();
    let mut t = setup.start();
    tap(&mut t, "Woods");
    let one = save(&t.game);
    tap(&mut t, "Thorns");
    t.game = serde_json::from_str(&save(&t.game)).unwrap();
    t.game.attach_db(db).unwrap();
    t.game.take_back().unwrap();
    assert_eq!(save(&t.game), one);
}

/// Rule 106.4 and what changes it: how much of the unspent mana is lost.
#[test]
fn mana_that_leaves() {
    let law = |name: &str, rules: Json| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": rules}}]}),
        )
    };
    let leaves = |t: &Table| {
        let view = t.game.view(B);
        view.players[0].mana_leaves.to_string()
    };
    let keeping = land(
        "Keep",
        json!([{"add_mana": {"mana": ["{R}"], "rule": {"keeps": true}}}]),
    );
    let cards = vec![
        green("Woods"),
        keeping,
        mana_rock("Rock", "{C}"),
        law("Reservoir", json!([{"keeps_mana": ["G"]}])),
        law("Kiln", json!([{"mana_becomes": "R"}])),
    ];
    for (more, lost, after) in [("Rock", "{G}{C}", 1), ("Reservoir", "{C}", 2), ("Kiln", "", 3)] {
        let field = ["Woods", "Keep", "Rock", more];
        let mine = &field[..if more == "Rock" { 3 } else { 4 }];
        let mut t = game(cards.clone()).field(A, mine).start();
        assert_eq!(leaves(&t), "");
        for name in ["Woods", "Keep", "Rock"] {
            tap(&mut t, name);
        }
        assert_eq!(leaves(&t), lost, "{more}");
        t.to(Step::BeginCombat);
        assert_eq!(mana(&t), after, "{more}");
    }
}

/// Two triggers of one permanent are told apart by what the card says about
/// them, and two of the same ability by what they are about.
#[test]
fn which_trigger() {
    let gains = |n: i32| {
        trigger(
            json!({"enters": {"all": [{"type": "creature"}, "other"]}}),
            json!([{"gain_life": {"amount": n}}]),
        )
    };
    let twin = with(
        creature("Twin", 1, 1),
        json!({"keywords": ["flying"], "abilities": [gains(1), gains(2)],
            "text": "Flying. When another creature enters: \"Gain 1. Now.\" When another creature enters: gain 2."}),
    );
    let two = instant("Two", &[], json!([{"create_token": {"token": "Bear", "count": 2}}]));
    let bear = with(creature("Bear", 2, 2), json!({"token": true}));
    let mut t = game(vec![twin, two, bear])
        .field(A, &["Twin"])
        .hand(A, &["Two"])
        .start();
    t.cast(A, "Two", &[]);
    t.until(|t| t.asked() == "order_triggers");
    let bears = t.all_on_field("Bear");
    let twin = t.on_field("Twin");
    let mut texts: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    texts.sort();
    let mut expected = vec![];
    for b in &bears {
        for says in [
            "When another creature enters: \"Gain 1. Now.\"",
            "When another creature enters: gain 2.",
        ] {
            expected.push(format!(
                "Trigger of {} about {}: {says}",
                format!("Twin #{}", twin.0),
                format!("Bear #{}", b.0)
            ));
        }
    }
    expected.sort();
    assert_eq!(texts, expected);
    let first = t.options()[0].clone();
    t.submit(first);
    let shown = &t.game.view(B).stack[0];
    assert!(shown.own_text.starts_with("When another creature enters: "));
    assert!(shown.text.starts_with("Flying. "));
}

/// An interface can answer for the player only when a trigger asks.
#[test]
fn who_asks() {
    let may = json!([{"may": {"do": [{"gain_life": {"amount": 1}}]}}]);
    let pays = json!([{"pay": {"cost": [{"pay_life": 1}], "then": [{"draw": {}}]}}]);
    let asks = |name: &str, does: &Json| {
        with(
            creature(name, 1, 1),
            json!({"abilities": [trigger(json!({"enters": "this"}), does.clone())]}),
        )
    };
    let cards = vec![
        asks("Kind", &may),
        asks("Merchant", &pays),
        instant("Gift", &[], may.clone()),
        instant("Deal", &[], pays.clone()),
    ];
    let mut t = game(cards).hand(A, &["Kind", "Merchant", "Gift", "Deal"]).start();
    for (name, by_trigger) in [("Kind", true), ("Merchant", true), ("Gift", false), ("Deal", false)] {
        t.cast(A, name, &[]);
        t.until(|t| matches!(t.kind(), DecisionKind::May { .. } | DecisionKind::MayPay { .. }));
        let asked = serde_json::to_value(t.kind()).unwrap();
        let flag = asked
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap()
            .get("triggered")
            .cloned();
        assert_eq!(flag, by_trigger.then_some(json!(true)), "{name}");
        t.no();
        t.resolve_all();
    }
}
