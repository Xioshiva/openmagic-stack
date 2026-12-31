//! Battles (rule 310) with older rules: combat, damage, counters, control, copies, bans,
//! phasing, and players who leave.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
/// An instant that does this to a permanent.
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn change(name: &str, gives: Json, until: &str) -> Json {
    does(
        name,
        json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": until}}]),
    )
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// The Siege [`siege`] with 9 defense.
fn fortress() -> Json {
    with(siege(), json!({"name": "Fortress", "defense": 9}))
}
/// A Siege with 3 defense and a 4/4 on its other side, which gains 10 life as it enters.
fn siege() -> Json {
    let victor = json!({"name": "Victor", "types": ["creature"], "colors": ["R"], "power": 4, "toughness": 4,
        "abilities": [trigger(json!({"enters": "this"}), json!([gain(10)]))]});
    card(
        "Border",
        json!({"types": ["battle"], "subtypes": ["Siege"], "defense": 3, "layout": "transform", "faces": [victor]}),
    )
}
fn table(cards: Vec<Json>) -> Setup {
    let all = vec![
        siege(),
        creature("Bear", 2, 2),
        creature("Elk", 1, 1),
        does("Axe", json!([{"destroy": {"target": 0}}])),
        does("Bolt", json!([{"damage": {"to": {"target": 0}, "amount": 3}}])),
        does("Fade", json!([{"phase_out": {"what": {"target": 0}}}])),
        instant(
            "Tide",
            &[],
            json!([{"phase_out": {"what": {"each": {"has_keyword": "phasing"}}, "back": "any"}}]),
        ),
        change("Take", json!(["gain_control"]), "forever"),
        change(
            "Wake",
            json!([{"add_type": "creature"}, {"set_pt": [2, 2]}]),
            "end_of_turn",
        ),
    ];
    game([all, cards].concat())
}
fn defense_of(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("defense").copied().unwrap_or(0)
}
fn defense(t: &Table) -> u32 {
    defense_of(t, "Border")
}
fn protector(t: &Table) -> Option<PlayerId> {
    t.object("Border").protector
}
/// Says who protects the battles that are there from the start, if there is a choice.
fn protected_by(t: &mut Table, p: PlayerId) {
    assert_eq!(t.asked(), "choose");
    t.submit(Choice::Player(p));
}
/// Plays on until the other side can be cast, and does that.
fn cast_it(t: &mut Table) {
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.resolve_all();
}
/// Whether it was offered to cast the other side until then.
fn offered(t: &mut Table, step: Step) -> bool {
    t.until(|t| t.asked() == "may_cast" || t.game.step() == step && t.has_priority());
    t.asked() == "may_cast"
}
fn on(t: &mut Table, p: PlayerId, name: &str, what: &str) {
    let it = t.target(what);
    t.cast(p, name, &[it]);
    t.resolve();
}
/// Whom the creature with this name may attack now.
fn prey(t: &Table, name: &str) -> Vec<Target> {
    let of = t.on_field(name);
    let what = |c: &Choice| match c {
        Choice::Attack { attacker, defender } if *attacker == of => Some(*defender),
        _ => None,
    };
    t.options().iter().filter_map(what).collect()
}

// ---- Damage and counters ----

/// Rules 510.1b, 510.4: it is defeated by first strikers, and then nothing is left for the
/// others to deal damage to.
#[test]
fn first_strikers_defeat_it() {
    let lance = keywords(creature("Lance", 3, 1), &["first_strike"]);
    let mut t = table(vec![lance]).field(A, &["Border", "Lance", "Bear"]).start();
    let border = t.target("Border");
    t.attack_what(border, &["Lance", "Bear"]);
    cast_it(&mut t);
    assert!(t.lives("Victor"));
    assert_eq!(t.game.step(), Step::FirstStrikeDamage);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (30, 20));
}

/// Rules 120.3, 702.19b: damage to a battle removes that many counters, whatever the source
/// has. Lifelink still works, and trample goes on to the battle and no further.
#[test]
fn damage_with_more() {
    let list = json!(["lifelink", "infect", {"toxic": 2}, "trample", "deathtouch"]);
    let snake = with(creature("Snake", 5, 5), json!({ "keywords": list }));
    let mut t = table(vec![snake, fortress()])
        .field(A, &["Fortress", "Snake"])
        .field(B, &["Bear"])
        .start();
    let fortress = t.target("Fortress");
    t.attack_what(fortress, &["Snake"]);
    t.block(&[("Bear", "Snake")]);
    // One is enough for the Bear. The other four are for the battle.
    t.go_to_damage_choice();
    assert_eq!(t.damage_choices(fortress), [0, 1, 2, 3, 4]);
    t.submit(Choice::Number(4));
    t.to(Step::EndCombat);
    assert_eq!((defense_of(&t, "Fortress"), t.life(A), t.life(B)), (5, 25, 20));
    let b = t.game.player(B);
    assert!(b.counters.is_empty(), "{:?}", b.counters);
}

/// Rules 310.12b, 122.8: the last counter can be removed by anything. Counters that are
/// moved away count, too.
#[test]
fn counters_that_are_removed() {
    let erode = does(
        "Erode",
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "defense", "count": 3}}]),
    );
    let mut t = table(vec![erode]).field(A, &["Border"]).hand(B, &["Erode"]).start();
    on(&mut t, B, "Erode", "Border");
    cast_it(&mut t);
    // It is player A's Siege, so player A casts it.
    assert_eq!(t.game.controller(t.on_field("Victor")), Some(A));
}

/// Rules 614.1c, 310.4b: it enters with twice as many counters. With none at all it is not
/// defeated, but goes to the graveyard (rule 704.5v, and a ruling).
#[test]
fn it_enters_with_more_or_none() {
    let change = |times: u32| {
        enchantment(
            "Law",
            json!([{"change_counters": {"on": "any", "kind": "defense", "times": times}}]),
        )
    };
    let mut t = table(vec![change(2)]).field(A, &["Law"]).hand(A, &["Border"]).start();
    t.cast_and_resolve(A, "Border", &[]);
    assert_eq!((defense(&t), protector(&t)), (6, Some(B)));
    let mut t = table(vec![change(0)]).field(A, &["Law"]).hand(A, &["Border"]).start();
    t.cast_and_resolve(A, "Border", &[]);
    assert!(t.in_graveyard(A, "Border"));
    assert!(t.game.stack().is_empty());
}

/// Rule 120.10: a battle that is also a creature is dealt damage as both, and the greater
/// excess counts.
#[test]
fn a_creature_loses_defense_too() {
    let hit = |n: u32| {
        does(
            "Hit",
            json!([{"damage": {"to": {"target": 0}, "amount": n}}, gain(json!({"excess_on": {"target": 0}}))]),
        )
    };
    let mut t = table(vec![hit(1)])
        .field(A, &["Border"])
        .hand(A, &["Wake", "Hit"])
        .start();
    on(&mut t, A, "Wake", "Border");
    on(&mut t, A, "Hit", "Border");
    assert_eq!((defense(&t), t.object("Border").damage, t.life(A)), (2, 1, 20));
    // Three more than lethal damage, two more than its defense.
    let mut t = table(vec![hit(5)])
        .field(A, &["Border"])
        .hand(A, &["Wake", "Hit"])
        .start();
    on(&mut t, A, "Wake", "Border");
    on(&mut t, A, "Hit", "Border");
    assert_eq!(t.life(A), 23);
}

/// Rules 400.7, 704.5g: with its last counter it also got lethal damage. It is destroyed
/// before its ability resolves, so that finds nothing to exile and nothing to cast.
#[test]
fn it_dies_as_it_is_defeated() {
    let mut t = table(vec![]).field(A, &["Border"]).hand(A, &["Wake", "Bolt"]).start();
    on(&mut t, A, "Wake", "Border");
    on(&mut t, A, "Bolt", "Border");
    assert!(t.in_graveyard(A, "Border"));
    assert_eq!(t.game.stack().len(), 1);
    assert!(!offered(&mut t, Step::EndCombat));
    assert!(t.in_graveyard(A, "Border"));
}

/// Rules 310.12b, 113.10: a Siege that has lost all abilities is not exiled and not cast.
#[test]
fn a_siege_without_abilities() {
    let blank = change("Blank", json!(["lose_all_abilities"]), "end_of_turn");
    let mut t = table(vec![blank])
        .field(A, &["Border"])
        .hand(A, &["Blank", "Bolt"])
        .start();
    on(&mut t, A, "Blank", "Border");
    on(&mut t, A, "Bolt", "Border");
    assert!(t.in_graveyard(A, "Border") && t.game.stack().is_empty());
}

// ---- Combat ----

/// Rule 506.4: an attacking creature that becomes a battle is removed from combat, and so
/// is one that blocks.
#[test]
#[ignore = "engine: it goes on attacking or blocking"]
fn a_fighter_becomes_a_battle() {
    let fort = does(
        "Fort",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "defense", "count": 9}},
               {"modify": {"what": {"target": 0}, "gives": [{"add_type": "battle"}], "until": "forever"}}]),
    );
    for name in ["Bear", "Elk"] {
        let mut t = table(vec![fort.clone()])
            .field(A, &["Bear"])
            .field(B, &["Elk"])
            .hand(B, &["Fort"])
            .start();
        t.attack(&["Bear"]);
        t.block(&[("Elk", "Bear")]);
        on(&mut t, B, "Fort", name);
        assert!(t.now(name).is_creature());
        let c = t.game.combat().unwrap();
        let fighting = c.attackers.iter().map(|a| 1 + a.blockers.len()).sum::<usize>();
        assert_eq!(fighting, if name == "Bear" { 0 } else { 1 }, "{name}");
        t.to(Step::EndCombat);
        assert!(t.lives("Bear") && t.lives("Elk"));
        assert_eq!(t.life(B), 20);
    }
}

/// Rules 506.4, 702.26b: it phases out while it is attacked. Even if it is back in the same
/// combat, it isn't attacked any more.
#[test]
#[ignore = "engine: a battle that is back in the same combat is attacked again"]
fn it_phases_out_in_combat() {
    for back in [false, true] {
        let mut t = table(vec![])
            .field(A, &["Border", "Bear"])
            .hand(B, &["Fade", "Tide"])
            .start();
        let border = t.target("Border");
        t.attack_what(border, &["Bear"]);
        on(&mut t, B, "Fade", "Border");
        if back {
            t.cast_and_resolve(B, "Tide", &[]);
        }
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), 20);
        assert!(t.object("Bear").tapped);
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!((defense(&t), protector(&t)), (3, Some(B)), "back: {back}");
    }
}

/// Rule 506.4: it stops being a battle for a moment.
#[test]
#[ignore = "engine: a battle that is one again in the same combat is attacked again"]
fn it_was_no_battle_for_a_moment() {
    let wall = does(
        "Wall",
        json!([{"modify": {"what": {"target": 0}, "gives": [{"set_types": ["artifact"]}], "until": {"while": {"at_least": [{"count": {"named": "Moss"}}, 1]}}}}]),
    );
    let moss = enchantment("Moss", json!([]));
    let mut t = table(vec![wall, moss])
        .field(A, &["Border", "Bear", "Moss"])
        .hand(B, &["Wall", "Axe"])
        .start();
    let border = t.target("Border");
    t.attack_what(border, &["Bear"]);
    on(&mut t, B, "Wall", "Border");
    assert!(!t.now("Border").is(CardType::Battle));
    on(&mut t, B, "Axe", "Moss");
    assert!(t.now("Border").is(CardType::Battle));
    t.to(Step::EndCombat);
    assert_eq!(defense(&t), 3);
}

/// Rules 508.3e, 702.121a, 702.105a: attacking a battle is not attacking the player who
/// protects it.
#[test]
fn not_the_player() {
    let bird = with(
        creature("Bird", 1, 1),
        json!({"keywords": ["melee", "dethrone", "flying"], "abilities": [
            trigger(json!({"deals_damage": {"source": "this", "to": "player", "combat": true}}), json!([gain(100)]))]}),
    );
    let mut t = table(vec![bird, fortress()]).field(A, &["Fortress", "Bird"]).start();
    let fortress = t.target("Fortress");
    t.attack_what(fortress, &["Bird"]);
    t.resolve_all();
    assert_eq!(t.pt("Bird"), (1, 1));
    t.to(Step::EndCombat);
    assert_eq!((defense_of(&t, "Fortress"), t.life(A)), (8, 20));
}

/// Rules 508.5, 702.86a, 702.130a: the defending player is the protector. It is the last one
/// if the battle is gone by the time the ability resolves.
#[test]
fn what_the_protector_suffers() {
    let titan = with(
        creature("Titan", 2, 2),
        json!({"keywords": [{"annihilator": 1}, {"afflict": 3}]}),
    );
    for gone in [false, true] {
        let mut t = table(vec![titan.clone(), creature("Ox", 0, 3), creature("Fox", 0, 1)])
            .players(3)
            .field(A, &["Border", "Titan"])
            .field(B, &["Fox"])
            .field(C, &["Ox", "Elk"])
            .hand(B, &["Axe"])
            .start();
        protected_by(&mut t, C);
        let border = t.target("Border");
        t.attack_what(border, &["Titan"]);
        assert_eq!(t.game.stack().len(), 1);
        if gone {
            t.cast(B, "Axe", &[border]);
        }
        t.until(|t| t.asked() == "sacrifice");
        assert_eq!(t.player_to_act(), C);
        let elk = t.on_field("Elk");
        t.submit(Choice::Object(elk));
        t.resolve_all();
        assert!(t.lives("Fox") && t.lives("Ox") && !t.lives("Elk"));
        t.block(&[("Ox", "Titan")]);
        t.resolve_all();
        assert_eq!((t.life(B), t.life(C)), (20, 17), "gone: {gone}");
    }
}

/// Rules 702.49c, 508.4, 506.3c: a ninja attacks the same battle. What enters attacking may
/// attack a battle that an opponent protects.
#[test]
fn it_enters_attacking_a_battle() {
    let ninja = with(
        creature("Ninja", 1, 1),
        json!({"cost": "{9}", "keywords": [{"ninjutsu": "{0}"}]}),
    );
    let mut t = table(vec![ninja])
        .field(A, &["Border", "Bear"])
        .hand(A, &["Ninja"])
        .start();
    let border = t.target("Border");
    t.attack_what(border, &["Bear"]);
    t.to(Step::DeclareBlockers);
    t.give_priority(A);
    let (bear, ninja) = (t.on_field("Bear"), t.in_hand(A, "Ninja"));
    let c = t.activations_of(ninja)[0].clone();
    t.submit(c);
    if t.asked() != "priority" {
        t.submit(Choice::Object(bear));
    }
    t.resolve_all();
    t.to(Step::EndCombat);
    assert_eq!((defense(&t), t.life(B)), (2, 20));

    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let call = instant(
        "Call",
        &[],
        json!([{"create_token": {"token": "Imp", "tapped": true, "attacking": true}}]),
    );
    let mut t = table(vec![imp, call])
        .players(3)
        .field(A, &["Border", "Bear"])
        .field(B, &["Border"])
        .hand(A, &["Call"])
        .start();
    // Player A's battle is protected by C, and B's by A.
    protected_by(&mut t, C);
    protected_by(&mut t, A);
    t.attack(&["Bear"]);
    t.cast(A, "Call", &[]);
    t.until(|t| !t.has_priority());
    let theirs = |p: PlayerId| {
        let all = t.all_on_field("Border");
        Target::Object(*all.iter().find(|id| t.game.controller(**id) == Some(p)).unwrap())
    };
    let mut offered: Vec<Target> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Target(t) => Some(*t),
            Choice::Player(p) => Some(Target::Player(*p)),
            Choice::Object(id) => Some(Target::Object(*id)),
            Choice::Attack { defender, .. } => Some(*defender),
            _ => None,
        })
        .collect();
    offered.sort();
    let mut right = vec![Target::Player(B), Target::Player(C), theirs(A)];
    right.sort();
    assert_eq!(offered, right, "{:?}", t.options());
}

/// Rules 701.15b, 508.1d: with a battle a goaded creature has attacked, but not another
/// player. If nobody else is there, the battle is as good as the player.
#[test]
fn goaded_creatures_and_battles() {
    let taunt = change("Taunt", json!([{"combat": "goaded"}]), "your_next_turn");
    let mut t = table(vec![taunt.clone()])
        .players(3)
        .field(A, &["Border", "Bear"])
        .hand(B, &["Taunt"])
        .start();
    protected_by(&mut t, C);
    on(&mut t, B, "Taunt", "Bear");
    t.go_to_attackers();
    assert_eq!(prey(&t, "Bear"), [Target::Player(C)]);
    let mut t = table(vec![taunt])
        .field(A, &["Border", "Bear"])
        .hand(B, &["Taunt"])
        .start();
    on(&mut t, B, "Taunt", "Bear");
    t.go_to_attackers();
    let mut all = prey(&t, "Bear");
    all.sort();
    let mut both = vec![Target::Player(B), t.target("Border")];
    both.sort();
    assert_eq!(all, both);
}

// ---- Who has it ----

/// Rules 310.12b, 110.2: whoever controls it as it is defeated casts the other side, but it
/// belongs to its owner.
#[test]
fn a_stolen_siege() {
    let mut t = table(vec![])
        .field(A, &["Border"])
        .hand(B, &["Take", "Bolt", "Axe"])
        .start();
    on(&mut t, B, "Take", "Border");
    assert_eq!(protector(&t), Some(A));
    on(&mut t, B, "Bolt", "Border");
    t.until(|t| t.asked() == "may_cast");
    assert_eq!(t.player_to_act(), B);
    t.submit(t.options()[0].clone());
    t.resolve_all();
    let victor = t.on_field("Victor");
    assert_eq!(t.game.controller(victor), Some(B));
    assert_eq!((t.life(A), t.life(B)), (20, 30));
    on(&mut t, B, "Axe", "Victor");
    assert!(t.in_graveyard(A, "Border"));
}

/// Rules 712.8, 400.7: when the other side leaves and returns, it is a Siege again, with
/// another protector and all of its defense.
#[test]
fn it_returns_as_a_siege() {
    let blink = does(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = table(vec![blink])
        .players(3)
        .field(A, &["Border"])
        .hand(A, &["Bolt", "Blink"])
        .start();
    protected_by(&mut t, B);
    on(&mut t, A, "Bolt", "Border");
    cast_it(&mut t);
    let victor = t.target("Victor");
    t.cast(A, "Blink", &[victor]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    protected_by(&mut t, C);
    assert_eq!((defense(&t), protector(&t)), (3, Some(C)));
}

/// Rules 310.9g, 310.4c, 707.4: a creature that becomes a copy of a Siege has no defense
/// and no last counter to lose, so it goes to the graveyard (a ruling).
#[test]
fn something_becomes_a_siege() {
    let mimic = instant(
        "Mimic",
        &[a_creature(), json!({"permanent": {"type": "battle"}})],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "end_of_turn"}}]),
    );
    let grow = does(
        "Grow",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "defense", "count": 2}}]),
    );
    let start = || {
        table(vec![mimic.clone(), grow.clone()])
            .field(A, &["Border", "Bear"])
            .hand(A, &["Grow", "Mimic", "Bolt"])
            .start()
    };
    let mut t = start();
    let (bear, border) = (t.target("Bear"), t.target("Border"));
    t.cast(A, "Mimic", &[bear, border]);
    t.resolve();
    assert!(t.in_graveyard(A, "Bear") && t.game.stack().is_empty());
    // With counters from before it is a battle for this turn, and somebody protects it.
    let mut t = start();
    let (bear, border) = (t.target("Bear"), t.target("Border"));
    t.cast_and_resolve(A, "Grow", &[bear]);
    t.cast(A, "Mimic", &[bear, border]);
    t.resolve();
    let it = bear.object().unwrap();
    assert_eq!(t.game.object(it).unwrap().protector, Some(B));
    t.cast(A, "Bolt", &[bear]);
    assert!(!offered(&mut t, Step::EndCombat));
    assert!(t.in_exile("Bear"));
}

/// Rule 712.8: turned over by something else it is a creature, and its counters say nothing
/// any more.
#[test]
fn turned_over_by_something_else() {
    let flip = does("Flip", json!([{"transform": {"target": 0}}]));
    let erode = does(
        "Erode",
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "defense", "count": 3}}]),
    );
    let mut t = table(vec![flip, erode])
        .field(A, &["Border"])
        .hand(A, &["Flip", "Erode"])
        .start();
    on(&mut t, A, "Flip", "Border");
    assert_eq!((t.pt("Victor"), t.life(A)), ((4, 4), 20));
    on(&mut t, A, "Erode", "Victor");
    assert!(t.lives("Victor") && t.game.stack().is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Victor"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 16);
}

/// Rules 601.3, 118.8, 118.9: the other side is cast like other spells: not if that is
/// forbidden, and with taxes. Otherwise it stays in exile.
#[test]
fn it_may_not_be_cast() {
    let only_one = enchantment(
        "Law",
        json!([{"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"type": "creature"}}}]}}]),
    );
    let mut t = table(vec![only_one])
        .field(A, &["Border", "Law"])
        .hand(A, &["Bolt"])
        .start();
    on(&mut t, A, "Bolt", "Border");
    assert!(!offered(&mut t, Step::EndCombat));
    assert!(t.in_exile("Border"));
    let tax = enchantment(
        "Tax",
        json!([{"change_cost": {"spells": {"type": "creature"}, "more": "{2}"}}]),
    );
    for rock in [false, true] {
        let mut field = vec!["Border", "Tax"];
        field.extend(rock.then_some("Rock"));
        let mut t = table(vec![tax.clone(), mana_rock("Rock", "{C}{C}")])
            .field(A, &field)
            .hand(A, &["Bolt"])
            .start();
        on(&mut t, A, "Bolt", "Border");
        assert_eq!(offered(&mut t, Step::EndCombat), rock);
        if rock {
            t.submit(t.options()[0].clone());
            t.whatever();
            t.resolve_all();
            assert!(t.lives("Victor") && t.object("Rock").tapped);
        } else {
            assert!(t.in_exile("Border"));
        }
    }
}

/// Rule 310.10: an Equipment that becomes a battle is not attached any more.
#[test]
fn an_attached_battle() {
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let fort = does(
        "Fort",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "defense", "count": 2}},
               {"modify": {"what": {"target": 0}, "gives": [{"add_type": "battle"}], "until": "forever"}}]),
    );
    let mut t = table(vec![sword, fort])
        .field(A, &["Sword", "Bear"])
        .hand(A, &["Fort", "Bolt"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Sword", &[bear]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (3, 3));
    on(&mut t, A, "Fort", "Sword");
    assert_eq!((t.object("Sword").attached_to, t.pt("Bear")), (None, (2, 2)));
    // It isn't a Siege, so its controller protects it, and it doesn't turn over.
    assert_eq!(t.object("Sword").protector, Some(A));
    on(&mut t, A, "Bolt", "Sword");
    assert!(t.in_graveyard(A, "Sword") && t.game.stack().is_empty());
}

// ---- Players who leave ----

/// Rule 704.5x and a ruling: its protector leaves while it is attacked. It is still attacked
/// and is dealt damage. Once that is over, somebody else protects it.
#[test]
fn its_protector_leaves_in_combat() {
    for power in [1, 3] {
        let mut t = table(vec![creature("Ox", power, 5), creature("Wall", 0, 5)])
            .players(4)
            .field(A, &["Border", "Ox"])
            .field(B, &["Wall"])
            .start();
        protected_by(&mut t, C);
        let border = t.target("Border");
        t.attack_what(border, &["Ox"]);
        t.leave(C);
        assert!(t.has_priority(), "{:?}", t.asked());
        if power == 3 {
            // Nobody blocks for it, and it is defeated.
            cast_it(&mut t);
            assert!(t.lives("Victor"));
            continue;
        }
        t.until(|t| t.asked() == "choose");
        assert_eq!((t.game.step(), defense(&t)), (Step::PostcombatMain, 2));
        assert_eq!(t.options(), [Choice::Player(B), Choice::Player(D)]);
        t.submit(Choice::Player(D));
        assert_eq!(protector(&t), Some(D));
    }
}

/// Rules 702.26d, 704.5x: its protector leaves while it is phased out. Somebody else has to
/// protect it as soon as it is back.
#[test]
fn its_protector_leaves_meanwhile() {
    let mut t = table(vec![])
        .players(4)
        .field(A, &["Border"])
        .hand(A, &["Fade"])
        .start();
    protected_by(&mut t, C);
    on(&mut t, A, "Fade", "Border");
    t.leave(C);
    assert!(t.has_priority());
    t.until(|t| t.asked() == "choose");
    assert_eq!((t.player_to_act(), t.game.active_player()), (A, A));
    assert_eq!(t.options(), [Choice::Player(B), Choice::Player(D)]);
    t.submit(Choice::Player(B));
    assert_eq!((protector(&t), defense(&t)), (Some(B), 3));
}

/// Rules 800.4a, 704.5y: the player who took it leaves, so it is its owner's again. Its
/// protector can't be its controller.
#[test]
fn who_took_it_leaves() {
    let mut t = table(vec![])
        .players(4)
        .field(A, &["Border"])
        .hand(C, &["Take"])
        .start();
    protected_by(&mut t, B);
    let border = t.target("Border");
    // Player C takes it, and B still protects it.
    t.cast(C, "Take", &[border]);
    t.resolve();
    assert_eq!(
        (t.game.controller(t.on_field("Border")), protector(&t)),
        (Some(C), Some(B))
    );
    // B leaves, and C chooses A. C leaves, and it is A's again.
    t.leave(B);
    assert_eq!(t.player_to_act(), C);
    assert_eq!(t.options(), [Choice::Player(A), Choice::Player(D)]);
    t.submit(Choice::Player(A));
    t.leave(C);
    assert_eq!(
        (t.game.controller(t.on_field("Border")), protector(&t)),
        (Some(A), Some(D))
    );
}
