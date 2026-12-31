//! Attractions: their own deck, the die that decides which ones are visited, and
//! where the cards go (rules 701.51, 701.52, 702.159, 718).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn attraction(name: &str, lights: Json, abilities: Json) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "subtypes": ["Attraction"], "cost": null, "colors": [],
            "lights": lights, "abilities": abilities}),
    )
}
fn visits(what: Json) -> Json {
    json!({"does": {"who": "you", "word": "visits an Attraction", "what": what}})
}
/// "Visit: you gain this much life."
fn pays(name: &str, lights: Json, life: i32) -> Json {
    let gain = json!([{"gain_life": {"amount": life}}]);
    attraction(name, lights, json!([trigger(visits(json!("this")), gain)]))
}
fn all_lit() -> Json {
    json!([[1, 2, 3, 4, 5, 6]])
}
fn open(n: u32) -> Json {
    instant("Open", &[], json!([{"open_attraction": {"count": n}}]))
}
fn roll() -> Json {
    instant("Roll", &[], json!([{"roll_dice": {"sides": 6, "visit": true}}]))
}
/// These games start at the beginning of A's main phase, so what is on the table
/// has just been visited.
fn table(more: Vec<Json>) -> Setup {
    let mut cards = vec![
        pays("Booth", all_lit(), 1),
        pays("Stall", json!([[1, 2, 3], [4, 5, 6]]), 100),
        attraction("Ruin", json!([[1]]), json!([])),
        creature("Bear", 2, 2),
        roll(),
    ];
    cards.extend(more);
    game(cards)
}
fn park(mut s: Setup, deck: &[&str]) -> Setup {
    s.seat(A).attractions = deck.iter().map(|n| n.to_string()).collect();
    s
}
fn last_roll(t: &Table) -> u32 {
    let roll = |e: &Event| match e {
        Event::DiceRolled {
            result, visit: true, ..
        } => Some(*result),
        _ => None,
    };
    t.log.iter().rev().find_map(roll).expect("a die was rolled")
}
fn left(t: &Table, p: usize) -> usize {
    t.game.view(A).players[p].attractions_left
}
fn command(t: &Table, p: PlayerId) -> Vec<String> {
    let all = t.game.player(p).command.iter();
    all.map(|id| t.game.name(*id)).collect()
}

/// Rule 701.51: the top cards enter one after the other. Without cards left
/// nothing happens.
#[test]
fn opened_from_the_top() {
    let fan = card(
        "Fan",
        json!({"types": ["enchantment"], "abilities": [trigger(
            json!({"does": {"who": "you", "word": "opens an Attraction"}}),
            json!([{"gain_life": {"amount": 1}}]),
        )]}),
    );
    let s = table(vec![open(2), fan]).field(A, &["Fan"]).field(B, &["Fan"]);
    let s = s.hand(A, &["Open", "Open"]).hand(B, &["Open"]);
    let mut t = park(s, &["Booth", "Ruin", "Stall"]).start();
    assert_eq!((left(&t, 0), left(&t, 1)), (3, 0));
    t.cast_and_resolve(A, "Open", &[]);
    assert!(t.lives("Booth") && t.lives("Ruin") && !t.lives("Stall"));
    assert_eq!(left(&t, 0), 1);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 20));
    t.cast_and_resolve(A, "Open", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), left(&t, 0), t.lives("Stall")), (23, 0, true));
    // B doesn't play with an Attraction deck.
    t.cast_and_resolve(B, "Open", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 20));
}

/// Rules 703.4g and 701.52: at the start of the first main phase of its
/// controller, before anybody can do something. Several can be visited at once.
#[test]
fn visited_in_the_main_phase() {
    let mut t = table(vec![]).field(A, &["Booth", "Booth", "Bear"]).start();
    let dice = |t: &Table| t.log.iter().filter(|e| matches!(e, Event::DiceRolled { .. })).count();
    t.go_to_turn(2, Step::PrecombatMain);
    let before = dice(&t);
    assert_eq!(t.life(A), 22);
    t.go_to_turn(3, Step::Draw);
    assert_eq!(dice(&t), before);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((dice(&t), t.game.stack().len()), (before + 1, 2));
    t.resolve_all();
    assert_eq!(t.life(A), 24);
    t.go_to_turn(3, Step::PostcombatMain);
    assert_eq!(dice(&t), before + 1);
}

/// Only those with the number of the die lit up.
#[test]
fn only_the_lit_numbers() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..10 {
        let s = table(vec![open(1)]).hand(A, &["Open", "Roll"]);
        let mut t = park(s, &["Stall (4, 5, 6)"]).start_with(seed);
        t.cast_and_resolve(A, "Open", &[]);
        let id = t.on_field("Stall");
        assert_eq!(t.game.object(id).unwrap().lights(), [4, 5, 6]);
        assert_eq!(t.game.view(B).card(id).unwrap().lights, [4, 5, 6]);
        t.cast_and_resolve(A, "Roll", &[]);
        t.resolve_all();
        let lit = last_roll(&t) >= 4;
        assert_eq!(t.life(A), if lit { 120 } else { 20 });
        seen.insert(lit);
    }
    assert_eq!(seen.len(), 2);
}

/// Without numbers in the deck list it is any version of the card.
#[test]
fn versions_of_a_card() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..10 {
        let mut t = park(table(vec![open(1)]).hand(A, &["Open"]), &["Stall"]).start_with(seed);
        t.cast_and_resolve(A, "Open", &[]);
        seen.insert(t.object("Stall").lights().to_vec());
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [[1, 2, 3], [4, 5, 6]]);
    assert_eq!(name_and_lights("Stall (4, 5 6)"), ("Stall", Some(vec![4, 5, 6])));
    assert_eq!(name_and_lights("Stall (four)"), ("Stall (four)", None));
}

/// Rule 718.6: the card never goes to a hand, a library or a graveyard. Exile
/// is fine, and so it doesn't "die", either.
#[test]
fn where_the_cards_go() {
    let artifact = json!({"permanent": {"type": "artifact"}});
    let on = |name: &str, effect: Json| instant(name, std::slice::from_ref(&artifact), json!([effect]));
    let mourner = card(
        "Mourner",
        json!({"types": ["enchantment"], "abilities": [trigger(
            json!({"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}),
            json!([{"gain_life": {"amount": 1}}]),
        )]}),
    );
    let more = vec![
        on("Smash", json!({"destroy": {"target": 0}})),
        on("Bounce", json!({"return_to_hand": {"target": 0}})),
        on("Banish", json!({"exile": {"target": 0}})),
        mourner,
    ];
    let mut t = table(more)
        .field(A, &["Ruin", "Booth", "Stall", "Mourner"])
        .hand(A, &["Smash", "Bounce", "Banish"])
        .start();
    t.resolve_all();
    let life = t.life(A);
    for (spell, name) in [("Smash", "Ruin"), ("Bounce", "Booth"), ("Banish", "Stall")] {
        let it = t.target(name);
        t.cast_and_resolve(A, spell, &[it]);
        t.resolve_all();
        assert!(!t.lives(name));
    }
    assert_eq!(command(&t, A), ["Ruin", "Booth"]);
    assert!(t.in_exile("Stall"));
    assert_eq!((t.life(A), t.hand_size(A)), (life, 0));
    // They are not in the deck again.
    assert_eq!(left(&t, 0), 0);
}

/// A copy has the same numbers lit up, but its card is no Attraction.
#[test]
fn copies() {
    let more = vec![
        instant(
            "Mirror",
            &[a_creature(), json!({"permanent": {"type": "artifact"}})],
            json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "forever"}}]),
        ),
        instant(
            "Smash",
            &[json!({"permanent": {"type": "artifact"}})],
            json!([{"destroy": {"target": 0}}]),
        ),
    ];
    let mut t = table(more)
        .field(A, &["Bear", "Booth"])
        .hand(A, &["Mirror", "Roll", "Smash"])
        .start();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let bear = t.on_field("Bear");
    let booth = t.target("Booth");
    t.cast_and_resolve(A, "Mirror", &[Target::Object(bear), booth]);
    assert_eq!(t.game.object(bear).unwrap().lights().len(), 6);
    t.cast_and_resolve(A, "Roll", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.cast_and_resolve(A, "Smash", &[Target::Object(bear)]);
    assert!(t.in_graveyard(A, "Bear"));
}

/// "As long as you've visited an Attraction this turn", and how many.
#[test]
fn visited_this_turn() {
    let any = visits(json!("any"));
    let brave = with(
        creature("Brave", 1, 1),
        json!({"abilities": [{"static": {
            "affects": "this",
            "gives": [{"add_pt": [{"objects_of": any}, 0]}],
        }}]}),
    );
    let mut t = table(vec![brave])
        .field(A, &["Brave", "Booth", "Booth"])
        .hand(A, &["Roll"])
        .start();
    assert_eq!(t.pt("Brave"), (3, 1));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Brave"), (1, 1));
    t.cast_and_resolve(A, "Roll", &[]);
    assert_eq!(t.pt("Brave"), (3, 1));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.pt("Brave"), (1, 1));
}

/// "Gains flying until end of turn, or until any player rolls a 1, whichever
/// comes first": a 1 from before doesn't count.
#[test]
fn until_somebody_rolls() {
    let one = |at_most: u32| json!({"rolls_dice": {"who": "any", "at_most": at_most}});
    let lift = |name: &str, most: u32| {
        instant(
            name,
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "flying"}], "until": {"end_of_turn_or": one(most)}}}]),
        )
    };
    let more = vec![lift("Lift", 6), lift("Hoist", 0)];
    let mut t = table(more)
        .field(A, &["Bear"])
        .hand(A, &["Lift", "Hoist", "Roll", "Roll"])
        .start();
    let flies = |t: &Table| t.now("Bear").has(&Keyword::Flying);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Roll", &[]);
    t.cast_and_resolve(A, "Lift", &[bear]);
    assert!(flies(&t));
    t.cast_and_resolve(A, "Roll", &[]);
    assert!(!flies(&t));
    t.cast_and_resolve(A, "Hoist", &[bear]);
    assert!(flies(&t));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!flies(&t));
}

/// "Choose target creature that hasn't been phased out with this Attraction. It
/// phases out until you roll a 3 or less while rolling to visit your Attractions."
#[test]
fn around_and_around() {
    let other = json!({"permanent": {"all": [{"type": "creature"}, {"not": "noted"}]}});
    let low = json!({"rolls_dice": {"at_most": 3, "to_visit": true}});
    let ride = json!({"triggered": {
        "when": visits(json!("this")),
        "do": {"targets": [{"what": other}], "effects": [
            {"note_objects": {"target": 0}},
            {"phase_out": {"what": {"target": 0}, "until": low}},
        ]},
    }});
    let wheel = attraction("Wheel", all_lit(), json!([ride]));
    let plain = instant("Dice", &[], json!([{"roll_dice": {"sides": 1}}]));
    let mut came_back = 0;
    for seed in 0..8 {
        let mut t = table(vec![wheel.clone(), plain.clone()])
            .field(A, &["Wheel", "Bear"])
            .hand(A, &["Dice"])
            .start_with(seed);
        let bear = t.target("Bear");
        assert_eq!(t.asked(), "choose_target");
        t.submit(Choice::Target(bear));
        t.resolve_all();
        assert!(!t.lives("Bear"));
        // Another die is something else, and so is the untap step.
        t.cast_and_resolve(A, "Dice", &[]);
        t.go_to_turn(2, Step::PrecombatMain);
        t.go_to_turn(3, Step::Draw);
        assert!(!t.lives("Bear"));
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.lives("Bear"), last_roll(&t) <= 3);
        came_back += t.lives("Bear") as u32;
        // It has had its turn.
        assert!(t.game.stack().is_empty());
    }
    assert!((1..8).contains(&came_back));
}

/// The deck is shuffled at the start, and its cards belong into no other one.
#[test]
fn a_deck_of_their_own() {
    let names = ["Booth", "Stall", "Ruin"];
    let start = |deck: &[(&str, u32)], attractions: &[(&str, u32)], seed: u64| {
        let list = |l: &[(&str, u32)]| l.iter().map(|(n, c)| (n.to_string(), *c)).collect::<Vec<_>>();
        let seat = SeatCards {
            deck: list(deck),
            attractions: list(attractions),
            ..SeatCards::default()
        };
        let db = table(vec![with(open(1), json!({"cost": "{0}"}))]).db();
        Game::with_seats(db, GameConfig::default(), &[seat.clone(), seat], seed)
    };
    assert!(start(&[("Booth", 1)], &[], 1).unwrap_err().contains("Attraction deck"));
    assert!(start(&[("Bear", 9)], &[("Bear", 1)], 1).is_err());
    assert!(start(&[("Bear", 9)], &[("Stall (1, 6)", 1)], 1).is_err());
    let mut first = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let game = start(&[("Open", 9)], &names.map(|n| (n, 1)), seed).unwrap();
        let mut t = Table { game, log: vec![] };
        t.to(Step::PrecombatMain);
        let p = t.game.active_player();
        t.cast_and_resolve(p, "Open", &[]);
        first.extend(names.iter().filter(|n| t.lives(n)).map(|n| n.to_string()));
    }
    assert_eq!(first.len(), 3);
}

/// "After the first combat phase this turn, there's an additional combat phase": also when it
/// is said during that phase, and nothing once it is over.
#[test]
fn after_the_first_combat() {
    let more = json!([{"extra_combat": {"after_first": true, "begins": [{"gain_life": {"amount": 1}}]}}]);
    let table = || {
        game(vec![instant("More", &[], more.clone())])
            .hand(A, &["More", "More"])
            .start()
    };
    let combats = |t: &mut Table| {
        let before = t.life(A);
        t.go_to_turn(2, Step::Upkeep);
        t.life(A) - before
    };
    let mut t = table();
    t.cast_and_resolve(A, "More", &[]);
    assert_eq!(combats(&mut t), 1);
    let mut t = table();
    t.cast_and_resolve(A, "More", &[]);
    t.to(Step::BeginCombat);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "More", &[]);
    assert_eq!(combats(&mut t), 2);
    let mut t = table();
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "More", &[]);
    assert_eq!((t.game.step(), combats(&mut t)), (Step::PostcombatMain, 0));
}
