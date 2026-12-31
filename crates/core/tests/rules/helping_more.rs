//! Assist (rule 702.132), epic (702.50), paradigm (702.192) and copies of cards in exile, with
//! older rules: copies, countering, modes, other zones, extra steps, taxes, bans and players
//! who are controlled.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn gain(n: Json) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn player() -> Json {
    json!({"player": "any"})
}
fn fork(name: &str) -> Json {
    instant(
        name,
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": false}}]),
    )
}
fn counter() -> Json {
    instant("Deny", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]))
}
fn mind() -> Json {
    instant(
        "Mind",
        &[player()],
        json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]),
    )
}
fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
fn tapped(t: &Table, name: &str) -> usize {
    let all = t.all_on_field(name);
    all.iter().filter(|id| t.game.object(**id).unwrap().tapped).count()
}

// ---- Assist ----

fn big(cost: &str, more: Json) -> Json {
    let big = instant(
        "Big",
        &[player()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    with(with(big, json!({"cost": cost, "keywords": ["assist"]})), more)
}
fn tax() -> Json {
    card(
        "Tax",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "by": 1}}]}),
    )
}
fn rocks() -> Vec<Json> {
    vec![mana_rock("Ruby", "{R}"), mana_rock("Jet", "{B}")]
}
/// Casts it at C and asks B for help, who pays so much.
fn with_help(t: &mut Table, name: &str, most: u32, paid: u32) {
    t.submit(Choice::Cast(t.in_hand(A, name)));
    t.submit(Choice::Target(Target::Player(C)));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("assist", A));
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(*t.options().last().unwrap(), Choice::Number(most));
    t.submit(Choice::Number(paid));
    while t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}

/// The generic mana of the total cost: with a tax it is more, and a spell without generic
/// mana gets some by it (rule 601.2f).
#[test]
fn assist_with_a_tax() {
    for (cost, most) in [("{1}{R}", 2), ("{R}", 1)] {
        let mut t = game([rocks(), vec![big(cost, json!({})), tax()]].concat())
            .players(3)
            .field(A, &["Ruby", "Tax"])
            .field(B, &["Jet", "Jet", "Jet"])
            .hand(A, &["Big"])
            .start();
        with_help(&mut t, "Big", most, most);
        assert_eq!((tapped(&t, "Jet"), tapped(&t, "Ruby")), (most as usize, 1));
        t.resolve_all();
        assert_eq!(t.life(C), 17);
    }
}

/// Without generic mana there is nothing to ask, also if the spell is free.
#[test]
fn nothing_generic() {
    let mut t = game([rocks(), vec![big("{R}", json!({}))]].concat())
        .players(3)
        .field(A, &["Ruby"])
        .field(B, &["Jet"])
        .hand(A, &["Big"])
        .start();
    t.cast(A, "Big", &[Target::Player(C)]);
    assert_eq!(t.game.stack().len(), 1);

    let mut t = game(
        [
            rocks(),
            vec![big("{3}{R}", json!({"keywords": ["assist", {"flashback": "{0}"}]}))],
        ]
        .concat(),
    )
    .players(3)
    .field(B, &["Jet"]);
    t.seat(A).graveyard = vec!["Big".into()];
    let mut t = t.start();
    t.cast_by_at(A, "Big", "flashback", &[Target::Player(C)]);
    assert_eq!((t.game.stack().len(), tapped(&t, "Jet")), (1, 0));
}

/// Creatures that convoke can pay a part too, whoever pays the rest.
#[test]
fn assist_and_convoke() {
    let both = json!({"keywords": ["assist", "convoke"]});
    let mut t = game([rocks(), vec![big("{3}{R}", both), creature("Bear", 2, 2)]].concat())
        .players(3)
        .field(A, &["Ruby", "Bear"])
        .field(B, &["Jet", "Jet", "Jet"])
        .hand(A, &["Big"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Big")));
    t.submit(Choice::Target(Target::Player(C)));
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Number(2));
    while t.asked() != "priority" {
        t.submit(Choice::AutoPay);
    }
    assert_eq!((tapped(&t, "Jet"), tapped(&t, "Ruby"), tapped(&t, "Bear")), (2, 1, 1));
}

/// Rule 724.5: whoever controls the other player decides how much they pay.
#[test]
fn help_from_a_controlled_player() {
    let mut t = game([rocks(), vec![big("{2}{R}", json!({})), mind()]].concat())
        .players(3)
        .field(A, &["Ruby"])
        .field(B, &["Jet", "Jet"])
        .hand(A, &["Big", "Mind"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    t.submit(Choice::Cast(t.in_hand(A, "Big")));
    t.submit(Choice::Target(Target::Player(C)));
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!((t.player_to_act(), t.asked_player()), (B, A));
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!((t.life(C), tapped(&t, "Jet")), (17, 2));
}

/// Mana that somebody else paid was spent on the spell, but not for a copy of it.
#[test]
fn a_copy_of_a_spell_with_help() {
    let spent = with(
        free("Spent", json!([gain(json!("mana_spent"))])),
        json!({"cost": "{2}{R}", "keywords": ["assist"]}),
    );
    let mut t = game([rocks(), vec![spent, fork("Fork")]].concat())
        .players(3)
        .field(A, &["Ruby"])
        .field(B, &["Jet", "Jet"])
        .hand(A, &["Spent", "Fork"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Spent")));
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    t.submit(Choice::AutoPay);
    let spell = top(&t);
    t.cast(A, "Fork", &[spell]);
    t.resolve();
    t.resolve();
    assert_eq!(t.life(A), 20, "nothing was spent on the copy");
    t.resolve();
    assert_eq!(t.life(A), 23);
}

// ---- Epic ----

fn epic(name: &str, effects: Json, more: Json) -> Json {
    with(with(free(name, effects), json!({"keywords": ["epic"]})), more)
}
/// How many abilities and spells there are in the upkeep of this turn.
fn upkeep(t: &mut Table, turn: u32) -> usize {
    t.go_to_turn(turn, Step::Upkeep);
    t.game.stack().len()
}

/// Rule 707.10: a copy of the spell has epic too, for the player who made it.
#[test]
fn a_copy_of_an_epic_spell() {
    let mut t = game(vec![
        epic("Saga", json!([gain(json!(5))]), json!({})),
        fork("Fork"),
        free("Gain", json!([gain(json!(1))])),
    ])
    .hand(A, &["Saga"])
    .hand(B, &["Fork", "Gain"])
    .start();
    t.cast(A, "Saga", &[]);
    let saga = top(&t);
    t.cast(B, "Fork", &[saga]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (25, 25));
    t.give_priority(B);
    assert!(!t.castable("Gain"));
    for (turn, a, b) in [(2, 25, 30), (3, 30, 30), (4, 30, 35)] {
        assert_eq!(upkeep(&mut t, turn), 1);
        t.resolve();
        assert_eq!(t.game.stack().len(), 1, "a copy");
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (a, b));
    }
}

/// Rule 702.50a: it has to resolve.
#[test]
fn a_countered_epic_spell() {
    let mut t = game(vec![
        epic("Saga", json!([gain(json!(5))]), json!({})),
        counter(),
        free("Gain", json!([gain(json!(1))])),
    ])
    .hand(A, &["Saga", "Gain"])
    .hand(B, &["Deny"])
    .start();
    t.cast(A, "Saga", &[]);
    let saga = top(&t);
    t.cast(B, "Deny", &[saga]);
    t.resolve_all();
    assert!(t.castable("Gain"));
    assert_eq!(upkeep(&mut t, 3), 0);
}

/// Modes, X and additional costs are copied every time (rule 707.10).
#[test]
fn an_epic_spell_with_choices() {
    let saga = json!({
        "types": ["sorcery"], "cost": "{X}", "keywords": ["epic"],
        "optional_costs": [{"name": "kicker", "cost": "{1}"}],
        "spell": {"modes": [
            {"effects": [{"lose_life": {"amount": 1}}]},
            {"effects": [gain(json!("x")), {"if": {"is": "kicked", "then": [{"draw": {"count": 1}}]}}]}
        ]}
    });
    let mut t = game([rocks(), vec![card("Saga", saga)]].concat())
        .field(A, &["Ruby", "Ruby", "Ruby"])
        .hand(A, &["Saga"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Saga")));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_modes" | "choose_mode" => Choice::Mode(1),
            "choose_x" => Choice::Number(2),
            "pay_extra" => Choice::Yes,
            "pay_mana" => Choice::AutoPay,
            other => panic!("{other}: {:?}", t.options()),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (22, 1));
    upkeep(&mut t, 3);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (24, 2));
}

/// Each upkeep counts, also an extra one. If the ability is countered, the next one comes.
#[test]
fn every_upkeep() {
    let stop = instant(
        "Stop",
        &[json!({"ability": "any"})],
        json!([{"counter": {"target": 0}}]),
    );
    let again = free("Again", json!([{"extra_phases": ["beginning"]}]));
    let mut t = game(vec![epic("Saga", json!([gain(json!(5))]), json!({})), stop, again])
        .hand(A, &["Saga"])
        .hand(B, &["Stop", "Again"])
        .start();
    t.cast_and_resolve(A, "Saga", &[]);
    upkeep(&mut t, 3);
    let ability = top(&t);
    t.cast(B, "Stop", &[ability]);
    t.resolve_all();
    assert_eq!(t.life(A), 25);
    t.to(Step::PostcombatMain);
    t.cast(B, "Again", &[]);
    t.resolve();
    t.to(Step::Upkeep);
    assert_eq!((t.game.turn(), t.game.stack().len()), (3, 1));
    t.resolve_all();
    assert_eq!(t.life(A), 30);
}

/// "You can't cast spells" is also about spells without paying and from other zones, but
/// lands, abilities and copies are fine.
#[test]
fn what_epic_forbids() {
    let hut = card("Hut", json!({"types": ["land"]}));
    let flash = with(
        free("Flash", json!([gain(json!(1))])),
        json!({"keywords": [{"flashback": "{0}"}]}),
    );
    let orb = card(
        "Orb",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [], "do": {"effects": [gain(json!(1))]}}}]}),
    );
    let dig = card(
        "Dig",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [], "do": {"effects": [
            {"exile": {"top_cards": {"count": 1}}}, {"cast": {"what": "last", "free": true}}]}}}]}),
    );
    let mut t = game(vec![
        epic("Saga", json!([gain(json!(5))]), json!({})),
        hut,
        flash,
        orb,
        dig,
        creature("Bear", 2, 2),
    ])
    .field(A, &["Orb", "Dig"])
    .hand(A, &["Saga", "Hut", "Bear"])
    .on_top(A, &["Bear"]);
    t.seat(A).graveyard = vec!["Flash".into()];
    let mut t = t.start();
    assert!(t.castable("Flash") && t.castable("Bear"));
    t.cast_and_resolve(A, "Saga", &[]);
    assert!(!t.castable("Flash") && !t.castable("Bear"));
    t.activate(A, "Orb", &[]);
    t.resolve();
    assert_eq!(t.life(A), 26);
    t.activate(A, "Dig", &[]);
    t.resolve();
    assert!(t.has_priority() && t.in_exile("Bear"), "{}", t.asked());
    let land = t.in_hand(A, "Hut");
    t.submit(Choice::PlayLand(land));
    assert!(t.lives("Hut"));
}

// ---- Paradigm ----

fn lesson() -> Json {
    with(
        instant(
            "Lesson",
            &[player()],
            json!([{"lose_life": {"amount": 3, "who": {"target": 0}}}]),
        ),
        json!({"cost": "{1}", "keywords": ["paradigm"]}),
    )
}
fn takes_the_copy(t: &mut Table, at: PlayerId) {
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
    let c = t.options()[0].clone();
    t.submit(c);
    t.submit(Choice::Target(Target::Player(at)));
}

/// "The first time a spell you control with this name has resolved": a copy counts, so the
/// original is the second one, and there is one ability.
#[test]
fn a_copy_of_a_lesson_resolves_first() {
    let mut t = game([rocks(), vec![lesson(), fork("Fork")]].concat())
        .field(A, &["Ruby"])
        .hand(A, &["Lesson", "Fork"])
        .start();
    t.cast(A, "Lesson", &[Target::Player(B)]);
    let spell = top(&t);
    t.cast(A, "Fork", &[spell]);
    t.resolve_all();
    assert_eq!(t.life(B), 14);
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert_eq!(t.game.stack().len(), 1, "turn {turn}");
        takes_the_copy(&mut t, B);
        t.resolve_all();
    }
    assert_eq!(t.life(B), 8);
}

/// A countered one, or one without a legal target, did not resolve.
#[test]
fn a_lesson_that_does_not_resolve() {
    for how in ["Deny", "Ghost"] {
        let ghost = free(
            "Ghost",
            json!([{"rules_for": {"rules": ["hexproof"], "until": "end_of_turn"}}]),
        );
        let mut t = game([rocks(), vec![lesson(), counter(), ghost]].concat())
            .field(A, &["Ruby", "Ruby"])
            .hand(A, &["Lesson", "Lesson"])
            .hand(B, &[how])
            .start();
        t.cast(A, "Lesson", &[Target::Player(B)]);
        let at: Vec<Target> = if how == "Deny" { vec![top(&t)] } else { vec![] };
        t.cast(B, how, &at);
        t.resolve_all();
        assert_eq!((t.life(B), t.in_graveyard(A, "Lesson")), (20, true), "{how}");
        t.go_to_turn(3, Step::PrecombatMain);
        assert!(t.game.stack().is_empty());
        t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
        assert_eq!((t.life(B), t.in_exile("Lesson")), (17, true));
        t.go_to_turn(5, Step::PrecombatMain);
        assert_eq!(t.game.stack().len(), 1);
    }
}

/// Only the first main phase of a turn, but of every turn, also an extra one.
#[test]
fn which_main_phases() {
    let more = free("More", json!([{"extra_turn": "you"}, {"extra_phases": ["main"]}]));
    let mut t = game([rocks(), vec![lesson(), more]].concat())
        .field(A, &["Ruby"])
        .hand(A, &["Lesson", "More"])
        .start();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    t.cast_and_resolve(A, "More", &[]);
    t.to(Step::PostcombatMain);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((t.game.active_player(), t.game.stack().len()), (A, 1));
    t.resolve();
    t.no();
    t.to(Step::PostcombatMain);
    assert!(t.game.stack().is_empty());
}

/// The copy is cast: it is a spell from exile, a tax makes it cost something, and a ban
/// stops it (rule 707.12).
#[test]
fn the_copy_is_cast() {
    let eye = watcher("Eye", json!({"casts_spell": {"what": {"cast_from": ["exile"]}}}));
    let ban = free(
        "Ban",
        json!([{"rules_for": {"who": "each_player", "rules": [{"cant_cast": {}}]}}]),
    );
    let cards = [rocks(), vec![lesson(), tax(), eye, ban]].concat();
    let mut t = game(cards.clone())
        .field(A, &["Ruby", "Ruby", "Tax", "Eye"])
        .hand(A, &["Lesson"])
        .start();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    assert_eq!(t.life(A), 20, "from the hand");
    t.go_to_turn(3, Step::PrecombatMain);
    takes_the_copy(&mut t, B);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), tapped(&t, "Ruby")), (21, 14, 1));

    let mut t = game(cards)
        .field(A, &["Ruby"])
        .hand(A, &["Lesson"])
        .hand(B, &["Ban"])
        .start();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    t.go_to_turn(3, Step::Upkeep);
    t.cast(B, "Ban", &[]);
    t.resolve();
    t.to(Step::PrecombatMain);
    t.resolve_all();
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert_eq!(t.life(B), 17);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.game.stack().len(), 1, "it comes back");
}

/// Whoever controls the player says whether and at whom the copy is cast.
#[test]
fn a_lesson_in_a_controlled_turn() {
    let mut t = game([rocks(), vec![lesson(), mind()]].concat())
        .field(A, &["Ruby"])
        .hand(A, &["Lesson"])
        .hand(B, &["Mind"])
        .start();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    t.cast(B, "Mind", &[Target::Player(A)]);
    t.resolve();
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve();
    assert_eq!((t.player_to_act(), t.asked_player()), (A, B));
    let c = t.options()[0].clone();
    t.submit(c);
    t.submit(Choice::Target(Target::Player(A)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 17));
}

/// With epic there are no spells any more, so the copy of a lesson can't be cast either.
#[test]
fn epic_and_paradigm() {
    let saga = epic("Saga", json!([gain(json!(5))]), json!({}));
    let mut t = game([rocks(), vec![lesson(), saga]].concat())
        .field(A, &["Ruby"])
        .hand(A, &["Lesson", "Saga"])
        .start();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Saga", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert_eq!((t.life(A), t.life(B)), (30, 17));
}

/// "Times resolved" is about the name and the player, and a card that somebody else owns
/// counts for whoever cast it.
#[test]
fn a_lesson_of_another_player() {
    let take = instant(
        "Take",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"cast": {"what": {"target": 0}, "free": true}}]),
    );
    let mut s = game([rocks(), vec![lesson(), take]].concat())
        .field(A, &["Ruby"])
        .hand(A, &["Lesson"])
        .hand(B, &["Take"]);
    s.seat(A).graveyard = vec!["Lesson".into()];
    let mut t = s.start();
    let card = Target::Object(t.game.player(A).graveyard[0]);
    t.cast(B, "Take", &[card]);
    t.resolve();
    let c = t.options()[0].clone();
    t.submit(c);
    t.submit(Choice::Target(Target::Player(A)));
    t.resolve_all();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B)), (17, 17));
    for turn in [2, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert_eq!(t.game.stack().len(), 1, "turn {turn}");
        t.resolve();
        assert_eq!(t.player_to_act(), if turn == 2 { B } else { A });
        t.no();
    }
}
