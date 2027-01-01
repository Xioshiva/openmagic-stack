//! Battles (rule 310).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A Siege with 3 defense that gains 1 life as it enters. Its back is this.
fn siege_with(back: Json) -> Json {
    let enters = trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 1}}]));
    card(
        "Border",
        json!({"cost": "{2}", "types": ["battle"], "subtypes": ["Siege"], "defense": 3, "layout": "transform",
               "abilities": [enters], "faces": [back]}),
    )
}
/// The back is a 4/4 that gains 10 life as it enters.
fn siege() -> Json {
    let enters = trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 10}}]));
    siege_with(
        json!({"name": "Victor", "types": ["creature"], "colors": ["R"], "power": 4, "toughness": 4,
                      "abilities": [enters]}),
    )
}
fn free(c: Json) -> Json {
    with(c, json!({"cost": "{0}"}))
}
fn bolt(n: u32) -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": n}}]),
    )
}
fn defense(t: &Table) -> u32 {
    t.object("Border").counters.get("defense").copied().unwrap_or(0)
}
fn protector(t: &Table) -> Option<PlayerId> {
    t.object("Border").protector
}
fn can_attack(t: &Table, name: &str, what: Target) -> bool {
    let attacker = t.on_field(name);
    let c = Choice::Attack {
        attacker,
        defender: what,
    };
    t.options().contains(&c)
}

/// Rules 310.4b, 310.9b, 310.12a, 310.12b: it enters with its defense and its controller
/// attacks it. As the last counter goes, it is exiled and cast with the other side up.
#[test]
fn a_siege_is_defeated() {
    let mut t = game(vec![free(siege()), creature("Bear", 3, 3)])
        .field(A, &["Bear"])
        .hand(A, &["Border"])
        .start();
    t.cast_and_resolve(A, "Border", &[]);
    assert_eq!((defense(&t), protector(&t), t.life(A)), (3, Some(B), 21));
    t.attack_what(t.target("Border"), &["Bear"]);
    t.until(|t| t.asked() == "may_cast");
    assert!(t.in_exile("Border"));
    assert_eq!(t.life(B), 20);
    assert_eq!(t.options().len(), 2, "{:?}", t.options());
    let (question, cast) = (t.game.decision().unwrap(), &t.options()[0]);
    assert_eq!(t.game.question(question), "Cast Victor for free?");
    assert!(t.game.describe(cast).starts_with("Cast Victor #"));
    t.submit(t.options()[0].clone());
    let spell = t.game.stack().last().unwrap().id;
    assert_eq!(
        (t.game.name(spell).as_str(), t.game.object(spell).unwrap().side),
        ("Victor", 1)
    );
    t.resolve_all();
    assert_eq!((t.pt("Victor"), t.life(A)), ((4, 4), 31));
    // Its mana value is that of its front (rule 202.3b).
    assert_eq!(t.now("Victor").mana_value, 0);
}

/// Nobody has to cast it, and then it stays in exile.
#[test]
fn it_stays_in_exile() {
    let mut t = game(vec![siege(), bolt(3)])
        .field(A, &["Border"])
        .hand(A, &["Bolt"])
        .start();
    t.cast(A, "Bolt", &[t.target("Border")]);
    t.until(|t| t.asked() == "may_cast");
    t.no();
    t.resolve_all();
    assert!(t.in_exile("Border"));
}

/// A back that is a sorcery is cast like any other, with a target.
#[test]
fn the_other_side_is_a_sorcery() {
    let back = json!({"name": "Rout", "types": ["sorcery"], "colors": ["R"],
        "spell": {"targets": [{"what": {"player": "opponent"}}], "effects": [{"lose_life": {"who": {"target": 0}, "amount": 7}}]}});
    let mut t = game(vec![siege_with(back), bolt(5)])
        .field(A, &["Border"])
        .hand(A, &["Bolt"])
        .start();
    t.cast(A, "Bolt", &[t.target("Border")]);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!((t.life(B), t.in_graveyard(A, "Border")), (13, true));
}

/// Rule 704.5v: without its ability it goes to the graveyard, but not as long as that
/// is on the stack.
#[test]
fn a_countered_defeat() {
    let no = instant("No", &[json!({"ability": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![siege(), bolt(3), no])
        .field(A, &["Border"])
        .hand(A, &["Bolt"])
        .hand(B, &["No"])
        .start();
    t.cast(A, "Bolt", &[t.target("Border")]);
    t.resolve();
    assert_eq!((defense(&t), t.game.stack().len()), (0, 1));
    let ability = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[ability]);
    assert!(t.lives("Border"));
    t.resolve();
    assert!(t.in_graveyard(A, "Border"));
}

/// Rule 310.9c: its protector blocks for it, and nobody else.
#[test]
fn its_protector_blocks() {
    let mut t = game(vec![
        siege(),
        creature("Bear", 2, 2),
        creature("Wall", 0, 4),
        creature("Ox", 0, 4),
    ])
    .players(3)
    .field(A, &["Bear", "Border"])
    .field(B, &["Wall"])
    .field(C, &["Ox"])
    .start();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", A));
    assert_eq!(t.options(), [Choice::Player(B), Choice::Player(C)]);
    t.submit(Choice::Player(C));
    t.attack_what(t.target("Border"), &["Bear"]);
    t.go_to_blockers();
    assert_eq!(t.player_to_act(), C);
    t.block(&[("Ox", "Bear")]);
    t.to(Step::EndCombat);
    assert_eq!(defense(&t), 3);
}

/// Rule 310.9b: its protector can't attack it. Everybody else can.
#[test]
fn who_can_attack_it() {
    let bear = creature("Bear", 2, 2);
    let mut t = game(vec![siege(), bear, creature("Elk", 1, 1), creature("Fox", 1, 1)])
        .players(3)
        .field(A, &["Border", "Bear"])
        .field(B, &["Elk"])
        .field(C, &["Fox"])
        .start();
    t.submit(Choice::Player(B));
    t.go_to_attackers();
    assert!(can_attack(&t, "Bear", t.target("Border")));
    t.submit(Choice::Done);
    t.until(|t| t.player_to_act() == B && t.asked() == "declare_attackers");
    assert!(!can_attack(&t, "Elk", t.target("Border")));
    assert!(can_attack(&t, "Elk", Target::Player(A)));
    t.submit(Choice::Done);
    t.until(|t| t.player_to_act() == C && t.asked() == "declare_attackers");
    assert!(can_attack(&t, "Fox", t.target("Border")));
    t.submit(Choice::Attack {
        attacker: t.on_field("Fox"),
        defender: t.target("Border"),
    });
    t.until(|t| t.game.step() == Step::EndCombat);
    assert_eq!(defense(&t), 2);
}

/// Rules 310.11, 704.5x: another opponent protects it when its protector has left.
#[test]
fn its_protector_leaves() {
    let mut t = game(vec![siege()]).players(4).field(A, &["Border"]).start();
    t.submit(Choice::Player(C));
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", A));
    assert_eq!(t.options(), [Choice::Player(B), Choice::Player(D)]);
    t.submit(Choice::Player(D));
    assert_eq!(protector(&t), Some(D));
}

/// Rule 704.5y: somebody who protects it takes it, so another player has to.
#[test]
fn its_protector_takes_it() {
    let take = instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![siege(), take])
        .field(A, &["Border"])
        .hand(B, &["Take"])
        .start();
    assert_eq!(protector(&t), Some(B));
    t.cast(B, "Take", &[t.target("Border")]);
    t.resolve();
    assert_eq!(protector(&t), Some(A));
}

/// Rule 506.4: a battle that changes hands is not attacked any more.
#[test]
fn it_changes_hands_in_combat() {
    let take = instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![siege(), take, creature("Bear", 2, 2)])
        .players(3)
        .field(A, &["Border", "Bear"])
        .hand(C, &["Take"])
        .start();
    t.submit(Choice::Player(B));
    t.attack_what(t.target("Border"), &["Bear"]);
    t.cast(C, "Take", &[t.target("Border")]);
    t.resolve();
    assert_eq!(protector(&t), Some(B));
    t.to(Step::EndCombat);
    assert_eq!((defense(&t), t.life(B)), (3, 20));
}

/// "Creatures can't attack you or planeswalkers you control" says nothing about battles,
/// and neither does a cost to do that (rules 508.1c, 508.1h).
#[test]
fn battles_are_not_planeswalkers() {
    let calm = card(
        "Calm",
        json!({"types": ["enchantment"], "abilities": [
            {"rules_for": {"rules": [{"cant_be_attacked": {"by": "any", "planeswalkers": true}}]}},
            {"attack_cost": {"cost": "{2}", "planeswalkers": true}}
        ]}),
    );
    let mut t = game(vec![siege(), calm, creature("Bear", 2, 2)])
        .field(A, &["Border", "Bear"])
        .field(B, &["Calm"])
        .start();
    t.go_to_attackers();
    assert!(can_attack(&t, "Bear", t.target("Border")));
    assert!(!can_attack(&t, "Bear", Target::Player(B)));
    t.attack_what(t.target("Border"), &["Bear"]);
    t.to(Step::EndCombat);
    assert_eq!(defense(&t), 1);
}

/// Rule 508.1a, 509.1a: a battle that is a creature neither attacks nor blocks.
#[test]
fn a_battle_that_is_a_creature() {
    let wake = instant(
        "Wake",
        &[json!({"permanent": {"type": "battle"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [2, 2]}], "until": "forever"}}]),
    );
    let mut t = game(vec![siege(), wake, creature("Bear", 2, 2)])
        .field(A, &["Border", "Bear"])
        .hand(A, &["Wake"])
        .start();
    t.cast_and_resolve(A, "Wake", &[t.target("Border")]);
    assert_eq!(t.pt("Border"), (2, 2));
    t.go_to_attackers();
    assert!(!can_attack(&t, "Border", Target::Player(B)));
    assert!(can_attack(&t, "Bear", t.target("Border")));
}

/// Rule 120.10: what is more than its defense is excess damage.
#[test]
fn excess_damage() {
    let hit = instant(
        "Hit",
        &[json!({"permanent": {"type": "battle"}})],
        json!([{"damage": {"to": {"target": 0}, "amount": 5}}, {"gain_life": {"amount": {"excess_on": {"target": 0}}}}]),
    );
    let mut t = game(vec![siege(), hit]).field(B, &["Border"]).hand(A, &["Hit"]).start();
    t.cast(A, "Hit", &[t.target("Border")]);
    t.resolve();
    assert_eq!(t.life(A), 22);
}

/// "Deals combat damage to a player or battle" and "attacks a battle".
#[test]
fn abilities_about_battles() {
    let hits = json!({"deals_damage": {"source": "this", "to": "player_or_battle", "combat_only": true}});
    let bear = with(
        creature("Bear", 1, 1),
        json!({"abilities": [
            trigger(hits, json!([{"gain_life": {"amount": 1}}])),
            trigger(json!({"attacks_a": {"what": "this", "permanent": {"type": "battle"}}}), json!([{"gain_life": {"amount": 100}}])),
            {"static": {"affects": {"attacking_a": {"type": "battle"}}, "gives": [{"add_pt": [1, 0]}]}}
        ]}),
    );
    let mut t = game(vec![siege(), bear]).field(A, &["Border", "Bear"]).start();
    t.attack_what(t.target("Border"), &["Bear"]);
    assert_eq!(t.pt("Bear"), (2, 1));
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), defense(&t)), (121, 1));
}

/// A token that is a copy of a Siege is exiled, and nothing can be cast then.
#[test]
fn a_copy_of_a_siege() {
    let twin = instant(
        "Twin",
        &[json!({"permanent": "any"})],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    let mut t = game(vec![siege(), twin, bolt(3)])
        .field(A, &["Border"])
        .hand(A, &["Twin", "Bolt"])
        .start();
    t.cast_and_resolve(A, "Twin", &[t.target("Border")]);
    let token = *t.all_on_field("Border").iter().max().unwrap();
    let o = t.game.object(token).unwrap();
    assert_eq!((o.counters["defense"], o.protector), (3, Some(B)));
    t.cast(A, "Bolt", &[Target::Object(token)]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Border").len(), 1);
}

/// What becomes a Siege but has no other side stays in exile.
#[test]
fn a_card_that_became_a_siege() {
    let mimic = card(
        "Mimic",
        json!({"types": ["enchantment"], "abilities": [{"enters_as_copy": {"of": {"type": "battle"}}}]}),
    );
    let mut t = game(vec![siege(), mimic, bolt(3)])
        .field(A, &["Border"])
        .hand(A, &["Mimic", "Bolt"])
        .start();
    t.cast(A, "Mimic", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    let copy = *t.all_on_field("Border").iter().max().unwrap();
    t.cast(A, "Bolt", &[Target::Object(copy)]);
    t.resolve_all();
    assert!(t.in_exile("Mimic"));
}

/// Rules 310.8, 310.9a: a battle without a battle type is protected by its controller, and
/// others attack it. It is simply put into the graveyard.
#[test]
fn a_battle_without_a_type() {
    let fort = card("Fort", json!({"types": ["battle"], "defense": 2}));
    let mut t = game(vec![fort, creature("Bear", 2, 2), creature("Elk", 2, 2)])
        .field(A, &["Elk"])
        .field(B, &["Fort"])
        .start();
    assert_eq!(t.object("Fort").protector, Some(B));
    t.attack_what(t.target("Fort"), &["Elk"]);
    t.to(Step::EndCombat);
    assert!(t.in_graveyard(B, "Fort"));
}

/// Rule 310.9d: the defending player is the one that protects it.
#[test]
fn the_defending_player() {
    let bear = with(
        creature("Bear", 1, 1),
        json!({"abilities": [trigger(json!({"attacks": "this"}), json!([{"lose_life": {"who": "that_player", "amount": 3}}]))]}),
    );
    let mut t = game(vec![siege(), bear]).field(A, &["Border", "Bear"]).start();
    t.attack_what(t.target("Border"), &["Bear"]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 17));
}
