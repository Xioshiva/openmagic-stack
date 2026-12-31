//! The rarer costs of `odd_costs.rs` with older rules: one card for two costs, replacement
//! effects while a cost is paid (rule 118.11), stun counters, commanders, copies, and costs
//! that ask for a mana cost. Then spells that were cast at an odd time, X of a spell, and
//! lands that stay tapped.

use crate::commander::legend;
use crate::picking::choose;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const C: PlayerId = PlayerId(2);

fn does(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn any() -> Json {
    json!({"permanent": "any"})
}
fn gain(n: impl Into<Json>) -> Json {
    json!([{"gain_life": {"amount": n.into()}}])
}
fn dragon(name: &str) -> Json {
    with(creature(name, 4, 4), json!({"subtypes": ["Dragon"]}))
}
fn behold() -> Json {
    json!({"behold": {"what": {"subtype": "Dragon"}}})
}
/// An instant that gains 1 life for this additional cost.
fn chant(cost: Json) -> Json {
    with(does("Chant", &[], gain(1)), json!({"additional_costs": cost}))
}
/// An enchantment that gains 1 life for a cost.
fn shrine(cost: Json) -> Json {
    card(
        "Shrine",
        json!({"types": ["enchantment"], "abilities": [{"activated": {"cost": cost, "do": {"effects": gain(1)}}}]}),
    )
}
fn use_shrine(t: &mut Table) {
    let c = t.activations("Shrine")[0].clone();
    t.submit(c);
}
/// Starts to cast it.
fn start(t: &mut Table, p: PlayerId, name: &str) {
    let c = Choice::Cast(t.in_hand(p, name));
    t.submit(c);
}

// ---- Behold ----

/// Revealing leaves the card where it is, so the same card can be discarded for another cost,
/// and a permanent can be sacrificed (rules 601.2h and 701.4a).
#[test]
fn one_card_for_two_costs() {
    let discard = json!({"discard": {}});
    let sacrifice = json!({"sacrifice": {"what": {"type": "creature"}}});
    for (other, hand, field) in [
        (discard, &["Chant", "Ryu"][..], &[][..]),
        (sacrifice, &["Chant"], &["Ryu"]),
    ] {
        for costs in [json!([behold(), other]), json!([other, behold()])] {
            let mut t = game(vec![chant(costs), dragon("Ryu")])
                .field(A, field)
                .hand(A, hand)
                .start();
            assert!(t.castable("Chant"));
            start(&mut t, A, "Chant");
            t.whatever();
            t.resolve_all();
            assert_eq!((t.life(A), t.in_graveyard(A, "Ryu")), (21, true));
        }
    }
}

/// A Dragon spell that beholds a Dragon can't show itself: it is on the stack (rule 601.2a).
#[test]
fn not_itself() {
    let ryu = with(dragon("Ryu"), json!({"additional_costs": [behold()]}));
    let t = game(vec![ryu.clone()]).hand(A, &["Ryu"]).start();
    assert!(!t.castable("Ryu"));
    let mut t = game(vec![ryu]).hand(A, &["Ryu", "Ryu"]).start();
    start(&mut t, A, "Ryu");
    t.whatever();
    t.resolve_all();
    assert_eq!((t.all_on_field("Ryu").len(), t.hand_size(A)), (1, 1));
}

/// Two of them have to be two: one from the hand and one from the battlefield will do.
#[test]
fn two_different_ones() {
    let two = json!([{"behold": {"what": {"subtype": "Dragon"}, "count": 2}}]);
    let cards = || vec![chant(two.clone()), dragon("Ryu"), dragon("Wyrm")];
    let t = game(cards()).field(A, &["Wyrm"]).hand(A, &["Chant"]).start();
    assert!(!t.castable("Chant"));
    let mut t = game(cards()).field(A, &["Wyrm"]).hand(A, &["Chant", "Ryu"]).start();
    start(&mut t, A, "Chant");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// "If a Dragon was beheld" is about the time when it was: afterwards the card can be gone
/// (rule 701.4b), and a copy of the spell knows it too (rule 707.10).
#[test]
fn it_was_beheld() {
    let n = json!({"if": {"is": {"paid": "behold"}, "then": 5, "else": 1}});
    let roar = with(
        does("Roar", &[], gain(n)),
        json!({"optional_costs": [{"name": "behold", "cost": [behold()]}]}),
    );
    let forget = does("Forget", &[], json!([{"discard": {"count": 1}}]));
    let echo = does(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![roar, forget, echo, dragon("Ryu")])
        .hand(A, &["Roar", "Roar", "Forget", "Echo", "Ryu"])
        .start();
    start(&mut t, A, "Roar");
    t.yes();
    t.whatever();
    let roar = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Forget", &[]);
    t.resolve();
    choose(&mut t, "Ryu");
    assert!(t.in_graveyard(A, "Ryu"));
    t.cast(A, "Echo", &[roar]);
    t.resolve();
    t.resolve_all();
    assert_eq!(t.life(A), 30);
    start(&mut t, A, "Roar");
    assert!(t.has_priority(), "there is no Dragon to behold");
    t.resolve_all();
    assert_eq!(t.life(A), 31);
}

// ---- Something else happens while a cost is paid ----

/// The card stays in exile because of a replacement effect. The cost is paid all the same
/// (rule 118.11), and the card can be used again.
#[test]
fn processed_into_exile() {
    let what = json!({"put": {"what": {"owner": "opponent"}, "from": "exile", "to": "graveyard", "anyones": true}});
    let lock = card(
        "Lock",
        json!({"types": ["enchantment"], "abilities": [{"instead_of_graveyard": {"what": "any", "to": "exile"}}]}),
    );
    let banish = does("Banish", &[any()], json!([{"exile": {"target": 0}}]));
    let mut t = game(vec![shrine(json!([what])), lock, banish, creature("Bear", 2, 2)])
        .field(A, &["Shrine", "Lock"])
        .field(B, &["Bear"])
        .hand(A, &["Banish"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Banish", &[bear]);
    for n in 1..=2 {
        use_shrine(&mut t);
        t.whatever();
        t.resolve_all();
        assert_eq!((t.life(A), t.in_exile("Bear")), (20 + n, true));
    }
}

/// Two cards can be from different opponents, and each goes to its owner's graveyard. A card
/// that was exiled "until this leaves" doesn't come back once it went elsewhere.
#[test]
fn processed_from_two_opponents() {
    let what = json!({"put": {"what": {"owner": "opponent"}, "count": 2, "from": "exile", "to": "graveyard", "anyones": true}});
    let jailer = |name: &str| {
        with(
            creature(name, 1, 1),
            json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": {
                "targets": [{"what": a_creature()}], "effects": [{"exile_until_leaves": {"target": 0}}]}}}]}),
        )
    };
    let kill = does("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![
        shrine(json!([what])),
        jailer("Warden"),
        jailer("Keeper"),
        kill,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
    ])
    .players(3)
    .field(A, &["Shrine"])
    .field(B, &["Bear"])
    .field(C, &["Wolf"])
    .hand(A, &["Warden", "Keeper", "Kill"])
    .start();
    for (it, victim) in [("Warden", "Bear"), ("Keeper", "Wolf")] {
        t.cast(A, it, &[]);
        assert!(t.activations("Shrine").is_empty());
        t.resolve();
        let victim = Choice::Target(t.target(victim));
        t.submit(victim);
        t.resolve_all();
    }
    use_shrine(&mut t);
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(B, "Bear") && t.in_graveyard(C, "Wolf"));
    let warden = t.target("Warden");
    t.cast_and_resolve(A, "Kill", &[warden]);
    assert!(t.in_graveyard(B, "Bear") && !t.lives("Bear"));
}

/// Untapping one with a stun counter only takes the counter away (rule 122.1d), and that is
/// enough for the cost (rule 118.11).
#[test]
fn a_stunned_one() {
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    let cost = json!([{"untap_others": {"what": mine}}]);
    let stun = does(
        "Stun",
        &[any()],
        json!([{"tap": {"target": 0}}, {"put_counters": {"on": {"target": 0}, "kind": "stun"}}]),
    );
    let mut t = game(vec![shrine(cost), stun, creature("Bear", 2, 2)])
        .field(A, &["Shrine", "Bear"])
        .hand(A, &["Stun"])
        .start();
    assert!(t.activations("Shrine").is_empty());
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Stun", &[bear]);
    for tapped in [true, false] {
        use_shrine(&mut t);
        t.whatever();
        assert_eq!(t.object("Bear").tapped, tapped);
        assert!(t.object("Bear").counters.values().all(|n| *n == 0));
        t.resolve_all();
    }
    assert_eq!(t.life(A), 22);
    assert!(t.activations("Shrine").is_empty());
}

/// "You may both tap it for mana and untap it to pay the cost" (ruling on Halo Fountain).
#[test]
fn tapped_for_mana_and_untapped() {
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    let cost = json!([{"mana": "{G}"}, {"untap_others": {"what": mine}}]);
    let elf = with(
        creature("Elf", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let mut t = game(vec![shrine(cost), elf]).field(A, &["Shrine", "Elf"]).start();
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { .. });
    for n in 1..=3 {
        let c = t.options().iter().find(tap).unwrap().clone();
        t.submit(c);
        use_shrine(&mut t);
        t.whatever();
        assert!(!t.object("Elf").tapped);
        t.resolve_all();
        assert_eq!(t.life(A), 20 + n);
    }
}

/// A commander that would go to the bottom of the library can go to the command zone instead
/// (rule 903.9b). The cost is paid.
#[test]
#[ignore = "engine: nobody is asked, it goes to the library"]
fn a_commander_goes_home_instead() {
    let back = json!({"activated": {"cost": ["this_to_bottom"], "from": "graveyard", "do": {"effects": gain(1)}}});
    let boss = with(legend("Boss", 2, 2), json!({"abilities": [back]}));
    let kill = does("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![boss, kill])
        .commanders(A, &["Boss"])
        .hand(A, &["Kill"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    let boss = t.target("Boss");
    t.cast(A, "Kill", &[boss]);
    t.resolve();
    // It stays in the graveyard for now.
    while !t.has_priority() {
        t.no();
    }
    let id = t
        .game
        .player(A)
        .graveyard
        .iter()
        .copied()
        .find(|id| t.game.name(*id) == "Boss")
        .unwrap();
    let c = t.activations_of(id)[0].clone();
    t.submit(c);
    while !t.has_priority() {
        t.yes();
    }
    assert!(t.in_command(A, "Boss").is_some());
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// The same for one that is returned to the hand to pay for something, as with ninjutsu.
#[test]
#[ignore = "engine: nobody is asked, it goes to the hand"]
fn a_commander_returned_as_a_cost() {
    let cost = json!([{"return": {"what": {"type": "creature"}}}]);
    let mut t = game(vec![shrine(cost), legend("Boss", 2, 2)])
        .commanders(A, &["Boss"])
        .field(A, &["Shrine"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    use_shrine(&mut t);
    while !t.has_priority() {
        t.whatever();
    }
    assert!(t.in_command(A, "Boss").is_some() && !t.holds(A, "Boss"));
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// "Unattach this Equipment: ..." only works while it is attached (rule 118.3).
#[test]
fn unattaching_itself() {
    let throw = json!({"activated": {"cost": [{"unattach": {"what": "this"}}], "do": {"effects": gain(1)}}});
    let knife = card(
        "Knife",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}], "abilities": [throw]}),
    );
    let mut t = game(vec![knife, creature("Bear", 2, 2)])
        .field(A, &["Knife", "Knife", "Bear"])
        .start();
    let knives = t.all_on_field("Knife");
    let equip = |t: &mut Table, id| {
        assert_eq!(t.activations_of(id).len(), 1);
        let c = t.activations_of(id)[0].clone();
        let bear = Choice::Target(t.target("Bear"));
        t.submit(c);
        t.submit(bear);
        t.resolve_all();
        assert_eq!(t.activations_of(id).len(), 2);
    };
    equip(&mut t, knives[0]);
    equip(&mut t, knives[1]);
    let is = |id| t.game.object(id).unwrap().attached_to.is_some();
    assert!(is(knives[0]) && is(knives[1]));
    let c = t.activations_of(knives[0])[0].clone();
    t.submit(c);
    assert!(t.options().len() == 1 || t.has_priority(), "{:?}", t.kind());
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let is = |id| t.game.object(id).unwrap().attached_to.is_some();
    assert!(!is(knives[0]) && is(knives[1]), "only this one");
}

// ---- "Unless you pay its mana cost" ----

/// Every creature has "at the beginning of your upkeep, sacrifice this unless you pay its
/// mana cost".
fn flux() -> Json {
    let upkeep = json!({"triggered": {"when": {"step_begins": {"step": "upkeep"}}, "do": {"effects": [
        {"pay": {"cost": [{"its_mana": {}}], "else": [{"sacrifice_objects": "this"}]}}]}}});
    card(
        "Flux",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"type": "creature"}, "gives": [{"add_ability": upkeep}]}}]}),
    )
}
fn mage() -> Json {
    with(creature("Mage", 3, 3), json!({"cost": "{G}{G}"}))
}

/// A mana cost of {0} can be paid, but a land has none, which can't (rules 118.5 and 118.6).
#[test]
fn its_mana_cost() {
    let grove = card(
        "Grove",
        json!({"cost": null, "types": ["land", "creature"], "power": 1, "toughness": 1}),
    );
    let cards = vec![flux(), mage(), creature("Bear", 2, 2), grove, mana_rock("Rock", "{G}")];
    // Who, how many rocks, and whether it can be paid.
    for (name, n, pays) in [
        ("Mage", 2, true),
        ("Mage", 1, false),
        ("Bear", 0, true),
        ("Grove", 9, false),
    ] {
        let mut t = game(cards.clone())
            .field(A, &[&["Flux", name][..], &vec!["Rock"; n]].concat())
            .start();
        t.go_to_turn(3, Step::Upkeep);
        t.resolve();
        assert_eq!(!t.has_priority(), pays, "{name} {n}");
        t.whatever();
        assert_eq!(t.lives(name), pays);
    }
}

/// A copy has the mana cost of what it copies, not the one of its own card (rule 707.2).
#[test]
#[ignore = "engine: asks for the cost of the card that became a copy"]
fn the_mana_cost_of_a_copy() {
    let clone = with(
        creature("Clone", 0, 0),
        json!({"cost": "{G}", "abilities": [{"enters_as_copy": {"named": "Mage"}}]}),
    );
    let mut t = game(vec![flux(), mage(), clone, mana_rock("Rock", "{G}")])
        .field(A, &["Flux", "Mage", "Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Clone"])
        .start();
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.whatever();
    assert_eq!(t.all_on_field("Mage").len(), 2);
    t.go_to_turn(3, Step::Upkeep);
    let mut asked = vec![];
    while !t.game.stack().is_empty() || !t.has_priority() {
        if t.has_priority() {
            t.resolve();
            continue;
        }
        if let DecisionKind::MayPay { cost, .. } = t.kind() {
            asked.push(cost.clone());
        }
        t.submit(t.options()[0].clone());
    }
    assert_eq!(asked, ["{G}{G}", "{G}{G}"]);
    assert_eq!(t.all_on_field("Mage").len(), 2);
}

/// A face-down creature has no mana cost, so it can only be sacrificed (rule 708.2a).
#[test]
#[ignore = "engine: asks for the cost of the card, which tells everybody what it is"]
fn face_down_without_a_mana_cost() {
    let lurker = with(
        creature("Lurker", 4, 4),
        json!({"cost": "{1}", "keywords": [{"morph": "{0}"}]}),
    );
    let mut t = game(vec![flux(), lurker, mana_rock("Rock", "{G}")])
        .field(A, &["Flux", "Rock", "Rock", "Rock"])
        .hand(A, &["Lurker"])
        .start();
    let down = t.ways("Lurker").into_iter().find(|(_, by)| !by.is_empty()).unwrap().1;
    t.cast_by(A, "Lurker", &down);
    t.resolve_all();
    assert_eq!(t.game.battlefield().len(), 5);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert!(t.has_priority(), "nothing can be paid: {:?}", t.kind());
    assert!(t.in_graveyard(A, "Lurker"));
}

// ---- When it was cast ----

/// Gains 5 life if it was cast when a sorcery couldn't have been, otherwise 1.
fn quick() -> Json {
    does(
        "Quick",
        &[],
        gain(json!({"if": {"is": "cast_off_time", "then": 5, "else": 1}})),
    )
}

/// Rule 307.1 and 307.5: with something on the stack, in another step, on the turn of
/// somebody else, or while something resolves.
#[test]
fn cast_at_an_odd_time() {
    let blank = does("Blank", &[], json!([]));
    let free = does(
        "Free",
        &[],
        json!([{"cast": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"named": "Quick"}}}}}]),
    );
    let table = || {
        game(vec![quick(), blank.clone(), free.clone()])
            .hand(A, &["Quick", "Blank", "Free"])
            .hand(B, &["Quick"])
            .start()
    };
    let mut t = table();
    t.cast_and_resolve(A, "Quick", &[]);
    assert_eq!(t.life(A), 21);
    let mut t = table();
    t.cast(A, "Blank", &[]);
    t.cast_and_resolve(A, "Quick", &[]);
    assert_eq!(t.life(A), 25);
    let mut t = table();
    t.cast_and_resolve(B, "Quick", &[]);
    assert_eq!(t.life(B), 25);
    let mut t = table();
    t.go_to_turn(1, Step::End);
    t.cast_and_resolve(A, "Quick", &[]);
    assert_eq!(t.life(A), 25);
    let mut t = table();
    t.cast(A, "Free", &[]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 25, "it was cast while another spell resolved");
}

/// A copy wasn't cast at all, so not at an odd time either (rule 707.10; the rulings on
/// addendum say the same).
#[test]
#[ignore = "engine: the copy counts as cast at that time"]
fn a_copy_was_not_cast() {
    let echo = does(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![quick(), echo]).hand(A, &["Echo"]).hand(B, &["Quick"]).start();
    t.cast(B, "Quick", &[]);
    let quick = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[quick]);
    t.resolve();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 25));
}

// ---- X of a spell ----

/// "Whenever you cast a spell, you gain life equal to X": the X that was chosen, 0 without
/// one or if it is free, and a copy has the same (rules 107.3, 107.3b, 707.10).
#[test]
fn x_of_a_spell() {
    let eye = card(
        "Eye",
        json!({"types": ["enchantment"], "abilities": [{"triggered": {"when": {"casts_spell": {}}, "do": {
            "effects": gain(json!({"x_of": "that"}))}}}]}),
    );
    let blast = with(
        does(
            "Blast",
            &[],
            json!([{"damage": {"amount": "x", "to": "each_opponent"}}]),
        ),
        json!({"cost": "{X}{G}"}),
    );
    let free = does(
        "Free",
        &[],
        json!([{"cast": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"named": "Blast"}}}}}]),
    );
    let no = does("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![eye, blast, free, no, mana_rock("Rock", "{G}")])
        .field(A, &["Eye", "Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Blast", "Blast", "Free"])
        .hand(B, &["No"])
        .start();
    start(&mut t, A, "Blast");
    t.submit(Choice::Number(3));
    t.whatever();
    // Countered before the ability resolves, which still knows it (rule 608.2h).
    let blast = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[blast]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 20));
    t.cast(A, "Free", &[]);
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 20));
}

// ---- What doesn't untap ----

/// "Lands you control don't untap during your next untap step": whatever is there then, and
/// used twice in one turn it is still only that one untap step.
#[test]
fn lands_that_stay_tapped() {
    let keep = does(
        "Keep",
        &[],
        json!([{"keep_tapped": {"who": "you", "what": {"type": "land"}}}]),
    );
    let tap = does("Tap", &[], json!([{"tap": {"each": "any"}}]));
    let field = card("Field", json!({"types": ["land"]}));
    let mut t = game(vec![keep, tap, field, creature("Bear", 2, 2)])
        .field(A, &["Field", "Bear"])
        .field(B, &["Field"])
        .hand(A, &["Keep", "Keep", "Tap", "Tap", "Field"])
        .start();
    t.cast_and_resolve(A, "Keep", &[]);
    t.cast_and_resolve(A, "Keep", &[]);
    let land = Choice::PlayLand(t.in_hand(A, "Field"));
    t.submit(land);
    t.cast_and_resolve(A, "Tap", &[]);
    let tapped = |t: &Table, p| {
        let all = t.all_on_field("Field").into_iter();
        let mine = all.filter(|id| t.game.controller(*id) == Some(p));
        mine.filter(|id| t.game.object(*id).unwrap().tapped).count()
    };
    assert_eq!((tapped(&t, A), tapped(&t, B)), (2, 1));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((tapped(&t, A), tapped(&t, B)), (2, 0));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((tapped(&t, A), t.object("Bear").tapped), (2, false));
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!(tapped(&t, A), 0);
}

/// A skipped untap step isn't the next one: it waits (rule 614.10a).
#[test]
fn a_skipped_untap_step() {
    let keep = does(
        "Keep",
        &[],
        json!([{"keep_tapped": {"who": "you", "what": {"type": "land"}}}]),
    );
    let tap = does("Tap", &[], json!([{"tap": {"each": "any"}}]));
    let skip = does("Skip", &[], json!([{"skip_step": {"who": "you", "step": "untap"}}]));
    let field = card("Field", json!({"types": ["land"]}));
    let mut t = game(vec![keep, tap, skip, field])
        .field(A, &["Field"])
        .hand(A, &["Keep", "Tap", "Skip"])
        .start();
    for name in ["Keep", "Tap", "Skip"] {
        t.cast_and_resolve(A, name, &[]);
    }
    for (turn, tapped) in [(3, true), (5, true), (7, false)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!(t.object("Field").tapped, tapped, "{turn}");
    }
}
