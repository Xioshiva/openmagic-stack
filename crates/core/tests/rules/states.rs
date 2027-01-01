//! Abilities that trigger because something is true (rule 603.8), combat damage
//! by toughness, base power, and spells that can't target something.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn none_of(what: Json) -> Json {
    json!({"not": {"at_least": [{"count": what}, 1]}})
}
fn when(state: Json, effects: Json) -> Json {
    trigger(json!({ "state": state }), effects)
}
fn colored(c: Json, color: &str) -> Json {
    with(c, json!({"colors": [color]}))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn gives(affects: Json, gives: Json) -> Json {
    json!({"static": {"affects": affects, "gives": gives}})
}
fn legal(t: &mut Table, spell: &str, at: Target) -> bool {
    let id = t.in_hand(A, spell);
    t.give_priority(A);
    if !t.options().contains(&Choice::Cast(id)) {
        return false;
    }
    let mut game = t.game.clone();
    game.submit(&Choice::Cast(id)).unwrap();
    let d = game.decision().unwrap();
    assert!(matches!(d.kind, DecisionKind::ChooseTarget { .. }));
    d.options.contains(&Choice::Target(at))
}

/// It triggers once and not again while it is on the stack, and it does what
/// it does even if the state has changed until then.
#[test]
fn as_soon_as_it_is_true() {
    let artifacts = json!({"all": [{"type": "artifact"}, {"controller": "you"}]});
    let mut t = game(vec![
        with(
            creature("Golem", 5, 5),
            json!({"abilities": [when(none_of(artifacts), json!([{"sacrifice_objects": "this"}]))]}),
        ),
        with(mana_rock("Rock", "{C}"), json!({"keywords": ["flash"]})),
        instant(
            "Smash",
            &[json!({"permanent": {"type": "artifact"}})],
            json!([{"destroy": {"target": 0}}]),
        ),
    ])
    .field(A, &["Golem", "Rock"])
    .hand(A, &["Smash", "Rock"])
    .start();
    assert!(t.game.stack().is_empty());
    let rock = t.target("Rock");
    t.cast(A, "Smash", &[rock]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    // Somebody does something, and it does not trigger once more.
    t.cast(A, "Rock", &[]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(!t.lives("Golem") && t.lives("Rock"));
}

/// Once it has left the stack it triggers again if that is still true.
#[test]
fn again_and_again() {
    let body = json!({"triggered": {
        "when": {"state": {"at_least": [{"count": {"type": "creature"}}, 2]}},
        "do": {"effects": [{"gain_life": {"amount": 1}}, {"sacrifice_objects": "this"}]}}});
    let t = game(vec![
        with(creature("Eater", 1, 1), json!({ "abilities": [body] })),
        creature("Bear", 2, 2),
        instant("No", &[json!({"ability": "any"})], json!([{"counter": {"target": 0}}])),
    ]);
    let mut t = t.field(A, &["Eater", "Bear"]).hand(A, &["No"]).start();
    let first = t.game.stack().last().unwrap().id;
    t.cast(A, "No", &[Target::Object(first)]);
    t.resolve();
    let second = t.game.stack().last().unwrap().id;
    assert_ne!(first, second);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    assert!(!t.lives("Eater"));
}

/// Also when something else gives that ability, and no card in the game has
/// one of its own.
#[test]
fn a_state_ability_from_elsewhere() {
    let alone = when(none_of(json!({"type": "artifact"})), json!([{"exile": "this"}]));
    let charm = instant(
        "Charm",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_ability": alone}], "until": "forever"}}]),
    );
    let smash = instant(
        "Smash",
        &[json!({"permanent": {"type": "artifact"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![
        charm,
        smash,
        creature("Bat", 1, 1),
        creature("Cat", 1, 1),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bat", "Cat", "Rock"])
    .hand(A, &["Charm", "Smash"])
    .start();
    let (bat, rock) = (t.target("Bat"), t.target("Rock"));
    t.cast_and_resolve(A, "Charm", &[bat]);
    assert!(t.lives("Bat"));
    t.cast(A, "Smash", &[rock]);
    t.resolve_all();
    assert!(!t.lives("Bat") && t.lives("Cat"));
}

/// Life changes nothing that anybody can see on the battlefield, and the
/// intervening "if" is checked as always.
#[test]
fn a_life_total() {
    let state = json!({"at_least": [{"life_of": "you"}, 25]});
    let ability = json!({"triggered": {
        "when": {"state": state},
        "if": {"matches": ["this", {"type": "enchantment"}]},
        "do": {"effects": [{"modify": {"what": "this", "until": "forever", "gives": [{"set_types": ["creature"]}, {"set_pt": [4, 4]}]}}]}}});
    let mut t = game(vec![
        enchantment("Shrine", json!([ability])),
        instant("Drink", &[], json!([{"gain_life": {"amount": 5}}])),
    ])
    .field(A, &["Shrine"])
    .hand(A, &["Drink"])
    .start();
    t.cast(A, "Drink", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.now("Shrine").is_creature() && t.game.stack().is_empty());
}

/// Rule 510.1a, "assigns combat damage equal to its toughness rather than its
/// power", and "assigns no combat damage".
#[test]
fn damage_by_toughness() {
    let doran = enchantment(
        "Doran",
        json!([
            gives(
                json!({"all": [{"type": "creature"}, {"controller": "you"}]}),
                json!([{"rule": "damage_by_toughness"}])
            ),
            gives(json!({"subtype": "Pacifist"}), json!([{"rule": "no_combat_damage"}])),
        ]),
    );
    let mut t = game(vec![
        doran,
        creature("Wall", 0, 5),
        with(creature("Monk", 4, 4), json!({"subtypes": ["Pacifist"]})),
        creature("Ogre", 6, 1),
    ])
    .field(A, &["Doran", "Wall", "Monk", "Ogre"])
    .start();
    t.attack(&["Wall", "Monk", "Ogre"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20 - 5 - 1);
    assert_eq!(t.pt("Wall"), (0, 5));
}

/// "Crews Vehicles using its toughness rather than its power."
#[test]
fn crewing_by_toughness() {
    let ox = with(
        creature("Ox", 0, 6),
        json!({"abilities": [gives(json!("this"), json!([{"rule": "crews_by_toughness"}]))]}),
    );
    let cart = card(
        "Cart",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 4, "toughness": 4, "keywords": [{"crew": 5}]}),
    );
    for (crew, able) in [("Ox", true), ("Wall", false)] {
        let cards = vec![ox.clone(), cart.clone(), creature("Wall", 0, 6)];
        let mut t = game(cards).field(A, &[crew, "Cart"]).start();
        t.give_priority(A);
        assert_eq!(t.activations("Cart").len(), usize::from(able), "{crew}");
    }
}

/// Rule 208.4b: counters and "+1/+1" change the power, not the base power.
#[test]
fn base_power() {
    let count = |f: Json| json!([{"gain_life": {"amount": {"count": f}}}]);
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Elf", 1, 1),
        creature("Wall", 0, 5),
        instant(
            "Grow",
            &[a_creature()],
            json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
        ),
        instant(
            "Shape",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"set_pt": [3, 3]}, {"add_pt": [-1, 0]}]}}]),
        ),
        instant("Strong", &[], count(json!("more_than_base_power"))),
        instant("Tough", &[], count(json!("more_toughness_than_power"))),
        instant(
            "Threes",
            &[],
            count(json!({"all": [{"base_power": 3}, {"base_toughness": 3}]})),
        ),
        instant(
            "Sum",
            &[],
            json!([{"gain_life": {"amount": {"base_power_of": {"each": {"type": "creature"}}}}}]),
        ),
    ])
    .field(A, &["Bear", "Elf", "Wall"])
    .hand(A, &["Grow", "Shape", "Strong", "Tough", "Threes", "Sum"])
    .start();
    let (bear, elf) = (t.target("Bear"), t.target("Elf"));
    t.cast_and_resolve(A, "Grow", &[elf]);
    t.cast_and_resolve(A, "Shape", &[bear]);
    assert_eq!((t.pt("Bear"), t.pt("Elf")), ((2, 3), (2, 2)));
    for (spell, gained) in [("Strong", 1), ("Tough", 2), ("Threes", 1), ("Sum", 4)] {
        let before = t.life(A);
        t.cast_and_resolve(A, spell, &[]);
        assert_eq!(t.life(A) - before, gained, "{spell}");
    }
}

/// "Can't be the target of black spells", "... of abilities from artifact
/// sources", "... of spells or abilities your opponents control".
#[test]
fn some_spells_cannot_target_it() {
    let ban = |f: Json| json!([gives(json!("this"), json!([{ "cant_be_target_of": f }]))]);
    let hit = json!([{"damage": {"amount": 1, "to": {"target": 0}}}]);
    let ping = json!([{"activated": {"cost": ["tap"], "do": {"targets": [{"what": a_creature()}], "effects": hit}}}]);
    let cards = vec![
        with(
            creature("Knight", 3, 3),
            json!({"abilities": ban(json!({"only": "spells", "from": {"color": "B"}}))}),
        ),
        with(
            creature("Ooze", 3, 3),
            json!({"abilities": ban(json!({"only": "abilities", "from": {"type": "artifact"}}))}),
        ),
        with(
            creature("Elk", 3, 3),
            json!({"abilities": ban(json!({"by": "opponent"}))}),
        ),
        creature("Bear", 3, 3),
        colored(instant("Dark", &[a_creature()], hit.clone()), "B"),
        colored(instant("Hot", &[a_creature()], hit.clone()), "R"),
        card("Wand", json!({"types": ["artifact"], "abilities": ping})),
        colored(with(creature("Witch", 1, 1), json!({ "abilities": ping })), "B"),
    ];
    let mut t = game(cards)
        .field(A, &["Wand", "Witch", "Bear"])
        .field(B, &["Knight", "Ooze", "Elk"])
        .hand(A, &["Dark", "Hot"])
        .start();
    let mut seen = vec![];
    for name in ["Knight", "Ooze", "Elk", "Bear"] {
        let at = t.target(name);
        seen.push((name, legal(&mut t, "Dark", at), legal(&mut t, "Hot", at)));
    }
    let spells = [
        ("Knight", false, true),
        ("Ooze", true, true),
        ("Elk", false, false),
        ("Bear", true, true),
    ];
    assert_eq!(seen, spells);
    let mut seen = vec![];
    for tool in ["Wand", "Witch"] {
        let c = t.activations(tool)[0].clone();
        let mut game = t.game.clone();
        game.submit(&c).unwrap();
        let options = &game.decision().unwrap().options;
        seen.push(["Knight", "Ooze", "Elk", "Bear"].map(|n| options.contains(&Choice::Target(t.target(n)))));
    }
    assert_eq!(seen, [[true, false, false, true], [true, true, false, true]]);
}

/// The effect is also about creatures that come later in the turn, and a spell
/// that already has such a target does nothing to it (rule 608.2b).
#[test]
fn it_is_no_target_any_more() {
    let veil = instant(
        "Veil",
        &[],
        json!([{"modify": {"what": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}},
            "gives": [{"cant_be_target_of": {"only": "spells", "by": "opponent"}}]}}]),
    );
    let mut t = game(vec![
        veil,
        creature("Bear", 2, 2),
        with(creature("Cat", 1, 1), json!({"keywords": ["flash"]})),
        instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Kill", "Kill"])
    .hand(B, &["Veil", "Cat"])
    .start();
    let bear = t.target("Bear");
    t.cast(A, "Kill", &[bear]);
    t.cast(B, "Veil", &[]);
    t.resolve_all();
    assert!(t.lives("Bear"));
    t.cast_and_resolve(B, "Cat", &[]);
    t.give_priority(A);
    let kill = t.in_hand(A, "Kill");
    assert!(!t.options().contains(&Choice::Cast(kill)));
}

/// "Cards in graveyards can't be the targets of spells or abilities."
#[test]
fn cards_that_nobody_can_target() {
    let seal = enchantment(
        "Seal",
        json!([{"rules_for": {"who": "each_player", "rules": [{"cant_target": {"in_zone": "graveyard"}}]}}]),
    );
    let dig = instant(
        "Dig",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    for sealed in [false, true] {
        let cards = vec![
            seal.clone(),
            dig.clone(),
            creature("Bear", 2, 2),
            instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        ];
        let field: &[&str] = if sealed { &["Seal", "Bear"] } else { &["Bear"] };
        let mut t = game(cards).field(A, field).hand(A, &["Kill", "Dig"]).start();
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Kill", &[bear]);
        let dig = t.in_hand(A, "Dig");
        assert_eq!(t.options().contains(&Choice::Cast(dig)), !sealed);
    }
}
