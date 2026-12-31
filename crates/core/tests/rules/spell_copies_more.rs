//! More about copies of spells and abilities, new targets for them, and countered
//! abilities (rules 115.7, 608.3f, 701.6, 707.10).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
fn enchantment(name: &str, ability: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": [ability]}))
}
fn any() -> Json {
    json!({"any_of": [{"spell": "any"}, {"ability": "any"}]})
}
fn echo(new_targets: bool) -> Json {
    instant(
        "Echo",
        &[any()],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": new_targets}}]),
    )
}
/// "You may choose new targets for target spell or ability."
fn bend() -> Json {
    instant("Bend", &[any()], json!([{"new_targets": {"target": 0}}]))
}
/// "Change the targets of target spell or ability."
fn force() -> Json {
    instant("Force", &[any()], json!([{"change_targets": {"of": {"target": 0}}}]))
}
fn stifle() -> Json {
    instant(
        "Stifle",
        &[json!({"ability": "any"})],
        json!([{"counter": {"target": 0}}]),
    )
}
fn bolt() -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    )
}
fn pump(target: usize, by: [i32; 2]) -> Json {
    json!({"modify": {"what": {"target": target}, "gives": [{"add_pt": by}]}})
}
fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
/// Casts this at whatever is on top of the stack and lets it resolve.
fn at_top(t: &mut Table, p: PlayerId, name: &str) {
    let it = top(t);
    t.cast(p, name, &[it]);
    t.resolve();
}
fn can_choose(t: &Table, to: Target) -> bool {
    t.options().contains(&Choice::Target(to))
}
/// Chooses these targets, one after the other.
fn choose(t: &mut Table, to: &[Target]) {
    for x in to {
        assert_eq!(t.asked(), "new_target");
        t.submit(Choice::Target(*x));
    }
}
fn untouched(t: &Table) -> bool {
    t.asked() == "priority"
}

/// Rule 115.7e: only the final set of targets has to be legal, so they can be swapped.
#[test]
fn swapped_targets() {
    let shift = card(
        "Shift",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": a_creature()}, {"what": a_creature(), "another": true}],
            "effects": [pump(0, [3, 3]), pump(1, [-1, -1])]
        }}),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ox", 2, 4), shift, bend()])
        .field(A, &["Bear", "Ox"])
        .hand(A, &["Shift"])
        .hand(B, &["Bend"])
        .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.cast(A, "Shift", &[ox, bear]);
    at_top(&mut t, B, "Bend");
    choose(&mut t, &[bear, ox]);
    t.resolve_all();
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((5, 5), (1, 3)));
}

/// Rule 115.7a: if one of the targets can't be changed, none of them are.
#[test]
#[ignore = "engine: it changes those that it can"]
fn all_or_none() {
    let both = instant(
        "Both",
        &[a_creature(), json!({"permanent": {"type": "artifact"}})],
        json!([{"destroy": {"target": 0}}, {"destroy": {"target": 1}}]),
    );
    for gems in [1, 2] {
        let gem = |n: &str| card(n, json!({"types": ["artifact"]}));
        let cards = vec![
            creature("Bear", 2, 2),
            creature("Ox", 2, 4),
            gem("Gem"),
            gem("Ruby"),
            both.clone(),
            force(),
        ];
        let mut t = game(cards)
            .field(A, &["Bear", "Gem"])
            .field(B, &["Ox", "Ruby"][..gems])
            .hand(A, &["Both"])
            .hand(B, &["Force"])
            .start();
        let (bear, gem) = (t.target("Bear"), t.target("Gem"));
        t.cast(A, "Both", &[bear, gem]);
        at_top(&mut t, B, "Force");
        t.whatever();
        t.resolve_all();
        let alive = ["Bear", "Ox", "Gem", "Ruby"].map(|n| t.all_on_field(n).len());
        assert_eq!(alive, if gems == 1 { [0, 1, 0, 0] } else { [1, 0, 1, 0] });
    }
}

/// Rule 115.7f and a ruling: new targets are other ones, never more or fewer of them.
#[test]
fn as_many_as_before() {
    let hail = card(
        "Hail",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": a_creature(), "min": 0, "max": 3}], "effects": [{"destroy": {"target": 0}}]
        }}),
    );
    for n in 0..=2 {
        let names = ["Bear", "Ox", "Elk", "Yak"];
        let mut cards: Vec<Json> = names.iter().map(|x| creature(x, 2, 2)).collect();
        cards.extend([hail.clone(), bend()]);
        let mut t = game(cards).field(A, &names).hand(A, &["Hail", "Bend"]).start();
        let all = names.map(|x| t.target(x));
        t.cast(A, "Hail", &all[..n]);
        at_top(&mut t, A, "Bend");
        let mut asked = 0;
        while !untouched(&t) {
            asked += 1;
            // The last one is never a target yet.
            let last = t.options().last().unwrap().clone();
            t.submit(last);
        }
        assert_eq!(asked, n);
        t.resolve_all();
        assert_eq!(names.iter().filter(|x| t.all_on_field(x).is_empty()).count(), n);
    }
}

/// A spell for creatures of yours and one for anything, with animals on both sides.
fn zoo(how: Json) -> Table {
    let mine = instant(
        "Mine",
        &[json!({"permanent": {"all": [{"type": "creature"}, {"controller": "you"}]}})],
        json!([pump(0, [1, 1])]),
    );
    let mut cards: Vec<Json> = ["Bear", "Elk", "Ox"].iter().map(|n| creature(n, 2, 2)).collect();
    cards.extend(
        ["Yak", "Emu"]
            .iter()
            .map(|n| keywords(creature(n, 2, 2), &["hexproof"])),
    );
    cards.extend([mine, bolt(), instant("How", &[any()], how)]);
    game(cards)
        .field(A, &["Bear", "Elk", "Yak"])
        .field(B, &["Ox", "Emu"])
        .hand(A, &["Mine", "Bolt"])
        .hand(B, &["How"])
        .start()
}
/// Which of the animals can be the new target.
fn animals(t: &Table) -> [bool; 5] {
    ["Bear", "Elk", "Yak", "Ox", "Emu"].map(|n| can_choose(t, t.target(n)))
}

/// What is legal depends on the spell and its controller, not on who changes it.
#[test]
fn whose_targets() {
    let bend = json!([{"new_targets": {"target": 0}}]);
    let mut t = zoo(bend.clone());
    let bear = t.target("Bear");
    t.cast(A, "Mine", &[bear]);
    at_top(&mut t, B, "How");
    assert_eq!(t.player_to_act(), B);
    assert_eq!(animals(&t), [true, true, true, false, false]);

    let mut t = zoo(bend);
    t.cast(A, "Bolt", &[Target::Player(B)]);
    at_top(&mut t, B, "How");
    assert_eq!(animals(&t), [true, true, true, true, false]);
    assert!(can_choose(&t, Target::Player(A)));
}

/// "Gain control of target spell. You may choose new targets for it" (rulings). An old
/// target can stay although it is illegal by then.
#[test]
#[ignore = "engine: the targets are still those of the player who cast it"]
fn targets_of_a_stolen_spell() {
    let steal = json!([
        {"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}},
        {"new_targets": {"target": 0}}
    ]);
    for (to, pt) in [("Bear", (2, 2)), ("Emu", (3, 3))] {
        let mut t = zoo(steal.clone());
        let bear = t.target("Bear");
        t.cast(A, "Mine", &[bear]);
        at_top(&mut t, B, "How");
        assert_eq!(animals(&t), [true, false, false, true, true]);
        let to_this = t.target(to);
        choose(&mut t, &[to_this]);
        t.resolve_all();
        assert_eq!(t.pt(to), pt);
    }
}

/// Whoever gains control of a spell is "you" for it, and gets the permanent. The card is
/// still somebody else's (rule 108.3).
#[test]
#[ignore = "engine: an instant goes on for the player who cast it"]
fn a_stolen_spell() {
    let steal = instant(
        "Steal",
        &[json!({"spell": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let bear = with(
        creature("Bear", 2, 2),
        json!({"abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": "was_cast", "do": {"effects": [gain(1)]}}}
        ]}),
    );
    let song = with(instant("Song", &[], json!([gain(3)])), json!({"keywords": ["storm"]}));
    let start = |name: &str| {
        let mut t = game(vec![steal.clone(), bear.clone(), song.clone()])
            .hand(A, &[name])
            .hand(B, &["Steal"])
            .start();
        t.cast(A, name, &[]);
        let it = Target::Object(t.game.stack()[0].id);
        t.cast(B, "Steal", &[it]);
        t.resolve_all();
        t
    };
    let t = start("Bear");
    assert_eq!(t.game.controller(t.on_field("Bear")), Some(B));
    assert_eq!((t.object("Bear").owner, t.life(A), t.life(B)), (A, 20, 21));
    let t = start("Song");
    assert_eq!((t.life(A), t.life(B)), (20, 23));
    assert_eq!(
        (t.game.player(A).graveyard.len(), t.game.player(B).graveyard.len()),
        (1, 1)
    );
}

/// Rule 115.5: a spell can't target itself, but the one that is just resolving is still
/// there. Then it is gone, and the counterspell doesn't resolve.
#[test]
fn a_spell_on_the_stack() {
    let no = instant(
        "No",
        &[json!({"spell": "any"})],
        json!([{"counter": {"target": 0}}, {"draw": {}}]),
    );
    for how in ["Bend", "Force"] {
        let cards = vec![creature("Bear", 2, 2), no.clone(), bend(), force()];
        let mut t = game(cards).hand(A, &["Bear", how]).hand(B, &["No"]).start();
        t.cast(A, "Bear", &[]);
        let bear = top(&t);
        t.cast(B, "No", &[bear]);
        let no = top(&t);
        t.cast(A, how, &[no]);
        let this = top(&t);
        t.resolve();
        if how == "Bend" {
            assert!(!can_choose(&t, no) && can_choose(&t, bear));
            choose(&mut t, &[this]);
        }
        t.resolve_all();
        assert!(t.lives("Bear"), "{how}");
        assert_eq!(t.hand_size(B), 0);
    }
}

/// Something new becomes the target, and what stays a target doesn't again. Whose spell
/// it is decides who has to pay for ward. Nobody commits a crime this way (ruling).
#[test]
fn it_becomes_the_target() {
    let guarded = |name: &str| {
        with(
            creature(name, 2, 2),
            json!({"keywords": [{"ward": [{"pay_life": 2}]}],
                "abilities": [trigger(json!({"becomes_target": {"what": "this", "by": "any"}}), json!([gain(1)]))]}),
        )
    };
    let law = enchantment("Law", trigger(json!({"commits_crime": "you"}), json!([gain(100)])));
    let poke = instant("Poke", &[a_creature()], json!([{"tap": {"target": 0}}]));
    let start = |first: &str| {
        let cards = vec![guarded("Bear"), guarded("Ox"), law.clone(), poke.clone(), bend()];
        let mut t = game(cards)
            .field(A, &["Bear", "Law"])
            .field(B, &["Ox"])
            .hand(A, &["Poke"])
            .hand(B, &["Bend"])
            .start();
        let it = t.target(first);
        t.cast(A, "Poke", &[it]);
        while !t.game.stack().last().unwrap().is_spell() {
            t.resolve();
            if t.asked() != "priority" {
                t.yes();
            }
        }
        at_top(&mut t, B, "Bend");
        t
    };
    // From A's own creature to that of B: A has to pay for its ward.
    let mut t = start("Bear");
    assert_eq!((t.life(A), t.life(B)), (21, 20));
    let ox = t.target("Ox");
    choose(&mut t, &[ox]);
    t.resolve_all();
    assert_eq!(t.player_to_act(), A);
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (19, 21));
    assert!(t.object("Ox").tapped);
    // The same one again.
    let mut t = start("Bear");
    let bear = t.target("Bear");
    choose(&mut t, &[bear]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 20));
}

/// An Aura spell with another target enters attached to that. A copy with an illegal
/// target doesn't become a token (rule 608.3b).
#[test]
fn auras() {
    let wings = card(
        "Wings",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": [
            {"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}
        ]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let start = |hand: &[&str]| {
        let mut t = game(vec![
            creature("Bear", 2, 2),
            creature("Ox", 2, 2),
            wings.clone(),
            kill.clone(),
            bend(),
            echo(true),
            force(),
        ])
        .field(A, &["Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Wings"])
        .hand(B, hand)
        .start();
        t.to(Step::PrecombatMain);
        let bear = t.target("Bear");
        t.cast(A, "Wings", &[bear]);
        t
    };
    let mut t = start(&["Force"]);
    at_top(&mut t, B, "Force");
    t.resolve_all();
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((2, 2), (3, 3)));
    let mut t = start(&["Echo", "Kill"]);
    at_top(&mut t, B, "Echo");
    let ox = t.target("Ox");
    choose(&mut t, &[ox]);
    t.resolve();
    let tokens = t.all_on_field("Wings");
    assert_eq!((tokens.len(), t.pt("Ox")), (1, (3, 3)));
    let o = t.game.object(tokens[0]).unwrap();
    assert!(o.token && o.owner == B);
    let mut t = start(&["Echo", "Kill"]);
    at_top(&mut t, B, "Echo");
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    choose(&mut t, &[ox]);
    t.cast(B, "Kill", &[ox]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Wings").len(), 1);
    assert_eq!(t.pt("Bear"), (3, 3));
    assert_eq!(t.game.player(B).graveyard.len(), 3, "no copy there");
    assert!(t.lives("Bear") && bear != ox);
}

/// Rule 708.2: a copy of a face-down spell is a 2/2 without a name, a colour or a cost.
#[test]
fn a_face_down_spell() {
    let imp = with(
        creature("Imp", 5, 5),
        json!({"cost": "{9}", "keywords": [{"morph": "{0}"}]}),
    );
    let gem = mana_rock("Gem", "{R}");
    let mut t = game(vec![imp, gem, echo(true)])
        .field(A, &["Gem", "Gem", "Gem"])
        .hand(A, &["Imp"])
        .hand(B, &["Echo"])
        .start();
    t.cast_by(A, "Imp", "morph");
    at_top(&mut t, B, "Echo");
    t.resolve_all();
    let twos = |p: PlayerId| {
        let all = t.game.battlefield().iter().copied();
        let of: Vec<_> = all
            .filter(|id| t.game.controller(*id) == Some(p))
            .filter_map(|id| t.game.characteristics(id))
            .filter(|c| c.is_creature())
            .map(|c| (c.name.to_string(), c.power, c.toughness, c.abilities.len()))
            .collect();
        of
    };
    let nameless = (String::new(), Some(2), Some(2), 0);
    assert_eq!((twos(A), twos(B)), (vec![nameless.clone()], vec![nameless]));
}

/// Rule 707.10: a copy has the alternative cost, too. The token of a creature with dash
/// has haste and is returned, and one with evoke is sacrificed.
#[test]
fn other_costs() {
    for (way, what) in [
        ("dash", json!({"dash": "{0}"})),
        ("evoke", json!({"evoke": "{0}"})),
        ("blitz", json!({"blitz": "{0}"})),
    ] {
        let elf = with(
            creature("Elf", 2, 2),
            json!({"cost": "{9}", "keywords": [what], "abilities": [
                trigger(json!({"enters": "this"}), json!([gain(1)]))
            ]}),
        );
        let mut t = game(vec![elf, echo(true)]).hand(A, &["Elf", "Echo"]).start();
        t.cast_by(A, "Elf", way);
        at_top(&mut t, A, "Echo");
        t.resolve_all();
        assert_eq!(t.life(A), 22, "{way}");
        let all = t.all_on_field("Elf");
        assert_eq!(all.len(), if way == "evoke" { 0 } else { 2 }, "{way}");
        for id in all {
            let c = t.game.characteristics(id).unwrap();
            assert!(
                c.keywords
                    .iter()
                    .any(|k| format!("{k:?}").to_lowercase().contains("haste")),
                "{way}"
            );
        }
        t.go_to_turn(2, Step::Upkeep);
        assert!(t.all_on_field("Elf").is_empty(), "{way}");
        let back = usize::from(way == "dash");
        assert_eq!(t.hand_size(A), back + 2 * usize::from(way == "blitz"), "{way}");
        assert_eq!(t.game.player(A).graveyard.len(), 2 - back, "{way}");
    }
}

/// Rule 702.138b: only what was cast from a graveyard escaped, and a copy was not cast.
/// That it has the same cost is not enough for a card that asks for it.
#[test]
fn it_did_not_escape() {
    let giant = with(
        creature("Giant", 6, 6),
        json!({"keywords": [{"escape": "{0}"}], "abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": {"not": {"all": [{"cast_as": "escape"}, "was_cast"]}},
                "do": {"effects": [{"sacrifice_objects": "this"}]}}}
        ]}),
    );
    let mut s = game(vec![giant, echo(true)]).hand(A, &["Echo"]);
    s.seat(A).graveyard = vec!["Giant".into()];
    let mut t = s.start();
    t.cast_by(A, "Giant", "escape");
    at_top(&mut t, A, "Echo");
    t.resolve_all();
    assert_eq!(t.all_on_field("Giant").len(), 1);
    assert!(!t.object("Giant").token);
}

/// Copying an ability doesn't activate it, and nothing is paid. It is about the same
/// permanent (rule 707.10b).
#[test]
fn copied_abilities() {
    let ann = card(
        "Ann",
        json!({"types": ["planeswalker"], "loyalty": 5, "abilities": [
            {"activated": {"cost": [{"loyalty": -1}], "do": {"effects": [{"put_counters": {"on": "this", "kind": "seen"}}]}}}
        ]}),
    );
    let bell = enchantment("Bell", trigger(json!({"activates": {}}), json!([gain(1)])));
    let tell = enchantment("Tell", trigger(json!({"copies_spell": {}}), json!([gain(10)])));
    let mut t = game(vec![ann, bell, tell, echo(true)])
        .field(A, &["Ann", "Bell", "Tell"])
        .hand(A, &["Echo"])
        .start();
    t.to(Step::PrecombatMain);
    t.activate(A, "Ann", &[]);
    t.resolve();
    assert_eq!(t.life(A), 21);
    at_top(&mut t, A, "Echo");
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    let counters = &t.object("Ann").counters;
    assert_eq!((counters["loyalty"], counters["seen"], t.life(A)), (4, 2, 21));
    t.give_priority(A);
    assert!(t.activations("Ann").is_empty(), "it was activated this turn");
}

/// Rule 707.10b: what the original and the copy exile is "exiled with" the same thing.
#[test]
fn linked_abilities() {
    let box_ = card(
        "Box",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"exile": {"top_cards": {"count": 1}}}]}}},
            {"activated": {"cost": ["sacrifice_this"], "do": {"effects": [
                {"return_to_hand": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}}
            ]}}}
        ]}),
    );
    let mut t = game(vec![box_, echo(true)])
        .field(A, &["Box"])
        .hand(A, &["Echo"])
        .start();
    let tap = t.activations("Box")[0].clone();
    t.submit(tap);
    at_top(&mut t, A, "Echo");
    t.resolve_all();
    assert_eq!(t.game.exile().len(), 2);
    t.activate(A, "Box", &[]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.game.exile().len()), (2, 0));
}

/// The copy of an ability knows what the original knew about something that is gone.
#[test]
fn a_dead_source() {
    let bomb = with(
        creature("Bomb", 2, 1),
        json!({"abilities": [{"triggered": {"when": {"dies": "this"}, "do": {
            "targets": [{"what": "any_target"}],
            "effects": [{"damage": {"to": {"target": 0}, "amount": {"power_of": "this"}}}]
        }}}]}),
    );
    let grow = instant("Grow", &[a_creature()], json!([pump(0, [3, 0])]));
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![bomb, grow, kill, echo(true)])
        .field(A, &["Bomb"])
        .hand(A, &["Grow", "Kill"])
        .hand(B, &["Echo"])
        .start();
    let bomb = t.target("Bomb");
    t.cast_and_resolve(A, "Grow", &[bomb]);
    t.cast(A, "Kill", &[bomb]);
    t.resolve();
    t.submit(Choice::Target(Target::Player(B)));
    at_top(&mut t, B, "Echo");
    assert_eq!(t.player_to_act(), B, "the copy is B's");
    choose(&mut t, &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (15, 15));
}

/// Copies of the triggered abilities that belong to a spell.
#[test]
fn storm_and_cascade() {
    let gale = with(instant("Gale", &[], json!([gain(1)])), json!({"keywords": ["storm"]}));
    let ping = instant("Ping", &[], json!([]));
    let mut t = game(vec![gale, ping, echo(true)])
        .hand(A, &["Ping", "Ping", "Gale", "Echo"])
        .start();
    for _ in 0..2 {
        t.cast_and_resolve(A, "Ping", &[]);
    }
    t.cast(A, "Gale", &[]);
    at_top(&mut t, A, "Echo");
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 1 + 2 + 2);

    let wave = with(
        instant("Wave", &[], json!([gain(1)])),
        json!({"cost": "{3}", "keywords": ["cascade"]}),
    );
    let song = |name: &str, n: i32| with(instant(name, &[], json!([gain(n)])), json!({"cost": "{1}"}));
    let mut t = game(vec![
        wave,
        song("Do", 10),
        song("Re", 100),
        song("Mi", 1000),
        mana_rock("Gem", "{R}"),
        echo(true),
    ])
    .field(A, &["Gem", "Gem", "Gem"])
    .on_top(A, &["Do", "Re", "Mi"])
    .hand(A, &["Wave", "Echo"])
    .start();
    t.cast(A, "Wave", &[]);
    at_top(&mut t, A, "Echo");
    while !t.game.stack().is_empty() || !untouched(&t) {
        if untouched(&t) {
            t.resolve();
        } else {
            let first = t.options()[0].clone();
            t.submit(first);
        }
    }
    assert_eq!(t.life(A), 20 + 111);
}

/// Rule 702.61a: a copy with split second is as good as the original.
#[test]
fn split_second() {
    let snap = with(
        instant("Snap", &[], json!([gain(1)])),
        json!({"keywords": ["split_second"]}),
    );
    let bell = enchantment(
        "Bell",
        trigger(
            json!({"casts_spell": {"what": {"named": "Snap"}}}),
            json!([{"copy_spell": {"what": "that"}}]),
        ),
    );
    let ping = instant("Ping", &[], json!([]));
    let mut t = game(vec![snap, bell, ping])
        .field(A, &["Bell"])
        .hand(A, &["Snap", "Ping"])
        .start();
    t.cast(A, "Snap", &[]);
    for left in [2, 2, 1] {
        assert_eq!(t.game.stack().len(), left);
        t.give_priority(A);
        assert!(!t.castable("Ping"));
        t.resolve();
    }
    t.give_priority(A);
    assert!(t.castable("Ping") && t.life(A) == 22);
}

/// Rule 707.10e: every target of a copy that is aimed at something has to be that. With
/// two different targets there can't be a copy, and without a target neither.
#[test]
fn aimed_at_each() {
    let ray = json!([{"damage": {"to": {"target": 0}, "amount": 1}}]);
    let spell = |targets: Json| {
        card(
            "Ray",
            json!({"types": ["instant"], "spell": {"targets": targets, "effects": ray}}),
        )
    };
    let prism = |at: Json| {
        instant(
            "Prism",
            &[json!({"spell": "any"})],
            json!([{"copy_spell": {"what": {"target": 0}, "aimed_at": at, "new_targets": false}}]),
        )
    };
    let creatures = json!({"each": {"type": "creature"}});
    let two = json!([{"what": a_creature()}, {"what": a_creature(), "another": true}]);
    let one_or_two = json!([{"what": a_creature(), "min": 0, "max": 2}]);
    for (targets, at, chosen, copies) in [
        (json!([{"what": "any_target"}]), json!("each_player"), 1, 2),
        (json!([{"what": "any_target"}]), creatures.clone(), 1, 3),
        (two, creatures.clone(), 2, 0),
        (one_or_two.clone(), creatures.clone(), 0, 0),
        (one_or_two.clone(), creatures.clone(), 1, 3),
        (one_or_two, creatures.clone(), 2, 0),
        (json!([{"what": {"player": "any"}}]), creatures, 0, 0),
    ] {
        let names = ["Bear", "Ox", "Elk"];
        let mut cards: Vec<Json> = names.iter().map(|x| creature(x, 2, 9)).collect();
        cards.extend([spell(targets.clone()), prism(at.clone())]);
        let mut t = game(cards).field(A, &names).hand(A, &["Ray", "Prism"]).start();
        let mut at_these: Vec<Target> = names[..chosen].iter().map(|x| t.target(x)).collect();
        if targets[0]["what"] == json!({"player": "any"}) {
            at_these.push(Target::Player(B));
        }
        t.cast(A, "Ray", &at_these);
        at_top(&mut t, A, "Prism");
        assert!(untouched(&t));
        let n = t.game.stack().len();
        assert_eq!(n, copies + 1, "{targets} {at} {chosen}");
    }
}

/// It is copied even if it was countered before that (rule 608.2h and a ruling).
#[test]
fn aimed_after_it_was_countered() {
    let ivy = with(
        creature("Ivy", 2, 1),
        json!({"abilities": [trigger(
            json!({"casts_spell": {"who": "any", "what": {"targets_only": {"permanent": {"type": "creature"}}}}}),
            json!([{"copy_spell": {"what": "that", "aimed_at": "this", "new_targets": false}}])
        )]}),
    );
    let grow = instant("Grow", &[a_creature()], json!([pump(0, [3, 3])]));
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![ivy, grow, no, creature("Bear", 2, 2)])
        .field(B, &["Ivy", "Bear"])
        .hand(A, &["Grow", "No"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Grow", &[bear]);
    let grow = Target::Object(t.game.stack()[0].id);
    t.cast(A, "No", &[grow]);
    t.resolve_all();
    assert_eq!((t.pt("Ivy"), t.pt("Bear")), ((5, 4), (2, 2)));
}

/// Rules 604.3, 707.9d: with a power that the exception sets, the ability that defines it
/// is not copied. Otherwise it is.
#[test]
fn a_defined_power() {
    let goyf = card(
        "Goyf",
        json!({"types": ["creature"], "power": 0, "toughness": 0, "abilities": [
            {"static": {"affects": "this", "gives": [{"define_pt": [{"count": {"type": "creature"}}, 5]}]}}
        ]}),
    );
    for (except, pt) in [(json!([{"set_pt": [1, 1]}]), (1, 1)), (json!(["no_mana_cost"]), (2, 5))] {
        let twin = instant(
            "Twin",
            &[json!({"spell": "any"})],
            json!([{"copy_spell": {"what": {"target": 0}, "except": except}}]),
        );
        let mut t = game(vec![goyf.clone(), twin]).hand(A, &["Goyf", "Twin"]).start();
        t.cast(A, "Goyf", &[]);
        at_top(&mut t, A, "Twin");
        t.resolve_all();
        let token = *t
            .all_on_field("Goyf")
            .iter()
            .find(|id| t.game.object(**id).unwrap().token)
            .unwrap();
        let c = t.game.characteristics(token).unwrap();
        assert_eq!((c.power, c.toughness), (Some(pt.0), Some(pt.1)));
    }
}

/// Rule 701.6b: a countered ability does nothing, and what was paid for it stays paid.
#[test]
fn a_countered_ability() {
    let hut = card(
        "Hut",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [{"mana": "{0}"}, {"pay_life": 1}], "once_per_turn": true, "do": {"effects": [gain(9)]}}}
        ]}),
    );
    let mut t = game(vec![hut, stifle()])
        .field(A, &["Hut"])
        .hand(B, &["Stifle"])
        .start();
    t.activate(A, "Hut", &[]);
    at_top(&mut t, B, "Stifle");
    assert!(t.game.stack().is_empty());
    t.give_priority(A);
    assert_eq!((t.life(A), t.activations("Hut").len()), (19, 0));
}

/// Countering the ability that would send something away: it stays for good.
#[test]
fn it_stays() {
    let elf = |k: Json| with(creature("Elf", 2, 2), json!({"cost": "{9}", "keywords": [k]}));
    for (way, k) in [
        ("dash", json!({"dash": "{0}"})),
        ("evoke", json!({"evoke": "{0}"})),
        ("blitz", json!({"blitz": "{0}"})),
    ] {
        let mut t = game(vec![elf(k), stifle()])
            .hand(A, &["Elf"])
            .hand(B, &["Stifle"])
            .start();
        t.cast_by(A, "Elf", way);
        t.resolve();
        t.until(|t| !t.game.stack().is_empty());
        at_top(&mut t, B, "Stifle");
        t.go_to_turn(3, Step::Draw);
        assert!(t.lives("Elf"), "{way}");
    }
    // An upkeep that isn't asked for: no counter either, and the next one costs no more.
    let hut = with(
        creature("Elf", 2, 2),
        json!({"keywords": [{"cumulative_upkeep": "{1}"}]}),
    );
    let mut t = game(vec![hut, stifle()])
        .field(B, &["Elf"])
        .hand(A, &["Stifle"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    at_top(&mut t, A, "Stifle");
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.lives("Elf") && t.object("Elf").counters.is_empty());
}

/// Countered ward: the spell goes on without paying. Countered madness: the card stays in
/// exile. Countered cycling: the card is in the graveyard, but nothing is drawn.
#[test]
fn other_countered_abilities() {
    let bear = with(creature("Bear", 2, 2), json!({"keywords": [{"ward": "{9}"}]}));
    let mut t = game(vec![bear, bolt(), stifle()])
        .field(B, &["Bear"])
        .hand(A, &["Bolt", "Stifle"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Bolt", &[bear]);
    at_top(&mut t, A, "Stifle");
    t.resolve_all();
    assert!(!t.lives("Bear"));

    let rage = with(
        instant("Rage", &[], json!([gain(1)])),
        json!({"cost": "{9}", "keywords": [{"madness": "{0}"}]}),
    );
    let toss = instant("Toss", &[], json!([{"discard": {}}]));
    let mut t = game(vec![rage, toss, stifle()])
        .hand(A, &["Toss", "Rage"])
        .hand(B, &["Stifle"])
        .start();
    t.cast(A, "Toss", &[]);
    t.resolve();
    at_top(&mut t, B, "Stifle");
    assert!(untouched(&t));
    assert_eq!((t.game.exile().len(), t.life(A)), (1, 20));
    assert!(!t.castable("Rage"));

    let owl = with(
        creature("Owl", 1, 1),
        json!({"cost": "{9}", "keywords": [{"cycling": "{0}"}]}),
    );
    let mut t = game(vec![owl, stifle()]).hand(A, &["Owl"]).hand(B, &["Stifle"]).start();
    let cycle = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .unwrap()
        .clone();
    t.submit(cycle);
    t.whatever();
    at_top(&mut t, B, "Stifle");
    assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (0, 1));
}

/// "Counter target spell or ability": what can't be countered is a legal target, and an
/// ability of something that can't be countered is not protected.
#[test]
fn what_cant_be_countered() {
    let bear = with(
        creature("Bear", 2, 2),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}]}},
            trigger(json!({"enters": "this"}), json!([gain(5)]))
        ]}),
    );
    let no = instant("No", &[any()], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![bear, no]).hand(A, &["Bear"]).hand(B, &["No", "No"]).start();
    t.cast(A, "Bear", &[]);
    at_top(&mut t, B, "No");
    t.resolve();
    assert!(t.lives("Bear"));
    at_top(&mut t, B, "No");
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// Rule 707.2: what an effect gave to a spell is not copied.
#[test]
fn what_an_effect_gave() {
    let gift = instant(
        "Gift",
        &[json!({"spell": "any"})],
        json!([{"modify": {"what": {"target": 0}, "until": "forever",
            "gives": [{"add_keyword": "haste"}, {"set_colors": ["R"]}, {"rule": "cant_be_countered"}]}}]),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    for counters in [false, true] {
        let mut t = game(vec![creature("Bear", 2, 2), gift.clone(), no.clone(), echo(false)])
            .hand(A, &["Bear", "Gift", "Echo"])
            .hand(B, &["No"])
            .start();
        t.cast(A, "Bear", &[]);
        at_top(&mut t, A, "Gift");
        at_top(&mut t, A, "Echo");
        if counters {
            at_top(&mut t, B, "No");
        }
        t.resolve_all();
        let all = t.all_on_field("Bear");
        let gifted = |id: &&ObjectId| {
            let c = t.game.characteristics(**id).unwrap();
            c.has(&Keyword::Haste) && c.colors.contains(&Color::R)
        };
        assert_eq!(all.iter().filter(gifted).count(), 1);
        assert_eq!(all.len(), if counters { 1 } else { 2 });
    }
}

/// Rule 800.4a: a copy belongs to whoever made it, and leaves together with that player.
/// The original has nothing to do with it, and the other way round.
#[test]
fn a_player_leaves() {
    for who in [A, B] {
        let song = instant("Song", &[], json!([{"lose_life": {"who": "each_player", "amount": 1}}]));
        let mut t = game(vec![song, creature("Bear", 2, 2), echo(false)])
            .players(4)
            .hand(A, &["Song"])
            .hand(B, &["Echo"])
            .start();
        t.cast(A, "Song", &[]);
        at_top(&mut t, B, "Echo");
        assert_eq!(t.game.stack().len(), 2);
        t.leave(who);
        assert_eq!(t.game.stack().len(), 1);
        t.resolve_all();
        assert_eq!((t.life(C), t.life(D)), (19, 19));
    }
}
