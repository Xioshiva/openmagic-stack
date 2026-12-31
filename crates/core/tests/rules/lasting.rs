//! Effects that last for as long as something is true (rule 611.2b), and
//! counters, coins and dice mixed with older rules (122, 701.34, 705, 706).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// Gains control of a creature for as long as something is true.
fn thief(name: &str, cost: Json, until: Json) -> Json {
    with(
        creature(name, 1, 1),
        json!({"abilities": [{"activated": {"cost": cost, "do": {"targets": [{"what": a_creature()}], "effects": [
            {"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": until}}
        ]}}}]}),
    )
}
fn while_mine() -> Json {
    json!({"while_this": {"controller": "you"}})
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn put(kind: &str, count: u32) -> Json {
    instant(
        "Put",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": kind, "count": count}}]),
    )
}
fn owner(t: &Table, name: &str) -> PlayerId {
    t.now(name).controller
}
fn counters(t: &Table, name: &str, kind: &str) -> u32 {
    t.object(name).counters.get(kind).copied().unwrap_or(0)
}

// ---- For as long as ----

/// Rule 611.2b: a thief who is stolen by another one loses what it stole, for
/// good, also when it comes back.
#[test]
fn a_thief_who_is_stolen() {
    let cards = vec![
        thief("Fox", json!([]), while_mine()),
        thief("Rat", json!([]), while_mine()),
        kill(),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Fox"])
        .field(B, &["Rat", "Bear"])
        .hand(A, &["Kill"])
        .start();
    let (fox, rat, bear) = (t.target("Fox"), t.target("Rat"), t.target("Bear"));
    t.activate(A, "Fox", &[bear]);
    t.resolve_all();
    assert_eq!(owner(&t, "Bear"), A);
    t.activate(B, "Rat", &[fox]);
    t.resolve_all();
    assert_eq!((owner(&t, "Fox"), owner(&t, "Bear")), (B, B));
    t.cast_and_resolve(A, "Kill", &[rat]);
    assert_eq!((owner(&t, "Fox"), owner(&t, "Bear")), (A, B));
}

/// Rule 611.2b: two thieves reach for each other. The second ability to
/// resolve does nothing, since its duration is over before it begins.
#[test]
#[ignore = "engine: starts the second effect, which ends the first one"]
fn two_thieves_at_once() {
    let mut t = game(vec![
        thief("Fox", json!([]), while_mine()),
        thief("Rat", json!([]), while_mine()),
    ])
    .field(A, &["Fox"])
    .field(B, &["Rat"])
    .start();
    let (fox, rat) = (t.target("Fox"), t.target("Rat"));
    t.activate(A, "Fox", &[rat]);
    t.activate(B, "Rat", &[fox]);
    t.resolve_all();
    assert_eq!((owner(&t, "Fox"), owner(&t, "Rat")), (B, B));
}

/// Rules 400.7, 611.2b: a thief that is exiled and returns is another one.
/// Losing its abilities or becoming something else changes nothing.
#[test]
fn a_thief_that_changes() {
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let shift = instant(
        "Shift",
        &[a_creature(), a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}},
            {"become_copy": {"what": {"target": 0}, "of": {"target": 1}}}
        ]),
    );
    let mut t = game(vec![
        thief("Fox", json!([]), while_mine()),
        blink,
        shift,
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ])
    .field(A, &["Fox", "Ox"])
    .field(B, &["Bear"])
    .hand(A, &["Shift", "Blink"])
    .start();
    let (fox, bear, ox) = (t.target("Fox"), t.target("Bear"), t.target("Ox"));
    t.activate(A, "Fox", &[bear]);
    t.resolve_all();
    t.cast_and_resolve(A, "Shift", &[fox, ox]);
    assert_eq!((t.all_on_field("Ox").len(), owner(&t, "Bear")), (2, A));
    t.cast_and_resolve(A, "Blink", &[fox]);
    assert_eq!(owner(&t, "Bear"), B);
}

/// "For as long as you control this and it remains tapped." It ends as the
/// thief untaps, also when that happens before the ability resolves.
#[test]
fn for_as_long_as_it_is_tapped() {
    let until = json!({"while_this": {"all": [{"controller": "you"}, "tapped"]}});
    let wake = instant("Wake", &[a_creature()], json!([{"untap": {"target": 0}}]));
    for early in [true, false] {
        let mut t = game(vec![
            thief("Fox", json!(["tap"]), until.clone()),
            wake.clone(),
            creature("Bear", 2, 2),
        ])
        .field(A, &["Fox"])
        .field(B, &["Bear"])
        .hand(B, &["Wake"])
        .start();
        let (fox, bear) = (t.target("Fox"), t.target("Bear"));
        t.activate(A, "Fox", &[bear]);
        if early {
            t.cast(B, "Wake", &[fox]);
        }
        t.resolve_all();
        assert_eq!(owner(&t, "Bear"), if early { B } else { A });
        t.go_to_turn(2, Step::PrecombatMain);
        assert_eq!(owner(&t, "Bear"), if early { B } else { A });
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(owner(&t, "Bear"), B);
    }
}

/// Rules 611.2b, 613.7: two effects give control, one of them for a while. The
/// later one counts as long as it lasts, then the earlier one again.
#[test]
fn control_for_a_while_and_for_good() {
    let take = instant(
        "Take",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![
        thief("Fox", json!([]), while_mine()),
        take,
        kill(),
        creature("Bear", 2, 2),
    ])
    .players(3)
    .field(A, &["Fox"])
    .field(B, &["Bear"])
    .hand(C, &["Take"])
    .hand(B, &["Kill"])
    .start();
    let (fox, bear) = (t.target("Fox"), t.target("Bear"));
    t.cast_and_resolve(C, "Take", &[bear]);
    assert_eq!(owner(&t, "Bear"), C);
    t.activate(A, "Fox", &[bear]);
    t.resolve_all();
    assert_eq!(owner(&t, "Bear"), A);
    t.cast_and_resolve(B, "Kill", &[fox]);
    assert_eq!(owner(&t, "Bear"), C);
}

/// "For as long as you have 20 life or more": the end is noticed at once, and
/// gaining the life again does not help.
#[test]
fn for_as_long_as_you_are_healthy() {
    let until = json!({"while": {"at_least": [{"life_of": "you"}, 20]}});
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [3, 3]}], "until": until}}]),
    );
    let sip = instant(
        "Sip",
        &[],
        json!([{"lose_life": {"amount": 1}}, {"gain_life": {"amount": 5}}]),
    );
    let mut t = game(vec![grow, sip, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Grow", "Sip"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Grow", &[bear]);
    assert_eq!(t.pt("Bear"), (5, 5));
    t.cast_and_resolve(A, "Sip", &[]);
    assert_eq!((t.life(A), t.pt("Bear")), (24, (2, 2)));
}

/// "It's a 3/3 creature for as long as it has a flood counter on it": moving
/// the counter away ends it, and so does leaving the battlefield.
#[test]
fn for_as_long_as_the_counter_is_there() {
    let wake = instant(
        "Wake",
        &[json!({"permanent": {"type": "land"}})],
        json!([
            {"put_counters": {"on": {"target": 0}, "kind": "flood"}},
            {"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [3, 3]}], "until": {"while_it": {"has_counter": "flood"}}}}
        ]),
    );
    let shift = instant(
        "Shift",
        &[json!({"permanent": "any"}), json!({"permanent": "any"})],
        json!([{"move_counters": {"from": {"target": 0}, "to": {"target": 1}}}]),
    );
    let mut t = game(vec![wake, shift, creature("Bear", 2, 2)])
        .field(A, &["Pebble", "Bear"])
        .hand(A, &["Wake", "Shift", "Shift"])
        .start();
    let (land, bear) = (t.target("Pebble"), t.target("Bear"));
    t.cast_and_resolve(A, "Wake", &[land]);
    assert_eq!(t.pt("Pebble"), (3, 3));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Pebble"), (3, 3));
    t.cast_and_resolve(A, "Shift", &[land, bear]);
    assert!(!t.now("Pebble").is(CardType::Creature));
    t.cast_and_resolve(A, "Shift", &[bear, land]);
    assert_eq!(counters(&t, "Pebble", "flood"), 1);
    assert!(!t.now("Pebble").is(CardType::Creature), "it is over for good");
}

/// Rule 800.4a: a player who leaves gives back what a thief took.
#[test]
fn the_owner_of_the_thief_leaves() {
    let mut t = game(vec![thief("Fox", json!([]), while_mine()), creature("Bear", 2, 2)])
        .players(3)
        .field(A, &["Fox"])
        .field(B, &["Bear"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Fox", &[bear]);
    t.resolve_all();
    assert_eq!(owner(&t, "Bear"), A);
    t.leave(A);
    assert_eq!(owner(&t, "Bear"), B);
}

/// Rules 508.4, 506.4: a creature that changes back in the middle of combat is
/// removed from it.
#[test]
fn the_thief_dies_in_combat() {
    let mut t = game(vec![
        thief("Fox", json!([]), while_mine()),
        kill(),
        keywords(creature("Bear", 2, 2), &["haste"]),
    ])
    .field(A, &["Fox"])
    .field(B, &["Bear"])
    .hand(B, &["Kill"])
    .start();
    let (fox, bear) = (t.target("Fox"), t.target("Bear"));
    t.activate(A, "Fox", &[bear]);
    t.resolve_all();
    t.go_to_attackers();
    t.attack(&["Bear"]);
    t.cast(B, "Kill", &[fox]);
    t.resolve_all();
    assert_eq!(owner(&t, "Bear"), B);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
}

// ---- Counters ----

/// Rule 122.5: a counter that cannot be put there is not removed either.
#[test]
#[ignore = "engine: removes the counter"]
fn moving_counters_to_where_none_can_be() {
    let shift = instant(
        "Shift",
        &[a_creature(), a_creature()],
        json!([{"move_counters": {"from": {"target": 0}, "to": {"target": 1}, "kind": "+1/+1", "count": 1}}]),
    );
    let bare = with(
        creature("Bare", 1, 1),
        json!({"abilities": [{"change_counters": {"on": "this", "times": 0}}]}),
    );
    let mut t = game(vec![shift, bare, put("+1/+1", 2), creature("Bear", 2, 2)])
        .field(A, &["Bear", "Bare"])
        .hand(A, &["Put", "Put", "Shift"])
        .start();
    let (bear, bare) = (t.target("Bear"), t.target("Bare"));
    t.cast_and_resolve(A, "Put", &[bear]);
    t.cast_and_resolve(A, "Put", &[bare]);
    assert_eq!(t.pt("Bare"), (1, 1));
    t.cast_and_resolve(A, "Shift", &[bear, bare]);
    assert_eq!((t.pt("Bear"), t.pt("Bare")), ((4, 4), (1, 1)));
}

/// Rules 122.3, 122.5, 614.16: moved counters are put there, so they can be
/// more, set off abilities and meet the opposite ones.
#[test]
fn moved_counters_are_put() {
    let shift = instant(
        "Shift",
        &[a_creature(), a_creature()],
        json!([{"move_counters": {"from": {"target": 0}, "to": {"target": 1}, "kind": "+1/+1", "count": 1}}]),
    );
    let more = enchantment(
        "More",
        json!([
            {"change_counters": {"on": {"type": "creature"}, "kind": "+1/+1", "times": 2}},
            trigger(json!({"gets_counters": {"what": {"type": "creature"}, "kind": "+1/+1"}}), json!([{"gain_life": {"amount": "that_much"}}]))
        ]),
    );
    let hurt = instant(
        "Hurt",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "-1/-1", "count": 3}}]),
    );
    let mut t = game(vec![
        shift,
        more,
        hurt,
        put("+1/+1", 2),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ])
    .field(A, &["Bear", "Ox"])
    .hand(A, &["Put", "Shift", "Hurt", "More"])
    .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.cast_and_resolve(A, "Put", &[bear]);
    t.cast_and_resolve(A, "Hurt", &[ox]);
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(A, "Shift", &[bear, ox]);
    assert_eq!((t.pt("Bear"), t.pt("Ox"), t.life(A)), ((3, 3), (1, 3), 22));
    assert_eq!((counters(&t, "Ox", "+1/+1"), counters(&t, "Ox", "-1/-1")), (0, 1));
}

/// Rules 701.34a, 714.2b, 306.5: proliferating a Saga is a new chapter, and a
/// planeswalker gets loyalty. The last chapter still ends the Saga.
#[test]
fn proliferating_sagas_and_planeswalkers() {
    let chapter = |n: Json| trigger(json!({ "chapter": n }), json!([{"gain_life": {"amount": 10}}]));
    let tale = json!({"name": "Tale", "cost": "{0}", "types": ["enchantment"], "subtypes": ["Saga"],
        "abilities": [chapter(json!([1])), chapter(json!([2])), chapter(json!([3]))]});
    let sage = json!({"name": "Sage", "cost": "{0}", "types": ["planeswalker"], "loyalty": 3, "abilities": [
        {"activated": {"cost": [{"loyalty": -4}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]});
    let grow = instant("Grow", &[], json!(["proliferate"]));
    let mut t = game(vec![tale, sage, grow])
        .hand(A, &["Tale", "Sage", "Grow", "Grow"])
        .start();
    t.cast_and_resolve(A, "Tale", &[]);
    t.cast_and_resolve(A, "Sage", &[]);
    assert_eq!(t.life(A), 30);
    assert!(t.activations("Sage").is_empty());
    for life in [40, 50] {
        t.cast(A, "Grow", &[]);
        t.resolve();
        for name in ["Tale", "Sage"] {
            let what = t.target(name);
            t.submit(Choice::Target(what));
        }
        if t.asked() == "proliferate" {
            t.submit(Choice::Done);
        }
        assert!(t.lives("Tale"), "its ability is still to come");
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
    assert!(t.in_graveyard(A, "Tale"));
    assert_eq!(counters(&t, "Sage", "loyalty"), 5);
    assert_eq!(t.activations("Sage").len(), 1);
}

/// Rules 122.1f, 701.34a, 800.4a: several poisoned players. One of them loses,
/// and the game goes on.
#[test]
fn proliferating_poison_with_three_players() {
    let start = instant(
        "Start",
        &[],
        json!([{"poison": {"who": "each_opponent", "count": 9}}, {"poison": {"who": "you", "count": 1}}]),
    );
    let grow = instant("Grow", &[], json!(["proliferate"]));
    let mut t = game(vec![start, grow, creature("Bear", 2, 2)])
        .players(3)
        .hand(A, &["Start", "Grow"])
        .field(B, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Start", &[]);
    t.cast(A, "Grow", &[]);
    t.resolve();
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Done);
    assert!(t.game.player(B).lost && !t.game.player(C).lost && !t.lives("Bear"));
    assert_eq!(t.game.result(), None);
}

/// Rules 122.2, 122.8: "when this dies, put its counters on target creature"
/// uses what it had last.
#[test]
fn counters_of_what_died() {
    let heir = with(
        creature("Heir", 1, 1),
        json!({"abilities": [{"triggered": {"when": {"dies": "this"}, "do": {
            "targets": [{"what": a_creature()}],
            "effects": [{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": {"counters_on": {"on": "this", "kind": "+1/+1"}}}}]}}}]}),
    );
    let mut t = game(vec![heir, kill(), put("+1/+1", 3), creature("Bear", 2, 2)])
        .field(A, &["Heir", "Bear"])
        .hand(A, &["Put", "Kill"])
        .start();
    let heir = t.target("Heir");
    t.cast_and_resolve(A, "Put", &[heir]);
    t.cast(A, "Kill", &[heir]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (5, 5));
}

// ---- Coins and dice ----

/// Rule 706.6: an ignored roll never happened, so it sets nothing off. Rule
/// 706.2: "5 or more" looks at the result, not at the natural one.
#[test]
fn ignored_rolls_set_nothing_off() {
    let guide = card(
        "Guide",
        json!({"types": ["artifact"], "abilities": [{"roll_extra": "dice"}]}),
    );
    let bell = enchantment(
        "Bell",
        json!([
            trigger(json!({"rolls_dice": {}}), json!([{"gain_life": {"amount": 1}}])),
            trigger(
                json!({"rolls_dice": {"at_least": 5}}),
                json!([{"gain_life": {"amount": 100}}])
            )
        ]),
    );
    let roll = instant("Roll", &[], json!([{"roll_dice": {"sides": 2, "count": 2, "plus": 3}}]));
    let mut t = game(vec![guide, bell, roll])
        .field(A, &["Guide", "Guide", "Bell"])
        .hand(A, &["Roll"; 6])
        .start();
    for _ in 0..6 {
        let (life, before) = (t.life(A), t.log.len());
        t.cast_and_resolve(A, "Roll", &[]);
        let results = t.log[before..].iter().filter_map(|e| match e {
            Event::DiceRolled { result, .. } => Some(*result),
            _ => None,
        });
        let results: Vec<_> = results.collect();
        assert_eq!(results.len(), 2);
        let high = results.iter().filter(|r| **r >= 5).count() as i32;
        assert_eq!(t.life(A) - life, 2 + 100 * high);
    }
}

/// Rules 705.2, 608.2c: each player flips. The one who loses the flip sacrifices.
#[test]
#[ignore = "engine: that_player is nobody for the controller"]
fn every_player_flips() {
    let feud = instant(
        "Feud",
        &[],
        json!([{"flip_coins": {"who": "each_player", "lose": [{"lose_life": {"who": "that_player", "amount": 7}}]}}]),
    );
    let mut t = game(vec![feud]).players(3).hand(A, &["Feud"; 2]).start();
    for _ in 0..2 {
        let before = t.log.len();
        let lives = [A, B, C].map(|p| t.life(p));
        t.cast_and_resolve(A, "Feud", &[]);
        let flips = t.log[before..].iter().filter_map(|e| match e {
            Event::CoinFlipped { player, won } => Some((*player, *won)),
            _ => None,
        });
        let flips: Vec<_> = flips.collect();
        assert_eq!(flips.iter().map(|f| f.0).collect::<Vec<_>>(), [A, B, C]);
        for ((p, won), life) in flips.into_iter().zip(lives) {
            assert_eq!(life - t.life(p), if won { 0 } else { 7 }, "{p:?}");
        }
    }
}

/// Rule 101.4: each player, also the one whose spell it is, may do something.
#[test]
#[ignore = "engine: that_player is nobody for the controller"]
fn every_player_may() {
    let feast = instant(
        "Feast",
        &[],
        json!([{"may": {"who": "each_player", "do": [{"gain_life": {"who": "that_player", "amount": 3}}]}}]),
    );
    let mut t = game(vec![feast]).players(3).hand(A, &["Feast"]).start();
    t.cast(A, "Feast", &[]);
    t.resolve();
    for (p, answer) in [(A, Choice::Yes), (B, Choice::No), (C, Choice::Yes)] {
        assert_eq!(t.player_to_act(), p);
        t.submit(answer);
    }
    assert_eq!([A, B, C].map(|p| t.life(p)), [23, 20, 23]);
}
