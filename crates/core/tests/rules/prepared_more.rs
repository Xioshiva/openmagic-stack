//! Preparation cards (rule 723) together with copy effects, phasing, lost abilities,
//! costs, bans, triggers and copies of their spells, after the rulings for them.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A blue 2/2 Bear with a red sorcery or instant "Bite" for {1}{R}: "you gain 3 life".
fn eater(kind: &str) -> Json {
    preparing("Eater", bite(kind, "{1}{R}"), json!([]))
}
fn bite(kind: &str, cost: &str) -> Json {
    json!({"name": "Bite", "types": [kind], "cost": cost, "spell": {"effects": [gain(3)]}})
}
fn preparing(name: &str, spell: Json, abilities: Json) -> Json {
    with(
        creature(name, 2, 2),
        json!({"cost": "{2}{U}", "subtypes": ["Bear"], "layout": "prepare", "faces": [spell], "abilities": abilities}),
    )
}
fn gain(n: u32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn aimed(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn change(name: &str, gives: Json) -> Json {
    aimed(
        name,
        json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": "forever"}}]),
    )
}
fn ready() -> Json {
    aimed("Ready", json!([{"prepare": {"target": 0}}]))
}
fn enchantment(name: &str, ability: Json) -> Json {
    with(
        card(name, json!({"types": ["enchantment"]})),
        json!({"abilities": [ability]}),
    )
}
fn rules(name: &str, who: &str, rule: Json) -> Json {
    enchantment(name, json!({"rules_for": {"who": who, "rules": [rule]}}))
}
fn gem() -> Json {
    mana_rock("Gem", "{R}")
}
fn is_prepared(t: &Table, id: ObjectId) -> bool {
    t.game.object(id).unwrap().prepared.is_some()
}
fn can(t: &mut Table, p: PlayerId) -> bool {
    t.give_priority(p);
    t.ways("Bite").iter().any(|(_, by)| by == "prepared")
}
/// A has an Eater that is prepared by now, and enough mana.
fn table(kind: &str, cards: Vec<Json>, field: &[&str], hand: &[&str]) -> Table {
    let mut all = vec![eater(kind), ready(), gem()];
    all.extend(cards);
    let mut t = game(all)
        .field(A, &[&["Eater", "Gem", "Gem", "Gem", "Gem"], field].concat())
        .field(B, &["Gem", "Gem"])
        .hand(A, &[&["Ready"], hand].concat())
        .start();
    t.to(Step::PrecombatMain);
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Ready", &[it]);
    assert!(can(&mut t, A));
    t
}

/// "If a prepared creature loses all abilities", or "stops being a creature", it is
/// still prepared, and its spell can be cast (rulings).
#[test]
fn what_does_not_matter() {
    for gives in [
        json!(["lose_all_abilities"]),
        json!([{"set_types": ["artifact"]}]),
        json!([{"set_name": "Someone"}, {"set_colors": ["G"]}]),
    ] {
        let mut t = table("instant", vec![change("Change", gives.clone())], &[], &["Change"]);
        let it = t.target("Eater");
        t.cast_and_resolve(A, "Change", &[it]);
        assert!(can(&mut t, A), "{gives}");
        t.cast_by(A, "Bite", "prepared");
        t.resolve_all();
        assert_eq!(t.life(A), 23);
    }
}

/// The same if it becomes a copy of something without such a spell (ruling). That copy
/// can't become prepared again: it has no prepare spell (rule 723.3a).
#[test]
fn it_became_something_else() {
    let into = aimed(
        "Into",
        json!([{"become_copy": {"what": {"each": {"subtype": "Bear"}}, "of": {"target": 0}}}]),
    );
    let mut t = table("instant", vec![into, creature("Ox", 2, 4)], &["Ox"], &["Into", "Ready"]);
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Into", &[ox]);
    let both = t.all_on_field("Ox");
    assert_eq!(both.len(), 2);
    assert!(can(&mut t, A));
    t.cast_by(A, "Bite", "prepared");
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    let it = *both.iter().find(|id| Target::Object(**id) != ox).unwrap();
    t.cast_and_resolve(A, "Ready", &[Target::Object(it)]);
    assert!(!is_prepared(&t, it) && !can(&mut t, A));
}

/// Something that becomes a copy of it has the spell, but it is not prepared (ruling).
#[test]
fn something_becomes_one() {
    let into = aimed(
        "Into",
        json!([{"become_copy": {"what": {"each": {"subtype": "Cow"}}, "of": {"target": 0}, "until": "end_of_turn"}}]),
    );
    let ox = with(creature("Ox", 2, 4), json!({"subtypes": ["Cow"]}));
    let mut t = table("instant", vec![into, ox], &["Ox"], &["Into", "Ready"]);
    let (eater, ox) = (t.target("Eater"), t.on_field("Ox"));
    t.cast_and_resolve(A, "Into", &[eater]);
    assert_eq!(t.game.name(ox), "Eater");
    assert!(!is_prepared(&t, ox));
    t.cast_and_resolve(A, "Ready", &[Target::Object(ox)]);
    assert!(is_prepared(&t, ox));
    assert_eq!(t.game.exile().len(), 2);
    // It stays prepared as an Ox again.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.name(ox), "Ox");
    assert!(is_prepared(&t, ox));
    assert_eq!(t.game.exile().len(), 2);
}

/// Exceptions of the copy effect are about the creature, not about its spell, which
/// stays a red sorcery (rule 723.3c with its example).
#[test]
fn a_copy_with_exceptions() {
    let frog = aimed(
        "Frog",
        json!([
            {"create_copy": {"of": {"target": 0}, "except": [{"set_colors": ["G"]}, {"set_creature_types": ["Frog"]},
                {"set_pt": [1, 1]}, {"add_keyword": "haste"}]}},
            {"prepare": "last"}
        ]),
    );
    let judge = with(
        creature("Judge", 1, 1),
        json!({"abilities": [
            trigger(json!({"casts_spell": {"what": {"all": [{"color": "R"}, {"type": "sorcery"}, {"not": {"color": "G"}}]}}}), json!([gain(10)]))
        ]}),
    );
    let mut t = game(vec![eater("sorcery"), frog, judge, gem()])
        .field(A, &["Eater", "Judge", "Gem", "Gem"])
        .hand(A, &["Frog"])
        .start();
    t.to(Step::PrecombatMain);
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Frog", &[it]);
    let token = *t.all_on_field("Eater").iter().max().unwrap();
    assert_eq!(t.game.characteristics(token).unwrap().power, Some(1));
    assert!(is_prepared(&t, token) && can(&mut t, A));
    t.cast_by(A, "Bite", "prepared");
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 10 + 3);
}

/// Rule 400.7: a permanent that left and came back is a new object.
#[test]
fn it_came_back() {
    let blink = aimed(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = table("instant", vec![blink], &[], &["Blink"]);
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert!(t.lives("Eater") && !can(&mut t, A));
    assert!(t.game.exile().is_empty());
}

/// Two of them: the one whose copy is cast is not prepared any more.
#[test]
fn which_of_them() {
    for n in [0, 1] {
        let mut t = game(vec![eater("instant"), ready(), gem()])
            .field(A, &["Eater", "Eater", "Gem", "Gem", "Gem", "Gem"])
            .hand(A, &["Ready", "Ready"])
            .start();
        let both = t.all_on_field("Eater");
        for id in &both {
            t.cast_and_resolve(A, "Ready", &[Target::Object(*id)]);
        }
        let copy = t.game.object(both[n]).unwrap().prepared.unwrap();
        t.give_priority(A);
        let cast = t.options().iter().find(|c| **c == Choice::Cast(copy)).cloned();
        t.submit(cast.expect("the copy can be cast"));
        t.whatever();
        assert_eq!(
            both.iter().map(|id| is_prepared(&t, *id)).collect::<Vec<_>>(),
            [n == 1, n == 0]
        );
        t.resolve_all();
        assert!(can(&mut t, A));
    }
}

/// Rule 601.2: a spell that can't be paid for is not cast, and it is no reason to be
/// unprepared.
#[test]
fn it_was_taken_back() {
    let mut t = table("instant", vec![], &[], &[]);
    let copy = t.game.object(t.on_field("Eater")).unwrap().prepared.unwrap();
    t.give_priority(A);
    t.submit(Choice::Cast(copy));
    assert_eq!(t.asked(), "pay_mana");
    t.game.take_back().unwrap();
    assert!(can(&mut t, A));
    assert_eq!(t.game.exile().len(), 1);
}

/// Rule 601.2i: it is unprepared as the spell becomes cast, so what triggers then can
/// prepare it again.
#[test]
fn prepared_again_by_its_own_spell() {
    let scholar = preparing(
        "Eater",
        bite("instant", "{1}"),
        json!([trigger(
            json!({"casts_spell": {"what": {"type": "instant"}}}),
            json!([{"prepare": "this"}])
        )]),
    );
    let mut t = game(vec![scholar, gem(), instant("Free", &[], json!([gain(0)]))])
        .field(A, &["Eater", "Gem", "Gem"])
        .hand(A, &["Free"])
        .start();
    t.cast_and_resolve(A, "Free", &[]);
    t.resolve_all();
    for life in [23, 26] {
        assert!(can(&mut t, A));
        t.cast_by(A, "Bite", "prepared");
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// Rule 118.9: casting the copy is not an alternative cost, so another cost can be paid
/// instead, and what costs more or less counts too (rulings).
#[test]
fn other_costs() {
    let change = |by: Json| rules("Rule", "each_player", json!({ "change_cost": by }));
    let tapped = |t: &Table| {
        let all = t.all_on_field("Gem").into_iter();
        all.filter(|id| t.game.object(*id).unwrap().tapped).count()
    };
    for (rule, costs) in [
        (change(json!({"spells": {"named": "Bite"}, "by": 2})), 4),
        (change(json!({"spells": "any", "by": -1, "from": ["exile"]})), 1),
        (change(json!({"spells": "any", "by": -1, "from": ["hand"]})), 2),
        (rules("Rule", "you", json!({"may_play": {"cost": "{R}"}})), 1),
        (rules("Rule", "you", json!({"may_play": {"free": true}})), 0),
    ] {
        let mut t = table("instant", vec![rule.clone()], &["Rule"], &[]);
        let copy = t.game.object(t.on_field("Eater")).unwrap().prepared.unwrap();
        t.give_priority(A);
        let casts = |c: &&Choice| match c {
            Choice::Cast(id) | Choice::CastAs { object: id, .. } => *id == copy,
            _ => false,
        };
        // The other cost comes after the usual one.
        let last = t.options().iter().rfind(casts).unwrap().clone();
        t.submit(last);
        t.whatever();
        assert_eq!(tapped(&t), costs, "{rule}");
        t.resolve_all();
        assert_eq!(t.life(A), 23);
        assert!(!can(&mut t, A));
    }
}

/// It is cast from exile, and nobody can if a rule forbids that (rule 101.2).
#[test]
fn cast_from_exile() {
    let bans = [
        (json!({"cant_cast": {"from": ["exile"]}}), false),
        (json!({"cant_cast": {"from": ["graveyard"]}}), true),
        (json!({"cant_cast": {"what": {"type": "instant"}}}), false),
        (json!({"cant_cast": {"what": {"type": "creature"}}}), true),
    ];
    for (ban, fine) in bans {
        let stop = instant(
            "Stop",
            &[],
            json!([{"rules_for": {"who": "each_player", "rules": [ban], "until": "end_of_turn"}}]),
        );
        let mut t = table("instant", vec![stop], &[], &["Stop"]);
        t.cast_and_resolve(A, "Stop", &[]);
        assert_eq!(can(&mut t, A), fine, "{ban}");
    }
    let watch = enchantment(
        "Watch",
        trigger(
            json!({"casts_spell": {"what": {"cast_from": ["exile"]}}}),
            json!([gain(10)]),
        ),
    );
    let mut t = table("instant", vec![watch], &["Watch"], &[]);
    t.cast_by(A, "Bite", "prepared");
    t.resolve_all();
    assert_eq!(t.life(A), 33);
}

/// A sorcery can be cast at another time if something says so.
#[test]
fn as_though_it_had_flash() {
    let quick = rules("Quick", "you", json!({"may_play": {"flash": true}}));
    for flash in [false, true] {
        let mut t = table(
            "sorcery",
            vec![quick.clone()],
            if flash { &["Quick"] } else { &[] },
            &[],
        );
        t.to(Step::End);
        assert_eq!(can(&mut t, A), flash);
        t.go_to_turn(3, Step::PrecombatMain);
        assert!(can(&mut t, A));
    }
}

/// Rule 723.4: it is only a creature card in every zone, with the mana value and the
/// colour of the creature.
#[test]
fn only_a_creature_card() {
    let find = |what: Json| {
        instant(
            "Find",
            &[json!({"card_in": {"zone": "graveyard", "filter": what}})],
            json!([{"return_to_hand": {"target": 0}}]),
        )
    };
    for (what, fits) in [
        (json!({"type": "creature"}), true),
        (json!({"type": "sorcery"}), false),
        (json!({"color": "U"}), true),
        (json!({"color": "R"}), false),
        (json!({"mana_value_at_least": 3}), true),
        (json!({"mana_value_at_most": 2}), false),
        (json!({"named": "Eater"}), true),
        (json!({"named": "Bite"}), false),
    ] {
        let mut s = game(vec![eater("sorcery"), find(what.clone())]).hand(A, &["Find"]);
        s.seat(A).graveyard = vec!["Eater".into()];
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        t.give_priority(A);
        assert_eq!(t.castable("Find"), fits, "{what}");
    }
}

/// The copy is no card: nothing that looks for a card in exile finds it.
#[test]
fn no_card_in_exile() {
    let count = json!({"count_sel": {"cards_in": {"zone": "exile", "who": "each_player"}}});
    let cards = instant("Cards", &[], json!([{"gain_life": {"amount": count}}]));
    let find = instant(
        "Find",
        &[json!({"card_in": {"zone": "exile", "filter": "any"}})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let mut t = table("instant", vec![cards, find], &[], &["Cards", "Find"]);
    t.cast_and_resolve(A, "Cards", &[]);
    assert_eq!(t.life(A), 20);
    t.give_priority(A);
    assert!(!t.castable("Find"));
}

/// Rule 707.10: a copy of the spell on the stack is not cast, so it changes nothing for
/// the permanent. The spell counts as cast.
#[test]
fn a_copy_of_the_copy() {
    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = table("instant", vec![twin], &[], &["Twin", "Ready"]);
    t.cast_by(A, "Bite", "prepared");
    let it = t.target("Eater");
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Ready", &[it]);
    t.resolve();
    t.cast(A, "Twin", &[spell]);
    t.resolve_all();
    assert_eq!(t.life(A), 26);
    assert!(can(&mut t, A), "it was prepared again in the meantime");
    assert_eq!(t.game.exile().len(), 1);
}

/// The copy of the spell is exiled, returned or shuffled away: it is gone anyway (rule
/// 704.5e), whatever happens to it.
#[test]
fn it_never_becomes_a_card() {
    for (name, effect) in [
        ("Hand", json!({"return_to_hand": {"target": 0}})),
        ("Exile", json!({"exile": {"target": 0}})),
        ("Library", json!({"put_on_library": {"what": {"target": 0}}})),
    ] {
        let send = instant(name, &[json!({"spell": "any"})], json!([effect]));
        let mut t = table("instant", vec![send], &[], &[name]);
        let library = t.game.player(A).library.len();
        t.cast_by(A, "Bite", "prepared");
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(A, name, &[spell]);
        assert_eq!((t.life(A), t.hand_size(A)), (20, 0), "{name}");
        assert!(t.game.exile().is_empty(), "{name}");
        assert_eq!(t.game.player(A).library.len(), library, "{name}");
        assert!(!can(&mut t, A));
    }
}

/// Rule 800.4a: a player who leaves takes the creature along, and what others stole
/// goes back. The spell belongs to whoever controls the permanent.
#[test]
fn a_player_leaves() {
    let steal = aimed(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    for leaves in [A, B] {
        let mut t = game(vec![eater("instant"), ready(), gem(), steal.clone()])
            .players(3)
            .field(A, &["Eater", "Gem", "Gem"])
            .field(B, &["Gem", "Gem"])
            .hand(A, &["Ready"])
            .hand(B, &["Steal"])
            .library_size(B, 9)
            .library_size(C, 9)
            .start();
        let it = t.target("Eater");
        t.cast_and_resolve(A, "Ready", &[it]);
        t.cast_and_resolve(B, "Steal", &[it]);
        t.go_to_turn(3, Step::Upkeep);
        assert!(!can(&mut t, A) && can(&mut t, B));
        t.leave(leaves);
        if leaves == A {
            assert!(!t.lives("Eater") && t.game.exile().is_empty());
            assert!(!can(&mut t, B));
        } else {
            t.to(Step::PrecombatMain);
            assert!(can(&mut t, A));
            t.cast_by(A, "Bite", "prepared");
            t.resolve_all();
            assert_eq!(t.life(A), 23);
        }
    }
}

/// Turned face down it is still prepared, but a face-down permanent has no prepare
/// spell and can't become prepared (rule 708.2).
#[test]
fn face_down() {
    let down = aimed("Down", json!([{"turn_face_down": {"target": 0}}]));
    let mut t = table("instant", vec![down.clone()], &[], &["Down"]);
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Down", &[it]);
    assert!(can(&mut t, A));

    let mut t = game(vec![eater("instant"), ready(), gem(), down])
        .field(A, &["Eater", "Gem", "Gem"])
        .hand(A, &["Ready", "Down"])
        .start();
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Down", &[it]);
    t.cast_and_resolve(A, "Ready", &[it]);
    assert!(!can(&mut t, A));
}

/// Its spell has a price with X, targets and an additional cost like any other.
#[test]
fn x_targets_and_costs() {
    let bolt = json!({"name": "Bite", "types": ["instant"], "cost": "{X}{R}",
        "additional_costs": [{"pay_life": 2}],
        "spell": {"targets": [{"what": {"player": "any"}}],
            "effects": [{"lose_life": {"amount": "x", "who": {"target": 0}}}]}});
    let mut t = game(vec![preparing("Eater", bolt, json!([])), ready(), gem()])
        .field(A, &["Eater", "Gem", "Gem", "Gem", "Gem"])
        .hand(A, &["Ready"])
        .start();
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Ready", &[it]);
    let copy = t.game.object(t.on_field("Eater")).unwrap().prepared.unwrap();
    t.give_priority(A);
    t.submit(Choice::Cast(copy));
    t.submit(Choice::Number(3));
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (18, 17));
}

/// Rule 723.3b: the copy is gone with it, but not one that is on the stack.
#[test]
fn unprepared_by_an_effect() {
    let off = aimed("Off", json!([{"unprepare": {"target": 0}}]));
    let mut t = table("instant", vec![off], &[], &["Off", "Ready", "Off"]);
    let it = t.target("Eater");
    t.cast_and_resolve(A, "Off", &[it]);
    assert!(!can(&mut t, A) && t.game.exile().is_empty());
    t.cast_and_resolve(A, "Ready", &[it]);
    t.cast_by(A, "Bite", "prepared");
    t.cast_and_resolve(A, "Off", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}
