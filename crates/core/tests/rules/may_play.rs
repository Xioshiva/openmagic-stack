//! Rules that let a player play cards from unusual places, or for something
//! else than the mana cost (rules 118.9, 601.3).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn rock() -> Json {
    mana_rock("Rock", "{C}")
}
/// An enchantment with one such rule for its controller.
fn allows(rule: Json) -> Json {
    allows_if(rule, json!(null))
}
fn allows_if(rule: Json, cond: Json) -> Json {
    let mut a = json!({"rules_for": {"rules": [{ "may_play": rule }]}});
    if !cond.is_null() {
        a["rules_for"]["if"] = cond;
    }
    card("Leave", json!({"types": ["enchantment"], "abilities": [a]}))
}
fn bear(cost: &str) -> Json {
    costs(creature("Bear", 2, 2), cost)
}
fn song(cost: &str) -> Json {
    costs(instant("Song", &[], json!([{"gain_life": {"amount": 1}}])), cost)
}
fn land(name: &str) -> Json {
    card(name, json!({"types": ["land"], "abilities": []}))
}
fn grave(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}
fn lands(t: &Table) -> usize {
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_) | Choice::PlayLandAs { .. });
    t.options().iter().filter(land).count()
}
fn play_land(t: &mut Table) {
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_) | Choice::PlayLandAs { .. });
    let c = t.options().iter().find(land).unwrap().clone();
    t.submit(c);
}

/// Rule 118.9: only one alternative cost, and X is 0.
#[test]
fn from_the_hand_for_free() {
    let x = costs(
        instant("Flood", &[], json!([{"gain_life": {"amount": {"plus": ["x", 1]}}}])),
        "{X}{5}",
    );
    let loud = with(
        song("{9}"),
        json!({"ways": [{"name": "loud", "cost": [{"mana": "{8}"}]}]}),
    );
    let leave = allows(json!({"from": "hand", "free": true}));
    let mut t = grave(
        game(vec![leave, x, loud, bear("{4}")]).field(A, &["Leave"]),
        A,
        &["Bear"],
    )
    .hand(A, &["Flood", "Song", "Bear"])
    .hand(B, &["Song"])
    .start();
    t.give_priority(A);
    assert_eq!(t.ways("Song").len(), 1);
    assert_eq!(t.ways("Bear").len(), 1);
    t.cast_by(A, "Flood", "");
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.pass();
    assert!(!t.castable("Song"));
}

/// Another cost for spells from wherever they can be cast.
#[test]
fn another_cost_from_anywhere() {
    let rule = json!({"cost": [{"mana": "{2}"}], "by": "suns"});
    let top = card(
        "Top",
        json!({"types": ["enchantment"], "abilities": [{"play_from": {"zone": "graveyard", "what": {"type": "creature"}}}]}),
    );
    let s = game(vec![allows(rule), top, bear("{7}"), song("{7}"), rock()]);
    let mut t = grave(s, A, &["Bear", "Song"])
        .field(A, &["Leave", "Top", "Rock", "Rock"])
        .hand(A, &["Song"])
        .start();
    t.give_priority(A);
    assert_eq!(t.ways("Bear"), [("Bear".into(), "suns".into())]);
    assert_eq!(t.ways("Song"), [("Song".into(), "suns".into())]);
    t.cast_by(A, "Bear", "suns");
    t.resolve_all();
    assert!(t.lives("Bear"));
    assert!(!t.castable("Song"));
}

/// Once each turn, for each permanent that allows it.
#[test]
fn once_each_turn() {
    let rule = json!({"from": "graveyard", "what": {"type": "instant"}, "once": true});
    let s = game(vec![allows(rule), song("{0}")]);
    let mut t = grave(s, A, &["Song", "Song", "Song"])
        .field(A, &["Leave", "Leave"])
        .start();
    for left in [6, 3] {
        t.give_priority(A);
        assert_eq!(t.ways("Song").len(), left);
        t.cast_by(A, "Song", "");
        t.resolve_all();
        // It goes back to the graveyard and could be cast again.
        assert!(t.in_graveyard(A, "Song"));
    }
    t.give_priority(A);
    assert!(!t.castable("Song"));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(t.castable("Song"));
}

/// The same for lands: "play a land or cast a spell".
#[test]
fn one_land_or_one_spell() {
    let rule = json!({"from": "graveyard", "once": true});
    let more = card(
        "More",
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": [{"extra_lands": 3}]}}]}),
    );
    let s = game(vec![
        allows_if(rule, json!("your_turn")),
        more,
        song("{0}"),
        land("Cave"),
    ]);
    let mut t = grave(s, A, &["Cave", "Cave", "Song"])
        .field(A, &["Leave", "More"])
        .hand(A, &["Cave"])
        .start();
    t.give_priority(A);
    assert_eq!(lands(&t), 3);
    let c = t
        .options()
        .iter()
        .rev()
        .find(|c| matches!(c, Choice::PlayLand(_)))
        .unwrap()
        .clone();
    t.submit(c);
    assert!(t.lives("Cave"));
    assert_eq!(lands(&t), 1);
    assert!(!t.castable("Song"));
    play_land(&mut t);
    assert_eq!(lands(&t), 0);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Song"));
}

/// Life instead of mana, as much as the mana value of the spell.
#[test]
fn life_instead_of_mana() {
    let rule = json!({"from": "library", "cost": [{"pay_life": {"mana_value_of": "this"}}]});
    let mut t = game(vec![allows(rule), bear("{4}"), song("{9}"), land("Cave")])
        .field(A, &["Leave"])
        .library_size(A, 0)
        .on_top(A, &["Bear", "Song", "Cave", "Cave"])
        .life(A, 12)
        .start();
    t.cast_by(A, "Bear", "");
    t.resolve_all();
    assert_eq!(t.life(A), 8);
    t.give_priority(A);
    assert!(!t.castable("Song"));
}

/// Costs on top of the usual ones, also of another way to cast it.
#[test]
fn something_in_addition() {
    let rule = json!({"from": "graveyard", "plus": [{"pay_life": 2}], "exile_after": true});
    let loud = with(
        song("{1}"),
        json!({"ways": [{"name": "loud", "cost": [{"mana": "{2}"}]}]}),
    );
    let mut t = grave(game(vec![allows(rule), loud, rock()]), A, &["Song", "Song"])
        .field(A, &["Leave", "Rock", "Rock", "Rock"])
        .start();
    t.cast_by(A, "Song", "loud");
    t.resolve_all();
    assert_eq!(t.life(A), 19);
    assert!(t.in_exile("Song"));
    t.cast_by(A, "Song", "");
    t.resolve_all();
    assert_eq!(t.life(A), 18);
}

/// Whatever is cast like this enters with a counter.
#[test]
fn it_enters_with_a_counter() {
    let gives = json!([{"enters_with": {"counters": [["finality", 1]]}}]);
    let rule = json!({"from": "graveyard", "what": {"type": "creature"}, "gives": gives});
    let mut t = grave(game(vec![allows(rule), bear("{0}")]), A, &["Bear"])
        .field(A, &["Leave"])
        .start();
    t.cast_by(A, "Bear", "");
    t.resolve_all();
    assert_eq!(t.object("Bear").counters.get("finality"), Some(&1));
}

/// Any player can cast small creatures for free at any time.
#[test]
fn for_every_player() {
    let small = json!({"all": [{"type": "creature"}, {"mana_value_at_most": 3}]});
    let a = json!({"rules_for": {"who": "each_player", "rules": [{"may_play": {"what": small, "free": true, "flash": true}}]}});
    let leave = card("Leave", json!({"types": ["enchantment"], "abilities": [a]}));
    let mut t = game(vec![leave, bear("{3}"), costs(creature("Giant", 4, 4), "{4}")])
        .field(A, &["Leave"])
        .hand(B, &["Bear", "Giant"])
        .start();
    t.give_priority(B);
    assert!(!t.castable("Giant"));
    t.cast_by(B, "Bear", "");
    t.resolve_all();
    assert_eq!(t.now("Bear").controller, B);
}

/// Cards of other players, and what may happen only this turn.
#[test]
fn cards_of_others() {
    let rule = json!({"may_play": {"from": "graveyard", "what": {"type": "creature"}, "anyones": true}});
    let spell = instant("Rob", &[], json!([{"rules_for": {"rules": [rule]}}]));
    let mut t = grave(game(vec![spell, bear("{0}")]), B, &["Bear", "Bear"])
        .hand(A, &["Rob"])
        .start();
    t.give_priority(A);
    assert!(!t.castable("Bear"));
    t.cast_and_resolve(A, "Rob", &[]);
    t.cast_by(A, "Bear", "");
    t.resolve_all();
    assert_eq!((t.now("Bear").controller, t.object("Bear").owner), (A, B));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Bear"));
}

/// Rather than pay the mana cost, discard a card with a colour of the spell.
#[test]
fn a_card_instead_of_mana() {
    let same = json!({"shares": {"what": "color", "with": "this"}});
    let rule = json!({"cost": [{"discard": {"what": same}}]});
    let red = |name: &str| costs(creature(name, 1, 1), "{4}{R}");
    let mut t = game(vec![
        allows(rule),
        red("Imp"),
        red("Ogre"),
        costs(creature("Elf", 1, 1), "{4}{G}"),
    ])
    .field(A, &["Leave"])
    .hand(A, &["Imp", "Ogre", "Elf"])
    .start();
    t.give_priority(A);
    assert!(t.castable("Imp") && !t.castable("Elf"));
    t.cast_by(A, "Imp", "");
    assert_eq!(t.options().len(), 1);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Imp") && t.in_graveyard(A, "Ogre"));
}

/// "You may cast spells as though they had flash" is no other way to cast.
#[test]
fn at_any_time() {
    let mut t = game(vec![
        allows(json!({"what": {"type": "creature"}, "flash": true})),
        bear("{0}"),
    ])
    .field(A, &["Leave"])
    .hand(A, &["Bear", "Bear"])
    .start();
    t.give_priority(A);
    assert_eq!(t.ways("Bear").len(), 2);
    t.cast_and_resolve(A, "Bear", &[]);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(t.castable("Bear"));
}

/// The cards that were not cast are `rest`, as after a pick.
#[test]
fn the_others_go_away() {
    let effects = json!([
        {"exile": {"top_cards": {"count": 3}}},
        {"cast": {"what": "last", "spell": {"type": "instant"}, "count": 1, "rest": true}},
        {"put_into_graveyard": "rest"}
    ]);
    let mut t = game(vec![instant("Dig", &[], effects), song("{5}"), bear("{0}")])
        .hand(A, &["Dig"])
        .on_top(A, &["Song", "Bear", "Song"])
        .start();
    t.cast(A, "Dig", &[]);
    t.pass();
    t.pass();
    assert_eq!(t.asked(), "may_cast");
    assert_eq!(t.options().len(), 3);
    let c = t.options()[0].clone();
    t.submit(c);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    assert_eq!(t.game.player(A).graveyard.len(), 4);
}

/// Rule 305.3: "play" is also for lands, but only on their own turn and if they
/// can still play one.
#[test]
fn play_the_card() {
    let effects = json!([{"cast": {"what": {"top_cards": {"count": 1}}, "play": true}}]);
    for (yours, played, asked) in [(true, false, true), (true, true, false), (false, false, false)] {
        let mut t = game(vec![instant("Dig", &[], effects.clone()), land("Cave"), land("Hill")])
            .hand(A, &["Dig", "Hill"])
            .on_top(A, &["Cave"])
            .start();
        if played {
            t.give_priority(A);
            play_land(&mut t);
        }
        if !yours {
            t.go_to_turn(2, Step::Upkeep);
            t.give_priority(A);
        }
        t.cast(A, "Dig", &[]);
        t.resolve();
        assert_eq!(t.asked() == "may_cast", asked);
        if asked {
            play_land(&mut t);
            t.resolve_all();
            assert!(t.lives("Cave"));
            t.give_priority(A);
            assert_eq!(lands(&t), 0);
        }
    }
}
