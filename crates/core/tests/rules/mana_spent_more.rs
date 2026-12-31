//! Mana that does something once it is spent, and mana that nobody spends, with older rules:
//! more mana than usual, countered spells, morph, costs in the middle of an effect, and steps
//! that end early (rules 106.4, 106.6 and 603.7).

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
fn law(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn rules(name: &str, rules: Json) -> Json {
    law(name, json!([{"rules_for": {"rules": rules, "who": "each_player"}}]))
}
fn spell(name: &str, cost: &str, effects: Json) -> Json {
    with(instant(name, &[], effects), json!({ "cost": cost }))
}
fn tap(t: &mut Table, name: &str) {
    let ids = t.all_on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if ids.contains(object));
    let c = t.options().iter().find(of).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
fn pool(t: &Table, p: PlayerId) -> String {
    t.game.player(p).mana.to_string()
}
fn triggers(t: &Table) -> usize {
    let is = |i: &&StackItem| i.kind == StackKind::Triggered;
    t.game.stack().iter().filter(is).count()
}
/// "When you spend this mana to cast a ... spell, you gain 1 life."
fn blessing(what: Json) -> Json {
    json!({"to": what, "when_spent": {"effects": [{"gain_life": {"amount": 1}}]}})
}
/// "... copy that spell. You may choose new targets for the copy."
fn echo() -> Json {
    json!({"to": {"type": "instant"}, "when_spent": {"effects": [{"copy_spell": {"what": "that"}}]}})
}

/// Rule 106.6a: a replacement that makes twice as much makes it with the rule, one trigger for
/// each. Mana that another ability adds has no rule.
#[test]
fn twice_as_much_mana() {
    let more = json!({"triggered": {"when": {"taps_for_mana": {"who": "you", "what": {"type": "artifact"}}}, "do": {"effects": [{"add_mana": {"of": "produced"}}]}}});
    let cards = || {
        vec![
            rock("Lamp", "{G}", blessing(json!({"type": "creature"}))),
            law(
                "Mirror",
                json!([{"change_mana": {"what": {"type": "artifact"}, "times": 2}}]),
            ),
            law("Bloom", json!([more])),
            with(creature("Bear", 2, 2), json!({"cost": "{G}{G}"})),
        ]
    };
    for (helper, count) in [("Mirror", 2), ("Bloom", 1)] {
        let mut t = game(cards()).field(A, &["Lamp", helper]).hand(A, &["Bear"]).start();
        tap(&mut t, "Lamp");
        assert_eq!(pool(&t, A), "{G}{G}", "{helper}");
        t.cast(A, "Bear", &[]);
        t.resolve_all();
        assert_eq!(t.life(A), 20 + count, "{helper}");
    }
    // The two can go to two spells, and each triggers for its own.
    let mut cards = cards();
    cards.push(with(creature("Cub", 1, 1), json!({"cost": "{G}"})));
    let mut t = game(cards)
        .field(A, &["Lamp", "Mirror"])
        .hand(A, &["Cub", "Cub"])
        .start();
    tap(&mut t, "Lamp");
    t.cast_and_resolve(A, "Cub", &[]);
    assert_eq!((t.life(A), pool(&t, A)), (21, "{G}".into()));
    t.cast_and_resolve(A, "Cub", &[]);
    assert_eq!(t.life(A), 22);
}

/// "A copy is created even if the spell has been countered" (ruling on Pyromancer's Goggles),
/// and the copy was cast with no mana at all, so it makes no more copies.
#[test]
fn a_copy_of_a_countered_spell() {
    let cards = vec![
        rock("Goggles", "{R}", echo()),
        spell("Song", "{R}", json!([{"gain_life": {"amount": 3}}])),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Goggles"])
        .hand(A, &["Song"])
        .hand(B, &["No"])
        .start();
    tap(&mut t, "Goggles");
    t.cast(A, "Song", &[]);
    assert_eq!((t.game.stack().len(), triggers(&t)), (2, 1));
    let song = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[song]);
    t.resolve();
    assert!(t.in_graveyard(A, "Song"));
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// A face-down spell is a creature spell without a creature type or a color (rule 708.4), and
/// turning it up later is not casting.
#[test]
fn a_face_down_spell() {
    let elf = with(
        creature("Elf", 3, 3),
        json!({"cost": "{5}{G}", "subtypes": ["Elf"], "keywords": [{"morph": "{G}"}]}),
    );
    let cards = || {
        vec![
            rock("Lamp", "{G}{G}{G}", blessing(json!({"type": "creature"}))),
            rock("Grove", "{G}{G}{G}", blessing(json!({"subtype": "Elf"}))),
            elf.clone(),
        ]
    };
    for (name, life) in [("Lamp", 23), ("Grove", 20)] {
        let mut t = game(cards()).field(A, &[name]).hand(A, &["Elf"]).start();
        tap(&mut t, name);
        let id = t.in_hand(A, "Elf");
        let down = |c: &&Choice| matches!(c, Choice::CastAs { object, .. } if *object == id);
        let down = t.options().iter().find(down).cloned();
        t.submit(down.expect("it can be cast face down"));
        t.resolve_all();
        assert_eq!(t.life(A), life, "{name}");
        assert_eq!(t.game.battlefield().len(), 2);
    }
    let mut t = game(cards()).field(A, &["Lamp"]).hand(A, &["Elf"]).start();
    tap(&mut t, "Lamp");
    assert!(!t.castable("Song"));
}

/// Mana that is spent as a spell resolves, or for a cost that isn't one of a spell, does not
/// cast anything.
#[test]
fn it_was_not_to_cast_it() {
    let pay = json!([{"pay": {"cost": "{G}", "then": [{"draw": {}}]}}]);
    let cards = vec![
        rock("Lamp", "{G}", blessing(json!("any"))),
        spell("Fee", "{0}", pay),
        spell("Song", "{G}", json!([{"draw": {}}])),
    ];
    let mut t = game(cards).field(A, &["Lamp"]).hand(A, &["Fee", "Song"]).start();
    tap(&mut t, "Lamp");
    t.cast(A, "Fee", &[]);
    t.resolve();
    while !t.has_priority() {
        let c = if t.options().contains(&Choice::AutoPay) {
            Choice::AutoPay
        } else {
            Choice::Yes
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A), pool(&t, A)), (20, 2, String::new()));
}

/// Whoever spends the mana gets what it does, and not the owner of the rock.
#[test]
fn mana_for_somebody_else() {
    let give =
        json!([{"add_mana": {"mana": ["{G}"], "who": "each_player", "rule": blessing(json!({"type": "creature"}))}}]);
    let cards = vec![
        instant("Rain", &[], give),
        with(creature("Bear", 2, 2), json!({"cost": "{G}", "keywords": ["flash"]})),
    ];
    let mut t = game(cards).hand(A, &["Rain"]).hand(B, &["Bear"]).start();
    t.cast_and_resolve(A, "Rain", &[]);
    assert_eq!((pool(&t, A), pool(&t, B)), ("{G}".into(), "{G}".into()));
    t.cast(B, "Bear", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 21));
}

/// "Multiple Yurloks won't cause additional life loss" (ruling). Mana that stays or changes is
/// not lost, so it doesn't hurt either.
#[test]
fn it_hurts_only_once() {
    let cards = || {
        vec![
            rules("Burn", json!(["mana_burns"])),
            rules("Stone", json!([{"mana_becomes": "C"}])),
            rules("Green", json!([{"keeps_mana": ["G"]}])),
            rock("Lamp", "{G}{R}{R}", json!(null)),
        ]
    };
    let run = |field: &[&str]| {
        let mut t = game(cards()).field(A, field).start();
        tap(&mut t, "Lamp");
        t.to(Step::PostcombatMain);
        (t.life(A), pool(&t, A))
    };
    assert_eq!(run(&["Lamp", "Burn"]), (17, "".into()));
    assert_eq!(run(&["Lamp", "Burn", "Burn"]), (17, "".into()));
    assert_eq!(run(&["Lamp", "Burn", "Green"]), (18, "{G}".into()));
    assert_eq!(run(&["Lamp", "Burn", "Stone"]), (20, "{C}{C}{C}".into()));
    assert_eq!(run(&["Lamp", "Burn", "Stone", "Green"]), (20, "{G}{C}{C}".into()));
}

/// An effect that takes it away is told what to do instead as well, but "you don't lose unspent
/// green mana as steps and phases end" says nothing about it.
#[test]
fn an_effect_takes_it_away() {
    let cards = || {
        vec![
            rules("Stone", json!([{"mana_becomes": "C"}])),
            rules("Green", json!([{"keeps_mana": ["G"]}])),
            rock("Lamp", "{G}{R}", json!(null)),
            instant("Short", &[], json!([{"lose_mana": "each_player"}])),
        ]
    };
    let run = |field: &[&str]| {
        let mut t = game(cards()).field(A, field).hand(B, &["Short"]).start();
        tap(&mut t, "Lamp");
        t.cast_and_resolve(B, "Short", &[]);
        pool(&t, A)
    };
    assert_eq!(run(&["Lamp"]), "");
    assert_eq!(run(&["Lamp", "Stone"]), "{C}{C}");
    assert_eq!(run(&["Lamp", "Green"]), "");
}

/// As a turn ends early, the step ends once: the mana is lost, and it hurts then. A trigger
/// for life that was lost doesn't come before the cleanup step (rule 724.1).
#[test]
fn as_the_turn_ends_early() {
    let cards = vec![
        rules("Burn", json!(["mana_burns"])),
        rock("Lamp", "{G}{R}", json!(null)),
        instant("Halt", &[], json!([{"end": "turn"}])),
    ];
    let mut t = game(cards).field(A, &["Burn", "Lamp"]).hand(A, &["Halt"]).start();
    tap(&mut t, "Lamp");
    t.cast_and_resolve(A, "Halt", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), t.life(B)), (18, 20));
}

/// "Until end of turn, you don't lose this mana as steps and phases end": at the end of the turn
/// it hurts, all of it at once.
#[test]
fn mana_that_stays_until_the_end() {
    let cards = vec![
        rules("Burn", json!(["mana_burns"])),
        rock("Lamp", "{G}{R}", json!({"keeps": true})),
    ];
    let mut t = game(cards).field(A, &["Burn", "Lamp"]).start();
    tap(&mut t, "Lamp");
    t.to(Step::End);
    assert_eq!((t.life(A), pool(&t, A)), (20, "{R}{G}".into()));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), pool(&t, A)), (18, "".into()));
}

/// Life that is lost for mana is lost before anybody could do something, and can end the game.
#[test]
fn the_last_life_for_mana() {
    let cards = vec![
        rules("Burn", json!(["mana_burns"])),
        rock("Lamp", "{G}{R}", json!(null)),
    ];
    let mut t = game(cards).field(A, &["Burn", "Lamp"]).life(A, 2).start();
    tap(&mut t, "Lamp");
    while t.game.decision().is_some() && t.game.step() == Step::PrecombatMain {
        t.pass();
    }
    assert_eq!(t.game.decision(), None);
    assert!(t.game.player(A).lost && !t.game.player(B).lost);
}

/// Mana can give something to the spell and also trigger; a spell that can't be countered is
/// copied all the same, and the copy can be countered.
#[test]
fn both_rules_at_once() {
    let mut both = echo();
    both["gives"] = json!([{"rule": "cant_be_countered"}]);
    let cards = vec![
        rock("Horn", "{R}", both),
        spell("Song", "{R}", json!([{"gain_life": {"amount": 3}}])),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Horn"])
        .hand(A, &["Song"])
        .hand(B, &["No", "No"])
        .start();
    tap(&mut t, "Horn");
    t.cast(A, "Song", &[]);
    let song = Target::Object(t.game.stack()[0].id);
    t.resolve();
    let copy = Target::Object(t.game.stack()[1].id);
    assert_ne!(song, copy);
    t.cast(B, "No", &[copy]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.cast(B, "No", &[song]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}
