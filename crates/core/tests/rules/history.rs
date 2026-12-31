//! What happened earlier in the turn, and limits on triggers and activations.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn at_least(what: Json, n: u32) -> Json {
    json!({"at_least": [{"happened": what}, n]})
}
fn mine() -> Json {
    json!({"all": [{"type": "creature"}, {"controller": "you"}]})
}
fn kill() -> Json {
    instant(
        "Kill",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}
fn ability(cost: Json, condition: Json, effects: Json) -> Json {
    json!({"activated": {"cost": cost, "if": condition, "do": {"effects": effects}}})
}
/// An enchantment with one triggered ability; `more` adds to it.
fn when(name: &str, when: Json, more: Json, effects: Json) -> Json {
    let mut a = trigger(when, effects);
    for (k, v) in more.as_object().unwrap() {
        a["triggered"][k] = v.clone();
    }
    card(name, json!({"types": ["enchantment"], "abilities": [a]}))
}

/// Rule 608.2h: the dead creature counts as it was, and only this turn.
#[test]
fn a_creature_died_this_turn() {
    let mine_died = json!({"dies": mine()});
    let revenge = instant(
        "Revenge",
        &[],
        json!([{"gain_life": {"amount": {"happened": mine_died}}},
               {"if": {"is": at_least(json!({"dies": {"type": "creature"}}), 2), "then": [{"gain_life": {"amount": 10}}]}}]),
    );
    let mut t = game(vec![revenge, kill(), creature("Ox", 2, 2), creature("Cow", 2, 2)])
        .field(A, &["Ox"])
        .field(B, &["Cow"])
        .hand(A, &["Kill", "Kill", "Revenge", "Revenge", "Revenge"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Kill", &[ox]);
    t.cast_and_resolve(A, "Revenge", &[]);
    assert_eq!(t.life(A), 21);
    let cow = t.target("Cow");
    t.cast_and_resolve(A, "Kill", &[cow]);
    t.cast_and_resolve(A, "Revenge", &[]);
    assert_eq!(t.life(A), 32);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Revenge", &[]);
    assert_eq!(t.life(A), 32);
}

#[test]
fn life_gained_this_turn_is_added_up() {
    let gain = instant("Gain", &[], json!([{"gain_life": {"amount": 3}}]));
    let echo = instant(
        "Echo",
        &[],
        json!([{"lose_life": {"who": "each_opponent", "amount": {"total_of": {"gains_life": "you"}}}}]),
    );
    let mut t = game(vec![gain, echo]).hand(A, &["Gain", "Gain", "Echo"]).start();
    for c in ["Gain", "Gain", "Echo"] {
        t.cast_and_resolve(A, c, &[]);
    }
    assert_eq!(t.life(B), 14);
}

/// A static ability changes as soon as the event happens.
#[test]
fn static_abilities_can_look_back() {
    let raider = with(
        creature("Raider", 1, 1),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"add_pt": [2, 0]}],
            "if": at_least(json!({"attack_with": {}}), 1)}}]}),
    );
    let mut t = game(vec![raider, creature("Ox", 2, 2)])
        .field(A, &["Raider", "Ox"])
        .start();
    assert_eq!(t.pt("Raider"), (1, 1));
    t.attack(&["Ox"]);
    assert_eq!(t.pt("Raider"), (3, 1));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Raider"), (1, 1));
}

#[test]
fn the_second_spell_each_turn() {
    let free = instant("Free", &[], json!([{"scry": 0}]));
    let two = when(
        "Two",
        json!({"casts_spell": {"who": "any"}}),
        json!({"nth": 2}),
        json!([{"gain_life": {"amount": 1}}]),
    );
    let mut t = game(vec![free, two])
        .field(A, &["Two"])
        .hand(A, &["Free", "Free", "Free"])
        .hand(B, &["Free"])
        .start();
    t.cast_and_resolve(A, "Free", &[]);
    // Another player's first spell is not the second one.
    t.cast_and_resolve(B, "Free", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Free", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Free", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 603.2h.
#[test]
fn triggers_only_once_each_turn() {
    let once = when(
        "Once",
        json!({"dies": {"type": "creature"}}),
        json!({"once_per_turn": true}),
        json!([{"gain_life": {"amount": 1}}]),
    );
    let wrath = instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![once, wrath, creature("Ox", 2, 2), creature("Cow", 2, 2)])
        .field(A, &["Once", "Ox", "Cow"])
        .hand(A, &["Wrath"])
        .start();
    t.cast_and_resolve(A, "Wrath", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 602.5b.
#[test]
fn activate_only_if() {
    let life = || json!([{"gain_life": {"amount": 1}}]);
    let shrine = card(
        "Shrine",
        json!({"types": ["artifact"], "abilities": [
            ability(json!([]), at_least(json!({"dies": {"type": "creature"}}), 1), life()),
            ability(json!([]), json!({"all": ["your_turn", {"during": ["upkeep"]}]}), life()),
        ]}),
    );
    let mut t = game(vec![shrine, kill(), creature("Ox", 2, 2)])
        .field(A, &["Shrine", "Ox"])
        .hand(A, &["Kill"])
        .start();
    t.give_priority(A);
    assert_eq!(t.activations("Shrine").len(), 0);
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Kill", &[ox]);
    t.give_priority(A);
    assert_eq!(t.activations("Shrine").len(), 1);
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(t.activations("Shrine").len(), 1);
}

/// Rules 508.3 and 506.5.
#[test]
fn attacking_as_a_group_and_alone() {
    let cards = || {
        vec![
            when(
                "Horn",
                json!({"attack_with": {"what": {"type": "creature"}, "at_least": 2}}),
                json!({}),
                json!([{"gain_life": {"amount": "that_much"}}]),
            ),
            when(
                "Banner",
                json!({"attacks_alone": mine()}),
                json!({}),
                json!([{"modify": {"what": "that", "gives": [{"add_pt": [1, 1]}]}}]),
            ),
            creature("Ox", 2, 2),
            creature("Cow", 2, 2),
        ]
    };
    let mut t = game(cards()).field(A, &["Horn", "Banner", "Ox", "Cow"]).start();
    t.attack(&["Ox", "Cow"]);
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Ox")), (22, (2, 2)));
    let mut t = game(cards()).field(A, &["Horn", "Banner", "Ox", "Cow"]).start();
    t.attack(&["Ox"]);
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Ox")), (20, (3, 3)));
}

/// Rule 509.3g.
#[test]
fn attacking_without_being_blocked() {
    let thief = |n: &str| {
        with(
            creature(n, 1, 1),
            json!({"abilities": [trigger(json!({"unblocked": "this"}), json!([{"lose_life": {"who": "that_player", "amount": 5}}]))]}),
        )
    };
    let mut t = game(vec![thief("Thief"), thief("Crook"), creature("Wall", 0, 5)])
        .field(A, &["Thief", "Crook"])
        .field(B, &["Wall"])
        .start();
    t.attack(&["Thief", "Crook"]);
    t.block(&[("Wall", "Crook")]);
    t.resolve_all();
    assert_eq!(t.life(B), 15);
}

/// Rules 701.21 and 701.26: tapping, untapping and sacrificing are seen, also as costs.
#[test]
fn tapping_and_sacrificing() {
    let gain = |n: u32| json!([{"gain_life": {"amount": n}}]);
    let cards = vec![
        when("Taps", json!({"becomes_tapped": mine()}), json!({}), gain(1)),
        when("Untaps", json!({"becomes_untapped": mine()}), json!({}), gain(10)),
        when(
            "Feast",
            json!({"sacrifices": {"what": {"type": "creature"}}}),
            json!({}),
            gain(100),
        ),
        with(
            creature("Ox", 2, 2),
            json!({"abilities": [{"activated": {"cost": ["sacrifice_this"], "do": {"effects": [{"scry": 0}]}}}]}),
        ),
    ];
    let mut t = game(cards).field(A, &["Taps", "Untaps", "Feast", "Ox"]).start();
    t.attack(&["Ox"]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    t.activate(A, "Ox", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 131);
}

#[test]
fn spells_that_target_something() {
    let hero = with(
        creature("Hero", 1, 1),
        json!({"abilities": [trigger(json!({"casts_spell": {"targets": "this"}}), json!([{"put_counters": {"on": "this", "kind": "+1/+1"}}]))]}),
    );
    let poke = instant(
        "Poke",
        &[json!({"permanent": {"type": "creature"}})],
        json!([{"tap": {"target": 0}}]),
    );
    let mut t = game(vec![hero, poke, creature("Ox", 2, 2)])
        .field(A, &["Hero", "Ox"])
        .hand(A, &["Poke", "Poke"])
        .start();
    let (hero, ox) = (t.target("Hero"), t.target("Ox"));
    t.cast_and_resolve(A, "Poke", &[ox]);
    t.resolve_all();
    assert_eq!(t.pt("Hero"), (1, 1));
    t.cast(A, "Poke", &[hero]);
    t.resolve_all();
    assert_eq!(t.pt("Hero"), (2, 2));
}

/// "A creature dealt damage by this creature this turn dies."
#[test]
fn remembers_who_was_damaged() {
    let hunter = with(
        creature("Hunter", 1, 4),
        json!({"abilities": [trigger(
            json!({"dies": {"all": [{"type": "creature"}, {"this_turn": {"deals_damage": {"source": "this", "to": "creature"}}}]}}),
            json!([{"put_counters": {"on": "this", "kind": "+1/+1"}}]),
        )]}),
    );
    let mut t = game(vec![hunter, kill(), creature("Ox", 0, 2), creature("Cow", 2, 2)])
        .field(A, &["Hunter"])
        .field(B, &["Ox", "Cow"])
        .hand(A, &["Kill", "Kill"])
        .start();
    let (ox, cow) = (t.target("Ox"), t.target("Cow"));
    t.attack(&["Hunter"]);
    t.block(&[("Ox", "Hunter")]);
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Kill", &[cow]);
    t.resolve_all();
    assert_eq!(t.pt("Hunter"), (1, 4));
    t.cast_and_resolve(A, "Kill", &[ox]);
    t.resolve_all();
    assert_eq!(t.pt("Hunter"), (2, 5));
}

/// Rule 400.7: "for each creature that attacked this turn" counts a creature
/// once that attacked twice, but one that left and came back is a new one.
/// "Each opponent you attacked" counts players.
#[test]
fn how_many_attacked() {
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let again = instant(
        "Again",
        &[],
        json!([{"untap": {"each": {"type": "creature"}}}, {"extra_phases": ["combat", "main"]}]),
    );
    let count = |name: &str, what: Json| instant(name, &[], json!([{ "gain_life": {"amount": what} }]));
    let attacks = json!({"attacks": {"type": "creature"}});
    let mut t = game(vec![
        keywords(creature("Runner", 2, 2), &["haste"]),
        creature("Bear", 2, 2),
        blink,
        again,
        count("Objects", json!({ "objects_of": attacks })),
        count("Players", json!({ "players_of": attacks })),
        count("Times", json!({ "happened": attacks })),
    ])
    .players(3)
    .field(A, &["Runner", "Bear"])
    .hand(
        A,
        &["Again", "Again", "Blink", "Objects", "Objects", "Players", "Times"],
    )
    .start();
    let mut life = t.life(A);
    let mut gains = |t: &mut Table, name: &str| {
        t.cast_and_resolve(A, name, &[]);
        let gained = t.life(A) - life;
        life = t.life(A);
        gained
    };
    t.attack(&["Runner", "Bear"]);
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Again", &[]);
    t.attack(&["Runner"]);
    t.to(Step::PostcombatMain);
    assert_eq!(gains(&mut t, "Objects"), 2);
    let runner = t.target("Runner");
    t.cast_and_resolve(A, "Blink", &[runner]);
    t.cast_and_resolve(A, "Again", &[]);
    t.attack_what(Target::Player(C), &["Runner"]);
    t.to(Step::PostcombatMain);
    assert_eq!(gains(&mut t, "Objects"), 3);
    assert_eq!(gains(&mut t, "Times"), 4);
    assert_eq!(gains(&mut t, "Players"), 2);
}

/// "Return all creature cards in your graveyard that were put there from the
/// battlefield this turn": not one that was discarded or that died earlier, and
/// not one that has left the graveyard since (rule 400.7).
#[test]
fn put_there_this_turn() {
    let died = json!({"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}});
    let buried =
        json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"all": [{"type": "creature"}, died]}}});
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Elk", 4, 4),
        kill,
        instant("Drop", &[], json!([{"discard": {}}])),
        instant("Rise", &[], json!([{"put_onto_battlefield": {"what": buried}}])),
    ])
    .field(A, &["Bear", "Wolf"])
    .hand(A, &["Kill", "Kill", "Drop", "Rise", "Rise", "Elk"])
    .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Kill", &[t.target("Wolf")]);
    t.cast(A, "Drop", &[]);
    t.resolve();
    let elk = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Object(id) if t.game.name(*id) == "Elk"));
    let elk = elk.unwrap().clone();
    t.submit(elk);
    assert!(t.in_graveyard(A, "Elk"));
    t.cast_and_resolve(A, "Rise", &[]);
    assert_eq!(["Bear", "Wolf", "Elk"].map(|n| t.lives(n)), [false, true, false]);
}

/// "That entered from your hand", "from exile": the same question for every zone it can
/// come from. A permanent spell comes from the stack.
#[test]
#[ignore = "engine: only for the graveyard it is known where something came from"]
fn where_it_came_from() {
    for zone in ["graveyard", "hand", "exile", "library", "command", "stack"] {
        let from =
            |zone: &str| json!({"this_turn": {"moves": {"what": {"owner": "you"}, "from": zone, "to": "battlefield"}}});
        let watch = card(
            "Watch",
            json!({"types": ["artifact"], "abilities": [
                trigger(json!({"enters": {"all": [{"type": "creature"}, from(zone)]}}), json!([{"gain_life": {"amount": 1}}])),
                trigger(json!({"enters": {"all": [{"type": "creature"}, {"not": from(zone)}]}}), json!([{"gain_life": {"amount": 10}}]))
            ]}),
        );
        let put = |name: &str, what: Json| instant(name, &[], json!([{"put_onto_battlefield": {"what": what}}]));
        let cards = |zone: &str| json!({"cards_in": {"zone": zone, "who": "you", "filter": {"type": "creature"}}});
        let spells = vec![
            put("graveyard", cards("graveyard")),
            put("hand", cards("hand")),
            instant(
                "exile",
                &[],
                json!([{"exile": {"top_cards": {"count": 1}}}, {"put_onto_battlefield": {"what": "last"}}]),
            ),
            put("library", json!({"top_cards": {"count": 1}})),
            put("command", cards("command")),
        ];
        let mut s = game([spells, vec![watch, creature("Bear", 2, 2)]].concat()).field(A, &["Watch"]);
        match zone {
            "graveyard" => s.seat(A).graveyard = vec!["Bear".into()],
            "hand" | "stack" => s = s.hand(A, &["Bear"]),
            "command" => s = s.commanders(A, &["Bear"]),
            _ => s = s.on_top(A, &["Bear"]),
        }
        if zone != "stack" {
            s.seat(A).hand.push(zone.into());
        }
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        t.cast_and_resolve(A, if zone == "stack" { "Bear" } else { zone }, &[]);
        assert_eq!(t.life(A), 21, "{zone}");
    }
}
