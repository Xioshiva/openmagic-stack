//! Rules that only a few, mostly old, cards need: haunt, landwalk that does not count, mana symbols,
//! losing and gaining control, abilities of exiled cards and emblems, regenerating "this way", open
//! hands, and spells that can't be copied.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn given(c: Json, gives: Json) -> Json {
    with(
        c,
        json!({"abilities": [{"static": {"affects": "this", "gives": gives}}]}),
    )
}
fn law(name: &str, who: &str, rule: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": who, "rules": [rule]}}]}),
    )
}
fn bolt() -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    )
}
fn blockable(t: &mut Table, attacker: &str) -> bool {
    t.attack(&[attacker]);
    t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
    t.asked() == "declare_blockers"
}

/// Rule 702.55: it is exiled as it dies, and its ability works from there.
#[test]
fn a_creature_that_haunts() {
    let thrull = with(
        creature("Thrull", 1, 1),
        json!({"keywords": ["haunt"], "abilities": [
            trigger(json!({"enters": "this"}), json!([{"gain_life": {"amount": 2}}])),
            {"triggered": {"when": {"dies": "host"}, "from": "exile", "do": {"effects": [{"gain_life": {"amount": 2}}]}}}]}),
    );
    let mut t = game(vec![thrull, bolt(), creature("Bear", 2, 2), creature("Ox", 3, 3)])
        .hand(A, &["Thrull", "Bolt", "Bolt", "Bolt"])
        .field(B, &["Bear", "Ox"])
        .start();
    t.cast(A, "Thrull", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    let it = t.target("Thrull");
    t.cast(A, "Bolt", &[it]);
    t.resolve();
    let bear = t.target("Bear");
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    assert!(t.in_exile("Thrull") && t.life(A) == 22);
    // Another creature is not what it haunts.
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Bolt", &[ox]);
    t.resolve_all();
    assert!(!t.lives("Ox") && t.life(A) == 22);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Bolt", &[bear]);
    t.resolve_all();
    assert_eq!(t.life(A), 24);
}

/// A spell haunts only after it has resolved.
#[test]
fn a_spell_that_haunts() {
    for countered in [false, true] {
        let hymn = with(
            instant("Hymn", &[], json!([{"gain_life": {"amount": 1}}])),
            json!({"keywords": ["haunt"], "abilities": [
                {"triggered": {"when": {"dies": "host"}, "from": "exile", "do": {"effects": [{"gain_life": {"amount": 5}}]}}}]}),
        );
        let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
        let mut t = game(vec![hymn, no, bolt(), creature("Bear", 2, 2)])
            .hand(A, &["Hymn", "Bolt"])
            .hand(B, &["No"])
            .field(B, &["Bear"])
            .start();
        t.cast(A, "Hymn", &[]);
        if countered {
            let hymn = Target::Object(t.game.stack()[0].id);
            t.cast(B, "No", &[hymn]);
            t.resolve();
            t.resolve_all();
            assert!(t.in_graveyard(A, "Hymn") && t.life(A) == 20);
            continue;
        }
        t.resolve();
        t.submit(Choice::Target(t.target("Bear")));
        t.resolve_all();
        assert!(t.in_exile("Hymn"));
        let bear = t.target("Bear");
        t.cast_and_resolve(A, "Bolt", &[bear]);
        t.resolve_all();
        assert_eq!(t.life(A), 26);
    }
}

/// Rule 702.14: "creatures with islandwalk can be blocked as though they didn't have islandwalk" is only
/// about that kind, and a blocker that ignores landwalk is only about itself.
#[test]
fn landwalk_that_does_not_count() {
    let land = |name: &str, kind: &str| json!({"name": name, "types": ["land"], "subtypes": [kind]});
    let walker = |kinds: &[&str]| {
        let all: Vec<Json> = kinds.iter().map(|k| json!({"landwalk": {"subtype": k}})).collect();
        with(creature("Walker", 1, 1), json!({"keywords": all}))
    };
    let undertow = |only: Json| {
        card(
            "Undertow",
            json!({"types": ["enchantment"], "abilities": [
                {"static": {"affects": {"type": "creature"}, "gives": [{"combat": {"walks_in_vain": only}}]}}]}),
        )
    };
    let island = json!({"subtype": "Island"});
    let guard = given(creature("Guard", 0, 4), json!([{"combat": "blocks_walkers"}]));
    for (kinds, only, blocker, expected) in [
        (vec!["Island"], island.clone(), "Wall", true),
        (vec!["Swamp"], island.clone(), "Wall", false),
        (vec!["Island", "Swamp"], island.clone(), "Wall", false),
        (vec!["Island", "Swamp"], Json::Null, "Wall", true),
        (vec!["Forest"], island.clone(), "Wall", true),
        (vec!["Swamp"], island, "Guard", true),
    ] {
        let mut t = game(vec![
            walker(&kinds),
            undertow(only),
            land("Sea", "Island"),
            land("Bog", "Swamp"),
            creature("Wall", 0, 4),
            guard.clone(),
        ])
        .field(A, &["Walker"])
        .field(B, &["Undertow", "Sea", "Bog", blocker])
        .start();
        assert_eq!(blockable(&mut t, "Walker"), expected, "{kinds:?} {blocker}");
    }
}

/// "As though it had shadow": the mark lets it block those with shadow, and it still blocks others.
#[test]
fn blocking_shadows() {
    for (attacker, expected) in [("Shade", true), ("Bear", true)] {
        let mut t = game(vec![
            keywords(creature("Shade", 1, 1), &["shadow"]),
            creature("Bear", 2, 2),
            given(creature("Dryad", 2, 2), json!([{"mark": "blocks shadow"}])),
        ])
        .field(A, &[attacker])
        .field(B, &["Dryad"])
        .start();
        assert_eq!(blockable(&mut t, attacker), expected);
    }
}

/// Hybrid and Phyrexian symbols count for each of their colours, but once.
#[test]
fn mana_symbols() {
    let count = |of: Json| instant("Count", &[], json!([{"gain_life": {"amount": {"mana_symbols": of}}}]));
    let all = json!({"each": {"type": "creature"}});
    for (of, life) in [
        (json!({"of": all, "colors": ["R"]}), 4),
        (json!({"of": all, "colors": ["R", "G"]}), 4),
        (json!({"of": all}), 5),
        (json!({"of": all, "phyrexian": true}), 1),
    ] {
        let cost = |name, cost| with(creature(name, 1, 1), json!({"cost": cost}));
        let mut t = game(vec![
            count(of),
            cost("Ox", "{2}{R}{R/G}"),
            cost("Elk", "{X}{2/R}{W}"),
            cost("Imp", "{3}{R/P}"),
        ])
        .hand(A, &["Count"])
        .field(B, &["Ox", "Elk", "Imp"])
        .start();
        t.cast_and_resolve(A, "Count", &[]);
        assert_eq!(t.life(A), 20 + life);
    }
}

/// "If it attacked since your last upkeep": also in an opponent's turn after yours.
#[test]
fn since_your_last_upkeep() {
    let fought = json!({"last_turn": {"of": "you", "since": "its_start", "is": {"at_least": [{"happened": {"any_of": [{"attacks": "this"}, {"blocks": "this"}]}}, 1]}}});
    let after = json!({"last_turn": {"of": "you", "since": "its_end", "is": {"at_least": [{"happened": {"any_of": [{"attacks": "this"}, {"blocks": "this"}]}}, 1]}}});
    let yeti = with(
        creature("Yeti", 2, 9),
        json!({"abilities": [
            {"triggered": {"when": {"step_begins": {"step": "upkeep"}}, "do": {"effects": [
                {"if": {"is": fought, "then": [{"gain_life": {"amount": 1}}]}},
                {"if": {"is": after, "then": [{"gain_life": {"amount": 10}}]}}]}}}]}),
    );
    for (attacks, blocks, life) in [(false, false, 20), (true, false, 21), (false, true, 31)] {
        let mut t = game(vec![yeti.clone(), creature("Bear", 2, 2)])
            .field(A, &["Yeti"])
            .field(B, &["Bear"])
            .start();
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.life(A), 20);
        if attacks {
            t.attack(&["Yeti"]);
        }
        t.go_to_turn(4, Step::PrecombatMain);
        t.attack_what(Target::Player(A), &["Bear"]);
        if blocks {
            t.block(&[("Yeti", "Bear")]);
        }
        t.go_to_turn(5, Step::PrecombatMain);
        assert_eq!(t.life(A) + i32::from(!blocks) * 2, life, "{attacks} {blocks}");
    }
}

/// Rule 603.10d: it looks back, so whoever lost it gets the ability. Dying is losing it, too.
#[test]
fn losing_control() {
    let relic = with(
        creature("Relic", 2, 2),
        json!({"abilities": [trigger(json!({"loses_control": {"what": "this"}}), json!([{"gain_life": {"amount": 3}}]))]}),
    );
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": ["gain_control"]}},
            {"later": {"when": {"loses_control": {"what": {"is": {"target": 0}}}}, "do": [{"tap": {"target": 0}}]}}]),
    );
    let mut t = game(vec![relic.clone(), steal, bolt()])
        .field(A, &["Relic"])
        .hand(B, &["Steal"])
        .start();
    let it = t.target("Relic");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 20));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), t.life(B)), (23, 23));
    assert!(t.object("Relic").tapped);

    let mut t = game(vec![relic, bolt()])
        .field(A, &["Relic"])
        .hand(B, &["Bolt"])
        .start();
    let it = t.target("Relic");
    t.cast_and_resolve(B, "Bolt", &[it]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (23, 20));
}

/// "When you gain control of this from another player" is for whoever has it
/// now. Only losing it looks back (rule 603.10d).
#[test]
fn gaining_control() {
    let gains = json!({"loses_control": {"who": "opponent", "what": "this", "to": "you"}});
    let cards = vec![
        with(
            creature("Relic", 2, 2),
            json!({"abilities": [trigger(gains, json!([{"gain_life": {"amount": 3}}]))]}),
        ),
        instant(
            "Steal",
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
        ),
    ];
    let mut t = game(cards).field(A, &["Relic"]).hand(B, &["Steal"]).start();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 20), "nobody had it before");
    let it = t.target("Relic");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 23));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), t.life(B)), (23, 23));
}

/// Abilities that work in exile (rule 113.6): only for its owner, and not while it is anywhere else.
#[test]
fn abilities_of_exiled_cards() {
    let phoenix = with(
        creature("Phoenix", 3, 1),
        json!({"abilities": [{"activated": {"from": "exile", "cost": [{"mana": "{0}"}], "do": {"effects": [
            {"put_onto_battlefield": {"what": "this"}}]}}}]}),
    );
    let banish = instant("Banish", &[a_creature()], json!([{"exile": {"target": 0}}]));
    let mut t = game(vec![phoenix, banish])
        .field(A, &["Phoenix"])
        .hand(B, &["Banish"])
        .start();
    t.give_priority(A);
    assert!(t.activations("Phoenix").is_empty(), "not on the battlefield");
    let it = t.target("Phoenix");
    t.cast_and_resolve(B, "Banish", &[it]);
    assert!(t.in_exile("Phoenix"));
    t.give_priority(B);
    assert!(t.options().iter().all(|c| !matches!(c, Choice::Activate { .. })));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    let back = (t.options().iter().find(|c| matches!(c, Choice::Activate { .. }))).cloned();
    t.submit(back.expect("its owner can"));
    t.resolve_all();
    assert!(t.lives("Phoenix"));
}

/// Rule 114.4: also the activated abilities of an emblem work in the command zone.
#[test]
fn activated_abilities_of_emblems() {
    let vow = instant(
        "Vow",
        &[],
        json!([{"emblem": {"text": "In our own words", "abilities": [
            {"activated": {"cost": [{"pay_life": 2}], "do": {"effects": [{"draw": {"count": 1}}]}}}]}}]),
    );
    let mut t = game(vec![vow]).hand(A, &["Vow"]).start();
    t.cast_and_resolve(A, "Vow", &[]);
    for spent in [2, 4] {
        t.give_priority(A);
        let held = t.hand_size(A);
        let way = (t.options().iter().find(|c| matches!(c, Choice::Activate { .. }))).cloned();
        t.submit(way.expect("the emblem has it"));
        t.resolve_all();
        assert_eq!((t.life(A), t.hand_size(A)), (20 - spent, held + 1));
    }
    t.give_priority(B);
    assert!(
        t.options().iter().all(|c| !matches!(c, Choice::Activate { .. })),
        "it isn't theirs"
    );
}

/// "When it regenerates this way": each shield has its own.
#[test]
fn regenerating_this_way() {
    let golem = with(
        creature("Golem", 3, 3),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
            {"regenerate": "this"},
            {"later": {"when": {"regenerates": {"what": "this", "this_way": true}}, "until": "end_of_turn", "do": [
                {"put_counters": {"on": "this", "kind": "-1/-1"}}]}}]}}}]}),
    );
    let mut t = game(vec![golem, bolt()])
        .field(A, &["Golem"])
        .hand(B, &["Bolt", "Bolt"])
        .start();
    for _ in 0..2 {
        t.activate(A, "Golem", &[]);
        t.resolve();
    }
    let it = t.target("Golem");
    t.cast_and_resolve(B, "Bolt", &[it]);
    t.resolve_all();
    assert_eq!(t.pt("Golem"), (2, 2));
    t.cast_and_resolve(B, "Bolt", &[it]);
    t.resolve_all();
    assert_eq!(t.pt("Golem"), (1, 1));
}

/// "This spell can't be copied", while the next one can.
#[test]
fn no_copies() {
    for (safe, life) in [(true, 21), (false, 22)] {
        let mut hymn = instant("Hymn", &[], json!([{"gain_life": {"amount": 1}}]));
        if safe {
            hymn["abilities"] = json!([{"static": {"affects": "this", "gives": [{"rule": "cant_be_copied"}]}}]);
        }
        let twin = instant(
            "Twin",
            &[json!({"spell": "any"})],
            json!([{"copy_spell": {"what": {"target": 0}}}]),
        );
        let mut t = game(vec![hymn, twin]).hand(A, &["Hymn", "Twin"]).start();
        t.cast(A, "Hymn", &[]);
        let it = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Twin", &[it]);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// Everyone sees the hand, for as long as it is so.
#[test]
fn an_open_hand() {
    let t = game(vec![
        law("Telepathy", "each_opponent", json!("hand_revealed")),
        creature("Bear", 2, 2),
    ])
    .players(3)
    .field(A, &["Telepathy"])
    .hand(A, &["Bear"])
    .hand(B, &["Bear", "Bear"])
    .start();
    let seen = |by: PlayerId| t.game.view(by).looking_at.len();
    assert_eq!((seen(A), seen(B), seen(C)), (2, 0, 2));
}

/// "This ability triggers only twice each turn."
#[test]
fn twice_each_turn() {
    let hymn = instant("Hymn", &[], json!([{"gain_life": {"amount": 1}}]));
    let choir = card(
        "Choir",
        json!({"types": ["enchantment"], "abilities": [{"triggered": {
            "when": {"casts_spell": {"who": "you"}}, "times_per_turn": 2, "do": {"effects": [{"gain_life": {"amount": 10}}]}}}]}),
    );
    let mut t = game(vec![hymn, choir])
        .field(A, &["Choir"])
        .hand(A, &["Hymn", "Hymn", "Hymn"])
        .start();
    for _ in 0..3 {
        t.cast(A, "Hymn", &[]);
        t.resolve_all();
    }
    assert_eq!(t.life(A), 43);
}

/// A target that has to be yours only as it is chosen.
#[test]
fn yours_as_it_is_chosen() {
    let twin = with(
        card("Twin", json!({"types": ["sorcery"], "cost": "{0}"})),
        json!({"spell": {"targets": [{"what": {"permanent": "any"}}], "effects": [{"destroy": {"target": 0}}]},
            "ways": [{"name": "flash", "flash": true, "spell": {
                "targets": [{"what": {"permanent": "any"}, "at_first": {"controller": "you"}}],
                "effects": [{"destroy": {"target": 0}}]}}]}),
    );
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let cards = vec![twin, steal, creature("Bear", 2, 2), creature("Ox", 3, 3)];
    let mut t = game(cards.clone()).field(B, &["Ox"]).hand(A, &["Twin"]).start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Twin"));

    let mut t = game(cards)
        .field(A, &["Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Twin"])
        .hand(B, &["Steal"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    let bear = t.target("Bear");
    t.give_priority(A);
    assert!(t.castable("Twin"));
    t.cast_by_at(A, "Twin", "flash", &[bear]);
    t.cast(B, "Steal", &[bear]);
    t.resolve_all();
    assert!(!t.lives("Bear"));
}

/// "For as long as that card remains exiled, its owner may play it. A spell cast this way costs {2} more."
#[test]
fn dearer_this_way() {
    let warden = with(
        creature("Warden", 3, 1),
        json!({"abilities": [trigger(
            json!({"enters": "this"}),
            json!([
                {"exile": {"cards_in": {"zone": "hand", "who": "each_opponent"}}},
                {"may_play": {"what": "last", "who": "each_opponent", "until": "forever", "plus": "{2}"}}]),
        )]}),
    );
    for (rocks, can) in [(1, false), (2, true)] {
        let cards = vec![warden.clone(), creature("Bear", 2, 2), mana_rock("Rock", "{C}")];
        let mut t = game(cards)
            .hand(A, &["Warden"])
            .hand(B, &["Bear"])
            .field(B, &vec!["Rock"; rocks])
            .start();
        t.cast_and_resolve(A, "Warden", &[]);
        t.resolve_all();
        assert!(t.in_exile("Bear"));
        t.go_to_turn(2, Step::PrecombatMain);
        assert_eq!(t.castable("Bear"), can);
        if can {
            t.cast_by(B, "Bear", "");
            t.resolve_all();
            assert!(t.lives("Bear"));
        }
    }
}

/// "Until end of turn, if you tap a land you control for mana, it produces {U} instead of any other type."
#[test]
fn other_mana_for_a_turn() {
    let flood = with(
        card("Flood", json!({"types": ["enchantment"]})),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
            {"rules_for": {"rules": [{"change_mana": {"what": {"all": [{"type": "land"}, {"controller": "you"}]}, "into": ["U"]}}],
                "until": "end_of_turn"}}]}}}]}),
    );
    let grove = card(
        "Grove",
        json!({"types": ["land"], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let blue = with(creature("Fish", 1, 1), json!({"cost": "{U}"}));
    let mut t = game(vec![flood, grove, blue])
        .field(A, &["Flood", "Grove"])
        .hand(A, &["Fish"])
        .start();
    assert!(!t.castable("Fish"));
    t.activate(A, "Flood", &[]);
    t.resolve();
    assert!(t.castable("Fish"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Fish"));
}

/// "It can be the target of spells and abilities controlled by target player as though it didn't have shroud."
#[test]
fn shroud_ignored() {
    let willow = with(
        keywords(creature("Willow", 4, 4), &["shroud"]),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
            "effects": [{"rules_for": {"who": {"target": 0}, "rules": [{"ignores_shroud": "this"}], "until": "end_of_turn"}}],
            "targets": [{"what": {"player": "any"}}]}}}]}),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 1]}]}}]),
    );
    let mut t = game(vec![willow, grow])
        .field(A, &["Willow"])
        .hand(A, &["Grow"])
        .hand(B, &["Grow"])
        .start();
    assert!(!t.castable("Grow"));
    t.activate(A, "Willow", &[Target::Player(A)]);
    t.resolve();
    let it = t.target("Willow");
    t.cast_and_resolve(A, "Grow", &[it]);
    assert_eq!(t.pt("Willow"), (5, 5));
    t.give_priority(B);
    assert!(!t.castable("Grow"));
}

/// "Lands can't enter the battlefield."
#[test]
fn nothing_like_this_enters() {
    let dig = instant(
        "Dig",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you"}}}}]),
    );
    let grove = card("Grove", json!({"types": ["land"]}));
    let worms = law(
        "Worms",
        "each_player",
        json!({"cant_enter": {"what": {"type": "land"}}}),
    );
    let mut t = game(vec![dig, grove, worms, creature("Bear", 2, 2)])
        .field(B, &["Worms"])
        .hand(A, &["Dig", "Grove", "Bear"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert!(t.lives("Bear") && t.holds(A, "Grove"));
}

/// "2 damage to any target chosen at random": nobody is asked, and every target comes up some time.
#[test]
fn aimed_at_random() {
    let pilot = with(
        creature("Pilot", 0, 5),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
            "effects": [{"damage": {"amount": 2, "to": {"target": 0}}}],
            "targets": [{"what": "any_target", "random": true}]}}}]}),
    );
    let (mut me, mut you) = (0, 0);
    let mut t = game(vec![pilot, creature("Wall", 0, 90)])
        .field(A, &["Pilot"])
        .field(B, &["Wall"])
        .life(A, 90)
        .life(B, 90)
        .start();
    for _ in 0..24 {
        if !t.lives("Pilot") {
            break;
        }
        let i = t.activations("Pilot")[0].clone();
        t.submit(i);
        assert_eq!(t.asked(), "priority");
        assert_eq!(t.game.stack().len(), 1);
        t.resolve();
        (me, you) = (90 - t.life(A), 90 - t.life(B));
    }
    assert!(me > 0 && you > 0, "{me} {you}");
}

/// "Enchanted land can't be enchanted by other Auras": the others leave, and none can come.
#[test]
fn nothing_else_attached() {
    let aura = |name: &str, gives: Json| {
        card(
            name,
            json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
                "abilities": [{"static": {"affects": "host", "gives": [gives]}}]}),
        )
    };
    let wings = aura("Wings", json!({"add_keyword": "flying"}));
    let blessing = aura(
        "Blessing",
        json!({"cant_be_attached": {"all": [{"subtype": "Aura"}, {"not": "this"}]}}),
    );
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let mut t = game(vec![wings, blessing, sword, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Sword"])
        .hand(A, &["Wings", "Wings", "Blessing"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Wings", &[bear]);
    t.activate(A, "Sword", &[bear]);
    t.resolve();
    t.cast_and_resolve(A, "Blessing", &[bear]);
    assert!(t.in_graveyard(A, "Wings") && t.lives("Blessing"));
    assert_eq!(t.pt("Bear"), (3, 3));
    t.cast_and_resolve(A, "Wings", &[bear]);
    assert!(t.in_graveyard(A, "Wings") && !t.lives("Wings"));
}

/// "Pay enchanted creature's mana cost: …", and "unless you pay its mana cost reduced by {2}".
#[test]
fn what_another_one_costs() {
    let nets = card(
        "Nets",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"activated": {"cost": [{"its_mana": {"of": "host"}}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    let flash = instant(
        "Flash",
        &[],
        json!([
            {"pick": {"from": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "creature"}}}, "up_to": true}},
            {"put_onto_battlefield": {"what": "picked"}},
            {"pay": {"cost": [{"its_mana": {"of": "last", "less": "{2}"}}], "else": [{"sacrifice_objects": "last"}]}}]),
    );
    for (rocks, can) in [(3, false), (4, true)] {
        let ox = with(creature("Ox", 4, 4), json!({"cost": "{3}{G}"}));
        let mut t = game(vec![nets.clone(), flash.clone(), ox, mana_rock("Rock", "{G}")])
            .field(B, &["Ox"])
            .field(A, &vec!["Rock"; rocks])
            .hand(A, &["Nets"])
            .start();
        let ox = t.target("Ox");
        t.cast_and_resolve(A, "Nets", &[ox]);
        assert_eq!(!t.activations("Nets").is_empty(), can);
        if can {
            t.activate(A, "Nets", &[]);
            t.resolve();
            assert_eq!(t.life(A), 21);
            assert!(t.activations("Nets").is_empty());
        }
    }
    for rocks in [1, 2] {
        let ox = with(creature("Ox", 4, 4), json!({"cost": "{3}{G}"}));
        let mut t = game(vec![nets.clone(), flash.clone(), ox, mana_rock("Rock", "{G}")])
            .field(A, &vec!["Rock"; rocks])
            .hand(A, &["Flash", "Ox"])
            .start();
        t.cast_and_resolve(A, "Flash", &[]);
        t.whatever();
        assert_eq!(t.lives("Ox"), rocks == 2);
    }
}

/// "That creature doesn't untap during its controller's next two untap steps."
#[test]
fn held_for_two_steps() {
    let hold = instant(
        "Hold",
        &[a_creature()],
        json!([{"tap": {"target": 0}}, {"stays_tapped_for": {"what": {"target": 0}, "times": 2}}]),
    );
    let mut t = game(vec![hold, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Hold"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Hold", &[bear]);
    for (turn, tapped) in [(2, true), (4, true), (6, false)] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert_eq!(t.object("Bear").tapped, tapped, "{turn}");
    }
}

/// "Players can't search libraries. Any player may pay {2} for that player to ignore this effect until end of turn."
#[test]
fn paying_to_ignore_it() {
    let ignores = json!({"not": {"at_least": [{"happened_to": {"what": {"does": {"who": "any", "what": "this", "word": "ignores this"}}, "who": "whom"}}, 1]}});
    let arbiter = with(
        creature("Arbiter", 2, 2),
        json!({"abilities": [
            {"rules_for": {"who": {"players_who": ["each_player", ignores]}, "rules": ["cant_search"]}},
            {"rules_for": {"who": "each_player", "rules": [
                {"may_do": {"cost": "{2}", "do": [{"does": {"who": "you", "what": "this", "word": "ignores this"}}]}}]}}]}),
    );
    let tutor = instant(
        "Tutor",
        &[],
        json!([{"search": {"what": {"type": "creature"}, "to": "battlefield"}}]),
    );
    let mut t = game(vec![arbiter, tutor, creature("Bear", 2, 2), mana_rock("Rock", "{C}")])
        .field(A, &["Arbiter", "Rock", "Rock"])
        .hand(A, &["Tutor", "Tutor"])
        .on_top(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Tutor", &[]);
    t.whatever();
    assert!(!t.lives("Bear"));
    let pay = |t: &Table| {
        let of = |c: &&Choice| {
            matches!(
                c,
                Choice::Special {
                    action: SpecialAction::Offered,
                    ..
                }
            )
        };
        t.options().iter().find(of).cloned()
    };
    let it = pay(&t).expect("the offer");
    t.submit(it);
    t.whatever();
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert!(pay(&t).is_none());
    t.cast_and_resolve(A, "Tutor", &[]);
    t.whatever();
    assert!(t.lives("Bear"));
}

/// "That player loses 2 life at the beginning of their next draw step unless they pay {2} before that step."
#[test]
fn paid_before_it_happens() {
    let asp = with(
        creature("Asp", 2, 1),
        json!({"abilities": [trigger(
            json!({"deals_damage": {"source": "this", "to": "player"}}),
            json!([{"later": {
                "when": {"step_begins": {"step": "draw", "whose": "any"}},
                "if": {"turn_of": "that_player"},
                "do": [{"lose_life": {"who": "that_player", "amount": 2}}],
                "unless": {"who": "that_player", "cost": "{2}"}}}]),
        )]}),
    );
    for pays in [false, true] {
        let mut t = game(vec![asp.clone(), mana_rock("Rock", "{C}")])
            .field(A, &["Asp"])
            .field(B, &["Rock", "Rock"])
            .start();
        t.attack(&["Asp"]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), 18);
        let offer = |c: &&Choice| matches!(c, Choice::Special { .. });
        assert!(!t.options().iter().any(|c| offer(&c)));
        t.give_priority(B);
        let it = t.options().iter().find(offer).cloned().expect("the offer");
        if pays {
            t.submit(it);
            t.whatever();
            t.give_priority(B);
            assert!(!t.options().iter().any(|c| offer(&c)));
        }
        t.go_to_turn(2, Step::PrecombatMain);
        assert_eq!(t.life(B), if pays { 18 } else { 16 });
        t.go_to_turn(4, Step::PrecombatMain);
        assert_eq!(t.life(B), if pays { 18 } else { 16 });
    }
}

/// "Remove it from combat. Creatures it was blocking that had become blocked by only it become unblocked", and
/// "it blocks an attacking creature of your choice".
#[test]
fn unblocked_again() {
    let efreet = |lose: Json| {
        with(
            creature("Efreet", 3, 6),
            json!({"abilities": [trigger(json!({"blocks": "this"}), lose)]}),
        )
    };
    let gone = json!([{"stop_blocking": "this"}, {"modify": {"what": "this", "gives": [{"rule": "cant_block"}]}}]);
    let bears = || creature("Bear", 2, 2);
    let mut t = game(vec![efreet(gone.clone()), bears()])
        .field(A, &["Bear"])
        .field(B, &["Efreet"])
        .start();
    t.attack(&["Bear"]);
    t.block(&[("Efreet", "Bear")]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    // Something else has blocked it as well.
    let mut t = game(vec![efreet(gone), bears(), creature("Wall", 0, 4)])
        .field(A, &["Bear"])
        .field(B, &["Efreet", "Wall"])
        .start();
    t.attack(&["Bear"]);
    t.block(&[("Efreet", "Bear"), ("Wall", "Bear")]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
    // It blocks another one instead.
    let other = json!([{"stop_blocking": "this"}, {"blocks_now": {"what": "this", "whom": {"each": {"named": "Ox"}}}}]);
    let mut t = game(vec![efreet(other), bears(), creature("Ox", 4, 4)])
        .field(A, &["Bear", "Ox"])
        .field(B, &["Efreet"])
        .start();
    t.attack(&["Bear", "Ox"]);
    t.block(&[("Efreet", "Bear")]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    assert_eq!(t.object("Efreet").damage, 4);
}

/// "The top creature card of your graveyard" is the one that came last.
#[test]
fn on_top_of_the_graveyard() {
    let mill = instant("Mill", &[], json!([{"mill": {"count": 3}}]));
    let rise = instant(
        "Rise",
        &[],
        json!([{"put_onto_battlefield": {"what": {"top_of_graveyard": {"what": {"type": "creature"}}}}}]),
    );
    let rock = mana_rock("Rock", "{C}");
    let mut t = game(vec![mill, rise, rock, creature("Bear", 2, 2), creature("Ox", 4, 4)])
        .hand(A, &["Mill", "Rise"])
        .on_top(A, &["Bear", "Ox", "Rock"])
        .start();
    t.cast_and_resolve(A, "Mill", &[]);
    t.cast_and_resolve(A, "Rise", &[]);
    assert!(t.lives("Ox") && !t.lives("Bear"));
}

/// "If this creature would die, put it on top of its owner's library instead", but not if it is discarded.
#[test]
fn back_to_the_library_instead_of_dying() {
    let zombie = with(
        creature("Zombie", 3, 2),
        json!({"abilities": [{"instead_of_graveyard": {"what": "this", "to": "library", "dying": true, "at": "top"}}]}),
    );
    let drop = instant(
        "Drop",
        &[],
        json!([{"discard_cards": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "creature"}}}}]),
    );
    let mut t = game(vec![zombie, bolt(), drop])
        .field(A, &["Zombie"])
        .hand(A, &["Bolt", "Drop"])
        .start();
    let it = t.target("Zombie");
    t.cast_and_resolve(A, "Bolt", &[it]);
    assert!(!t.in_graveyard(A, "Zombie"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.holds(A, "Zombie"));
    t.cast_and_resolve(A, "Drop", &[]);
    assert!(t.in_graveyard(A, "Zombie"));
}

/// "Until the end of your next upkeep."
#[test]
fn until_the_next_upkeep_is_over() {
    let shifter = with(
        creature("Shifter", 3, 3),
        json!({"abilities": [trigger(
            json!({"step_begins": {"step": "upkeep"}}),
            json!([{"modify": {"what": "this", "gives": [{"add_pt": [1, 1]}], "until": "end_of_your_next_upkeep"}}]),
        )]}),
    );
    let mut t = game(vec![shifter]).field(A, &["Shifter"]).start();
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Shifter"), (4, 4));
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.pt("Shifter"), (4, 4));
    t.go_to_turn(5, Step::Upkeep);
    t.resolve();
    assert_eq!(t.pt("Shifter"), (5, 5));
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.pt("Shifter"), (4, 4));
}

/// "Whenever a player activates an ability of it without {T} in its activation cost."
#[test]
fn abilities_that_do_not_tap() {
    let does = |cost: Json| json!({"activated": {"cost": cost, "do": {"effects": [{"gain_life": {"amount": 1}}]}}});
    let orb = card(
        "Orb",
        json!({"types": ["artifact"], "abilities": [does(json!([{"mana": "{0}"}])), does(json!(["tap"])),
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]}),
    );
    let wind = card(
        "Wind",
        json!({"types": ["enchantment"], "abilities": [trigger(
            json!({"activates": {"who": "any", "of": {"type": "artifact"}, "with_tap": false}}),
            json!([{"lose_life": {"amount": 5, "who": {"controller_of": "aimed"}}}]))]}),
    );
    let mut t = game(vec![orb, wind]).field(A, &["Orb"]).field(B, &["Wind"]).start();
    for (n, life) in [(0, 16), (1, 17), (2, 12)] {
        let i = t.activations("Orb")[if n == 0 { 0 } else { n.min(1) }].clone();
        t.submit(i);
        t.resolve_all();
        assert_eq!(t.life(A), life, "{n}");
    }
}

/// "If this card is in your graveyard with a creature card directly above it", or with several anywhere above.
#[test]
fn what_lies_above_it() {
    let shadow = |under: Json| {
        with(
            creature("Shadow", 1, 1),
            json!({"abilities": [{"triggered": {"when": {"step_begins": {"step": "upkeep"}}, "from": "graveyard",
                "if": {"matches": ["this", {"under": under}]},
                "do": {"effects": [{"put_onto_battlefield": {"what": "this"}}]}}}]}),
        )
    };
    let directly = json!({"what": {"type": "creature"}, "directly": true});
    let two = json!({"what": {"type": "creature"}, "at_least": 2});
    let mill = instant("Mill", &[], json!([{"mill": {"count": 4}}]));
    for (under, order, comes) in [
        (&directly, ["Shadow", "Bear", "Rock", "Rock"], true),
        (&directly, ["Shadow", "Rock", "Bear", "Bear"], false),
        (&directly, ["Bear", "Rock", "Rock", "Shadow"], false),
        (&two, ["Shadow", "Rock", "Bear", "Bear"], true),
        (&two, ["Bear", "Shadow", "Bear", "Rock"], false),
    ] {
        let cards = vec![
            shadow(under.clone()),
            mill.clone(),
            creature("Bear", 2, 2),
            mana_rock("Rock", "{C}"),
        ];
        let mut t = game(cards).hand(A, &["Mill"]).on_top(A, &order).start();
        t.cast_and_resolve(A, "Mill", &[]);
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.lives("Shadow"), comes, "{order:?}");
    }
}

/// "If this creature would be destroyed, regenerate it."
#[test]
fn always_regenerating() {
    let clergy = with(
        creature("Clergy", 1, 1),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "always_regenerates"}]}},
            {"activated": {"cost": [{"mana": "{0}"}], "by": "each_opponent", "do": {"effects": [
                {"modify": {"what": "this", "gives": [{"rule": "cant_be_regenerated"}]}}]}}}]}),
    );
    let mut t = game(vec![clergy, bolt()])
        .field(B, &["Clergy"])
        .hand(A, &["Bolt", "Bolt"])
        .start();
    let it = t.target("Clergy");
    t.cast_and_resolve(A, "Bolt", &[it]);
    assert!(t.lives("Clergy") && t.object("Clergy").tapped);
    t.activate(A, "Clergy", &[]);
    t.resolve();
    t.cast_and_resolve(A, "Bolt", &[it]);
    assert!(!t.lives("Clergy"));
}

/// "Loses all abilities until a player casts a creature spell", and more blocks for each of something.
#[test]
fn until_something_happens() {
    let still = instant(
        "Still",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"],
            "until": {"until": {"casts_spell": {"who": "any", "what": {"type": "creature"}}}}}}]),
    );
    let mut t = game(vec![
        still,
        keywords(creature("Hawk", 1, 1), &["flying"]),
        creature("Bear", 2, 2),
    ])
    .field(B, &["Hawk"])
    .hand(A, &["Still", "Bear"])
    .start();
    let hawk = t.target("Hawk");
    t.cast_and_resolve(A, "Still", &[hawk]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.now("Hawk").has(&Keyword::Flying));
    t.cast(A, "Bear", &[]);
    assert!(t.now("Hawk").has(&Keyword::Flying));
    let legion = with(
        creature("Legion", 4, 9),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"block_more": {"count": {"type": "artifact"}}}]}}]}),
    );
    let bears = ["Ann", "Bob", "Cid", "Dot"];
    let mut cards = vec![legion, mana_rock("Rock", "{C}")];
    cards.extend(bears.map(|b| creature(b, 2, 2)));
    let mut t = game(cards)
        .field(A, &bears)
        .field(B, &["Legion", "Rock", "Rock"])
        .start();
    t.attack(&bears);
    t.until(|t| t.asked() == "declare_blockers");
    for n in 0..3 {
        assert!(t.options().len() > 1, "{n}");
        t.submit(
            t.options()
                .iter()
                .find(|c| matches!(c, Choice::Block { .. }))
                .unwrap()
                .clone(),
        );
    }
    assert!(t.asked() != "declare_blockers");
}
