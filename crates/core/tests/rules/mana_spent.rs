//! Mana that does something once it is spent, mana that stays or changes, and
//! what is known about the mana that was spent.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// An artifact that taps for mana with a rule of its own.
fn rock(name: &str, mana: &str, rule: Json) -> Json {
    let adds = json!([{"add_mana": {"mana": [mana], "rule": rule}}]);
    card(
        name,
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": adds}}}]}),
    )
}
fn mana(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["artifact"], "abilities": abilities}))
}
fn spell(name: &str, cost: &str, effects: Json) -> Json {
    with(instant(name, &[], effects), json!({ "cost": cost }))
}
fn bear(cost: &str) -> Json {
    with(creature("Bear", 2, 2), json!({ "cost": cost }))
}
fn tap(t: &mut Table, name: &str) {
    let ids = t.all_on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if ids.contains(object));
    let c = t.options().iter().find(of).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
/// Announces a spell and pays with everything that is offered.
fn cast_with(t: &mut Table, name: &str, rocks: &[&str]) {
    for r in rocks {
        t.give_priority(A);
        tap(t, r);
    }
    t.cast(A, name, &[]);
}
fn triggers(t: &Table) -> usize {
    let is = |i: &&StackItem| i.kind == StackKind::Triggered;
    t.game.stack().iter().filter(is).count()
}

/// "When you spend this mana to cast a creature spell, you gain 1 life."
fn blessing() -> Json {
    json!({"to": {"type": "creature"}, "when_spent": {"effects": [{"gain_life": {"amount": 1}}]}})
}

/// Each mana with such a rule triggers, and only for a matching spell. The
/// trigger goes on the stack above the spell.
#[test]
fn each_mana_triggers() {
    let cards = vec![
        rock("Lamp", "{G}{G}", blessing()),
        rock("Candle", "{G}", blessing()),
        bear("{G}{G}"),
        spell("Song", "{G}", json!([{"draw": {}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Lamp", "Candle"])
        .hand(A, &["Bear", "Song"])
        .start();
    cast_with(&mut t, "Song", &["Candle"]);
    assert_eq!(triggers(&t), 0);
    t.resolve_all();
    cast_with(&mut t, "Bear", &["Lamp"]);
    assert_eq!(triggers(&t), 2);
    assert!(!t.lives("Bear"));
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Bear")), (22, true));
}

/// The rule goes with the mana: what made it can be gone, and the mana can pay
/// for something else too.
#[test]
fn the_source_does_not_matter_later() {
    let copy = json!({
        "to": {"any_of": [{"type": "instant"}, {"type": "sorcery"}]},
        "when_spent": {"effects": [{"copy_spell": {"what": "that"}}]}
    });
    let cards = vec![
        rock("Goggles", "{R}", copy),
        spell("Song", "{R}", json!([{"gain_life": {"amount": 3}}])),
        instant(
            "Smash",
            &[json!({"permanent": {"type": "artifact"}})],
            json!([{"destroy": {"target": 0}}]),
        ),
        bear("{R}"),
    ];
    let start = || {
        game(cards.clone())
            .field(A, &["Goggles"])
            .hand(A, &["Song", "Smash", "Bear"])
            .start()
    };
    let mut t = start();
    let goggles = t.target("Goggles");
    tap(&mut t, "Goggles");
    t.cast_and_resolve(A, "Smash", &[goggles]);
    assert!(!t.lives("Goggles"));
    t.cast(A, "Song", &[]);
    assert_eq!(triggers(&t), 1);
    t.resolve_all();
    assert_eq!(t.life(A), 26);

    let mut t = start();
    cast_with(&mut t, "Bear", &["Goggles"]);
    assert_eq!(triggers(&t), 0);
}

/// "When you spend this mana to cast a creature spell or activate an ability."
#[test]
fn mana_for_an_ability() {
    let twice = json!({"to": {"type": "creature"}, "to_abilities": "any", "when_spent": {"effects": [{"copy_spell": {"what": "that"}}]}});
    let well = json!([{"activated": {"cost": [{"mana": "{U}"}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]);
    let cards = vec![
        rock("Palace", "{U}", twice),
        mana("Well", well),
        spell("Song", "{U}", json!([{"gain_life": {"amount": 1}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Palace", "Palace", "Well"])
        .hand(A, &["Song"])
        .start();
    cast_with(&mut t, "Song", &["Palace"]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.give_priority(A);
    tap(&mut t, "Palace");
    t.activate(A, "Well", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// What mana may be spent on: costs that contain {X}, abilities with a name, and
/// nothing generic.
#[test]
fn what_it_can_be_spent_on() {
    let cards = vec![
        rock("Rosy", "{C}{C}{C}{C}", json!({"only": "costs_with_x"})),
        rock("Forge", "{R}", json!({"only": {"ability_called": "equip"}})),
        rock("Elk", "{W}{U}{B}{R}{G}", json!({"not_generic": true})),
        spell("Blaze", "{X}", json!([{"gain_life": {"amount": "x"}}])),
        spell("Plain", "{4}", json!([{"draw": {}}])),
        spell("Rainbow", "{W}{U}{B}{R}{G}", json!([{"draw": {}}])),
        spell("Grey", "{5}", json!([{"draw": {}}])),
        card(
            "Sword",
            json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{1}"}]}),
        ),
        bear("{R}"),
    ];
    let hand = ["Blaze", "Plain", "Rainbow", "Grey", "Bear"];
    let castable = |field: &[&str]| {
        let t = game(cards.clone()).field(A, field).hand(A, &hand).start();
        hand.into_iter().filter(|n| t.castable(n)).collect::<Vec<_>>()
    };
    assert_eq!(castable(&[]), ["Blaze"]);
    assert_eq!(castable(&["Rosy"]), ["Blaze"]);
    assert_eq!(castable(&["Forge"]), ["Blaze"]);
    assert_eq!(castable(&["Elk"]), ["Blaze", "Rainbow", "Bear"]);

    let mut t = game(cards.clone()).field(A, &["Rosy"]).hand(A, &["Blaze"]).start();
    let id = t.in_hand(A, "Blaze");
    t.submit(Choice::Cast(id));
    assert!(t.options().contains(&Choice::Number(4)));
    let t = game(cards).field(A, &["Forge", "Sword", "Bear"]).start();
    assert_eq!(t.activations("Sword").len(), 1);
}

/// "Enters with a +1/+1 counter for each mana from a Treasure spent to cast it."
#[test]
fn mana_from_treasures() {
    let paint = json!({"static": {
        "affects": {"all": [{"type": "creature"}, {"controller": "you"}]},
        "gives": [{"enters_with": {"counters": [["+1/+1", {"spent_of": {"what": "treasure"}}]]}}]
    }});
    let treasure = with(
        rock("Coin", "{C}", json!(null)),
        json!({"subtypes": ["Treasure"], "abilities": [
            {"activated": {"cost": ["tap", "sacrifice_this"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}
        ]}),
    );
    let cards = vec![
        card("Paint", json!({"types": ["enchantment"], "abilities": [paint]})),
        treasure,
        mana_rock("Rock", "{C}"),
        bear("{3}"),
    ];
    let mut t = game(cards)
        .field(A, &["Paint", "Coin", "Coin", "Rock"])
        .hand(A, &["Bear"])
        .start();
    cast_with(&mut t, "Bear", &["Coin", "Rock", "Coin"]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// An enchantment with rules for its controller.
fn rules(name: &str, rules: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": rules}}]}),
    )
}
fn pool(t: &Table, p: PlayerId) -> String {
    t.game.player(p).mana.to_string()
}

/// "If you would lose unspent mana, that mana becomes colorless instead": at the
/// end of each step, and its other rules stay with it.
#[test]
fn mana_that_becomes_colorless() {
    let cards = vec![
        rules("Stone", json!([{"mana_becomes": "C"}])),
        rock("Lamp", "{G}", blessing()),
        bear("{C}"),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Stone", "Lamp"])
        .hand(A, &["Bear"])
        .start();
    tap(&mut t, "Lamp");
    assert_eq!(pool(&t, A), "{G}");
    t.to(Step::PostcombatMain);
    assert_eq!(pool(&t, A), "{C}");
    t.cast(A, "Bear", &[]);
    assert_eq!(triggers(&t), 1);

    // Without the rule it is gone.
    let mut t = game(cards).field(A, &["Lamp"]).start();
    tap(&mut t, "Lamp");
    t.to(Step::PostcombatMain);
    assert_eq!(pool(&t, A), "");
}

/// "A player losing unspent mana causes that player to lose that much life."
#[test]
fn unspent_mana_that_hurts() {
    let short = json!([{"lose_mana": "each_player"}]);
    let cards = vec![
        rules("Burn", json!(["mana_burns"])),
        rock("Lamp", "{G}{G}", json!(null)),
        instant("Short", &[], short),
    ];
    let mut t = game(cards.clone()).field(A, &["Burn", "Lamp"]).start();
    tap(&mut t, "Lamp");
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), pool(&t, A)), (18, String::new()));

    let mut t = game(cards)
        .field(A, &["Burn", "Lamp"])
        .field(B, &["Lamp"])
        .hand(B, &["Short"])
        .start();
    tap(&mut t, "Lamp");
    t.cast(B, "Short", &[]);
    // It is the mana of A that is lost, and only A has such a rule.
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (18, 20));
}

/// How much unspent mana somebody has counts right away.
#[test]
fn as_much_as_unspent_mana() {
    let size = json!({"unspent_mana": "you"});
    let cards = vec![
        with(
            creature("Void", 0, 1),
            json!({"abilities": [{"static": {"affects": "this", "gives": [{"add_pt": [size, size]}]}}]}),
        ),
        mana_rock("Rock", "{C}{C}"),
        spell("Song", "{1}", json!([{"draw": {}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Void", "Rock"])
        .field(B, &["Rock"])
        .hand(A, &["Song"])
        .start();
    t.give_priority(A);
    let own = t.all_on_field("Rock")[0];
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == own);
    let c = t.options().iter().find(of).cloned().unwrap();
    t.submit(c);
    assert_eq!(t.pt("Void"), (2, 3));
    t.cast(A, "Song", &[]);
    assert_eq!(t.pt("Void"), (1, 2));
}

/// "Creatures with no abilities get +2/+2", and creatures that lost theirs.
#[test]
fn no_abilities_at_all() {
    let glyphs =
        json!({"static": {"affects": {"all": [{"type": "creature"}, "no_abilities"]}, "gives": [{"add_pt": [2, 2]}]}});
    let empty = json!({"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"], "until": "end_of_turn"}});
    let cards = vec![
        card("Glyphs", json!({"types": ["enchantment"], "abilities": [glyphs]})),
        bear("{0}"),
        with(creature("Eagle", 1, 1), json!({"keywords": ["flying"]})),
        with(
            creature("Sage", 1, 1),
            json!({"abilities": [trigger(json!({"enters": "this"}), json!([{"draw": {}}]))]}),
        ),
        instant("Empty", &[a_creature()], json!([empty])),
    ];
    let mut t = game(cards)
        .field(A, &["Glyphs", "Bear", "Eagle", "Sage"])
        .hand(A, &["Empty"])
        .start();
    assert_eq!((t.pt("Bear"), t.pt("Eagle"), t.pt("Sage")), ((4, 4), (1, 1), (1, 1)));
    let sage = t.target("Sage");
    t.cast_and_resolve(A, "Empty", &[sage]);
    assert_eq!(t.pt("Sage"), (3, 3));
}
