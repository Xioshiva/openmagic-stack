//! Attacks and blocks that somebody else decides, more loyalty abilities than
//! usual, and creatures that say as they enter what they are.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// "You choose which creatures attack this turn. You choose which creatures block this turn
/// and how those creatures block."
fn warcraft() -> Json {
    let rules = json!(["attacks_chosen_by_you", "blocks_chosen_by_you"]);
    let effect = json!([{"rules_for": {"who": "each_player", "rules": rules, "until": "end_of_turn"}}]);
    instant("Warcraft", &[], effect)
}
fn attackers(t: &Table) -> Vec<(ObjectId, Target)> {
    let attack = |c: &Choice| match c {
        Choice::Attack { attacker, defender } => Some((*attacker, *defender)),
        _ => None,
    };
    t.options().iter().filter_map(attack).collect()
}

#[test]
fn the_other_player_attacks_and_blocks() {
    let cards = vec![
        warcraft(),
        creature("Elf", 1, 1),
        creature("Ogre", 3, 3),
        creature("Wall", 0, 4),
    ];
    let mut t = game(cards)
        .field(A, &["Elf", "Ogre"])
        .field(B, &["Wall"])
        .hand(B, &["Warcraft"])
        .start();
    t.cast(B, "Warcraft", &[]);
    t.resolve_all();
    t.go_to_attackers();
    assert_eq!((t.asked_player(), t.player_to_act()), (B, A));
    assert!(t.options().contains(&Choice::Done), "nothing has to attack");
    let (elf, ogre) = (t.on_field("Elf"), t.on_field("Ogre"));
    let defender = Target::Player(B);
    assert_eq!(attackers(&t), [(elf, defender), (ogre, defender)]);
    t.submit(Choice::Attack {
        attacker: elf,
        defender,
    });
    t.submit(Choice::Done);
    t.go_to_blockers();
    assert_eq!((t.asked_player(), t.player_to_act()), (B, B));
    let blocker = t.on_field("Wall");
    t.submit(Choice::Block { blocker, attacker: elf });
    t.go_to_turn(3, Step::PrecombatMain);
    t.go_to_attackers();
    assert_eq!(t.asked_player(), A, "it was only for that turn");
}

/// The attacking player still says whom these creatures attack, and they don't have to pay
/// for an attack that they did not choose.
#[test]
fn whom_they_attack_is_up_to_the_attacker() {
    let toll = card(
        "Toll",
        json!({"types": ["enchantment"], "abilities": [{"attack_cost": {"cost": "{1}"}}]}),
    );
    let cards = || {
        vec![
            warcraft(),
            toll.clone(),
            creature("Elf", 1, 1),
            creature("Ogre", 3, 3),
            mana_rock("Rock", "{C}{C}{C}"),
        ]
    };
    let mut t = game(cards())
        .players(3)
        .field(A, &["Elf", "Ogre", "Rock"])
        .hand(B, &["Warcraft"])
        .start();
    t.cast(B, "Warcraft", &[]);
    t.resolve_all();
    t.go_to_attackers();
    let (elf, ogre) = (t.on_field("Elf"), t.on_field("Ogre"));
    let to = |p: PlayerId, attacker: ObjectId| Choice::Attack {
        attacker,
        defender: Target::Player(p),
    };
    let ids = |t: &Table| Vec::from_iter(attackers(t).iter().map(|a| a.0));
    assert_eq!((t.asked_player(), ids(&t)), (B, vec![elf, ogre]));
    t.submit(to(B, ogre));
    assert_eq!(
        (t.asked_player(), ids(&t)),
        (B, vec![elf]),
        "first all of them are chosen"
    );
    t.submit(to(B, elf));
    assert_eq!((t.asked_player(), ids(&t)), (A, vec![ogre; 2]));
    t.submit(to(C, ogre));
    assert_eq!((t.asked_player(), ids(&t)), (A, vec![elf; 2]));
    t.submit(to(B, elf));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(B), t.life(C)), (19, 17));

    let mut t = game(cards())
        .field(A, &["Elf", "Ogre", "Rock"])
        .field(B, &["Toll"])
        .hand(B, &["Warcraft"])
        .start();
    t.cast(B, "Warcraft", &[]);
    t.resolve_all();
    t.until(|t| t.game.step() >= Step::DeclareAttackers);
    assert_ne!(
        *t.kind(),
        DecisionKind::DeclareAttackers,
        "each of them would cost something"
    );
}

/// The latest of these effects counts, and the creatures still have to do what they must.
#[test]
fn the_last_one_who_said_so() {
    let must = json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "must_attack"}]}}]});
    let mut t = game(vec![warcraft(), with(creature("Ogre", 3, 3), must)])
        .field(A, &["Ogre"])
        .hand(A, &["Warcraft"])
        .hand(B, &["Warcraft"])
        .start();
    t.cast(A, "Warcraft", &[]);
    t.resolve_all();
    t.cast(B, "Warcraft", &[]);
    t.resolve_all();
    t.go_to_attackers();
    assert_eq!(t.asked_player(), B);
    assert!(!t.options().contains(&Choice::Done), "it attacks if able");
}

fn ann() -> Json {
    let ability = |cost: Json, life: i32| json!({"activated": {"cost": [cost], "do": {"effects": [{"gain_life": {"amount": life}}]}}});
    card(
        "Ann",
        json!({"types": ["planeswalker"], "loyalty": 3, "abilities": [
            ability(json!({"loyalty": 1}), 1), ability(json!({"loyalty": -4}), 10), ability(json!("loyalty_minus_x"), 100)]}),
    )
}
fn loyalty(t: &Table) -> u32 {
    t.object("Ann").counters["loyalty"]
}

/// "For each planeswalker you control, you may activate one of its loyalty abilities once this
/// turn": each time one more, only this turn, and also for one that comes later.
#[test]
fn more_often_this_turn() {
    let more =
        |n: u32| json!([{"modify": {"what": {"each": {"type": "planeswalker"}}, "gives": [{"more_loyalty": n}]}}]);
    let (veil, two) = (more(1), more(2));
    let mut t = game(vec![ann(), instant("Veil", &[], veil), instant("Two", &[], two)])
        .field(A, &["Ann"])
        .hand(A, &["Veil", "Veil", "Two"])
        .start();
    let use_it = |t: &mut Table| {
        let c = t.activations("Ann")[0].clone();
        t.submit(c);
        t.resolve_all();
    };
    use_it(&mut t);
    assert!(t.activations("Ann").is_empty());
    for (name, times) in [("Veil", 1), ("Two", 2)] {
        t.cast_and_resolve(A, name, &[]);
        for _ in 0..times {
            use_it(&mut t);
        }
        assert!(t.activations("Ann").is_empty(), "{name}");
    }
    t.cast_and_resolve(A, "Veil", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    use_it(&mut t);
    assert!(t.activations("Ann").is_empty(), "that was for the other turn");

    let mut t = game(vec![ann(), instant("Veil", &[], more(1))])
        .hand(A, &["Veil", "Ann"])
        .start();
    t.cast_and_resolve(A, "Veil", &[]);
    t.cast_and_resolve(A, "Ann", &[]);
    use_it(&mut t);
    use_it(&mut t);
    assert!(t.activations("Ann").is_empty());
}

/// "Planeswalkers' loyalty abilities you activate cost an additional [+1] to activate", so
/// [-4] is [-3] and [-X] can take one more.
#[test]
fn one_more_loyalty() {
    let carth = with(
        creature("Carth", 3, 5),
        json!({"abilities": [{"change_cost": {"abilities": {"type": "planeswalker"}, "called": "loyalty", "plus": [{"loyalty": 1}]}}]}),
    );
    let table = |field: &[&str]| game(vec![ann(), carth.clone()]).field(A, field).start();
    let t = table(&["Ann"]);
    assert_eq!(t.activations("Ann").len(), 2, "four are too many");
    for (i, left) in [(0, 5), (1, 0)] {
        let mut t = table(&["Ann", "Carth"]);
        let c = t.activations("Ann")[i].clone();
        t.submit(c);
        let now = if t.lives("Ann") { loyalty(&t) } else { 0 };
        assert_eq!(now, left, "{i}");
    }
    let mut t = table(&["Ann", "Carth"]);
    let c = t.activations("Ann")[2].clone();
    t.submit(c);
    let most = t
        .options()
        .iter()
        .filter_map(|c| if let Choice::Number(n) = c { Some(*n) } else { None })
        .max();
    assert_eq!(most, Some(4));
    t.submit(Choice::Number(2));
    assert_eq!(loyalty(&t), 2);
}

/// "Players can't activate planeswalkers' loyalty abilities", and all abilities except those.
#[test]
fn no_loyalty_abilities() {
    let rock = |name: &str, rule: Json| {
        card(
            name,
            json!({"types": ["artifact"], "abilities": [{"rules_for": {"who": "each_player", "rules": [{"cant_activate": rule}]}}]}),
        )
    };
    let elf = with(
        creature("Elf", 1, 1),
        json!({"abilities": [{"activated": {"cost": [], "do": {"effects": [{"draw": {}}]}}}]}),
    );
    let sun = rock("Sun", json!({"called": "loyalty"}));
    let splendor = rock("Splendor", json!({"except_called": "loyalty"}));
    for (name, ann_can, elf_can) in [("Sun", 0, 1), ("Splendor", 2, 0)] {
        let cards = vec![ann(), elf.clone(), sun.clone(), splendor.clone()];
        let t = game(cards).field(A, &["Ann", "Elf", name]).start();
        assert_eq!(
            (t.activations("Ann").len(), t.activations("Elf").len()),
            (ann_can, elf_can),
            "{name}"
        );
    }
}

/// "As this creature enters, it becomes your choice of a 3/3 creature or a 2/2 creature with
/// flying." Copies have what was chosen, and one that enters as a copy can choose again.
#[test]
fn what_it_becomes_as_it_enters() {
    let set = |p: i32, t: i32, more: Json| {
        let mut all = vec![json!({"set_pt": [p, t]})];
        all.extend(more.as_array().unwrap().iter().cloned());
        json!({"set_copiable": all})
    };
    let is = |word: &str| json!({"chose": word});
    let clay = with(
        creature("Clay", 0, 0),
        json!({"abilities": [{"as_enters": [
            {"choose": {"what": {"word": ["big", "flying"]}}},
            {"if": {"is": is("big"), "then": [set(3, 3, json!([]))]}},
            {"if": {"is": is("flying"), "then": [set(2, 2, json!([{"add_keyword": "flying"}]))]}}
        ]}]}),
    );
    let shape = instant(
        "Shape",
        &[a_creature()],
        json!([{"become_copy": {"what": {"each": {"named": "Elf"}}, "of": {"target": 0}}}]),
    );
    let clone = with(
        creature("Clone", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let mut t = game(vec![clay, shape, clone, creature("Elf", 1, 1)])
        .field(B, &["Elf"])
        .hand(A, &["Clay", "Shape", "Clone"])
        .start();
    t.cast(A, "Clay", &[]);
    t.resolve();
    t.submit(Choice::Word("flying".into()));
    let flies = |t: &Table, id: ObjectId| t.game.characteristics(id).unwrap().has(&Keyword::Flying);
    let first = t.on_field("Clay");
    assert_eq!((t.pt("Clay"), flies(&t, first)), ((2, 2), true));
    let elf = t.on_field("Elf");
    t.cast_and_resolve(A, "Shape", &[Target::Object(first)]);
    let c = t.game.characteristics(elf).unwrap();
    assert_eq!(
        (c.power, c.toughness, flies(&t, elf)),
        (Some(2), Some(2), true),
        "without choosing"
    );
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(first));
    t.submit(Choice::Word("big".into()));
    let new = t.all_on_field("Clay").into_iter().max().unwrap();
    let c = t.game.characteristics(new).unwrap();
    assert_eq!(
        (c.power, c.toughness, flies(&t, new)),
        (Some(3), Some(3), true),
        "it copied the flying one"
    );
}

/// "{6}, Roll a d8: Monstrosity X, where X is the result."
#[test]
fn a_roll_as_a_cost() {
    let cost = json!([{"do": [{"roll_dice": {"sides": 8}}]}]);
    let golem = with(
        creature("Golem", 4, 4),
        json!({"abilities": [
            {"activated": {"cost": cost, "do": {"effects": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": "rolled"}}]}}},
            {"triggered": {"when": {"rolls_dice": {}}, "do": {"effects": [{"gain_life": {"amount": "that_much"}}]}}}
        ]}),
    );
    let mut t = game(vec![golem]).field(A, &["Golem"]).start();
    let c = t.activations("Golem")[0].clone();
    t.submit(c);
    assert_eq!(
        (t.game.stack().len(), t.pt("Golem")),
        (2, (4, 4)),
        "it was rolled already"
    );
    t.resolve_all();
    let n = t.life(A) - 20;
    assert!((1..=8).contains(&n));
    assert_eq!(t.pt("Golem"), (4 + n, 4 + n));
}

/// "Until your next turn, creatures your opponents control enter tapped."
#[test]
fn entering_tapped_for_a_while() {
    let what = json!({"each": {"all": [{"type": "creature"}, {"controller": "opponent"}]}});
    let cold =
        json!([{"modify": {"what": what, "gives": [{"enters_with": {"tapped": true}}], "until": "your_next_turn"}}]);
    let flash = |n: &str| keywords(creature(n, 1, 1), &["flash"]);
    let mut t = game(vec![instant("Cold", &[], cold), flash("Elf"), flash("Ogre")])
        .hand(A, &["Cold", "Ogre"])
        .hand(B, &["Elf", "Elf"])
        .start();
    t.cast_and_resolve(A, "Cold", &[]);
    t.cast_and_resolve(A, "Ogre", &[]);
    t.cast_and_resolve(B, "Elf", &[]);
    assert!(t.object("Elf").tapped && !t.object("Ogre").tapped);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(B, "Elf", &[]);
    let last = t.all_on_field("Elf").into_iter().max().unwrap();
    assert!(!t.game.object(last).unwrap().tapped);
}
