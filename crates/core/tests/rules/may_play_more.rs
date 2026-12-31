//! Several rules about what players may cast at once, and those together with
//! morph, X, split cards, taxes and effects that let them play one card
//! (rules 118.9, 601.2, 601.3, 702.37c).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn rock() -> Json {
    mana_rock("Rock", "{C}")
}
fn prism() -> Json {
    mana_rock("Prism", "{W}{U}{B}{R}{G}")
}
/// An enchantment with one such rule for its controller.
fn allows(name: &str, rule: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": [{ "may_play": rule }]}}]}),
    )
}
fn bear(cost: &str) -> Json {
    costs(creature("Bear", 2, 2), cost)
}
fn song(cost: &str) -> Json {
    costs(instant("Song", &[], json!([{"gain_life": {"amount": 1}}])), cost)
}
fn graves(name: &str, more: Json) -> Json {
    let mut rule = json!({"from": "graveyard"});
    rule.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    allows(name, rule)
}
/// "You may pay {W}{U}{B}{R}{G} rather than pay the mana cost for spells you cast".
fn suns() -> Json {
    allows("Suns", json!({"cost": [{"mana": "{W}{U}{B}{R}{G}"}], "by": "suns"}))
}
fn free() -> Json {
    allows("Free", json!({"free": true, "by": "free"}))
}
fn grave(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}
fn by(t: &Table, name: &str, by: &str) -> usize {
    t.ways(name).iter().filter(|w| w.1 == by).count()
}

/// Rule 118.9: a card that may be cast once from the graveyard is still only
/// one, whatever is paid for it.
#[test]
#[ignore = "engine: with another cost the rule is not used up, so it works again and again"]
fn once_for_another_cost() {
    let s = game(vec![graves("Leave", json!({"once": true})), free(), bear("{4}")]);
    let mut t = grave(s, A, &["Bear", "Bear"]).field(A, &["Leave", "Free"]).start();
    t.give_priority(A);
    assert_eq!(by(&t, "Bear", "free"), 2);
    t.cast_by(A, "Bear", "free");
    t.resolve_all();
    t.give_priority(A);
    assert!(!t.castable("Bear"));
}

/// What the spell gets for being cast from there does not depend on the cost.
#[test]
#[ignore = "engine: with another cost the spell does not get what the rule gives"]
fn a_counter_for_another_cost() {
    let gives = json!([{"enters_with": {"counters": [["finality", 1]]}}]);
    let s = game(vec![graves("Leave", json!({ "gives": gives })), free(), bear("{4}")]);
    let mut t = grave(s, A, &["Bear"]).field(A, &["Leave", "Free"]).start();
    t.cast_by(A, "Bear", "free");
    t.resolve_all();
    assert_eq!(t.object("Bear").counters.get("finality"), Some(&1));
}

/// Rule 118.9d: what has to be paid in addition is added to the other cost.
#[test]
#[ignore = "engine: no other cost can be paid if the rule has one in addition"]
fn in_addition_to_another_cost() {
    let s = game(vec![
        graves("Leave", json!({"plus": [{"pay_life": 2}]})),
        suns(),
        prism(),
        bear("{9}"),
    ]);
    let mut t = grave(s, A, &["Bear"]).field(A, &["Leave", "Suns", "Prism"]).start();
    t.give_priority(A);
    assert_eq!(by(&t, "Bear", "suns"), 1);
    t.cast_by(A, "Bear", "suns");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 18);
}

/// The spell is exiled afterwards, also if something else was paid.
#[test]
fn exiled_after_another_cost() {
    let s = game(vec![graves("Leave", json!({"exile_after": true})), free(), song("{4}")]);
    let mut t = grave(s, A, &["Song"]).field(A, &["Leave", "Free"]).start();
    t.cast_by(A, "Song", "free");
    t.resolve_all();
    assert!(t.in_exile("Song"));
}

/// "As though they had flash" is about the spell, whatever is paid for it, and
/// the order of the permanents does not matter.
#[test]
#[ignore = "engine: flash is lost with another cost"]
fn flash_and_another_cost() {
    let quick = allows("Quick", json!({"what": {"type": "creature"}, "flash": true}));
    for field in [["Quick", "Free"], ["Free", "Quick"]] {
        let mut t = game(vec![quick.clone(), free(), bear("{4}")])
            .field(A, &field)
            .hand(A, &["Bear"])
            .start();
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert!(t.castable("Bear"), "{field:?}");
        assert_eq!(by(&t, "Bear", "free"), 1, "{field:?}");
    }
}

/// The same for a permission that has flash itself.
#[test]
#[ignore = "engine: flash is lost with another cost"]
fn flash_from_the_library() {
    let top = allows("Top", json!({"from": "library", "flash": true}));
    let mut t = game(vec![top, free(), bear("{4}")])
        .field(A, &["Top", "Free"])
        .on_top(A, &["Bear", "Bear"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(by(&t, "Bear", "free"), 1);
}

/// Mana of any colour helps with every cost of the spell (ruling for Fist of
/// Suns).
#[test]
#[ignore = "engine: it depends on the order of the permanents"]
fn any_mana_for_another_cost() {
    let any = allows("Any", json!({"any_mana": "color"}));
    for field in [["Any", "Suns"], ["Suns", "Any"]] {
        let rocks = ["Rock"; 5];
        let all: Vec<&str> = field.iter().chain(&rocks).copied().collect();
        let mut t = game(vec![any.clone(), suns(), rock(), bear("{9}")])
            .field(A, &all)
            .hand(A, &["Bear"])
            .start();
        t.give_priority(A);
        assert_eq!(by(&t, "Bear", "suns"), 1, "{field:?}");
    }
}

/// A card that an effect lets a player play, and a rule of a permanent for the
/// same card: both work.
#[test]
#[ignore = "engine: a card that an effect lets them play is not looked for in the rules"]
fn an_effect_and_a_rule_for_one_card() {
    let source = card(
        "Court",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [
                {"exile": {"top_cards": {"count": 1}}},
                {"may_play": {"what": "last", "until": "forever"}}
            ]}}},
            {"rules_for": {"rules": [{"may_play": {"from": "exile", "what": "exiled_with_this", "free": true, "by": "court"}}]}}
        ]}),
    );
    let mut t = game(vec![source, bear("{2}"), rock()])
        .field(A, &["Court", "Rock", "Rock"])
        .on_top(A, &["Bear", "Bear"])
        .start();
    t.activate(A, "Court", &[]);
    t.resolve_all();
    t.give_priority(A);
    assert_eq!(t.ways("Bear").len(), 2);
    t.cast_by(A, "Bear", "court");
    t.resolve_all();
    assert!(t.lives("Bear"));
    assert!(t
        .all_on_field("Rock")
        .iter()
        .all(|r| !t.game.object(*r).unwrap().tapped));
}

/// The other cost is also there while something else resolves: "you may cast
/// target instant card from your graveyard".
#[test]
#[ignore = "engine: only the costs of the card itself are offered while something resolves"]
fn another_cost_while_something_resolves() {
    let target = json!({"card_in": {"zone": "graveyard", "filter": {"type": "instant"}}});
    let again = instant(
        "Again",
        &[target],
        json!([{"cast": {"what": {"target": 0}, "free": false}}]),
    );
    let s = game(vec![costs(again, "{0}"), suns(), prism(), song("{9}")]);
    let mut t = grave(s, A, &["Song"])
        .field(A, &["Suns", "Prism"])
        .hand(A, &["Again"])
        .start();
    let song = t.game.player(A).graveyard[0];
    t.cast(A, "Again", &[Target::Object(song)]);
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
    t.cast_by(A, "Song", "suns");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 702.37c, and rulings for Assemble the Players: a card with morph is a 2/2 creature without a mana value.
#[test]
#[ignore = "engine: a card with morph is not looked at as a face-down spell"]
fn face_down_from_the_graveyard() {
    let angel = with(
        costs(creature("Angel", 4, 5), "{9}"),
        json!({"keywords": [{"morph": [{"mana": "{4}"}]}]}),
    );
    let small = json!({"all": [{"type": "creature"}, {"power_at_most": 2}]});
    let s = game(vec![
        graves("Leave", json!({"what": small, "once": true})),
        angel,
        rock(),
    ]);
    let mut t = grave(s, A, &["Angel", "Angel"])
        .field(A, &["Leave", "Rock", "Rock", "Rock", "Rock", "Rock", "Rock"])
        .start();
    t.give_priority(A);
    assert!(t.castable("Angel"));
    t.cast_by(A, "Angel", "morph");
    t.resolve_all();
    let hidden = t
        .game
        .battlefield()
        .iter()
        .filter(|id| t.game.object(**id).unwrap().face_down.is_some());
    assert_eq!(hidden.count(), 1);
    t.give_priority(A);
    assert!(!t.castable("Angel"));
}

/// Rule 702.81a, 702.133a: retrace and jump-start are additional costs, so
/// another cost can be paid instead of the mana cost.
#[test]
#[ignore = "engine: retrace and jump-start are only there for the mana cost"]
fn jump_start_and_another_cost() {
    for (keyword, by) in [("jump_start", "jump-start"), ("retrace", "retrace")] {
        let song = with(song("{9}"), json!({ "keywords": [keyword] }));
        let cave = card("Cave", json!({"types": ["land"], "abilities": []}));
        let mut t = grave(game(vec![song, suns(), prism(), cave]), A, &["Song"])
            .field(A, &["Suns", "Prism"])
            .hand(A, &["Cave"])
            .start();
        t.give_priority(A);
        assert!(t.castable("Song"), "{by}");
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::CastAs { .. }))
            .unwrap()
            .clone();
        t.submit(c);
        t.whatever();
        t.resolve_all();
        assert_eq!((t.life(A), t.hand_size(A)), (21, 0));
        assert_eq!(t.in_exile("Song"), by == "jump-start");
    }
}

/// Rule 118.9d, and rulings for Bolas's Citadel: taxes have to be paid too,
/// and only one half of a split card counts.
#[test]
fn life_and_a_tax() {
    let rule = json!({"from": "library", "cost": [{"pay_life": {"mana_value_of": "this"}}]});
    let tax = card(
        "Tax",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "by": 1}}]}),
    );
    let half = |name: &str, cost: &str| costs(instant(name, &[], json!([{"gain_life": {"amount": 1}}])), cost);
    let both =
        json!({"name": "Left // Right", "layout": "split", "faces": [half("Left", "{3}"), half("Right", "{5}")]});
    let mut t = game(vec![allows("Top", rule), tax, both, rock(), bear("{2}")])
        .field(A, &["Top", "Tax", "Rock"])
        .on_top(A, &["Left // Right", "Bear"])
        .start();
    t.give_priority(A);
    assert_eq!(t.ways("Left // Right").len(), 2);
    t.cast_by(A, "Left", "");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 18);
    t.give_priority(A);
    assert!(!t.castable("Bear"));
}

/// Rule 903.8: the commander tax is paid even if the mana cost is not.
#[test]
fn a_commander_for_free() {
    let small = allows(
        "Small",
        json!({"what": {"type": "creature"}, "free": true, "by": "free"}),
    );
    let mut t = game(vec![
        small,
        bear("{7}"),
        rock(),
        instant("Zap", &[a_creature()], json!([{"destroy": {"target": 0}}])),
    ])
    .commanders(A, &["Bear"])
    .field(A, &["Small", "Rock", "Rock"])
    .hand(A, &["Zap"])
    .start();
    t.cast_by(A, "Bear", "free");
    t.resolve_all();
    assert!(t
        .all_on_field("Rock")
        .iter()
        .all(|r| !t.game.object(*r).unwrap().tapped));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Zap", &[bear]);
    t.until(|t| t.in_command(A, "Bear").is_some());
    t.give_priority(A);
    t.cast_by(A, "Bear", "free");
    t.whatever();
    t.resolve_all();
    assert!(t.all_on_field("Rock").iter().all(|r| t.game.object(*r).unwrap().tapped));
}

/// What X can be for a spell that costs {X}{C}, with such a rule and six mana.
fn numbers(what: Json) -> Vec<u32> {
    let flood = costs(instant("Flood", &[], json!([{"gain_life": {"amount": "x"}}])), "{X}{C}");
    let mut t = game(vec![
        allows("Top", json!({"from": "library", "what": what})),
        flood,
        rock(),
    ])
    .field(A, &["Top", "Rock", "Rock", "Rock", "Rock", "Rock", "Rock"])
    .on_top(A, &["Flood"])
    .start();
    t.give_priority(A);
    if !t.castable("Flood") {
        return vec![];
    }
    t.cast_by(A, "Flood", "");
    let x = |c: &Choice| match c {
        Choice::Number(n) => *n,
        _ => panic!("{c:?}"),
    };
    let mut open: Vec<_> = t.options().iter().map(x).collect();
    open.sort();
    open
}

/// Rule 601.3a, and a ruling for Glarb: X can make the mana value big enough.
#[test]
#[ignore = "engine: only X = 0 is looked at"]
fn x_makes_it_fit() {
    assert_eq!(numbers(json!({"mana_value_at_least": 4})), [3, 4, 5]);
}

/// A ruling for Lurrus: X must not make the mana value too big.
#[test]
#[ignore = "engine: only X = 0 is looked at, and any X can be chosen then"]
fn x_makes_it_too_big() {
    assert_eq!(numbers(json!({"mana_value_at_most": 2})), [0, 1]);
}

/// An ability that allows one spell, used twice, allows two.
#[test]
#[ignore = "engine: once is counted for the permanent, not for the effect"]
fn the_same_ability_twice() {
    let rule = json!({"may_play": {"from": "graveyard", "once": true}});
    let jar = card(
        "Jar",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [{"mana": "{1}"}], "do": {"effects": [{"rules_for": {"rules": [rule]}}]}}}]}),
    );
    let s = game(vec![jar, song("{0}"), rock()]);
    let mut t = grave(s, A, &["Song", "Song"])
        .field(A, &["Jar", "Rock", "Rock"])
        .start();
    for life in [21, 22] {
        t.activate(A, "Jar", &[]);
        t.resolve_all();
        t.give_priority(A);
        assert!(t.castable("Song"), "{life}");
        t.cast_by(A, "Song", "");
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
    t.give_priority(A);
    assert!(!t.castable("Song"));
}

/// Rule 707.10: a copy was not cast, so it does not get what the spell got
/// for being cast like this.
#[test]
fn a_copy_of_the_spell() {
    let gives = json!([{"enters_with": {"counters": [["finality", 1]]}}]);
    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let s = game(vec![graves("Leave", json!({ "gives": gives })), bear("{0}"), twin]);
    let mut t = grave(s, A, &["Bear"]).field(A, &["Leave"]).hand(A, &["Twin"]).start();
    t.cast_by(A, "Bear", "");
    let spell = t.game.stack().last().unwrap().id;
    t.cast(A, "Twin", &[Target::Object(spell)]);
    t.resolve_all();
    let counters = |id: &ObjectId| t.game.object(*id).unwrap().counters.contains_key("finality");
    let mut found: Vec<bool> = t.all_on_field("Bear").iter().map(counters).collect();
    found.sort();
    assert_eq!(found, [false, true]);
}

/// Rules 101.2 and 601.3: "can't" wins.
#[test]
fn what_is_forbidden() {
    let ban = |name: &str, rule: Json| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": "each_player", "rules": [rule]}}]}),
        )
    };
    let zones = ban("Zones", json!({"cant_cast": {"from": ["graveyard", "library"]}}));
    let slow = ban("Slow", json!({"cast_as_sorcery": "any"}));
    let leave = graves("Leave", json!({"flash": true}));
    for (name, now, later) in [("Zones", false, false), ("Slow", true, false), ("Bear", true, true)] {
        let s = game(vec![leave.clone(), zones.clone(), slow.clone(), bear("{0}")]);
        let mut t = grave(s, A, &["Bear"]).field(A, &["Leave", name]).start();
        t.give_priority(A);
        assert_eq!(t.castable("Bear"), now, "{name}");
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert_eq!(t.castable("Bear"), later, "{name}");
    }
}

/// Lands of others, too, if the rule says so.
#[test]
fn a_land_of_an_opponent() {
    let cave = card("Cave", json!({"types": ["land"], "abilities": []}));
    let s = game(vec![
        graves("Leave", json!({"anyones": true, "once": true})),
        cave,
        bear("{0}"),
    ]);
    let mut t = grave(s, B, &["Cave", "Bear"]).field(A, &["Leave"]).start();
    t.give_priority(A);
    let land = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::PlayLand(_) | Choice::PlayLandAs { .. }));
    let land = land.expect("a land").clone();
    t.submit(land);
    assert_eq!((t.now("Cave").controller, t.object("Cave").owner), (A, B));
    t.give_priority(A);
    assert!(!t.castable("Bear"));
}

/// The rule ends with its permanent, but a spell that was cast with it stays.
#[test]
fn a_permanent_that_pays_for_the_spell() {
    let leave = graves(
        "Leave",
        json!({"plus": [{"sacrifice": {"what": {"type": "enchantment"}}}]}),
    );
    let s = game(vec![leave, bear("{0}")]);
    let mut t = grave(s, A, &["Bear", "Bear"]).field(A, &["Leave"]).start();
    t.cast_by(A, "Bear", "");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Bear") && !t.lives("Leave"));
    t.give_priority(A);
    assert!(!t.castable("Bear"));
}

/// One rule has nothing to do with the other: one land from the graveyard and
/// one spell from the library.
#[test]
fn two_rules_once_each() {
    let top = allows("Top", json!({"from": "library", "once": true}));
    let s = game(vec![graves("Leave", json!({"once": true})), top, bear("{0}")]);
    let mut t = grave(s, A, &["Bear", "Bear"])
        .field(A, &["Leave", "Top"])
        .on_top(A, &["Bear", "Bear"])
        .start();
    for left in [2, 0] {
        t.give_priority(A);
        t.cast_by(A, "Bear", "");
        t.resolve_all();
        t.give_priority(A);
        let ways = t.ways("Bear").len();
        assert!(if left == 0 { ways == 0 } else { ways > 0 }, "{ways}");
    }
    assert_eq!(t.all_on_field("Bear").len(), 2);
}

/// Rule 614.6, ruling for Kess: a spell that goes to the hand is not exiled,
/// and if it is put into the graveyard later, it stays there.
#[test]
fn buyback() {
    let rule = json!({"exile_after": true});
    let song = with(song("{0}"), json!({"keywords": [{"buyback": [{"mana": "{1}"}]}]}));
    let s = game(vec![graves("Leave", rule), song, rock()]);
    let mut t = grave(s, A, &["Song"]).field(A, &["Leave", "Rock"]).start();
    t.cast_by(A, "Song", "");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Song"));
    t.cast_and_resolve(A, "Song", &[]);
    assert!(t.in_graveyard(A, "Song"));
}

/// Playing one of several cards while something resolves: the land counts as
/// the one card, and everything else is the rest.
#[test]
fn one_land_of_three_cards() {
    let effects = json!([
        {"exile": {"top_cards": {"count": 3}}},
        {"cast": {"what": "last", "play": true, "count": 1, "rest": true}},
        {"return_to_hand": "rest"}
    ]);
    let cave = card("Cave", json!({"types": ["land"], "abilities": []}));
    let mut t = game(vec![instant("Dig", &[], effects), cave, bear("{5}")])
        .hand(A, &["Dig"])
        .on_top(A, &["Cave", "Bear", "Cave"])
        .start();
    t.cast(A, "Dig", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.options().len()), ("may_cast", 4));
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_) | Choice::PlayLandAs { .. });
    let land = t.options().iter().find(land).unwrap().clone();
    t.submit(land);
    t.resolve_all();
    assert_eq!((t.all_on_field("Cave").len(), t.hand_size(A)), (1, 2));
}
