//! Exchanged control and changed targets together with older rules: effects that end,
//! protection, combat, players who leave, divided damage, modes, ward and merging
//! (rules 115.7, 115.9, 701.12, and rulings).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn hits(name: &str, n: i32) -> Json {
    instant(
        name,
        &[json!("any_target")],
        json!([{"damage": {"amount": n, "to": {"target": 0}}}]),
    )
}
/// Exchanges control of two target permanents, and gives as much life as changed hands.
fn swap() -> Json {
    card(
        "Swap",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": {"permanent": "any"}, "min": 2, "max": 2}],
            "effects": [{"exchange_control": [{"target": 0}]}, gain(json!({"count_sel": "last"}))]
        }}),
    )
}
/// Takes control for this turn.
fn steal() -> Json {
    does(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "end_of_turn"}}]),
    )
}
/// Changes all targets of a spell, or with `more` some of them.
fn force(name: &str, more: Json) -> Json {
    let mut change = json!({"of": {"target": 0}});
    change
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    instant(name, &[json!({"spell": "any"})], json!([{"change_targets": change}]))
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}
fn who(t: &Table, name: &str) -> PlayerId {
    t.game.controller(t.on_field(name)).unwrap()
}
/// The spell on top of the stack.
fn top(t: &Table) -> Target {
    at(t.game.stack().last().unwrap().id)
}
/// These cards, and others that are not among them.
fn table(cards: Vec<Json>) -> Setup {
    let mut all = vec![
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        creature("Cat", 1, 1),
        swap(),
        steal(),
        hits("Bolt", 3),
        force("Force", json!({})),
    ];
    all.retain(|c| cards.iter().all(|d| c["name"] != d["name"]));
    game([all, cards].concat())
}

// ---- Exchanges ----

/// Rule 701.12a: with one illegal target nothing is exchanged, whatever made it illegal.
#[test]
fn one_is_out_of_reach() {
    let give = |name: &str, gives: Json| {
        does(
            name,
            json!([{"modify": {"what": {"target": 0}, "gives": [gives], "until": "end_of_turn"}}]),
        )
    };
    let ways = [
        give("Hide", json!({"add_keyword": "shroud"})),
        give("Hide", json!({"add_keyword": {"protection": {"color": "U"}}})),
        does("Hide", json!([{"return_to_hand": {"target": 0}}])),
    ];
    for hide in ways {
        for name in ["Bear", "Ox"] {
            let blue = with(swap(), json!({"colors": ["U"]}));
            let s = table(vec![hide.clone(), blue]).field(A, &["Bear"]).field(B, &["Ox"]);
            let mut t = s.hand(A, &["Swap"]).hand(B, &["Hide"]).start();
            let both = [t.target("Bear"), t.target("Ox")];
            let hidden = t.target(name);
            t.cast(A, "Swap", &both);
            t.cast(B, "Hide", &[hidden]);
            t.resolve_all();
            assert_eq!(t.life(A), 20, "{name}");
            for (name, p) in [("Bear", A), ("Ox", B)] {
                assert!(!t.lives(name) || who(&t, name) == p);
            }
        }
    }
}

/// Effects that end: the latest one counts, and the exchange stays for good.
#[test]
fn stolen_before_and_after() {
    let start = || {
        let s = table(vec![]).field(A, &["Bear", "Cat"]).field(B, &["Ox"]);
        s.hand(A, &["Swap", "Steal"]).hand(B, &["Steal", "Swap"]).start()
    };
    let now = |t: &Table| ["Bear", "Cat", "Ox"].map(|n| who(t, n));
    // A steals Ox. The two that A controls can't be exchanged with each other.
    let mut t = start();
    let [bear, cat, ox] = ["Bear", "Cat", "Ox"].map(|n| t.target(n));
    t.cast_and_resolve(A, "Steal", &[ox]);
    t.cast_and_resolve(A, "Swap", &[bear, ox]);
    assert_eq!((now(&t), t.life(A)), ([A, A, A], 20));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(now(&t), [A, A, B]);
    // B steals Bear and gives Ox for Cat. Bear goes back, the others stay.
    let mut t = start();
    t.cast_and_resolve(B, "Steal", &[bear]);
    t.cast_and_resolve(B, "Swap", &[ox, cat]);
    assert_eq!((now(&t), t.life(B)), ([B, B, A], 22));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(now(&t), [A, B, A]);
    // Bear is exchanged for Ox. B steals Ox back for a turn.
    let mut t = start();
    t.cast_and_resolve(A, "Swap", &[bear, ox]);
    t.cast_and_resolve(B, "Steal", &[ox]);
    assert_eq!(now(&t), [B, A, B]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(now(&t), [B, A, A]);
    // B steals Bear, and then it is exchanged for A's Cat. That lasts.
    let mut t = start();
    t.cast_and_resolve(B, "Steal", &[bear]);
    t.cast_and_resolve(A, "Swap", &[bear, cat]);
    assert_eq!(now(&t), [A, B, B]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(now(&t), [A, B, B]);
}

/// Auras and Equipment stay where they are and with who controls them. Creatures that
/// change hands are no longer in combat (rule 506.4).
#[test]
fn what_hangs_on_it() {
    let ring = card(
        "Ring",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "cost": "{0}", "enchant": {"type": "creature"}, "abilities": [
            {"static": {"affects": "host", "gives": [{"add_pt": [5, 5]}]}},
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [gain(1)]}}}
        ]}),
    );
    let mut t = table(vec![ring])
        .field(A, &["Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Ring", "Swap"])
        .start();
    t.to(Step::PrecombatMain);
    let both = [t.target("Bear"), t.target("Ox")];
    t.cast_and_resolve(A, "Ring", &both[..1]);
    t.attack(&["Bear"]);
    t.cast_and_resolve(A, "Swap", &both);
    assert_eq!((who(&t, "Bear"), who(&t, "Ring"), t.pt("Bear")), (B, A, (7, 7)));
    t.activate(A, "Ring", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
}

/// Rule 800.4a: with the player who leaves, everything goes that they own, and what they
/// got goes back to its owner.
#[test]
fn a_player_leaves() {
    let start = || {
        let mut t = table(vec![])
            .players(3)
            .field(A, &["Bear"])
            .field(B, &["Ox"])
            .hand(C, &["Swap"])
            .start();
        let both = [t.target("Bear"), t.target("Ox")];
        t.cast_and_resolve(C, "Swap", &both);
        assert_eq!((who(&t, "Bear"), who(&t, "Ox")), (B, A));
        t
    };
    let mut t = start();
    t.leave(B);
    assert_eq!((who(&t, "Bear"), t.lives("Ox")), (A, false));
    let mut t = start();
    t.leave(A);
    assert_eq!((who(&t, "Ox"), t.lives("Bear")), (B, false));
    // The exchange doesn't end with the player who made it.
    let mut t = start();
    t.leave(C);
    assert_eq!((who(&t, "Bear"), who(&t, "Ox")), (B, A));
}

/// "Exchange control of this creature and that spell": a permanent spell enters under its
/// new controller, an instant does what it does for them and goes to its owner's
/// graveyard. Without the creature nothing is exchanged.
#[test]
fn for_a_spell() {
    let chimera = with(
        creature("Chimera", 3, 3),
        json!({"abilities": [trigger(
            json!({"casts_spell": {"who": "opponent"}}),
            json!([{"may": {"do": [{"exchange_control": ["this", "that"]}, {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [{"new_targets": "that"}]}}]}}])
        )]}),
    );
    let relic = card(
        "Relic",
        json!({"types": ["artifact"], "abilities": [
            trigger(json!({"enters": "this"}), json!([gain(5)])),
            trigger(json!({"casts_spell": {"what": "this"}}), json!([gain(1)]))
        ]}),
    );
    let feast = card(
        "Feast",
        json!({"types": ["instant"], "spell": {"effects": [
            {"gain_life": {"amount": 7}}, {"lose_life": {"who": "each_opponent", "amount": 2}}
        ]}}),
    );
    let start = |name: &str| {
        let s = table(vec![chimera.clone(), relic.clone(), feast.clone()]).field(B, &["Chimera"]);
        let mut t = s.hand(A, &[name, "Bolt"]).start();
        t.to(Step::PrecombatMain);
        t.cast(A, name, &[]);
        t
    };
    let mut t = start("Relic");
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    assert_eq!((who(&t, "Relic"), who(&t, "Chimera")), (B, A));
    assert_eq!(t.object("Relic").owner, A);
    assert_eq!((t.life(A), t.life(B)), (20, 25));
    let mut t = start("Feast");
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (18, 27));
    assert!(t.in_graveyard(A, "Feast"));
    // Chimera dies first.
    let mut t = start("Relic");
    let chimera = t.target("Chimera");
    t.cast(A, "Bolt", &[chimera]);
    // That triggers it again.
    t.until(|t| t.asked() == "may");
    t.no();
    t.resolve();
    assert!(!t.lives("Chimera"));
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    assert_eq!(who(&t, "Relic"), A);
}

/// The exchange of a token and of a card that is a copy, and who gets them when they die.
#[test]
fn tokens() {
    let make = instant("Make", &[], json!([{"create_token": {"token": "Frog"}}]));
    let frog = with(creature("Frog", 1, 1), json!({"token": true}));
    let watch = card(
        "Watch",
        json!({"types": ["artifact"], "abilities": [trigger(json!({"dies": {"all": [{"type": "creature"}, {"controller": "you"}]}}), json!([gain(10)]))]}),
    );
    let s = table(vec![make, frog, watch])
        .field(A, &["Watch"])
        .field(B, &["Ox", "Watch"]);
    let mut t = s.hand(A, &["Make", "Swap", "Bolt"]).start();
    t.cast_and_resolve(A, "Make", &[]);
    let both = [t.target("Frog"), t.target("Ox")];
    t.cast_and_resolve(A, "Swap", &both);
    assert_eq!((who(&t, "Frog"), t.object("Frog").owner), (B, A));
    t.cast_and_resolve(A, "Bolt", &both[..1]);
    assert_eq!((t.life(A), t.life(B)), (22, 30));
}

// ---- Changed targets ----

/// Rule 115.7f: who gets how much is as it was, only that it is somebody else.
#[test]
fn a_divided_effect() {
    let split = card(
        "Split",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": "any_target", "min": 1, "max": 3, "divide": 3}],
            "effects": [{"damage_divided": 0}]
        }}),
    );
    let mut t = table(vec![split])
        .field(A, &["Ox"])
        .field(B, &["Bear", "Cat"])
        .hand(A, &["Split"])
        .hand(B, &["Force"])
        .start();
    let [ox, bear, cat] = ["Ox", "Bear", "Cat"].map(|n| t.target(n));
    t.give_priority(A);
    let cast = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(cast);
    for x in [bear, cat] {
        t.submit(Choice::Target(x));
    }
    t.submit(Choice::Done);
    assert_eq!(t.asked(), "divide", "{:?}", t.options());
    t.submit(Choice::Number(2));
    while !t.has_priority() {
        t.whatever();
    }
    let spell = top(&t);
    t.cast(B, "Force", &[spell]);
    t.resolve();
    // Two damage for the first one, and one for the second.
    assert_eq!(t.asked(), "new_target");
    t.submit(Choice::Target(Target::Player(A)));
    t.submit(Choice::Target(ox));
    t.resolve_all();
    assert_eq!((t.life(A), t.object("Ox").damage), (18, 1));
    assert!(t.lives("Bear") && t.lives("Cat"));
}

/// Rule 115.7a: all of them or none, also if they belong to several modes.
#[test]
fn all_modes_or_none() {
    let charm = card(
        "Charm",
        json!({"types": ["instant"], "spell": {"choose": 2, "modes": [
            {"targets": [{"what": a_creature()}], "effects": [{"destroy": {"target": 0}}]},
            {"targets": [{"what": {"permanent": {"type": "artifact"}}}], "effects": [{"destroy": {"target": 0}}]}
        ]}}),
    );
    let (cup, bowl) = (
        card("Cup", json!({"types": ["artifact"]})),
        card("Bowl", json!({"types": ["artifact"]})),
    );
    for second in [true, false] {
        let mut field = vec!["Bear", "Ox", "Cup"];
        field.extend(second.then_some("Bowl"));
        let s = table(vec![charm.clone(), cup.clone(), bowl.clone()]).field(B, &field);
        let mut t = s.hand(A, &["Charm"]).hand(B, &["Force"]).start();
        t.give_priority(A);
        let cast = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Cast(_)))
            .unwrap()
            .clone();
        t.submit(cast);
        while t.asked() == "choose_mode" || t.asked() == "choose_modes" {
            t.whatever();
        }
        for name in ["Bear", "Cup"] {
            let x = t.target(name);
            assert!(
                t.options().contains(&Choice::Target(x)),
                "{} {:?}",
                t.asked(),
                t.options()
            );
            t.submit(Choice::Target(x));
        }
        let spell = top(&t);
        t.cast(B, "Force", &[spell]);
        t.resolve_all();
        let left = ["Bear", "Ox", "Cup", "Bowl"].map(|n| t.lives(n));
        assert_eq!(
            left,
            if second {
                [true, false, true, false]
            } else {
                [false, true, false, false]
            }
        );
    }
}

/// "Destroy target creature. Put a +1/+1 counter on another target creature."
fn two_different() -> Json {
    card(
        "Both",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": a_creature()}, {"what": a_creature(), "another": true}],
            "effects": [{"destroy": {"target": 0}}, {"put_counters": {"on": {"target": 1}, "kind": "+1/+1"}}]
        }}),
    )
}
/// "You may choose new targets for target spell."
fn choose() -> Json {
    instant(
        "Choose",
        &[json!({"spell": "any"})],
        json!([{"new_targets": {"target": 0}}]),
    )
}

/// Rule 115.7e: only what it is in the end counts, so two targets can change places.
#[test]
fn they_change_places() {
    for spell in ["Force", "Choose"] {
        let s = table(vec![two_different(), choose()]).field(B, &["Bear", "Ox"]);
        let mut t = s.hand(A, &["Both"]).hand(B, &[spell]).start();
        let (bear, ox) = (t.target("Bear"), t.target("Ox"));
        t.cast(A, "Both", &[bear, ox]);
        let it = top(&t);
        t.cast(B, spell, &[it]);
        t.resolve();
        if t.asked() == "new_target" {
            assert!(t.options().contains(&Choice::Target(ox)), "{spell}: {:?}", t.options());
            t.submit(Choice::Target(ox));
        }
        if t.asked() == "new_target" {
            t.submit(Choice::Target(bear));
        }
        t.resolve_all();
        assert!(t.lives("Bear") && !t.lives("Ox"), "{spell}");
        assert_eq!(t.pt("Bear"), (3, 3));
    }
}

/// Rule 115.7d: a new target must not make one illegal that stays.
#[test]
#[ignore = "engine: another target can stay although it is the first one now"]
fn what_stays_is_legal() {
    let s = table(vec![two_different(), choose()]).field(B, &["Bear", "Ox", "Cat"]);
    let mut t = s.hand(A, &["Both"]).hand(B, &["Choose"]).start();
    let [bear, ox, cat] = ["Bear", "Ox", "Cat"].map(|n| t.target(n));
    t.cast(A, "Both", &[bear, ox]);
    let it = top(&t);
    t.cast(B, "Choose", &[it]);
    t.resolve();
    t.submit(Choice::Target(ox));
    let options = t.options();
    assert!(options.contains(&Choice::Target(bear)) && options.contains(&Choice::Target(cat)));
    assert!(!options.contains(&Choice::Target(ox)), "{options:?}");
}

/// The new target has to be legal for the one who controls the spell, not for the one who
/// changes it (rule 115.7a): "you control", hexproof, and a target that is gone.
#[test]
fn from_whose_side() {
    let mine = json!({"permanent": {"all": [{"type": "creature"}, {"controller": "you"}]}});
    let grow = instant(
        "Grow",
        &[mine],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let owl = |name: &str| keywords(creature(name, 1, 1), &["hexproof"]);
    let cards = vec![
        grow,
        owl("Owl"),
        owl("Crow"),
        does("Axe", json!([{"destroy": {"target": 0}}])),
    ];
    let s = table(cards).field(A, &["Bear", "Cat", "Owl"]).field(B, &["Ox", "Crow"]);
    let mut t = s.hand(A, &["Grow", "Axe"]).hand(B, &["Force", "Force", "Axe"]).start();
    let [bear, cat, owl, ox] = ["Bear", "Cat", "Owl", "Ox"].map(|n| t.target(n));
    t.cast(A, "Grow", &[bear]);
    let spell = top(&t);
    t.cast(B, "Force", &[spell]);
    t.resolve();
    assert_eq!(
        (t.player_to_act(), t.options()),
        (B, &[cat, owl].map(Choice::Target)[..])
    );
    t.submit(Choice::Target(owl));
    t.resolve_all();
    assert_eq!(t.pt("Owl"), (2, 2));
    // Bear is gone. The spell can still get another target, but not Crow.
    t.cast(A, "Axe", &[bear]);
    let spell = top(&t);
    t.cast(B, "Axe", &[bear]);
    t.resolve();
    assert!(!t.lives("Bear"));
    t.cast(B, "Force", &[spell]);
    t.resolve();
    assert_eq!(t.options(), [cat, owl, ox].map(Choice::Target));
    t.submit(Choice::Target(ox));
    t.resolve_all();
    assert!(!t.lives("Ox"));
}

/// Something that becomes a target like that did become one: ward and other triggers
/// (rules 702.21a, 115.7).
#[test]
fn it_became_a_target() {
    let warded = with(
        creature("Fox", 1, 1),
        json!({"keywords": [{"ward": [{"pay_life": 4}]}]}),
    );
    let shy = with(
        creature("Shy", 1, 9),
        json!({"abilities": [trigger(json!({"becomes_target": {"what": "this", "by": "any"}}), json!([gain(1)]))]}),
    );
    let s = table(vec![warded, shy]).field(A, &["Bear"]).field(B, &["Fox", "Shy"]);
    let mut t = s.hand(A, &["Bolt", "Bolt", "Force", "Force"]).start();
    let [bear, fox, shy] = ["Bear", "Fox", "Shy"].map(|n| t.target(n));
    t.cast(A, "Bolt", &[bear]);
    let spell = top(&t);
    t.cast(A, "Force", &[spell]);
    t.resolve();
    t.submit(Choice::Target(fox));
    t.until(|t| t.asked() != "priority");
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Fox")), (16, false));
    t.cast(A, "Bolt", &[bear]);
    let spell = top(&t);
    t.cast(A, "Force", &[spell]);
    t.resolve();
    t.submit(Choice::Target(shy));
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Shy").damage), (21, 3));
}

/// Rules 115.9a, 115.9c: "with a single target" counts how often something was chosen,
/// and "that targets only" counts what was chosen, also after a change.
#[test]
fn single_and_only() {
    let both = card(
        "Both",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": a_creature()}, {"what": {"permanent": "any"}}],
            "effects": [{"damage": {"to": {"target": 0}, "amount": 1}}, {"damage": {"to": {"target": 1}, "amount": 1}}]
        }}),
    );
    let one = instant("One", &[json!({"spell": "single_target"})], json!([gain(1)]));
    let only = instant(
        "Only",
        &[json!({"spell": {"targets_only": a_creature()}})],
        json!([gain(1)]),
    );
    let start = |targets: &[&str]| {
        let s = table(vec![both.clone(), one.clone(), only.clone()]).field(A, &["Bear", "Ox"]);
        let mut t = s.hand(A, &["Both", "One", "Only", "Force"]).start();
        let targets: Vec<Target> = targets.iter().map(|n| t.target(n)).collect();
        t.cast(A, "Both", &targets);
        t
    };
    let mut t = start(&["Bear", "Bear"]);
    assert_eq!([t.castable("One"), t.castable("Only")], [false, true]);
    // Both of them are Ox now.
    let spell = top(&t);
    t.cast(A, "Force", &[spell]);
    t.resolve();
    while t.asked() == "new_target" {
        let ox = t.target("Ox");
        t.submit(Choice::Target(ox));
    }
    assert_eq!([t.castable("One"), t.castable("Only")], [false, true]);
    t.resolve_all();
    assert_eq!((t.object("Ox").damage, t.object("Bear").damage), (2, 0));
    let t = start(&["Bear", "Ox"]);
    assert_eq!([t.castable("One"), t.castable("Only")], [false, false]);
}

/// "The new target must be a player", and a target that nothing else could be.
#[test]
fn only_a_player() {
    let mut t = table(vec![force("Rebound", json!({"only": {"player": "any"}}))])
        .players(3)
        .field(A, &["Bear"])
        .hand(A, &["Bolt", "Rebound"])
        .start();
    t.cast(A, "Bolt", &[Target::Player(B)]);
    let spell = top(&t);
    t.cast(A, "Rebound", &[spell]);
    t.resolve();
    assert_eq!(t.options(), [A, C].map(|p| Choice::Target(Target::Player(p))));
    t.submit(Choice::Target(Target::Player(C)));
    t.resolve_all();
    assert_eq!([A, B, C].map(|p| t.life(p)), [20, 20, 17]);
}

/// The target of an Aura spell and of a mutating creature spell can change, to something
/// that these could have (rules 303.4a, 702.140a).
#[test]
fn auras_and_mutating_spells() {
    let ring = card(
        "Ring",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "cost": "{0}", "enchant": {"type": "creature"}, "abilities": [
            {"static": {"affects": "host", "gives": [{"add_pt": [5, 5]}]}}
        ]}),
    );
    let beast = with(
        creature("Beast", 5, 5),
        json!({"cost": "{4}", "keywords": [{"mutate": "{0}"}, "trample"]}),
    );
    let human = with(creature("Monk", 1, 1), json!({"subtypes": ["Human"]}));
    let cards = vec![ring, beast, human, mana_rock("Rock", "{C}")];
    let s = table(cards)
        .field(A, &["Bear", "Cat", "Monk", "Rock"])
        .field(B, &["Ox"]);
    let mut t = s.hand(A, &["Ring", "Beast"]).hand(B, &["Force", "Force"]).start();
    t.to(Step::PrecombatMain);
    let [bear, cat, ox] = ["Bear", "Cat", "Ox"].map(|n| t.target(n));
    t.cast(A, "Ring", &[bear]);
    let spell = top(&t);
    t.cast(B, "Force", &[spell]);
    t.resolve();
    t.submit(Choice::Target(ox));
    t.resolve_all();
    assert_eq!((t.pt("Ox"), who(&t, "Ring")), ((7, 9), A));
    t.cast_by_at(A, "Beast", "mutate", &[bear]);
    let spell = top(&t);
    t.cast(B, "Force", &[spell]);
    // Cat is the only other one that is no Human and has the same owner.
    t.until(|t| t.asked() == "merge_on_top");
    t.no();
    t.resolve_all();
    assert!(t.now("Cat").has(&Keyword::Trample) && !t.now("Bear").has(&Keyword::Trample));
    assert_eq!(t.game.characteristics(cat.object().unwrap()).unwrap().power, Some(1));
}
