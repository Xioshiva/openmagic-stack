//! Names that a player chooses (rule 201.4) for cards with several names, face-down
//! spells and abilities in other zones, and names that were chosen before.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn half(name: &str) -> Json {
    instant(name, &[], json!([{"gain_life": {"amount": 1}}]))
}
fn split() -> Json {
    json!({"name": "Left // Right", "layout": "split", "faces": [half("Left"), half("Right")]})
}
fn free(name: &str) -> Json {
    with(creature(name, 2, 2), json!({"cost": "{0}"}))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// "As this enters, choose a card name. Spells with the chosen name can't be
/// cast, and lands with that name can't be played."
fn chamber() -> Json {
    let rules = json!([{"cant_cast": {"what": {"chosen": "name"}}},
        {"cant_play": {"all": [{"type": "land"}, {"chosen": "name"}]}}]);
    let ban = json!({"rules_for": {"who": "each_player", "rules": rules}});
    with(
        enchantment(
            "Chamber",
            json!([{"as_enters": [{"choose": {"what": {"name": "any"}}}]}, ban]),
        ),
        json!({"cost": "{0}"}),
    )
}
/// "Choose a card name. Target player reveals their hand and discards all cards
/// with that name."
fn therapy() -> Json {
    let hand = json!({"cards_in": {"zone": "hand", "who": {"target": 0}}});
    instant(
        "Therapy",
        &[json!({"player": "any"})],
        json!([
            {"choose": {"what": {"name": "any"}}},
            {"reveal": hand},
            {"discard_cards": {"among": {"those": "last", "what": {"chosen": "name"}}}}
        ]),
    )
}
fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
/// The faces that the player could cast now.
fn castable(t: &Table, name: &str) -> Vec<String> {
    let mut all: Vec<String> = t.ways(name).into_iter().map(|w| w.0).collect();
    all.sort();
    all.dedup();
    all
}

/// Rules 201.4b and 709.4: only one half can be named, and in every zone other
/// than the stack the card has both names.
#[test]
fn half_of_a_split_card() {
    let mut t = game(vec![split(), therapy(), free("Bear")])
        .hand(A, &["Therapy"])
        .hand(B, &["Left // Right", "Bear"])
        .start();
    t.cast(A, "Therapy", &[Target::Player(B)]);
    t.resolve();
    let words = |w: &str| t.options().contains(&Choice::Word(w.into()));
    assert!(words("Left") && words("Right") && !words("Left // Right"));
    word(&mut t, "Right");
    assert_eq!((t.hand_size(B), t.holds(B, "Bear")), (1, true));
}

/// Rule 709.3a: only the half that is cast is looked at, so the other half can
/// still be cast.
#[test]
fn the_other_half() {
    let mut t = game(vec![split(), chamber()])
        .hand(A, &["Chamber", "Left // Right"])
        .start();
    assert_eq!(castable(&t, "Left // Right").len(), 2);
    t.cast(A, "Chamber", &[]);
    t.resolve();
    word(&mut t, "Left");
    assert_eq!(castable(&t, "Left // Right"), ["Right"]);
}

/// Rule 201.4b with "choose the name of a nonland card revealed this way": one of
/// the two names of a split card, and that one counts.
#[test]
#[ignore = "engine: it offers \"Left // Right\" as one name, and then nothing has it"]
fn a_name_from_a_revealed_hand() {
    let hand = json!({"cards_in": {"zone": "hand", "who": "each_opponent"}});
    let revealed = json!({"name_of": {"among": {"those": "last", "what": {"not": {"type": "land"}}}}});
    let ban = json!({"rules_for": {"who": "each_opponent", "rules": [{"cant_cast": {"what": {"chosen": "name"}}}]}});
    let judge = with(
        creature("Judge", 5, 5),
        json!({"cost": "{0}", "abilities": [{"as_enters": [{"reveal": hand}, {"choose": {"what": revealed}}]}, ban]}),
    );
    let field = card("Field", json!({"types": ["land"]}));
    let mut t = game(vec![split(), judge, field, free("Bear")])
        .hand(A, &["Judge"])
        .hand(B, &["Left // Right", "Bear", "Bear", "Field"])
        .start();
    t.cast(A, "Judge", &[]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    let mut words: Vec<String> = t.options().iter().map(|c| format!("{c:?}")).collect();
    words.sort();
    assert_eq!(words, ["Word(\"Bear\")", "Word(\"Left\")", "Word(\"Right\")"]);
    word(&mut t, "Left");
    t.give_priority(B);
    assert_eq!(castable(&t, "Left // Right"), ["Right"]);
}

/// Rule 708.4: a face-down spell has no name, so it isn't the one that can't be cast.
#[test]
fn face_down_it_has_no_name() {
    let spy = with(
        creature("Spy", 4, 4),
        json!({"keywords": [{"morph": "{0}"}], "cost": "{0}"}),
    );
    let mut t = game(vec![spy, chamber(), mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Chamber", "Spy"])
        .start();
    assert_eq!(t.ways("Spy").len(), 2);
    t.cast(A, "Chamber", &[]);
    t.resolve();
    word(&mut t, "Spy");
    assert_eq!(t.ways("Spy").len(), 1);
    t.cast_by(A, "Spy", "morph");
    t.resolve();
    let hidden = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
    assert_eq!(t.game.battlefield().iter().filter(hidden).count(), 1);
}

/// Rule 201.4d: the back of a double-faced card has its own name. A spell with
/// a land on its back: each of the two can be forbidden without the other.
#[test]
fn a_land_on_the_back() {
    let path = with(
        half("Hunt"),
        json!({"layout": "modal", "faces": [{"name": "Path", "types": ["land"], "cost": null}]}),
    );
    let lands = |t: &Table| {
        let is = |c: &&Choice| matches!(c, Choice::PlayLandAs { .. } | Choice::PlayLand(_));
        t.options().iter().filter(is).count()
    };
    for (name, casts, plays) in [("Hunt", 0, 1), ("Path", 1, 0)] {
        let mut t = game(vec![path.clone(), chamber()])
            .hand(A, &["Chamber", "Hunt"])
            .start();
        t.cast(A, "Chamber", &[]);
        t.resolve();
        word(&mut t, name);
        assert_eq!((t.ways("Hunt").len(), lands(&t)), (casts, plays), "{name}");
    }
}

/// "Activated abilities of sources with the chosen name cost {2} more" and
/// "can't be activated unless they're mana abilities": in every zone.
#[test]
fn abilities_in_other_zones() {
    let choose = json!({"as_enters": [{"choose": {"what": {"name": "any"}}}]});
    let more = json!({"change_cost": {"abilities": {"chosen": "name"}, "who": "any", "except_mana": true, "by": 2, "from": ["hand", "graveyard", "battlefield"]}});
    let never = json!({"rules_for": {"who": "each_player", "rules": [{"cant_activate": {"what": {"chosen": "name"}, "cards": true}}]}});
    let keeper = with(enchantment("Keeper", json!([choose, more])), json!({"cost": "{0}"}));
    let glass = with(enchantment("Glass", json!([choose, never])), json!({"cost": "{0}"}));
    let elf = with(
        creature("Elf", 1, 1),
        json!({"cost": "{9}", "keywords": [{"cycling": "{0}"}],
            "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    for (name, rocks, possible) in [("Keeper", 1, false), ("Keeper", 2, true), ("Glass", 2, false)] {
        let mut t = game(vec![
            keeper.clone(),
            glass.clone(),
            elf.clone(),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, &["Rock"; 2][..rocks])
        .hand(A, &[name, "Elf"])
        .start();
        let cycles = |t: &Table| !t.activations_of(t.in_hand(A, "Elf")).is_empty();
        assert!(cycles(&t));
        t.cast(A, name, &[]);
        t.resolve();
        word(&mut t, "Elf");
        assert_eq!(cycles(&t), possible, "{name} with {rocks}");
    }
    // Mana abilities still work.
    let mut t = game(vec![glass, elf]).field(A, &["Elf"]).hand(A, &["Glass"]).start();
    t.cast(A, "Glass", &[]);
    t.resolve();
    word(&mut t, "Elf");
    let taps = |c: &Choice| matches!(c, Choice::TapForMana { .. });
    assert!(t.options().iter().any(taps));
}

/// "With a name chosen for this": it knows all of its own names, another one of
/// the same kind only the ones of its own, and a new object none.
#[test]
fn names_that_add_up() {
    let upkeep = json!({"step_begins": {"step": "upkeep"}});
    let choose = json!([{"choose": {"what": {"name": {"type": "creature"}}, "adds": true}}]);
    let list = enchantment(
        "List",
        json!([
            trigger(upkeep, choose),
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "name"}]}, "gives": [{"add_pt": [1, 1]}]}}
        ]),
    );
    let blink = instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![list, blink, free("Bear"), free("Wolf")])
        .field(A, &["List", "Bear", "Wolf"])
        .hand(A, &["Blink"])
        .start();
    let next = |t: &mut Table, turn: u32, name: &str| {
        t.go_to_turn(turn, Step::Upkeep);
        t.until(|t| t.asked() == "choose");
        word(t, name);
    };
    next(&mut t, 3, "Bear");
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((3, 3), (2, 2)));
    next(&mut t, 5, "Wolf");
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((3, 3), (3, 3)));
    // The same name twice counts once.
    next(&mut t, 7, "Bear");
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((3, 3), (3, 3)));
    let list = t.target("List");
    t.cast_and_resolve(A, "Blink", &[list]);
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((2, 2), (2, 2)));
}
