//! More than one thing could happen instead of destroying a permanent (rule
//! 616.1): regeneration, shield counters and umbra armor. And what counts as
//! happening at the same time (rule 603.2c).

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn to_a_creature(name: &str, effects: Json) -> Json {
    instant(name, &[a_creature()], effects)
}
fn aura(name: &str, more: Json) -> Json {
    let plain = card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}}),
    );
    with(plain, more)
}
fn umbra(name: &str) -> Json {
    aura(name, json!({"keywords": ["umbra_armor", "flash"]}))
}
fn all() -> Vec<Json> {
    vec![
        creature("Bear", 2, 2),
        creature("Cow", 2, 2),
        umbra("Shell"),
        umbra("Dome"),
        to_a_creature("Shove", json!([{"destroy": {"target": 0}}])),
        to_a_creature("Mend", json!([{"regenerate": {"target": 0}}])),
        to_a_creature(
            "Ward",
            json!([{"put_counters": {"on": {"target": 0}, "kind": "shield"}}]),
        ),
        instant(
            "Burn",
            &[json!("any_target")],
            json!([{"damage": {"amount": 2, "to": {"target": 0}}}]),
        ),
        does("Wrath", json!([{"destroy": {"each": {"type": "creature"}}}])),
    ]
}
/// A Bear of player A, after these cards were cast on it.
fn bear_with(cards: &[&str], more: Vec<Json>) -> Table {
    let hand = [cards, &["Shove", "Burn", "Wrath"]].concat();
    let mut t = game([all(), more].concat()).field(A, &["Bear"]).hand(A, &hand).start();
    let bear = t.target("Bear");
    for name in cards {
        t.cast_and_resolve(A, name, &[bear]);
    }
    t
}
/// Casts it at the Bear and lets it resolve until something is asked.
fn at_the_bear(t: &mut Table, name: &str) {
    let bear = t.target("Bear");
    t.cast(A, name, &[bear]);
    t.resolve();
}

#[test]
fn which_aura_is_destroyed() {
    for (spell, chosen, other) in [("Shove", "Shell", "Dome"), ("Burn", "Dome", "Shell")] {
        let mut t = bear_with(&["Shell", "Dome"], vec![]);
        at_the_bear(&mut t, spell);
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("save_it", A), "{spell}");
        assert_eq!(names(&t), ["Dome", "Shell"]);
        choose(&mut t, chosen);
        assert!(t.has_priority());
        assert!(t.lives("Bear") && t.lives(other) && t.in_graveyard(A, chosen));
        assert_eq!(t.object("Bear").damage, 0);
        // The other one needs no question.
        t.cast_and_resolve(A, if spell == "Shove" { "Burn" } else { "Shove" }, &[t.target("Bear")]);
        assert!(t.lives("Bear") && !t.lives(other));
    }
}

/// The one that isn't used stays for the next time.
#[test]
fn regeneration_or_an_aura() {
    for word in [true, false] {
        let mut t = bear_with(&["Shell", "Mend"], vec![]);
        at_the_bear(&mut t, "Burn");
        assert_eq!(t.asked(), "save_it");
        assert_eq!(t.options().len(), 2);
        let is = |c: &&Choice| matches!(c, Choice::Word(_)) == word;
        let c = t.options().iter().find(is).cloned().unwrap();
        t.submit(c);
        assert_eq!((t.object("Bear").tapped, t.lives("Shell")), (word, word));
        at_the_bear(&mut t, "Shove");
        assert!(t.has_priority() && t.lives("Bear") && !t.lives("Shell"));
        assert!(t.object("Bear").tapped);
    }
}

/// Rule 122.1c: a shield counter does nothing about damage that is lethal, but
/// prevents it before. It is a choice when an effect would destroy it.
#[test]
fn a_shield_counter_or_an_aura() {
    let shield = |t: &Table| t.object("Bear").counters.get("shield").copied().unwrap_or(0);
    let mut t = bear_with(&["Shell", "Ward"], vec![]);
    at_the_bear(&mut t, "Shove");
    assert_eq!(t.asked(), "save_it");
    choose(&mut t, "Shell");
    assert_eq!((t.lives("Bear"), t.lives("Shell"), shield(&t)), (true, false, 1));

    let mut t = bear_with(&["Shell", "Ward"], vec![]);
    at_the_bear(&mut t, "Shove");
    let words = |c: &&Choice| matches!(c, Choice::Word(_));
    let c = t.options().iter().find(words).cloned().unwrap();
    t.submit(c);
    assert_eq!((t.lives("Bear"), t.lives("Shell"), shield(&t)), (true, true, 0));
}

/// Several at once: everybody chooses for their own, and all of it happens at
/// the same time.
#[test]
fn one_question_for_each_creature() {
    let mut t = game(all())
        .field(A, &["Bear"])
        .field(B, &["Cow"])
        .hand(A, &["Shell", "Dome", "Wrath"])
        .hand(B, &["Shell", "Dome"])
        .start();
    for (p, name) in [(A, "Bear"), (B, "Cow")] {
        for aura in ["Shell", "Dome"] {
            t.cast(p, aura, &[t.target(name)]);
            t.resolve();
        }
    }
    t.cast(A, "Wrath", &[]);
    t.resolve();
    for (p, aura) in [(A, "Shell"), (B, "Dome")] {
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("save_it", p));
        assert_eq!(t.all_on_field("Shell").len() + t.all_on_field("Dome").len(), 4);
        choose(&mut t, aura);
    }
    assert!(t.has_priority() && t.lives("Bear") && t.lives("Cow"));
    assert!(t.in_graveyard(A, "Shell") && t.in_graveyard(B, "Dome"));
    assert!(!t.in_graveyard(A, "Dome") && !t.in_graveyard(B, "Shell"));
}

/// "Auras attached to permanents you control have umbra armor": an Aura on an
/// Aura saves it, which still saves the creature.
#[test]
fn an_aura_on_an_aura() {
    let mystic = with(
        creature("Mystic", 2, 2),
        json!({"abilities": [{"static": {
            "affects": {"all": [{"subtype": "Aura"}, {"attached_to": {"each": {"controller": "you"}}}]},
            "gives": [{"add_keyword": "umbra_armor"}]}}]}),
    );
    let note = aura("Note", json!({"enchant": {"type": "enchantment"}}));
    let mut t = game([all(), vec![mystic, note]].concat())
        .field(A, &["Bear", "Mystic"])
        .hand(A, &["Shell", "Note", "Shove", "Shove"])
        .start();
    t.cast_and_resolve(A, "Shell", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Note", &[t.target("Shell")]);
    t.cast_and_resolve(A, "Shove", &[t.target("Bear")]);
    assert!(t.lives("Bear") && t.lives("Shell") && !t.lives("Note"));
    t.cast_and_resolve(A, "Shove", &[t.target("Bear")]);
    assert!(t.lives("Bear") && !t.lives("Shell"));
}

// ---- At the same time ----

/// Counts how often one or more creatures become tapped.
fn bell() -> Json {
    let mut c = watcher("Bell", json!({"becomes_tapped": {"type": "creature"}}));
    c["abilities"][0]["triggered"]["one_or_more"] = json!(true);
    c
}
fn elf(name: &str) -> Json {
    let mana = json!({"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}});
    with(creature(name, 1, 1), json!({"abilities": [mana]}))
}

/// Each mana ability happens on its own, and each creature that helps with
/// convoke is tapped on its own. The creatures of one cost are tapped together.
#[test]
fn creatures_that_pay() {
    let spell = |name: &str, more: Json| with(does(name, json!([{"gain_life": {"amount": 1}}])), more);
    let cards = vec![
        bell(),
        elf("Elf"),
        creature("Bear", 2, 2),
        spell("Two Elves", json!({"cost": "{G}{G}"})),
        spell("Two Helpers", json!({"cost": "{2}", "keywords": ["convoke"]})),
        spell(
            "Two Hands",
            json!({"additional_costs": [{"tap_others": {"what": {"type": "creature"}, "count": 2}}]}),
        ),
        does(
            "Rest",
            json!([{"tap": {"each": {"type": "creature"}}}, {"untap": {"each": {"type": "creature"}}}]),
        ),
    ];
    let cases = [
        ("Two Elves", ["Elf", "Elf"], 2),
        ("Two Helpers", ["Bear", "Bear"], 2),
        ("Two Hands", ["Bear", "Bear"], 1),
        ("Rest", ["Bear", "Bear"], 1),
    ];
    for (name, creatures, times) in cases {
        let mut t = game(cards.clone())
            .field(A, &["Bell", creatures[0], creatures[1]])
            .hand(A, &[name])
            .start();
        t.cast(A, name, &[]);
        while t.game.stack().is_empty() || !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        t.resolve_all();
        let own = i32::from(name != "Rest");
        assert_eq!(t.life(A), 20 + own + times, "{name}");
    }
}

/// 2 life for each Phyrexian mana, one after the other.
#[test]
fn life_for_each_symbol() {
    let cards = vec![
        watcher("Wound", json!({"loses_life": "you"})),
        with(
            does("Rust", json!([{"draw": {"amount": 1}}])),
            json!({"cost": "{B/P}{B/P}"}),
        ),
    ];
    let mut t = game(cards).field(A, &["Wound"]).hand(A, &["Rust"]).start();
    t.cast_and_resolve(A, "Rust", &[]);
    assert_eq!(t.life(A), 20 - 4 + 2);
}

/// Two instructions of one spell are two events.
#[test]
fn one_instruction_after_the_other() {
    let twice = json!([{"tap": {"target": 0}}, {"tap": {"target": 1}}]);
    let cards = vec![
        bell(),
        creature("Bear", 2, 2),
        creature("Cow", 2, 2),
        instant("Both", &[a_creature(), a_creature()], twice),
    ];
    let mut t = game(cards)
        .field(A, &["Bell", "Bear", "Cow"])
        .hand(A, &["Both"])
        .start();
    let both = [t.target("Bear"), t.target("Cow")];
    t.cast_and_resolve(A, "Both", &both);
    assert_eq!(t.life(A), 22);
}
