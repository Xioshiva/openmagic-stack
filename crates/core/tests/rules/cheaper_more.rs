//! Emerge, harmonize, encore and ripple with other costs, X, taxes, convoke,
//! copies, commanders, players who leave and spells that are countered
//! (rules 601.2f, 702.60, 702.119, 702.141, 702.180).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn has(c: Json, keywords: Json) -> Json {
    with(c, json!({ "keywords": keywords }))
}
fn rock() -> Json {
    mana_rock("Rock", "{C}")
}
fn bear(cost: &str) -> Json {
    costs(creature("Bear", 2, 2), cost)
}
/// It costs 9, and its emerge cost is 6.
fn crab() -> Json {
    has(
        costs(creature("Crab", 5, 5), "{9}"),
        json!([{"emerge": [{"mana": "{6}"}]}]),
    )
}
fn gain() -> Json {
    json!([{"gain_life": {"amount": 1}}])
}
fn rocks(n: usize, more: &[&'static str]) -> Vec<&'static str> {
    more.iter().copied().chain(std::iter::repeat_n("Rock", n)).collect()
}
fn untapped(t: &Table) -> usize {
    let all = t.all_on_field("Rock");
    all.iter().filter(|r| !t.game.object(**r).unwrap().tapped).count()
}
fn grave(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}

/// Rules 601.2f and 903.8: the total cost gets less, with the commander tax.
#[test]
fn emerge_from_the_command_zone() {
    let zap = instant("Zap", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![crab(), bear("{7}"), zap, rock()])
        .commanders(A, &["Crab"])
        .field(A, &rocks(3, &["Bear", "Bear"]))
        .hand(A, &["Zap"])
        .start();
    t.cast_by(A, "Crab", "emerge");
    t.whatever();
    t.resolve_all();
    assert_eq!(untapped(&t), 3);
    let crab = t.target("Crab");
    t.cast_and_resolve(A, "Zap", &[crab]);
    t.until(|t| t.in_command(A, "Crab").is_some());
    t.give_priority(A);
    t.cast_by(A, "Crab", "emerge");
    t.whatever();
    t.resolve_all();
    assert_eq!(untapped(&t), 2);
}

/// Rule 601.2f: a kicker is a part of the total cost.
#[test]
fn emerge_and_kicker() {
    let crab = with(crab(), json!({"kicker": "{3}"}));
    let mut t = game(vec![crab, bear("{8}"), rock()])
        .field(A, &rocks(1, &["Bear"]))
        .hand(A, &["Crab"])
        .start();
    t.cast_by(A, "Crab", "emerge");
    while t.asked() != "pay_extra" {
        t.submit(t.options()[0].clone());
    }
    t.yes();
    t.whatever();
    assert!(!t.lives("Bear"));
    assert_eq!(untapped(&t), 0);
    t.resolve_all();
    assert!(t.object("Crab").cast.kicked());
}

/// Two costs need two creatures, and only one of them counts.
#[test]
fn emerge_and_another_sacrifice() {
    let cost = json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]});
    let mut t = game(vec![
        with(crab(), cost),
        bear("{4}"),
        costs(creature("Imp", 1, 1), "{1}"),
        rock(),
    ])
    .field(A, &rocks(5, &["Bear", "Imp"]))
    .hand(A, &["Crab"])
    .start();
    t.cast_by(A, "Crab", "emerge");
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Bear") && !t.lives("Imp"));
    assert!([0, 3].contains(&untapped(&t)), "{}", untapped(&t));
}

/// A ruling for emerge: the creature is still there while the cost is
/// determined, but not when the spell has been cast.
#[test]
fn the_creature_helps_one_last_time() {
    let elf = with(
        costs(creature("Elf", 1, 1), "{2}"),
        json!({"abilities": [
            {"change_cost": {"spells": {"type": "creature"}, "by": -1}},
            {"rules_for": {"rules": [{"may_play": {"what": {"type": "creature"}, "flash": true}}]}},
            {"triggered": {"when": {"casts_spell": {"by": "you"}}, "do": {"effects": [{"gain_life": {"amount": 5}}]}}}
        ]}),
    );
    let mut t = game(vec![crab(), elf, rock()])
        .field(A, &rocks(3, &["Elf"]))
        .hand(A, &["Crab"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.cast_by(A, "Crab", "emerge");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Crab"));
    assert_eq!((untapped(&t), t.life(A)), (0, 20));
}

/// Rule 601.2h: costs are paid in any order, so a creature can be tapped for
/// convoke and be sacrificed then.
#[test]
fn emerge_and_convoke() {
    let crab = has(
        costs(creature("Crab", 5, 5), "{9}"),
        json!([{"emerge": [{"mana": "{6}"}]}, "convoke"]),
    );
    let mut t = game(vec![crab, bear("{5}"), rock()])
        .field(A, &["Bear"])
        .hand(A, &["Crab"])
        .start();
    t.give_priority(A);
    assert!(t.castable("Crab"));
}

/// Another way to pay for something from the graveyard, and what that costs
/// in addition (rule 118.9d).
#[test]
fn emerge_from_the_graveyard() {
    let leave = card(
        "Leave",
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": [{"may_play": {"from": "graveyard", "plus": [{"pay_life": 2}], "once": true}}]}}]}),
    );
    let s = game(vec![crab(), bear("{6}"), leave]);
    let mut t = grave(s, A, &["Crab", "Crab"])
        .field(A, &["Leave", "Bear", "Bear"])
        .start();
    t.cast_by(A, "Crab", "emerge");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Crab"));
    assert_eq!((t.life(A), t.all_on_field("Bear").len()), (18, 1));
    t.give_priority(A);
    assert!(!t.castable("Crab"));
}

fn wave(name: &str, cost: &str, harmonize: &str, effects: Json) -> Json {
    has(
        costs(instant(name, &[], effects), cost),
        json!([{"harmonize": [{ "mana": harmonize }]}]),
    )
}

/// Rule 601.2f: X is generic mana, too, so a creature can pay for it.
#[test]
fn harmonize_with_x() {
    let song = wave("Song", "{X}{9}", "{X}{C}", json!([{"gain_life": {"amount": "x"}}]));
    let s = game(vec![song, creature("Ogre", 4, 4), rock()]);
    let mut t = grave(s, A, &["Song"]).field(A, &rocks(3, &["Ogre"])).start();
    t.give_priority(A);
    let ways: Vec<_> = t
        .options()
        .iter()
        .filter(|c| matches!(c, Choice::CastAs { .. } | Choice::Cast(_)))
        .cloned()
        .collect();
    assert_eq!(ways.len(), 2);
    t.submit(ways[1].clone());
    while t.asked() != "choose_x" {
        t.submit(t.options()[0].clone());
    }
    assert!(t.options().contains(&Choice::Number(6)), "{:?}", t.options());
    assert!(!t.options().contains(&Choice::Number(7)));
    t.submit(Choice::Number(6));
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), untapped(&t)), (26, 0));
}

/// Rule 702.180a: it is exiled "any time it would leave the stack".
#[test]
fn harmonize_and_leave_the_stack() {
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let back = instant(
        "Back",
        &[json!({"spell": "any"})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    for name in ["No", "Back"] {
        let s = game(vec![wave("Song", "{9}", "{0}", gain()), no.clone(), back.clone()]);
        let mut t = grave(s, A, &["Song"]).hand(B, &[name]).start();
        t.cast_by(A, "Song", "harmonize");
        let song = t.game.stack().last().unwrap().id;
        t.cast(B, name, &[Target::Object(song)]);
        t.resolve_all();
        assert!(t.in_exile("Song"), "{name}");
        assert_eq!(t.life(A), 20);
    }
}

/// One creature is tapped for one thing only.
#[test]
fn harmonize_and_convoke() {
    let song = has(
        costs(instant("Song", &[], gain()), "{9}"),
        json!([{"harmonize": [{"mana": "{4}"}]}, "convoke"]),
    );
    for (field, works) in [(vec!["Ogre"], false), (vec!["Ogre", "Imp"], true)] {
        let s = game(vec![song.clone(), creature("Ogre", 3, 3), creature("Imp", 1, 1)]);
        let mut t = grave(s, A, &["Song"]).field(A, &field).start();
        t.give_priority(A);
        assert_eq!(t.castable("Song"), works, "{field:?}");
    }
}

/// The power that counts is the one now, and taxes come first.
#[test]
fn harmonize_with_a_changed_creature() {
    let banner = card(
        "Banner",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"type": "creature"}, "gives": [{"add_pt": [2, 2]}]}},
            {"change_cost": {"spells": "any", "by": 1}}
        ]}),
    );
    let s = game(vec![
        wave("Song", "{9}", "{4}", gain()),
        creature("Imp", 1, 1),
        banner,
        rock(),
    ]);
    let mut t = grave(s, A, &["Song"]).field(A, &rocks(2, &["Imp", "Banner"])).start();
    t.give_priority(A);
    let way = t
        .options()
        .iter()
        .rfind(|c| matches!(c, Choice::CastAs { .. } | Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(way);
    t.whatever();
    assert!(t.object("Imp").tapped);
    assert_eq!(untapped(&t), 0);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Only from the graveyard, and only the player whose card it is.
#[test]
fn harmonize_is_for_the_graveyard() {
    let s = game(vec![wave("Song", "{9}", "{0}", gain())]);
    let mut t = grave(s, B, &["Song"]).hand(A, &["Song"]).start();
    t.give_priority(A);
    assert!(!t.castable("Song"));
}

fn ghost(more: Json) -> Json {
    with(
        has(creature("Ghost", 1, 1), json!([{"encore": [{"mana": "{0}"}]}])),
        json!({ "abilities": more }),
    )
}
fn encore(t: &mut Table, p: PlayerId) {
    t.give_priority(p);
    let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == "Ghost");
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
    while t.asked() != "priority" {
        t.whatever();
    }
}

/// The tokens enter at the same time, so each sees the other one.
#[test]
#[ignore = "engine: they enter one after the other"]
fn encore_tokens_enter_together() {
    let see = trigger(json!({"enters": {"all": [{"type": "creature"}, "other"]}}), gain());
    let s = game(vec![ghost(json!([see]))]).players(3);
    let mut t = grave(s, A, &["Ghost"]).start();
    encore(&mut t, A);
    t.resolve_all();
    assert_eq!(t.all_on_field("Ghost").len(), 2);
    assert_eq!(t.life(A), 22);
}

/// Everything about the tokens is also true for the additional ones.
#[test]
fn twice_as_many_encore_tokens() {
    let twice = card(
        "Twice",
        json!({"types": ["enchantment"], "abilities": [{"change_tokens": {"times": 2}}]}),
    );
    let s = game(vec![ghost(json!([])), twice]).players(3);
    let mut t = grave(s, A, &["Ghost"]).field(A, &["Twice"]).start();
    encore(&mut t, A);
    t.resolve_all();
    assert_eq!(t.all_on_field("Ghost").len(), 4);
    t.go_to_attackers();
    t.whatever();
    t.until(|t| t.life(B) + t.life(C) < 40);
    assert_eq!((t.life(B), t.life(C)), (18, 18));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Ghost"));
}

/// A ruling for encore: opponents who left are not counted.
#[test]
fn encore_after_a_player_left() {
    let s = game(vec![ghost(json!([]))]).players(4);
    let mut t = grave(s, A, &["Ghost"]).start();
    encore(&mut t, A);
    t.leave(C);
    t.resolve_all();
    assert_eq!(t.all_on_field("Ghost").len(), 2);
}

/// Rulings for encore: a token that somebody else controls is not sacrificed,
/// and a copy of a token has neither haste nor an end.
#[test]
fn an_encore_token_is_stolen_or_copied() {
    let rob = instant(
        "Rob",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    for (p, name) in [(B, "Rob"), (A, "Twin")] {
        let s = game(vec![ghost(json!([])), rob.clone(), twin.clone()]);
        let mut t = grave(s, A, &["Ghost"]).hand(p, &[name]).start();
        encore(&mut t, A);
        t.resolve_all();
        let token = t.target("Ghost");
        t.cast_and_resolve(p, name, &[token]);
        let quick = |t: &Table, id: ObjectId| t.game.characteristics(id).unwrap().has(&Keyword::Haste);
        assert_eq!(t.all_on_field("Ghost").iter().filter(|id| quick(&t, **id)).count(), 1);
        if name == "Twin" {
            t.go_to_attackers();
            t.whatever();
        }
        t.go_to_turn(2, Step::Upkeep);
        let left = t.all_on_field("Ghost");
        assert_eq!(left.len(), 1, "{name}");
        assert_eq!(quick(&t, left[0]), name == "Rob");
    }
}

/// Rule 903.9a: the card that was exiled for the cost can go to the command
/// zone, and the tokens are still copies of it.
#[test]
fn encore_of_a_commander() {
    let zap = instant("Zap", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![costs(ghost(json!([])), "{0}"), zap])
        .commanders(A, &["Ghost"])
        .hand(A, &["Zap"])
        .start();
    t.cast_commander(A, "Ghost");
    t.resolve_all();
    let ghost = t.target("Ghost");
    t.cast(A, "Zap", &[ghost]);
    t.resolve();
    while t.asked() != "priority" {
        t.no();
    }
    assert!(t.in_graveyard(A, "Ghost"));
    encore(&mut t, A);
    assert!(t.in_command(A, "Ghost").is_some());
    t.resolve_all();
    assert_eq!(t.pt("Ghost"), (1, 1));
}

/// Only when a sorcery could be cast.
#[test]
fn encore_takes_time() {
    let s = game(vec![ghost(json!([]))]);
    let mut t = grave(s, A, &["Ghost"]).start();
    let offered = |t: &Table| t.options().iter().any(|c| matches!(c, Choice::Activate { .. }));
    t.give_priority(A);
    assert!(offered(&t));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!offered(&t));
}

fn surge(cost: &str, keywords: Json) -> Json {
    has(costs(instant("Surge", &[], gain()), cost), keywords)
}
fn rippling(t: &mut Table) {
    t.cast(A, "Surge", &[]);
    t.resolve();
}

/// Rule 603.10 and the rulings for abilities that trigger on casting: the
/// spell can be gone, its name is still known.
#[test]
fn ripple_of_a_countered_spell() {
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![surge("{0}", json!([{"ripple": 4}])), no, rock()])
        .hand(A, &["Surge"])
        .hand(B, &["No"])
        .library_size(A, 0)
        .on_top(A, &["Rock", "Surge"])
        .start();
    t.cast(A, "Surge", &[]);
    let spell = t.game.stack()[0].id;
    t.cast(B, "No", &[Target::Object(spell)]);
    t.resolve();
    assert!(t.in_graveyard(A, "Surge"));
    t.resolve();
    t.yes();
    assert_eq!(t.asked(), "may_cast");
    let c = t.options()[0].clone();
    t.submit(c);
    t.until(|t| t.game.stack().is_empty());
    assert_eq!(t.life(A), 21);
}

/// Rule 702.60b: each ripple triggers by itself, also one that the spell got
/// from something else.
#[test]
fn ripple_twice() {
    let stone = card(
        "Stone",
        json!({"types": ["artifact"], "abilities": [{"rules_for": {"rules": [{"spells_gain": {"what": "any", "gives": [{"add_keyword": {"ripple": 4}}]}}]}}]}),
    );
    for (keywords, field, found) in [
        (json!([{"ripple": 4}, {"ripple": 2}]), vec![], 2),
        (json!([{"ripple": 2}]), vec!["Stone"], 2),
        (json!([]), vec!["Stone"], 1),
    ] {
        let mut t = game(vec![surge("{0}", keywords.clone()), stone.clone()])
            .field(A, &field)
            .hand(A, &["Surge"])
            .start();
        t.cast(A, "Surge", &[]);
        while t.asked() != "priority" {
            t.submit(t.options()[0].clone());
        }
        assert_eq!(t.game.stack().len(), 1 + found, "{keywords} {field:?}");
    }
}

/// Nothing is revealed if the player does not want to.
#[test]
fn no_ripple() {
    let mut t = game(vec![surge("{0}", json!([{"ripple": 4}])), rock()])
        .hand(A, &["Surge"])
        .library_size(A, 0)
        .on_top(A, &["Rock", "Surge", "Rock"])
        .start();
    let before = t.game.player(A).library.clone();
    rippling(&mut t);
    t.no();
    t.resolve_all();
    assert_eq!(t.game.player(A).library, before);
    assert_eq!(t.life(A), 21);
}

/// Both of them are cast, taxes are paid, and the one that is too much goes
/// to the bottom with the rest.
#[test]
fn ripple_with_a_tax() {
    let tax = card(
        "Tax",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "by": 1}}]}),
    );
    let mut t = game(vec![surge("{0}", json!([{"ripple": 4}])), tax, bear("{0}"), rock()])
        .field(A, &rocks(2, &["Tax"]))
        .hand(A, &["Surge"])
        .library_size(A, 0)
        .on_top(A, &["Surge", "Bear", "Surge", "Bear", "Rock"])
        .start();
    rippling(&mut t);
    t.yes();
    t.until(|t| t.game.stack().is_empty());
    assert_eq!((t.life(A), untapped(&t)), (22, 0));
    let names: Vec<String> = t.game.player(A).library.iter().map(|c| t.game.name(*c)).collect();
    assert_eq!(names.len(), 4, "{names:?}");
    assert_eq!(names.iter().filter(|n| *n == "Surge").count(), 1);
}

/// A ruling for ripple with split cards: either half of the same card.
#[test]
fn ripple_and_split_cards() {
    let half = |name: &str| costs(instant(name, &[], gain()), "{0}");
    let both = json!({"name": "Left // Right", "layout": "split", "faces": [half("Left"), half("Right")]});
    let stone = card(
        "Stone",
        json!({"types": ["artifact"], "abilities": [{"rules_for": {"rules": [{"spells_gain": {"what": "any", "gives": [{"add_keyword": {"ripple": 4}}]}}]}}]}),
    );
    let mut t = game(vec![both, stone, rock()])
        .field(A, &["Stone"])
        .hand(A, &["Left // Right"])
        .library_size(A, 0)
        .on_top(A, &["Left // Right", "Rock"])
        .start();
    t.cast_by(A, "Left", "");
    t.resolve();
    t.yes();
    assert_eq!(t.asked(), "may_cast");
    assert_eq!(t.options().len(), 3);
}
