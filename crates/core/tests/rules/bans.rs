//! Rules for players, emblems, cards that are exiled until something leaves and
//! extra phases, mixed with older rules (101, 104, 500, 610.3, 702).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// An enchantment with rules for some players.
fn rule(name: &str, who: &str, rules: Json) -> Json {
    enchantment(name, json!([{"rules_for": {"who": who, "rules": rules}}]))
}
fn on_target(name: &str, effect: &str) -> Json {
    instant(name, &[json!({"permanent": "any"})], json!([{ effect: {"target": 0} }]))
}
fn hurt(name: &str, amount: u32) -> Json {
    instant(
        name,
        &[json!("any_target")],
        json!([{"damage": {"amount": amount, "to": {"target": 0}}}]),
    )
}
/// "When this enters, exile target nonland permanent until this leaves."
fn jail() -> Json {
    let enters = json!({"triggered": {"when": {"enters": "this"}, "do": {
        "targets": [{"what": {"permanent": {"not": {"type": "land"}}}}],
        "effects": [{"exile_until_leaves": {"target": 0}}]
    }}});
    enchantment("Jail", json!([enters]))
}
/// Casts the Jail and exiles this.
fn lock_up(t: &mut Table, what: Target) {
    t.cast(A, "Jail", &[]);
    t.resolve();
    if t.asked() != "priority" {
        t.submit(Choice::Target(what));
    }
    t.resolve_all();
}
fn library(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).library.len()
}

// ---- Losing and winning ----

/// "If you control a creature, damage that would reduce your life total to less
/// than 1 reduces it to 1 instead." The damage is dealt all the same, and the
/// creature that dies from the same damage was there.
#[test]
fn damage_that_leaves_one_life() {
    let shrine = enchantment(
        "Shrine",
        json!([{"rules_for": {"rules": ["survive_damage"], "if": {"at_least": [{"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}, 1]}}}]),
    );
    let bat = keywords(creature("Bat", 5, 5), &["lifelink"]);
    let owl = with(bat.clone(), json!({"name": "Owl"}));
    let mut t = game(vec![shrine, bat, owl, creature("Bear", 2, 2), hurt("Bolt", 3)])
        .field(B, &["Shrine", "Bear"])
        .field(A, &["Bat", "Owl"])
        .hand(A, &["Bolt"])
        .life(B, 3)
        .start();
    t.attack(&["Bat", "Owl"]);
    t.block(&[("Bear", "Bat")]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(A), t.lives("Bear")), (1, 30, false));
    t.cast_and_resolve(A, "Bolt", &[Target::Player(B)]);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rule 119.3: losing life is no damage, so it is not stopped.
#[test]
fn losing_life_is_not_damage() {
    let shrine = rule("Shrine", "you", json!(["survive_damage"]));
    let drain = instant(
        "Drain",
        &[],
        json!([{"lose_life": {"who": "each_opponent", "amount": 5}}]),
    );
    let mut t = game(vec![shrine, drain])
        .field(B, &["Shrine"])
        .hand(A, &["Drain"])
        .life(B, 3)
        .start();
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rules 704.5b, 704.5c, 704.6c: when the rule ends, a player with ten poison
/// or no life loses. Having drawn from an empty library some time ago is
/// forgotten.
#[test]
fn when_the_rule_ends() {
    let angel = || rule("Angel", "you", json!(["cant_lose"]));
    let draw = instant("Draw", &[], json!([{"draw": {"who": "each_opponent"}}]));
    let poison = instant(
        "Poison",
        &[],
        json!([{"poison": {"who": "each_opponent", "count": 10}}]),
    );
    for (spell, lost) in [("Draw", false), ("Poison", true), ("Bolt", true)] {
        let cards = vec![
            angel(),
            draw.clone(),
            poison.clone(),
            hurt("Bolt", 30),
            on_target("Kill", "destroy"),
        ];
        let mut t = game(cards)
            .field(B, &["Angel"])
            .hand(A, &[spell, "Kill"])
            .library_size(B, 0)
            .start();
        let aim = [Target::Player(B)];
        t.cast_and_resolve(A, spell, if spell == "Bolt" { &aim } else { &[] });
        assert_eq!(t.game.result(), None);
        let angel = t.target("Angel");
        t.cast_and_resolve(A, "Kill", &[angel]);
        assert_eq!(t.game.result().is_some(), lost, "{spell}");
    }
}

/// Rule 104.3a: conceding works whatever a card says. Rule 104.2a: who is left
/// alone wins, although that player "can't win the game".
#[test]
fn leaving_and_staying_whatever_cards_say() {
    let cards = vec![
        rule("Angel", "you", json!(["cant_lose"])),
        rule("Doom", "each_player", json!(["cant_win"])),
    ];
    let mut t = game(cards).players(3).field(B, &["Angel"]).field(A, &["Doom"]).start();
    t.leave(B);
    assert_eq!((t.game.player(B).lost, t.game.result()), (true, None));
    t.leave(C);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

// ---- Targets ----

/// Rules 608.2b, 702.11c: a target that gets hexproof in the meantime is no
/// legal target any more. The other target is hit.
#[test]
fn hexproof_in_response() {
    let twice = instant(
        "Twice",
        &[json!({"player": "any"}), a_creature()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}, {"damage": {"amount": 1, "to": {"target": 1}}}]),
    );
    let veil = instant("Veil", &[], json!([{"rules_for": {"rules": ["hexproof"]}}]));
    let mut t = game(vec![twice, veil, creature("Bear", 2, 2)])
        .hand(A, &["Twice"])
        .hand(B, &["Veil"])
        .field(B, &["Bear"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Twice", &[Target::Player(B), bear]);
    t.cast(B, "Veil", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Bear").damage), (20, 1));
}

/// Rule 702.16e: damage from a red creature to a player with protection from
/// red is prevented, so nothing that waits for damage happens.
#[test]
fn a_protected_player_in_combat() {
    let imp = with(
        keywords(creature("Imp", 3, 3), &["lifelink"]),
        json!({"colors": ["R"], "abilities": [
            trigger(json!({"deals_damage": {"source": "this", "to": "player"}}), json!([{"draw": {}}]))]}),
    );
    let coat = rule("Coat", "you", json!([{"protection": {"color": "R"}}]));
    let mut t = game(vec![imp, coat, creature("Bear", 2, 2)])
        .field(A, &["Imp", "Bear"])
        .field(B, &["Coat"])
        .start();
    let before = library(&t, A);
    t.attack(&["Imp", "Bear"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B), library(&t, A)), (20, 18, before));
}

// ---- What players may not do ----

/// Rule 109.2: "abilities of creatures" are those of permanents. A creature
/// card in the hand can still be cycled.
#[test]
fn creatures_are_on_the_battlefield() {
    let totem = rule(
        "Totem",
        "each_player",
        json!([{"cant_activate": {"what": {"type": "creature"}, "mana": true}}]),
    );
    let whale = with(
        creature("Whale", 6, 6),
        json!({"abilities": [
            {"activated": {"cost": ["discard_this"], "from": "hand", "cycling": true, "do": {"effects": [{"draw": {}}]}}},
            {"activated": {"cost": [], "do": {"effects": [{"draw": {}}]}}}]}),
    );
    let mut t = game(vec![totem, whale])
        .field(A, &["Whale", "Totem"])
        .hand(A, &["Whale"])
        .start();
    t.give_priority(A);
    let field = t.on_field("Whale");
    let all = t.options().iter().filter_map(|c| match c {
        Choice::Activate { object, .. } => Some(*object),
        _ => None,
    });
    let all: Vec<_> = all.collect();
    assert_eq!(all.len(), 1);
    assert_ne!(all[0], field);
}

/// "Players can cast spells only during their own turns" and "opponents can't
/// cast spells from anywhere other than their hands", with a commander.
#[test]
fn when_and_from_where() {
    let city = enchantment(
        "City",
        json!([{"rules_for": {"who": "each_player", "rules": [{"cant_cast": {}}], "if": {"not": {"turn_of": "that_player"}}}}]),
    );
    let judge = rule(
        "Judge",
        "each_opponent",
        json!([{"cant_cast": {"from": ["library", "graveyard", "exile", "command"]}}]),
    );
    let queen = with(
        creature("Queen", 2, 2),
        json!({"supertypes": ["legendary"], "keywords": ["flash"]}),
    );
    let zap = with(
        instant("Zap", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"flashback": [{"pay_life": 1}]}),
    );
    let mut t = game(vec![city, judge, queen, zap, on_target("Kill", "destroy")])
        .commanders(B, &["Queen"])
        .field(A, &["City", "Judge"])
        .hand(B, &["Zap"])
        .hand(A, &["Kill"])
        .start();
    let can = |t: &mut Table| {
        t.give_priority(B);
        let commander = t.in_command(B, "Queen").unwrap();
        let commander = t.options().contains(&Choice::Cast(commander));
        let mine = t.game.view(B).hand.iter().map(|c| c.id).collect::<Vec<_>>();
        let hand = t
            .options()
            .iter()
            .any(|c| matches!(c, Choice::Cast(id) if mine.contains(id)));
        (hand, commander)
    };
    assert_eq!(can(&mut t), (false, false));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(can(&mut t), (true, false));
    t.cast_and_resolve(B, "Zap", &[]);
    let ways = t.ways("Zap");
    assert_eq!(ways.len(), 0, "not from the graveyard: {ways:?}");
}

/// Rules 101.2, 601.2, 707.10: one spell each turn. One that was countered
/// counts, one that came before the enchantment too, and a copy does not.
#[test]
fn one_spell_each_turn() {
    let law = rule("Law", "each_player", json!([{"cant_cast": {"limit": 1}}]));
    let sip = instant("Sip", &[], json!([{"gain_life": {"amount": 1}}]));
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let bring = json!({"triggered": {"when": {"enters": "this"}, "do": {"effects": [{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "enchantment"}}}}}]}}});
    let ram = with(creature("Ram", 2, 2), json!({"abilities": [bring]}));
    let mut t = game(vec![law, sip, no, ram])
        .hand(A, &["Ram", "Law", "Sip"])
        .hand(B, &["No", "Sip"])
        .start();
    assert!(t.castable("Sip"));
    t.cast_and_resolve(A, "Ram", &[]);
    t.resolve_all();
    assert!(t.lives("Law") && !t.castable("Sip"), "the Ram was cast this turn");
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Sip", &[]);
    let sip = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[sip]);
    t.give_priority(B);
    assert!(!t.castable("Sip"));
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

// ---- Exiled until something leaves ----

/// Rule 610.3: the card comes back after the jail and everything else that was
/// destroyed with it, so it survives.
#[test]
fn a_jail_that_is_destroyed_with_the_rest() {
    let wrath = instant("Wrath", &[], json!([{"destroy": {"each": "any"}}]));
    let mut t = game(vec![jail(), wrath, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .field(B, &["Bear", "Ox"])
        .hand(A, &["Jail", "Wrath"])
        .start();
    let bear = t.target("Bear");
    lock_up(&mut t, bear);
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!((t.lives("Bear"), t.lives("Ox"), t.lives("Jail")), (true, false, false));
}

/// Rules 610.3, 611.2: the end of the exile is not an ability of the jail. It
/// stays without abilities, as a copy and with another player.
#[test]
fn a_jail_that_changes() {
    let change = instant(
        "Change",
        &[json!({"permanent": "any"}), json!({"permanent": "any"})],
        json!([
            {"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities", "gain_control"], "until": "forever"}},
            {"become_copy": {"what": {"target": 0}, "of": {"target": 1}}}
        ]),
    );
    let mut t = game(vec![
        jail(),
        change,
        on_target("Kill", "destroy"),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ])
    .field(B, &["Bear", "Ox"])
    .hand(A, &["Jail"])
    .hand(B, &["Change", "Kill"])
    .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    lock_up(&mut t, bear);
    let jail = t.target("Jail");
    t.cast_and_resolve(B, "Change", &[jail, ox]);
    assert!(!t.lives("Bear") && t.all_on_field("Ox").len() == 2);
    t.cast_and_resolve(B, "Kill", &[jail]);
    assert!(t.lives("Bear"));
}

/// Rules 610.3, 903.9a: a commander that went to the command zone in the
/// meantime stays there.
#[test]
fn a_commander_in_jail() {
    let queen = with(creature("Queen", 2, 2), json!({"supertypes": ["legendary"]}));
    for moves in [true, false] {
        let mut t = game(vec![jail(), queen.clone(), on_target("Kill", "destroy")])
            .commanders(B, &["Queen"])
            .hand(A, &["Jail", "Kill"])
            .start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast_commander(B, "Queen");
        t.resolve();
        t.go_to_turn(3, Step::PrecombatMain);
        t.cast(A, "Jail", &[]);
        t.resolve();
        let queen = t.target("Queen");
        t.submit(Choice::Target(queen));
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("command_zone", B));
        t.submit(if moves { Choice::Yes } else { Choice::No });
        let jail = t.target("Jail");
        t.cast_and_resolve(A, "Kill", &[jail]);
        assert_eq!((t.in_command(B, "Queen").is_some(), t.lives("Queen")), (moves, !moves));
    }
}

/// Rules 303.4f, 610.3, 614.12: an Aura that comes back is attached to what its
/// owner chooses, and a permanent that asks something asks again.
#[test]
fn an_aura_in_jail() {
    let wings = json!({"name": "Wings", "cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
        "abilities": [{"as_enters": [{"choose": {"what": "color"}}]}, {"static": {"affects": "host", "gives": [{"chosen": "set_color"}]}}]});
    let mut t = game(vec![
        jail(),
        wings,
        on_target("Kill", "destroy"),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ])
    .field(A, &["Ox"])
    .field(B, &["Bear"])
    .hand(B, &["Wings"])
    .hand(A, &["Jail", "Kill"])
    .start();
    let bear = t.target("Bear");
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Wings", &[bear]);
    t.resolve();
    t.submit(Choice::Color(Color::R));
    t.go_to_turn(3, Step::PrecombatMain);
    let wings = t.target("Wings");
    lock_up(&mut t, wings);
    let jail = t.target("Jail");
    t.cast(A, "Kill", &[jail]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", B));
    t.submit(Choice::Color(Color::U));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("attach_to", B));
    let ox = Choice::Object(t.on_field("Ox"));
    t.submit(ox);
    assert_eq!(t.now("Ox").colors, [Color::U].into());
    assert!(t.now("Bear").colors.is_empty());
}

/// Rule 800.4a: the jail leaves with its owner, so the card comes back.
#[test]
fn the_jailer_leaves_the_game() {
    let mut t = game(vec![jail(), creature("Bear", 2, 2)])
        .players(3)
        .field(B, &["Bear"])
        .hand(A, &["Jail"])
        .start();
    let bear = t.target("Bear");
    lock_up(&mut t, bear);
    assert!(!t.lives("Bear"));
    t.leave(A);
    t.whatever();
    assert!(t.lives("Bear"));
    assert_eq!(t.now("Bear").controller, B);
}

/// Rules 400.7, 607.2a: after leaving and coming back the jail is a new object.
/// It lets the first card go and can take another one.
#[test]
fn a_jail_that_comes_back() {
    let blink = instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![jail(), blink, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .field(B, &["Bear", "Ox"])
        .hand(A, &["Jail", "Blink"])
        .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    lock_up(&mut t, bear);
    let jail = t.target("Jail");
    t.cast(A, "Blink", &[jail]);
    t.resolve();
    assert!(t.lives("Bear"), "it is back before the new ability has its target");
    t.submit(Choice::Target(ox));
    t.resolve_all();
    assert_eq!((t.lives("Bear"), t.lives("Ox"), t.lives("Jail")), (true, false, true));
}

// ---- Emblems ----

/// Rules 114, 613: an emblem counts creatures that its owner controls now, and
/// is gone when its owner leaves the game.
#[test]
fn an_emblem_and_a_stolen_creature() {
    let pledge = instant(
        "Pledge",
        &[],
        json!([{"emblem": {"abilities": [
            {"static": {"affects": {"all": [{"type": "creature"}, {"controller": "you"}]}, "gives": [{"add_pt": [1, 1]}]}},
            {"static": {"affects": {"all": [{"type": "creature"}, {"controller": "opponent"}]}, "gives": [{"add_pt": [-1, -1]}]}}
        ], "text": "Yours are bigger."}}]),
    );
    let take = instant(
        "Take",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut t = game(vec![pledge, take, creature("Bear", 2, 2)])
        .players(3)
        .hand(A, &["Pledge", "Take"])
        .field(B, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Pledge", &[]);
    assert_eq!(t.pt("Bear"), (1, 1));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Take", &[bear]);
    assert_eq!(t.pt("Bear"), (3, 3));
    t.leave(A);
    assert_eq!((t.pt("Bear"), t.now("Bear").controller), ((2, 2), B));
}

// ---- Phases ----

/// Rules 500.8, 508.1a, 506.1: "whenever this attacks for the first time each
/// turn, untap it. After this phase there is an additional combat phase."
#[test]
fn a_second_combat_phase() {
    let angel = with(
        creature("Angel", 3, 3),
        json!({"abilities": [{"triggered": {"when": {"attacks": "this"}, "nth": 1, "do": {
            "effects": [{"untap": "this"}, {"extra_phases": ["combat"]}]}}}]}),
    );
    let mut t = game(vec![angel, creature("Bear", 2, 2)])
        .field(A, &["Angel", "Bear"])
        .start();
    t.attack(&["Angel", "Bear"]);
    t.resolve_all();
    t.until(|t| t.asked() == "declare_attackers");
    assert_eq!(t.life(B), 15);
    let bear = t.on_field("Bear");
    let offered = t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Attack { attacker, .. } if *attacker == bear));
    assert!(!offered, "the Bear is still tapped");
    t.attack(&["Angel"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 12);
    t.to(Step::End);
    assert_eq!(t.life(B), 12);
}

/// Rules 500.11, 502.3, 614.10: a skipped untap step is not "its controller's
/// next untap step", and no stun counter is removed in it.
#[test]
fn skipping_the_untap_step_of_a_held_creature() {
    let hold = instant(
        "Hold",
        &[a_creature()],
        json!([{"tap": {"target": 0}}, {"stays_tapped": {"target": 0}}, {"skip_step": {"who": "each_opponent", "step": "untap"}}]),
    );
    let mut t = game(vec![hold, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Hold"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Hold", &[bear]);
    for (turn, tapped) in [(2, true), (4, true), (6, false)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!(t.object("Bear").tapped, tapped, "turn {turn}");
    }
}

// ---- Life and counters ----

/// Rules 119.5, 614.1a, 701.12c: setting and exchanging life totals is gaining
/// and losing life, so it can be doubled or impossible.
#[test]
fn setting_life_with_other_rules() {
    let set = |name: &str, to: u32| instant(name, &[], json!([{"set_life": {"who": "you", "to": to}}]));
    let swap = instant("Swap", &[], json!([{"exchange_life": ["you", "each_opponent"]}]));
    let twice = enchantment("Twice", json!([{"change_life_gain": {"who": "you", "times": 2}}]));
    let cards = || {
        vec![
            set("Ten", 10),
            set("Thirty", 30),
            swap.clone(),
            twice.clone(),
            rule("Firm", "you", json!(["cant_lose_life"])),
        ]
    };
    for (spell, field, lives) in [
        ("Thirty", vec![], (30, 14)),
        ("Thirty", vec!["Twice"], (40, 14)),
        ("Ten", vec!["Firm"], (20, 14)),
        ("Swap", vec!["Twice"], (14, 20)),
        ("Swap", vec!["Firm"], (20, 14)),
    ] {
        let mut t = game(cards()).field(A, &field).hand(A, &[spell]).life(B, 14).start();
        t.cast_and_resolve(A, spell, &[]);
        assert_eq!((t.life(A), t.life(B)), lives, "{spell} {field:?}");
    }
    let mut t = game(cards())
        .field(A, &["Twice"])
        .hand(A, &["Swap"])
        .life(A, 10)
        .life(B, 14)
        .start();
    t.cast_and_resolve(A, "Swap", &[]);
    assert_eq!((t.life(A), t.life(B)), (18, 10));
}

/// Rules 107.4f, 118.3b, 119.4, 119.8: who cannot lose life cannot pay any, for
/// Phyrexian mana, costs or as a land enters. Paying 0 life is possible.
#[test]
fn paying_life_that_cannot_be_lost() {
    let wish = json!({"name": "Wish", "cost": "{B/P}", "types": ["instant"], "spell": {"effects": [{"draw": {}}]}});
    let spring = json!({"name": "Spring", "types": ["land"], "abilities": [{"as_enters": [
        {"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": true}}]}}
    ]}]});
    let well = |name: &str, life: u32| {
        card(
            name,
            json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [{"pay_life": life}], "do": {"effects": [{"draw": {}}]}}}]}),
        )
    };
    let firm = rule("Firm", "you", json!(["cant_lose_life"]));
    let mut t = game(vec![wish, spring, well("Well", 1), well("Spa", 0), firm])
        .field(A, &["Firm", "Well", "Spa"])
        .hand(A, &["Wish", "Spring"])
        .start();
    assert!(!t.castable("Wish"));
    assert_eq!((t.activations("Well").len(), t.activations("Spa").len()), (0, 1));
    let id = t.game.view(A).hand.iter().find(|c| c.now.name == "Spring").unwrap().id;
    t.submit(Choice::PlayLand(id));
    assert_eq!(t.asked(), "priority");
    assert!(t.object("Spring").tapped);
}

/// Rules 120.3b, 702.90b, 702.164c: infect and toxic do nothing to a player who
/// cannot get counters. The damage is dealt, but it does not cost life either.
#[test]
fn poison_for_a_player_without_counters() {
    let rule = rule("Clean", "you", json!(["cant_get_counters"]));
    let imp = keywords(creature("Imp", 3, 3), &["infect", "lifelink"]);
    let mite = with(creature("Mite", 2, 2), json!({"keywords": [{"toxic": 1}]}));
    let mut t = game(vec![rule, imp, mite])
        .field(A, &["Imp", "Mite"])
        .field(B, &["Clean"])
        .start();
    t.attack(&["Imp", "Mite"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B), t.game.player(B).poison()), (23, 18, 0));
}

/// Rules 604.1, 500.1: a rule that depends on the step begins and ends with it.
#[test]
#[ignore = "engine: a rule that depends on the step is not noticed as the step begins"]
fn a_ban_during_combat() {
    let calm = enchantment(
        "Calm",
        json!([{"rules_for": {"who": "each_player", "rules": [{"cant_cast": {}}], "if": {"during": [
            "begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"
        ]}}}]),
    );
    let mut t = game(vec![
        calm,
        instant("Song", &[], json!([{"gain_life": {"amount": 1}}])),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Calm", "Bear"])
    .hand(A, &["Song"])
    .start();
    for (step, can) in [
        (Step::PrecombatMain, true),
        (Step::BeginCombat, false),
        (Step::DeclareAttackers, false),
        (Step::CombatDamage, false),
        (Step::EndCombat, false),
        (Step::PostcombatMain, true),
        (Step::End, true),
    ] {
        if step == Step::DeclareAttackers {
            t.attack(&["Bear"]);
        }
        t.to(step);
        t.give_priority(A);
        assert_eq!(t.castable("Song"), can, "{step:?}");
    }
}
