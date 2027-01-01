//! More about mana that is there before it is needed: what is left of it after
//! each step, and early taps next to other things that happen.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn save(g: &Game) -> String {
    serde_json::to_string(g).unwrap()
}
/// Gives this mana again and again for 1 life.
fn well(name: &str, mana: &str, rule: Json) -> Json {
    let add = json!({"add_mana": {"mana": [mana], "rule": rule}});
    let plain = json!({"add_mana": {"mana": [mana]}});
    let effect = if rule.is_null() { plain } else { add };
    card(
        name,
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [{"pay_life": 1}], "do": {"effects": [effect]}}}]}),
    )
}
fn law(name: &str, rules: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": rules}}]}),
    )
}
fn tap(t: &mut Table, name: &str) {
    let id = t.on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    let c = t.options().iter().find(of).unwrap_or_else(|| panic!("{name}")).clone();
    t.submit(c);
}
const WELLS: [&str; 4] = ["Green", "Red", "Fighting", "Keeping"];

/// Rule 106.4 in every step of a turn: what the view says will be lost is what
/// is lost, whatever keeps some of it or turns it into something else.
#[test]
fn what_is_lost_in_every_step() {
    let laws = [
        ("None", json!([])),
        ("Green stays", json!([{"keeps_mana": ["G"]}])),
        ("Red stays", json!([{"keeps_mana": ["R"]}])),
        ("All stays", json!([{"keeps_mana": ["W", "U", "B", "R", "G", "C"]}])),
        ("Becomes red", json!([{"mana_becomes": "R"}])),
        (
            "Becomes colorless",
            json!([{"mana_becomes": "C"}, {"keeps_mana": ["G"]}]),
        ),
    ];
    for (name, rules) in laws {
        let cleanup = card(
            "Broom",
            json!({"types": ["enchantment"], "abilities": [
                {"triggered": {"when": {"step_begins": {"step": "cleanup"}}, "once_per_turn": true,
                    "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
        );
        let mut t = game(vec![
            well("Green", "{G}", Json::Null),
            well("Red", "{R}", Json::Null),
            well("Fighting", "{R}", json!({"in_combat": true})),
            well("Keeping", "{U}", json!({"keeps": true})),
            law(name, rules),
            cleanup,
            creature("Bear", 2, 2),
        ])
        .field(A, &["Green", "Red", "Fighting", "Keeping", name, "Broom", "Bear"])
        .life(A, 500)
        .start();
        let mut seen = vec![];
        while t.game.turn() == 1 {
            if *t.kind() == DecisionKind::DeclareAttackers {
                let all = t.options().iter();
                let attack = all.into_iter().find(|c| matches!(c, Choice::Attack { .. })).cloned();
                t.submit(attack.unwrap_or(Choice::Done));
                continue;
            }
            if !(t.has_priority() && t.player_to_act() == A && t.game.stack().is_empty()) {
                let first = t.options()[0].clone();
                t.submit(first);
                continue;
            }
            let (step, steps) = (t.game.step(), t.steps().len());
            for w in WELLS {
                tap(&mut t, w);
            }
            let view = t.game.view(B);
            let now = &view.players[0];
            let expected = now.mana.total() - now.mana_leaves.total();
            let kinds = name.starts_with("Becomes");
            let mut left = now.mana;
            left.subtract(&now.mana_leaves);
            while t.steps().len() == steps {
                let first = t.options()[0].clone();
                t.submit(first);
            }
            let after = t.game.player(A).mana;
            seen.push(step);
            // The turn is over after that, too.
            if step == Step::End {
                assert!(after.total() <= expected, "{name} {step:?}");
                continue;
            }
            assert_eq!(after.total(), expected, "{name} {step:?}");
            if !kinds {
                assert_eq!(after, left, "{name} {step:?}");
            }
        }
        assert!(seen.len() >= 8, "{name}: {seen:?}");
    }
}

/// Mana that stays for the turn goes with it, and mana of a type that somebody
/// never loses is there in the next one.
#[test]
fn into_the_next_turn() {
    for (rules, left) in [(json!([]), 0), (json!([{"keeps_mana": ["U"]}]), 1)] {
        let mut t = game(vec![
            well("Keeping", "{U}", json!({"keeps": true})),
            well("Green", "{G}", Json::Null),
            law("Law", rules),
        ])
        .field(A, &["Keeping", "Green", "Law"])
        .start();
        t.to(Step::End);
        t.give_priority(A);
        tap(&mut t, "Keeping");
        tap(&mut t, "Green");
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.game.player(A).mana.total(), left);
    }
}

/// One after the other, each time exactly the game before it.
#[test]
fn all_of_them() {
    let wells = [
        well("Green", "{G}", Json::Null),
        well("Red", "{R}", json!({"keeps": true})),
        mana_rock("Rock", "{C}"),
    ];
    let mut t = game(wells.to_vec()).field(A, &["Green", "Red", "Rock"]).start();
    let mut games = vec![];
    for name in ["Green", "Rock", "Red", "Green", "Red"] {
        games.push(save(&t.game));
        tap(&mut t, name);
    }
    while let Some(before) = games.pop() {
        t.game.take_back().unwrap();
        assert_eq!(save(&t.game), before);
        assert_eq!(t.game.can_take_back(), !games.is_empty());
    }
}

/// The same in another player's turn, and with mana that is paid in part: what
/// was tapped before the spell stays, and its payment is undone first.
#[test]
fn in_the_turn_of_another_player() {
    let gift = with(
        instant("Gift", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{3}"}),
    );
    let mut t = game(vec![mana_rock("Rock", "{C}"), gift])
        .field(B, &["Rock", "Rock", "Rock", "Rock"])
        .hand(B, &["Gift"])
        .start();
    t.give_priority(B);
    let start = save(&t.game);
    let rock = |t: &Table| {
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { .. });
        t.options().iter().find(of).unwrap().clone()
    };
    let one = rock(&t);
    t.submit(one);
    let tapped = save(&t.game);
    let gift = t.in_hand(B, "Gift");
    t.submit(Choice::Cast(gift));
    assert_eq!(t.asked(), "pay_mana");
    let more = rock(&t);
    t.submit(more);
    assert_eq!(t.asked(), "pay_mana");
    t.game.take_back().unwrap();
    assert_eq!(save(&t.game), tapped);
    t.game.take_back().unwrap();
    assert_eq!(save(&t.game), start);
    // Passing makes it final.
    let one = rock(&t);
    t.submit(one);
    t.pass();
    assert!(!t.game.can_take_back());
}

fn room(text: &str) -> Json {
    let door = |name: &str, n: u32| {
        json!({"name": name, "cost": "{1}", "types": ["enchantment"], "subtypes": ["Room"], "abilities": [
            trigger(json!({"enters": {"type": "creature"}}), json!([{"gain_life": {"amount": n}}]))]})
    };
    json!({"name": "Cellar // Attic", "layout": "room", "text": text, "faces": [door("Cellar", 1), door("Attic", 2)]})
}

/// The view tells what a Room says: on the card, on one that has only one door
/// open, and for the trigger of that door.
#[test]
#[ignore = "engine: a Room has no text"]
fn what_a_room_says() {
    let (cellar, attic) = (
        "When a creature enters: gain 1 life.",
        "When a creature enters: gain 2 life.",
    );
    let text = format!("Cellar: {cellar} // Attic: {attic}");
    let mut t = game(vec![room(&text), creature("Bear", 2, 2), mana_rock("Rock", "{C}")])
        .field(A, &["Rock", "Rock"])
        .hand(A, &["Cellar // Attic", "Bear"])
        .start();
    let id = t.in_hand(A, "Cellar // Attic");
    assert_eq!(t.game.view(A).card(id).unwrap().text, text);
    t.cast_by(A, "Attic", "");
    t.resolve();
    let there = *t.game.battlefield().last().unwrap();
    assert_eq!(t.game.view(A).card(there).unwrap().text, attic);
    t.cast(A, "Bear", &[]);
    t.resolve();
    assert_eq!(t.game.view(A).stack[0].own_text, attic);
}

/// Triggers of a permanent that is face down now, or of a token, tell only what
/// everybody can see.
#[test]
fn triggers_about_something_hidden() {
    let watch = card(
        "Watch",
        json!({"types": ["enchantment"], "text": "When a creature enters: gain 1. When a creature enters: gain 2.", "abilities": [
            trigger(json!({"enters": {"type": "creature"}}), json!([{"gain_life": {"amount": 1}}])),
            trigger(json!({"enters": {"type": "creature"}}), json!([{"gain_life": {"amount": 2}}]))]}),
    );
    let moth = with(
        creature("Moth", 4, 4),
        json!({"cost": "{4}{U}", "keywords": [{"morph": "{1}"}]}),
    );
    let mut t = game(vec![watch, moth, mana_rock("Rock", "{C}")])
        .field(A, &["Watch", "Rock", "Rock", "Rock"])
        .hand(A, &["Moth"])
        .start();
    t.cast_by(A, "Moth", "morph");
    t.until(|t| t.asked() == "order_triggers");
    let texts: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert!(texts.iter().all(|x| !x.contains("Moth")), "{texts:?}");
    assert!(texts.iter().any(|x| x.ends_with("gain 1.")) && texts.iter().any(|x| x.ends_with("gain 2.")));
}

/// Two triggers of an Aura for a card in a graveyard: what it enchants is a
/// sentence of its own.
#[test]
#[ignore = "engine: the text of an ability is missing for such an Aura"]
fn triggers_of_an_aura_for_a_card() {
    let gain = |n: u32| trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": n}}]));
    let shade = card(
        "Shade",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant_card": {"type": "creature"},
            "text": "Enchant creature card in a graveyard. When this enters: gain 1. When this enters: gain 2.",
            "abilities": [gain(1), gain(2)]}),
    );
    let mut s = game(vec![shade, creature("Bear", 2, 2)]).hand(A, &["Shade"]);
    s.seat(B).graveyard = vec!["Bear".into()];
    let mut t = s.start();
    let bear = t.game.player(B).graveyard[0];
    t.cast(A, "Shade", &[Target::Object(bear)]);
    t.until(|t| t.asked() == "order_triggers");
    let texts: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    for end in [": When this enters: gain 1.", ": When this enters: gain 2."] {
        assert!(texts.iter().any(|x| x.ends_with(end)), "{texts:?}");
    }
}
