//! Keywords from `keywords.json` mixed with older rules: countered spells,
//! stolen and copied creatures, cards that come back, lost abilities and
//! several instances of the same keyword (rule 702).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Something with one keyword, such as `"exalted"` or `{"bushido": 1}`.
fn has(c: Json, keyword: Json) -> Json {
    with(c, json!({ "keywords": [keyword] }))
}
fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn subtype(c: Json, s: &str) -> Json {
    with(c, json!({ "subtypes": [s] }))
}
fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
/// A free instant that gives its controller 1 life.
fn song(name: &str) -> Json {
    instant(name, &[], json!([gain(1)]))
}
fn bolt(name: &str) -> Json {
    instant(
        name,
        &[json!("any_target")],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    )
}
fn on_creature(name: &str, effect: Json) -> Json {
    instant(name, &[a_creature()], json!([effect]))
}
fn gives(name: &str, gives: Json, until: &str) -> Json {
    on_creature(
        name,
        json!({"modify": {"what": {"target": 0}, "gives": gives, "until": until}}),
    )
}
fn kill() -> Json {
    on_creature("Kill", json!({"destroy": {"target": 0}}))
}
fn steal() -> Json {
    gives("Steal", json!(["gain_control"]), "forever")
}
fn blank() -> Json {
    gives("Blank", json!(["lose_all_abilities"]), "end_of_turn")
}
/// Exiles a creature and brings it back at once.
fn blink() -> Json {
    instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
fn no() -> Json {
    instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]))
}
fn clone() -> Json {
    with(
        creature("Clone", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    )
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// Taps for six mana.
fn vault() -> Json {
    mana_rock("Vault", "{C}{C}{C}{C}{C}{C}")
}
fn walker(name: &str) -> Json {
    card(name, json!({"types": ["planeswalker"], "loyalty": 9, "abilities": []}))
}

fn counters(t: &Table, name: &str, kind: &str) -> u32 {
    t.object(name).counters.get(kind).copied().unwrap_or(0)
}
fn in_grave(t: &Table, p: PlayerId, name: &str) -> ObjectId {
    let all = &t.game.player(p).graveyard;
    *all.iter().find(|c| t.game.name(**c) == name).expect(name)
}
/// The only ability of a card that can be used from the hand or a graveyard.
fn use_card(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let of = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == name);
    let found = t.options().iter().find(of).expect("it can be used").clone();
    t.submit(found);
}
fn usable(t: &Table, name: &str) -> bool {
    let of = |c: &Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == name);
    t.options().iter().any(of)
}
/// The spell or ability on top of the stack.
fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
/// Copies A's creature with this name for A.
fn copy_it(t: &mut Table, name: &str) -> ObjectId {
    let of = t.on_field(name);
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(of));
    let all = t.all_on_field(name);
    *all.iter().find(|i| **i != of).expect("there are two now")
}

// ---- When a spell is cast ----

/// Rules 702.40a, 707.10: the copies come even if the spell itself is countered
/// first, and later spells do not count. Copies were not cast.
#[test]
fn storm_after_the_spell_is_gone() {
    let mut t = game(vec![song("Song"), has(song("Grapes"), json!("storm")), no()])
        .hand(A, &["Song", "Grapes", "Grapes"])
        .hand(B, &["No"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    t.cast(A, "Grapes", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[spell]);
    t.resolve();
    assert!(t.in_graveyard(A, "Grapes"));
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 1 + 1);
    // Song, Grapes and No were cast before.
    t.cast_and_resolve(A, "Grapes", &[]);
    assert_eq!(t.life(A), 22 + 1 + 3);
}

/// Rules 702.40a, 707.10c: new targets for each copy alone.
#[test]
fn storm_with_targets() {
    let mut t = game(vec![song("Song"), has(bolt("Sparks"), json!("storm"))])
        .players(3)
        .hand(A, &["Song", "Song", "Sparks"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_and_resolve(A, "Song", &[]);
    t.cast(A, "Sparks", &[Target::Player(B)]);
    t.resolve();
    let mut asked = 0;
    while t.asked() == "new_target" {
        t.submit(Choice::Target(Target::Player(if asked == 0 { C } else { B })));
        asked += 1;
    }
    assert_eq!((asked, t.game.stack().len()), (2, 3));
    t.resolve_all();
    assert_eq!((t.life(B), t.life(C)), (18, 19));
}

/// Rules 702.85a, 608.2h, 202.3e: the mana value includes X, also if the spell
/// was countered in the meantime.
#[test]
fn cascade_with_x_after_the_spell_is_gone() {
    let mut t = game(vec![
        vault(),
        has(costs(song("Flood"), "{X}{1}"), json!("cascade")),
        no(),
        costs(creature("Giant", 5, 5), "{4}"),
        costs(creature("Bear", 2, 2), "{3}"),
    ])
    .field(A, &["Vault"])
    .hand(A, &["Flood"])
    .hand(B, &["No"])
    .on_top(A, &["Giant", "Bear"])
    .start();
    t.give_priority(A);
    let flood = t.game.player(A).hand[0];
    t.submit(Choice::Cast(flood));
    t.submit(Choice::Number(3));
    t.whatever();
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[spell]);
    t.resolve();
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
    let bear = t.options()[0].clone();
    assert!(matches!(bear, Choice::Cast(id) if t.game.name(id) == "Bear"));
    t.submit(bear);
    t.resolve_all();
    assert!(t.lives("Bear") && t.game.exile().is_empty());
}

/// Rule 702.85a: a spell cast because of cascade is cast, so its own cascade
/// triggers. With nothing to find, the library is only shuffled around.
#[test]
fn cascade_into_cascade() {
    let mut t = game(vec![
        vault(),
        has(costs(song("Wave"), "{3}"), json!("cascade")),
        has(costs(song("Ripple"), "{2}"), json!("cascade")),
        costs(song("Drop"), "{1}"),
    ])
    .field(A, &["Vault"])
    .library_size(A, 2)
    .on_top(A, &["Ripple", "Pebble", "Drop"])
    .hand(A, &["Wave"])
    .start();
    t.cast(A, "Wave", &[]);
    for _ in 0..2 {
        t.resolve();
        assert_eq!(t.asked(), "may_cast");
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.game.player(A).library.len()), (23, 3));

    let mut t = game(vec![vault(), has(costs(song("Wave"), "{3}"), json!("cascade"))])
        .field(A, &["Vault"])
        .hand(A, &["Wave"])
        .start();
    t.cast_and_resolve(A, "Wave", &[]);
    assert_eq!((t.life(A), t.game.player(A).library.len()), (21, 10));
    assert!(t.game.exile().is_empty());
}

/// Rules 702.78a, 302.6: tapping for conspire is no {T} ability, so creatures
/// that just came can do it. Each shares a colour with the spell, not with the
/// other one. A colourless spell shares none.
#[test]
fn conspire_with_new_creatures() {
    let color = |c: Json, colors: &[&str]| with(c, json!({ "colors": colors }));
    let mut t = game(vec![
        color(has(song("Plot"), json!("conspire")), &["U", "R"]),
        has(song("Void"), json!("conspire")),
        color(creature("Merrow", 1, 1), &["U"]),
        color(creature("Goblin", 1, 1), &["R"]),
        color(creature("Elf", 1, 1), &["G"]),
    ])
    .hand(A, &["Merrow", "Goblin", "Elf", "Plot", "Void", "Plot"])
    .start();
    for name in ["Merrow", "Elf"] {
        t.cast_and_resolve(A, name, &[]);
    }
    t.cast_and_resolve(A, "Plot", &[]);
    assert_eq!(t.life(A), 21, "only one creature shares a colour");
    t.cast_and_resolve(A, "Goblin", &[]);
    t.cast_and_resolve(A, "Void", &[]);
    assert_eq!(t.life(A), 22);
    t.cast(A, "Plot", &[]);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 24);
    assert!(t.object("Merrow").tapped && t.object("Goblin").tapped && !t.object("Elf").tapped);
}

/// Rules 702.153a, 702.56a: a creature with less power is not enough, and a
/// spell that was not paid for again triggers nothing.
#[test]
fn casualty_and_replicate_without_paying() {
    let mut t = game(vec![
        has(song("Toll"), json!({"casualty": 2})),
        has(song("Echoes"), json!({"replicate": "{1}"})),
        creature("Rat", 1, 1),
        vault(),
    ])
    .field(A, &["Rat", "Vault"])
    .hand(A, &["Toll", "Echoes"])
    .start();
    t.cast(A, "Toll", &[]);
    assert_eq!((t.asked(), t.game.stack().len()), ("priority".into(), 1));
    t.resolve_all();
    t.cast(A, "Echoes", &[]);
    t.no();
    t.whatever();
    assert_eq!(t.game.stack().len(), 1);
}

// ---- Costs ----

/// Rules 702.41a, 702.41b, 118.7c: affinity takes away generic mana only, and
/// two kinds of it add up.
#[test]
fn affinity_stops_at_coloured_mana() {
    let relic = card("Relic", json!({"types": ["artifact"]}));
    let forge = with(
        costs(song("Forge"), "{4}{U}"),
        json!({"keywords": [{"affinity": {"type": "artifact"}}, {"affinity": {"type": "creature"}}]}),
    );
    let table = |field: &[&str]| {
        game(vec![
            relic.clone(),
            forge.clone(),
            creature("Bear", 2, 2),
            mana_rock("Pearl", "{U}"),
        ])
        .field(A, field)
        .hand(A, &["Forge"])
        .start()
    };
    assert!(!table(&["Relic", "Relic", "Relic", "Relic", "Relic", "Relic"]).castable("Forge"));
    assert!(!table(&["Relic", "Bear", "Pearl"]).castable("Forge"));
    // The Pearl counts as an artifact and pays the blue mana.
    assert!(table(&["Relic", "Bear", "Bear", "Pearl"]).castable("Forge"));
}

/// Rule 702.125b: players who have left do not count.
#[test]
fn undaunted_after_a_player_left() {
    let stand = has(costs(song("Stand"), "{3}"), json!("undaunted"));
    let mut t = game(vec![stand]).players(4).hand(A, &["Stand"]).start();
    assert!(t.castable("Stand"));
    t.leave(C);
    assert!(!t.castable("Stand"));
}

/// Rules 702.27a, 608.2b, 702.34a: buyback works only as the spell resolves. A
/// spell that is countered, has no legal target or goes to exile does not
/// come back.
#[test]
fn buyback_that_fails() {
    let zap = instant(
        "Zap",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let zap = with(zap, json!({"keywords": [{"buyback": "{1}"}]}));
    let relic = with(
        has(song("Hymn"), json!({"buyback": "{1}"})),
        json!({"ways": [{"name": "flashback", "cost": "{0}", "from": "graveyard", "exile_after": true}]}),
    );
    let start = || {
        game(vec![
            zap.clone(),
            relic.clone(),
            vault(),
            creature("Bear", 2, 2),
            kill(),
            no(),
        ])
        .field(A, &["Vault", "Vault"])
        .field(B, &["Bear"])
        .hand(A, &["Zap", "Hymn"])
        .hand(B, &["Kill", "No"])
        .start()
    };
    let cast = |t: &mut Table| {
        let bear = t.on_field("Bear");
        t.give_priority(A);
        let zap = *t
            .game
            .player(A)
            .hand
            .iter()
            .find(|c| t.game.name(**c) == "Zap")
            .unwrap();
        t.submit(Choice::Cast(zap));
        while t.asked() != "priority" {
            let next = match t.asked().as_str() {
                "choose_target" => Choice::Target(Target::Object(bear)),
                "pay_extra" => Choice::Yes,
                _ => t.options()[0].clone(),
            };
            t.submit(next);
        }
    };
    let mut t = start();
    cast(&mut t);
    t.resolve_all();
    assert!(t.holds(A, "Zap"));

    let mut t = start();
    cast(&mut t);
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Kill", &[bear]);
    assert!(t.in_graveyard(A, "Zap"), "no legal target");

    let mut t = start();
    cast(&mut t);
    let spell = top(&t);
    t.cast_and_resolve(B, "No", &[spell]);
    assert!(t.in_graveyard(A, "Zap"), "countered");

    let mut t = start();
    t.cast(A, "Hymn", &[]);
    t.no();
    t.whatever();
    t.resolve_all();
    t.cast_by(A, "Hymn", "flashback");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile("Hymn"), "exile comes first");
    assert_eq!(t.life(A), 22);
}

/// Rules 702.81a, 702.133a, 702.138: countered, a card with retrace is in the
/// graveyard again, and one with jump-start is exiled.
#[test]
fn countered_on_the_way_from_the_graveyard() {
    let mut t = game(vec![
        has(song("Loam"), json!("retrace")),
        has(song("Leap"), json!("jump_start")),
        no(),
    ])
    .hand(A, &["Loam", "Leap", "Pebble", "Pebble"])
    .hand(B, &["No", "No"])
    .start();
    t.cast_and_resolve(A, "Loam", &[]);
    t.cast_and_resolve(A, "Leap", &[]);
    for (name, by) in [("Loam", "retrace"), ("Leap", "jump-start")] {
        t.cast_by(A, name, by);
        t.whatever();
        let spell = top(&t);
        t.cast_and_resolve(B, "No", &[spell]);
    }
    assert!(t.in_graveyard(A, "Loam") && t.in_exile("Leap"));
}

/// Rules 702.166a, 601.2b: any artifact, enchantment or token, but no other
/// creature, and only one of them.
#[test]
fn bargain() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let deal = with(
        song("Deal"),
        json!({"keywords": ["bargain"], "spell": {"effects": [
            {"if": {"is": {"paid": "bargain"}, "then": [gain(10)], "else": [gain(1)]}}
        ]}}),
    );
    let make = instant("Call", &[], json!([{"create_token": {"token": "Imp"}}]));
    let mut t = game(vec![imp, deal, make, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Deal", "Call", "Deal"])
        .start();
    t.cast_and_resolve(A, "Deal", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Call", &[]);
    t.cast(A, "Deal", &[]);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    assert!(!t.lives("Imp") && t.lives("Bear"));
}

// ---- After something happened ----

/// Rules 702.76a, 702.173a: what counts is what the creature was as it dealt the
/// damage, and who controlled it. It may be gone, stolen or changed since.
#[test]
fn the_creature_that_dealt_the_damage() {
    let far = |c: Json| costs(c, "{9}");
    let cards = vec![
        far(subtype(has(creature("Shade", 2, 2), json!({"prowl": "{0}"})), "Rogue")),
        far(has(song("Leap"), json!({"freerunning": "{0}"}))),
        subtype(creature("Thief", 1, 1), "Rogue"),
        subtype(creature("Blade", 1, 1), "Assassin"),
        creature("Bear", 2, 2),
        kill(),
        steal(),
        gives(
            "Disguise",
            json!([{"set_creature_types": ["Rogue", "Assassin"]}]),
            "forever",
        ),
    ];
    let start = |attacker: &str| {
        let mut t = game(cards.clone())
            .field(A, &[attacker])
            .hand(A, &["Shade", "Leap", "Disguise"])
            .hand(B, &["Kill", "Steal"])
            .start();
        t.attack(&[attacker]);
        t.to(Step::CombatDamage);
        t
    };
    let ways = |t: &mut Table| {
        t.to(Step::PostcombatMain);
        (t.castable("Shade"), t.castable("Leap"))
    };
    let mut t = start("Thief");
    let it = t.target("Thief");
    t.cast_and_resolve(B, "Kill", &[it]);
    assert_eq!(ways(&mut t), (true, false));
    let mut t = start("Blade");
    let it = t.target("Blade");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert_eq!(ways(&mut t), (false, true));
    let mut t = start("Bear");
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Disguise", &[it]);
    assert_eq!(ways(&mut t), (false, false));
}

/// Rule 702.173a: a commander that was dealt with counts as well, but not that
/// of somebody else.
#[test]
fn freerunning_with_a_commander() {
    let queen = with(creature("Queen", 3, 3), json!({"supertypes": ["legendary"]}));
    let king = with(creature("King", 3, 3), json!({"supertypes": ["legendary"]}));
    let leap = costs(has(song("Leap"), json!({"freerunning": "{0}"})), "{9}");
    let mut t = game(vec![queen, king, leap, steal()])
        .commanders(A, &["Queen"])
        .commanders(B, &["King"])
        .hand(A, &["Leap"])
        .hand(B, &["Leap"])
        .start();
    t.cast_commander(A, "Queen");
    t.resolve_all();
    t.go_to_turn(3, Step::BeginCombat);
    t.attack(&["Queen"]);
    t.to(Step::PostcombatMain);
    t.give_priority(A);
    assert!(t.castable("Leap"));
    t.give_priority(B);
    assert!(!t.castable("Leap"));
}

/// Rules 702.137a, 119.3, 119.4: spectacle asks for lost life of any kind, and
/// bloodthirst for damage.
#[test]
fn lost_life_and_damage() {
    let show = costs(has(song("Show"), json!({"spectacle": "{0}"})), "{9}");
    let mut t = game(vec![
        show,
        has(creature("Ogre", 1, 1), json!({"bloodthirst": 2})),
        instant(
            "Drain",
            &[],
            json!([{"lose_life": {"who": "each_opponent", "amount": 1}}]),
        ),
        bolt("Bolt"),
    ])
    .hand(A, &["Show", "Ogre", "Ogre", "Drain", "Bolt"])
    .start();
    assert!(!t.castable("Show"));
    t.cast_and_resolve(A, "Drain", &[]);
    assert!(t.castable("Show"));
    t.cast_and_resolve(A, "Ogre", &[]);
    assert_eq!(t.pt("Ogre"), (1, 1));
    t.cast_and_resolve(A, "Bolt", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Ogre", &[]);
    let all: Vec<_> = t
        .all_on_field("Ogre")
        .into_iter()
        .map(|i| t.game.characteristics(i).unwrap().tough())
        .collect();
    assert_eq!(all, [1, 3]);
}

/// Rule 702.117a: a countered spell was cast, a copy was not.
#[test]
fn surge_after_a_countered_spell() {
    let wave = costs(has(song("Wave"), json!({"surge": "{0}"})), "{9}");
    let mut t = game(vec![wave, song("Song"), no()])
        .hand(A, &["Wave", "Song"])
        .hand(B, &["No"])
        .start();
    assert!(!t.castable("Wave"));
    t.cast(A, "Song", &[]);
    let spell = top(&t);
    t.cast_and_resolve(B, "No", &[spell]);
    t.give_priority(A);
    assert!(t.castable("Wave"));
}

/// Rules 702.187b, 400.7: it has to be this card, discarded this turn. After it
/// was somewhere else in between it is another object.
#[test]
fn mayhem_and_a_card_that_moved_on() {
    let prank = costs(has(song("Prank"), json!({"mayhem": "{0}"})), "{9}");
    let mut t = game(vec![
        prank,
        instant("Drop", &[], json!([{"discard": {"count": 9}}, {"draw": {"count": 1}}])),
        instant(
            "Stir",
            &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
            json!([{"put_on_library": {"what": {"target": 0}}}, {"mill": {"count": 1}}]),
        ),
    ])
    .on_top(A, &["Stir"])
    .hand(A, &["Drop", "Prank"])
    .start();
    t.cast_and_resolve(A, "Drop", &[]);
    assert!(t.castable("Prank"));
    let card = Target::Object(in_grave(&t, A, "Prank"));
    t.cast_and_resolve(A, "Stir", &[card]);
    t.give_priority(A);
    assert!(t.in_graveyard(A, "Prank") && !t.castable("Prank"));
}

// ---- Stolen, copied and brought back ----

/// Rules 702.74a, 603.4, 400.7: whoever controls the creature sacrifices it, and
/// a creature that left and came back was not cast for its evoke cost.
#[test]
fn evoke_and_what_happens_in_response() {
    let start = || {
        let c = costs(has(creature("Flicker", 2, 2), json!({"evoke": "{0}"})), "{9}");
        let mut t = game(vec![c, steal(), blink()])
            .hand(A, &["Flicker", "Blink"])
            .hand(B, &["Steal"])
            .start();
        t.cast_by(A, "Flicker", "evoke");
        t.resolve();
        assert_eq!(t.game.stack().len(), 1);
        t
    };
    let mut t = start();
    let it = t.target("Flicker");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Flicker"), "its controller sacrifices it");

    let mut t = start();
    let it = t.target("Flicker");
    t.cast(A, "Blink", &[it]);
    t.resolve_all();
    assert!(t.lives("Flicker"));
}

/// Rule 702.74a: a copy on the battlefield was not cast at all.
#[test]
fn copies_of_evoked_dashed_and_blitzed_creatures() {
    let c = |name, kw| costs(has(creature(name, 2, 2), kw), "{9}");
    let mut t = game(vec![
        c("Raider", json!({"dash": "{0}"})),
        c("Racer", json!({"blitz": "{0}"})),
        clone(),
        kill(),
    ])
    .hand(A, &["Raider", "Racer", "Clone", "Clone", "Kill", "Kill"])
    .start();
    for (name, by) in [("Raider", "dash"), ("Racer", "blitz")] {
        t.cast_by(A, name, by);
        t.resolve_all();
        let original = t.on_field(name);
        let copy = copy_it(&mut t, name);
        t.resolve_all();
        let haste = |t: &Table, id| t.game.characteristics(id).unwrap().has(&Keyword::Haste);
        assert!(haste(&t, original) && !haste(&t, copy), "{name}");
    }
    let hand = t.hand_size(A);
    let copy = *t.all_on_field("Racer").last().unwrap();
    t.cast_and_resolve(A, "Kill", &[Target::Object(copy)]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand - 1, "the copy draws nothing");
    t.to(Step::End);
    t.resolve_all();
    assert_eq!((t.all_on_field("Raider").len(), t.all_on_field("Racer").len()), (1, 0));
    assert!(t.holds(A, "Raider"));
}

/// Rules 702.109a, 702.152a, 701.21a: a stolen creature goes back to its owner's
/// hand, but the player who cast it cannot sacrifice it.
#[test]
fn stolen_after_dash_and_blitz() {
    let c = |name, kw| costs(has(creature(name, 2, 2), kw), "{9}");
    let mut t = game(vec![
        c("Raider", json!({"dash": "{0}"})),
        c("Racer", json!({"blitz": "{0}"})),
        steal(),
        kill(),
    ])
    .hand(A, &["Raider", "Racer"])
    .hand(B, &["Steal", "Steal", "Kill"])
    .start();
    for (name, by) in [("Raider", "dash"), ("Racer", "blitz")] {
        t.cast_by(A, name, by);
        t.resolve_all();
        let it = t.target(name);
        t.cast_and_resolve(B, "Steal", &[it]);
    }
    t.to(Step::End);
    t.resolve_all();
    assert!(t.holds(A, "Raider") && t.lives("Racer"));
    // It still has haste and draws a card for whoever controls it.
    let (a, b) = (t.hand_size(A), t.hand_size(B));
    assert!(t.now("Racer").has(&Keyword::Haste));
    let it = t.target("Racer");
    t.cast_and_resolve(B, "Kill", &[it]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (a, b));
    assert!(t.in_graveyard(A, "Racer"));
}

/// Rules 702.152a, 113.10: without abilities it draws no card, but the delayed
/// trigger of the spell stays.
#[test]
fn blitz_without_abilities() {
    let racer = costs(has(creature("Racer", 2, 2), json!({"blitz": "{0}"})), "{9}");
    let mut t = game(vec![racer, blank()]).hand(A, &["Racer", "Blank"]).start();
    t.cast_by(A, "Racer", "blitz");
    t.resolve_all();
    let it = t.target("Racer");
    t.cast_and_resolve(A, "Blank", &[it]);
    assert!(!t.now("Racer").has(&Keyword::Haste));
    let hand = t.hand_size(A);
    t.to(Step::End);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Racer"));
    assert_eq!(t.hand_size(A), hand);
}

/// Rules 702.30a, 400.7: a creature that somebody else gets has to be paid for
/// again, whether they paid before or not.
#[test]
fn echo_after_a_change_of_control() {
    let c = has(creature("Digger", 2, 2), json!({"echo": "{1}"}));
    let mut t = game(vec![c, steal(), vault()])
        .field(A, &["Digger", "Vault"])
        .field(B, &["Vault"])
        .hand(B, &["Steal"])
        .start();
    t.until(|t| t.asked() == "may_pay" || t.game.turn() == 4);
    if t.asked() == "may_pay" {
        t.yes();
        t.whatever();
    }
    t.go_to_turn(4, Step::PrecombatMain);
    let it = t.target("Digger");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.until(|t| t.asked() == "may_pay");
    assert_eq!((t.game.turn(), t.game.step()), (6, Step::Upkeep));
    t.no();
    assert!(t.in_graveyard(A, "Digger"));
}

/// Rule 702.24a, 702.24b: two abilities put two counters, and each asks for
/// all the counters that are there as it resolves.
#[test]
fn cumulative_upkeep_twice() {
    let cost = json!({"cumulative_upkeep": [{"pay_life": 1}]});
    let c = with(creature("Frost", 2, 2), json!({"keywords": [cost.clone(), cost]}));
    let mut t = game(vec![c]).field(A, &["Frost"]).start();
    for life in [19, 17] {
        t.until(|t| t.asked() == "may_pay");
        t.yes();
        t.whatever();
        assert_eq!(t.life(A), life);
    }
    assert_eq!(counters(&t, "Frost", "age"), 2);
}

/// Rule 702.24a: "if this permanent is on the battlefield".
#[test]
fn cumulative_upkeep_of_something_gone() {
    let c = has(creature("Frost", 2, 2), json!({"cumulative_upkeep": [{"pay_life": 1}]}));
    let mut t = game(vec![c, kill()]).field(A, &["Frost"]).hand(A, &["Kill"]).start();
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.game.stack().len(), 1);
    let it = t.target("Frost");
    t.cast_and_resolve(A, "Kill", &[it]);
    assert_eq!((t.asked().as_str(), t.life(A)), ("priority", 20));
    assert!(t.game.stack().is_empty());
}

/// Rules 702.93a, 702.79a, 111.7, 704.5q: tokens do not come back, and the
/// counters from before count.
#[test]
fn undying_and_persist() {
    let wolf = has(creature("Wolf", 2, 2), json!("undying"));
    let shade = has(creature("Shade", 2, 2), json!("persist"));
    let grow = |kind| {
        on_creature(
            if kind == "+1/+1" { "Grow" } else { "Shrink" },
            json!({"put_counters": {"on": {"target": 0}, "kind": kind}}),
        )
    };
    let start = || {
        game(vec![
            wolf.clone(),
            shade.clone(),
            kill(),
            steal(),
            clone(),
            grow("+1/+1"),
            grow("-1/-1"),
            instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}])),
        ])
        .field(A, &["Wolf", "Shade"])
        .hand(A, &["Kill", "Kill", "Kill", "Twin", "Grow", "Shrink"])
        .hand(B, &["Steal"])
        .start()
    };
    let kill_it = |t: &mut Table, id: ObjectId| {
        t.cast_and_resolve(A, "Kill", &[Target::Object(id)]);
        t.resolve_all();
    };
    // Stolen, it comes back under its owner's control.
    let mut t = start();
    let it = t.target("Wolf");
    t.cast_and_resolve(B, "Steal", &[it]);
    let id = t.on_field("Wolf");
    kill_it(&mut t, id);
    assert_eq!(t.game.controller(t.on_field("Wolf")), Some(A));
    assert_eq!(t.pt("Wolf"), (3, 3));
    // A counter of the other kind takes the new one away, so it works again.
    let it = t.target("Wolf");
    t.cast_and_resolve(A, "Shrink", &[it]);
    assert_eq!((t.pt("Wolf"), counters(&t, "Wolf", "+1/+1")), ((2, 2), 0));
    let id = t.on_field("Wolf");
    kill_it(&mut t, id);
    assert_eq!(t.pt("Wolf"), (3, 3));
    let id = t.on_field("Wolf");
    kill_it(&mut t, id);
    assert!(t.in_graveyard(A, "Wolf"));

    let mut t = start();
    let it = t.target("Shade");
    t.cast_and_resolve(A, "Twin", &[it]);
    let token = *t.all_on_field("Shade").last().unwrap();
    kill_it(&mut t, token);
    assert_eq!(t.all_on_field("Shade").len(), 1);
    let id = t.on_field("Shade");
    kill_it(&mut t, id);
    assert_eq!(t.pt("Shade"), (1, 1));
    let it = t.target("Shade");
    t.cast_and_resolve(A, "Grow", &[it]);
    let id = t.on_field("Shade");
    kill_it(&mut t, id);
    assert_eq!(t.pt("Shade"), (1, 1), "the counters were gone");
}

/// Rule 702.84a: it is exiled instead of going anywhere else. If something else
/// exiles it, that is what happens, and it may come back for good.
#[test]
fn unearth_and_leaving() {
    let start = || {
        let ghost = has(creature("Ghost", 2, 2), json!({"unearth": "{0}"}));
        let mut t = game(vec![
            ghost,
            instant("Dig", &[], json!([{"mill": {"count": 1}}])),
            on_creature("Bounce", json!({"return_to_hand": {"target": 0}})),
            blink(),
            blank(),
        ])
        .on_top(A, &["Ghost"])
        .hand(A, &["Dig", "Bounce", "Blink", "Blank"])
        .start();
        t.cast_and_resolve(A, "Dig", &[]);
        use_card(&mut t, A, "Ghost");
        t.resolve_all();
        t
    };
    let mut t = start();
    let it = t.target("Ghost");
    t.cast_and_resolve(A, "Bounce", &[it]);
    assert!(t.in_exile("Ghost"));

    let mut t = start();
    let it = t.target("Ghost");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert!(t.lives("Ghost") && !t.now("Ghost").has(&Keyword::Haste));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.lives("Ghost"));

    // Losing its abilities does not change what unearth said.
    let mut t = start();
    let it = t.target("Ghost");
    t.cast_and_resolve(A, "Blank", &[it]);
    let it = t.target("Ghost");
    t.cast_and_resolve(A, "Bounce", &[it]);
    assert!(t.in_exile("Ghost"));
}

/// Rule 702.84a: only as a sorcery, and only its owner.
#[test]
fn unearth_only_as_a_sorcery() {
    let ghost = has(creature("Ghost", 2, 2), json!({"unearth": "{0}"}));
    let mut t = game(vec![ghost, instant("Dig", &[], json!([{"mill": {"count": 1}}]))])
        .on_top(A, &["Ghost"])
        .hand(A, &["Dig"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    t.give_priority(A);
    assert!(usable(&t, "Ghost"));
    t.to(Step::End);
    t.give_priority(A);
    assert!(!usable(&t, "Ghost"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(!usable(&t, "Ghost"));
}

/// Rules 702.185a, 400.7: exiled only if it is still the same object. The card
/// may be cast from exile for its normal cost only, by its owner.
#[test]
fn warp_and_leaving() {
    let pilot = costs(has(creature("Pilot", 3, 3), json!({"warp": "{0}"})), "{2}");
    let mut t = game(vec![pilot, vault(), blink(), steal()])
        .field(A, &["Vault"])
        .field(B, &["Vault"])
        .hand(A, &["Pilot", "Pilot", "Blink"])
        .hand(B, &["Steal"])
        .start();
    t.cast_by(A, "Pilot", "warp");
    t.resolve_all();
    let it = t.target("Pilot");
    t.cast_and_resolve(A, "Blink", &[it]);
    let kept = t.on_field("Pilot");
    t.cast_by(A, "Pilot", "warp");
    t.resolve_all();
    let other = *t.all_on_field("Pilot").iter().find(|i| **i != kept).unwrap();
    t.cast_and_resolve(B, "Steal", &[Target::Object(other)]);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.all_on_field("Pilot"), [kept]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(!t.castable("Pilot"), "not for the player who had stolen it");
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert!(t.castable("Pilot"));
}

/// Rules 702.176a, 707.2: a copy is a creature from the start, and the one with
/// impending becomes one if its counters are gone.
#[test]
fn impending_and_copies() {
    let dread = costs(
        has(
            creature("Dread", 5, 5),
            json!({"impending": {"number": 2, "cost": "{0}"}}),
        ),
        "{9}",
    );
    let clean = instant(
        "Clean",
        &[json!({"permanent": "any"})],
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "time", "count": 9}}]),
    );
    let twin = instant(
        "Twin",
        &[json!({"permanent": "any"})],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    let mut t = game(vec![dread, clean, twin])
        .hand(A, &["Dread", "Twin", "Clean"])
        .start();
    t.cast_by(A, "Dread", "impending");
    t.resolve_all();
    let first = t.on_field("Dread");
    let is_creature = |t: &Table, id| t.game.characteristics(id).unwrap().is(CardType::Creature);
    assert!(!is_creature(&t, first) && counters(&t, "Dread", "time") == 2);
    t.cast_and_resolve(A, "Twin", &[Target::Object(first)]);
    let copy = *t.all_on_field("Dread").iter().find(|i| **i != first).unwrap();
    assert!(is_creature(&t, copy) && t.game.object(copy).unwrap().counters.is_empty());
    t.cast_and_resolve(A, "Clean", &[Target::Object(first)]);
    assert!(is_creature(&t, first));
}

/// Rules 702.72a, 607.2a, 603.10a: if the champion is gone before its first
/// ability resolves, the exiled creature never comes back. A card of somebody
/// else comes back under its owner's control.
#[test]
fn champion_and_its_two_abilities() {
    let giant = has(creature("Giant", 5, 5), json!({"champion": {"type": "creature"}}));
    let cards = vec![giant, creature("Bear", 2, 2), kill(), steal()];
    let mut t = game(cards.clone())
        .field(A, &["Bear"])
        .hand(A, &["Giant"])
        .hand(B, &["Kill"])
        .start();
    t.cast(A, "Giant", &[]);
    t.resolve();
    let it = t.target("Giant");
    t.cast_and_resolve(B, "Kill", &[it]);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile("Bear") && t.in_graveyard(A, "Giant"));

    let mut t = game(cards)
        .field(B, &["Bear"])
        .hand(A, &["Steal", "Giant", "Kill"])
        .start();
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Steal", &[it]);
    t.cast(A, "Giant", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    t.whatever();
    assert!(t.in_exile("Bear") && t.lives("Giant"));
    let it = t.target("Giant");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.resolve_all();
    assert_eq!(t.game.controller(t.on_field("Bear")), Some(B));
}

/// Rules 702.175a, 702.128a, 608.2h: the token copies what the creature was, and
/// embalm copies the card, whose size is not changed.
#[test]
fn copies_of_a_creature_that_is_gone() {
    let mouse = with(
        has(creature("Mouse", 3, 3), json!({"offspring": "{1}"})),
        json!({"keywords": ["flying", {"offspring": "{1}"}]}),
    );
    let mut t = game(vec![mouse, vault(), kill()])
        .field(A, &["Vault"])
        .hand(A, &["Mouse"])
        .hand(B, &["Kill"])
        .start();
    t.cast(A, "Mouse", &[]);
    t.yes();
    t.whatever();
    t.resolve();
    let it = t.target("Mouse");
    t.cast_and_resolve(B, "Kill", &[it]);
    t.resolve_all();
    assert_eq!(t.pt("Mouse"), (1, 1));
    assert!(t.now("Mouse").has(&Keyword::Flying) && t.in_graveyard(A, "Mouse"));
}

// ---- Combat ----

/// Rules 702.83b, 508.4, 506.5: every exalted ability triggers, also for an
/// attacker without it, and against a planeswalker. A creature that is put onto
/// the battlefield attacking later changes nothing.
#[test]
fn exalted_on_several_permanents() {
    let twice = with(creature("Angel", 2, 2), json!({"keywords": ["exalted", "exalted"]}));
    let banner = has(enchantment("Banner", json!([])), json!("exalted"));
    let mut t = game(vec![twice, banner, creature("Bear", 2, 2), walker("Mage")])
        .field(A, &["Angel", "Banner", "Bear"])
        .field(B, &["Mage", "Banner"])
        .start();
    let mage = t.target("Mage");
    t.attack_what(mage, &["Bear"]);
    assert_eq!(t.game.stack().len(), 3);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (5, 5));
    t.go_to_turn(3, Step::BeginCombat);
    t.attack(&["Bear", "Angel"]);
    assert!(t.game.stack().is_empty());
}

/// Rules 702.45a, 509.3c, 702.45b: once however many creatures block, each
/// instance on its own, and also for the creature that blocks.
#[test]
fn bushido_with_several_blockers() {
    let ronin = with(
        creature("Ronin", 1, 1),
        json!({"keywords": [{"bushido": 1}, {"bushido": 2}]}),
    );
    let guard = has(creature("Guard", 1, 1), json!({"bushido": 1}));
    let mut t = game(vec![ronin, guard, creature("Bear", 2, 2)])
        .field(A, &["Ronin"])
        .field(B, &["Guard", "Bear"])
        .start();
    t.attack(&["Ronin"]);
    t.block(&[("Guard", "Ronin"), ("Bear", "Ronin")]);
    t.resolve_all();
    assert_eq!((t.pt("Ronin"), t.pt("Guard")), ((4, 4), (2, 2)));
}

/// Rules 702.25a, 702.25c, 509.3d: each blocker without flanking, once for each
/// instance. What it has as it blocks is what counts.
#[test]
fn flanking_twice() {
    let knight = with(creature("Knight", 2, 2), json!({"keywords": ["flanking", "flanking"]}));
    let mut t = game(vec![
        knight,
        has(creature("Rider", 3, 3), json!("flanking")),
        creature("Ox", 4, 4),
        blank(),
    ])
    .field(A, &["Knight"])
    .field(B, &["Rider", "Ox"])
    .hand(A, &["Blank"])
    .start();
    t.attack(&["Knight"]);
    t.block(&[("Rider", "Knight"), ("Ox", "Knight")]);
    assert_eq!(t.game.stack().len(), 2);
    let it = t.target("Rider");
    t.cast_and_resolve(A, "Blank", &[it]);
    assert_eq!((t.pt("Rider"), t.pt("Ox")), ((3, 3), (2, 2)));
}

/// Rules 702.14a, 508.5, 702.14c: the lands of the player who is attacked, or
/// whose planeswalker is. It does not matter what others have.
#[test]
fn landwalk_and_the_defending_player() {
    let wood = json!({"name": "Wood", "types": ["land"], "subtypes": ["Forest"], "abilities": []});
    let cards = vec![
        has(creature("Elf", 2, 2), json!({"landwalk": {"subtype": "Forest"}})),
        wood,
        creature("Bear", 2, 2),
        walker("Mage"),
        blank(),
    ];
    let start = |b: &[&str], c: &[&str]| {
        game(cards.clone())
            .players(3)
            .field(A, &["Elf"])
            .field(B, b)
            .field(C, c)
            .hand(A, &["Blank"])
            .start()
    };
    let can_block = |t: &mut Table| {
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        t.asked() == "declare_blockers"
    };
    let mut t = start(&["Wood", "Bear"], &["Bear"]);
    t.attack(&["Elf"]);
    assert!(!can_block(&mut t));
    let mut t = start(&["Wood", "Bear"], &["Bear"]);
    t.attack_what(Target::Player(C), &["Elf"]);
    assert!(can_block(&mut t));
    let mut t = start(&["Wood", "Bear", "Mage"], &["Bear"]);
    let mage = t.target("Mage");
    t.attack_what(mage, &["Elf"]);
    assert!(!can_block(&mut t));
    // Without its abilities it can be blocked.
    let mut t = start(&["Wood", "Bear"], &["Bear"]);
    t.attack(&["Elf"]);
    let it = t.target("Elf");
    t.cast_and_resolve(A, "Blank", &[it]);
    assert!(can_block(&mut t));
}

/// Rules 702.86a, 702.130a, 508.5: the controller of the planeswalker that is
/// attacked is the defending player.
#[test]
fn annihilator_and_afflict_against_a_planeswalker() {
    let titan = with(
        creature("Titan", 9, 9),
        json!({"keywords": [{"annihilator": 2}, {"afflict": 3}]}),
    );
    let mut t = game(vec![titan, walker("Mage"), creature("Bear", 2, 2)])
        .players(3)
        .field(A, &["Titan"])
        .field(B, &["Bear"])
        .field(C, &["Mage", "Bear", "Bear", "Bear"])
        .start();
    let mage = t.target("Mage");
    t.attack_what(mage, &["Titan"]);
    t.resolve();
    let who = t.game.decision().unwrap().player;
    assert_eq!(who, C);
    for _ in 0..2 {
        let bear = t
            .options()
            .iter()
            .position(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == "Bear"));
        t.submit(t.options()[bear.unwrap()].clone());
    }
    if t.asked() != "priority" {
        t.whatever();
    }
    assert_eq!(t.all_on_field("Bear").len(), 2);
    t.go_to_blockers();
    let blocker = *t
        .all_on_field("Bear")
        .iter()
        .find(|i| t.game.controller(**i) == Some(C))
        .unwrap();
    let attacker = t.on_field("Titan");
    t.submit(Choice::Block { blocker, attacker });
    if t.asked() == "declare_blockers" {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!((t.life(B), t.life(C)), (20, 17));
}

/// Rule 702.121a: only opponents who were attacked themselves, and with creatures
/// that were declared.
#[test]
fn melee_and_planeswalkers() {
    let mut t = game(vec![
        has(creature("Rider", 2, 2), json!("melee")),
        creature("Bear", 2, 2),
        walker("Mage"),
    ])
    .players(4)
    .field(A, &["Rider", "Bear", "Bear"])
    .field(C, &["Mage"])
    .start();
    let (rider, mage) = (t.on_field("Rider"), t.target("Mage"));
    let bears = t.all_on_field("Bear");
    t.go_to_attackers();
    for (attacker, defender) in [
        (rider, Target::Player(B)),
        (bears[0], mage),
        (bears[1], Target::Player(D)),
    ] {
        t.submit(Choice::Attack { attacker, defender });
    }
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!(t.pt("Rider"), (4, 4));
}

/// Rules 702.116a, 508.5, 608.2h: attacking a planeswalker leaves out its
/// controller. The copies come even if the creature is gone by then, and stay
/// attacking when it is.
#[test]
fn myriad_against_a_planeswalker() {
    let mut t = game(vec![
        has(creature("Banner", 2, 2), json!("myriad")),
        walker("Mage"),
        kill(),
    ])
    .players(4)
    .field(A, &["Banner"])
    .field(C, &["Mage"])
    .hand(B, &["Kill"])
    .start();
    let mage = t.target("Mage");
    t.attack_what(mage, &["Banner"]);
    let it = t.target("Banner");
    t.cast(B, "Kill", &[it]);
    t.resolve();
    t.resolve();
    t.yes();
    t.yes();
    let copies = t.all_on_field("Banner");
    assert_eq!(copies.len(), 2);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C), t.life(D)), (18, 20, 18));
    assert!(t.all_on_field("Banner").is_empty());
}

/// Rules 702.134a, 608.2b: the power is compared again as the ability resolves.
#[test]
fn mentor_checks_twice() {
    let grow = gives("Grow", json!([{"add_pt": [2, 2]}]), "end_of_turn");
    let start = || {
        let mut t = game(vec![
            has(creature("Knight", 3, 3), json!("mentor")),
            creature("Bear", 2, 2),
            creature("Ox", 3, 3),
            grow.clone(),
            kill(),
        ])
        .field(A, &["Knight", "Bear", "Ox"])
        .hand(A, &["Grow"])
        .hand(B, &["Kill"])
        .start();
        t.attack(&["Knight", "Bear", "Ox"]);
        let bear = t.target("Bear");
        if t.asked() == "choose_target" {
            assert_eq!(t.options(), [Choice::Target(bear)], "only less power");
            t.whatever();
        }
        assert_eq!(t.game.stack().len(), 1);
        t
    };
    let mut t = start();
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (3, 3));
    let mut t = start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Grow", &[bear]);
    assert_eq!(t.pt("Bear"), (4, 4), "no counter");
    // Without the Knight its last power counts.
    let mut t = start();
    let knight = t.target("Knight");
    t.cast_and_resolve(B, "Kill", &[knight]);
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rule 702.149a: the other creature needs more power, and that is only checked
/// as they attack.
#[test]
fn training() {
    let grow = gives("Grow", json!([{"add_pt": [5, 5]}]), "end_of_turn");
    let mut t = game(vec![
        has(creature("Page", 2, 2), json!("training")),
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
        grow,
    ])
    .field(A, &["Page", "Bear", "Ox"])
    .hand(A, &["Grow"])
    .start();
    t.attack(&["Page", "Bear"]);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(3, Step::BeginCombat);
    t.attack(&["Page", "Ox"]);
    assert_eq!(t.game.stack().len(), 1);
    let page = t.target("Page");
    t.cast_and_resolve(A, "Grow", &[page]);
    assert_eq!(t.pt("Page"), (8, 8));
}

/// Rules 702.68a, 702.147a: frenzy for the one that is not blocked. A decayed
/// creature is sacrificed at end of combat, but not by somebody who does not
/// control it any more.
#[test]
fn frenzy_and_decayed() {
    let mut t = game(vec![
        has(creature("Slasher", 1, 1), json!({"frenzy": 2})),
        has(creature("Corpse", 2, 2), json!("decayed")),
        creature("Wall", 0, 9),
        steal(),
    ])
    .field(A, &["Slasher", "Slasher", "Corpse", "Corpse"])
    .field(B, &["Wall", "Corpse"])
    .hand(B, &["Steal"])
    .start();
    t.go_to_attackers();
    let mine = |t: &Table, name: &str| -> Vec<ObjectId> {
        let all = t.all_on_field(name);
        all.into_iter().filter(|i| t.game.controller(*i) == Some(A)).collect()
    };
    let attackers = [mine(&t, "Slasher"), mine(&t, "Corpse")].concat();
    for attacker in &attackers {
        t.submit(Choice::Attack {
            attacker: *attacker,
            defender: Target::Player(B),
        });
    }
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    t.go_to_blockers();
    let blockers: Vec<_> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Block { blocker, .. } => Some(t.game.name(*blocker)),
            _ => None,
        })
        .collect();
    assert!(blockers.iter().all(|n| n == "Wall"));
    t.submit(Choice::Block {
        blocker: t.on_field("Wall"),
        attacker: attackers[0],
    });
    if t.asked() == "declare_blockers" {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    let power = |t: &Table, i: usize| t.game.characteristics(attackers[i]).unwrap().power;
    assert_eq!((power(&t, 0), power(&t, 1)), (Some(1), Some(3)));
    t.cast_and_resolve(B, "Steal", &[Target::Object(attackers[2])]);
    t.to(Step::PostcombatMain);
    let left = t.all_on_field("Corpse");
    assert!(left.contains(&attackers[2]) && !left.contains(&attackers[3]) && left.len() == 2);
    assert_eq!(t.life(B), 20 - 3 - 2);
}

// ---- Counters and what they do ----

/// Rules 702.100a, 603.4, 608.2h: the condition is checked again, with the last
/// size of a creature that is gone.
#[test]
fn evolve_checks_twice() {
    let start = || {
        let mut t = game(vec![
            has(creature("Newt", 1, 1), json!("evolve")),
            creature("Bear", 2, 2),
            creature("Wall", 0, 1),
            gives("Grow", json!([{"add_pt": [2, 2]}]), "end_of_turn"),
            kill(),
        ])
        .field(A, &["Newt"])
        .hand(A, &["Bear", "Grow", "Wall"])
        .hand(B, &["Kill"])
        .start();
        t.cast(A, "Bear", &[]);
        t.resolve();
        assert_eq!(t.game.stack().len(), 1);
        t
    };
    let mut t = start();
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Kill", &[bear]);
    assert_eq!(counters(&t, "Newt", "+1/+1"), 1);
    t.cast(A, "Wall", &[]);
    t.resolve();
    assert!(t.game.stack().is_empty(), "not greater");
    let mut t = start();
    let newt = t.target("Newt");
    t.cast_and_resolve(A, "Grow", &[newt]);
    assert_eq!(counters(&t, "Newt", "+1/+1"), 0);
}

/// Rules 702.43a, 603.10a, 122.2: as many counters as it had on the battlefield,
/// no matter where they came from.
#[test]
fn modular_counts_the_last_counters() {
    let golem = |name| with(creature(name, 0, 0), json!({"types": ["artifact", "creature"]}));
    let grow = on_creature(
        "Grow",
        json!({"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 2}}),
    );
    let mut t = game(vec![
        has(golem("Worker"), json!({"modular": 1})),
        with(golem("Golem"), json!({"power": 1, "toughness": 1})),
        creature("Bear", 2, 2),
        grow,
        kill(),
    ])
    .field(A, &["Golem", "Bear"])
    .hand(A, &["Worker", "Grow", "Kill"])
    .start();
    t.cast_and_resolve(A, "Worker", &[]);
    let it = t.target("Worker");
    t.cast_and_resolve(A, "Grow", &[it]);
    assert_eq!(t.pt("Worker"), (3, 3));
    t.cast(A, "Kill", &[it]);
    t.resolve();
    if t.asked() == "choose_target" {
        assert_eq!(t.options().len(), 1, "artifact creatures only");
        t.whatever();
    }
    t.resolve();
    t.yes();
    assert_eq!(t.pt("Golem"), (4, 4));
}

/// Rules 702.110a, 702.110b: it may sacrifice itself. Without the creature the
/// sacrifice is still possible, but nothing is exploited.
#[test]
fn exploit_and_itself() {
    let ghoul = with(
        has(creature("Ghoul", 2, 2), json!("exploit")),
        json!({"abilities": [{"triggered": {"when": {"does": {"what": "this", "word": "exploits"}},
                                            "do": {"effects": [gain(5)]}}}]}),
    );
    let start = || {
        let mut t = game(vec![ghoul.clone(), creature("Bear", 2, 2), kill()])
            .field(A, &["Bear"])
            .hand(A, &["Ghoul"])
            .hand(B, &["Kill"])
            .start();
        t.cast(A, "Ghoul", &[]);
        t.resolve();
        t
    };
    let mut t = start();
    t.resolve();
    t.yes();
    let ghoul_id = t.on_field("Ghoul");
    t.submit(Choice::Object(ghoul_id));
    t.resolve_all();
    assert!(t.in_graveyard(A, "Ghoul") && t.lives("Bear"));
    assert_eq!(t.life(A), 25);

    let mut t = start();
    let it = t.target("Ghoul");
    t.cast(B, "Kill", &[it]);
    t.resolve();
    t.resolve();
    t.yes();
    if t.asked() != "priority" {
        t.whatever();
    }
    t.resolve_all();
    assert!(t.in_graveyard(A, "Bear"));
    assert_eq!(t.life(A), 20);
}

/// Rules 702.107a, 302.6: a creature that just came cannot tap for it.
#[test]
fn outlast() {
    let c = has(creature("Monk", 1, 1), json!({"outlast": "{0}"}));
    let mut t = game(vec![c]).field(A, &["Monk"]).hand(A, &["Monk"]).start();
    let old = t.on_field("Monk");
    t.cast_and_resolve(A, "Monk", &[]);
    let usable: Vec<_> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Activate { object, .. } => Some(*object),
            _ => None,
        })
        .collect();
    assert_eq!(usable, [old]);
    t.to(Step::BeginCombat);
    t.give_priority(A);
    assert!(!t.options().iter().any(|c| matches!(c, Choice::Activate { .. })));
}

/// Rules 702.44a, 702.44b, 702.44d: a counter for each colour that was spent, of
/// the kind that fits what it is. Colourless mana and other ways to enter give
/// none.
#[test]
fn sunburst() {
    let relic = |name, types: Json| json!({"name": name, "types": types, "cost": "{4}", "power": 0, "toughness": 1, "keywords": ["sunburst"]});
    let mut t = game(vec![
        relic("Golem", json!(["artifact", "creature"])),
        json!({"name": "Prism", "types": ["artifact"], "cost": "{4}", "keywords": ["sunburst", "sunburst"]}),
        mana_rock("Opal", "{W}{U}{B}{C}"),
        mana_rock("Pearl", "{W}{W}{R}{R}"),
        blink(),
    ])
    .field(A, &["Opal", "Pearl"])
    .hand(A, &["Golem", "Prism", "Blink"])
    .start();
    let tap = |t: &mut Table, name: &str| {
        let rock = t.on_field(name);
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::TapForMana { object, .. } if *object == rock))
            .unwrap()
            .clone();
        t.submit(c);
    };
    tap(&mut t, "Opal");
    t.cast_and_resolve(A, "Golem", &[]);
    assert_eq!(counters(&t, "Golem", "+1/+1"), 3);
    tap(&mut t, "Pearl");
    t.cast_and_resolve(A, "Prism", &[]);
    assert_eq!(counters(&t, "Prism", "charge"), 4);
    let it = t.target("Golem");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert_eq!(counters(&t, "Golem", "+1/+1"), 0);
}

/// Rules 702.156a, 107.3m: X is what was paid, and 0 without a spell.
#[test]
fn ravenous() {
    let worm = has(costs(creature("Worm", 0, 1), "{X}"), json!("ravenous"));
    let mut t = game(vec![worm, vault(), blink()])
        .field(A, &["Vault", "Vault"])
        .hand(A, &["Worm", "Worm", "Blink"])
        .start();
    let cast = |t: &mut Table, x| {
        t.give_priority(A);
        let worm = *t
            .game
            .player(A)
            .hand
            .iter()
            .find(|c| t.game.name(**c) == "Worm")
            .unwrap();
        t.submit(Choice::Cast(worm));
        t.submit(Choice::Number(x));
        t.whatever();
        t.resolve_all();
    };
    cast(&mut t, 4);
    assert_eq!((t.pt("Worm"), t.hand_size(A)), ((4, 5), 2));
    let it = t.target("Worm");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert_eq!((t.pt("Worm"), t.hand_size(A)), ((0, 1), 1));
    cast(&mut t, 5);
    assert_eq!(t.hand_size(A), 1);
}

// ---- Out of the graveyard and the command zone ----

/// Milling this fills the graveyard.
fn dig(n: i32) -> Json {
    instant("Dig", &[], json!([{"mill": {"count": n}}]))
}

/// Rule 702.46a: Spirits that are cheap enough, also the creature itself.
#[test]
fn soulshift() {
    let spirit = |name, cost| subtype(costs(creature(name, 2, 2), cost), "Spirit");
    let monk = with(spirit("Monk", "{2}"), json!({"keywords": [{"soulshift": 2}]}));
    let mut t = game(vec![
        monk,
        spirit("Wisp", "{2}"),
        spirit("Dragon", "{3}"),
        costs(creature("Bear", 2, 2), "{1}"),
        dig(3),
        kill(),
    ])
    .field(A, &["Monk"])
    .on_top(A, &["Wisp", "Dragon", "Bear"])
    .hand(A, &["Dig", "Kill"])
    .start();
    t.cast_and_resolve(A, "Dig", &[]);
    let it = t.target("Monk");
    t.cast(A, "Kill", &[it]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    let names: Vec<_> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Target(Target::Object(id)) => Some(t.game.name(*id)),
            _ => None,
        })
        .collect();
    assert!(names.len() == 2 && names.contains(&"Monk".into()) && names.contains(&"Wisp".into()));
    let monk = in_grave(&t, A, "Monk");
    t.submit(Choice::Target(Target::Object(monk)));
    t.resolve();
    t.yes();
    assert!(t.holds(A, "Monk"));
}

/// Rules 702.59a, 603.10a: the card has to be in the graveyard before the
/// creature dies. So it does not see itself die, nor those that die with it.
#[test]
fn recover() {
    let wipe = instant("Wipe", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let killer = has(creature("Killer", 2, 2), json!({"recover": "{0}"}));
    let mut t = game(vec![killer, wipe, creature("Bear", 2, 2), kill()])
        .field(A, &["Killer", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Wipe", "Bear", "Kill"])
        .start();
    t.cast(A, "Wipe", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.game.stack().len()), ("priority", 0));
    assert!(t.in_graveyard(A, "Killer"));
    t.cast_and_resolve(A, "Bear", &[]);
    let bear = t.target("Bear");
    t.cast(A, "Kill", &[bear]);
    t.resolve();
    t.resolve();
    t.yes();
    t.whatever();
    assert!(t.holds(A, "Killer"));
}

/// Rule 702.59a: creatures of others do not count, but tokens do (rule 111.8).
/// Whoever does not pay loses the card.
#[test]
fn recover_and_whose_creature_it_was() {
    let mut t = game(vec![
        has(song("Harvest"), json!({"recover": "{0}"})),
        creature("Bear", 2, 2),
        kill(),
        instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}])),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Harvest", "Kill", "Kill", "Twin"])
    .start();
    t.cast_and_resolve(A, "Harvest", &[]);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Twin", &[bear]);
    t.cast(A, "Kill", &[bear]);
    t.resolve();
    assert!(t.game.stack().is_empty());
    let token = t.target("Bear");
    t.cast(A, "Kill", &[token]);
    t.resolve();
    t.resolve();
    t.no();
    assert!(t.in_exile("Harvest"));
}

fn night_side(front: Json) -> Json {
    let back = json!({"name": "Specter", "types": ["creature"], "colors": ["U"], "power": 1, "toughness": 1, "keywords": ["flying"]});
    with(front, json!({"layout": "transform", "faces": [back]}))
}

/// Rules 702.146a, 712.8c, 202.3b: on the stack and on the battlefield it has
/// its back face, with the mana value of the front. Anywhere else it is the
/// front again, also after it was countered.
#[test]
fn disturb() {
    let ghost = night_side(has(costs(creature("Baker", 2, 2), "{3}"), json!({"disturb": "{0}"})));
    let costly = json!({"all": [{"mana_value_at_least": 3}, {"mana_value_at_most": 3}]});
    let deny = instant(
        "Deny",
        &[json!({ "spell": costly })],
        json!([{"counter": {"target": 0}}]),
    );
    let mut t = game(vec![ghost, dig(1), deny, blink(), kill()])
        .on_top(A, &["Baker"])
        .hand(A, &["Dig", "Blink"])
        .hand(B, &["Deny", "Kill"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert_eq!(t.ways("Baker"), [("Specter".to_string(), "disturb".to_string())]);
    t.cast_by(A, "Specter", "disturb");
    let id = t.game.stack()[0].id;
    assert_eq!(t.game.name(id), "Specter");
    t.cast_and_resolve(B, "Deny", &[Target::Object(id)]);
    assert!(t.in_graveyard(A, "Baker"));
    t.cast_by(A, "Specter", "disturb");
    t.resolve_all();
    assert!(t.now("Specter").has(&Keyword::Flying));
    let it = t.target("Specter");
    t.cast_and_resolve(B, "Kill", &[it]);
    t.cast_by(A, "Specter", "disturb");
    t.resolve_all();
    let it = t.target("Specter");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert!(t.lives("Baker") && !t.lives("Specter"));
}

/// Rules 702.162a, 702.161a, 712.8c: converted from the hand. A Vehicle with
/// living metal is a creature in its controller's turn only, whoever that is.
#[test]
fn more_than_meets_the_eye_and_living_metal() {
    let truck = json!({"name": "Truck", "types": ["artifact"], "subtypes": ["Vehicle"], "colors": [], "power": 4, "toughness": 4, "keywords": ["living_metal"]});
    let robot = with(
        has(
            costs(creature("Robot", 3, 3), "{9}"),
            json!({"more_than_meets_the_eye": "{0}"}),
        ),
        json!({"layout": "transform", "faces": [truck]}),
    );
    let take = instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![robot, take, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Robot"])
        .hand(B, &["Take"])
        .start();
    assert_eq!(
        t.ways("Robot"),
        [("Truck".to_string(), "more than meets the eye".to_string())]
    );
    t.cast_by(A, "Truck", "more than meets the eye");
    t.resolve_all();
    let is_creature = |t: &Table| t.now("Truck").is(CardType::Creature);
    assert!(is_creature(&t) && t.now("Truck").is(CardType::Artifact));
    assert_eq!(t.pt("Truck"), (4, 4));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!is_creature(&t));
    let it = t.target("Truck");
    t.cast_and_resolve(B, "Take", &[it]);
    assert!(is_creature(&t));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!is_creature(&t));
}

/// Rules 702.138a, 601.2a: the cards for the cost are others, and the spell can
/// be cast again after it was countered.
#[test]
fn escape() {
    let ox = costs(
        has(
            creature("Ox", 1, 1),
            json!({"escape": [{"mana": "{0}"}, {"exile": {"count": 2}}]}),
        ),
        "{9}",
    );
    let ox = with(
        ox,
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 1]], "if": {"cast_as": "escape"}}}]}),
    );
    let mut t = game(vec![ox, dig(2), no(), blink(), song("Song")])
        .on_top(A, &["Ox", "Pebble"])
        .hand(A, &["Dig", "Song", "Song", "Blink"])
        .hand(B, &["No"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert_eq!(t.game.player(A).graveyard.len(), 3);
    t.cast_by(A, "Ox", "escape");
    t.whatever();
    assert_eq!(t.game.exile().len(), 2);
    let spell = top(&t);
    t.cast_and_resolve(B, "No", &[spell]);
    assert!(t.in_graveyard(A, "Ox") && !t.castable("Ox"));
    t.cast_and_resolve(A, "Song", &[]);
    assert!(!t.castable("Ox"), "it does not count itself");
    t.cast_and_resolve(A, "Song", &[]);
    t.cast_by(A, "Ox", "escape");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Ox"), (2, 2));
    let it = t.target("Ox");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert_eq!(t.pt("Ox"), (1, 1));
}

/// Rules 702.196a, 702.188a: a creature goes back to the hand as part of the
/// cost. For web-slinging it has to be tapped. The spell from the graveyard is
/// exiled even if it is countered.
#[test]
fn returning_a_creature_as_a_cost() {
    let mut t = game(vec![
        costs(has(song("Beam"), json!({"beam_me_up": "{0}"})), "{9}"),
        costs(has(creature("Spider", 2, 2), json!({"web_slinging": "{0}"})), "{9}"),
        creature("Bear", 2, 2),
        creature("Ox", 2, 2),
        dig(1),
        no(),
        on_creature("Turn", json!({"tap": {"target": 0}})),
    ])
    .field(A, &["Bear"])
    .on_top(A, &["Beam"])
    .hand(A, &["Dig", "Turn", "Ox", "Spider"])
    .hand(B, &["No"])
    .start();
    t.cast_and_resolve(A, "Dig", &[]);
    t.cast_by(A, "Beam", "beam me up");
    t.whatever();
    assert!(t.holds(A, "Bear"));
    let spell = top(&t);
    t.cast_and_resolve(B, "No", &[spell]);
    assert!(t.in_exile("Beam"));

    t.cast_and_resolve(A, "Ox", &[]);
    t.cast_and_resolve(A, "Bear", &[]);
    t.give_priority(A);
    assert!(!t.castable("Spider"));
    let it = t.target("Ox");
    t.cast_and_resolve(A, "Turn", &[it]);
    t.cast_by(A, "Spider", "web-slinging");
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Ox") && t.lives("Bear") && t.lives("Spider"));
}

/// Rules 702.49d, 903.8: from the command zone. That is no spell, so the next
/// one costs no more than before, and triggers for spells do not see it.
#[test]
fn commander_ninjutsu() {
    let ninja = with(
        costs(creature("Yuki", 2, 2), "{1}"),
        json!({"supertypes": ["legendary"], "keywords": [{"commander_ninjutsu": "{0}"}]}),
    );
    let bounce = on_creature("Bounce", json!({"return_to_hand": {"target": 0}}));
    let mut t = game(vec![
        ninja,
        creature("Rat", 1, 1),
        mana_rock("Pearl", "{C}"),
        kill(),
        bounce,
    ])
    .commanders(A, &["Yuki"])
    .field(A, &["Rat", "Pearl"])
    .hand(A, &["Kill", "Bounce"])
    .start();
    t.attack(&["Rat"]);
    t.to(Step::DeclareBlockers);
    use_card(&mut t, A, "Yuki");
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Rat") && t.object("Yuki").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    let it = t.target("Yuki");
    t.cast_and_resolve(A, "Kill", &[it]);
    if t.asked() != "priority" {
        t.yes();
    }
    t.give_priority(A);
    assert!(t.in_command(A, "Yuki").is_some());
    assert!(t.castable("Yuki"), "for one mana");
}

/// Rules 702.49a, 702.49d: a ninja commander in the hand works as well.
#[test]
fn commander_ninjutsu_from_the_hand() {
    let ninja = with(
        costs(creature("Yuki", 2, 2), "{9}"),
        json!({"supertypes": ["legendary"], "keywords": [{"commander_ninjutsu": "{0}"}]}),
    );
    let mut t = game(vec![ninja, creature("Rat", 1, 1)])
        .field(A, &["Rat"])
        .hand(A, &["Yuki"])
        .start();
    t.attack(&["Rat"]);
    t.to(Step::DeclareBlockers);
    use_card(&mut t, A, "Yuki");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Yuki") && t.holds(A, "Rat"));
}

/// Rule 702.124d: each of two commanders has its own tax, and damage from both
/// is not added up (rule 903.10a).
#[test]
fn two_commanders_are_apart() {
    let lord = |name| {
        with(
            costs(creature(name, 11, 11), "{1}"),
            json!({"supertypes": ["legendary"], "keywords": ["partner"]}),
        )
    };
    let mut t = game(vec![
        lord("Ann"),
        lord("Ben"),
        kill(),
        mana_rock("Pearl", "{C}"),
        instant(
            "Feast",
            &[json!({"player": "any"})],
            json!([{"gain_life": {"who": {"target": 0}, "amount": 99}}]),
        ),
    ])
    .commanders(A, &["Ann", "Ben"])
    .field(A, &["Pearl", "Pearl", "Pearl"])
    .hand(A, &["Kill", "Feast"])
    .start();
    t.cast_and_resolve(A, "Feast", &[Target::Player(B)]);
    t.cast_commander(A, "Ann");
    t.resolve_all();
    let it = t.target("Ann");
    t.cast_and_resolve(A, "Kill", &[it]);
    if t.asked() != "priority" {
        t.yes();
    }
    t.give_priority(A);
    // Two Pearls are left: enough for Ben, not for Ann with the tax.
    assert_eq!(t.ways("Ben").len(), 1);
    assert!(t.ways("Ann").is_empty());
    t.cast_commander(A, "Ben");
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_commander(A, "Ann");
    t.resolve_all();
    t.go_to_turn(5, Step::BeginCombat);
    t.attack(&["Ann", "Ben"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20 + 99 - 22);
    assert!(!t.game.player(B).lost, "11 from each");
    t.go_to_turn(7, Step::BeginCombat);
    t.attack(&["Ann"]);
    t.until(|_| false);
    assert!(t.game.player(B).lost, "22 from Ann");
}

// ---- Searching ----

/// Rule 702.124j: the player who is targeted searches, if they want, in their
/// own library.
#[test]
fn partner_with() {
    let ann = has(creature("Ann", 1, 1), json!({"partner_with": {"named": "Ben"}}));
    let mut t = game(vec![ann, creature("Ben", 1, 1)])
        .on_top(B, &["Pebble", "Ben"])
        .hand(A, &["Ann"])
        .start();
    t.cast(A, "Ann", &[]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve();
    assert_eq!(t.game.decision().unwrap().player, B);
    t.yes();
    assert_eq!(t.game.decision().unwrap().player, B);
    let ben = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Object(_)))
        .unwrap()
        .clone();
    t.submit(ben);
    if t.asked() != "priority" {
        t.whatever();
    }
    assert!(t.holds(B, "Ben"));
}

/// Rules 702.71a, 702.53a, 608.2h: the mana value of the creature that was
/// sacrificed, with X as 0. Face-down cards and tokens have their own.
#[test]
fn transfigure() {
    let mut t = game(vec![
        costs(
            has(creature("Fleshling", 2, 2), json!({"transfigure": "{0}"})),
            "{X}{2}",
        ),
        costs(creature("Bear", 2, 2), "{2}"),
        costs(creature("Ox", 3, 3), "{3}"),
        costs(song("Song"), "{2}"),
    ])
    .field(A, &["Fleshling"])
    .on_top(A, &["Bear", "Ox", "Song"])
    .start();
    t.activate(A, "Fleshling", &[]);
    t.resolve();
    let found: Vec<_> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Object(id) => Some(t.game.name(*id)),
            _ => None,
        })
        .collect();
    assert_eq!(found, ["Bear"]);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Bear") && t.in_graveyard(A, "Fleshling"));
}

// ---- What a card is ----

/// Rules 613.3, 604.3, 613.6: these abilities say what the card is. They are
/// applied before other effects of the same kind, however old those are, and
/// they have done their work when a creature loses its abilities.
#[test]
fn changeling_and_devoid_come_first() {
    let all = |name, gives: Json| {
        enchantment(
            name,
            json!([{"static": {"affects": {"type": "creature"}, "gives": gives}}]),
        )
    };
    let shape = has(creature("Shape", 1, 1), json!("changeling"));
    let drone = costs(has(creature("Drone", 1, 1), json!("devoid")), "{U}");
    let cards = vec![
        shape,
        drone,
        all("Swamp Song", json!([{"set_creature_types": ["Frog"]}])),
        all("Red Moon", json!([{"set_colors": ["R"]}])),
        all("Silence", json!(["lose_all_abilities"])),
        mana_rock("Pearl", "{U}"),
        enchantment("Orb", json!([])),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Swamp Song", "Red Moon", "Pearl"])
        .hand(A, &["Shape", "Drone"])
        .start();
    t.cast_and_resolve(A, "Shape", &[]);
    t.cast_and_resolve(A, "Drone", &[]);
    assert!(t.now("Shape").is_a("Frog") && !t.now("Shape").is_a("Goblin"));
    assert_eq!(t.now("Drone").colors.iter().copied().collect::<Vec<_>>(), [Color::R]);

    let mut t = game(cards)
        .field(A, &["Silence", "Pearl"])
        .hand(A, &["Shape", "Drone"])
        .start();
    t.cast_and_resolve(A, "Shape", &[]);
    t.cast_and_resolve(A, "Drone", &[]);
    assert!(t.now("Shape").is_a("Goblin") && t.now("Shape").keywords.is_empty());
    assert!(t.now("Drone").colors.is_empty());
}

/// Rules 702.36b, 702.13b, 702.114a: a devoid creature is not black, whatever its
/// mana cost says, and a colourless one shares no colour with anything.
#[test]
fn evasion_and_colourless_creatures() {
    let black = |c: Json| costs(c, "{B}");
    let can_block = |attacker: Json, blocker: Json| {
        let (a, b) = (
            attacker["name"].as_str().unwrap().to_string(),
            blocker["name"].as_str().unwrap().to_string(),
        );
        let mut t = game(vec![attacker, blocker]).field(A, &[&a]).field(B, &[&b]).start();
        t.attack(&[&a]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        t.asked() == "declare_blockers"
    };
    let ghost = has(creature("Ghost", 2, 2), json!("fear"));
    assert!(can_block(ghost.clone(), black(creature("Rat", 1, 1))));
    assert!(!can_block(ghost, black(has(creature("Drone", 1, 1), json!("devoid")))));
    let brute = |more: Json| black(with(creature("Brute", 2, 2), json!({ "keywords": more })));
    assert!(can_block(brute(json!(["intimidate"])), black(creature("Rat", 1, 1))));
    assert!(!can_block(
        brute(json!(["intimidate", "devoid"])),
        black(creature("Rat", 1, 1))
    ));
}

/// Two modes: gain 1 life, or 1 damage to a creature. Both with entwine.
fn charm() -> Json {
    with(
        song("Charm"),
        json!({"keywords": [{"entwine": "{1}"}], "spell": {
            "modes": [
                {"text": "Life", "effects": [gain(1)]},
                {"text": "Harm", "targets": [{"what": a_creature()}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}
            ],
            "choose": {"if": {"is": {"paid": "entwine"}, "then": 2, "else": 1}}
        }}),
    )
}

/// Rules 702.42a, 702.42b, 700.2a, 707.10: every mode, in the order they are
/// written, and a copy has them too. Without a target for one mode there is no
/// entwining.
#[test]
fn entwine() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let start = |b: &[&str]| {
        game(vec![charm(), echo.clone(), vault(), creature("Ox", 3, 3)])
            .field(A, &["Vault"])
            .field(B, b)
            .hand(A, &["Charm", "Echo"])
            .start()
    };
    let answer = |t: &mut Table| {
        while t.asked() != "priority" {
            let ox = t.options().iter().find(|c| matches!(c, Choice::Target(_)));
            let c = if t.asked() == "pay_extra" {
                Choice::Yes
            } else {
                ox.unwrap_or(&t.options()[0]).clone()
            };
            t.submit(c);
        }
    };
    let mut t = start(&["Ox"]);
    t.give_priority(A);
    let charm = *t
        .game
        .player(A)
        .hand
        .iter()
        .find(|c| t.game.name(**c) == "Charm")
        .unwrap();
    t.submit(Choice::Cast(charm));
    answer(&mut t);
    let spell = top(&t);
    t.cast(A, "Echo", &[spell]);
    t.resolve();
    if t.asked() != "priority" {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.object("Ox").damage), (22, 2));

    let mut t = start(&[]);
    t.give_priority(A);
    let charm = *t
        .game
        .player(A)
        .hand
        .iter()
        .find(|c| t.game.name(**c) == "Charm")
        .unwrap();
    t.submit(Choice::Cast(charm));
    answer(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rules 702.63a, 702.32a, 707.2: copies get the counters as well. With fading
/// the creature stays one turn longer. A creature that had no time counter at
/// all is not sacrificed.
#[test]
fn copies_that_vanish_and_fade() {
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = game(vec![
        has(creature("Mist", 1, 1), json!({"vanishing": 2})),
        has(creature("Dust", 1, 1), json!({"fading": 1})),
        twin,
        on_creature(
            "Clean",
            json!({"remove_counters": {"from": {"target": 0}, "kind": "time"}}),
        ),
        on_creature("Stay", json!({"put_counters": {"on": {"target": 0}, "kind": "time"}})),
    ])
    .hand(A, &["Mist", "Dust", "Twin", "Twin", "Clean", "Clean"])
    .start();
    for name in ["Mist", "Dust"] {
        t.cast_and_resolve(A, name, &[]);
        let it = t.target(name);
        t.cast_and_resolve(A, "Twin", &[it]);
        assert_eq!(t.all_on_field(name).len(), 2);
    }
    let first = Target::Object(t.all_on_field("Mist")[0]);
    t.cast_and_resolve(A, "Clean", &[first]);
    assert_eq!(t.all_on_field("Mist").len(), 2);
    t.cast_and_resolve(A, "Clean", &[first]);
    assert_eq!(t.all_on_field("Mist").len(), 1, "the last one was removed");
    t.go_to_turn(3, Step::Draw);
    assert_eq!((t.all_on_field("Mist").len(), t.all_on_field("Dust").len()), (1, 2));
    t.go_to_turn(5, Step::Draw);
    assert_eq!((t.all_on_field("Mist").len(), t.all_on_field("Dust").len()), (0, 0));
}

/// Rules 702.184a, 302.6, 608.2h: a creature that just came can help, and its
/// last power counts.
#[test]
fn station_with_new_creatures() {
    let ship = with(
        card("Ship", json!({"types": ["artifact"]})),
        json!({"keywords": ["station"]}),
    );
    let mut t = game(vec![
        ship,
        creature("Bear", 2, 2),
        creature("Wall", -1, 5),
        gives("Grow", json!([{"add_pt": [2, 2]}]), "end_of_turn"),
        kill(),
    ])
    .field(A, &["Ship"])
    .hand(A, &["Bear", "Wall", "Grow"])
    .hand(B, &["Kill"])
    .start();
    t.cast_and_resolve(A, "Bear", &[]);
    t.activate(A, "Ship", &[]);
    t.whatever();
    assert!(t.object("Bear").tapped);
    let bear = t.target("Bear");
    t.cast(A, "Grow", &[bear]);
    t.resolve();
    t.cast(B, "Kill", &[bear]);
    t.resolve();
    t.resolve_all();
    assert_eq!(counters(&t, "Ship", "charge"), 4);
    t.cast_and_resolve(A, "Wall", &[]);
    t.activate(A, "Ship", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, "Ship", "charge"), 4, "no negative number");
}

/// Rules 702.98a, 702.112a: any +1/+1 counter stops an unleashed creature from
/// blocking. Renown is a mark of the creature, which copies do not have.
#[test]
fn unleash_and_renown_with_other_counters() {
    let grow = on_creature("Grow", json!({"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}));
    let mut t = game(vec![
        has(creature("Ogre", 2, 2), json!("unleash")),
        creature("Bear", 2, 2),
        grow,
        has(creature("Hero", 1, 1), json!({"renown": 1})),
        clone(),
    ])
    .field(A, &["Hero"])
    .field(B, &["Ogre"])
    .hand(A, &["Clone"])
    .hand(B, &["Grow"])
    .start();
    t.attack(&["Hero"]);
    let it = t.target("Ogre");
    t.cast_and_resolve(B, "Grow", &[it]);
    t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
    assert_eq!(t.game.step(), Step::PostcombatMain);
    assert_eq!(t.pt("Hero"), (2, 2));
    let first = t.on_field("Hero");
    let copy = copy_it(&mut t, "Hero");
    t.go_to_turn(3, Step::BeginCombat);
    t.go_to_attackers();
    for attacker in [first, copy] {
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(B),
        });
    }
    t.to(Step::PostcombatMain);
    let size = |t: &Table, id| t.game.characteristics(id).unwrap().power;
    assert_eq!((size(&t, first), size(&t, copy)), (Some(2), Some(2)));
}

/// Rules 702.128a, 707.9b, 702.157a: what an embalmed token is belongs to what
/// can be copied. Squad makes copies of a creature that is gone.
#[test]
fn copies_of_tokens_that_were_changed() {
    let mummy = subtype(
        has(costs(creature("Mummy", 2, 3), "{0}"), json!({"embalm": "{0}"})),
        "Human",
    );
    let mut t = game(vec![mummy, dig(1), clone()])
        .on_top(A, &["Mummy"])
        .hand(A, &["Dig", "Clone"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    use_card(&mut t, A, "Mummy");
    t.resolve_all();
    let copy = copy_it(&mut t, "Mummy");
    let now = t.game.characteristics(copy).unwrap();
    assert!(now.is_a("Zombie") && now.is_a("Human") && now.colors.contains(&Color::W));

    let mut t = game(vec![
        has(creature("Guard", 2, 2), json!({"squad": "{1}"})),
        vault(),
        kill(),
    ])
    .field(A, &["Vault"])
    .hand(A, &["Guard"])
    .hand(B, &["Kill"])
    .start();
    t.cast(A, "Guard", &[]);
    t.yes();
    t.yes();
    t.no();
    t.whatever();
    t.resolve();
    let it = t.target("Guard");
    t.cast_and_resolve(B, "Kill", &[it]);
    assert_eq!(t.all_on_field("Guard").len(), 2);
}

/// Rules 702.58a, 603.4: the counter can go to a creature of an opponent. The
/// condition is checked again.
#[test]
fn graft_for_everyone() {
    let mut t = game(vec![
        has(creature("Sage", 0, 1), json!({"graft": 1})),
        with(creature("Bear", 2, 2), json!({"keywords": ["flash"]})),
        on_creature(
            "Clean",
            json!({"remove_counters": {"from": {"target": 0}, "kind": "+1/+1"}}),
        ),
    ])
    .hand(A, &["Sage", "Sage", "Clean"])
    .hand(B, &["Bear", "Bear"])
    .start();
    t.cast_and_resolve(A, "Sage", &[]);
    t.cast(B, "Bear", &[]);
    t.resolve();
    t.resolve();
    t.yes();
    assert_eq!((t.pt("Bear"), t.pt("Sage")), ((3, 3), (0, 1)));
    t.cast_and_resolve(A, "Sage", &[]);
    let with_counter = |t: &Table| {
        let all = t.all_on_field("Sage");
        all.into_iter()
            .find(|i| !t.game.object(*i).unwrap().counters.is_empty())
    };
    t.cast(B, "Bear", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1, "only the one with a counter");
    let it = Target::Object(with_counter(&t).unwrap());
    t.cast(A, "Clean", &[it]);
    t.resolve();
    t.resolve();
    assert_eq!(t.asked(), "priority");
}

/// Rules 702.38a, 702.38b, 702.73a: a changeling in the hand shares a type with
/// every creature that has one. Other cards do not.
#[test]
fn amplify_with_changelings() {
    let slivers = |name: &str| subtype(creature(name, 1, 1), "Sliver");
    let mut t = game(vec![
        with(slivers("Queen"), json!({"keywords": [{"amplify": 1}, {"amplify": 2}]})),
        has(creature("Shape", 1, 1), json!("changeling")),
        subtype(creature("Bear", 2, 2), "Bear"),
    ])
    .hand(A, &["Queen", "Shape", "Bear"])
    .start();
    t.cast(A, "Queen", &[]);
    t.resolve();
    for _ in 0..2 {
        assert!(!t
            .options()
            .iter()
            .any(|c| matches!(c, Choice::Object(id) if t.game.name(*id) == "Bear")));
        while t.asked() != "priority" {
            let shape = t.options().iter().position(|c| {
                matches!(c, Choice::Object(id) if t.game.name(*id) == "Shape")
                    || *c == Choice::Number(1)
                    || *c == Choice::Yes
            });
            t.submit(t.options()[shape.unwrap_or(0)].clone());
        }
    }
    assert_eq!(t.pt("Queen"), (4, 4));
    assert_eq!(t.hand_size(A), 2);
}

/// Rules 702.101a, 702.101b: each instance asks for itself. Life that nobody
/// lost is not gained.
#[test]
#[ignore = "engine: extort gains life for opponents who cannot lose any (702.101a)"]
fn extort_and_players_who_lose_no_life() {
    let shield = enchantment(
        "Shield",
        json!([{"rules_for": {"who": "you", "rules": ["cant_lose_life"]}}]),
    );
    let clerk = with(creature("Clerk", 1, 1), json!({"keywords": ["extort", "extort"]}));
    let mut t = game(vec![clerk, song("Song"), mana_rock("Rock", "{W}{W}"), shield])
        .players(3)
        .field(A, &["Clerk", "Rock"])
        .field(B, &["Shield"])
        .hand(A, &["Song"])
        .start();
    t.cast(A, "Song", &[]);
    for _ in 0..2 {
        t.resolve();
        t.yes();
        t.whatever();
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20 + 1 + 2, 20, 18));
}

/// Rules 702.105a, 508.4: dethrone triggers for the player with the most life or
/// tied for it, not for a planeswalker.
#[test]
fn dethrone_and_planeswalkers() {
    let mut t = game(vec![has(creature("Rebel", 2, 2), json!("dethrone")), walker("Mage")])
        .players(3)
        .field(A, &["Rebel"])
        .field(B, &["Mage"])
        .life(C, 19)
        .start();
    let mage = t.target("Mage");
    t.attack_what(mage, &["Rebel"]);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(4, Step::BeginCombat);
    t.attack(&["Rebel"]);
    assert_eq!(t.game.stack().len(), 1);
}

// ---- Given by something else ----

/// "Other creatures you control have ...".
fn gift(name: &str, keyword: Json) -> Json {
    let yours = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    enchantment(
        name,
        json!([{"static": {"affects": yours, "gives": [{ "add_keyword": keyword }]}}]),
    )
}

/// Rules 603.10a, 702.93a, 113.10a: a creature remembers the undying that it was
/// given, also when the giver dies with it, but does not keep it.
#[test]
fn undying_from_a_lord_that_dies_too() {
    let others = json!({"all": [{"type": "creature"}, {"controller": "you"}, "other"]});
    let lord = with(
        creature("Lord", 2, 2),
        json!({"abilities": [{"static": {"affects": others, "gives": [{"add_keyword": "undying"}]}}]}),
    );
    let wipe = instant("Wipe", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![lord, wipe, creature("Bear", 2, 2), kill()])
        .field(A, &["Lord", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Wipe", "Kill"])
        .start();
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!((t.pt("Bear"), t.lives("Lord")), ((3, 3), false));
    assert_eq!(t.game.controller(t.on_field("Bear")), Some(A));
    assert!(t.now("Bear").keywords.is_empty());
}

/// Rules 702.25c, 702.83b, 613.7: what it has already and what it is given count
/// as two. An older gift is lost with the other abilities, a newer one is not.
#[test]
fn given_a_second_time() {
    let mut t = game(vec![
        has(creature("Knight", 1, 9), json!("flanking")),
        gift("Horn", json!("flanking")),
        gift("Hymn", json!("exalted")),
        creature("Ox", 5, 5),
        blank(),
    ])
    .field(A, &["Knight", "Horn"])
    .field(B, &["Ox"])
    .hand(A, &["Blank", "Hymn", "Horn"])
    .start();
    t.attack(&["Knight"]);
    t.block(&[("Ox", "Knight")]);
    t.resolve_all();
    assert_eq!(t.pt("Ox"), (3, 3));
    t.go_to_turn(3, Step::PrecombatMain);
    let it = t.target("Knight");
    t.cast_and_resolve(A, "Hymn", &[]);
    t.cast_and_resolve(A, "Blank", &[it]);
    assert!(t.now("Knight").keywords.is_empty());
    t.cast_and_resolve(A, "Horn", &[]);
    assert_eq!(t.now("Knight").keywords.len(), 1);
    t.attack(&["Knight"]);
    assert!(t.game.stack().is_empty(), "exalted is gone");
    t.block(&[("Ox", "Knight")]);
    t.resolve_all();
    assert_eq!(t.pt("Ox"), (4, 4));
}

/// Rules 614.12, 702.136b, 702.98a: a creature that will have riot or unleash on
/// the battlefield because of something there may use it as it enters.
#[test]
fn riot_and_unleash_for_creatures_that_enter() {
    let mut t = game(vec![
        has(creature("Ogre", 2, 2), json!("riot")),
        gift("Rhythm", json!("riot")),
        gift("Chain", json!("unleash")),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Rhythm"])
    .field(B, &["Chain"])
    .hand(A, &["Ogre"])
    .hand(B, &["Bear"])
    .start();
    t.cast(A, "Ogre", &[]);
    t.resolve();
    t.yes();
    t.no();
    assert_eq!(t.asked(), "priority");
    assert_eq!(t.pt("Ogre"), (3, 3));
    assert!(t.now("Ogre").has(&Keyword::Haste));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Bear", &[]);
    t.resolve();
    t.yes();
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rules 702.24b, 702.63a: a creature that is given cumulative upkeep starts
/// without counters. The counters stay when the ability goes.
#[test]
fn cumulative_upkeep_that_is_given() {
    let mut t = game(vec![
        has(creature("Frost", 2, 2), json!({"cumulative_upkeep": [{"pay_life": 1}]})),
        gift("Dream", json!({"cumulative_upkeep": [{"pay_life": 2}]})),
    ])
    .field(A, &["Frost", "Dream"])
    .start();
    let mut paid = vec![];
    for _ in 0..2 {
        t.until(|t| t.asked() == "may_pay");
        assert_eq!(t.game.turn(), 3);
        let before = t.life(A);
        t.yes();
        t.whatever();
        paid.push(before - t.life(A));
    }
    // One age counter for the first of them, two for the second.
    assert!(paid == [1, 4] || paid == [2, 2], "{paid:?}");
    assert_eq!(counters(&t, "Frost", "age"), 2);
}

/// Rules 707.9a, 604.3a: "except it has changeling" is part of what is copied,
/// so it defines the types like the printed one, and other copies have it too.
#[test]
fn a_copy_with_changeling() {
    let omni = with(
        creature("Omni", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"of": {"type": "creature"}, "except": [{"add_keyword": "changeling"}]}}]}),
    );
    let frogs = enchantment(
        "Croak",
        json!([{"static": {"affects": {"type": "creature"}, "gives": [{"set_creature_types": ["Frog"]}]}}]),
    );
    let mut t = game(vec![omni, clone(), frogs, subtype(creature("Bear", 2, 2), "Bear")])
        .field(B, &["Bear"])
        .hand(A, &["Omni", "Clone", "Croak"])
        .start();
    let bear = t.on_field("Bear");
    t.cast(A, "Omni", &[]);
    t.resolve();
    t.submit(Choice::Object(bear));
    let omni = *t.all_on_field("Bear").iter().find(|i| **i != bear).unwrap();
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(omni));
    let all = t.all_on_field("Bear");
    let goblins = |t: &Table| -> Vec<bool> {
        let is = |i: &ObjectId| t.game.characteristics(*i).unwrap().is_a("Goblin");
        all.iter().map(is).collect()
    };
    assert_eq!(goblins(&t), [false, true, true]);
    t.cast_and_resolve(A, "Croak", &[]);
    assert_eq!(goblins(&t), [false, false, false]);
}

/// Rules 113.10a, 702.28b: shadow can be taken away and given, and matters as
/// blockers are declared.
#[test]
fn shadow_that_comes_and_goes() {
    let lose = gives("Light", json!([{"remove_keyword": "shadow"}]), "end_of_turn");
    let gain = gives("Dark", json!([{"add_keyword": "shadow"}]), "end_of_turn");
    let start = || {
        game(vec![
            has(creature("Dauthi", 2, 2), json!("shadow")),
            creature("Bear", 2, 2),
            lose.clone(),
            gain.clone(),
        ])
        .field(A, &["Dauthi"])
        .field(B, &["Bear"])
        .hand(A, &["Light", "Dark"])
        .start()
    };
    for (spell, on, blocks) in [("", "", false), ("Light", "Dauthi", true), ("Dark", "Bear", true)] {
        let mut t = start();
        t.attack(&["Dauthi"]);
        if !spell.is_empty() {
            let it = t.target(on);
            t.cast_and_resolve(A, spell, &[it]);
        }
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        assert_eq!(t.asked() == "declare_blockers", blocks, "{spell}");
    }
}
