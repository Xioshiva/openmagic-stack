//! Phasing (rule 702.26) with older rules: turns, combat, control, Auras, bestow, copies,
//! delayed triggers, legends, face-down and prepared permanents, day and night.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
/// An instant that does this to a permanent.
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn change(name: &str, gives: Json, until: &str) -> Json {
    does(
        name,
        json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": until}}]),
    )
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn fade() -> Json {
    does("Fade", json!([{"phase_out": {"what": {"target": 0}}}]))
}
/// "All phased-out permanents phase in and all permanents with phasing phase out."
fn tide() -> Json {
    instant(
        "Tide",
        &[],
        json!([{"phase_out": {"what": {"each": {"has_keyword": "phasing"}}, "back": "any"}}]),
    )
}
/// Whatever phases in or out.
fn phases(name: &str, word: &str, n: i32) -> Json {
    trigger(
        json!({"does": {"what": {"named": name}, "word": word}}),
        json!([gain(n)]),
    )
}
fn away(t: &Table) -> Vec<String> {
    let mut names: Vec<String> = t.game.view(A).phased_out.iter().map(|c| c.now.name.clone()).collect();
    names.sort();
    names
}
fn gone(t: &Table) -> usize {
    t.game.phased_out().count()
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}
fn on(t: &mut Table, p: PlayerId, name: &str, what: &str) {
    let it = t.target(what);
    t.cast_and_resolve(p, name, &[it]);
}
/// Casts something that has a target as it enters.
fn enter(t: &mut Table, p: PlayerId, name: &str, target: &str) {
    let it = t.target(target);
    t.cast(p, name, &[]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(it));
    t.resolve_all();
}
fn table(cards: Vec<Json>) -> Setup {
    let all = vec![
        creature("Bear", 2, 5),
        fade(),
        tide(),
        does("Axe", json!([{"destroy": {"target": 0}}])),
        does("Bolt", json!([{"damage": {"to": {"target": 0}, "amount": 3}}])),
        change("Steal", json!(["gain_control"]), "end_of_turn"),
    ];
    game([all, cards].concat())
}

// ---- Turns ----

/// Rule 514.2: damage and regeneration shields wear off in the cleanup step, also those of
/// permanents that are phased out.
#[test]
#[ignore = "engine: damage and regeneration shields stay on what is phased out"]
fn damage_wears_off() {
    let mend = does("Mend", json!([{"regenerate": {"target": 0}}]));
    let mut t = table(vec![mend])
        .field(A, &["Bear"])
        .hand(A, &["Bolt", "Mend", "Fade"])
        .hand(B, &["Bolt", "Axe"])
        .start();
    for name in ["Bolt", "Mend", "Fade"] {
        on(&mut t, A, name, "Bear");
    }
    t.go_to_turn(3, Step::Upkeep);
    on(&mut t, B, "Bolt", "Bear");
    assert!(t.lives("Bear"));
    assert_eq!(t.object("Bear").damage, 3);
    on(&mut t, B, "Axe", "Bear");
    assert!(!t.lives("Bear"));
}

/// Rule 702.26m: without an untap step nothing phases in or out. With an extra turn it
/// happens once more.
#[test]
fn a_skipped_untap_step() {
    let sleep = instant("Sleep", &[], json!([{"skip_step": {"who": "you", "step": "untap"}}]));
    let more = instant("More", &[], json!([{"extra_turn": "you"}]));
    let wisp = keywords(creature("Wisp", 1, 1), &["phasing"]);
    let start = |spell: &str| {
        let mut t = table(vec![sleep.clone(), more.clone(), wisp.clone()])
            .field(A, &["Bear", "Wisp"])
            .hand(A, &["Fade", spell])
            .start();
        on(&mut t, A, "Fade", "Bear");
        t.cast_and_resolve(A, spell, &[]);
        t
    };
    let mut t = start("Sleep");
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.lives("Wisp") && !t.lives("Bear"));
    t.go_to_turn(5, Step::Upkeep);
    assert!(!t.lives("Wisp") && t.lives("Bear"));
    let mut t = start("More");
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.active_player(), A);
    assert!(!t.lives("Wisp") && t.lives("Bear"));
}

/// Rule 702.26d: to its controller it has been there all the time. What came this turn
/// can't attack because it phased out and in, and has not entered again.
#[test]
fn it_came_this_turn() {
    let mut t = table(vec![watcher("Watcher", json!({"enters": {"type": "creature"}}))])
        .field(A, &["Watcher"])
        .hand(A, &["Bear", "Fade", "Tide"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    on(&mut t, A, "Fade", "Bear");
    t.cast_and_resolve(A, "Tide", &[]);
    assert!(t.lives("Bear") && t.object("Bear").sick);
    assert_eq!(t.life(A), 21);
}

/// Rules 502.1, 603.10b: some phase in and others phase out at the same time. "Whenever this
/// phases out" looks back, "whenever this phases in" doesn't.
#[test]
fn both_at_once() {
    let seer = |more: &[&str]| {
        with(
            enchantment(
                "Seer",
                json!([phases("Wisp", "phases out", 1), phases("Elk", "phases in", 10)]),
            ),
            json!({ "keywords": more }),
        )
    };
    let wisp = keywords(creature("Wisp", 1, 1), &["phasing"]);
    // It is there all the time and sees both.
    let cards = |s: Json| vec![s, wisp.clone(), creature("Elk", 1, 1)];
    let mut t = table(cards(seer(&[])))
        .field(A, &["Seer", "Wisp", "Elk"])
        .hand(A, &["Fade"])
        .start();
    on(&mut t, A, "Fade", "Elk");
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    // It phases out with the one, so it only saw that.
    let mut t = table(cards(seer(&["phasing"])))
        .field(A, &["Seer", "Wisp", "Elk"])
        .hand(A, &["Fade"])
        .start();
    on(&mut t, A, "Fade", "Elk");
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    // It phases in with the other, so it only sees that.
    let mut t = table(cards(seer(&[])))
        .field(A, &["Seer", "Wisp", "Elk"])
        .hand(A, &["Fade", "Fade"])
        .start();
    on(&mut t, A, "Fade", "Elk");
    on(&mut t, A, "Fade", "Seer");
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!(t.life(A), 30);
}

/// Rules 502.2, 702.145: while it is away it doesn't turn over. It does so as it is back
/// and the time of day is another one.
#[test]
fn a_werewolf_that_missed_the_night() {
    let wolf = json!({"name": "Wolf", "types": ["creature"], "colors": ["G"], "power": 4, "toughness": 4, "keywords": ["nightbound"]});
    let villager = with(
        creature("Villager", 2, 2),
        json!({"keywords": ["daybound"], "layout": "transform", "faces": [wolf]}),
    );
    let dusk = instant("Dusk", &[], json!([{"set_time": "night"}]));
    let mut t = table(vec![villager, dusk])
        .field(A, &["Villager"])
        .hand(A, &["Fade", "Dusk", "Tide"])
        .start();
    on(&mut t, A, "Fade", "Villager");
    t.cast_and_resolve(A, "Dusk", &[]);
    assert_eq!(away(&t), ["Villager"]);
    t.cast_and_resolve(A, "Tide", &[]);
    assert_eq!(t.pt("Wolf"), (4, 4));
}

// ---- What doesn't find it ----

/// Rule 702.26e: "creatures you control get +2/+2 until end of turn" is about those that
/// were there. A static ability finds it when it is back.
#[test]
fn what_was_said_about_all_creatures() {
    let rally = instant(
        "Rally",
        &[],
        json!([{"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"add_pt": [2, 2]}]}}]),
    );
    let lord = enchantment(
        "Banner",
        json!([{"static": {"affects": {"type": "creature"}, "gives": [{"add_pt": [1, 0]}]}}]),
    );
    let mut t = table(vec![rally, lord, creature("Elk", 1, 1)])
        .field(A, &["Bear", "Elk"])
        .hand(A, &["Fade", "Rally", "Banner", "Tide"])
        .start();
    t.to(Step::PrecombatMain);
    on(&mut t, A, "Fade", "Bear");
    t.cast_and_resolve(A, "Rally", &[]);
    t.cast_and_resolve(A, "Banner", &[]);
    t.cast_and_resolve(A, "Tide", &[]);
    assert_eq!((t.pt("Elk"), t.pt("Bear")), ((4, 3), (3, 5)));
}

/// Rule 702.26b: it isn't counted, can't be sacrificed and pays for nothing.
#[test]
fn it_does_not_count() {
    let edict = instant(
        "Edict",
        &[],
        json!([{"sacrifice": {"who": "each_player", "what": {"type": "creature"}, "count": 1}},
               gain(json!({"count": {"type": "creature"}}))]),
    );
    let altar = card(
        "Altar",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [{"sacrifice": {"what": {"type": "creature"}}}], "do": {"effects": [gain(1)]}}}]}),
    );
    let mut t = table(vec![edict, altar, creature("Elk", 1, 1), creature("Fox", 1, 1)])
        .field(A, &["Bear", "Altar"])
        .field(B, &["Elk", "Fox"])
        .hand(A, &["Fade", "Edict"])
        .start();
    assert_eq!(t.activations("Altar").len(), 1);
    on(&mut t, A, "Fade", "Bear");
    t.give_priority(A);
    assert!(t.activations("Altar").is_empty());
    t.cast_and_resolve(A, "Edict", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), gone(&t)), (21, 1));
}

/// Rules 603.7c, 702.26b: "at the beginning of the next end step, exile it" doesn't find it
/// and happens only once. It may stay.
#[test]
fn it_misses_its_end() {
    let wisp = with(creature("Wisp", 3, 1), json!({"token": true}));
    let call = instant(
        "Call",
        &[],
        json!([{"create_token": {"token": "Wisp"}},
               {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"exile": "last"}]}}]),
    );
    for saved in [false, true] {
        let mut t = table(vec![wisp.clone(), call.clone()])
            .hand(A, &["Call", "Fade"])
            .start();
        t.cast_and_resolve(A, "Call", &[]);
        if saved {
            on(&mut t, A, "Fade", "Wisp");
        }
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(t.lives("Wisp"), saved);
    }
}

/// Rules 610.3, 702.26d: phasing out is not leaving the battlefield. What is exiled until
/// then stays in exile, and comes back when it really leaves.
#[test]
fn a_jailer_phases_out() {
    let jailer = with(
        creature("Jailer", 2, 2),
        json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": {
            "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, "other"]}}}],
            "effects": [{"exile_until_leaves": {"target": 0}}]}}}]}),
    );
    let mut t = table(vec![jailer])
        .field(B, &["Bear"])
        .hand(A, &["Jailer", "Fade"])
        .hand(B, &["Axe"])
        .start();
    enter(&mut t, A, "Jailer", "Bear");
    assert!(t.in_exile("Bear"));
    on(&mut t, A, "Fade", "Jailer");
    assert!(t.in_exile("Bear"));
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.in_exile("Bear"));
    on(&mut t, B, "Axe", "Jailer");
    assert!(t.lives("Bear"));
}

/// Rules 610.4, 610.4a: a creature that is phased out until something leaves stays away when
/// that phases out, and doesn't come back in its untap step.
#[test]
fn its_cell_phases_out() {
    let cell = enchantment(
        "Cell",
        json!([{"triggered": {"when": {"enters": "this"}, "do": {
            "targets": [{"what": a_creature()}],
            "effects": [{"phase_out": {"what": {"target": 0}, "until_this_leaves": true}}]}}}]),
    );
    let mut t = table(vec![cell])
        .field(B, &["Bear"])
        .hand(A, &["Cell", "Fade"])
        .hand(B, &["Axe"])
        .start();
    enter(&mut t, A, "Cell", "Bear");
    on(&mut t, A, "Fade", "Cell");
    assert_eq!(away(&t), ["Bear", "Cell"]);
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(away(&t), ["Bear"]);
    on(&mut t, B, "Axe", "Cell");
    assert!(t.lives("Bear") && gone(&t) == 0);
}

/// Rules 611.2b, 702.26f: "it can't phase in for as long as you control this" ends when that
/// phases out, too.
#[test]
fn its_seal_phases_out() {
    let seal = enchantment(
        "Seal",
        json!([{"triggered": {"when": {"enters": "this"}, "do": {
        "targets": [{"what": a_creature()}],
        "effects": [
            {"phase_out": {"what": {"target": 0}}},
            {"modify": {"what": "last", "gives": [{"rule": "cant_phase_in"}], "until": {"while_this": {"controller": "you"}}}}
        ]}}}]),
    );
    for saved in [false, true] {
        let mut t = table(vec![seal.clone()])
            .field(B, &["Bear"])
            .hand(A, &["Seal"])
            .hand(B, &["Fade"])
            .start();
        enter(&mut t, A, "Seal", "Bear");
        t.go_to_turn(2, Step::Upkeep);
        assert!(!t.lives("Bear"));
        if saved {
            on(&mut t, B, "Fade", "Seal");
        }
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(t.lives("Bear"), saved);
    }
}

/// Rule 608.2h: an ability whose source phased out in response uses what is last known.
#[test]
fn its_ability_goes_on() {
    let archer = with(
        creature("Archer", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {
            "targets": [{"what": "any_target"}],
            "effects": [{"damage": {"to": {"target": 0}, "amount": {"power_of": "this"}}},
                        {"put_counters": {"on": "this", "kind": "+1/+1"}}]}}}]}),
    );
    let grow = change("Grow", json!([{"add_pt": [3, 3]}]), "end_of_turn");
    let mut t = table(vec![archer, grow])
        .field(A, &["Archer"])
        .hand(A, &["Fade", "Grow"])
        .start();
    on(&mut t, A, "Grow", "Archer");
    let archer = t.target("Archer");
    t.activate(A, "Archer", &[Target::Player(B)]);
    t.cast(A, "Fade", &[archer]);
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.pt("Archer"), (1, 1));
}

/// Rule 704.5j: two legends with one name, one of them phased out. Once it is back, one of
/// them has to go.
#[test]
fn two_legends() {
    let queen = with(creature("Queen", 2, 2), json!({"supertypes": ["legendary"]}));
    let mut t = table(vec![queen])
        .field(A, &["Queen"])
        .hand(A, &["Fade", "Queen"])
        .start();
    let first = t.on_field("Queen");
    on(&mut t, A, "Fade", "Queen");
    t.cast_and_resolve(A, "Queen", &[]);
    assert_eq!((t.all_on_field("Queen").len(), gone(&t)), (1, 1));
    t.until(|t| t.asked() == "keep_legend");
    assert_eq!((t.game.turn(), t.options().len()), (3, 2));
    t.submit(Choice::Object(first));
    assert_eq!(t.all_on_field("Queen"), [first]);
}

// ---- Control ----

/// Rule 702.26a and a ruling: it phases in during the untap step of the player who
/// controlled it then, but under the control of its owner if the effect has ended.
#[test]
fn borrowed_and_gone() {
    let mut t = table(vec![]).field(B, &["Bear"]).hand(A, &["Steal", "Fade"]).start();
    on(&mut t, A, "Steal", "Bear");
    on(&mut t, A, "Fade", "Bear");
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.lives("Bear"));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.game.controller(t.on_field("Bear")), Some(B));
    t.go_to_turn(4, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Bear"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(A), 18);
}

/// Rule 702.26f: what lasts until end of turn ends while it is away, also that it is a copy
/// or a creature. What lasts forever is still there.
#[test]
#[ignore = "engine: it stays a copy if that ended while it was phased out"]
fn what_ends_meanwhile() {
    let mimic = instant(
        "Mimic",
        &[a_creature(), a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "end_of_turn"}}]),
    );
    let forever = change("Paint", json!([{"set_colors": ["U"]}]), "forever");
    let mut t = table(vec![mimic, forever, creature("Elk", 1, 1)])
        .field(A, &["Bear", "Elk"])
        .hand(A, &["Mimic", "Paint", "Fade"])
        .start();
    let (bear, elk) = (t.target("Bear"), t.target("Elk"));
    t.cast_and_resolve(A, "Mimic", &[elk, bear]);
    t.cast_and_resolve(A, "Paint", &[elk]);
    t.cast_and_resolve(A, "Fade", &[elk]);
    assert_eq!(away(&t), ["Bear"]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.target("Elk"), t.pt("Elk")), (elk, (1, 1)));
    assert!(t.now("Elk").colors.contains(&Color::U));
}

/// Rules 613.7, 702.26d: it keeps its timestamp, so what came later still wins.
#[test]
fn its_timestamp() {
    let law = |name: &str, n: i32| {
        enchantment(
            name,
            json!([{"static": {"affects": {"type": "creature"}, "gives": [{"set_pt": [n, n]}]}}]),
        )
    };
    let mut t = table(vec![law("First", 1), law("Second", 7)])
        .field(A, &["Bear", "First"])
        .hand(A, &["Second", "Fade", "Fade"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Second", &[]);
    assert_eq!(t.pt("Bear"), (7, 7));
    on(&mut t, A, "Fade", "First");
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.lives("First"));
    assert_eq!(t.pt("Bear"), (7, 7));
    on(&mut t, A, "Fade", "Second");
    assert_eq!(t.pt("Bear"), (1, 1));
}

// ---- What is attached ----

/// An Aura or an Equipment that gives +1/+1.
fn attached(name: &str, subtype: &str, enchant: Json) -> Json {
    let mut c = card(
        name,
        json!({"types": ["enchantment"], "subtypes": [subtype], "enchant": enchant,
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    if subtype == "Equipment" {
        c["types"] = json!(["artifact"]);
        c["keywords"] = json!([{"equip": "{0}"}]);
        c.as_object_mut().unwrap().remove("enchant");
    }
    c
}

/// Rule 702.26g: an Aura on an Equipment on a creature, and all three come back together.
#[test]
fn a_chain_of_things() {
    let sword = attached("Sword", "Equipment", json!(null));
    let rune = attached("Rune", "Aura", json!({"type": "artifact"}));
    let mut t = table(vec![sword, rune])
        .field(A, &["Bear", "Sword"])
        .hand(A, &["Fade"])
        .hand(B, &["Rune"])
        .start();
    let (bear, sword) = (t.target("Bear"), t.target("Sword"));
    t.activate(A, "Sword", &[bear]);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Rune", &[sword]);
    t.cast_and_resolve(A, "Fade", &[bear]);
    assert_eq!(away(&t), ["Bear", "Rune", "Sword"]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(gone(&t), 0);
    assert_eq!(t.object("Rune").attached_to, sword.object());
    assert_eq!(t.object("Sword").attached_to, bear.object());
    assert_eq!(t.pt("Bear"), (3, 6));
}

/// Rules 702.26g, 704.5m, 704.5n: what can't phase out stays, and is not attached any more.
#[test]
fn it_goes_without_its_things() {
    let sword = attached("Sword", "Equipment", json!(null));
    let curse = attached("Curse", "Aura", json!({"type": "creature"}));
    let anchor = enchantment(
        "Anchor",
        json!([{"static": {"affects": {"not": {"type": "creature"}}, "gives": [{"rule": "cant_phase_out"}]}}]),
    );
    let mut t = table(vec![sword, curse, anchor])
        .field(A, &["Bear", "Sword", "Anchor"])
        .hand(A, &["Fade", "Curse"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Sword", &[bear]);
    t.resolve_all();
    t.cast_and_resolve(A, "Curse", &[bear]);
    assert_eq!(t.pt("Bear"), (4, 7));
    t.cast_and_resolve(A, "Fade", &[bear]);
    assert_eq!(away(&t), ["Bear"]);
    assert!(t.in_graveyard(A, "Curse"));
    assert_eq!(t.object("Sword").attached_to, None);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.pt("Bear"), (2, 5));
}

/// Rule 702.26i and a ruling: an Aura that phased out alone phases in attached, and leaves
/// if it can't be there any more. An Equipment stays.
#[test]
fn it_may_not_be_there_any_more() {
    let sword = attached("Sword", "Equipment", json!(null));
    let curse = attached("Curse", "Aura", json!({"type": "creature"}));
    let ward = change("Ward", json!([{"add_keyword": {"protection": "any"}}]), "forever");
    let mut t = table(vec![sword, curse, ward])
        .field(A, &["Bear", "Sword"])
        .hand(A, &["Fade", "Fade", "Curse", "Ward"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Sword", &[bear]);
    t.resolve_all();
    t.cast_and_resolve(A, "Curse", &[bear]);
    on(&mut t, A, "Fade", "Curse");
    on(&mut t, A, "Fade", "Sword");
    t.cast_and_resolve(A, "Ward", &[bear]);
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.in_graveyard(A, "Curse"));
    assert_eq!((t.object("Sword").attached_to, t.pt("Bear")), (None, (2, 5)));
}

/// Rule 702.103g: a bestowed Aura that phases in unattached is a creature again. With its
/// host it stays an Aura.
#[test]
fn a_bestowed_aura() {
    let satyr = with(
        creature("Satyr", 2, 2),
        json!({"types": ["enchantment", "creature"], "keywords": [{"bestow": "{0}"}],
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}}]}),
    );
    let start = || {
        let mut t = table(vec![satyr.clone()])
            .field(A, &["Bear"])
            .hand(A, &["Satyr", "Fade", "Axe"])
            .start();
        let bear = t.target("Bear");
        t.cast_by_at(A, "Satyr", "bestow", &[bear]);
        t.resolve_all();
        assert_eq!(t.pt("Bear"), (4, 7));
        t
    };
    let mut t = start();
    on(&mut t, A, "Fade", "Bear");
    assert_eq!(away(&t), ["Bear", "Satyr"]);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.pt("Bear"), (4, 7));
    assert!(!t.now("Satyr").is_creature());
    let mut t = start();
    on(&mut t, A, "Fade", "Satyr");
    assert_eq!(t.pt("Bear"), (2, 5));
    on(&mut t, A, "Axe", "Bear");
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Satyr"), (2, 2));
    assert!(t.now("Satyr").is_creature());
}

// ---- Combat ----

/// Rules 506.4, 506.4c: an attacked planeswalker that phases out and in again is not
/// attacked any more, and neither does a creature attack that did.
#[test]
#[ignore = "engine: a planeswalker that is back in the same combat is attacked again"]
fn back_in_the_same_combat() {
    let sage = card("Sage", json!({"types": ["planeswalker"], "loyalty": 5}));
    for name in ["Sage", "Bear"] {
        let mut t = table(vec![sage.clone(), creature("Elk", 1, 1)])
            .field(A, &["Bear", "Elk"])
            .field(B, &["Sage"])
            .hand(B, &["Fade", "Tide"])
            .start();
        let walker = t.target("Sage");
        t.attack_what(walker, &["Bear", "Elk"]);
        on(&mut t, B, "Fade", name);
        t.cast_and_resolve(B, "Tide", &[]);
        assert!(t.lives(name));
        t.to(Step::EndCombat);
        let left = t.object("Sage").counters.get("loyalty").copied();
        assert_eq!(
            (left, t.life(B)),
            (Some(if name == "Sage" { 5 } else { 4 }), 20),
            "{name}"
        );
    }
}

/// Rule 509.1h: a creature whose blocker phased out stays blocked. With trample it deals all
/// of its damage to the player (rule 702.19e).
#[test]
fn a_blocker_phases_out() {
    for (more, life) in [(&[][..], 20), (&["trample"][..], 18)] {
        let mut t = table(vec![keywords(creature("Ox", 2, 2), more)])
            .field(A, &["Ox"])
            .field(B, &["Bear"])
            .hand(B, &["Fade"])
            .start();
        t.attack(&["Ox"]);
        t.block(&[("Bear", "Ox")]);
        on(&mut t, B, "Fade", "Bear");
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), life);
    }
}

// ---- Other kinds of permanents ----

/// Rule 708.5: everyone sees that a face-down permanent is phased out, but only its
/// controller sees what it is.
#[test]
#[ignore = "engine: its controller does not see what it is"]
fn face_down_and_away() {
    let spy = with(
        creature("Spy", 5, 5),
        json!({"cost": "{9}", "keywords": [{"morph": "{0}"}]}),
    );
    let mask = does("Mask", json!([{"turn_face_down": {"target": 0}}]));
    let mut t = table(vec![spy, mask])
        .field(A, &["Spy"])
        .hand(A, &["Mask", "Fade"])
        .start();
    let it = t.target("Spy");
    t.cast_and_resolve(A, "Mask", &[it]);
    t.cast_and_resolve(A, "Fade", &[it]);
    let seen = |p: PlayerId| t.game.view(p).phased_out[0].clone();
    let real = t.game.db().find("Spy").unwrap();
    assert_eq!((seen(A).secret, seen(B).secret), (Some(real), None));
    assert_ne!(seen(B).card, real);
    assert!(!serde_json::to_string(&t.game.view(B)).unwrap().contains("Spy"));
    t.go_to_turn(3, Step::Upkeep);
    let id = it.object().unwrap();
    assert!(t.game.object(id).unwrap().face_down.is_some());
}

/// Rule 723.3c: the copy of its spell is only there while the prepared permanent is. It
/// phases in prepared, and with a new copy.
#[test]
#[ignore = "engine: the game stops with an error once it is back"]
fn a_prepared_creature() {
    let bite = json!({"name": "Bite", "types": ["instant"], "cost": "{0}", "spell": {"effects": [gain(3)]}});
    let eater = with(
        creature("Eater", 2, 2),
        json!({"cost": "{2}", "layout": "prepare", "faces": [bite]}),
    );
    let ready = does("Ready", json!([{"prepare": {"target": 0}}]));
    let mut t = table(vec![eater, ready])
        .field(A, &["Eater"])
        .hand(A, &["Ready", "Fade"])
        .start();
    on(&mut t, A, "Ready", "Eater");
    t.give_priority(A);
    assert_eq!(t.ways("Bite").len(), 1);
    on(&mut t, A, "Fade", "Eater");
    t.give_priority(A);
    assert!(t.ways("Bite").is_empty());
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(t.ways("Bite").len(), 1);
    t.cast_by(A, "Bite", "prepared");
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    assert!(t.ways("Bite").is_empty() && t.game.exile().is_empty());
}

/// Rules 115.1, 608.2b: a spell with two targets does what it can for the one that is left.
/// A permanent that is back before it resolves is still its target (rule 702.26d).
#[test]
fn a_target_that_is_back() {
    let both = instant(
        "Both",
        &[a_creature(), a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}},
               {"put_counters": {"on": {"target": 1}, "kind": "+1/+1"}}]),
    );
    for back in [false, true] {
        let mut t = table(vec![both.clone(), creature("Elk", 1, 1)])
            .field(A, &["Bear", "Elk"])
            .hand(A, &["Both"])
            .hand(B, &["Fade", "Tide"])
            .start();
        let (bear, elk) = (t.target("Bear"), t.target("Elk"));
        t.cast(A, "Both", &[bear, elk]);
        t.cast(B, "Fade", &[bear]);
        t.resolve();
        if back {
            t.cast(B, "Tide", &[]);
            t.resolve();
        }
        t.resolve_all();
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(
            (t.pt("Elk"), t.pt("Bear")),
            ((2, 2), if back { (3, 6) } else { (2, 5) })
        );
    }
}

/// Rules 607.2d, 707.2: what was chosen for it and what it is a copy of are still true, and
/// nothing is chosen again.
#[test]
fn what_was_chosen_for_it() {
    let shield = with(
        creature("Shield", 1, 1),
        json!({"abilities": [
            {"as_enters": [{"choose": {"what": "color"}}]},
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "color"}]}, "gives": [{"add_pt": [1, 0]}]}}]}),
    );
    let twin = with(
        creature("Twin", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let red = with(creature("Elk", 1, 1), json!({"colors": ["R"]}));
    let mut t = table(vec![shield, twin, red])
        .field(A, &["Elk"])
        .hand(A, &["Shield", "Twin", "Fade"])
        .start();
    let pick_red = |t: &mut Table| {
        let red = t.options().iter().position(|c| *c == Choice::Color(Color::R));
        t.submit(t.options()[red.unwrap()].clone());
    };
    t.cast(A, "Shield", &[]);
    t.resolve();
    pick_red(&mut t);
    let first = t.on_field("Shield");
    t.cast(A, "Twin", &[]);
    t.resolve();
    t.submit(Choice::Object(first));
    pick_red(&mut t);
    assert_eq!(t.pt("Elk"), (3, 1));
    let copy = *t.all_on_field("Shield").iter().max().unwrap();
    t.cast_and_resolve(A, "Fade", &[at(copy)]);
    assert_eq!(t.pt("Elk"), (2, 1));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.all_on_field("Shield").len(), t.pt("Elk")), (2, (3, 1)));
}
