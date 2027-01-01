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

/// The view says how many creatures have to block an attacker, and how many can, so
/// that nobody has to find out while they declare them one by one.
#[test]
fn how_many_can_block() {
    let bound = |name: &str, fields: Json| with(creature(name, 2, 2), fields);
    let rule = |rule: Json| json!({"abilities": [{"static": {"affects": "this", "gives": [{"combat": rule}]}}]});
    let mut t = game(vec![
        creature("Bear", 2, 2),
        bound("Brute", json!({"keywords": ["menace"]})),
        bound("Giant", rule(json!({"min_blockers": 3}))),
        bound("Fox", rule(json!({"max_blockers": 1}))),
        creature("Wall", 0, 4),
    ])
    .field(A, &["Bear", "Brute", "Giant", "Fox"])
    .field(B, &["Wall", "Wall", "Wall"])
    .start();
    t.attack(&["Bear", "Brute", "Giant", "Fox"]);
    t.go_to_blockers();
    let view = t.game.view(B);
    let found: Vec<_> = view.combat.iter().map(|a| (a.min_blockers, a.max_blockers)).collect();
    assert_eq!(found, [(1, None), (2, None), (3, None), (1, Some(1))]);
    let json = serde_json::to_value(&view.combat).unwrap();
    assert_eq!(
        (&json[0]["min_blockers"], &json[2]["min_blockers"]),
        (&Json::Null, &json!(3))
    );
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

/// B6, rule 702.19b: damage that another attacker assigns at the same time
/// counts for what is lethal.
#[test]
fn two_tramplers_blocked_by_one_creature() {
    let ox = |name| keywords(creature(name, 3, 3), &["trample"]);
    let mut t = game(vec![ox("Red Ox"), ox("Blue Ox"), guard(1)])
        .field(A, &["Red Ox", "Blue Ox"])
        .field(B, &["Guard"])
        .start();
    t.attack(&["Red Ox", "Blue Ox"]);
    t.block(&[("Guard", "Red Ox"), ("Guard", "Blue Ox")]);
    // The first alone cannot reach four, so nothing of it may trample over.
    t.go_to_damage_choice();
    let first = t.options().len();
    t.submit(Choice::Number(2));
    t.to(Step::EndCombat);
    assert_eq!((first, t.life(B)), (3, 18));
    assert!(!t.lives("Guard"));
}

/// A 4/4 that can block more than one creature.
fn guard(more: u32) -> Json {
    with(
        creature("Guard", 4, 4),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"block_more": more}]}}]}),
    )
}

/// Rule 510.1d: a creature that blocks several attackers divides its damage.
#[test]
fn a_blocker_divides_damage_among_attackers() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Wolf", 3, 3), guard(1)])
        .field(A, &["Bear", "Wolf"])
        .field(B, &["Guard"])
        .start();
    let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
    t.attack(&["Bear", "Wolf"]);
    t.block(&[("Guard", "Bear"), ("Guard", "Wolf")]);
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), B);
    assert_eq!(t.damage_choices(bear), [0, 1, 2, 3, 4]);
    t.submit(Choice::Number(1));
    t.to(Step::EndCombat);
    assert!(t.lives("Bear") && !t.lives("Wolf") && !t.lives("Guard"));
    let guard = t.game.player(B).graveyard[0];
    assert_ne!(Target::Object(guard), wolf);
    assert_eq!(t.object("Bear").damage, 1);
}

/// Rule 509.1a: each creature blocks one attacker unless something says otherwise.
#[test]
fn blocking_more_than_one_creature_needs_permission() {
    for (more, blocks) in [(0, 1), (1, 2), (2, 3)] {
        let mut t = game(vec![creature("Bear", 2, 2), guard(more)])
            .field(A, &["Bear", "Bear", "Bear", "Bear"])
            .field(B, &["Guard"])
            .start();
        t.go_to_attackers();
        while let Some(c) = t.options().iter().find(|c| matches!(c, Choice::Attack { .. })) {
            t.submit(c.clone());
            if *t.kind() != DecisionKind::DeclareAttackers {
                break;
            }
        }
        t.go_to_blockers();
        let mut n = 0;
        while *t.kind() == DecisionKind::DeclareBlockers {
            let c = t.options().iter().find(|c| matches!(c, Choice::Block { .. }));
            t.submit(c.unwrap().clone());
            n += 1;
        }
        assert_eq!(n, blocks);
    }
}

/// Rule 509.1b: "can't be blocked except by ...".
#[test]
fn only_some_creatures_can_block() {
    let ghost = with(
        creature("Ghost", 2, 2),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"blocked_only_by": {"subtype": "Wall"}}]}}]}),
    );
    let wall = with(creature("Wall", 0, 4), json!({"subtypes": ["Wall"]}));
    let mut t = game(vec![ghost, wall, creature("Bear", 2, 2)])
        .field(A, &["Ghost"])
        .field(B, &["Bear", "Wall"])
        .start();
    t.attack(&["Ghost"]);
    t.go_to_blockers();
    let (blocker, attacker) = (t.on_field("Wall"), t.on_field("Ghost"));
    assert_eq!(t.options(), [Choice::Done, Choice::Block { blocker, attacker }]);
}

/// Makes attacking player B cost {2} for each creature.
fn toll() -> Json {
    card(
        "Toll",
        json!({"types": ["enchantment"], "abilities": [{"attack_cost": {"cost": "{2}"}}]}),
    )
}

/// B12, rule 508.1d: nobody has to pay a cost, not even for a creature that
/// attacks each combat if able.
#[test]
fn a_creature_that_must_attack_need_not_pay() {
    let bull = with(
        creature("Bull", 3, 3),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "must_attack"}]}}]}),
    );
    for (field, may_stay) in [(&["Toll"] as &[&str], true), (&[], false)] {
        let mut t = game(vec![bull.clone(), toll(), mana_rock("Rock", "{C}")])
            .field(A, &["Bull", "Rock", "Rock"])
            .field(B, field)
            .start();
        t.go_to_attackers();
        assert_eq!(t.options().contains(&Choice::Done), may_stay);
        assert_eq!(t.options().len(), 1 + usize::from(may_stay));
    }
}

/// Rules 508.1f to 508.1j: attackers are tapped, then everything is paid at once.
#[test]
fn paying_to_attack() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Boar", 4, 4),
        toll(),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bear", "Wolf", "Boar", "Rock", "Rock", "Rock", "Rock"])
    .field(B, &["Toll"])
    .start();
    t.go_to_attackers();
    for n in ["Bear", "Boar"] {
        let attacker = t.on_field(n);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(B),
        });
    }
    // The four mana are spoken for, so the third may not attack.
    if *t.kind() == DecisionKind::DeclareAttackers {
        assert_eq!(t.options(), [Choice::Done]);
        t.submit(Choice::Done);
    }
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{4}".into(),
            life: 0
        }
    );
    assert!(t.object("Bear").tapped);
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 14);
    assert!(t.all_on_field("Rock").iter().all(|r| t.game.object(*r).unwrap().tapped));
}

/// B11, rule 508.4: a creature that enters attacking was never declared.
#[test]
fn entering_attacking_is_not_attacking() {
    let soldier = with(creature("Soldier", 1, 1), json!({"token": true, "cost": null}));
    let leader = with(
        creature("Leader", 2, 2),
        json!({"abilities": [trigger(
            json!({"attacks": "this"}),
            json!([{"create_token": {"token": "Soldier", "count": 2, "tapped": true, "attacking": true}}]),
        )]}),
    );
    let drum = card(
        "Drum",
        json!({"types": ["enchantment"], "abilities": [
            trigger(json!({"attacks": "any"}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    );
    let mut t = game(vec![soldier, leader, drum]).field(A, &["Leader", "Drum"]).start();
    t.attack(&["Leader"]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Soldier").len(), 2);
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), t.life(B)), (21, 16));
}

/// Rule 508.4a: its controller chooses whom it attacks. Outside of combat it
/// just enters.
#[test]
fn choosing_what_an_entering_creature_attacks() {
    let ambush = instant(
        "Ambush",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}, "attacking": true, "tapped": true}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ghoul", 5, 5), kill(), ambush])
        .players(3)
        .field(A, &["Bear", "Ghoul"])
        .hand(A, &["Kill", "Ambush"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Ghoul")]);
    t.attack(&["Bear"]);
    let ghoul = Target::Object(t.game.player(A).graveyard[0]);
    t.cast(A, "Ambush", &[ghoul]);
    t.resolve();
    let attacker = t.on_field("Ghoul");
    assert_eq!(*t.kind(), DecisionKind::AttackWhat { attacker });
    t.submit(Choice::Attack {
        attacker,
        defender: Target::Player(C),
    });
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.life(C)), (18, 15));
}

/// Rules 702.90, 702.80 and 702.164: infect, wither and toxic.
#[test]
fn poison_and_withering() {
    let mut t = game(vec![
        keywords(creature("Viper", 3, 3), &["infect"]),
        with(creature("Tick", 1, 1), json!({"keywords": [{"toxic": 2}]})),
        keywords(creature("Rot", 2, 2), &["wither"]),
        creature("Giant", 5, 5),
    ])
    .field(A, &["Viper", "Tick", "Rot"])
    .field(B, &["Giant"])
    .start();
    t.attack(&["Viper", "Tick", "Rot"]);
    t.block(&[("Giant", "Rot")]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 19);
    assert_eq!(t.game.player(B).poison(), 5);
    assert_eq!(t.pt("Giant"), (3, 3));
    assert_eq!(t.object("Giant").damage, 0);
}

/// Rule 704.5c: ten poison counters.
#[test]
fn ten_poison_counters_lose() {
    let mut t = game(vec![instant(
        "Venom",
        &[],
        json!([{"poison": {"who": "each_opponent", "count": 5}}]),
    )])
    .hand(A, &["Venom", "Venom"])
    .start();
    t.cast_and_resolve(A, "Venom", &[]);
    assert_eq!(t.game.result(), None);
    t.cast_and_resolve(A, "Venom", &[]);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rules 508.1k, 508.1m, 509.1g and 509.1i: chosen creatures are attacking or
/// blocking first, with everything that this gives them, and then abilities
/// trigger. What asks for the power sees the higher one.
#[test]
fn bonuses_for_fighting_come_before_triggers() {
    let strong = |what: &str| watcher(what, json!({what: {"power_at_least": 3}}));
    let bonus = |name: &str, who: &str| {
        let gives = json!({"static": {"affects": {"all": [{"type": "creature"}, who]}, "gives": [{"add_pt": [2, 0]}]}});
        card(name, json!({"types": ["enchantment"], "abilities": [gives]}))
    };
    let mut t = game(vec![
        creature("Knight", 1, 1),
        creature("Guard", 1, 1),
        strong("attacks"),
        strong("blocks"),
        bonus("Horn", "attacking"),
        bonus("Tower", "blocking"),
    ])
    .field(A, &["Knight", "attacks", "Horn"])
    .field(B, &["Guard", "blocks", "Tower"])
    .start();
    t.attack(&["Knight"]);
    t.resolve_all();
    assert_eq!((t.pt("Knight"), t.life(A)), ((3, 1), 21));
    t.block(&[("Guard", "Knight")]);
    t.resolve_all();
    assert_eq!((t.pt("Guard"), t.life(B)), ((3, 1), 21));
}

/// Rule 506.4: a blocker that changes its controller leaves combat, and what
/// is only true of blocking creatures ends with that at once.
#[test]
fn leaving_combat_ends_what_blocking_gave() {
    let guard = with(
        creature("Guard", 1, 1),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"add_pt": [2, 0]}], "if": {"matches": ["this", "blocking"]}}}
        ]}),
    );
    let steal = instant(
        "Steal",
        &[json!({"permanent": {"type": "creature"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), guard, steal])
        .field(A, &["Bear"])
        .field(B, &["Guard"])
        .hand(A, &["Steal"])
        .start();
    t.attack(&["Bear"]);
    t.block(&[("Guard", "Bear")]);
    assert_eq!(t.pt("Guard"), (3, 1));
    t.cast_and_resolve(A, "Steal", &[t.target("Guard")]);
    assert_eq!(t.pt("Guard"), (1, 1));
}

/// Rules 509.1h, 603.10a: a creature stays blocked when its blocker is gone,
/// and what died while it attacked or blocked is remembered that way.
#[test]
fn what_died_while_fighting() {
    let lord = with(
        creature("Lord", 3, 3),
        json!({"abilities": [
            trigger(json!({"dies": {"blocks": "this"}}), json!([{"lose_life": {"who": "that_player", "amount": 1}}])),
            trigger(json!({"dies": {"attacking_player": "each_player"}}), json!([{"gain_life": {"who": "you", "amount": 5}}])),
            {"static": {"affects": "blocked", "gives": [{"add_pt": [0, 1]}]}},
            {"static": {"affects": "unblocked", "gives": [{"add_pt": [1, 0]}]}}
        ]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![
        lord,
        kill,
        creature("Bear", 2, 2),
        creature("Guard", 1, 1),
        creature("Idler", 1, 1),
    ])
    .field(A, &["Lord", "Bear"])
    .field(B, &["Guard", "Idler"])
    .hand(A, &["Kill", "Kill", "Kill"])
    .start();
    t.go_to_attackers();
    t.attack(&["Lord", "Bear"]);
    assert_eq!((t.pt("Lord"), t.pt("Bear")), ((3, 3), (2, 2)));
    t.block(&[("Guard", "Lord")]);
    assert_eq!((t.pt("Lord"), t.pt("Bear")), ((3, 4), (3, 2)));
    t.cast_and_resolve(A, "Kill", &[t.target("Idler")]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    t.cast_and_resolve(A, "Kill", &[t.target("Guard")]);
    t.resolve_all();
    assert_eq!((t.life(B), t.pt("Lord")), (19, (3, 4)));
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!(t.life(A), 25);
}
