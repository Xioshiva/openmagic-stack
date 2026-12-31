//! What saves a permanent (rules 616.1, 701.19, 702.89, 122.1c) with older rules: board wipes,
//! combat, deathtouch, indestructible and shielded Auras, thieves, and who chooses first.

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn aura(name: &str, enchants: &str, words: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": enchants}, "keywords": words}),
    )
}
fn to_a_creature(name: &str, effects: Json) -> Json {
    instant(name, &[a_creature()], effects)
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn all() -> Vec<Json> {
    let anything = json!({"permanent": "any"});
    vec![
        creature("Bear", 2, 2),
        creature("Cow", 2, 2),
        keywords(creature("Snake", 1, 1), &["deathtouch"]),
        aura("Shell", "creature", json!(["umbra_armor"])),
        aura("Dome", "creature", json!(["umbra_armor"])),
        aura("Vault", "creature", json!(["umbra_armor", "indestructible"])),
        to_a_creature("Shove", json!([{"destroy": {"target": 0}}])),
        to_a_creature("Mend", json!([{"regenerate": {"target": 0}}])),
        to_a_creature(
            "Bury",
            json!([
            {"modify": {"what": {"target": 0}, "gives": [{"rule": "cant_be_regenerated"}]}},
            {"destroy": {"target": 0}}]),
        ),
        instant(
            "Ward",
            &[anything],
            json!([{"put_counters": {"on": {"target": 0}, "kind": "shield"}}]),
        ),
        to_a_creature(
            "Shrink",
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, -2]}]}}]),
        ),
        free("Wrath", json!([{"destroy": {"each": {"type": "creature"}}}])),
        // "Destroy everything. You gain 1 life for each permanent destroyed this way."
        free(
            "Doom",
            json!([{"destroy": {"each": "any"}}, {"gain_life": {"amount": {"count_sel": "last"}}}]),
        ),
        watcher("Grave", json!({"destroyed": "any"})),
    ]
}
/// The Bear of player A, after A cast these cards on it.
fn bear_with(cards: &[&str], hand: &[&str], theirs: &[&str]) -> Table {
    let mut t = game(all())
        .field(A, &["Bear"])
        .field(B, theirs)
        .hand(A, &[cards, hand].concat())
        .hand(B, hand)
        .start();
    for name in cards {
        let bear = t.target("Bear");
        t.cast_and_resolve(A, name, &[bear]);
    }
    t
}
fn at(t: &mut Table, spell: &str, name: &str) {
    let target = t.target(name);
    t.cast(A, spell, &[target]);
    t.resolve();
}
fn word(t: &Table, of: &str) -> Choice {
    let is = |c: &&Choice| matches!(c, Choice::Word(w) if w.contains(of));
    t.options().iter().find(is).cloned().unwrap()
}
fn shields(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("shield").copied().unwrap_or(0)
}

/// An Aura that would be destroyed together with its creature saves it, and is only
/// destroyed once.
#[test]
fn everything_is_destroyed() {
    let mut t = bear_with(&["Shell"], &["Doom"], &["Cow"]);
    t.cast(A, "Doom", &[]);
    t.resolve();
    assert!(t.lives("Bear") && !t.lives("Shell") && !t.lives("Cow"));
    assert_eq!(t.life(A), 22, "the Aura and the Cow");
}

/// With two of them one is chosen, but the other one is destroyed as well.
#[test]
fn two_auras_and_everything_is_destroyed() {
    let mut t = bear_with(&["Shell", "Dome"], &["Doom"], &["Cow"]);
    t.cast(A, "Doom", &[]);
    t.resolve();
    assert_eq!(names(&t), ["Dome", "Shell"]);
    choose(&mut t, "Dome");
    assert!(t.has_priority() && t.lives("Bear"));
    assert!(t.in_graveyard(A, "Shell") && t.in_graveyard(A, "Dome"));
    assert_eq!(t.life(A), 23);
}

/// Rule 702.12b: an Aura with indestructible stays, and saves the creature every time.
#[test]
fn an_indestructible_aura() {
    let mut t = bear_with(&["Vault"], &["Shove", "Shove", "Doom"], &[]);
    at(&mut t, "Shove", "Bear");
    at(&mut t, "Shove", "Bear");
    t.cast(A, "Doom", &[]);
    t.resolve();
    assert!(t.has_priority() && t.lives("Bear") && t.lives("Vault"));
}

/// Rule 122.1c: umbra armor destroys the Aura by an effect, so its own shield counter
/// saves it.
#[test]
fn a_shielded_aura() {
    let mut t = bear_with(&["Shell"], &["Ward", "Shove", "Shove"], &[]);
    at(&mut t, "Ward", "Shell");
    at(&mut t, "Shove", "Bear");
    assert!(t.lives("Bear") && t.lives("Shell"));
    assert_eq!(shields(&t, "Shell"), 0);
    at(&mut t, "Shove", "Bear");
    assert!(t.lives("Bear") && !t.lives("Shell"));
}

/// Rule 701.19c: what can't be regenerated can still be saved in other ways.
#[test]
fn it_cannot_be_regenerated() {
    let mut t = bear_with(&["Mend", "Shell", "Ward"], &["Bury", "Bury", "Bury"], &[]);
    at(&mut t, "Bury", "Bear");
    assert_eq!((t.asked().as_str(), t.options().len()), ("save_it", 2));
    let shield = word(&t, "shield");
    t.submit(shield);
    at(&mut t, "Bury", "Bear");
    assert!(t.lives("Bear") && !t.lives("Shell"));
    at(&mut t, "Bury", "Bear");
    assert!(!t.lives("Bear"));
}

/// Rule 701.19a: whoever regenerates is tapped and leaves combat. The Aura does neither.
#[test]
fn in_combat() {
    for regenerate in [true, false] {
        let mut t = bear_with(&["Mend", "Shell"], &["Shove"], &["Cow"]);
        t.attack(&["Bear"]);
        t.block(&[("Cow", "Bear")]);
        at(&mut t, "Shove", "Bear");
        assert_eq!(t.asked(), "save_it");
        if regenerate {
            let w = word(&t, "regenerate");
            t.submit(w);
        } else {
            choose(&mut t, "Shell");
        }
        t.until(|t| t.asked() == "save_it" || t.game.step() == Step::PostcombatMain);
        // Without it, the Cow deals lethal damage; then only the regeneration is left.
        assert_eq!(t.game.step(), Step::PostcombatMain);
        assert_eq!((t.lives("Bear"), t.lives("Cow")), (true, regenerate));
        assert!(t.object("Bear").tapped);
        assert_eq!(t.lives("Shell"), regenerate);
        assert_eq!(t.object("Bear").damage, 0);
    }
}

/// Rule 704.7: lethal damage and deathtouch at the same time are one event, so one Aura is
/// enough, and there is one question.
#[test]
fn deathtouch_and_lethal_damage() {
    let mut t = bear_with(&["Shell", "Dome"], &[], &["Snake", "Cow"]);
    t.attack(&["Bear"]);
    t.block(&[("Snake", "Bear"), ("Cow", "Bear")]);
    t.until(|t| t.asked() == "save_it");
    choose(&mut t, "Dome");
    t.to(Step::PostcombatMain);
    assert!(t.lives("Bear") && t.lives("Shell") && !t.lives("Dome"));
}

/// Rule 704.5f: toughness 0 isn't destruction, so nobody is asked.
#[test]
fn toughness_0() {
    let mut t = bear_with(&["Shell", "Dome", "Mend"], &["Shrink"], &[]);
    at(&mut t, "Shrink", "Bear");
    assert!(t.has_priority() && !t.lives("Bear"));
}

/// Rule 616.1: the controller of the creature chooses, whoever controls the Auras, and
/// also after somebody took the creature.
#[test]
fn whoever_controls_the_creature() {
    let steal = to_a_creature(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game([all(), vec![steal]].concat())
        .field(A, &["Bear"])
        .hand(A, &["Shell", "Dome"])
        .hand(B, &["Steal", "Shove"])
        .start();
    let bear = t.target("Bear");
    for name in ["Shell", "Dome"] {
        t.cast_and_resolve(A, name, &[bear]);
    }
    t.cast(B, "Steal", &[bear]);
    t.resolve();
    t.cast(B, "Shove", &[bear]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("save_it", B));
    choose(&mut t, "Shell");
    assert!(t.lives("Bear") && t.in_graveyard(A, "Shell"));
}

/// Rules 616.1 and 101.4: the active player chooses first, whichever creature came first.
#[test]
#[ignore = "engine: in the order in which the creatures came"]
fn the_active_player_first() {
    for turn in [1, 2] {
        let mut t = game(all())
            .field(A, &["Bear"])
            .field(B, &["Cow"])
            .hand(A, &["Shell", "Dome", "Shell", "Dome", "Wrath"])
            .start();
        for name in ["Bear", "Cow"] {
            for aura in ["Shell", "Dome"] {
                let on = t.target(name);
                t.cast_and_resolve(A, aura, &[on]);
            }
        }
        t.go_to_turn(turn, if turn == 1 { Step::PrecombatMain } else { Step::Upkeep });
        t.cast(A, "Wrath", &[]);
        t.resolve();
        let first = if turn == 1 { A } else { B };
        assert_eq!(
            (t.asked().as_str(), t.player_to_act()),
            ("save_it", first),
            "turn {turn}"
        );
    }
}

/// What was saved wasn't destroyed: it doesn't count, and nothing triggers for it.
#[test]
fn it_was_not_destroyed() {
    let mut t = bear_with(&["Mend"], &["Shove", "Shove"], &["Grave"]);
    at(&mut t, "Shove", "Bear");
    t.resolve_all();
    assert_eq!((t.lives("Bear"), t.life(B)), (true, 20));
    at(&mut t, "Shove", "Bear");
    t.resolve_all();
    assert_eq!((t.lives("Bear"), t.life(B)), (false, 21));
}

/// The rest of the spell goes on after the question.
#[test]
fn the_rest_of_the_spell() {
    let trade = instant(
        "Trade",
        &[a_creature(), a_creature()],
        json!([
            {"gain_life": {"amount": 1}},
            {"destroy": {"together": [{"target": 0}, {"target": 1}]}},
            {"draw": {"count": 2}}
        ]),
    );
    let mut t = game([all(), vec![trade]].concat())
        .field(A, &["Bear"])
        .field(B, &["Cow"])
        .hand(A, &["Shell", "Dome", "Trade"])
        .start();
    let both = [t.target("Bear"), t.target("Cow")];
    t.cast_and_resolve(A, "Shell", &both[..1]);
    t.cast_and_resolve(A, "Dome", &both[..1]);
    t.cast(A, "Trade", &both);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.life(A), t.hand_size(A)), ("save_it", 21, 0));
    assert!(t.lives("Cow"), "both are destroyed together");
    choose(&mut t, "Shell");
    assert_eq!((t.life(A), t.hand_size(A)), (21, 2));
    assert!(t.lives("Bear") && !t.lives("Cow"));
}

/// Regeneration shields are used one after the other, each of them once.
#[test]
fn several_shields() {
    let mut t = bear_with(&["Mend", "Mend"], &["Shove", "Shove", "Shove"], &[]);
    for left in [true, true, false] {
        at(&mut t, "Shove", "Bear");
        assert!(t.has_priority());
        assert_eq!(t.lives("Bear"), left);
    }
}

/// A creature that phased out isn't destroyed and keeps what would save it.
#[test]
fn phased_out() {
    let hide = to_a_creature("Hide", json!([{"phase_out": {"what": {"target": 0}}}]));
    let mut t = game([all(), vec![hide]].concat())
        .field(A, &["Bear"])
        .hand(A, &["Shell", "Hide", "Wrath", "Shove"])
        .start();
    at(&mut t, "Shell", "Bear");
    at(&mut t, "Hide", "Bear");
    t.cast_and_resolve(A, "Wrath", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.lives("Bear") && t.lives("Shell"));
    at(&mut t, "Shove", "Bear");
    assert!(t.lives("Bear") && !t.lives("Shell"));
}
