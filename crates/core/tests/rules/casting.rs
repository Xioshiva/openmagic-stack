//! Casting, activating and resolving.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}

fn fizzled(t: &Table) -> bool {
    t.log.iter().any(|e| matches!(e, Event::DidNotResolve { .. }))
}

/// C1, rule 608.2b: with every target illegal nothing of the spell happens.
#[test]
fn spell_without_legal_targets_does_nothing() {
    let sting = instant(
        "Sting",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}, {"gain_life": {"amount": 5}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), sting, kill()])
        .field(B, &["Bear"])
        .hand(A, &["Sting"])
        .hand(B, &["Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Sting", &[bear]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert!(fizzled(&t));
    assert_eq!(t.life(A), 20);
    assert!(t.in_graveyard(A, "Sting"));
}

/// C2, rule 608.2b: with one of two targets illegal the rest still happens.
#[test]
fn spell_with_one_legal_target_affects_only_that_one() {
    let fork = instant(
        "Fork",
        &[a_creature(), a_creature()],
        json!([
            {"damage": {"amount": 1, "to": {"target": 0}}},
            {"damage": {"amount": 1, "to": {"target": 1}}},
            {"gain_life": {"amount": 5}}
        ]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ogre", 3, 3), fork, kill()])
        .field(B, &["Bear", "Ogre"])
        .hand(A, &["Fork"])
        .hand(B, &["Kill"])
        .start();
    let (bear, ogre) = (t.target("Bear"), t.target("Ogre"));
    t.cast(A, "Fork", &[bear, ogre]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert!(!fizzled(&t));
    assert_eq!(t.object("Ogre").damage, 1);
    assert_eq!(t.life(A), 25);
    let hits = t.log.iter().filter(|e| matches!(e, Event::Damage { .. })).count();
    assert_eq!(hits, 1);
}

/// C3, rules 400.7 and 608.2b: a permanent that left and came back is a new
/// object, so the spell has lost its target.
#[test]
fn returned_permanent_is_not_the_old_target() {
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), blink, kill()])
        .field(B, &["Bear"])
        .hand(A, &["Kill"])
        .hand(B, &["Blink"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Kill", &[bear]);
    t.cast(B, "Blink", &[bear]);
    t.resolve_all();
    assert!(fizzled(&t));
    assert_ne!(t.target("Bear"), bear);
}

/// C4, rule 118.7a: a generic reduction never touches the coloured part.
#[test]
fn reduction_leaves_coloured_mana() {
    let helper = card(
        "Helper",
        json!({"types": ["artifact"], "abilities": [{"change_cost": {"spells": "any", "by": -3}}]}),
    );
    let ogre = with(creature("Ogre", 3, 3), json!({"cost": "{2}{R}"}));
    let start = |rock: &'static str| {
        game(vec![
            helper.clone(),
            ogre.clone(),
            mana_rock("Red Rock", "{R}"),
            mana_rock("Grey Rock", "{C}"),
        ])
        .field(A, &["Helper", rock])
        .hand(A, &["Ogre"])
        .start()
    };
    let mut t = start("Red Rock");
    t.cast_and_resolve(A, "Ogre", &[]);
    assert!(t.lives("Ogre"));
    assert!(t.object("Red Rock").tapped);

    let t = start("Grey Rock");
    assert!(!t.options().iter().any(|c| matches!(c, Choice::Cast(_))));
}

/// C6, rules 113.7a and 608.2h: an ability exists apart from its source and
/// uses what the source last looked like.
#[test]
fn ability_outlives_its_source() {
    let slinger = with(
        creature("Slinger", 3, 3),
        json!({"abilities": [{"activated": {"cost": [], "do": {
            "targets": [{"what": "any_target"}],
            "effects": [{"damage": {"amount": {"power_of": "this"}, "to": {"target": 0}}}]
        }}}]}),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 1]}]}}]),
    );
    let mut t = game(vec![slinger, grow, kill()])
        .field(A, &["Slinger"])
        .hand(A, &["Grow"])
        .hand(B, &["Kill"])
        .start();
    let slinger = t.target("Slinger");
    t.cast_and_resolve(A, "Grow", &[slinger]);
    t.activate(A, "Slinger", &[Target::Player(B)]);
    t.cast(B, "Kill", &[slinger]);
    t.resolve();
    assert!(!t.lives("Slinger"));
    t.resolve_all();
    assert_eq!(t.life(B), 16);
}

/// C7, rule 734.1: an unfinished spell can be taken back completely.
#[test]
fn unfinished_spell_is_reversed() {
    let blast = with(
        instant(
            "Blast",
            &[json!("any_target")],
            json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
        ),
        json!({"cost": "{R}{R}"}),
    );
    let mut t = game(vec![
        blast,
        mana_rock("Red Rock", "{R}"),
        mana_rock("Other Rock", "{R}"),
    ])
    .field(A, &["Red Rock", "Other Rock"])
    .hand(A, &["Blast"])
    .start();
    let before = (t.game.decision().cloned(), t.game.player(A).clone());
    let blast = t.game.player(A).hand[0];
    t.submit(Choice::Cast(blast));
    t.submit(Choice::Target(Target::Player(B)));
    let rock = t.options().iter().find(|c| matches!(c, Choice::TapForMana { .. }));
    t.submit(rock.expect("paying by hand is possible").clone());
    assert_eq!(t.game.player(A).mana.total(), 1);
    t.game.take_back().unwrap();
    assert_eq!((t.game.decision().cloned(), t.game.player(A).clone()), before);
    assert!(t.game.stack().is_empty());
    assert!(!t.object("Red Rock").tapped && !t.object("Other Rock").tapped);
}

/// C8, rule 605.1a: an ability that also draws a card is no mana ability.
#[test]
fn mana_and_a_card_uses_the_stack() {
    let egg = card(
        "Egg",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "do": {
            "effects": [{"add_mana": {"mana": ["{G}"]}}, {"draw": {}}]
        }}}]}),
    );
    let mut t = game(vec![egg]).field(A, &["Egg"]).start();
    let hand = t.hand_size(A);
    t.activate(A, "Egg", &[]);
    assert_eq!(t.game.stack().len(), 1);
    assert_eq!((t.game.player(A).mana.total(), t.hand_size(A)), (0, hand));
    t.resolve();
    assert_eq!((t.game.player(A).mana.total(), t.hand_size(A)), (1, hand + 1));
}

/// C9, rule 302.6: a creature that came this turn cannot pay {T} without haste.
#[test]
fn summoning_sick_creature_cannot_tap_for_a_cost() {
    let ability = json!([
        {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
    ]);
    let slow = with(creature("Slow", 1, 1), json!({ "abilities": ability }));
    let fast = with(
        creature("Fast", 1, 1),
        json!({"abilities": ability, "keywords": ["haste"]}),
    );
    let mut t = game(vec![slow, fast]).hand(A, &["Slow", "Fast"]).start();
    t.cast_and_resolve(A, "Slow", &[]);
    t.cast_and_resolve(A, "Fast", &[]);
    assert_eq!(t.activations("Slow"), []);
    assert_eq!(t.activations("Fast").len(), 1);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.activations("Slow").len(), 1);
}

/// Casts everything in hand without paying.
fn gift() -> Json {
    card(
        "Gift",
        json!({"types": ["sorcery"], "spell": {"effects": [
            {"cast": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": "any"}}}}
        ]}}),
    )
}

fn any_target() -> Json {
    json!("any_target")
}

/// C5, rule 107.3b: X is 0 when a spell is cast without paying its mana cost.
#[test]
fn x_is_zero_when_cast_for_free() {
    let blast = with(
        instant(
            "Blast",
            &[any_target()],
            json!([{"damage": {"amount": "x", "to": {"target": 0}}}]),
        ),
        json!({"cost": "{X}{R}"}),
    );
    let mut t = game(vec![gift(), blast, mana_rock("Rock", "{R}")])
        .field(A, &["Rock"; 5])
        .hand(A, &["Gift", "Blast"])
        .start();
    t.cast(A, "Gift", &[]);
    t.resolve();
    assert!(matches!(t.kind(), DecisionKind::MayCast { free: true, .. }));
    t.submit(t.options()[0].clone());
    assert!(matches!(t.kind(), DecisionKind::ChooseTarget { .. }), "it asked for X");
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(t.game.view(A).stack.last().unwrap().x, 0);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    assert!(t.in_graveyard(A, "Blast") && t.in_graveyard(A, "Gift"));
}

/// Rule 608.2g: spells cast while another resolves wait on the stack until it
/// is done, and timing rules do not matter.
#[test]
fn casting_during_a_resolution() {
    let bolt = instant(
        "Bolt",
        &[any_target()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    let bolt = with(bolt, json!({"cost": "{R}"}));
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{1}{G}"}));
    let mut t = game(vec![gift(), bolt, bear])
        .hand(A, &["Gift", "Bolt", "Bear", "Pebble"])
        .start();
    t.cast(A, "Gift", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(t.life(B), 20);
    assert!(matches!(t.kind(), DecisionKind::MayCast { .. }));
    t.submit(t.options()[0].clone());
    // The land cannot be cast, so nobody asks about it.
    assert_eq!((t.kind(), t.game.stack().len()), (&DecisionKind::Priority, 2));
    t.resolve();
    assert!(t.lives("Bear") && t.life(B) == 20);
    t.resolve();
    assert_eq!(t.life(B), 17);
}

/// "Exile the top two cards. You may play them this turn."
#[test]
fn playing_cards_from_exile() {
    let spark = with(
        instant("Spark", &[], json!([{"damage": {"amount": 1, "to": "each_opponent"}}])),
        json!({"cost": "{R}"}),
    );
    let impulse = |until: &str| {
        card(
            "Impulse",
            json!({"types": ["sorcery"], "spell": {"effects": [
                {"exile": {"top_cards": {"count": 2}}},
                {"may_play": {"what": "last", "until": until}}
            ]}}),
        )
    };
    let start = |until: &str| {
        let mut t = game(vec![spark.clone(), impulse(until), mana_rock("Rock", "{R}")])
            .field(A, &["Rock"])
            .hand(A, &["Impulse"])
            .on_top(A, &["Spark", "Pebble"])
            .start();
        t.cast_and_resolve(A, "Impulse", &[]);
        t
    };
    let exiled = |t: &Table, name: &str| *t.game.exile().iter().find(|i| t.game.name(**i) == name).unwrap();

    let mut t = start("end_of_turn");
    let (spark, land) = (exiled(&t, "Spark"), exiled(&t, "Pebble"));
    t.submit(Choice::PlayLand(land));
    assert_eq!(t.game.player(A).lands_played, 1);
    t.submit(Choice::Cast(spark));
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{R}".into(),
            life: 0
        }
    );
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(B), 19);

    // The permission ends with the turn, or later if the card says so.
    for (until, turn, usable) in [
        ("end_of_turn", 2, false),
        ("end_of_your_next_turn", 3, true),
        ("end_of_your_next_turn", 5, false),
        ("your_next_turn", 3, false),
    ] {
        let mut t = start(until);
        let spark = exiled(&t, "Spark");
        t.go_to_turn(turn, Step::Upkeep);
        if t.player_to_act() != A {
            t.pass();
        }
        assert_eq!(
            t.options().contains(&Choice::Cast(spark)),
            usable,
            "{until}, turn {turn}"
        );
    }
}

fn counts_spells() -> Json {
    card(
        "Tally",
        json!({"types": ["enchantment"], "abilities": [
            trigger(json!({"casts_spell": {"who": "you", "what": "any"}}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    )
}

/// Rule 707.10: a copy has the same choices, new targets if its controller
/// wants, and was never cast.
#[test]
fn copying_a_spell() {
    let bolt = instant(
        "Bolt",
        &[any_target()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![bolt, echo, counts_spells(), creature("Bear", 2, 2)])
        .field(A, &["Tally"])
        .field(B, &["Bear"])
        .hand(A, &["Bolt", "Echo"])
        .start();
    t.cast(A, "Bolt", &[Target::Player(B)]);
    let original = t.game.stack()[0].id;
    // Let the Tally trigger resolve first.
    t.resolve();
    t.cast(A, "Echo", &[Target::Object(original)]);
    t.resolve();
    assert_eq!(t.life(A), 22);
    t.resolve();
    assert!(matches!(t.kind(), DecisionKind::NewTarget { .. }));
    assert_eq!(t.options()[0], Choice::Target(Target::Player(B)));
    t.submit(Choice::Target(t.target("Bear")));
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert!(!t.lives("Bear"));
    assert_eq!((t.life(A), t.life(B)), (22, 17));
    assert_eq!(t.game.player(A).graveyard.len(), 2, "the copy is gone");
}

/// Rule 707.10f: a copy of a permanent spell becomes a token.
#[test]
fn copying_a_creature_spell() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![echo, creature("Bear", 2, 2)])
        .hand(A, &["Bear", "Echo"])
        .start();
    t.cast(A, "Bear", &[]);
    let bear = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "Echo", &[bear]);
    let bears = t.all_on_field("Bear");
    let tokens = bears.iter().filter(|b| t.game.object(**b).unwrap().token).count();
    assert_eq!((bears.len(), tokens), (2, 1));
}

/// Rule 115.7: only legal targets are offered, and keeping the old one is allowed.
#[test]
fn choosing_new_targets() {
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let bend = instant(
        "Bend",
        &[json!({"spell": "any"})],
        json!([{"new_targets": {"target": 0}}]),
    );
    let mut t = game(vec![kill, bend, creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .field(A, &["Bear"])
        .field(B, &["Wolf"])
        .hand(A, &["Kill"])
        .hand(B, &["Bend"])
        .start();
    t.cast(A, "Kill", &[t.target("Wolf")]);
    let kill = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Bend", &[kill]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    assert_eq!(
        t.options(),
        [Choice::Target(t.target("Wolf")), Choice::Target(t.target("Bear"))]
    );
    t.submit(Choice::Target(t.target("Bear")));
    t.resolve_all();
    assert!(!t.lives("Bear") && t.lives("Wolf"));
}

/// Rule 115.7: "target opponent" still means an opponent of the player who
/// cast the spell, whoever chooses the new target.
#[test]
fn new_targets_must_fit_the_spells_controller() {
    let drain = instant(
        "Drain",
        &[json!({"player": "opponent"})],
        json!([{"lose_life": {"who": {"target": 0}, "amount": 2}}]),
    );
    let bend = instant(
        "Bend",
        &[json!({"spell": "any"})],
        json!([{"new_targets": {"target": 0}}]),
    );
    let mut t = game(vec![drain, bend])
        .players(3)
        .hand(A, &["Drain"])
        .hand(B, &["Bend"])
        .start();
    t.cast(A, "Drain", &[Target::Player(B)]);
    let drain = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Bend", &[drain]);
    t.resolve();
    assert_eq!(t.options(), [B, C].map(|p| Choice::Target(Target::Player(p))));
    t.submit(Choice::Target(Target::Player(C)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20, 20, 18));
}

/// Rule 118.6a: a card without a mana cost can only be cast for free.
#[test]
fn a_card_without_a_mana_cost() {
    let relic = json!({"name": "Relic", "types": ["artifact"], "colors": []});
    let mut t = game(vec![gift(), relic]).hand(A, &["Relic", "Gift"]).start();
    let casts = t.options().iter().filter(|c| matches!(c, Choice::Cast(_))).count();
    assert_eq!(casts, 1, "only the Gift");
    t.cast(A, "Gift", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(t.lives("Relic"));
}

/// Rule 601.2c: many targets are found, or not found, without trying every
/// order in which they could be chosen.
#[test]
fn many_targets_at_once() {
    let volley = |another: u32| {
        with(
            instant("Volley", &[], json!([{"destroy": {"target": 1}}])),
            json!({"spell": {
                "targets": [{"what": a_creature(), "min": 20, "max": 20},
                            {"what": a_creature(), "another": true, "min": another, "max": 1}],
                "effects": [{"destroy": {"target": 1}}]}}),
        )
    };
    for (bears, another, possible) in [(20, 0, true), (20, 1, false), (21, 1, true), (19, 0, false)] {
        let t = game(vec![volley(another), creature("Bear", 2, 2)])
            .field(B, &vec!["Bear"; bears])
            .hand(A, &["Volley"])
            .start();
        assert_eq!(t.castable("Volley"), possible, "{bears} creatures");
    }
}
