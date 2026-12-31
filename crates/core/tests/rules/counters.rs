//! Counters with rules of their own (rule 122.1), permanents that stay tapped,
//! and cards that go to exile instead of somewhere else.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn put(name: &str, kind: &str, count: u32) -> Json {
    instant(
        name,
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": kind, "count": count}}]),
    )
}
fn on_target(name: &str, effect: &str) -> Json {
    instant(name, &[a_creature()], json!([{ effect: {"target": 0} }]))
}
fn counters_on(t: &Table, name: &str, kind: &str) -> u32 {
    t.object(name).counters.get(kind).copied().unwrap_or(0)
}

/// Rule 122.1d: a stun counter goes away instead of the permanent untapping,
/// in the untap step and by effects.
#[test]
fn stun_counters() {
    let cards = vec![
        creature("Bear", 2, 2),
        put("Stun", "stun", 3),
        on_target("Tap", "tap"),
        on_target("Untap", "untap"),
    ];
    let mut t = game(cards)
        .field(B, &["Bear"])
        .hand(A, &["Stun", "Tap", "Untap"])
        .start();
    t.cast_and_resolve(A, "Stun", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Tap", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Untap", &[t.target("Bear")]);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (true, 2));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (true, 1));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (true, 0));
    t.go_to_turn(6, Step::Upkeep);
    assert!(!t.object("Bear").tapped);
}

/// Rule 122.1d: an untapped permanent keeps its stun counters.
#[test]
fn stun_counters_on_untapped_permanents() {
    let mut t = game(vec![creature("Bear", 2, 2), put("Stun", "stun", 1)])
        .field(B, &["Bear"])
        .hand(A, &["Stun"])
        .start();
    t.cast_and_resolve(A, "Stun", &[t.target("Bear")]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.object("Bear").tapped, counters_on(&t, "Bear", "stun")), (false, 1));
}

/// Rule 122.1c: a shield counter stops destruction by effects and damage. One
/// is enough for everything that is dealt at the same time.
#[test]
fn shield_counters() {
    let cards = vec![
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
        creature("Cow", 3, 3),
        put("Shield", "shield", 2),
        on_target("Kill", "destroy"),
        instant(
            "Shrink",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, -2]}]}}]),
        ),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .field(B, &["Ox", "Cow"])
        .hand(A, &["Shield", "Kill", "Shrink"])
        .start();
    t.cast_and_resolve(A, "Shield", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    assert_eq!(counters_on(&t, "Bear", "shield"), 1);
    t.attack(&["Bear"]);
    t.block(&[("Ox", "Bear"), ("Cow", "Bear")]);
    t.to(Step::EndCombat);
    assert_eq!((counters_on(&t, "Bear", "shield"), t.object("Bear").damage), (0, 0));

    // Rule 704.5f does not destroy.
    let shield = put("Shield", "shield", 1);
    let shrink = instant(
        "Shrink",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, -2]}]}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), shield, shrink])
        .field(A, &["Bear"])
        .hand(A, &["Shield", "Shrink"])
        .start();
    t.cast_and_resolve(A, "Shield", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Shrink", &[t.target("Bear")]);
    assert!(t.in_graveyard(A, "Bear"));
}

/// Rule 122.1h: a finality counter exiles what would go to the graveyard, so
/// nothing died. It does not matter for other zones.
#[test]
fn finality_counters() {
    let cards = || {
        vec![
            creature("Bear", 2, 2),
            watcher("Grief", json!({"dies": "any"})),
            put("End", "finality", 1),
            on_target("Kill", "destroy"),
            on_target("Bounce", "return_to_hand"),
        ]
    };
    for (spell, exiled, hand) in [("Kill", true, 0), ("Bounce", false, 1)] {
        let mut t = game(cards())
            .field(A, &["Bear", "Grief"])
            .hand(A, &["End", spell])
            .start();
        t.cast_and_resolve(A, "End", &[t.target("Bear")]);
        t.cast_and_resolve(A, spell, &[t.target("Bear")]);
        t.resolve_all();
        assert_eq!((t.in_exile("Bear"), t.hand_size(A), t.life(A)), (exiled, hand, 20));
    }
}

/// Rule 502.3: "doesn't untap during its controller's next untap step" is over
/// after that step, whether or not the permanent was tapped then.
#[test]
fn staying_tapped_once() {
    let freeze = || {
        instant(
            "Freeze",
            &[a_creature()],
            json!([{"tap": {"target": 0}}, {"stays_tapped": {"target": 0}}]),
        )
    };
    let mut t = game(vec![creature("Bear", 2, 2), freeze(), on_target("Untap", "untap")])
        .field(B, &["Bear"])
        .hand(A, &["Freeze", "Freeze", "Untap"])
        .start();
    // Twice in the same turn is not longer than once.
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.object("Bear").tapped);
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.object("Bear").tapped);
    t.go_to_turn(4, Step::Upkeep);
    assert!(!t.object("Bear").tapped);

    let mut t = game(vec![
        creature("Bear", 2, 2),
        freeze(),
        on_target("Untap", "untap"),
        on_target("Tap", "tap"),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Freeze", "Untap", "Tap"])
    .start();
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Untap", &[t.target("Bear")]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Tap", &[t.target("Bear")]);
    t.go_to_turn(4, Step::Upkeep);
    assert!(!t.object("Bear").tapped);
}

/// Rule 502.3: some permanents may stay tapped if their controller wants, and
/// some untap in the untap steps of others too.
#[test]
fn other_untap_steps() {
    let lazy = with(
        creature("Sloth", 2, 2),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "may_stay_tapped"}]}},
            {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
        ]}),
    );
    let rock = card(
        "Rock",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
        ]}),
    );
    let mut t = game(vec![lazy.clone(), rock.clone()])
        .field(A, &["Sloth", "Rock"])
        .start();
    t.activate(A, "Sloth", &[]);
    t.resolve_all();
    t.activate(A, "Rock", &[]);
    t.resolve_all();
    t.until(|t| t.asked() == "leave_tapped");
    let sloth = t.on_field("Sloth");
    assert_eq!(t.options(), [Choice::Object(sloth), Choice::Done]);
    t.submit(Choice::Object(sloth));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(["Sloth", "Rock"].map(|n| t.object(n).tapped), [true, false]);
    t.until(|t| t.asked() == "leave_tapped");
    t.submit(Choice::Done);
    assert!(!t.object("Sloth").tapped);

    let muse = with(
        creature("Muse", 1, 1),
        json!({"abilities": [{"untaps_each_turn": {"all": [{"type": "artifact"}, {"controller": "you"}]}}]}),
    );
    let mut t = game(vec![muse, rock]).field(A, &["Muse", "Rock"]).start();
    t.activate(A, "Rock", &[]);
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.object("Rock").tapped);
}

/// Rule 614.6: "a creature dealt damage this way" is only one that was dealt
/// damage, and the replacement lasts for the turn.
#[test]
fn exiled_instead_of_dying_this_turn() {
    let burn = instant(
        "Burn",
        &[],
        json!([
            {"damage": {"amount": 2, "to": {"each": {"type": "creature"}}}},
            {"modify": {"what": "damaged", "gives": [{"rule": "exiled_instead_of_dying"}]}}
        ]),
    );
    let cards = vec![
        creature("Bear", 2, 2),
        creature("Ox", 4, 4),
        keywords(creature("Cat", 4, 4), &[]),
        put("Shield", "shield", 1),
        on_target("Kill", "destroy"),
        burn,
    ];
    let mut t = game(cards)
        .field(B, &["Bear", "Ox", "Cat"])
        .hand(A, &["Shield", "Burn", "Kill", "Kill"])
        .start();
    t.cast_and_resolve(A, "Shield", &[t.target("Cat")]);
    t.cast_and_resolve(A, "Burn", &[]);
    assert!(t.in_exile("Bear"));
    t.cast_and_resolve(A, "Kill", &[t.target("Ox")]);
    assert!(t.in_exile("Ox"));
    // Its damage was prevented.
    t.cast_and_resolve(A, "Kill", &[t.target("Cat")]);
    assert!(t.in_graveyard(B, "Cat"));
}

/// Rule 702.84a: "if it would leave the battlefield, exile it instead".
#[test]
fn exiled_instead_of_leaving() {
    let bind = instant(
        "Bind",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"rule": "exiled_instead_of_leaving"}], "until": "forever"}}]),
    );
    for way in ["destroy", "return_to_hand", "shuffle_into_library"] {
        let mut t = game(vec![creature("Bear", 2, 2), bind.clone(), on_target("Spell", way)])
            .field(A, &["Bear"])
            .hand(A, &["Bind", "Spell"])
            .start();
        t.cast_and_resolve(A, "Bind", &[t.target("Bear")]);
        t.cast_and_resolve(A, "Spell", &[t.target("Bear")]);
        assert!(t.in_exile("Bear"), "{way}");
    }
}

/// Rules 614.6, 113.6: cards that never go to the graveyard, from anywhere.
#[test]
fn instead_of_the_graveyard() {
    // The ability of the card itself works in the hand and on the battlefield.
    let giant = with(
        creature("Giant", 9, 9),
        json!({"abilities": [{"instead_of_graveyard": {"what": "this", "to": "library"}}]}),
    );
    let forget = instant("Forget", &[], json!([{"discard": {"count": 1}}]));
    let mut t = game(vec![giant.clone(), forget, on_target("Kill", "destroy")])
        .field(A, &["Giant"])
        .hand(A, &["Kill"])
        .library_size(A, 5)
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Giant")]);
    assert_eq!(
        (t.game.player(A).library.len(), t.game.player(A).graveyard.len()),
        (6, 1)
    );
    let forget = instant("Forget", &[], json!([{"discard": {"count": 1}}]));
    let mut t = game(vec![giant, forget])
        .hand(A, &["Forget", "Giant"])
        .library_size(A, 5)
        .start();
    t.cast_and_resolve(A, "Forget", &[]);
    assert_eq!(
        (t.game.player(A).library.len(), t.game.player(A).graveyard.len()),
        (6, 1)
    );

    // Cards of opponents are exiled, also spells that are done.
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [
            {"instead_of_graveyard": {"what": {"owner": "opponent"}}}
        ]}),
    );
    let mill = instant("Mill", &[], json!([{"mill": {"count": 2, "who": "each_player"}}]));
    let mut t = game(vec![void, mill]).field(A, &["Void"]).hand(B, &["Mill"]).start();
    t.cast_and_resolve(B, "Mill", &[]);
    assert_eq!(
        (t.game.player(A).graveyard.len(), t.game.player(B).graveyard.len()),
        (2, 0)
    );
    assert_eq!(t.game.exile().len(), 3);
}

/// Rule 614.6: a spell cast from the graveyard that is exiled only instead of
/// going back there.
#[test]
fn spells_exiled_instead_of_the_graveyard() {
    let shock = instant("Shock", &[], json!([{"damage": {"amount": 2, "to": "each_opponent"}}]));
    let again = |effects: Json| {
        instant(
            "Again",
            &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
            effects,
        )
    };
    let now = again(json!([{"cast": {"what": {"target": 0}}}, {"exile_after": "last"}]));
    let later = again(json!([{"may_play": {"what": {"target": 0}, "exile_after": true}}]));
    for (again, now) in [(now, true), (later, false)] {
        let mut t = game(vec![shock.clone(), again]).hand(A, &["Shock", "Again"]).start();
        t.cast_and_resolve(A, "Shock", &[]);
        let card = Target::Object(t.game.player(A).graveyard[0]);
        t.cast(A, "Again", &[card]);
        if now {
            t.until(|t| t.asked() == "may_cast");
            let first = t.options()[0].clone();
            t.submit(first);
        } else {
            t.resolve_all();
            t.cast_by(A, "Shock", "");
        }
        t.resolve_all();
        assert_eq!(
            (t.life(B), t.in_exile("Shock"), t.in_graveyard(A, "Again")),
            (16, true, true)
        );
    }
}

/// Rule 614.1c: a permanent that enters with counters never was without them.
/// One that enters as a copy of something has them as well.
#[test]
fn entering_with_counters() {
    let mimic = with(
        creature("Mimic", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let back = |what: Json| {
        json!([
            {"mill": {"count": 1}},
            {"put_onto_battlefield": {"what": what, "tapped": true, "counters": [["+1/+1", 2], ["flying", 1]]}}
        ])
    };
    for (name, size) in [("Wisp", (2, 2)), ("Mimic", (4, 4))] {
        let from = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
        let cards = vec![
            creature("Wisp", 0, 0),
            creature("Bear", 2, 2),
            mimic.clone(),
            instant("Back", &[], back(from)),
        ];
        let mut t = game(cards)
            .field(B, &["Bear"])
            .on_top(A, &[name])
            .hand(A, &["Back"])
            .start();
        t.cast(A, "Back", &[]);
        t.until(|t| t.asked() == "choose_copy" || t.game.stack().is_empty());
        if name == "Mimic" {
            t.submit(Choice::Object(t.on_field("Bear")));
        }
        let new = *t.game.battlefield().last().unwrap();
        let now = t.game.characteristics(new).unwrap();
        assert_eq!(
            (now.pow(), now.tough(), now.has(&Keyword::Flying)),
            (size.0, size.1, true),
            "{name}"
        );
        assert!(t.game.object(new).unwrap().tapped);
    }
}

/// Rule 602.5: abilities that can't be activated, with and without mana abilities.
#[test]
fn abilities_that_cannot_be_activated() {
    let rod = |rule: &str| {
        card(
            "Rod",
            json!({"types": ["enchantment"], "abilities": [
                {"static": {"affects": {"type": "artifact"}, "gives": [{"rule": rule}]}}
            ]}),
        )
    };
    let engine = with(
        mana_rock("Engine", "{C}"),
        json!({"abilities": [
            {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}},
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
        ]}),
    );
    for (rule, mana) in [("cant_activate", false), ("cant_activate_but_mana", true)] {
        let mut t = game(vec![rod(rule), engine.clone()])
            .field(A, &["Rod", "Engine"])
            .start();
        t.give_priority(A);
        let id = t.on_field("Engine");
        let taps = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
        assert_eq!(t.options().iter().any(taps), mana);
        assert_eq!(t.activations("Engine"), vec![]);
    }
}

// ---- Taking counters away, dividing them, and who puts them ----

fn words(t: &Table) -> Vec<&str> {
    let word = |c: &Choice| match c {
        Choice::Word(w) => w.clone(),
        Choice::Done => "done".into(),
        _ => panic!("{c:?}"),
    };
    let all: Vec<String> = t.options().iter().map(word).collect();
    all.into_iter().map(|w| &*w.leak()).collect()
}
fn numbers(t: &Table) -> Vec<u32> {
    let number = |c: &Choice| match c {
        Choice::Number(n) => *n,
        _ => panic!("{c:?}"),
    };
    t.options().iter().map(number).collect()
}

/// The player picks the counters if the kind is open (rule 608.2d), and
/// "up to" allows fewer. Afterwards the rest of the spell knows how many.
#[test]
fn picking_counters() {
    let mix = instant(
        "Mix",
        &[a_creature()],
        json!([
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}},
            {"put_counters": {"on": {"target": 0}, "kind": "charge"}}
        ]),
    );
    let take = |name: &str, what: Json| {
        let mut fields = json!({"from": {"target": 0}});
        let more = what.as_object().unwrap().clone();
        fields.as_object_mut().unwrap().extend(more);
        let gain = json!({"gain_life": {"amount": "counters_removed"}});
        instant(name, &[a_creature()], json!([{ "remove_counters": fields }, gain]))
    };
    let clear = |name: &str, targets: &[Json], what: Json| {
        let effects = json!([{ "remove_all_counters": what }, {"gain_life": {"amount": "counters_removed"}}]);
        instant(name, targets, effects)
    };
    let mut t = game(vec![
        creature("Bear", 2, 2),
        mix,
        take("Two", json!({"count": 2})),
        take("Few", json!({"count": 2, "up_to": true})),
        take("Plus", json!({"count": 2, "kind": "+1/+1", "up_to": true})),
        clear("Clear", &[a_creature()], json!({"from": {"target": 0}})),
        clear(
            "Sweep",
            &[],
            json!({"from": {"each": {"type": "creature"}}, "kind": "+1/+1"}),
        ),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Mix", "Two", "Few", "Plus", "Mix", "Clear", "Sweep"])
    .start();
    let bear = t.target("Bear");
    let state = |t: &Table| {
        (
            counters_on(t, "Bear", "+1/+1"),
            counters_on(t, "Bear", "charge"),
            t.life(A),
        )
    };

    t.cast_and_resolve(A, "Mix", &[bear]);
    t.cast(A, "Two", &[bear]);
    t.resolve();
    assert_eq!(
        (t.asked(), words(&t)),
        ("choose_counters".into(), vec!["+1/+1", "charge"])
    );
    t.submit(Choice::Word("charge".into()));
    // Only one kind is left, and the number is fixed.
    assert_eq!(state(&t), (2, 0, 22));

    t.cast(A, "Few", &[bear]);
    t.resolve();
    assert_eq!(numbers(&t), [0, 1, 2]);
    t.submit(Choice::Number(1));
    assert_eq!(state(&t), (1, 0, 23));
    t.cast(A, "Plus", &[bear]);
    t.resolve();
    assert_eq!(numbers(&t), [0, 1], "not more than there are");
    t.submit(Choice::Number(0));
    assert_eq!(state(&t), (1, 0, 23));

    t.cast_and_resolve(A, "Mix", &[bear]);
    t.cast_and_resolve(A, "Sweep", &[]);
    assert_eq!(state(&t), (0, 1, 27));
    t.cast_and_resolve(A, "Clear", &[bear]);
    assert_eq!(state(&t), (0, 0, 28));
}

/// "Remove any number of storage counters", "remove two counters from among
/// creatures you control": costs with a choice (rules 118.3, 601.2b, 601.2h).
#[test]
fn counters_of_any_kind_as_a_cost() {
    let pays = |cost: Json, effects: Json| json!({"activated": {"cost": [cost], "do": {"effects": effects}}});
    let put = |on: &str, kind: &str, n: u32| json!({"put_counters": {"on": {"each": {"named": on}}, "kind": kind, "count": n}});
    let gain = json!([{"gain_life": {"amount": "counters_removed"}}]);
    let vault = with(
        creature("Vault", 1, 9),
        json!({"abilities": [
            pays(json!({"remove_counters": {"kind": "storage", "count": "x"}}), json!([{"add_mana": {"mana": ["{C}"], "times": "counters_removed"}}])),
            pays(json!({"remove_counters": {}}), gain.clone()),
            pays(json!({"remove_counters": {"count": 2, "from": {"type": "creature"}}}), gain.clone()),
            pays(json!({"remove_counters": {"kind": "charge", "count": {"counters_on": {"on": "this", "kind": "charge"}}}}), gain)
        ]}),
    );
    let fill = instant(
        "Fill",
        &[],
        json!([
            put("Vault", "storage", 3),
            put("Vault", "charge", 2),
            put("Bear", "charge", 1)
        ]),
    );
    let mut t = game(vec![vault, creature("Bear", 2, 2), fill])
        .field(A, &["Vault", "Bear"])
        .hand(A, &["Fill", "Fill"])
        .start();
    let use_it = |t: &mut Table, n: usize| {
        let object = t.on_field("Vault");
        t.submit(Choice::Activate { object, ability: n });
    };
    let vault = |t: &Table| (counters_on(t, "Vault", "storage"), counters_on(t, "Vault", "charge"));
    assert!(t
        .activations("Vault")
        .iter()
        .all(|c| !matches!(c, Choice::Activate { ability: 1 | 2, .. })));

    t.cast_and_resolve(A, "Fill", &[]);
    use_it(&mut t, 0);
    assert_eq!((t.asked(), numbers(&t)), ("choose_x".into(), vec![0, 1, 2, 3]));
    t.submit(Choice::Number(2));
    assert_eq!((vault(&t), t.game.player(A).mana.total()), ((1, 2), 2));

    use_it(&mut t, 1);
    assert_eq!(
        (t.asked(), words(&t)),
        ("choose_counters".into(), vec!["charge", "storage"])
    );
    t.submit(Choice::Word("storage".into()));
    t.resolve_all();
    assert_eq!((vault(&t), t.life(A)), ((0, 2), 21));

    // Now there are only charge counters, but on two creatures.
    use_it(&mut t, 2);
    assert_eq!(t.asked(), "pay_with");
    t.submit(Choice::Object(t.on_field("Bear")));
    t.submit(Choice::Object(t.on_field("Vault")));
    t.resolve_all();
    assert_eq!(
        (vault(&t), counters_on(&t, "Bear", "charge"), t.life(A)),
        ((0, 1), 0, 23)
    );

    t.cast_and_resolve(A, "Fill", &[]);
    use_it(&mut t, 3);
    t.resolve_all();
    assert_eq!((vault(&t), t.life(A)), ((3, 0), 26));
    use_it(&mut t, 2);
    assert_eq!(words(&t), ["charge", "storage"]);
    t.submit(Choice::Word("storage".into()));
    t.submit(Choice::Object(t.on_field("Vault")));
    assert_eq!(words(&t), ["charge", "storage"], "one of each is fine");
    t.submit(Choice::Word("charge".into()));
    t.submit(Choice::Object(t.on_field("Bear")));
    t.resolve_all();
    assert_eq!(
        (vault(&t), counters_on(&t, "Bear", "charge"), t.life(A)),
        ((2, 0), 0, 28)
    );
}

/// Moving counters of a kind that the player picks, or any number of them.
#[test]
fn moving_picked_counters() {
    let mix = instant(
        "Mix",
        &[a_creature()],
        json!([
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}},
            {"put_counters": {"on": {"target": 0}, "kind": "flying"}}
        ]),
    );
    let shift = |name: &str, fields: Json| {
        instant(
            name,
            &[a_creature(), a_creature()],
            json!([{ "move_counters": fields }]),
        )
    };
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        mix,
        shift("One", json!({"from": {"target": 0}, "to": {"target": 1}, "count": 1})),
        shift(
            "Any",
            json!({"from": {"target": 0}, "to": {"target": 1}, "kind": "+1/+1", "up_to": true}),
        ),
    ])
    .field(A, &["Bear", "Ox"])
    .hand(A, &["Mix", "One", "Any", "Any"])
    .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.cast_and_resolve(A, "Mix", &[bear]);
    t.cast(A, "One", &[bear, ox]);
    t.resolve();
    assert_eq!(words(&t), ["+1/+1", "flying"]);
    t.submit(Choice::Word("flying".into()));
    assert!(t.now("Ox").has(&Keyword::Flying) && !t.now("Bear").has(&Keyword::Flying));
    t.cast(A, "Any", &[bear, ox]);
    t.resolve();
    assert_eq!(numbers(&t), [0, 1, 2, 3]);
    t.submit(Choice::Number(2));
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((3, 3), (4, 6)));
    // Onto itself nothing moves (rule 122.5).
    t.cast_and_resolve(A, "Any", &[bear, bear]);
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rule 601.2d: counters divided among targets; 608.2b: the share of an
/// illegal target is lost.
#[test]
fn dividing_counters() {
    let mut share = instant(
        "Share",
        &[a_creature()],
        json!([{"counters_divided": {"targets": 0, "kind": "+1/+1"}}]),
    );
    let spec = share["spell"]["targets"][0].as_object_mut().unwrap();
    spec.extend(json!({"min": 1, "max": 3, "divide": 3}).as_object().unwrap().clone());
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        share,
        on_target("Bolt", "destroy"),
    ])
    .field(A, &["Bear", "Ox"])
    .hand(A, &["Share", "Share", "Bolt"])
    .start();
    let share = |t: &mut Table| {
        t.cast(A, "Share", &[t.target("Bear"), t.target("Ox")]);
        t.submit(Choice::Number(2));
        if t.asked() == "divide" {
            t.submit(Choice::Number(1));
        }
    };
    share(&mut t);
    t.resolve_all();
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((4, 4), (3, 5)));
    share(&mut t);
    t.cast_and_resolve(A, "Bolt", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!(t.pt("Ox"), (4, 6));
}

/// "When this dies, put its counters on target creature": as it last existed
/// (rule 608.2h).
#[test]
fn counters_of_something_that_left() {
    let heir = json!({"triggered": {"when": {"dies": "this"}, "do": {
        "targets": [{"what": a_creature()}], "effects": [{"put_counters_of": {"of": "this", "on": {"target": 0}}}]}}});
    let mix = instant(
        "Mix",
        &[a_creature()],
        json!([
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}},
            {"put_counters": {"on": {"target": 0}, "kind": "flying"}}
        ]),
    );
    let mut t = game(vec![
        with(creature("Giver", 1, 1), json!({"abilities": [heir]})),
        creature("Ox", 2, 4),
        mix,
        on_target("Bolt", "destroy"),
    ])
    .field(A, &["Giver", "Ox"])
    .hand(A, &["Mix", "Bolt"])
    .start();
    t.cast_and_resolve(A, "Mix", &[t.target("Giver")]);
    t.cast(A, "Bolt", &[t.target("Giver")]);
    t.resolve();
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(t.target("Ox")));
    }
    t.resolve_all();
    assert_eq!(t.pt("Ox"), (5, 7));
    assert!(t.now("Ox").has(&Keyword::Flying));
}

/// "Whenever you put one or more counters on a creature": once for each
/// creature, whoever controls it, but only for counters that you put (rules
/// 122.6, 603.2c). "The fourth counter" is passed only once, also by several
/// counters at a time.
#[test]
fn who_puts_counters() {
    let mine = json!({"gets_counters": {"what": {"type": "creature"}, "kind": "+1/+1", "by": "you"}});
    let mut glad = watcher("Glad", mine);
    glad["abilities"][0]["triggered"]["one_or_more"] = json!(true);
    let all = |name: &str, n: u32| {
        instant(
            name,
            &[],
            json!([{"put_counters": {"on": {"each": {"type": "creature"}}, "kind": "+1/+1", "count": n}}]),
        )
    };
    let grown = with(
        creature("Grown", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 2]]}}]}),
    );
    let mut t = game(vec![glad, all("All", 1), all("Many", 3), creature("Bear", 2, 2), grown])
        .field(A, &["Glad", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["All", "Grown"])
        .hand(B, &["All"])
        .start();
    t.cast_and_resolve(A, "All", &[]);
    assert_eq!(t.life(A), 22, "two creatures");
    t.cast_and_resolve(A, "Grown", &[]);
    assert_eq!(t.life(A), 23, "it enters with them");
    t.cast_and_resolve(B, "All", &[]);
    assert_eq!(t.life(A), 23);

    let grow = trigger(
        json!({"gets_counters": {"what": "this", "kind": "+1/+1", "reaches": 4}}),
        json!([{"gain_life": {"amount": 1}}]),
    );
    let full = with(creature("Full", 1, 1), json!({"abilities": [grow]}));
    let mut t = game(vec![full, all("All", 1), all("Many", 3)])
        .field(A, &["Full"])
        .hand(A, &["Many", "Many", "All"])
        .start();
    t.cast_and_resolve(A, "Many", &[]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Many", &[]);
    assert_eq!(t.life(A), 21, "from three to six");
    t.cast_and_resolve(A, "All", &[]);
    assert_eq!(t.life(A), 21);
}
