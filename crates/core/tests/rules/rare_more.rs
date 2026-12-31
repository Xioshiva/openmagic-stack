//! Umbra armor (rule 702.89), firebending (702.189), waterbend (701.67), expend (700.14) and
//! "if you do" with older rules: combat, regeneration, counters, taxes, X, convoke, morph and
//! extra phases.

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
fn change(name: &str, gives: Json) -> Json {
    does(name, json!([{"modify": {"what": {"target": 0}, "gives": gives}}]))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn shove() -> Json {
    does("Shove", json!([{"destroy": {"target": 0}}]))
}
fn on(t: &mut Table, p: PlayerId, name: &str, what: &str) {
    let it = t.target(what);
    t.cast_and_resolve(p, name, &[it]);
}
fn untapped(t: &Table, name: &str) -> usize {
    let all = t.all_on_field(name);
    all.iter().filter(|id| !t.game.object(**id).unwrap().tapped).count()
}
fn pay(t: &mut Table) {
    while t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}

// ---- Umbra armor ----

fn aura(name: &str, on: Json, keywords: &[&str]) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "keywords": keywords, "enchant": on}),
    )
}
/// An Aura for creatures with umbra armor.
fn shell() -> Json {
    aura("Shell", json!({"type": "creature"}), &["umbra_armor"])
}

/// An indestructible creature would not be destroyed, so the Aura stays (a ruling).
#[test]
fn nothing_would_be_destroyed() {
    let cards = vec![
        shell(),
        shove(),
        keywords(creature("Golem", 3, 3), &["indestructible"]),
        change("Wither", json!([{"add_pt": [-3, -3]}])),
    ];
    let mut t = game(cards)
        .field(A, &["Golem"])
        .hand(A, &["Shell", "Shove", "Wither"])
        .start();
    on(&mut t, A, "Shell", "Golem");
    on(&mut t, A, "Shove", "Golem");
    assert!(t.lives("Golem") && t.lives("Shell"));
    on(&mut t, A, "Wither", "Golem");
    assert!(t.in_graveyard(A, "Golem") && t.in_graveyard(A, "Shell"));
}

/// It isn't regeneration: "can't be regenerated" makes no difference, and the creature is
/// neither tapped nor removed from combat (rulings). Deathtouch and lethal damage at the
/// same time are one destruction.
#[test]
fn it_goes_on_fighting() {
    let cards = vec![
        shell(),
        creature("Bear", 2, 2),
        keywords(creature("Viper", 3, 3), &["deathtouch", "first_strike"]),
        change("Doom", json!([{"rule": "cant_be_regenerated"}])),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .field(B, &["Viper"])
        .hand(A, &["Shell", "Doom"])
        .start();
    on(&mut t, A, "Shell", "Bear");
    on(&mut t, A, "Doom", "Bear");
    t.attack(&["Bear"]);
    t.block(&[("Viper", "Bear")]);
    t.to(Step::PostcombatMain);
    assert!(t.lives("Bear") && !t.lives("Shell"));
    assert_eq!((t.object("Bear").damage, t.object("Viper").damage), (0, 2));
}

/// Who controls the Aura makes no difference (a ruling).
#[test]
fn whose_aura() {
    let mut t = game(vec![shell(), shove(), creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Shove"])
        .hand(B, &["Shell"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    on(&mut t, B, "Shell", "Bear");
    on(&mut t, A, "Shove", "Bear");
    assert!(t.lives("Bear") && t.in_graveyard(B, "Shell"));
}

/// The one who controls the creature chooses between two such Auras (rule 616.1, a ruling).
#[test]
#[ignore = "engine: it takes the first one without asking"]
fn one_of_two_auras() {
    let other = aura("Dome", json!({"type": "creature"}), &["umbra_armor"]);
    let mut t = game(vec![shell(), other, shove(), creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Shell", "Dome", "Shove"])
        .start();
    on(&mut t, A, "Shell", "Bear");
    on(&mut t, A, "Dome", "Bear");
    on(&mut t, A, "Shove", "Bear");
    assert!(!t.has_priority(), "a choice between them");
    assert_eq!((t.player_to_act(), t.options().len()), (A, 2));
}

/// If the Aura itself is enchanted by such an Aura, that one is destroyed instead of it (a
/// ruling). It works for any permanent.
#[test]
#[ignore = "engine: the Aura on the Aura saves nothing"]
fn an_aura_on_the_aura() {
    let cards = vec![
        aura("Moss", json!("any"), &["umbra_armor"]),
        card("Rock", json!({"types": ["artifact"]})),
        aura("Vine", json!({"subtype": "Aura"}), &["umbra_armor"]),
        shove(),
    ];
    let mut t = game(cards)
        .field(A, &["Rock"])
        .hand(A, &["Moss", "Vine", "Shove", "Shove"])
        .start();
    on(&mut t, A, "Moss", "Rock");
    on(&mut t, A, "Vine", "Moss");
    on(&mut t, A, "Shove", "Rock");
    assert!(t.lives("Rock") && t.lives("Moss") && t.in_graveyard(A, "Vine"));
    on(&mut t, A, "Shove", "Rock");
    assert!(t.lives("Rock") && t.in_graveyard(A, "Moss"));
}

/// Only one effect replaces the destruction: a regeneration shield, a shield counter or the
/// Aura (rule 614.5). The others are still there for the next time.
#[test]
fn one_of_them_is_enough() {
    let cards = vec![
        shell(),
        shove(),
        creature("Bear", 2, 2),
        does("Mend", json!([{"regenerate": {"target": 0}}])),
        does(
            "Guard",
            json!([{"put_counters": {"on": {"target": 0}, "kind": "shield"}}]),
        ),
    ];
    for other in ["Mend", "Guard"] {
        let mut t = game(cards.clone())
            .field(A, &["Bear"])
            .hand(A, &["Shell", other, "Shove", "Shove", "Shove"])
            .start();
        on(&mut t, A, "Shell", "Bear");
        on(&mut t, A, other, "Bear");
        let left = |t: &Table| {
            let o = serde_json::to_value(t.object("Bear")).unwrap();
            let number = |v: &Json| v.as_u64().unwrap_or(0);
            t.lives("Shell") as u64 + number(&o["regeneration"]) + number(&o["counters"]["shield"])
        };
        assert_eq!(left(&t), 2, "{other}");
        for n in [1, 0] {
            on(&mut t, A, "Shove", "Bear");
            t.whatever();
            assert!(t.lives("Bear"), "{other}");
            assert_eq!(left(&t), n, "{other}");
        }
        on(&mut t, A, "Shove", "Bear");
        assert!(!t.lives("Bear"));
    }
}

/// A saved creature was not destroyed, for "for each creature destroyed this way" and for
/// what triggers when it dies. The Aura was.
#[test]
fn what_was_destroyed() {
    let wrath = instant(
        "Wrath",
        &[],
        json!([
            {"destroy": {"each": {"type": "creature"}}},
            {"lose_life": {"who": "you", "amount": {"count_sel": {"among": {"those": "moved", "what": {"type": "creature"}}}}}}
        ]),
    );
    let cards = vec![
        shell(),
        wrath,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        watcher("Bell", json!({"dies": {"type": "creature"}})),
        watcher("Knell", json!({"dies": {"subtype": "Aura"}})),
    ];
    let mut t = game(cards)
        .field(A, &["Bear", "Wolf", "Bell", "Bell", "Bell", "Knell"])
        .hand(A, &["Shell", "Wrath"])
        .start();
    on(&mut t, A, "Shell", "Bear");
    t.cast_and_resolve(A, "Wrath", &[]);
    assert!(t.lives("Bear") && !t.lives("Wolf"));
    // Three bells for the Wolf, one for the Aura, and one life less for one creature.
    assert_eq!(t.life(A), 20 + 3 + 1 - 1);
}

/// It does nothing for what is sacrificed (701.21a).
#[test]
fn not_destroyed() {
    let cut = instant("Cut", &[], json!([{"sacrifice": {"what": {"type": "creature"}}}]));
    let mut t = game(vec![shell(), cut, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Shell", "Cut"])
        .start();
    on(&mut t, A, "Shell", "Bear");
    t.cast_and_resolve(A, "Cut", &[]);
    assert!(!t.lives("Bear") && !t.lives("Shell"));
}

// ---- Firebending ----

fn sage(n: u32) -> Json {
    with(creature("Sage", 2, 2), json!({"keywords": [{"firebending": n}]}))
}
fn pool(t: &Table) -> u32 {
    t.game.player(A).mana.total()
}

/// "Until end of combat" is the end of this combat phase. In the next one there is only new
/// mana.
#[test]
fn two_combats() {
    let again = instant(
        "Again",
        &[],
        json!([{"untap": {"each": {"type": "creature"}}}, {"extra_phases": ["combat"]}]),
    );
    let mut t = game(vec![sage(2), again])
        .field(A, &["Sage"])
        .hand(A, &["Again"])
        .start();
    t.attack(&["Sage"]);
    t.resolve_all();
    t.to(Step::EndCombat);
    assert_eq!(pool(&t), 2);
    t.cast_and_resolve(A, "Again", &[]);
    t.to(Step::BeginCombat);
    assert_eq!(pool(&t), 0);
    t.attack(&["Sage"]);
    t.resolve_all();
    assert_eq!(pool(&t), 2);
    t.to(Step::PostcombatMain);
    assert_eq!(pool(&t), 0);
}

/// Other mana is lost as each step ends (106.4), also if it is red.
#[test]
fn other_mana_is_lost() {
    let mut t = game(vec![sage(1), mana_rock("Rock", "{R}{R}")])
        .field(A, &["Sage", "Rock"])
        .start();
    t.attack(&["Sage"]);
    t.resolve_all();
    let rock = t.on_field("Rock");
    let this = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == rock);
    let c = t.options().iter().find(this).unwrap().clone();
    t.submit(c);
    assert_eq!(pool(&t), 3);
    t.to(Step::DeclareBlockers);
    assert_eq!(pool(&t), 1);
    t.to(Step::CombatDamage);
    assert_eq!(pool(&t), 1);
}

/// It is no mana ability (605.1b): it uses the stack, doesn't need the creature any more, and
/// can be countered. Each instance triggers.
#[test]
fn it_uses_the_stack() {
    let no = instant("No", &[json!({"ability": "any"})], json!([{"counter": {"target": 0}}]));
    let cards = vec![
        sage(2),
        no,
        shove(),
        change("Teach", json!([{"add_keyword": {"firebending": 1}}])),
        watcher("Watch", json!({"does": {"who": "you", "word": "firebends"}})),
    ];
    let start = |hand: &[&str]| {
        game(cards.clone())
            .field(A, &["Sage", "Watch"])
            .hand(A, hand)
            .hand(B, &["No", "Shove"])
            .start()
    };
    let mut t = start(&[]);
    t.attack(&["Sage"]);
    on(&mut t, B, "Shove", "Sage");
    assert_eq!((pool(&t), t.life(A)), (2, 21));

    let mut t = start(&["Teach"]);
    on(&mut t, A, "Teach", "Sage");
    t.attack(&["Sage"]);
    t.whatever();
    assert_eq!(t.game.stack().len(), 2);
    let top = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(B, "No", &[top]);
    t.resolve_all();
    assert!([1, 2].contains(&pool(&t)));
    assert_eq!(t.life(A), 21);
}

// ---- Waterbend ----

fn wave(cost: Json) -> Json {
    let ability = json!({"activated": {"cost": cost, "do": {"effects": [gain(1)]}}});
    enchantment("Wave", json!([ability]))
}

/// Rule 701.67b: tapping pays for the generic mana of the waterbend cost and for nothing
/// else, also if something makes the whole more expensive. If it is cheaper, there is less
/// to pay.
#[test]
fn taxes_and_discounts() {
    for (by, field, can) in [
        (2, vec!["Bear", "Bear", "Bear", "Rock"], false),
        (2, vec!["Bear", "Bear", "Rock", "Rock"], true),
        (2, vec!["Bear", "Rock", "Rock", "Rock"], true),
        (-1, vec!["Bear"], true),
        (-1, vec!["Rock"], true),
        (-1, vec![], false),
        (-2, vec![], true),
    ] {
        let tax = json!([{"change_cost": {"abilities": {"named": "Wave"}, "by": by}}]);
        let cards = vec![
            enchantment("Tax", tax),
            creature("Bear", 2, 2),
            mana_rock("Rock", "{C}"),
            wave(json!([{"waterbend": "{2}"}])),
        ];
        let field = [vec!["Wave", "Tax"], field].concat();
        let mut t = game(cards).field(A, &field).start();
        assert_eq!(!t.activations("Wave").is_empty(), can, "{by} {field:?}");
        if can {
            t.activate(A, "Wave", &[]);
            t.resolve_all();
            assert_eq!(t.life(A), 21);
            assert_eq!(untapped(&t, "Bear") + untapped(&t, "Rock"), 0, "{by} {field:?}");
        }
    }
}

/// {T} and waterbend: the permanent can be tapped only once. A creature that has just come
/// can be tapped for it, as that is no {T} ability of its own (a ruling).
#[test]
fn tapped_once() {
    let cost = json!(["tap", {"waterbend": "{1}"}]);
    let wave = with(wave(cost), json!({"types": ["artifact"]}));
    let mut t = game(vec![wave, creature("Bear", 2, 2)])
        .field(A, &["Wave"])
        .hand(A, &["Bear"])
        .start();
    assert!(t.activations("Wave").is_empty());
    t.cast_and_resolve(A, "Bear", &[]);
    assert!(t.object("Bear").sick);
    t.activate(A, "Wave", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), untapped(&t, "Bear")), (21, 0));
}

/// Rule 701.67c: whoever pays a waterbend cost waterbends, also {0} for X = 0, and also if
/// nothing is left to pay.
#[test]
fn waterbending_for_nothing() {
    let tide = with(
        instant("Tide", &[], json!([gain(json!("x"))])),
        json!({"additional_costs": [{"waterbend": "{X}"}]}),
    );
    let watch = watcher("Watch", json!({"does": {"who": "you", "word": "waterbends"}}));
    let mut t = game(vec![tide, watch]).field(A, &["Watch"]).hand(A, &["Tide"]).start();
    t.cast(A, "Tide", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// What is tapped is no mana that was spent: neither for "mana spent to cast it" nor for
/// "expend". What is tapped becomes tapped.
#[test]
fn it_is_no_mana() {
    let flood = with(
        instant(
            "Flood",
            &[],
            json!([{"gain_life": {"amount": {"times": [10, "mana_spent"]}}}]),
        ),
        json!({"cost": "{2}", "additional_costs": [{"waterbend": "{3}"}]}),
    );
    let cards = vec![
        flood,
        creature("Bear", 2, 2),
        mana_rock("Rock", "{C}"),
        watcher("Two", json!({"does": {"who": "you", "word": "expends 2"}})),
        watcher("Three", json!({"does": {"who": "you", "word": "expends 3"}})),
        watcher("Lull", json!({"becomes_tapped": {"type": "creature"}})),
    ];
    let mut t = game(cards)
        .field(A, &["Bear", "Bear", "Bear", "Rock", "Rock", "Two", "Three", "Lull"])
        .hand(A, &["Flood"])
        .start();
    t.cast(A, "Flood", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((untapped(&t, "Bear"), untapped(&t, "Rock")), (0, 0));
    assert_eq!(t.life(A), 20 + 20 + 1 + 3);
}

/// Convoke and waterbend for one spell: each creature pays for one mana, and convoke helps
/// with the rest of the cost.
#[test]
fn with_convoke() {
    let flood = with(
        instant("Flood", &[], json!([gain(1)])),
        json!({"cost": "{1}{G}", "keywords": ["convoke"], "additional_costs": [{"waterbend": "{2}"}]}),
    );
    let elk = with(creature("Elk", 2, 2), json!({"colors": ["G"]}));
    let rock = card("Stone", json!({"types": ["artifact"]}));
    for (field, can) in [
        (vec!["Bear", "Bear", "Bear", "Elk"], true),
        (vec!["Bear", "Elk", "Stone", "Stone"], true),
        (vec!["Elk", "Stone", "Stone", "Stone"], false),
        (vec!["Bear", "Bear", "Bear", "Bear"], false),
        (vec!["Bear", "Bear", "Elk"], false),
    ] {
        let mut t = game(vec![flood.clone(), elk.clone(), rock.clone(), creature("Bear", 2, 2)])
            .field(A, &field)
            .hand(A, &["Flood"])
            .start();
        assert_eq!(t.castable("Flood"), can, "{field:?}");
        if can {
            t.cast_and_resolve(A, "Flood", &[]);
            let left = ["Bear", "Elk", "Stone"].map(|n| untapped(&t, n));
            assert_eq!((t.life(A), left), (21, [0; 3]), "{field:?}");
        }
    }
}

/// Rule 118.8: a spell that is cast for free still needs its additional waterbend cost. The
/// creatures can pay it while an ability resolves.
#[test]
fn free_and_while_something_resolves() {
    let flood = with(
        instant("Flood", &[], json!([gain(5)])),
        json!({"cost": "{7}", "additional_costs": [{"waterbend": "{2}"}]}),
    );
    let gift = instant(
        "Gift",
        &[],
        json!([
            {"cast": {"what": {"cards_in": {"zone": "hand", "who": "you"}}, "count": 1}},
            {"pay": {"cost": [{"waterbend": "{1}"}], "then": [gain(1)]}}
        ]),
    );
    let mut t = game(vec![flood, gift, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Bear", "Bear"])
        .hand(A, &["Gift", "Flood"])
        .start();
    t.cast(A, "Gift", &[]);
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
    t.submit(t.options()[0].clone());
    pay(&mut t);
    assert_eq!((t.asked().as_str(), untapped(&t, "Bear")), ("may_pay", 1));
    t.yes();
    pay(&mut t);
    assert_eq!((t.life(A), untapped(&t, "Bear")), (21, 0));
    t.resolve_all();
    assert_eq!(t.life(A), 26);
}

// ---- Expend ----

fn expends(n: u32, who: &str) -> Json {
    json!({"does": {"who": who, "word": format!("expends {n}")}})
}
fn chant(name: &str, cost: &str) -> Json {
    with(instant(name, &[], json!([])), json!({ "cost": cost }))
}

/// Rule 700.14: once in each turn of any player, for each player's own mana. One spell can
/// be the fourth and the eighth mana.
#[test]
fn each_turn_and_each_player() {
    let cards = vec![
        chant("Five", "{5}"),
        chant("Eight", "{8}"),
        watcher("Four", expends(4, "you")),
        watcher("Last", expends(8, "you")),
        mana_rock("Rock", "{C}{C}{C}{C}{C}{C}{C}{C}{C}{C}{C}{C}"),
    ];
    let mut t = game(cards)
        .field(A, &["Rock", "Four", "Last"])
        .field(B, &["Rock"])
        .hand(A, &["Eight", "Five"])
        .hand(B, &["Five"])
        .start();
    t.cast_and_resolve(B, "Five", &[]);
    assert_eq!(t.life(A), 20);
    t.cast(A, "Eight", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Five", &[]);
    assert_eq!(t.life(A), 23);
}

/// All mana for the total cost counts (601.2h): X, kicker and taxes, and a face-down spell.
/// What convoke or delve pays is no mana, and turning something face up is no spell.
#[test]
fn which_mana_counts() {
    let four = watcher("Four", expends(4, "you"));
    let rock = mana_rock("Rock", "{C}{C}{C}{C}{C}{C}");
    let sprout = with(
        chant("Sprout", "{1}"),
        json!({"kicker": "{3}", "spell": {"effects": []}}),
    );
    let storm = chant("Storm", "{X}{X}");
    let march = with(chant("March", "{4}"), json!({"keywords": ["convoke"]}));
    let dig = with(chant("Dig", "{4}"), json!({"keywords": ["delve"]}));
    let moth = with(
        creature("Moth", 4, 4),
        json!({"cost": "{9}", "keywords": [{"morph": "{4}"}]}),
    );
    let cards = vec![four, rock, sprout, storm, march, dig, moth, creature("Bear", 2, 2)];
    let start = |hand: &str| {
        let mut s = game(cards.clone()).field(A, &["Four", "Rock", "Bear"]).hand(A, &[hand]);
        s.seat(A).graveyard = vec!["Bear".into()];
        s.start()
    };
    let mut t = start("Storm");
    t.cast(A, "Storm", &[]);
    t.submit(Choice::Number(2));
    pay(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 21);

    let mut t = start("Sprout");
    t.cast(A, "Sprout", &[]);
    t.yes();
    pay(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 21);

    for (name, face) in [("March", "Bear"), ("Dig", "Bear")] {
        let mut t = start(name);
        let id = t.in_hand(A, name);
        t.submit(Choice::Cast(id));
        let help = |c: &&Choice| t.game.describe(c).contains(face);
        let c = t.options().iter().find(help).cloned();
        t.submit(c.unwrap_or_else(|| panic!("{name}: {:?}", t.options())));
        pay(&mut t);
        t.resolve_all();
        assert_eq!(t.life(A), 20, "{name}: three mana");
    }

    let mut t = start("Moth");
    t.cast_by(A, "Moth", "morph");
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    let up = |c: &&Choice| matches!(c, Choice::Special { .. });
    let c = t.options().iter().find(up).unwrap().clone();
    t.submit(c);
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Moth")), (20, true));
}

// ---- "If you do" ----

/// `done` is about the effect just before: also if it did nothing because of something
/// else, for each time it is repeated, and for what was replaced.
#[test]
fn nothing_was_done() {
    let done = json!({"if": {"is": "done", "then": [gain(1)]}});
    let act = |name: &str, effect: Json| instant(name, &[a_creature()], json!([effect, done.clone()]));
    let bears = json!({"each": {"all": [{"type": "creature"}, {"controller": "you"}]}});
    let each = instant(
        "Each",
        &[],
        json!([{"for_each": {"of": bears, "do": [{"tap": "that"}, done.clone()]}}]),
    );
    let cards = vec![
        creature("Bear", 2, 2),
        keywords(creature("Golem", 2, 2), &["indestructible"]),
        act("Shove", json!({"destroy": {"target": 0}})),
        act("Toss", json!({"exile": {"target": 0}})),
        act("Press", json!({"tap": {"target": 0}})),
        act("Cut", json!({"sacrifice_objects": {"target": 0}})),
        each,
    ];
    for (field, hand, life) in [
        (vec!["Golem"], vec!["Shove"], 0),
        (vec!["Bear"], vec!["Shove"], 1),
        (vec!["Golem"], vec!["Toss"], 1),
        (vec!["Golem"], vec!["Cut"], 1),
        (vec!["Golem", "Bear", "Bear"], vec!["Press", "Each"], 3),
    ] {
        let mut t = game(cards.clone()).field(A, &field).hand(A, &hand).start();
        let first = t.all_on_field(field[0])[0];
        for name in &hand {
            let targets: &[Target] = if *name == "Each" { &[] } else { &[Target::Object(first)] };
            t.cast_and_resolve(A, name, targets);
        }
        assert_eq!(t.life(A), 20 + life, "{field:?} {hand:?}");
    }
}
