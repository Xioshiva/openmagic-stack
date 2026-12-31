//! Splice, cipher, umbra armor, firebending, waterbend and expend.

use super::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn lands() -> Vec<Json> {
    vec![basic("Peak", "{R}"), basic("Brook", "{U}")]
}

fn basic(name: &str, mana: &str) -> Json {
    let ability = json!({"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": [mana]}}]}}});
    json!({"name": name, "types": ["land"], "abilities": [ability]})
}

/// An arcane spell that gains 1 life.
fn murmur() -> Json {
    with(
        instant("Murmur", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"subtypes": ["Arcane"]}),
    )
}

/// Deals 2 damage to any target, or is spliced onto arcane spells for {R}.
fn sparks() -> Json {
    let bolt = json!([{"damage": {"amount": 2, "to": {"target": 0}}}]);
    let splice = json!({"splice": {"cost": "{R}", "filter": {"subtype": "Arcane"}}});
    with(
        instant("Sparks", &[json!("any_target")], bolt),
        json!({"subtypes": ["Arcane"], "keywords": [splice]}),
    )
}

/// Submits the card with this name.
fn pick(t: &mut Table, name: &str) {
    let object = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let choice = t.options().iter().find(object).cloned();
    t.submit(choice.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}

/// Pays, passes and answers no more questions than those.
fn pay(t: &mut Table) {
    while t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}

fn untapped(t: &Table, name: &str) -> usize {
    let all = t.all_on_field(name);
    all.iter().filter(|id| !t.game.object(**id).unwrap().tapped).count()
}

// ---- Splice ----

/// Rule 702.47: the card is shown and stays in the hand, its cost is paid as
/// well, and the spell does what it says after its own text.
#[test]
fn splicing_a_card() {
    let mut cards = lands();
    cards.extend([murmur(), sparks()]);
    let mut t = game(cards).field(A, &["Peak"]).hand(A, &["Murmur", "Sparks"]).start();
    let id = t.in_hand(A, "Murmur");
    t.submit(Choice::Cast(id));
    assert_eq!(t.asked(), "splice");
    pick(&mut t, "Sparks");
    assert_eq!(t.asked(), "choose_target", "{:?}", t.kind());
    t.submit(Choice::Target(Target::Player(B)));
    pay(&mut t);
    assert_eq!((t.game.stack().len(), untapped(&t, "Peak")), (1, 0));
    assert!(t.holds(A, "Sparks"));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 18));
    assert!(t.in_graveyard(A, "Murmur") && t.holds(A, "Sparks"));
}

/// Nothing is asked if the cost can't be paid, if there is no target or if the
/// spell is not arcane.
#[test]
fn when_nothing_can_be_spliced() {
    let hush = instant("Hush", &[], json!([{"gain_life": {"amount": 1}}]));
    let snare = json!([{"destroy": {"target": 0}}]);
    let snare = with(
        instant("Snare", &[a_creature()], snare),
        json!({"keywords": [{"splice": {"cost": "{R}", "filter": {"subtype": "Arcane"}}}]}),
    );
    let mut cards = lands();
    cards.extend([murmur(), sparks(), hush, snare]);
    for (field, spell, other) in [
        (vec!["Brook"], "Murmur", "Sparks"),
        (vec!["Peak"], "Hush", "Sparks"),
        (vec!["Peak"], "Murmur", "Snare"),
    ] {
        let mut t = game(cards.clone()).field(A, &field).hand(A, &[spell, other]).start();
        t.cast(A, spell, &[]);
        assert_eq!(t.game.stack().len(), 1, "{spell} and {other}");
        assert!(t.holds(A, other));
    }
}

/// Several cards can be spliced, each once, and one can be left out.
#[test]
fn splicing_two_cards() {
    let mut cards = lands();
    cards.extend([murmur(), sparks()]);
    let mut t = game(cards)
        .field(A, &["Peak", "Peak", "Peak"])
        .hand(A, &["Murmur", "Sparks", "Sparks"])
        .start();
    let id = t.in_hand(A, "Murmur");
    t.submit(Choice::Cast(id));
    pick(&mut t, "Sparks");
    assert_eq!(t.asked(), "splice");
    assert_eq!(t.options().len(), 2, "{:?}", t.options());
    pick(&mut t, "Sparks");
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Target(Target::Player(A)));
    pay(&mut t);
    assert_eq!(untapped(&t, "Peak"), 1);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (19, 18));
    assert_eq!(t.hand_size(A), 2);
}

/// Rule 707.10: a copy of the spell has the spliced text and its targets.
#[test]
fn a_copy_has_the_spliced_text() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut cards = lands();
    cards.extend([murmur(), sparks(), echo]);
    let mut t = game(cards)
        .field(A, &["Peak"])
        .hand(A, &["Murmur", "Sparks", "Echo"])
        .start();
    let id = t.in_hand(A, "Murmur");
    t.submit(Choice::Cast(id));
    pick(&mut t, "Sparks");
    t.submit(Choice::Target(Target::Player(B)));
    pay(&mut t);
    let spell = t.game.stack()[0].id;
    t.cast_and_resolve(A, "Echo", &[Target::Object(spell)]);
    while !t.has_priority() {
        let first = t.options()[0].clone();
        t.submit(first);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 16));
}

/// A spell whose only target comes from the spliced text does nothing at all
/// if that target is gone (rule 608.2b).
#[test]
fn the_spliced_target_is_gone() {
    let blink = instant("Blink", &[a_creature()], json!([{"exile": {"target": 0}}]));
    let mut cards = lands();
    cards.extend([murmur(), sparks(), blink, creature("Bear", 2, 2)]);
    let mut t = game(cards)
        .field(A, &["Peak"])
        .field(B, &["Bear"])
        .hand(A, &["Murmur", "Sparks", "Blink"])
        .start();
    let bear = t.target("Bear");
    let id = t.in_hand(A, "Murmur");
    t.submit(Choice::Cast(id));
    pick(&mut t, "Sparks");
    t.submit(Choice::Target(bear));
    pay(&mut t);
    t.cast_and_resolve(A, "Blink", &[bear]);
    assert_eq!(t.life(A), 20);
    assert!(t.in_graveyard(A, "Murmur"));
}

// ---- Cipher ----

/// A sorcery that draws a card, with cipher.
fn secret() -> Json {
    card(
        "Secret",
        json!({"types": ["sorcery"], "keywords": ["cipher"], "spell": {"effects": [{"gain_life": {"amount": 1}}]}}),
    )
}

fn encoded() -> Table {
    let shove = instant("Shove", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let steal = json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]);
    let steal = instant("Steal", &[a_creature()], steal);
    let mut t = game(vec![secret(), creature("Bear", 2, 2), shove, steal])
        .field(A, &["Bear"])
        .hand(A, &["Secret", "Shove"])
        .hand(B, &["Steal"])
        .start();
    t.cast(A, "Secret", &[]);
    t.resolve();
    pick(&mut t, "Bear");
    assert!(t.in_exile("Secret"));
    t
}

/// Rule 702.99: the card is exiled encoded on a creature, and damage to a
/// player makes a copy that can be cast.
#[test]
fn encoding_a_creature() {
    let mut t = encoded();
    t.attack(&["Bear"]);
    t.until(|t| t.asked() == "may_cast");
    assert_eq!((t.life(A), t.life(B)), (21, 18));
    let first = t.options()[0].clone();
    t.submit(first);
    t.resolve_all();
    // The copy can't be encoded itself, and the card stays.
    assert_eq!(t.life(A), 22);
    assert!(t.in_exile("Secret"));
    let secrets = t.game.exile().iter().filter(|id| t.game.name(**id) == "Secret").count();
    assert_eq!(secrets, 1);
}

/// Nobody has to encode it, and then it goes to the graveyard.
#[test]
fn not_encoding() {
    let mut t = game(vec![secret(), creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Secret"])
        .start();
    t.cast(A, "Secret", &[]);
    t.resolve();
    t.submit(Choice::Done);
    assert!(t.in_graveyard(A, "Secret"));

    // Without a creature nothing is asked.
    let mut t = game(vec![secret()]).hand(A, &["Secret"]).start();
    t.cast_and_resolve(A, "Secret", &[]);
    assert!(t.in_graveyard(A, "Secret"));
}

/// The one who controls the creature may cast the copy, whoever owns the card.
#[test]
fn an_encoded_creature_that_was_stolen() {
    let mut t = encoded();
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Steal", &[bear]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Bear"]);
    t.until(|t| t.asked() == "may_cast");
    assert_eq!(t.player_to_act(), B);
    let first = t.options()[0].clone();
    t.submit(first);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (19, 21));
}

// ---- Umbra armor ----

fn armored(name: &str, more: &[&str]) -> Json {
    let mut keywords = vec!["umbra_armor"];
    keywords.extend(more);
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "keywords": keywords, "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    )
}

/// Rule 702.89: the Aura is destroyed instead, and the damage is gone.
#[test]
fn an_aura_is_destroyed_instead() {
    let shove = instant("Shove", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let burn = json!([{"damage": {"amount": 3, "to": {"target": 0}}}]);
    let burn = instant("Burn", &[json!("any_target")], burn);
    let wither = json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-9, -9]}]}}]);
    let wither = instant("Wither", &[a_creature()], wither);
    let cards = vec![shove, burn, wither, creature("Bear", 2, 2), armored("Shell", &[])];
    for (spell, saved) in [("Shove", true), ("Burn", true), ("Wither", false)] {
        let mut t = game(cards.clone())
            .field(A, &["Bear"])
            .hand(A, &["Shell", spell, "Shove"])
            .start();
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Shell", &[bear]);
        assert_eq!(t.pt("Bear"), (3, 3));
        t.cast_and_resolve(A, spell, &[bear]);
        assert_eq!(t.lives("Bear"), saved, "{spell}");
        assert!(t.in_graveyard(A, "Shell"), "{spell}");
        if saved {
            let o = t.object("Bear");
            assert_eq!((o.damage, o.tapped, t.pt("Bear")), (0, false, (2, 2)));
            t.cast_and_resolve(A, "Shove", &[bear]);
            assert!(!t.lives("Bear"));
        }
    }
}

/// An Aura that can't be destroyed saves the creature each time, and one Aura
/// of two is enough.
#[test]
fn more_umbra_armor() {
    let shove = instant("Shove", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let cards = vec![
        shove.clone(),
        creature("Bear", 2, 2),
        armored("Shell", &[]),
        armored("Dome", &["indestructible"]),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Bear"])
        .hand(A, &["Dome", "Shove", "Shove"])
        .start();
    let bear = t.target("Bear");
    for name in ["Dome", "Shove", "Shove"] {
        t.cast_and_resolve(A, name, &[bear]);
    }
    assert!(t.lives("Bear") && t.lives("Dome"));

    let mut t = game(cards)
        .field(A, &["Bear"])
        .hand(A, &["Shell", "Shell", "Shove"])
        .start();
    let bear = t.target("Bear");
    for name in ["Shell", "Shell", "Shove"] {
        t.cast_and_resolve(A, name, &[bear]);
    }
    // Which of the two is a choice.
    t.whatever();
    assert!(t.lives("Bear"));
    assert_eq!(t.all_on_field("Shell").len(), 1);
}

/// Everything is destroyed at once, the Aura too: the creature stays.
#[test]
fn an_aura_that_is_destroyed_with_it() {
    let end = instant("End", &[], json!([{"destroy": {"each": "any"}}]));
    let mut t = game(vec![end, creature("Bear", 2, 2), armored("Shell", &[])])
        .field(A, &["Bear"])
        .hand(A, &["Shell", "End"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Shell", &[bear]);
    t.cast_and_resolve(A, "End", &[]);
    assert!(t.lives("Bear") && !t.lives("Shell"));
}

// ---- Firebending ----

/// The mana of firebending stays until end of combat, and no longer.
#[test]
fn firebending_mana_lasts() {
    let sage = with(creature("Sage", 2, 2), json!({"keywords": [{"firebending": 2}]}));
    let glow = with(
        instant("Glow", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{1}{R}"}),
    );
    let watch = watcher("Watch", json!({"does": {"who": "you", "word": "firebends"}}));
    let mut t = game(vec![sage, glow, watch])
        .field(A, &["Sage", "Watch"])
        .hand(A, &["Glow", "Glow"])
        .start();
    t.attack(&["Sage"]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let red = |t: &Table| t.game.player(A).mana.total();
    assert_eq!(red(&t), 2);
    t.to(Step::CombatDamage);
    assert_eq!(red(&t), 2);
    t.cast_and_resolve(A, "Glow", &[]);
    assert_eq!((red(&t), t.life(A)), (0, 22));

    let mut t2 = t;
    t2.to(Step::PostcombatMain);
    assert!(!t2.castable("Glow"));
}

/// The part of it that was not spent is gone after combat.
#[test]
fn firebending_mana_is_lost() {
    let sage = with(creature("Sage", 2, 2), json!({"keywords": [{"firebending": 2}]}));
    let mut t = game(vec![sage]).field(A, &["Sage"]).start();
    t.attack(&["Sage"]);
    t.resolve_all();
    t.to(Step::EndCombat);
    let there = t.game.player(A).mana.total();
    t.to(Step::PostcombatMain);
    assert_eq!((there, t.game.player(A).mana.total()), (2, 0));
}

// ---- Waterbend ----

fn wave(cost: Json) -> Json {
    let ability = json!({"activated": {"cost": [cost], "do": {"effects": [{"gain_life": {"amount": 1}}]}}});
    card("Wave", json!({"types": ["enchantment"], "abilities": [ability]}))
}

/// Rule 701.67: artifacts and creatures are tapped for the generic part.
#[test]
fn waterbending() {
    let rock = card("Rock", json!({"types": ["artifact"]}));
    let mut cards = lands();
    cards.extend([rock, creature("Bear", 2, 2), wave(json!({"waterbend": "{2}{U}"}))]);
    for (field, can) in [
        (vec!["Wave", "Brook", "Rock", "Bear"], true),
        (vec!["Wave", "Brook", "Brook", "Peak"], true),
        (vec!["Wave", "Peak", "Rock", "Bear"], false),
        (vec!["Wave", "Brook", "Rock"], false),
        (vec!["Wave", "Rock", "Bear", "Bear"], false),
    ] {
        let mut t = game(cards.clone()).field(A, &field).start();
        assert_eq!(!t.activations("Wave").is_empty(), can, "{field:?}");
        if can {
            t.activate(A, "Wave", &[]);
            t.resolve_all();
            assert_eq!(t.life(A), 21);
            assert_eq!(untapped(&t, "Rock") + untapped(&t, "Bear") + untapped(&t, "Brook"), 0);
        }
    }
}

/// "Whenever you waterbend" is about paying the cost, with mana or not.
#[test]
fn whenever_you_waterbend() {
    let watch = watcher("Watch", json!({"does": {"who": "you", "word": "waterbends"}}));
    let mut cards = lands();
    cards.extend([creature("Bear", 2, 2), wave(json!({"waterbend": "{1}"})), watch]);
    for by in ["Bear", "Brook"] {
        let mut t = game(cards.clone()).field(A, &["Wave", "Watch", by]).start();
        t.activate(A, "Wave", &[]);
        t.resolve_all();
        assert_eq!(t.life(A), 22, "{by}");
    }
}

/// An additional cost of a spell, whose own cost still needs mana.
#[test]
fn waterbending_for_a_spell() {
    let flood = with(
        instant("Flood", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{1}{U}", "additional_costs": [{"waterbend": "{2}"}]}),
    );
    let mut cards = lands();
    cards.extend([creature("Bear", 2, 2), flood]);
    for (field, can) in [
        (vec!["Brook", "Brook", "Bear", "Bear"], true),
        (vec!["Brook", "Bear", "Bear", "Bear"], false),
        (vec!["Brook", "Brook", "Brook", "Bear"], true),
        (vec!["Brook", "Brook", "Brook", "Brook"], true),
        (vec!["Brook", "Brook", "Bear"], false),
    ] {
        let mut t = game(cards.clone()).field(A, &field).hand(A, &["Flood"]).start();
        assert_eq!(t.castable("Flood"), can, "{field:?}");
        if can {
            t.cast_and_resolve(A, "Flood", &[]);
            assert_eq!(untapped(&t, "Brook") + untapped(&t, "Bear"), 0, "{field:?}");
        }
    }
}

/// "Waterbend {X}": the player says how much.
#[test]
fn waterbending_for_x() {
    let tide = with(
        instant("Tide", &[], json!([{"gain_life": {"amount": "x"}}])),
        json!({"additional_costs": [{"waterbend": "{X}"}]}),
    );
    let mut t = game(vec![creature("Bear", 2, 2), tide])
        .field(A, &["Bear", "Bear", "Bear"])
        .hand(A, &["Tide"])
        .start();
    let id = t.in_hand(A, "Tide");
    t.submit(Choice::Cast(id));
    assert_eq!(t.asked(), "choose_x", "{:?}", t.kind());
    assert_eq!(t.options().len(), 4, "{:?}", t.options());
    t.submit(Choice::Number(2));
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(A), untapped(&t, "Bear")), (22, 1));
}

/// Ward asks the opponent, who can pay it with a creature.
#[test]
fn ward_by_waterbending() {
    let shove = instant("Shove", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let whale = with(
        creature("Whale", 5, 5),
        json!({"keywords": [{"ward": {"waterbend": "{1}"}}]}),
    );
    for (field, dies) in [(vec!["Bear"], true), (vec![], false)] {
        let mut t = game(vec![shove.clone(), whale.clone(), creature("Bear", 2, 2)])
            .field(A, &["Whale"])
            .field(B, &field)
            .hand(B, &["Shove"])
            .start();
        let whale = t.target("Whale");
        t.cast(B, "Shove", &[whale]);
        t.resolve();
        if dies {
            assert_eq!(t.player_to_act(), B);
            t.yes();
            pay(&mut t);
        }
        t.resolve_all();
        assert_eq!(t.lives("Whale"), !dies);
        assert_eq!(untapped(&t, "Bear"), 0);
    }
}

// ---- Expend ----

/// Rule 700.14: once a turn, as the fourth mana is spent on a spell.
#[test]
fn expending_mana() {
    let watch = watcher("Watch", json!({"does": {"who": "you", "word": "expends 4"}}));
    let chant = |name, cost| with(instant(name, &[], json!([])), json!({ "cost": cost }));
    let pump = json!({"activated": {"cost": [{"mana": "{4}"}], "do": {"effects": []}}});
    let pump = card("Pump", json!({"types": ["artifact"], "abilities": [pump]}));
    let mut cards = lands();
    cards.extend([watch, chant("Three", "{3}"), chant("Five", "{5}"), pump]);
    let mut t = game(cards)
        .field(A, &[vec!["Watch", "Pump"], vec!["Peak"; 14]].concat())
        .hand(A, &["Three", "Three", "Five"])
        .start();
    // Abilities do not count.
    t.activate(A, "Pump", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast(A, "Three", &[]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    t.cast(A, "Three", &[]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    assert_eq!(t.game.view(A).players[0].life, 21);
}

// ---- "If you do" ----

/// `done` asks whether the effect before changed anything.
#[test]
fn if_you_do() {
    let done = json!({"if": {"is": "done", "then": [{"gain_life": {"amount": 1}}]}});
    let act = |name: &str, effect: Json| instant(name, &[a_creature()], json!([effect, done.clone()]));
    let ring = card("Ring", json!({"types": ["artifact"], "subtypes": ["Equipment"]}));
    let cards = vec![
        creature("Bear", 2, 2),
        ring,
        act("Press", json!({"tap": {"target": 0}})),
        act("Wake", json!({"untap": {"target": 0}})),
        act("Turn", json!({"transform": {"target": 0}})),
        act("Drop", json!({"put_into_graveyard": {"target": 0}})),
        act(
            "Wear",
            json!({"attach": {"what": {"each": {"named": "Ring"}}, "to": {"target": 0}}}),
        ),
    ];
    let mut t = game(cards)
        .field(A, &["Bear", "Ring"])
        .hand(A, &["Press", "Press", "Wake", "Wake", "Turn", "Wear", "Wear", "Drop"])
        .start();
    let bear = t.target("Bear");
    let mut life = 20;
    for (name, does) in [
        ("Press", true),
        ("Press", false),
        ("Wake", true),
        ("Wake", false),
        ("Turn", false),
        ("Wear", true),
        ("Wear", false),
        ("Drop", true),
    ] {
        t.cast_and_resolve(A, name, &[bear]);
        life += i32::from(does);
        assert_eq!(t.life(A), life, "{name}");
    }
}
