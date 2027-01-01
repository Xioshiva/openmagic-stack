//! Commander (rule 903).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

pub fn legend(name: &str, power: i32, toughness: i32) -> Json {
    with(creature(name, power, toughness), json!({"supertypes": ["legendary"]}))
}

pub fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}

/// Gains a life whenever a creature dies.
pub fn mourner() -> Json {
    card(
        "Mourner",
        json!({"types": ["enchantment"], "abilities": [
            trigger(json!({"dies": {"type": "creature"}}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    )
}

fn cast_commander(t: &mut Table, name: &str) {
    let id = t.in_command(A, name).expect("it is in the command zone");
    t.submit(Choice::Cast(id));
}

/// M1, rule 903.9a: a commander that dies really dies. Its owner may put it
/// into the command zone afterwards, so "when it dies" still happens.
#[test]
fn a_dying_commander_triggers_and_goes_back() {
    let mut t = game(vec![legend("Boss", 3, 3), kill(), mourner()])
        .commanders(A, &["Boss"])
        .hand(B, &["Kill"])
        .field(B, &["Mourner"])
        .start();
    cast_commander(&mut t, "Boss");
    t.resolve_all();
    t.cast(B, "Kill", &[t.target("Boss")]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    assert!(matches!(
        t.kind(),
        DecisionKind::CommandZone {
            to: Zone::Graveyard,
            ..
        }
    ));
    assert!(t.in_graveyard(A, "Boss"));
    t.yes();
    assert!(t.in_command(A, "Boss").is_some() && !t.in_graveyard(A, "Boss"));
    t.resolve_all();
    assert_eq!(t.life(B), 21);
}

/// Rule 903.9a: the owner is asked once each time it gets there.
#[test]
fn a_commander_may_stay_in_the_graveyard() {
    let mut t = game(vec![legend("Boss", 3, 3), kill()])
        .commanders(A, &["Boss"])
        .hand(A, &["Kill"])
        .start();
    cast_commander(&mut t, "Boss");
    t.resolve_all();
    t.cast(A, "Kill", &[t.target("Boss")]);
    t.resolve();
    t.no();
    assert!(t.in_graveyard(A, "Boss"));
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.in_graveyard(A, "Boss"));
}

/// M2, rule 903.9b: instead of a hand or library it may go to the command zone.
#[test]
fn a_returned_commander_may_go_to_the_command_zone_instead() {
    for (effect, to) in [
        (json!({"return_to_hand": {"target": 0}}), Zone::Hand),
        (json!({"put_on_library": {"what": {"target": 0}}}), Zone::Library),
        (json!({"shuffle_into_library": {"target": 0}}), Zone::Library),
    ] {
        for answer in [Choice::Yes, Choice::No] {
            let away = instant("Away", &[a_creature()], json!([effect]));
            let mut t = game(vec![legend("Boss", 3, 3), away])
                .commanders(A, &["Boss"])
                .hand(B, &["Away"])
                .start();
            cast_commander(&mut t, "Boss");
            t.resolve_all();
            t.cast(B, "Away", &[t.target("Boss")]);
            t.resolve();
            assert_eq!(t.player_to_act(), A);
            assert!(matches!(t.kind(), DecisionKind::CommandZone { to: z, .. } if *z == to));
            assert!(t.lives("Boss"), "it has not moved yet");
            t.submit(answer.clone());
            let back = answer == Choice::Yes;
            assert_eq!(t.in_command(A, "Boss").is_some(), back);
            assert_eq!(t.holds(A, "Boss"), !back && to == Zone::Hand);
            assert_eq!(
                t.game.player(A).library.len(),
                10 + usize::from(!back && to == Zone::Library)
            );
        }
    }
}

/// M3, rule 903.8: {2} more for each earlier time it was cast from the command zone.
#[test]
fn casting_a_commander_again_costs_more() {
    let boss = with(legend("Boss", 3, 3), json!({"cost": "{1}{R}"}));
    let mut t = game(vec![boss, kill(), mana_rock("Rock", "{R}")])
        .commanders(A, &["Boss"])
        .field(A, &["Rock"; 11])
        .hand(A, &["Kill", "Kill", "Kill"])
        .start();
    for cost in ["{1}{R}", "{3}{R}"] {
        cast_commander(&mut t, "Boss");
        assert_eq!(
            *t.kind(),
            DecisionKind::PayMana {
                cost: cost.into(),
                life: 0
            }
        );
        t.submit(Choice::AutoPay);
        t.resolve_all();
        t.cast(A, "Kill", &[t.target("Boss")]);
        t.resolve();
        t.yes();
    }
    // Two and four of the eleven are used, and the next time costs six.
    assert_eq!(t.game.view(A).players[0].commanders[0].casts, 2);
    let boss = t.in_command(A, "Boss").unwrap();
    assert!(!t.options().contains(&Choice::Cast(boss)));
}

/// M4, rule 903.10a: only combat damage of the same commander counts.
#[test]
fn commander_damage() {
    let boss = with(
        legend("Boss", 10, 10),
        json!({"keywords": ["haste"], "abilities": [{"activated": {
            "cost": [], "do": {"effects": [{"damage": {"amount": 5, "to": "each_opponent"}}]}
        }}]}),
    );
    let mut t = game(vec![boss, creature("Helper", 1, 1)])
        .commanders(A, &["Boss"])
        .field(A, &["Helper"])
        .life(B, 60)
        .start();
    cast_commander(&mut t, "Boss");
    t.resolve_all();
    t.activate(A, "Boss", &[]);
    t.resolve_all();
    t.attack(&["Boss", "Helper"]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Boss"]);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.life(B), 60 - 5 - 21);
    assert_eq!(t.game.commanders()[0].damage, [0, 20]);
    t.attack(&["Boss"]);
    t.until(|_| false);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
    assert!(t.log.contains(&Event::PlayerLost {
        player: B,
        reason: LossReason::CommanderDamage
    }));
}

/// Rule 903.12h: in formats without that rule, any amount of it does nothing special.
#[test]
fn no_commander_damage() {
    let mut t = game(vec![with(legend("Boss", 30, 30), json!({"keywords": ["haste"]}))])
        .config(GameConfig {
            commander_damage: 0,
            ..GameConfig::default()
        })
        .commanders(A, &["Boss"])
        .life(B, 60)
        .start();
    cast_commander(&mut t, "Boss");
    t.resolve_all();
    t.attack(&["Boss"]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(B), t.game.result()), (30, None));
}

/// The Oathbreaker format: a planeswalker with an instant or sorcery as its signature
/// spell, which its owner can only cast while they control the planeswalker.
fn oathbreaker() -> Vec<Json> {
    vec![
        card(
            "Walker",
            json!({"types": ["planeswalker"], "supertypes": ["legendary"], "loyalty": 3}),
        ),
        instant(
            "Zap",
            &[json!("any_target")],
            json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
        ),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
        instant(
            "Away",
            &[json!({"permanent": "any"})],
            json!([{"destroy": {"target": 0}}]),
        ),
    ]
}

#[test]
fn a_signature_spell_needs_its_planeswalker() {
    let mut t = game(oathbreaker())
        .commanders(A, &["Walker", "Zap"])
        .hand(B, &["Away"])
        .start();
    assert!(!t.castable("Zap"));
    cast_commander(&mut t, "Walker");
    t.resolve_all();
    assert!(t.castable("Zap"));
    // It is back in the command zone at once, without a question, and costs more.
    let spell = t.in_command(A, "Zap").unwrap();
    t.submit(Choice::Cast(spell));
    t.announce(&[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 19);
    assert!(t.in_command(A, "Zap").is_some() && !t.in_graveyard(A, "Zap"));
    t.cast(B, "Away", &[t.target("Walker")]);
    t.resolve();
    t.yes();
    t.give_priority(A);
    assert!(t.in_command(A, "Walker").is_some() && !t.castable("Zap"));
}

#[test]
fn a_countered_signature_spell_goes_back() {
    let mut t = game(oathbreaker())
        .commanders(A, &["Walker", "Zap"])
        .hand(B, &["No"])
        .start();
    cast_commander(&mut t, "Walker");
    t.resolve_all();
    let spell = t.in_command(A, "Zap").unwrap();
    t.submit(Choice::Cast(spell));
    t.announce(&[Target::Player(B)]);
    let zap = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[zap]);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    assert!(t.in_command(A, "Zap").is_some());
}

/// Rule 903.6: it starts face up in the command zone and is not in the deck.
#[test]
fn a_commander_starts_in_the_command_zone() {
    let mut db = CardDb::new();
    let boss: CardDef = serde_json::from_value(legend("Boss", 3, 3)).unwrap();
    db.add(boss).unwrap();
    db.add(serde_json::from_value(json!({"name": "Pebble", "types": ["land"]})).unwrap())
        .unwrap();
    let decks = vec![vec![("Pebble".to_string(), 99)]; 4];
    let bosses = vec![vec!["Boss".to_string()]; 4];
    let g = Game::with_commanders(db.into(), GameConfig::commander(), &decks, &bosses, 5).unwrap();
    for p in &g.view(B).players {
        assert_eq!((p.life, p.library_size, p.hand_size), (40, 92, 7));
        assert_eq!(p.command.len(), 1);
        assert!(p.command[0].commander && p.commanders[0].object == Some(p.command[0].id));
    }
}

/// Rules 604.3, 903.4: colours from an ability that defines them count for the
/// colour identity. Words such as "in any combination of colours" do not, for
/// they are no mana symbols.
#[test]
fn colour_identity_comes_from_symbols_and_defined_colours() {
    let identity = |fields: Json| {
        let def: CardDef = serde_json::from_value(card("Card", fields)).unwrap();
        def.color_identity().len()
    };
    let all = json!(["W", "U", "B", "R", "G"]);
    let defines = json!({"static": {"affects": "this", "gives": [{"set_colors": all}]}});
    let courier = json!({"types": ["artifact", "creature"], "power": 3, "toughness": 3, "abilities": [defines]});
    assert_eq!(identity(courier), 5);
    let colors = ["{W}", "{U}", "{B}", "{R}", "{G}"];
    let pairs: Vec<String> = (0..5)
        .flat_map(|i| (i..5).map(move |j| format!("{}{}", colors[i], colors[j])))
        .collect();
    for mana in [json!(colors), json!(pairs)] {
        let spell = json!({"types": ["instant"], "spell": {"effects": [{"add_mana": {"mana": mana}}]}});
        assert_eq!(identity(spell), 0);
    }
}

/// "Creatures you control get +1/+1 for each time you've cast your commander
/// from the command zone this game": as soon as it was cast (rule 601.2i).
#[test]
fn a_bonus_for_each_time_it_was_cast() {
    let badge = card(
        "Badge",
        json!({"types": ["enchantment"], "abilities": [{"static": {
            "affects": {"all": [{"type": "creature"}, {"controller": "you"}]},
            "gives": [{"add_pt": [{"tally": {"of": "commander_casts"}}, 0]}]}}]}),
    );
    let mut t = game(vec![badge, legend("Boss", 2, 2), creature("Bear", 2, 2)])
        .commanders(A, &["Boss"])
        .field(A, &["Badge", "Bear"])
        .start();
    assert_eq!(t.pt("Bear"), (2, 2));
    cast_commander(&mut t, "Boss");
    assert_eq!(t.pt("Bear"), (3, 2));
    t.resolve_all();
    assert_eq!((t.pt("Bear"), t.pt("Boss")), ((3, 2), (3, 2)));
}
