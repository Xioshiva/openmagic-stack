//! Changed costs mixed with older rules: hybrid mana, X, extra costs, free
//! spells, mana abilities that change the board, morph, Adventures, copies
//! (rules 118.7, 118.9, 601.2).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn song(cost: &str) -> Json {
    with(instant("Song", &[], json!([gain(1)])), json!({ "cost": cost }))
}
fn ogre(cost: &str) -> Json {
    with(creature("Ogre", 3, 3), json!({ "cost": cost }))
}
/// An enchantment that changes costs.
fn lord(name: &str, change: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{ "change_cost": change }]}),
    )
}
/// Artifacts that make one mana each.
fn table(more: Vec<Json>) -> Setup {
    let rocks = [("Rock", "{C}"), ("Garnet", "{R}"), ("Pearl", "{W}")].map(|(n, m)| mana_rock(n, m));
    let bear = creature("Bear", 2, 2);
    game(rocks.into_iter().chain([bear]).chain(more).collect())
}
fn tapped(t: &Table) -> usize {
    let used = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
    t.game.battlefield().iter().filter(used).count()
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn no() -> Json {
    instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]))
}

/// Rule 601.2f: reductions apply in the order that the player likes. The one
/// that leaves one mana goes first, and then the other takes the last one.
#[test]
#[ignore = "engine: reductions apply in the order of their sources"]
fn the_best_order_of_reductions() {
    let free = lord("Free", json!({"spells": "any", "by": -2}));
    let kept = lord("Kept", json!({"spells": "any", "by": -2, "keeps": 1}));
    for field in [["Free", "Kept"], ["Kept", "Free"]] {
        let t = table(vec![free.clone(), kept.clone(), song("{3}")])
            .field(A, &field)
            .hand(A, &["Song"])
            .start();
        assert!(t.castable("Song"), "{field:?}");
    }
}

/// Rules 601.2b, 118.7a: whoever pays {2} for a {2/W} symbol has generic mana
/// in the cost, which can be reduced.
#[test]
#[ignore = "engine: generic mana that is paid for {2/W} is not reduced"]
fn less_for_symbols_with_generic_mana() {
    let cheap = lord("Cheap", json!({"spells": "any", "by": -1}));
    let start = |field: &[&str]| {
        let c = vec![cheap.clone(), song("{2/W}{2/W}")];
        table(c).field(A, field).hand(A, &["Song"]).start()
    };
    assert!(start(&["Pearl", "Pearl"]).castable("Song"));
    assert!(!start(&["Pearl", "Rock"]).castable("Song"));
    assert!(start(&["Pearl", "Rock", "Cheap"]).castable("Song"));
    assert!(!start(&["Pearl", "Cheap"]).castable("Song"));
}

/// Rules 601.2b, 601.2f: "costs at least three mana" looks at what is really
/// paid, so one white mana for {2/W} is one, and life for {W/P} is none.
#[test]
#[ignore = "engine: the least cost counts the mana value, not what is paid"]
fn at_least_three_mana_for_hybrid_symbols() {
    let three = lord("Three", json!({"spells": "any", "who": "any", "at_least": 3}));
    let start = |cost: &str, field: &[&str]| {
        let field = [&["Three"], field].concat();
        table(vec![three.clone(), song(cost)])
            .field(A, &field)
            .hand(A, &["Song"])
            .start()
    };
    assert!(!start("{2/W}{2/W}", &["Pearl", "Pearl"]).castable("Song"));
    assert!(start("{2/W}{2/W}", &["Pearl", "Pearl", "Pearl"]).castable("Song"));
    assert!(!start("{W/P}", &["Rock", "Rock"]).castable("Song"));
    assert!(start("{W/P}", &["Rock", "Rock", "Rock"]).castable("Song"));
}

/// Rule 601.2f: extra costs are part of what is reduced, also {X} and the tax
/// for a commander.
#[test]
fn less_for_kicker_x_and_tax() {
    let cheap = lord("Cheap", json!({"spells": "any", "by": -3}));
    let loud = with(song("{1}"), json!({"name": "Loud", "kicker": "{2}"}));
    let mut t = table(vec![cheap.clone(), loud])
        .field(A, &["Cheap"])
        .hand(A, &["Loud"])
        .start();
    t.cast(A, "Loud", &[]);
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.whatever();
    assert_eq!(t.game.stack().len(), 1);

    let flood = instant("Flood", &[], json!([{"gain_life": {"amount": "x"}}]));
    let flood = with(flood, json!({"cost": "{X}{R}"}));
    let mut t = table(vec![cheap, flood])
        .field(A, &["Cheap", "Garnet", "Rock"])
        .hand(A, &["Flood"])
        .start();
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    assert_eq!(most.max(), Some(4));
    t.submit(Choice::Number(4));
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), tapped(&t)), (24, 2));

    let boss = with(ogre("{1}"), json!({"name": "Boss", "supertypes": ["legendary"]}));
    let some = lord("Some", json!({"spells": {"type": "creature"}, "by": -2}));
    let mut t = table(vec![some, boss, kill()])
        .commanders(A, &["Boss"])
        .field(A, &["Some", "Rock"])
        .hand(A, &["Kill"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    assert_eq!(tapped(&t), 0);
    let it = t.target("Boss");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.yes();
    t.cast_commander(A, "Boss");
    assert_eq!(tapped(&t), 1);
}

/// Rules 107.3, 601.2f: X counts for "costs at least three mana".
#[test]
fn x_and_a_least_cost() {
    let three = lord("Three", json!({"spells": "any", "who": "any", "at_least": 3}));
    let flood = instant("Flood", &[], json!([{"gain_life": {"amount": "x"}}]));
    let flood = with(flood, json!({"cost": "{X}{R}"}));
    for (rocks, most) in [(1, None), (2, Some(2)), (4, Some(4))] {
        let field = [vec!["Three", "Garnet"], vec!["Rock"; rocks]].concat();
        let mut t = table(vec![three.clone(), flood.clone()])
            .field(A, &field)
            .hand(A, &["Flood"])
            .start();
        assert_eq!(t.castable("Flood"), most.is_some());
        let Some(most) = most else { continue };
        let id = t.game.player(A).hand[0];
        t.submit(Choice::Cast(id));
        let all: Vec<Choice> = (0..=most).map(Choice::Number).collect();
        assert_eq!(t.options(), all);
        t.submit(Choice::Number(1));
        t.whatever();
        t.resolve_all();
        assert_eq!((t.life(A), tapped(&t)), (21, 3));
    }
}

/// Rules 118.9d, 601.2f: what is cast without paying its mana cost still costs
/// more. If that cannot be paid, it cannot be cast.
#[test]
fn a_free_spell_that_costs_more() {
    let elf = with(ogre("{4}"), json!({"name": "Elf", "keywords": ["cascade"]}));
    let tax = lord("Tax", json!({"spells": {"type": "instant"}, "who": "any", "by": 1}));
    for rocks in [4, 5] {
        let field = [vec!["Tax"], vec!["Rock"; rocks]].concat();
        let mut t = table(vec![elf.clone(), tax.clone(), song("{1}")])
            .field(A, &field)
            .on_top(A, &["Song"])
            .hand(A, &["Elf"])
            .start();
        t.cast(A, "Elf", &[]);
        t.resolve();
        if rocks == 4 {
            assert!(!t.options().iter().any(|c| matches!(c, Choice::Cast(_))));
            continue;
        }
        t.submit(t.options()[0].clone());
        t.whatever();
        assert_eq!(tapped(&t), 5);
        t.resolve_all();
        assert_eq!(t.life(A), 21);
    }
}

/// Rules 601.2f to 601.2h: the cost is fixed before mana abilities are used. So
/// what made the spell cheaper can be sacrificed for the mana.
#[test]
fn the_cost_is_locked_in() {
    let altar = |name: &str, what: &str| {
        card(
            name,
            json!({"types": ["artifact"], "abilities": [{"activated": {
                "cost": [{"sacrifice": {"what": {"type": what}}}],
                "do": {"effects": [{"add_mana": {"mana": ["{C}{C}"]}}]}
            }}]}),
        )
    };
    let guide = with(
        creature("Guide", 1, 1),
        json!({"abilities": [{"change_cost": {"spells": {"type": "creature"}, "by": -2}}]}),
    );
    let mut t = table(vec![altar("Altar", "creature"), guide, ogre("{4}")])
        .field(A, &["Guide", "Altar"])
        .hand(A, &["Ogre"])
        .start();
    assert!(t.castable("Ogre"));
    t.cast_and_resolve(A, "Ogre", &[]);
    assert!(t.lives("Ogre") && !t.lives("Guide"));

    let forge = with(
        song("{7}"),
        json!({"name": "Forge", "keywords": [{"affinity": {"type": "artifact"}}]}),
    );
    let relic = card("Relic", json!({"types": ["artifact"]}));
    let mut t = table(vec![altar("Works", "artifact"), relic, forge])
        .field(A, &["Works", "Relic", "Relic"])
        .hand(A, &["Forge"])
        .start();
    // Three artifacts: {4}, for two of them.
    assert!(t.castable("Forge"));
    t.cast_and_resolve(A, "Forge", &[]);
    assert_eq!((t.life(A), t.game.battlefield().len()), (21, 1));
}

/// Rules 601.2a, 601.2f: the card is on the stack as its cost is worked out. It
/// does not count itself in the hand or the graveyard.
#[test]
#[ignore = "engine: a card counts itself in the hand or graveyard while its cost is offered"]
fn a_spell_that_counts_the_place_it_comes_from() {
    let less_for = |zone: &str| {
        let n = json!({"count_sel": {"cards_in": {"zone": zone, "who": "you", "filter": "any"}}});
        json!([{"change_cost": {"spells": "this", "by": {"times": [-1, n]}}}])
    };
    let quiet = with(song("{2}"), json!({"name": "Quiet", "abilities": less_for("hand")}));
    let start = |hand: &[&str]| table(vec![quiet.clone()]).hand(A, hand).start();
    assert!(!start(&["Quiet", "Pebble"]).castable("Quiet"));
    assert!(start(&["Quiet", "Pebble", "Pebble"]).castable("Quiet"));

    let old = with(
        song("{0}"),
        json!({"name": "Old", "flashback": "{2}", "abilities": less_for("graveyard")}),
    );
    let mut t = table(vec![old, song("{0}")]).hand(A, &["Old", "Song", "Song"]).start();
    t.cast_and_resolve(A, "Old", &[]);
    assert!(!t.castable("Old"));
    t.cast_and_resolve(A, "Song", &[]);
    assert!(!t.castable("Old"));
    t.cast_and_resolve(A, "Song", &[]);
    assert!(t.castable("Old"));
    t.cast_by(A, "Old", "flashback");
    t.resolve_all();
    assert_eq!(t.life(A), 24);
}

/// Rules 606.4, 118.8a, 602.1b: loyalty abilities and abilities that only tap
/// cost mana if something says so.
#[test]
fn more_for_abilities_without_mana() {
    let tax = lord(
        "Tax",
        json!({"abilities": "any", "who": "any", "by": 1, "except_mana": true}),
    );
    let walker = card(
        "Walker",
        json!({"types": ["planeswalker"], "loyalty": 3, "abilities": [
            {"activated": {"cost": [{"loyalty": 1}], "do": {"effects": [gain(1)]}}}]}),
    );
    let monk = with(
        creature("Monk", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [gain(1)]}}}]}),
    );
    let start = |rocks: usize| {
        let field = [vec!["Tax", "Walker", "Monk"], vec!["Rock"; rocks]].concat();
        table(vec![tax.clone(), walker.clone(), monk.clone()])
            .field(A, &field)
            .start()
    };
    let t = start(0);
    assert!(t.activations("Walker").is_empty() && t.activations("Monk").is_empty());
    let mut t = start(1);
    assert_eq!(t.activations("Monk").len(), 1);
    t.activate(A, "Walker", &[]);
    assert_eq!((tapped(&t), t.object("Walker").counters["loyalty"]), (1, 4));
    assert!(t.activations("Monk").is_empty());
}

/// Rules 708.4, 702.37c: a face-down spell is a creature spell without colour,
/// and turning it up is neither a spell nor an ability (rule 116.2b).
#[test]
fn face_down_spells_cost_less_too() {
    let owl = with(ogre("{8}{R}"), json!({"name": "Owl", "keywords": [{"morph": "{1}"}]}));
    let less = |what: Json| lord("Cheap", json!({"spells": what, "by": -1}));
    let easy = lord("Easy", json!({"abilities": "any", "by": -1}));
    for (what, can) in [(json!({"type": "creature"}), true), (json!({"color": "R"}), false)] {
        let mut t = table(vec![owl.clone(), easy.clone(), less(what)])
            .field(A, &["Cheap", "Easy", "Rock", "Rock"])
            .hand(A, &["Owl"])
            .start();
        assert_eq!(t.castable("Owl"), can);
        if can {
            let way = t.game.view(A).casting[0].by.clone();
            t.cast_by(A, "Owl", &way);
            t.resolve_all();
            assert!(!t.options().iter().any(|c| matches!(c, Choice::Special { .. })));
        }
    }
}

/// Rule 715.3: only the side that is cast matters.
#[test]
fn an_adventure_that_costs_less() {
    let knight = with(
        ogre("{3}"),
        json!({"name": "Knight", "layout": "adventure", "faces": [
            {"name": "Quest", "cost": "{3}", "types": ["sorcery"], "subtypes": ["Adventure"], "spell": {"effects": [gain(1)]}}
        ]}),
    );
    for (what, side) in [("creature", "Knight"), ("sorcery", "Quest")] {
        let cheap = lord("Cheap", json!({"spells": {"type": what}, "by": -1}));
        let t = table(vec![knight.clone(), cheap])
            .field(A, &["Cheap", "Rock", "Rock"])
            .hand(A, &["Knight"])
            .start();
        let sides: Vec<_> = t.ways("Knight").into_iter().map(|w| w.0).collect();
        assert_eq!(sides, [side]);
    }
}

/// Two such effects work on the same spell. It is used up when the spell is
/// cast, even if that is countered, and not by somebody else.
#[test]
fn the_next_spell_is_countered() {
    let hurry = instant(
        "Hurry",
        &[],
        json!([{"rules_for": {"rules": [{"change_cost": {"spells": {"type": "creature"}, "by": -1, "next": true}}]}}]),
    );
    let quick = with(ogre("{2}"), json!({"keywords": ["flash"]}));
    let mut t = table(vec![hurry, quick, no()])
        .field(A, &["Rock"])
        .field(B, &["Rock", "Rock"])
        .hand(A, &["Hurry", "Hurry", "Ogre", "Ogre"])
        .hand(B, &["Ogre", "No"])
        .start();
    t.cast_and_resolve(A, "Hurry", &[]);
    t.cast_and_resolve(A, "Hurry", &[]);
    t.cast_and_resolve(B, "Ogre", &[]);
    assert_eq!(tapped(&t), 2);
    t.cast(A, "Ogre", &[]);
    assert_eq!(tapped(&t), 2);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "No", &[spell]);
    t.give_priority(A);
    assert!(!t.castable("Ogre"));
}

/// Rules 113.7a, 603.2: the creature that was sacrificed for its own ability was
/// a creature. The trigger goes on top, and "that" is the ability.
#[test]
fn activating_and_going_away() {
    let bomb = with(
        creature("Bomb", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["sacrifice_this"],
            "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}}]}),
    );
    let twin = |name: &str, when: Json| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [{"triggered": {"when": when,
                "do": {"effects": [{"copy_spell": {"what": "that"}}]}}}]}),
        )
    };
    let mut t = table(vec![
        bomb,
        twin(
            "Mirror",
            json!({"activates": {"of": {"type": "creature"}, "not_mana": true}}),
        ),
        twin("Shard", json!({"activates": {"of": {"type": "artifact"}}})),
    ])
    .field(A, &["Bomb", "Mirror", "Shard"])
    .start();
    t.activate(A, "Bomb", &[Target::Player(B)]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    if t.asked() == "new_target" {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.life(B), 18);
}

/// Rules 707.10, 601.2b: a copy knows how often the extra cost was paid. What
/// makes the spell cheaper may itself be sacrificed for it.
#[test]
fn copies_of_a_spell_with_any_number() {
    let feast = with(
        instant("Feast", &[], json!([{"gain_life": {"amount": {"times_paid": "fuel"}}}])),
        json!({"cost": "{6}", "optional_costs": [
            {"name": "fuel", "cost": [{"sacrifice": {"what": {"type": "creature"}}}], "any_number": true}],
            "abilities": [{"change_cost": {"spells": "this", "by": {"times": [-2, {"times_paid": "fuel"}]}}}]}),
    );
    let guide = with(
        creature("Guide", 1, 1),
        json!({"abilities": [{"change_cost": {"spells": "any", "by": -2}}]}),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = table(vec![feast, guide, echo])
        .field(A, &["Guide", "Bear"])
        .hand(A, &["Feast", "Echo"])
        .start();
    t.give_priority(A);
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    assert_eq!(t.options(), [Choice::Number(2)]);
    t.whatever();
    assert_eq!((t.game.battlefield().len(), t.game.stack().len()), (0, 1));
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "Echo", &[spell]);
    assert_eq!(t.life(A), 24);
}

/// Rules 109.5, 613.1b: the discount is for whoever controls the source now, and
/// goes with its abilities.
#[test]
fn a_lord_that_changes_sides() {
    let guide = with(
        creature("Guide", 1, 1),
        json!({"abilities": [{"change_cost": {"spells": "any", "by": -1}}]}),
    );
    let change = |name: &str, gives: Json| {
        instant(
            name,
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": "forever"}}]),
        )
    };
    let mut t = table(vec![
        guide,
        change("Steal", json!(["gain_control"])),
        change("Blank", json!(["lose_all_abilities"])),
        song("{1}"),
    ])
    .field(A, &["Guide"])
    .hand(A, &["Song"])
    .hand(B, &["Song", "Steal", "Blank"])
    .start();
    let can = |t: &mut Table, p| {
        t.give_priority(p);
        t.castable("Song")
    };
    assert_eq!((can(&mut t, A), can(&mut t, B)), (true, false));
    let it = t.target("Guide");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert_eq!((can(&mut t, A), can(&mut t, B)), (false, true));
    t.cast_and_resolve(B, "Blank", &[it]);
    assert_eq!((can(&mut t, A), can(&mut t, B)), (false, false));
}

/// The cost of a spell with less mana to pay.
fn price(cost: &str, less: &str) -> String {
    let all = vec![song(cost), lord("Cheap", json!({"spells": "any", "less": less}))];
    let field = ["Cheap", "Garnet", "Garnet", "Pearl", "Pearl", "Rock", "Rock"];
    let t = table(all).field(A, &field).hand(A, &["Song"]).start();
    t.game.view(A).casting[0].mana.to_string()
}

/// Rule 118.7e: the player chooses the half of each symbol that helps the most.
#[test]
fn hybrid_symbols_that_reduce() {
    assert_eq!(price("{2}{W}", "{R/W}"), "{2}");
    assert_eq!(price("{2}{W}", "{R/G}"), "{1}{W}");
    assert_eq!(price("{2}{R}{W}", "{R/W}{R/W}"), "{2}");
    assert_eq!(price("{2}{R}{W}", "{R}{R/W}"), "{2}");
}

/// The same, where the first symbol has to leave the red mana to the second.
#[test]
#[ignore = "engine: a hybrid symbol takes the first colour that it can"]
fn hybrid_symbols_in_the_wrong_order() {
    assert_eq!(price("{2}{R}{W}", "{R/W}{R}"), "{2}");
    assert_eq!(price("{2}{R}{W}", "{R/W}{W}"), "{2}");
}

/// Rules 707.2, 702.193a: a copy has the mana cost of what it copies. A token
/// has none, unless it is a copy.
#[test]
fn power_up_of_copies() {
    let power_up = json!({"activated": {
        "cost": [{"mana": "{4}{R}"}], "called": "power_up", "only_once": true,
        "costs": [{"if": {"matches": ["this", {"this_turn": {"enters": "any"}}]}, "less_cost_of": "this"}],
        "do": {"effects": [{"put_counters": {"on": "this", "count": 2, "kind": "+1/+1"}}]}}});
    let hero = with(
        creature("Hero", 2, 2),
        json!({"cost": "{3}{R}", "abilities": [power_up]}),
    );
    let twin = with(
        creature("Twin", 0, 0),
        json!({"cost": "{0}", "abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let two = instant("Two", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let twice = |t: &mut Table| {
        let new = *t.all_on_field("Hero").iter().max_by_key(|id| id.0).unwrap();
        t.give_priority(A);
        let ways = t.activations_of(new);
        if let Some(c) = ways.first() {
            t.submit(c.clone());
            t.whatever();
            t.resolve_all();
        }
        (ways.len(), t.game.object(new).unwrap().counters.get("+1/+1").copied())
    };
    // {4}{R} less {3}{R} is {1}. The old one still costs {4}{R}.
    let mut t = table(vec![hero.clone(), twin])
        .field(A, &["Hero", "Rock"])
        .hand(A, &["Twin"])
        .start();
    assert!(t.activations("Hero").is_empty());
    t.cast(A, "Twin", &[]);
    t.resolve();
    t.whatever();
    assert_eq!(t.all_on_field("Hero").len(), 2);
    assert_eq!(twice(&mut t), (1, Some(2)));
    let mut t = table(vec![hero, two])
        .field(A, &["Hero", "Rock"])
        .hand(A, &["Two"])
        .start();
    let it = t.target("Hero");
    t.cast_and_resolve(A, "Two", &[it]);
    assert_eq!(twice(&mut t), (1, Some(2)));
}

/// Rules 702.51a, 601.2f: convoke pays for the final cost, also for what an
/// effect adds to it.
#[test]
fn convoke_pays_for_more() {
    let three = lord("Three", json!({"spells": "any", "who": "any", "at_least": 3}));
    let tax = lord("Tax", json!({"spells": "any", "who": "any", "by": 1}));
    let march = with(song("{W}"), json!({"keywords": ["convoke"]}));
    for (field, can) in [
        (vec!["Three", "Bear", "Bear"], false),
        (vec!["Three", "Bear", "Bear", "Pearl"], true),
        (vec!["Three", "Tax", "Bear", "Bear", "Pearl"], true),
        (vec!["Tax", "Bear", "Bear"], false),
        (vec!["Tax", "Bear", "Pearl"], true),
    ] {
        let mut t = table(vec![three.clone(), tax.clone(), march.clone()])
            .field(A, &field)
            .hand(A, &["Song"])
            .start();
        assert_eq!(t.castable("Song"), can, "{field:?}");
        if can {
            t.cast(A, "Song", &[]);
            t.whatever();
            t.resolve_all();
            assert_eq!(t.life(A), 21);
        }
    }
}

/// Rules 116.2h, 702.143a: foretelling a card is no spell, so it costs {2}
/// whatever changes the cost of spells. The spell from exile is one.
#[test]
fn foretelling_costs_two() {
    let omen = with(song("{9}"), json!({"name": "Omen", "keywords": [{"foretell": "{2}"}]}));
    let cheap = lord("Cheap", json!({"spells": "any", "by": -2}));
    let tax = lord("Tax", json!({"spells": "any", "who": "any", "by": 1}));
    let hidden = |t: &Table| {
        t.options()
            .iter()
            .filter(|c| matches!(c, Choice::Special { .. }))
            .count()
    };
    let t = table(vec![omen.clone(), cheap.clone()])
        .field(A, &["Cheap", "Rock"])
        .hand(A, &["Omen"])
        .start();
    assert_eq!(hidden(&t), 0);
    let mut t = table(vec![omen, cheap, tax])
        .field(A, &["Tax", "Rock", "Rock"])
        .hand(A, &["Omen"])
        .start();
    assert_eq!(hidden(&t), 1);
    let special = |c: &&Choice| matches!(c, Choice::Special { .. });
    t.submit(t.options().iter().find(special).unwrap().clone());
    t.whatever();
    assert_eq!(tapped(&t), 2);
    t.go_to_turn(3, Step::PrecombatMain);
    // {2} and {1}.
    assert!(!t.castable("Omen"));
}

/// "Choose one. This spell costs {2} less if it targets a creature."
fn choice() -> Json {
    with(
        song("{2}"),
        json!({
            "abilities": [{"change_cost": {"spells": "this", "by": -2, "targets": {"type": "creature"}}}],
            "spell": {"choose": 1, "modes": [
                {"effects": [gain(1)]},
                {"targets": [{"what": a_creature()}], "effects": [{"destroy": {"target": 0}}]}]}}),
    )
}

/// Rules 601.2b, 601.2c: a mode that makes the spell cheaper counts as soon as
/// it can be chosen.
#[test]
fn a_mode_with_the_right_target() {
    let t = table(vec![choice()]).hand(A, &["Song"]).start();
    assert!(!t.castable("Song"));
    let mut t = table(vec![choice()]).field(B, &["Bear"]).hand(A, &["Song"]).start();
    assert!(t.castable("Song"));
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    assert_eq!(t.asked(), "choose_mode");
    t.submit(Choice::Mode(1));
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Bear"));
}

/// Rule 601.2h: the other mode costs {2}, so it cannot be chosen without mana.
#[test]
#[ignore = "engine: a mode is offered although it makes the cost too high"]
fn a_mode_that_cannot_be_paid() {
    let mut t = table(vec![choice()]).field(B, &["Bear"]).hand(A, &["Song"]).start();
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    assert_eq!(t.options(), [Choice::Mode(1)]);
}

/// "Spells your opponents cast that target this cost {2} more": once for each
/// source, not for each target.
#[test]
fn more_for_two_targets() {
    let ice = |name: &str| {
        with(
            creature(name, 2, 2),
            json!({"abilities": [{"change_cost": {"spells": "any", "who": "opponent", "by": 2,
                "targets": "this"}}]}),
        )
    };
    let bolt = card(
        "Bolt",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": a_creature(), "min": 0, "max": 2}],
            "effects": [{"damage": {"amount": 2, "to": {"target": 0}}}]}}),
    );
    let mut t = table(vec![ice("Ice"), ice("Snow"), bolt])
        .field(A, &["Rock", "Rock", "Rock"])
        .field(B, &["Ice", "Snow", "Bear"])
        .hand(A, &["Bolt"])
        .start();
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    assert_eq!(t.options().len(), 4);
    let (ice, snow, bear) = (t.target("Ice"), t.target("Snow"), t.target("Bear"));
    t.submit(Choice::Target(ice));
    assert!(t.options().contains(&Choice::Target(bear)));
    assert!(!t.options().contains(&Choice::Target(snow)));
    t.submit(Choice::Target(bear));
    t.whatever();
    assert_eq!(tapped(&t), 2);
}

/// Rule 601.2b: an extra cost that can be paid often is offered as often as it
/// can be paid after everything that makes the spell cheaper.
#[test]
fn how_often_with_less() {
    let many = with(
        instant(
            "Many",
            &[],
            json!([{"gain_life": {"amount": {"times_paid": "multikicker"}}}]),
        ),
        json!({"cost": "{1}", "optional_costs": [{"name": "multikicker", "cost": [{"mana": "{2}"}], "repeat": true}]}),
    );
    let cheap = lord("Cheap", json!({"spells": "any", "by": -4}));
    let mut t = table(vec![many, cheap])
        .field(A, &["Cheap", "Rock"])
        .hand(A, &["Many"])
        .start();
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    let mut times = 0;
    while t.asked() == "pay_extra" && t.options().contains(&Choice::Yes) {
        t.yes();
        times += 1;
    }
    assert_eq!(times, 2);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), tapped(&t)), (22, 1));
}

/// Rules 707.10, 118.8d: a copy on the stack is not cast, so it does not use up
/// "the next red spell". And the mana value stays the same, whatever was paid.
#[test]
fn copies_are_not_the_next_spell() {
    let hurry = instant(
        "Hurry",
        &[],
        json!([{"rules_for": {"rules": [{"change_cost": {"spells": {"color": "R"}, "by": -1, "next": true}}]}}]),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let stop = instant(
        "Stop",
        &[json!({"spell": {"mana_value_at_least": 2}})],
        json!([{"counter": {"target": 0}}]),
    );
    let red = with(song("{1}{R}"), json!({"name": "Red"}));
    let mut t = table(vec![hurry, echo, stop, red])
        .field(A, &["Garnet"])
        .field(B, &["Garnet", "Rock"])
        .hand(A, &["Hurry", "Echo", "Red"])
        .hand(B, &["Red", "Stop"])
        .start();
    t.cast_and_resolve(A, "Hurry", &[]);
    t.cast(B, "Red", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "Echo", &[spell]);
    assert_eq!((t.life(A), t.life(B)), (21, 21));
    t.cast(A, "Red", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "Stop", &[spell]);
    assert_eq!(t.life(A), 21);
}

/// "The first creature spell you cast each turn costs {2} less": a spell that
/// was countered counts, one of an opponent does not.
#[test]
fn the_first_spell_each_turn() {
    let first = lord(
        "First",
        json!({"spells": {"type": "creature"}, "by": -2,
            "if": {"not": {"at_least": [{"happened": {"casts_spell": {"what": {"type": "creature"}}}}, 1]}}}),
    );
    let quick = with(ogre("{2}"), json!({"keywords": ["flash"]}));
    let mut t = table(vec![first, quick, no()])
        .field(A, &["First"])
        .field(B, &["Rock", "Rock"])
        .hand(A, &["Ogre", "Ogre"])
        .hand(B, &["Ogre", "No"])
        .start();
    t.cast_and_resolve(B, "Ogre", &[]);
    t.cast(A, "Ogre", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "No", &[spell]);
    t.give_priority(A);
    assert!(!t.castable("Ogre"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(t.castable("Ogre"));
}

/// An enchantment with "whenever ... is activated, you gain life".
fn ear(name: &str, n: i32, when: Json) -> Json {
    let hears = trigger(json!({ "activates": when }), json!([gain(n)]));
    card(name, json!({"types": ["enchantment"], "abilities": [hears]}))
}
fn whale() -> Json {
    with(
        creature("Whale", 5, 5),
        json!({"cost": "{9}", "keywords": [{"cycling": "{0}"}]}),
    )
}
fn cycle(t: &mut Table, p: PlayerId) {
    t.give_priority(p);
    let ability = |c: &&Choice| matches!(c, Choice::Activate { .. });
    t.submit(t.options().iter().find(ability).unwrap().clone());
    t.whatever();
}

/// Rules 602.1, 602.2, 707.10: cycling is an ability that somebody activates.
/// Copies of it are not activated.
#[test]
fn activating_from_the_hand() {
    let echo = instant(
        "Echo",
        &[json!({"ability": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = table(vec![
        whale(),
        echo,
        ear("Any", 1, json!({"who": "any", "not_mana": true})),
        ear("Theirs", 10, json!({"who": "opponent"})),
    ])
    .field(A, &["Any", "Theirs"])
    .hand(A, &["Whale", "Echo"])
    .hand(B, &["Whale"])
    .start();
    cycle(&mut t, A);
    let ability = Target::Object(t.game.stack()[0].id);
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, "Echo", &[ability]);
    // Echo is gone and two cards were drawn.
    assert_eq!((t.life(A), t.hand_size(A)), (21, hand + 1));
    cycle(&mut t, B);
    t.resolve_all();
    assert_eq!(t.life(A), 32);
}

/// Rule 109.2: "an ability of a creature" is about creatures on the battlefield,
/// not about creature cards in a hand.
#[test]
#[ignore = "engine: abilities of creature cards in other zones count as well"]
fn a_card_in_the_hand_is_no_creature() {
    let mut t = table(vec![whale(), ear("Ear", 1, json!({"of": {"type": "creature"}}))])
        .field(A, &["Ear"])
        .hand(A, &["Whale"])
        .start();
    cycle(&mut t, A);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// Rules 107.3, 601.2b: "you may exile any number of white cards from your
/// hand. This spell costs {2} less for each". The spell itself is not in the
/// hand, and a bigger X can be paid like that.
#[test]
fn exiling_cards_for_x() {
    let march = with(
        instant("March", &[], json!([{"gain_life": {"amount": "x"}}])),
        json!({"cost": "{X}{W}", "optional_costs": [
            {"name": "more", "cost": [{"exile": {"what": {"color": "W"}, "from": "hand"}}], "any_number": true}],
            "abilities": [{"change_cost": {"spells": "this", "by": {"times": [-2, {"times_paid": "more"}]}}}]}),
    );
    let white = with(song("{W}"), json!({"name": "White"}));
    let mut t = table(vec![march.clone(), white.clone()])
        .field(A, &["Pearl"])
        .hand(A, &["March"])
        .start();
    t.cast(A, "March", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (20, 0));

    let mut t = table(vec![march, white])
        .field(A, &["Pearl", "Rock"])
        .hand(A, &["March", "White", "White", "Pebble"])
        .start();
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    let most = |t: &Table| {
        t.options()
            .iter()
            .filter_map(|c| match c {
                Choice::Number(n) => Some(*n),
                _ => None,
            })
            .max()
    };
    while t.asked() != "priority" {
        let c = match t.asked().as_str() {
            "pay_mana" => Choice::AutoPay,
            _ => most(&t).map_or_else(|| t.options()[0].clone(), Choice::Number),
        };
        t.submit(c);
    }
    t.resolve_all();
    // Two cards for {4} and {1} from the rock.
    assert_eq!((t.life(A), t.hand_size(A)), (25, 1));
}

/// Rules 601.2g, 601.2h: mana comes first and the other costs later. A creature
/// that was tapped for mana can still be sacrificed, but not tapped again.
#[test]
fn creatures_that_make_mana_and_pay() {
    let elf = with(
        mana_rock("Elf", "{G}"),
        json!({"types": ["creature"], "power": 1, "toughness": 1}),
    );
    let feast = |cost: &str, how: Json, by: i32| {
        with(
            song(cost),
            json!({"optional_costs": [{"name": "fuel", "cost": [how], "any_number": true}],
                "abilities": [{"change_cost": {"spells": "this", "by": {"times": [by, {"times_paid": "fuel"}]}}}]}),
        )
    };
    let all = json!({"what": {"type": "creature"}});
    let start = |spell: Json| {
        let cards = vec![spell, elf.clone()];
        table(cards).field(A, &["Elf", "Elf"]).hand(A, &["Song"]).start()
    };
    let can = |cost: &str, how: Json, by: i32| start(feast(cost, how, by)).castable("Song");
    assert!(!can("{7}", json!({ "sacrifice": all }), -2));
    assert!(!can("{3}", json!({ "tap_others": all }), -1));
    assert!(can("{2}", json!({ "tap_others": all }), -1));

    let mut t = start(feast("{6}", json!({ "sacrifice": all }), -2));
    assert!(t.castable("Song"));
    let id = t.game.player(A).hand[0];
    t.submit(Choice::Cast(id));
    assert_eq!(t.options(), [Choice::Number(2)]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.game.battlefield().len()), (21, 0));
}

/// Rule 107.1b: "cost {X} less, where X is its power" does nothing while the
/// power is negative.
#[test]
#[ignore = "engine: negative power makes the spell cost more"]
fn less_for_negative_power() {
    let boss = with(
        creature("Boss", 1, 5),
        json!({"abilities": [{"change_cost": {"spells": "any", "by": {"times": [-1, {"power_of": "this"}]}}}]}),
    );
    let weak = instant(
        "Weak",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-3, 0]}]}}]),
    );
    let mut t = table(vec![boss, weak, song("{2}")])
        .field(A, &["Boss", "Rock", "Rock"])
        .hand(A, &["Song", "Weak"])
        .start();
    let price = |t: &Table| {
        let is = |w: &&CastOption| t.game.name(w.object) == "Song";
        t.game.view(A).casting.iter().find(is).map(|w| w.mana.to_string())
    };
    assert_eq!(price(&t).as_deref(), Some("{1}"));
    let it = t.target("Boss");
    t.cast_and_resolve(A, "Weak", &[it]);
    assert_eq!(price(&t).as_deref(), Some("{2}"));
}
