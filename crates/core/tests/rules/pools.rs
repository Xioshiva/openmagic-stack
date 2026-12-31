//! Mana that comes from other lands' abilities or has rules of its own, mixed
//! with older rules.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn land(name: &str, effects: Json) -> Json {
    json!({"name": name, "types": ["land"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": effects}}}]})
}
fn adds(mana: &[&str]) -> Json {
    json!([{"add_mana": {"mana": mana}}])
}
fn with_rule(mana: &[&str], rule: Json) -> Json {
    json!([{"add_mana": {"mana": mana, "rule": rule}}])
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// What this land offers now.
fn taps(t: &Table, name: &str) -> String {
    let id = t.on_field(name);
    let all = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == id => Some(mana.to_string()),
        _ => None,
    });
    all.collect()
}
fn tap(t: &mut Table, name: &str) {
    let id = t.on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
}
/// Adds a colour that one of my lands could make.
fn mirror() -> Json {
    land(
        "Mirror",
        json!([{"add_mana": {"of": {"lands": {"controller": "you"}}}}]),
    )
}
/// Adds a colour that a land of an opponent could make.
fn orchard() -> Json {
    land(
        "Orchard",
        json!([{"add_mana": {"of": {"lands": {"controller": "opponent"}}}}]),
    )
}

/// Rule 106.7: a land that asks other lands could make what they make, so one
/// that asks this land can make it too, as in the example of the rule.
#[test]
#[ignore = "engine: skips lands that ask others"]
fn asking_a_land_that_asks_another() {
    let garden = with(orchard(), json!({"name": "Garden"}));
    let cards = vec![garden, mirror(), orchard(), land("Woods", adds(&["{G}"]))];
    let t = game(cards.clone())
        .field(A, &["Woods", "Garden"])
        .field(B, &["Orchard"])
        .start();
    assert_eq!(taps(&t, "Garden"), "{G}");
    let t = game(cards)
        .field(A, &["Mirror", "Orchard"])
        .field(B, &["Woods"])
        .start();
    assert_eq!((taps(&t, "Orchard"), taps(&t, "Mirror")), ("{G}".into(), "{G}".into()));
}

/// Rule 106.7: lands that only ask each other make nothing.
#[test]
fn lands_that_only_ask_each_other() {
    let garden = with(orchard(), json!({"name": "Garden"}));
    let t = game(vec![mirror(), orchard(), garden])
        .field(A, &["Mirror", "Orchard"])
        .field(B, &["Garden"])
        .start();
    assert_eq!((taps(&t, "Orchard"), taps(&t, "Mirror")), ("".into(), "".into()));
}

/// Rule 106.7: what a land would make now, but whether its costs can be paid
/// does not matter.
#[test]
#[ignore = "engine: does not look at how much it makes"]
fn asking_a_land_that_makes_nothing_now() {
    let grove = land(
        "Grove",
        json!([{"add_mana": {"mana": ["{G}"], "times": {"count": {"type": "creature"}}}}]),
    );
    let cards = vec![mirror(), grove, creature("Bear", 2, 2), land("Woods", adds(&["{U}"]))];
    let t = game(cards.clone()).field(A, &["Mirror", "Grove"]).start();
    assert_eq!(taps(&t, "Mirror"), "");
    let mut t = game(cards)
        .field(A, &["Mirror", "Grove", "Woods"])
        .field(B, &["Bear"])
        .start();
    assert_eq!(taps(&t, "Mirror"), "{U}{G}");
    tap(&mut t, "Woods");
    assert_eq!(taps(&t, "Mirror"), "{U}{G}", "tapped lands count");
}

/// Rules 106.6, 118.12: mana for spells does not pay for something that a
/// spell or ability asks for, such as ward.
#[test]
fn mana_for_spells_and_other_payments() {
    let den = land("Den", with_rule(&["{G}"], json!({"only": {"spell": "any"}})));
    let bolt = instant(
        "Bolt",
        &[a_creature()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    let bear = with(creature("Bear", 2, 2), json!({"keywords": [{"ward": "{1}"}]}));
    for (lands, saved) in [(["Den", "Den"], true), (["Den", "Woods"], false)] {
        let mut t = game(vec![
            den.clone(),
            with(bolt.clone(), json!({"cost": "{G}"})),
            bear.clone(),
            land("Woods", adds(&["{G}"])),
        ])
        .field(A, &lands)
        .hand(A, &["Bolt"])
        .field(B, &["Bear"])
        .start();
        let id = t.game.view(A).hand[0].id;
        t.submit(Choice::Cast(id));
        t.submit(Choice::Target(t.target("Bear")));
        let den = t.all_on_field("Den")[0];
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == den);
        let c = t.options().iter().find(of).unwrap().clone();
        t.submit(c);
        t.resolve();
        while t.asked() != "priority" {
            let first = t.options()[0].clone();
            t.submit(first);
        }
        t.resolve_all();
        assert_eq!(t.lives("Bear"), saved, "{lands:?}");
    }
}

/// Rules 106.6, 702.33a: mana that was spent on kicker was spent to cast the
/// spell, and mana of any colour is still what it was.
#[test]
fn what_was_spent_on_a_kicked_spell() {
    let cave = land(
        "Cave",
        with_rule(&["{G}"], json!({"gives": [{"rule": "cant_be_countered"}]})),
    );
    let bear = with(
        creature("Bear", 2, 2),
        json!({"cost": "{U}", "kicker": "{B}", "abilities": [
            {"enters_with": {"counters": [["+1/+1", "colors_spent"]]}}]}),
    );
    let prism = enchantment("Prism", json!([{"any_mana": {"any": "color"}}]));
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![cave, bear, prism, no, land("Woods", adds(&["{G}"]))])
        .field(A, &["Cave", "Woods", "Prism"])
        .hand(A, &["Bear"])
        .hand(B, &["No"])
        .start();
    let id = t.game.view(A).hand[0].id;
    t.submit(Choice::Cast(id));
    t.yes();
    t.submit(Choice::AutoPay);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[spell]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (3, 3), "two green mana are one colour");
}

/// Rules 107.4f, 118.7: a reduction takes generic mana only, and life is not
/// spent when there is mana.
#[test]
fn phyrexian_mana_with_other_rules() {
    let cheap = enchantment("Sale", json!([{"change_cost": {"spells": "any", "by": -1}}]));
    let prism = enchantment("Prism", json!([{"any_mana": {"any": "color"}}]));
    let wish =
        json!({"name": "Wish", "cost": "{1}{B/P}{B/P}", "types": ["sorcery"], "spell": {"effects": [{"draw": {}}]}});
    let cards = vec![cheap, prism, wish, land("Woods", adds(&["{G}"]))];
    for (field, life) in [
        (vec!["Sale"], 16),
        (vec!["Sale", "Prism", "Woods"], 18),
        (vec!["Sale", "Prism", "Woods", "Woods"], 20),
        (vec!["Sale", "Woods", "Woods"], 16),
        (vec!["Woods"], 16),
    ] {
        let mut t = game(cards.clone()).field(A, &field).hand(A, &["Wish"]).start();
        t.cast_and_resolve(A, "Wish", &[]);
        assert_eq!((t.life(A), t.hand_size(A)), (life, 1), "{field:?}");
    }
}

/// A creature spell that was cast with special mana, and a copy of it on top.
fn a_copied_spell() -> Table {
    let cave = land(
        "Cave",
        with_rule(
            &["{G}"],
            json!({"gives": [{"rule": "cant_be_countered"}, {"add_keyword": "haste"}]}),
        ),
    );
    let bear = with(
        creature("Bear", 2, 2),
        json!({"cost": "{G}", "abilities": [{"enters_with": {"counters": [["+1/+1", "mana_spent"]]}}]}),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![cave, bear, echo, no])
        .field(A, &["Cave"])
        .hand(A, &["Bear", "Echo"])
        .hand(B, &["No"])
        .start();
    t.cast(A, "Bear", &[]);
    let bear = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[bear]);
    t.resolve();
    t
}

/// Rules 106.6, 707.2, 707.10: no mana was spent on a copy, and what mana gave
/// to the spell is not copied.
#[test]
#[ignore = "engine: the copy keeps what mana gave and what was spent"]
fn a_copy_of_a_spell_with_special_mana() {
    let mut t = a_copied_spell();
    t.resolve_all();
    let all = t.all_on_field("Bear");
    let mut seen: Vec<_> = all
        .iter()
        .map(|id| {
            let c = t.game.characteristics(*id).unwrap();
            (t.game.object(*id).unwrap().token, c.power, c.has(&Keyword::Haste))
        })
        .collect();
    seen.sort();
    assert_eq!(seen, [(false, Some(3), true), (true, Some(2), false)]);
}

/// Rules 106.6, 707.10: the copy can be countered.
#[test]
#[ignore = "engine: the copy keeps what mana gave"]
fn countering_a_copy_of_a_spell_with_special_mana() {
    let mut t = a_copied_spell();
    let copy = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(B, "No", &[copy]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Bear").len(), 1);
}

/// Rules 605.1a, 605.5a: an ability with a target is no mana ability, so it
/// cannot be used while paying, and it uses the stack.
#[test]
fn mana_with_a_target_uses_the_stack() {
    let shaman = with(
        creature("Shaman", 1, 1),
        json!({"abilities": [{"activated": {"cost": [{"pay_life": 1}], "do": {
            "targets": [{"what": {"card_in": {"zone": "graveyard", "filter": {"type": "land"}}}}],
            "effects": [{"exile": {"target": 0}}, {"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{G}"}));
    let dig = instant("Dig", &[], json!([{"mill": {"count": 1}}]));
    let mut t = game(vec![shaman, bear, dig, land("Woods", adds(&["{U}"]))])
        .field(A, &["Shaman"])
        .hand(A, &["Bear", "Dig"])
        .on_top(A, &["Woods"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert!(t.in_graveyard(A, "Woods") && !t.castable("Bear"));
    let woods = t.game.view(A).players[0]
        .graveyard
        .iter()
        .find(|c| c.now.name == "Woods")
        .unwrap()
        .id;
    t.activate(A, "Shaman", &[Target::Object(woods)]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve();
    assert!(t.castable("Bear"));
}

/// Rules 106.4, 106.6: mana that stays and has a purpose is still there in
/// combat, for that purpose only.
#[test]
fn mana_that_stays_for_a_purpose() {
    let rite = instant(
        "Rite",
        &[],
        with_rule(
            &["{G}{G}"],
            json!({"keeps": true, "only": {"spell": {"type": "creature"}}}),
        ),
    );
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{G}", "keywords": ["flash"]}));
    let zap = with(
        instant("Zap", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{G}"}),
    );
    let mut t = game(vec![rite, bear, zap]).hand(A, &["Rite", "Bear", "Zap"]).start();
    t.cast_and_resolve(A, "Rite", &[]);
    t.to(Step::End);
    assert!(t.castable("Bear") && !t.castable("Zap"));
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.game.player(A).mana.to_string(), "{G}");
}
