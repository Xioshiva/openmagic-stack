//! What only a few cards say: something else instead of being destroyed or untapping, steps and turns
//! that may be skipped, how a turn began, and costs that look at what others have.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn law(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn aura(name: &str, abilities: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": abilities}),
    )
}
fn rules(who: &str, rule: Json) -> Json {
    json!({"rules_for": {"who": who, "rules": [rule]}})
}
fn bolt(n: u32) -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": n, "to": {"target": 0}}}]),
    )
}
/// An instant that gains this much life.
fn count(value: Json) -> Json {
    instant("Count", &[], json!([{"gain_life": {"amount": value}}]))
}

/// "If enchanted creature would be destroyed, instead sacrifice this and remove all damage from it."
#[test]
fn instead_of_being_destroyed() {
    let guard = aura(
        "Guard",
        json!([{"instead_of_destroying": {"what": "host", "healed": true,
            "do": [{"sacrifice_objects": "this"}, {"gain_life": {"amount": 1}}]}}]),
    );
    let doom = instant("Doom", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let end = instant("End", &[a_creature()], json!([{"sacrifice_objects": {"target": 0}}]));
    let mut t = game(vec![guard, doom, end, bolt(3), creature("Bear", 2, 3)])
        .field(A, &["Bear"])
        .hand(A, &["Guard", "Guard", "Guard", "Doom", "Bolt", "Bolt", "End"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Guard", &[bear]);
    t.cast_and_resolve(A, "Bolt", &[bear]);
    assert!(t.lives("Bear") && !t.lives("Guard"));
    assert_eq!((t.object("Bear").damage, t.life(A)), (0, 21));
    t.cast_and_resolve(A, "Guard", &[bear]);
    t.cast_and_resolve(A, "Guard", &[bear]);
    // With two of them, its controller chooses one.
    t.cast_and_resolve(A, "Doom", &[bear]);
    if t.asked() == "save_it" {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert!(t.lives("Bear") && t.lives("Guard"));
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "End", &[bear]);
    assert!(!t.lives("Bear"));
}

/// "If a creature with a wind counter would untap during the untap step, remove the counter instead."
#[test]
fn instead_of_untapping() {
    let winds = law(
        "Winds",
        json!([{"instead_of_untapping": {"what": {"has_counter": "wind"},
            "do": [{"remove_counters": {"from": "that", "kind": "wind"}}]}}]),
    );
    let gust = instant(
        "Gust",
        &[a_creature()],
        json!([{"tap": {"target": 0}}, {"put_counters": {"on": {"target": 0}, "kind": "wind"}}]),
    );
    let mut t = game(vec![winds, gust, creature("Bear", 2, 2), creature("Ox", 2, 2)])
        .field(A, &["Winds", "Bear", "Ox"])
        .hand(A, &["Gust"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Gust", &[bear]);
    t.attack(&["Ox"]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Bear").tapped && t.object("Bear").counters.is_empty());
    assert!(!t.object("Ox").tapped);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.object("Bear").tapped);
}

/// "If you would begin your draw step, you may skip that step instead. If you do, you gain 2 life."
#[test]
fn skipping_a_step() {
    let fast = law(
        "Fast",
        json!([rules(
            "you",
            json!({"may_skip_step": {"step": "draw", "do": [{"gain_life": {"amount": 2}}]}})
        )]),
    );
    for skips in [true, false] {
        let mut t = game(vec![fast.clone()]).field(B, &["Fast"]).start();
        let had = t.hand_size(B);
        t.until(|t| t.asked() == "may");
        assert_eq!((t.game.turn(), t.asked_player()), (2, B));
        if skips {
            t.yes()
        } else {
            t.no()
        }
        t.to(Step::PrecombatMain);
        assert_eq!(t.game.turn(), 2);
        let drawn = t.hand_size(B) - had;
        assert_eq!((drawn, t.life(B)), if skips { (0, 22) } else { (1, 20) });
    }
}

/// "If you would begin your turn while this is tapped, you may skip that turn instead. If you do, untap it."
#[test]
fn skipping_a_turn() {
    let vault = card(
        "Vault",
        json!({"types": ["artifact"], "abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "doesnt_untap"}]}},
            {"rules_for": {"who": "you", "if": {"matches": ["this", "tapped"]},
                "rules": [{"may_skip_turn": {"do": [{"untap": "this"}]}}]}},
            {"activated": {"cost": ["tap"], "do": {"effects": [{"extra_turn": "you"}]}}}]}),
    );
    let mut t = game(vec![vault]).field(A, &["Vault"]).start();
    t.activate(A, "Vault", &[]);
    t.resolve();
    // The extra turn comes first, and it can be skipped, too.
    t.until(|t| t.asked() == "may");
    t.no();
    t.to(Step::PrecombatMain);
    assert_eq!((t.game.turn(), t.game.active_player()), (2, A));
    assert!(t.object("Vault").tapped);
    t.until(|t| t.asked() == "may");
    assert_eq!(t.game.turn(), 3);
    t.yes();
    t.to(Step::PrecombatMain);
    // A's turn did not happen.
    assert_eq!((t.game.turn(), t.game.active_player()), (4, B));
    assert!(!t.object("Vault").tapped);
}

/// "If this was untapped as the turn began" and "the number of cards you had in hand as this turn began".
#[test]
fn how_the_turn_began() {
    let untapped = json!({"count": {"all": [{"type": "creature"}, "began_untapped"]}});
    let bear = creature("Bear", 2, 2);
    for (value, gains) in [(untapped, 1), (json!({"hand_at_turn_start": "you"}), 3)] {
        let calm = law(
            "Calm",
            json!([{"static": {"affects": {"subtype": "Ox"}, "gives": [{"rule": "doesnt_untap"}]}}]),
        );
        let ox = with(creature("Ox", 1, 1), json!({"subtypes": ["Ox"]}));
        let mut t = game(vec![calm, ox, bear.clone(), count(value)])
            .field(A, &["Calm", "Ox", "Bear"])
            .hand(A, &["Count", "Bear", "Bear"])
            .start();
        t.attack(&["Ox"]);
        t.go_to_turn(3, Step::PrecombatMain);
        t.cast(A, "Bear", &[]);
        t.resolve();
        t.cast_and_resolve(A, "Count", &[]);
        assert_eq!(t.life(A), 20 + gains);
    }
}

/// "The second spell cast this turn", and how often kicker was paid for another spell.
#[test]
fn about_spells() {
    let no = instant(
        "No",
        &[json!({"spell": {"cast_as_number": 2}})],
        json!([{"counter": {"target": 0}}]),
    );
    let zap = instant("Zap", &[], json!([{"gain_life": {"amount": 1}}]));
    let mut t = game(vec![no, zap])
        .hand(A, &["Zap", "Zap", "Zap"])
        .hand(B, &["No"])
        .start();
    for _ in 0..3 {
        t.cast(A, "Zap", &[]);
    }
    t.give_priority(B);
    let no = t.options().iter().filter(|c| matches!(c, Choice::Cast { .. })).count();
    assert_eq!(no, 1);
    let second = t.game.stack()[1].id;
    t.cast(B, "No", &[Target::Object(second)]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    let shock = law(
        "Shock",
        json!([trigger(
            json!({"casts_spell": {"who": "you"}}),
            json!([{"gain_life": {"amount": {"times_paid_for": {"cost": "kicker", "of": "that"}}}}])
        )]),
    );
    let kicked = with(creature("Kick", 1, 1), json!({"kicker": "{0}"}));
    let mut t = game(vec![shock, kicked])
        .field(A, &["Shock"])
        .hand(A, &["Kick"])
        .start();
    t.cast(A, "Kick", &[]);
    if t.asked() != "priority" {
        t.yes();
    }
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// "Each player it has dealt damage to this game."
#[test]
fn hurt_this_game() {
    let fallen = with(
        creature("Fallen", 2, 2),
        json!({"abilities": [trigger(json!({"step_begins": {"step": "upkeep", "whose": "you"}}),
            json!([{"damage": {"amount": 1, "to": {"hurt_by": "this"}}}]))]}),
    );
    let mut t = game(vec![fallen]).players(3).field(A, &["Fallen"]).start();
    t.attack_what(Target::Player(C), &["Fallen"]);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!((t.life(B), t.life(C)), (20, 17));
}

/// "X is the number of cards in an opponent's hand."
#[test]
fn x_is_somebodys_number() {
    let table = card(
        "Table",
        json!({"types": ["artifact"], "abilities": [{"activated": {
            "cost": [{"mana": "{X}"}, {"x_is_one_of": {"among": "each_opponent",
                "value": {"count_sel": {"cards_in": {"who": "whom", "zone": "hand"}}}}}],
            "do": {"effects": [{"gain_life": {"amount": "x"}}]}}}]}),
    );
    let lands = ["Land"; 6];
    let land = card(
        "Land",
        json!({"types": ["land"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]}),
    );
    let mut field = vec!["Table"];
    field.extend(lands);
    let mut t = game(vec![table, land])
        .players(3)
        .field(A, &field)
        .hand(B, &["Land", "Land"])
        .hand(C, &["Land", "Land", "Land", "Land"])
        .start();
    let i = t.activations("Table")[0].clone();
    t.submit(i);
    let mut offered: Vec<u32> = (t.options().iter())
        .filter_map(|c| match c {
            Choice::Number(n) => Some(*n),
            _ => None,
        })
        .collect();
    offered.sort();
    assert_eq!(offered, [2, 4]);
}

/// "Tap two untapped creatures you control that share a creature type."
#[test]
fn costs_of_those_that_share_something() {
    let sharing = card(
        "Order",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [{"tap_others": {"what": {"type": "creature"}, "count": 2}}, {"sharing": "creature_type"}],
                "do": {"effects": [{"gain_life": {"amount": 1}}]}}},
            trigger(json!({"does": {"what": {"type": "creature"}, "word": "is tapped for", "to": "this"}}),
                json!([{"gain_life": {"amount": 10}}]))]}),
    );
    let of = |n: &str, kinds: &[&str]| with(creature(n, 1, 1), json!({ "subtypes": kinds }));
    let cards = vec![
        sharing,
        of("Elf", &["Elf"]),
        of("Orc", &["Orc"]),
        of("Mix", &["Elf", "Orc"]),
    ];
    let t = game(cards.clone()).field(A, &["Order", "Elf", "Orc"]).start();
    assert!(t.activations("Order").is_empty());
    let mut t = game(cards).field(A, &["Order", "Elf", "Orc", "Mix"]).start();
    let i = t.activations("Order")[0].clone();
    t.submit(i);
    t.whatever();
    t.resolve_all();
    assert!(t.object("Mix").tapped && t.life(A) == 41);
}

/// "This creature can block Dragons as though it had reach."
#[test]
fn reach_against_some() {
    let hunter = with(
        creature("Hunter", 1, 1),
        json!({"abilities": [{"static": {"affects": "this",
            "gives": [{"combat": {"reach_against": {"subtype": "Dragon"}}}]}}]}),
    );
    for (kind, blocks) in [("Dragon", true), ("Bird", false)] {
        let flyer = with(
            creature("Flyer", 2, 2),
            json!({"subtypes": [kind], "keywords": ["flying"]}),
        );
        let mut t = game(vec![hunter.clone(), flyer])
            .field(A, &["Flyer"])
            .field(B, &["Hunter"])
            .start();
        t.attack(&["Flyer"]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
        assert_eq!(t.asked() == "declare_blockers", blocks);
    }
}

/// "Decrease that player's speed by 1. This can't reduce it below 1."
#[test]
fn slowing_down() {
    let up = instant("Push", &[], json!([{"speed_up": "you"}]));
    let down = instant("Brake", &[], json!([{"slow_down": "you"}]));
    let cards = vec![up, down, count(json!({"tally": {"of": "speed"}}))];
    let mut t = game(cards)
        .hand(A, &["Push", "Push", "Brake", "Brake", "Brake", "Count"])
        .start();
    for c in ["Push", "Push", "Brake", "Brake", "Brake", "Count"] {
        t.cast_and_resolve(A, c, &[]);
    }
    assert_eq!(t.life(A), 21);
}

/// "Put that card onto the battlefield under its controller's control", and who had how many extra turns.
#[test]
fn under_whose_control() {
    let give = instant(
        "Give",
        &[
            json!({"card_in": {"zone": "graveyard", "filter": "any"}}),
            json!({"player": "any"}),
        ],
        json!([{"put_onto_battlefield": {"what": {"target": 0}, "under": {"target": 1}}}]),
    );
    let mill = instant("Mill", &[], json!([{"mill": {"count": 1}}]));
    let more = instant("More", &[], json!([{"extra_turn": "you"}]));
    let mut t = game(vec![
        give,
        mill,
        more,
        creature("Bear", 2, 2),
        count(json!({"tally": {"of": "extra_turns"}})),
    ])
    .on_top(A, &["Bear"])
    .hand(A, &["Mill", "Give", "More", "Count"])
    .start();
    t.cast_and_resolve(A, "Mill", &[]);
    let bear = Target::Object(t.game.player(A).graveyard[0]);
    t.cast_and_resolve(A, "Give", &[bear, Target::Player(B)]);
    assert_eq!(t.now("Bear").controller, B);
    t.cast_and_resolve(A, "More", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 21);
}

/// "You can't choose an untapped creature as this spell's target as you cast it."
#[test]
fn chosen_while_tapped() {
    let leash = with(aura("Leash", json!([])), json!({"enchant_at_first": "tapped"}));
    let twist = card(
        "Twist",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [], "do": {
            "targets": [{"what": a_creature()}], "effects": [{"untap": {"target": 0}}]}}}]}),
    );
    let mut t = game(vec![leash, twist, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Twist"])
        .hand(A, &["Leash"])
        .start();
    assert!(!t.castable("Leash"));
    t.attack(&["Bear"]);
    t.to(Step::PostcombatMain);
    let bear = t.target("Bear");
    t.cast(A, "Leash", &[bear]);
    t.activate(A, "Twist", &[bear]);
    t.resolve_all();
    assert!(!t.object("Bear").tapped && t.lives("Leash"));
}

/// "All morph costs cost {3} more", and "enters as a copy of this" without being asked.
#[test]
fn morph_and_copies() {
    let doomsayer = law(
        "Doom",
        json!([rules(
            "each_player",
            json!({"special_action": {"name": "morph", "less": -3}})
        )]),
    );
    let hidden = with(
        creature("Hidden", 5, 5),
        json!({"cost": "{9}", "keywords": [{"morph": "{1}"}]}),
    );
    for (field, turns) in [
        (vec!["Rock"], true),
        (vec!["Rock", "Doom"], false),
        (vec!["Rock", "Rock", "Rock", "Rock", "Doom"], true),
    ] {
        let mut all = vec!["Rock", "Rock", "Rock"];
        all.extend(&field);
        let cards = vec![hidden.clone(), doomsayer.clone(), mana_rock("Rock", "{C}")];
        let mut t = game(cards).field(A, &all).hand(A, &["Hidden"]).start();
        t.cast_by(A, "Hidden", "morph");
        t.resolve();
        let can = t.options().iter().any(|c| matches!(c, Choice::Special { .. }));
        assert_eq!(can, turns, "{field:?}");
    }
    let essence = with(
        creature("Essence", 6, 6),
        json!({"abilities": [{"static": {"affects": {"all": [{"type": "creature"}, {"controller": "you"}]},
            "gives": [{"add_ability": {"enters_as_copy": {"of": "giver", "always": true}}}]}}]}),
    );
    let mut t = game(vec![essence, creature("Bear", 2, 2)])
        .field(A, &["Essence"])
        .hand(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.all_on_field("Essence").len(), 2);
}

/// "Whenever you cast a spell exiled with this."
#[test]
fn it_was_exiled_with_this() {
    let visions = card(
        "Visions",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [
                {"exile": {"top_cards": {}}}, {"may_play": {"what": "last", "until": "end_of_turn"}}]}}},
            trigger(json!({"casts_spell": {"who": "you", "what": "was_exiled_with_this"}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let mut t = game(vec![visions, creature("Bear", 2, 2), creature("Ox", 1, 1)])
        .field(A, &["Visions"])
        .hand(A, &["Ox"])
        .on_top(A, &["Bear"])
        .start();
    t.activate(A, "Visions", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Ox", &[]);
    assert_eq!(t.life(A), 20);
    let bear = (t.options().iter().find(|c| matches!(c, Choice::Cast { .. })))
        .cloned()
        .unwrap();
    t.submit(bear);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Echo that costs nothing, and triggers about echo and cumulative upkeep.
#[test]
fn costs_of_the_upkeep() {
    let old = with(creature("Old", 2, 2), json!({"keywords": [{"echo": "{5}"}]}));
    let skin = law(
        "Skin",
        json!([{"static": {"affects": {"type": "creature"}, "gives": [{"mark": "free echo"}]}},
            trigger(json!({"does": {"who": "any", "word": "pays its echo cost"}}), json!([{"gain_life": {"amount": 1}}]))]),
    );
    for (field, lives) in [(vec!["Skin"], true), (vec![], false)] {
        let mut t = game(vec![old.clone(), skin.clone()])
            .field(A, &field)
            .hand(A, &["Old"])
            .start();
        t.cast_and_resolve(A, "Old", &[]);
        t.until(|t| t.asked() == "may_pay" || t.game.turn() == 3 && t.game.step() == Step::PrecombatMain);
        if t.asked() == "may_pay" {
            t.yes();
        }
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!((t.lives("Old"), t.life(A)), (lives, 20 + i32::from(lives)));
    }
    let aged = law(
        "Aged",
        json!([
            trigger(
                json!({"does": {"who": "any", "what": "this", "word": "doesn't pay its cumulative upkeep"}}),
                json!([{"gain_life": {"amount": 7}}])
            ),
            trigger(
                json!({"does": {"who": "you", "what": "this", "word": "pays its cumulative upkeep"}}),
                json!([{"gain_life": {"amount": {"counters_on": {"on": "this", "kind": "age"}}}}])
            )
        ]),
    );
    let aged = with(aged, json!({"keywords": [{"cumulative_upkeep": "{0}"}]}));
    for (pays, life) in [(true, 21), (false, 27)] {
        let mut t = game(vec![aged.clone()]).field(A, &["Aged"]).start();
        t.until(|t| t.asked() == "may_pay");
        if pays {
            t.yes()
        } else {
            t.no()
        }
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!((t.lives("Aged"), t.life(A)), (pays, life));
    }
}

/// "Whenever this blocks a creature, ..." knows both of them, and counters that were divided are counted.
#[test]
fn who_is_meant() {
    let edge = law(
        "Edge",
        json!([trigger(
            json!({"blocks_one": {"who": {"type": "creature"}, "what": {"type": "creature"}}}),
            json!([{"gain_life": {"amount": {"power_of": "that"}}}, {"lose_life": {"amount": {"power_of": "aimed"}, "who": "each_opponent"}}])
        )]),
    );
    let mut t = game(vec![edge, creature("Five", 5, 5), creature("Two", 2, 2)])
        .field(A, &["Edge", "Five"])
        .field(B, &["Two"])
        .start();
    t.attack(&["Five"]);
    t.block(&[("Two", "Five")]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (25, 18));
}

/// "This Equipment can be attached only to a legendary creature" (rule 301.5c).
#[test]
fn attached_only_to_some() {
    let banner = card(
        "Banner",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
            "abilities": [{"static": {"affects": "this", "gives": [{"attached_only_to": {"power_at_least": 3}}]}}]}),
    );
    let shrink = instant(
        "Shrink",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-1, 0]}], "until": "end_of_turn"}}]),
    );
    let mut t = game(vec![banner, shrink, creature("Big", 3, 3), creature("Bear", 2, 2)])
        .field(A, &["Banner", "Big", "Bear"])
        .hand(A, &["Shrink"])
        .start();
    let (big, bear) = (t.target("Big"), t.target("Bear"));
    t.activate(A, "Banner", &[bear]);
    t.resolve();
    assert_eq!(t.object("Banner").attached_to, None);
    t.activate(A, "Banner", &[big]);
    t.resolve();
    assert_eq!(t.object("Banner").attached_to, big.object());
    t.cast_and_resolve(A, "Shrink", &[big]);
    assert_eq!(t.object("Banner").attached_to, None);
}

/// "You may pay {X}. If you do, ... for each {B} spent this way."
#[test]
fn what_was_spent_on_a_payment() {
    let sphere = card(
        "Sphere",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [], "do": {"effects": [{"pay": {"cost": "{2}", "then": [
                {"gain_life": {"amount": {"spent_of": {"what": "B", "on": "paid"}}}}]}}]}}}]}),
    );
    let mut t = game(vec![sphere, mana_rock("Coal", "{B}"), mana_rock("Rock", "{C}")])
        .field(A, &["Sphere", "Coal", "Rock"])
        .start();
    t.activate(A, "Sphere", &[]);
    t.resolve();
    t.yes();
    t.whatever();
    assert_eq!(t.life(A), 21);
}

/// "During target player's next turn", "until its controller's next untap step", "this turn and next turn".
#[test]
fn how_long_it_lasts() {
    let lasting = |until: Json| {
        instant(
            "Word",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 0]}], "until": until}}]),
        )
    };
    let theirs = json!({"controller_of": {"target": 0}});
    for (until, turns) in [
        (json!({"next_turn_of": theirs}), [false, true, false, false]),
        (json!({"untap_step_of": theirs}), [true, false, false, false]),
        (json!("end_of_next_turn"), [true, true, false, false]),
    ] {
        let mut t = game(vec![lasting(until.clone()), creature("Bear", 2, 2)])
            .field(B, &["Bear"])
            .hand(A, &["Word"])
            .start();
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Word", &[bear]);
        for (i, grown) in turns.into_iter().enumerate() {
            t.go_to_turn(i as u32 + 1, if i == 0 { Step::PostcombatMain } else { Step::Upkeep });
            assert_eq!(t.pt("Bear"), (2 + i32::from(grown), 2), "{until} in turn {}", i + 1);
        }
    }
}

/// "Players can't be the targets of spells or activated abilities", "spells that can target only Walls".
#[test]
fn what_cant_be_aimed_at() {
    let talks = law(
        "Talks",
        json!([rules(
            "each_player",
            json!({"cant_be_target_of": {"only": "spells_and_activated"}})
        )]),
    );
    let hit = json!({"targets": [{"what": {"player": "any"}}], "effects": [{"lose_life": {"amount": 1, "who": {"target": 0}}}]});
    let gun = card(
        "Gun",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [], "do": hit}},
            {"triggered": {"when": {"gains_life": "you"}, "do": hit}}]}),
    );
    let life = instant("Life", &[], json!([{"gain_life": {"amount": 1}}]));
    let mut t = game(vec![talks, gun, life, bolt(3), creature("Bear", 2, 2)])
        .field(A, &["Talks", "Gun"])
        .hand(A, &["Life", "Bolt"])
        .start();
    assert!(t.activations("Gun").is_empty() && !t.castable("Bolt"));
    t.cast_and_resolve(A, "Life", &[]);
    assert_eq!(t.asked(), "choose_target");
    let wall = with(
        creature("Shadow", 0, 1),
        json!({"subtypes": ["Wall"], "abilities": [{"static": {"affects": "this",
            "gives": [{"cant_be_target_of": {"aimed_only_at": {"subtype": "Wall"}}}]}}]}),
    );
    let only = |name: &str, f: Json| instant(name, &[json!({ "permanent": f })], json!([{"destroy": {"target": 0}}]));
    let t = game(vec![
        wall,
        only("Ram", json!({"all": [{"type": "creature"}, {"subtype": "Wall"}]})),
        only("Doom", json!({"type": "creature"})),
    ])
    .field(B, &["Shadow"])
    .hand(A, &["Ram", "Doom"])
    .start();
    assert!(!t.castable("Ram") && t.castable("Doom"));
}

/// "Can't have more than seven dream counters on it" (rule 704.5r).
#[test]
fn a_limit_for_counters() {
    let weaver = with(
        creature("Weaver", 4, 1),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"max_counters": {"kind": "dream", "count": 3}}]}}]}),
    );
    let dream = instant(
        "Dream",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "dream", "count": 2}}]),
    );
    let mut t = game(vec![weaver, dream])
        .field(A, &["Weaver"])
        .hand(A, &["Dream", "Dream"])
        .start();
    let it = t.target("Weaver");
    for n in [2, 3] {
        t.cast_and_resolve(A, "Dream", &[it]);
        assert_eq!(t.object("Weaver").counters["dream"], n);
    }
}
