//! Keywords given to cards and spells together with older rules: layers and
//! timestamps, copies, faces, commanders, who controls it, and what happens
//! when the one that gives them is gone (rules 113.6, 400.7, 611.3, 613).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// An enchantment that gives something in another zone.
fn lord(name: &str, zones: &[&str], affects: Json, gives: Json) -> Json {
    let a = json!([{"static": {"in": zones, "affects": affects, "gives": gives}}]);
    card(name, json!({"types": ["enchantment"], "abilities": a}))
}
fn yours(filter: Json) -> Json {
    json!({"all": [filter, {"controller": "you"}]})
}
fn keyword(k: Json) -> Json {
    json!([{ "add_keyword": k }])
}
fn song(name: &str, cost: &str) -> Json {
    with(
        instant(name, &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": cost}),
    )
}
fn kill(name: &str, what: &str) -> Json {
    instant(
        name,
        &[json!({"permanent": {"type": what}})],
        json!([{"destroy": {"target": 0}}]),
    )
}
fn an_instant() -> Json {
    json!({"type": "instant"})
}
fn a_creature_card() -> Json {
    json!({"type": "creature"})
}
/// The names of the ways to cast the only card in this player's graveyard.
fn ways_there(t: &Table, p: PlayerId) -> Vec<String> {
    let view = t.game.view(p);
    let there = |w: &&CastOption| t.game.player(p).graveyard.contains(&w.object);
    view.casting.iter().filter(there).map(|w| w.by.clone()).collect()
}

/// Rule 613.7: "cards in graveyards lose all abilities" and "... have flashback"
/// are in the same layer, so the later one wins.
#[test]
fn the_later_effect_wins() {
    let jailer = lord("Jailer", &["graveyard"], json!("any"), json!(["lose_all_abilities"]));
    let lier = lord(
        "Lier",
        &["graveyard"],
        yours(an_instant()),
        keyword(json!({"flashback": "{0}"})),
    );
    for (hand, can) in [(["Jailer", "Lier"], true), (["Lier", "Jailer"], false)] {
        let mut t = game(vec![jailer.clone(), lier.clone(), song("Song", "{0}")])
            .hand(A, &[hand[0], hand[1], "Song"])
            .start();
        t.cast_and_resolve(A, "Song", &[]);
        t.cast_and_resolve(A, hand[0], &[]);
        t.cast_and_resolve(A, hand[1], &[]);
        t.give_priority(A);
        assert_eq!(t.castable("Song"), can, "{hand:?}");
    }
}

/// Rule 613.1: types come before abilities, whatever was there first. "Creature
/// cards in your graveyard are Goblins" makes them Goblins that have escape.
#[test]
fn types_before_abilities() {
    let king = lord(
        "King",
        &["graveyard"],
        yours(json!({"subtype": "Goblin"})),
        keyword(json!({"escape": [{"its_mana": {}}, {"pay_life": 1}]})),
    );
    let dream = lord(
        "Dream",
        &["graveyard", "hand"],
        yours(a_creature_card()),
        json!([{"add_subtype": "Goblin"}]),
    );
    let mut t = game(vec![
        king,
        dream,
        creature("Bear", 2, 2),
        kill("Kill", "creature"),
        kill("Raze", "enchantment"),
    ])
    .field(A, &["King", "Bear"])
    .hand(A, &["Dream", "Kill"])
    .hand(B, &["Raze"])
    .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    t.give_priority(A);
    assert!(!t.castable("Bear"));
    t.cast_and_resolve(A, "Dream", &[]);
    t.give_priority(A);
    assert_eq!(t.ways("Bear").len(), 1);
    t.cast_by(A, "Bear", "escape");
    t.resolve_all();
    assert!(t.lives("Bear") && t.life(A) == 19);
    // On the battlefield it is no Goblin.
    assert!(!t.now("Bear").subtypes.contains("Goblin"));
}

/// Rule 702.85c: a spell with cascade that gets it again has it twice.
#[test]
fn cascade_twice() {
    let storm = lord("Storm", &["stack"], yours(json!("any")), keyword(json!("cascade")));
    let big = with(song("Big", "{3}"), json!({"keywords": ["cascade"]}));
    let mut t = game(vec![storm, big, song("Small", "{0}"), mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock", "Storm"])
        .on_top(A, &["Small", "Small", "Small"])
        .hand(A, &["Big"])
        .start();
    t.cast(A, "Big", &[]);
    // Each Small has cascade too, but nothing is cheaper than {0}.
    let mut cast = 0;
    while !t.game.stack().is_empty() {
        t.until(|t| t.asked() == "may_cast" || t.game.stack().is_empty());
        if t.asked() == "may_cast" {
            t.submit(t.options()[0].clone());
            t.whatever();
            cast += 1;
        }
    }
    assert_eq!((cast, t.life(A)), (2, 23));
}

/// Rule 702.85a: "until you exile a nonland card" means one card after the other,
/// so what looks at one or more cards that leave the library sees each of them.
#[test]
fn cascade_exiles_one_card_at_a_time() {
    let gone = json!({"moves": {"what": {"owner": "you"}, "from": ["library"], "to": "exile"}});
    let gain = json!({"effects": [{"gain_life": {"amount": 10}}]});
    let watcher = with(
        creature("Watcher", 2, 2),
        json!({"abilities": [{"triggered": {"when": gone, "one_or_more": true, "do": gain}}]}),
    );
    let big = with(song("Big", "{3}"), json!({"keywords": ["cascade"]}));
    let three = instant(
        "Three",
        &[],
        json!([{"exile": {"top_cards": {"who": "you", "count": 3}}}]),
    );
    let plain = card("Plain", json!({"types": ["land"]}));
    let mut t = game(vec![
        watcher,
        big,
        three,
        plain,
        song("Small", "{1}"),
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Rock", "Watcher"])
    .on_top(A, &["Plain", "Plain", "Small", "Plain", "Plain", "Plain"])
    .hand(A, &["Big", "Three"])
    .start();
    let all = |t: &mut Table| {
        while !t.game.stack().is_empty() {
            t.until(|t| t.asked() == "may_cast" || t.game.stack().is_empty());
            t.whatever();
        }
    };
    t.cast(A, "Big", &[]);
    all(&mut t);
    // Two lands and Small, and the two songs.
    assert_eq!(t.life(A), 20 + 3 * 10 + 2);
    t.cast(A, "Three", &[]);
    all(&mut t);
    assert_eq!(t.life(A), 62);
}

/// Rule 702.40a: a spell that got storm counts the spells before it.
#[test]
fn storm_as_a_gift() {
    let wind = lord("Wind", &["stack"], yours(an_instant()), keyword(json!("storm")));
    let mut t = game(vec![wind, song("Song", "{0}"), creature("Bear", 2, 2)])
        .field(A, &["Wind"])
        .hand(A, &["Bear", "Song", "Song"])
        .hand(B, &["Song"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    t.cast_and_resolve(B, "Song", &[]);
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!((t.life(A), t.life(B)), (23, 21));
    // Copies are not cast, so they don't count.
    t.cast_and_resolve(A, "Song", &[]);
    assert_eq!(t.life(A), 27);
}

/// Rule 611.3a: "spells you control can't be countered" ends with the
/// enchantment, but what triggered already stays on the stack (rule 603.3).
#[test]
fn the_giver_is_destroyed() {
    let shield = lord(
        "Shield",
        &["stack"],
        yours(an_instant()),
        json!([{"rule": "cant_be_countered"}, {"add_keyword": "storm"}]),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    for killed in [false, true] {
        let mut t = game(vec![
            shield.clone(),
            no.clone(),
            song("Song", "{0}"),
            kill("Raze", "enchantment"),
        ])
        .field(A, &["Shield"])
        .hand(A, &["Song"])
        .hand(B, &["Song", "No", "Raze"])
        .start();
        t.cast_and_resolve(B, "Song", &[]);
        t.cast(A, "Song", &[]);
        let it = Target::Object(t.game.stack()[0].id);
        assert_eq!(t.game.stack().len(), 2);
        if killed {
            let shield = t.target("Shield");
            t.cast(B, "Raze", &[shield]);
            t.resolve();
        }
        t.cast(B, "No", &[it]);
        t.resolve_all();
        // The copy comes anyway.
        assert_eq!(t.life(A), if killed { 21 } else { 22 });
    }
}

/// Rule 707.2: what an effect gave to a spell is not copied. An ability that
/// is there for all spells is there for the copy too.
#[test]
fn copies_of_spells_with_gifts() {
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    );
    let bless = instant(
        "Bless",
        &[json!({"spell": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": keyword(json!("lifelink"))}}]),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": false}}]),
    );
    let master = lord("Master", &["stack"], yours(an_instant()), keyword(json!("lifelink")));
    for (field, life) in [(vec![], 23), (vec!["Master"], 26)] {
        let mut t = game(vec![bolt.clone(), bless.clone(), echo.clone(), master.clone()])
            .field(A, &field)
            .hand(A, &["Bolt", "Bless", "Echo"])
            .start();
        t.cast(A, "Bolt", &[Target::Player(B)]);
        let it = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Bless", &[it]);
        t.resolve();
        t.cast_and_resolve(A, "Echo", &[it]);
        assert_eq!((t.life(A), t.life(B)), (life, 14));
    }
}

/// Rules 702.37c, 708.4: a card that is cast face down is a 2/2 creature
/// spell, so it gets what creature spells get, whatever is on its face.
#[test]
fn gifts_for_face_down_spells() {
    let chief = |what: Json| lord("Chief", &["stack"], yours(what), keyword(json!("convoke")));
    let moth = with(
        creature("Moth", 4, 4),
        json!({"cost": "{9}", "colors": ["G"], "keywords": [{"morph": "{1}"}]}),
    );
    let castable = |what: Json| {
        let t = game(vec![chief(what), moth.clone(), creature("Bear", 2, 2)])
            .field(A, &["Chief", "Bear", "Bear", "Bear"])
            .hand(A, &["Moth"])
            .start();
        t.ways("Moth").iter().any(|w| w.1 == "morph")
    };
    assert!(castable(a_creature_card()));
    assert!(castable(json!({"not": {"color": "G"}})));
    assert!(!castable(json!({"color": "G"})));
}

/// "Creature cards you own that aren't on the battlefield have flash", for a
/// commander in the command zone, and with the tax (rule 903.8).
#[test]
fn flash_for_a_commander() {
    let mage = lord(
        "Mage",
        &["hand", "graveyard", "exile", "library", "stack", "command"],
        yours(a_creature_card()),
        keyword(json!("flash")),
    );
    let boss = with(creature("Boss", 2, 2), json!({"supertypes": ["legendary"]}));
    for (field, can) in [(vec!["Mage"], true), (vec![], false)] {
        let mut t = game(vec![mage.clone(), boss.clone()])
            .field(A, &field)
            .commanders(A, &["Boss"])
            .start();
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert_eq!(t.castable("Boss"), can);
    }
}

/// "Creature cards in your hand have warp {1}": the ability is gone on the
/// battlefield and in exile, but the card was cast for its warp cost, so it is
/// exiled and can be cast again later (rule 702.185a).
#[test]
fn warp_as_a_gift() {
    let tannuk = lord(
        "Tannuk",
        &["hand"],
        yours(a_creature_card()),
        keyword(json!({"warp": "{1}"})),
    );
    let beast = with(creature("Beast", 5, 5), json!({"cost": "{3}"}));
    let mut t = game(vec![
        tannuk,
        beast,
        mana_rock("Rock", "{C}"),
        kill("Raze", "enchantment"),
    ])
    .field(A, &["Tannuk", "Rock", "Rock", "Rock"])
    .hand(A, &["Beast"])
    .hand(B, &["Raze"])
    .start();
    t.give_priority(A);
    t.cast_by(A, "Beast", "warp");
    let lord = t.target("Tannuk");
    t.cast_and_resolve(B, "Raze", &[lord]);
    assert!(t.lives("Beast"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.in_exile("Beast"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.ways("Beast").len(), 1);
    t.cast_by(A, "Beast", "");
    t.resolve_all();
    t.go_to_turn(4, Step::Upkeep);
    assert!(t.lives("Beast"));
}

/// Rule 702.74a: evoke that was given to a card in the hand. It was cast for
/// the evoke cost, so it is sacrificed (rule 400.7g).
#[test]
fn evoke_as_a_gift() {
    let mage = lord(
        "Mage",
        &["hand"],
        yours(a_creature_card()),
        keyword(json!({"evoke": "{1}"})),
    );
    let beast = with(
        creature("Beast", 5, 5),
        json!({"cost": "{3}", "abilities": [trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let mut t = game(vec![mage, beast, mana_rock("Rock", "{C}")])
        .field(A, &["Mage", "Rock"])
        .hand(A, &["Beast"])
        .start();
    t.give_priority(A);
    t.cast_by(A, "Beast", "evoke");
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    assert!(t.in_graveyard(A, "Beast"));
}

/// Rule 702.138a: "each nonland card in your graveyard has escape. The escape
/// cost is equal to its mana cost plus exile two other cards."
#[test]
fn escape_as_a_gift() {
    let breach = lord(
        "Breach",
        &["graveyard"],
        yours(json!({"not": {"type": "land"}})),
        keyword(json!({"escape": [{"its_mana": {}}, {"exile": {"from": "graveyard", "count": 2, "what": "any"}}]})),
    );
    let mill = instant("Mill", &[], json!([{"mill": {"count": 4}}]));
    let much = with(
        instant("Much", &[], json!([{"gain_life": {"amount": "x"}}])),
        json!({"cost": "{X}"}),
    );
    let mut t = game(vec![breach, mill, much, mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Breach", "Rock"])
        .on_top(A, &["Much"])
        .hand(A, &["Mill"])
        .start();
    t.cast_and_resolve(A, "Mill", &[]);
    t.give_priority(A);
    assert!(!t.castable("Pebble"));
    t.cast_by(A, "Much", "escape");
    t.submit(Choice::Number(3));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    // An escaped spell is not exiled, but now there is only one other card
    // besides the spell and Mill.
    assert!(t.in_graveyard(A, "Much"));
    assert_eq!((t.game.player(A).graveyard.len(), t.game.exile().len()), (3, 2));
}

/// "Target instant you control gains rebound" is not too late once it was cast,
/// but only for a spell from the hand (rule 702.88a).
#[test]
fn rebound_given_to_a_spell() {
    let again = instant(
        "Again",
        &[json!({"spell": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": keyword(json!("rebound"))}}]),
    );
    let old = with(song("Old", "{0}"), json!({"flashback": "{0}"}));
    let mut t = game(vec![again, old]).hand(A, &["Again", "Old", "Again"]).start();
    let cast = |t: &mut Table, by: &str| {
        t.give_priority(A);
        t.cast_by(A, "Old", by);
        let it = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(A, "Again", &[it]);
    };
    cast(&mut t, "");
    assert!(t.in_exile("Old"));
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Old"));
    t.to(Step::PrecombatMain);
    cast(&mut t, "flashback");
    assert_eq!(t.life(A), 23);
    t.go_to_turn(5, Step::Draw);
    assert_eq!(t.life(A), 23);
}

/// Rule 109.5: "cards in your graveyard" are those of its controller, also
/// after somebody else took it.
#[test]
fn a_stolen_giver() {
    let lier = lord(
        "Lier",
        &["graveyard"],
        yours(an_instant()),
        keyword(json!({"flashback": "{0}"})),
    );
    let steal = instant(
        "Steal",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut t = game(vec![lier, steal, with(song("Song", "{0}"), json!({}))])
        .field(A, &["Lier"])
        .hand(A, &["Song"])
        .hand(B, &["Steal"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    t.give_priority(A);
    assert_eq!(ways_there(&t, A), ["flashback"]);
    let it = t.target("Lier");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.give_priority(A);
    assert!(ways_there(&t, A).is_empty());
    t.give_priority(B);
    assert_eq!(ways_there(&t, B), ["flashback"]);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(ways_there(&t, A), ["flashback"]);
}

/// Rule 800.4a: what the enchantment gave ends when its owner leaves.
#[test]
fn the_giver_leaves_the_game() {
    let lier = lord(
        "Lier",
        &["graveyard"],
        an_instant(),
        keyword(json!({"flashback": "{0}"})),
    );
    let mut t = game(vec![lier, song("Song", "{0}")])
        .players(3)
        .field(C, &["Lier"])
        .hand(A, &["Song"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    t.give_priority(A);
    assert_eq!(ways_there(&t, A), ["flashback"]);
    t.leave(C);
    t.give_priority(A);
    assert!(ways_there(&t, A).is_empty());
}

/// Cycling for the mana cost as generic mana, with a discount for cycling. The
/// ability is activated in the hand and then it does not matter any more where
/// it came from.
#[test]
fn cycling_as_a_gift() {
    let ring = lord(
        "Ring",
        &["hand"],
        yours(an_instant()),
        keyword(json!({"cycling": [{"its_mana": {"as_generic": true}}]})),
    );
    let less = card(
        "Less",
        json!({"types": ["enchantment"], "abilities": [
            {"change_cost": {"abilities": "any", "called": "cycling", "by": -1}}]}),
    );
    let seen = watcher("Watcher", json!({"cycles": {"who": "you"}}));
    let mut t = game(vec![
        ring,
        less,
        seen,
        with(song("Song", "{1}{U}{U}"), json!({})),
        mana_rock("Rock", "{C}{C}"),
    ])
    .field(A, &["Ring", "Less", "Watcher", "Rock"])
    .hand(A, &["Song"])
    .start();
    let it = t.game.player(A).hand[0];
    let all = t.activations_of(it);
    assert_eq!(all.len(), 1);
    t.submit(all[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Song"));
    assert_eq!((t.life(A), t.hand_size(A)), (21, 1));
}

/// Rule 709.4: in the hand, a split card has the qualities of both halves, and
/// its mana value is that of both.
#[test]
fn gifts_for_split_cards() {
    let half = |name: &str, cost: &str, color: &str| with(song(name, cost), json!({"colors": [color]}));
    let two = json!({"name": "Two", "layout": "split", "faces": [half("Left", "{1}", "R"), half("Right", "{3}", "G")]});
    let ring = |what: Json| lord("Ring", &["hand"], what, keyword(json!({"cycling": "{0}"})));
    let count = |what: Json| {
        let t = game(vec![ring(what), two.clone()])
            .field(A, &["Ring"])
            .hand(A, &["Two"])
            .start();
        t.activations_of(t.game.player(A).hand[0]).len()
    };
    assert_eq!(count(json!({"all": [{"color": "R"}, {"color": "G"}]})), 1);
    assert_eq!(count(json!({"mana_value_at_least": 4})), 1);
    assert_eq!(count(json!({"mana_value_at_least": 5})), 0);
    // On the stack, only the half that is cast.
    let storm = lord("Storm", &["stack"], json!({"color": "G"}), keyword(json!("storm")));
    for (face, life) in [("Left", 21), ("Right", 22)] {
        let mut t = game(vec![
            storm.clone(),
            two.clone(),
            creature("Bear", 2, 2),
            mana_rock("Rock", "{C}{C}{C}"),
        ])
        .field(A, &["Storm", "Rock"])
        .hand(A, &["Two", "Bear"])
        .start();
        t.cast_and_resolve(A, "Bear", &[]);
        t.cast_by(A, face, "");
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// Rule 712.8a and the rulings for such cards: a card with two faces gets a
/// foretell cost for each of them, the cost of the face that is cast.
#[test]
fn foretell_for_both_faces() {
    let devourer = lord(
        "Devourer",
        &["hand"],
        yours(json!({"not": {"type": "land"}})),
        keyword(json!({"foretell": [{"its_mana": {"less": "{2}"}}]})),
    );
    let god = with(creature("God", 2, 4), json!({"cost": "{2}{G}{G}"}));
    let crest = card("Crest", json!({"types": ["artifact"], "cost": "{1}{G}"}));
    let both = with(god, json!({"layout": "modal", "faces": [crest]}));
    let mut t = game(vec![devourer, both, mana_rock("Rock", "{G}{G}")])
        .field(A, &["Devourer", "Rock"])
        .hand(A, &["God"])
        .start();
    let special = |c: &&Choice| matches!(c, Choice::Special { .. });
    let it = t.options().iter().find(special).cloned().unwrap();
    t.submit(it);
    t.whatever();
    t.go_to_turn(3, Step::PrecombatMain);
    let view = t.game.view(A);
    let prices: Vec<_> = view.casting.iter().map(|w| (w.side, w.price.as_str())).collect();
    assert_eq!(prices, [(0, "{G}{G}"), (1, "{G}")]);
}

/// Retrace and flashback for the same cards: with retrace the card can be cast
/// again and again (rules 702.34a, 702.81a).
#[test]
fn retrace_and_flashback() {
    let lier = lord(
        "Lier",
        &["graveyard"],
        yours(an_instant()),
        keyword(json!({"flashback": "{0}"})),
    );
    let six = lord("Six", &["graveyard"], yours(an_instant()), keyword(json!("retrace")));
    let mut t = game(vec![lier, six, song("Song", "{0}")])
        .field(A, &["Lier", "Six"])
        .hand(A, &["Song", "Pebble", "Pebble"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    for _ in 0..2 {
        t.give_priority(A);
        t.cast_by(A, "Song", "retrace");
        t.whatever();
        t.resolve_all();
        assert!(t.in_graveyard(A, "Song"));
    }
    t.give_priority(A);
    // There is no land left to discard.
    assert_eq!(ways_there(&t, A), ["flashback"]);
    t.cast_by(A, "Song", "flashback");
    t.resolve_all();
    assert!(t.in_exile("Song"));
    assert_eq!(t.life(A), 24);
}

/// A card with madness that gets it again is exiled by one of them, so it can
/// be cast once, and not any more when it is in the graveyard.
#[test]
fn madness_twice() {
    let gorger = lord(
        "Gorger",
        &["hand", "exile"],
        yours(an_instant()),
        keyword(json!({"madness": "{0}"})),
    );
    let mad = with(
        song("Mad", "{9}"),
        json!({"keywords": [{"madness": [{"pay_life": 1}]}]}),
    );
    let waste = instant("Waste", &[], json!([{"discard": {"count": 1}}]));
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let start = || {
        game(vec![gorger.clone(), mad.clone(), waste.clone(), no.clone()])
            .field(A, &["Gorger"])
            .hand(A, &["Waste", "Mad"])
            .hand(B, &["No"])
            .start()
    };
    let ask =
        |t: &mut Table| t.until(|t| t.asked() == "may_cast" || t.asked() == "priority" && t.game.stack().is_empty());
    // Cast once and countered.
    let mut t = start();
    t.cast(A, "Waste", &[]);
    ask(&mut t);
    t.submit(t.options()[0].clone());
    t.whatever();
    let it = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(B, "No", &[it]);
    ask(&mut t);
    assert_eq!(t.asked(), "priority");
    assert!(t.in_graveyard(A, "Mad"));
    // Not cast: then it is in the graveyard, and there is no second chance.
    let mut t = start();
    t.cast(A, "Waste", &[]);
    ask(&mut t);
    t.no();
    ask(&mut t);
    assert_eq!(t.asked(), "priority");
    assert!(t.in_graveyard(A, "Mad"));
}

/// Rule 702.49a: ninjutsu that a card in the hand got. The creature that comes
/// in attacks, and what it returns can come back the same way.
#[test]
fn ninjutsu_as_a_gift() {
    let satoru = lord(
        "Satoru",
        &["hand"],
        yours(a_creature_card()),
        keyword(json!({"ninjutsu": "{0}"})),
    );
    let mut t = game(vec![satoru, creature("Bear", 2, 2), creature("Giant", 5, 5)])
        .field(A, &["Satoru", "Bear"])
        .hand(A, &["Giant"])
        .start();
    t.attack(&["Bear"]);
    t.to(Step::DeclareBlockers);
    t.give_priority(A);
    let giant = t.game.player(A).hand[0];
    let all = t.activations_of(giant);
    assert_eq!(all.len(), 1);
    t.submit(all[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Giant") && t.holds(A, "Bear"));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 15);
}
