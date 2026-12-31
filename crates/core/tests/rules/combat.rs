//! Attacking, blocking and combat damage.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn kill() -> Json {
    instant(
        "Kill",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}

/// B1, rule 510.1c: damage is divided freely among blockers. There is no order
/// and no need to give the first one lethal damage.
#[test]
fn attacker_divides_damage_freely() {
    let mut t = game(vec![
        creature("Giant", 5, 5),
        creature("Left", 3, 3),
        creature("Right", 3, 3),
    ])
    .field(A, &["Giant"])
    .field(B, &["Left", "Right"])
    .start();
    t.attack(&["Giant"]);
    t.block(&[("Left", "Giant"), ("Right", "Giant")]);
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), A);
    assert_eq!(t.damage_choices(t.target("Left")), [0, 1, 2, 3, 4, 5]);
    t.submit(Choice::Number(1));
    t.to(Step::EndCombat);
    assert_eq!(t.object("Left").damage, 1);
    assert!(t.in_graveyard(B, "Right"));
}

fn blocker_removed(attacker: Json) -> i32 {
    let mut t = game(vec![attacker, creature("Wall", 0, 4), kill()])
        .field(A, &["Giant"])
        .field(B, &["Wall"])
        .hand(A, &["Kill"])
        .start();
    t.attack(&["Giant"]);
    t.block(&[("Wall", "Giant")]);
    t.cast_and_resolve(A, "Kill", &[t.target("Wall")]);
    t.to(Step::EndCombat);
    t.life(B)
}

/// B2, rule 510.1c: once blocked, always blocked.
#[test]
fn blocked_attacker_without_blockers_deals_nothing() {
    assert_eq!(blocker_removed(creature("Giant", 5, 5)), 20);
}

/// B3, rule 702.19d: with trample all of it goes to the player.
#[test]
fn trampler_without_blockers_deals_everything() {
    let giant = keywords(creature("Giant", 5, 5), &["trample"]);
    assert_eq!(blocker_removed(giant), 15);
}

/// B4, rule 702.19b: the blocker must get lethal damage before any tramples over.
#[test]
fn trample_needs_lethal_damage_first() {
    let mut t = game(vec![
        keywords(creature("Giant", 6, 6), &["trample"]),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Giant"])
    .field(B, &["Bear"])
    .start();
    let (giant, bear) = (t.on_field("Giant"), t.target("Bear"));
    t.attack(&["Giant"]);
    t.block(&[("Bear", "Giant")]);
    t.go_to_damage_choice();
    assert_eq!(t.damage_choices(Target::Player(B)), [0, 1, 2, 3, 4]);
    t.submit(Choice::Number(4));
    let hits = t.damage_by(giant);
    assert_eq!(hits.len(), 2);
    assert!(hits.contains(&(bear, 2)) && hits.contains(&(Target::Player(B), 4)));
}

/// B5, rules 702.2c and 702.19b: with deathtouch 1 damage is lethal.
#[test]
fn trample_with_deathtouch_needs_one() {
    let giant = keywords(creature("Giant", 6, 6), &["trample", "deathtouch"]);
    let mut t = game(vec![giant, creature("Hulk", 5, 5)])
        .field(A, &["Giant"])
        .field(B, &["Hulk"])
        .start();
    t.attack(&["Giant"]);
    t.block(&[("Hulk", "Giant")]);
    t.go_to_damage_choice();
    assert_eq!(t.damage_choices(Target::Player(B)), [0, 1, 2, 3, 4, 5]);
    t.submit(Choice::Number(5));
    assert_eq!(t.life(B), 15);
    assert!(t.in_graveyard(B, "Hulk"));
}

/// B7, rule 510.4: first strike damage comes before the other creature can hit.
#[test]
fn first_strike_kills_before_the_blow() {
    let mut t = game(vec![
        keywords(creature("Duelist", 2, 2), &["first_strike"]),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Duelist"])
    .field(B, &["Bear"])
    .start();
    let bear = t.on_field("Bear");
    t.attack(&["Duelist"]);
    t.block(&[("Bear", "Duelist")]);
    t.to(Step::EndCombat);
    assert!(t.in_graveyard(B, "Bear"));
    assert_eq!(t.object("Duelist").damage, 0);
    assert_eq!(t.damage_by(bear), []);
}

/// B8, rule 702.4c: a double striker that loses double strike between the two
/// damage steps does not hit again.
#[test]
fn losing_double_strike_stops_the_second_hit() {
    let calm = instant(
        "Calm",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"remove_keyword": "double_strike"}]}}]),
    );
    for (lose_it, life) in [(false, 16), (true, 18)] {
        let twin = keywords(creature("Twin", 2, 2), &["double_strike"]);
        let mut t = game(vec![twin, calm.clone()])
            .field(A, &["Twin"])
            .hand(B, &["Calm"])
            .start();
        t.attack(&["Twin"]);
        t.to(Step::FirstStrikeDamage);
        assert_eq!(t.life(B), 18);
        if lose_it {
            t.cast_and_resolve(B, "Calm", &[t.target("Twin")]);
        }
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), life);
    }
}

/// B9, rule 506.4b: tapping an attacker does not stop its damage.
#[test]
fn tapped_attacker_still_deals_damage() {
    let freeze = instant("Freeze", &[a_creature()], json!([{"tap": {"target": 0}}]));
    let guard = keywords(creature("Guard", 3, 3), &["vigilance"]);
    let mut t = game(vec![guard, freeze])
        .field(A, &["Guard"])
        .hand(B, &["Freeze"])
        .start();
    t.attack(&["Guard"]);
    assert!(!t.object("Guard").tapped);
    t.cast_and_resolve(B, "Freeze", &[t.target("Guard")]);
    assert!(t.object("Guard").tapped);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 17);
}

/// B10, rules 120.3f and 704.3: lifelink is part of the damage, so the gain
/// counts before anybody checks for 0 life.
#[test]
fn lifelink_in_the_same_step_saves_the_player() {
    let mut t = game(vec![
        creature("Raider", 3, 3),
        creature("Turtle", 1, 5),
        keywords(creature("Healer", 3, 3), &["lifelink"]),
    ])
    .field(A, &["Raider", "Turtle"])
    .field(B, &["Healer"])
    .life(B, 2)
    .start();
    t.attack(&["Raider", "Turtle"]);
    t.block(&[("Healer", "Turtle")]);
    t.to(Step::EndCombat);
    assert_eq!(t.game.result(), None);
    assert_eq!(t.life(B), 2);
}

/// B13, rule 702.111b: a creature with menace cannot be blocked by one creature.
#[test]
fn menace_needs_two_blockers() {
    let cards = || {
        vec![
            keywords(creature("Brute", 3, 3), &["menace"]),
            creature("Left", 1, 1),
            creature("Right", 1, 1),
        ]
    };
    let mut t = game(cards()).field(A, &["Brute"]).field(B, &["Left", "Right"]).start();
    t.attack(&["Brute"]);
    t.go_to_blockers();
    let (blocker, attacker) = (t.on_field("Left"), t.on_field("Brute"));
    t.submit(Choice::Block { blocker, attacker });
    // Stopping here would be illegal, so only the second blocker is offered.
    let blocker = t.on_field("Right");
    assert_eq!(t.options(), [Choice::Block { blocker, attacker }]);

    let mut t = game(cards()).field(A, &["Brute"]).field(B, &["Left"]).start();
    t.attack(&["Brute"]);
    t.until(|t| t.game.step() == Step::EndCombat || *t.kind() == DecisionKind::DeclareBlockers);
    assert_eq!(t.game.step(), Step::EndCombat, "a lone blocker was offered a block");
    assert_eq!(t.life(B), 17);
}

fn sage() -> Json {
    card("Sage", json!({"types": ["planeswalker"], "loyalty": 3}))
}

/// B14, rule 506.4c: when the attacked planeswalker is gone, an unblocked
/// attacker deals no damage. It does not turn to the player.
#[test]
fn attacker_of_a_gone_planeswalker_deals_nothing() {
    let mut t = game(vec![creature("Bear", 2, 2), sage(), kill()])
        .field(A, &["Bear"])
        .field(B, &["Sage"])
        .hand(A, &["Kill"])
        .start();
    let (bear, sage) = (t.on_field("Bear"), t.target("Sage"));
    t.attack_what(sage, &["Bear"]);
    t.cast_and_resolve(A, "Kill", &[sage]);
    assert_eq!(t.game.combat().unwrap().attackers.len(), 1);
    t.to(Step::EndCombat);
    assert_eq!(t.damage_by(bear), []);
    assert_eq!(t.life(B), 20);
}

/// B14b, rule 506.4c: that attacker is still attacking and may be blocked.
#[test]
#[ignore = "engine: rule 506.4c, no block is offered once the planeswalker is gone"]
fn attacker_of_a_gone_planeswalker_can_be_blocked() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ogre", 3, 3), sage(), kill()])
        .field(A, &["Bear"])
        .field(B, &["Sage", "Ogre"])
        .hand(A, &["Kill"])
        .start();
    let sage = t.target("Sage");
    t.attack_what(sage, &["Bear"]);
    t.cast_and_resolve(A, "Kill", &[sage]);
    t.until(|t| t.game.step() == Step::EndCombat || *t.kind() == DecisionKind::DeclareBlockers);
    let (blocker, attacker) = (t.on_field("Ogre"), t.on_field("Bear"));
    let block = Choice::Block { blocker, attacker };
    assert!(t.options().contains(&block), "no block was offered");
    t.submit(block);
    t.to(Step::EndCombat);
    assert!(t.in_graveyard(A, "Bear"));
}
