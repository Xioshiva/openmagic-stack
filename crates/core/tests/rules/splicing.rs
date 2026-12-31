//! Splice (rule 702.47) and cipher (702.99) with older rules: colours, costs, counterspells,
//! split cards, phasing, copies, thieves and players who leave.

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
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn fade() -> Json {
    does("Fade", json!([{"phase_out": {"what": {"target": 0}}}]))
}
fn blink() -> Json {
    does(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
fn shove() -> Json {
    does("Shove", json!([{"destroy": {"target": 0}}]))
}
fn steal() -> Json {
    does(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}
/// Counters a spell with mana value 1 or less.
fn hiss() -> Json {
    instant(
        "Hiss",
        &[json!({"spell": {"mana_value_at_most": 1}})],
        json!([{"counter": {"target": 0}}]),
    )
}
fn arcane(c: Json) -> Json {
    with(c, json!({"subtypes": ["Arcane"]}))
}
/// A black Arcane spell that gains 1 life.
fn murmur() -> Json {
    arcane(with(instant("Murmur", &[], json!([gain(1)])), json!({"colors": ["B"]})))
}
fn splice(c: Json, cost: Json, onto: Json) -> Json {
    with(c, json!({"keywords": [{"splice": {"cost": cost, "filter": onto}}]}))
}
/// Red, deals 2 damage to any target, or is spliced onto Arcane spells for {1}.
fn sparks() -> Json {
    let c = instant(
        "Sparks",
        &[json!("any_target")],
        json!([{"damage": {"amount": 2, "to": {"target": 0}}}]),
    );
    let c = with(c, json!({"colors": ["R"], "cost": "{3}{R}"}));
    splice(c, json!("{1}"), json!({"subtype": "Arcane"}))
}
fn object(t: &Table, name: &str) -> Option<Choice> {
    let this = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    t.options().iter().find(this).cloned()
}
fn pick(t: &mut Table, name: &str) {
    let c = object(t, name).unwrap_or_else(|| panic!("{name} is not among {:?}", t.options()));
    t.submit(c);
}
/// Splices these cards onto what is being cast, and answers the questions about targets.
fn with_these(t: &mut Table, cards: &[&str], targets: &[Target]) {
    for name in cards {
        t.until(|t| t.asked() == "splice");
        pick(t, name);
    }
    if t.asked() == "splice" {
        t.submit(Choice::Done);
    }
    let mut targets = targets.iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(*targets.next().expect("another target")),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert!(targets.next().is_none(), "too many targets given");
}
fn cast_with(t: &mut Table, name: &str, cards: &[&str], targets: &[Target]) {
    t.give_priority(A);
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    with_these(t, cards, targets);
}
fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
fn on(t: &mut Table, p: PlayerId, name: &str, what: &str) {
    let it = t.target(what);
    t.cast_and_resolve(p, name, &[it]);
}
fn at(p: PlayerId) -> Target {
    Target::Player(p)
}

// ---- Splice ----

/// Rule 702.47c: the spell keeps its own colour and mana value, also for what comes from
/// the other card.
#[test]
fn the_spell_stays_what_it_was() {
    let guard = |name: &str, color: &str| {
        with(
            creature(name, 3, 3),
            json!({"keywords": [{"protection": {"color": color}}]}),
        )
    };
    let cards = vec![
        murmur(),
        sparks(),
        hiss(),
        guard("Diver", "R"),
        guard("Angel", "B"),
        mana_rock("Rock", "{C}"),
    ];
    let mut t = game(cards)
        .field(A, &["Rock"])
        .field(B, &["Diver", "Angel"])
        .hand(A, &["Murmur", "Sparks"])
        .hand(B, &["Hiss"])
        .start();
    let id = t.in_hand(A, "Murmur");
    t.submit(Choice::Cast(id));
    pick(&mut t, "Sparks");
    let (diver, angel) = (t.target("Diver"), t.target("Angel"));
    assert!(t.options().contains(&Choice::Target(diver)));
    assert!(!t.options().contains(&Choice::Target(angel)));
    with_these(&mut t, &[], &[diver]);
    let id = t.game.stack()[0].id;
    let now = t.game.characteristics(id).unwrap();
    assert_eq!((now.mana_value, now.colors.len()), (0, 1));
    // Countered as a spell with mana value 0, and the other card stays in the hand.
    t.cast_and_resolve(B, "Hiss", &[Target::Object(id)]);
    assert!(t.in_graveyard(A, "Murmur") && t.holds(A, "Sparks"));
    assert_eq!((t.life(A), t.object("Diver").damage), (20, 0));
}

/// Rule 702.47c: "this" in the text is the spell on the stack, and not the card in the hand.
#[test]
fn a_text_about_itself() {
    let veil = splice(
        instant("Veil", &[], json!([gain(5), {"exile": "this"}])),
        json!([]),
        json!({"subtype": "Arcane"}),
    );
    let mut t = game(vec![murmur(), veil]).hand(A, &["Murmur", "Veil"]).start();
    cast_with(&mut t, "Murmur", &["Veil"], &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 26);
    assert!(t.in_exile("Murmur") && t.holds(A, "Veil"));
}

/// Rules 601.2f, 118.7: the splice cost is a part of the total cost, so what makes the spell
/// cheaper or more expensive counts for both, once.
#[test]
fn one_total_cost() {
    let change = |name: &str, by: i32| {
        enchantment(
            name,
            json!([{"change_cost": {"spells": {"subtype": "Arcane"}, "by": by}}]),
        )
    };
    let cards = vec![
        murmur(),
        sparks(),
        change("Cheap", -1),
        change("Dear", 1),
        mana_rock("Rock", "{C}"),
    ];
    for (field, used) in [(vec!["Cheap"], 0), (vec!["Rock"], 1), (vec!["Dear", "Rock", "Rock"], 2)] {
        let mut t = game(cards.clone())
            .field(A, &field)
            .hand(A, &["Murmur", "Sparks"])
            .start();
        cast_with(&mut t, "Murmur", &["Sparks"], &[at(B)]);
        let rocks = t.all_on_field("Rock");
        let tapped = rocks.iter().filter(|id| t.game.object(**id).unwrap().tapped);
        assert_eq!(tapped.count(), used, "{field:?}");
        t.resolve_all();
        assert_eq!(t.life(B), 18);
    }
    // One mana is not enough with the tax.
    let mut t = game(cards)
        .field(A, &["Dear", "Rock"])
        .hand(A, &["Murmur", "Sparks"])
        .start();
    t.cast(A, "Murmur", &[]);
    assert_eq!(t.game.stack().len(), 1);
}

/// 601.2b, 601.2h: a card is shown as the spell is cast, and can be discarded for its cost
/// afterwards. The spell has its text all the same.
#[test]
fn it_is_discarded_for_the_cost() {
    let price = with(
        murmur(),
        json!({"name": "Price", "additional_costs": [{"discard": {}}]}),
    );
    let mut t = game(vec![price, sparks(), mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Price", "Sparks"])
        .start();
    cast_with(&mut t, "Price", &["Sparks"], &[at(B)]);
    assert!(t.in_graveyard(A, "Sparks"));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 18));
}

/// Rule 118.8: what is spliced has to be paid also if the spell itself is free, and
/// something can be spliced again each time it is cast.
#[test]
fn a_free_spell() {
    let echo = with(
        murmur(),
        json!({"name": "Echo", "keywords": ["rebound"], "cost": "{1}"}),
    );
    let mut t = game(vec![echo, sparks(), mana_rock("Rock", "{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Echo", "Sparks"])
        .start();
    cast_with(&mut t, "Echo", &["Sparks"], &[at(B)]);
    t.resolve_all();
    assert!(t.in_exile("Echo"));
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    with_these(&mut t, &["Sparks"], &[at(B)]);
    t.resolve_all();
    assert!(t.object("Rock").tapped);
    assert_eq!((t.life(A), t.life(B)), (22, 16));
    assert!(t.in_graveyard(A, "Echo") && t.holds(A, "Sparks"));
}

/// The text comes after the modes that were chosen, and its target is one of its own
/// (702.47b).
#[test]
fn a_spell_with_modes() {
    let hit = |n: u32| json!({"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": n, "to": {"target": 0}}}]});
    let choice = arcane(card(
        "Choice",
        json!({"types": ["instant"], "spell": {"choose": 2, "modes": [
            {"effects": [gain(3)]}, hit(1), hit(5)]}}),
    ));
    let mut t = game(vec![choice, sparks(), creature("Bear", 2, 3), mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .field(B, &["Bear"])
        .hand(A, &["Choice", "Sparks"])
        .start();
    let bear = t.target("Bear");
    let id = t.in_hand(A, "Choice");
    t.submit(Choice::Cast(id));
    let mut spliced = false;
    while t.asked() != "choose_target" {
        let c = match t.asked().as_str() {
            "splice" if spliced => Choice::Done,
            "splice" => {
                spliced = true;
                object(&t, "Sparks").unwrap()
            }
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    // The first two modes: 3 life, and 1 damage to the Bear. Then 2 more from the Sparks.
    with_these(&mut t, &[], &[bear, bear]);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Bear")), (23, false));
}

/// Rule 115.7: all targets change, also those that are there because of the other card.
#[test]
fn other_targets() {
    let dart = instant(
        "Dart",
        &[json!("any_target")],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let turn = instant(
        "Turn",
        &[json!({"spell": "any"})],
        json!([{"change_targets": {"of": {"target": 0}, "to": "you"}}]),
    );
    let mut t = game(vec![arcane(dart), sparks(), turn, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Dart", "Sparks"])
        .hand(B, &["Turn"])
        .start();
    cast_with(&mut t, "Dart", &["Sparks"], &[at(B), at(B)]);
    t.cast_and_resolve(B, "Turn", &[top(&t)]);
    assert_eq!((t.life(A), t.life(B)), (20, 17));
}

/// Rules 608.2b, 702.47d: one target that is still legal is enough, whichever part it is for.
#[test]
fn one_of_two_targets_is_gone() {
    let dart = instant(
        "Dart",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}, gain(1)]),
    );
    let mut t = game(vec![
        arcane(dart),
        sparks(),
        shove(),
        creature("Bear", 2, 2),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Rock"])
    .field(B, &["Bear"])
    .hand(A, &["Dart", "Sparks"])
    .hand(B, &["Shove"])
    .start();
    let bear = t.target("Bear");
    cast_with(&mut t, "Dart", &["Sparks"], &[bear, at(B)]);
    on(&mut t, B, "Shove", "Bear");
    assert_eq!((t.life(A), t.life(B)), (21, 18));
}

/// "Splice onto instant or sorcery" onto both halves of a card with fuse: left, right, then
/// the spliced text. The halves have targets of their own.
#[test]
fn spliced_onto_two_halves() {
    let hit = json!({"damage": {"amount": 1, "to": {"target": 0}}});
    let half = |name: &str, more: Json| {
        json!({"name": name, "cost": "{0}", "types": ["instant"], "spell": {
        "targets": [{"what": "any_target"}], "effects": [hit, more]}})
    };
    let both = json!({"name": "Ice Snow", "layout": "fuse", "faces": [half("Ice", gain(1)), half("Snow", gain(2))]});
    let any = json!({"any_of": [{"type": "instant"}, {"type": "sorcery"}]});
    let dream = splice(
        instant(
            "Dream",
            &[json!({"player": "any"})],
            json!([{"draw": {"who": {"target": 0}}}]),
        ),
        json!([]),
        any,
    );
    let mut t = game(vec![both, dream, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Ice Snow", "Dream"])
        .start();
    let bear = t.target("Bear");
    let cards = t.hand_size(B);
    t.give_priority(A);
    let way = t.game.view(A).casting.clone();
    let way = way
        .iter()
        .find(|w| t.game.name(w.object) == "Ice Snow" && w.name == "Ice Snow");
    let way = way.expect("both halves can be cast").clone();
    let this = |c: &&Choice| match c {
        Choice::Cast(id) => (*id, 0) == (way.object, way.way),
        Choice::CastAs { object, way: w, .. } => (*object, *w) == (way.object, way.way),
        _ => false,
    };
    let c = t.options().iter().find(this).unwrap().clone();
    t.submit(c);
    with_these(&mut t, &["Dream"], &[bear, at(B), at(B)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.object("Bear").damage), (23, 19, 1));
    assert_eq!(t.hand_size(B), cards + 1);
    assert!(t.holds(A, "Dream"));
}

/// Rule 603.2: something has been cast once, with one card more in the text, and the spell
/// targets what the text of the other card says.
#[test]
fn what_triggers() {
    let cards = vec![
        murmur(),
        sparks(),
        mana_rock("Rock", "{C}"),
        creature("Bear", 2, 2),
        watcher("Bell", json!({"casts_spell": {}})),
        watcher(
            "Mark",
            json!({"becomes_target": {"what": {"named": "Bear"}, "by": "any"}}),
        ),
    ];
    let mut t = game(cards)
        .field(A, &["Rock", "Bell", "Mark"])
        .field(B, &["Bear"])
        .hand(A, &["Murmur", "Sparks"])
        .start();
    let bear = t.target("Bear");
    cast_with(&mut t, "Murmur", &["Sparks"], &[bear]);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Bear")), (23, false));
}

// ---- Cipher ----

/// A sorcery that gains 1 life, with cipher.
fn secret() -> Json {
    card(
        "Secret",
        json!({"types": ["sorcery"], "keywords": ["cipher"], "spell": {"effects": [gain(1)]}}),
    )
}
/// The same with these cards, encoded on the Bear.
fn encoded(more: Vec<Json>, field: &[&str], hand: &[&str]) -> Table {
    let mut cards = vec![secret(), creature("Bear", 2, 2)];
    cards.extend(more);
    let mut t = game(cards)
        .field(A, &[&["Bear"], field].concat())
        .hand(A, &[&["Secret"], hand].concat())
        .start();
    t.cast(A, "Secret", &[]);
    t.resolve();
    pick(&mut t, "Bear");
    assert!(t.in_exile("Secret"));
    t
}
/// Attacks with the Bear and casts every copy. How much life that was.
fn copies(t: &mut Table) -> i32 {
    let before = t.life(A);
    t.go_to_attackers();
    t.attack(&["Bear"]);
    let turn = t.game.turn();
    loop {
        t.until(|t| t.asked() == "may_cast" || t.game.turn() > turn);
        if t.asked() != "may_cast" {
            return t.life(A) - before;
        }
        t.submit(t.options()[0].clone());
    }
}

/// Rules 702.99c, 702.26d: the card is still encoded when the creature is back from being
/// phased out, and the card was in exile all the time.
#[test]
fn encoded_and_phased_out() {
    let mut t = encoded(vec![fade()], &[], &["Fade"]);
    on(&mut t, A, "Fade", "Bear");
    assert!(t.in_exile("Secret"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.in_exile("Secret"));
    assert_eq!(copies(&mut t), 1);
}

/// Rule 400.7: a creature that leaves and returns is a new one.
#[test]
fn encoded_and_gone_for_a_moment() {
    let mut t = encoded(vec![blink()], &[], &["Blink"]);
    on(&mut t, A, "Blink", "Bear");
    assert!(t.in_exile("Secret"));
    assert_eq!(copies(&mut t), 0);
}

/// Rules 613.7a, 702.99a: the creature has the ability because of the card. What takes away
/// all abilities later takes away this one, too, but not what was there before.
#[test]
fn the_creature_loses_its_abilities() {
    let numb = does(
        "Numb",
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"], "until": "forever"}}]),
    );
    let mut t = encoded(vec![numb.clone()], &[], &["Numb"]);
    on(&mut t, A, "Numb", "Bear");
    assert_eq!(copies(&mut t), 0);

    let mut t = game(vec![secret(), creature("Bear", 2, 2), numb])
        .field(A, &["Bear"])
        .hand(A, &["Secret", "Numb"])
        .start();
    on(&mut t, A, "Numb", "Bear");
    t.cast(A, "Secret", &[]);
    t.resolve();
    pick(&mut t, "Bear");
    assert_eq!(copies(&mut t), 1);
}

/// Rule 702.99c: it stays encoded on something that isn't a creature any more.
#[test]
fn no_creature_for_a_while() {
    let stone = does(
        "Stone",
        json!([{"modify": {"what": {"target": 0}, "gives": [{"set_types": ["artifact"]}]}}]),
    );
    let mut t = encoded(vec![stone], &[], &["Stone"]);
    on(&mut t, A, "Stone", "Bear");
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(copies(&mut t), 1);
}

/// Each combat damage step makes a copy, and so does each card that is encoded.
#[test]
fn more_than_one_copy() {
    let fury = does(
        "Fury",
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "double_strike"}]}}]),
    );
    let mut t = encoded(vec![fury], &[], &["Secret", "Fury"]);
    t.cast(A, "Secret", &[]);
    t.resolve();
    pick(&mut t, "Bear");
    on(&mut t, A, "Fury", "Bear");
    assert_eq!(copies(&mut t), 4);
}

/// Rule 608.2b: if its targets are gone, nothing of it happens, and the card goes to the
/// graveyard.
#[test]
fn it_does_not_resolve() {
    let grasp = card(
        "Grasp",
        json!({"types": ["sorcery"], "keywords": ["cipher"],
            "spell": {"targets": [{"what": a_creature()}], "effects": [{"tap": {"target": 0}}]}}),
    );
    let cards = vec![grasp, shove(), creature("Bear", 2, 2), creature("Wolf", 3, 3)];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .field(B, &["Wolf"])
        .hand(A, &["Grasp"])
        .hand(B, &["Shove"])
        .start();
    let wolf = t.target("Wolf");
    t.cast(A, "Grasp", &[wolf]);
    on(&mut t, B, "Shove", "Wolf");
    assert!(t.has_priority() && t.in_graveyard(A, "Grasp"));
}

/// Rules 702.34a, 702.88a: cipher exiles the card before it could leave the stack in the way
/// of flashback or rebound, so it is encoded, and it is not cast once more.
#[test]
fn flashback_and_rebound() {
    let again = with(secret(), json!({"name": "Again", "flashback": "{0}"}));
    let echo = with(secret(), json!({"name": "Echo", "keywords": ["rebound", "cipher"]}));
    let mut s = game(vec![again, echo, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Echo"]);
    s.seat(A).graveyard = vec!["Again".into()];
    let mut t = s.start();
    t.cast_by(A, "Again", "flashback");
    t.resolve();
    pick(&mut t, "Bear");
    t.cast(A, "Echo", &[]);
    t.resolve();
    pick(&mut t, "Bear");
    assert!(t.in_exile("Again") && t.in_exile("Echo"));
    assert_eq!(copies(&mut t), 2);
    let life = t.life(A);
    t.until(|t| t.asked() == "may_cast" || t.game.turn() == 3 && t.game.step() == Step::Draw);
    assert_eq!((t.asked().as_str(), t.life(A)), ("priority", life));
}

/// Rule 702.99c: once the card isn't in exile any more, the creature has nothing of it.
#[test]
fn the_card_leaves_exile() {
    let fetch = instant(
        "Fetch",
        &[],
        json!([{"return_to_hand": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "any"}}}]),
    );
    let mut t = encoded(vec![fetch], &[], &["Fetch"]);
    t.cast_and_resolve(A, "Fetch", &[]);
    assert!(t.holds(A, "Secret"));
    assert_eq!(copies(&mut t), 0);
}

/// Rule 707.2: a copy of the creature has no part in it.
#[test]
fn a_copy_of_the_creature() {
    let twin = does("Twin", json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = encoded(vec![twin], &[], &["Twin"]);
    let bear = t.on_field("Bear");
    on(&mut t, A, "Twin", "Bear");
    let twin = *t.all_on_field("Bear").iter().find(|id| **id != bear).unwrap();
    assert!(t.game.characteristics(twin).unwrap().abilities.is_empty());
    assert!(!t.game.characteristics(bear).unwrap().abilities.is_empty());
}

/// Rule 800.4a: the card leaves the game with its owner, and the thief has a Bear without
/// a secret.
#[test]
fn its_owner_leaves() {
    let mut t = game(vec![secret(), creature("Bear", 2, 2), blink(), steal()])
        .players(3)
        .field(B, &["Bear"])
        .hand(A, &["Secret", "Steal"])
        .hand(B, &["Steal"])
        .start();
    on(&mut t, A, "Steal", "Bear");
    t.cast(A, "Secret", &[]);
    t.resolve();
    pick(&mut t, "Bear");
    on(&mut t, B, "Steal", "Bear");
    assert!(!t.now("Bear").abilities.is_empty());
    t.leave(A);
    assert!(t.lives("Bear") && !t.in_exile("Secret"));
    assert!(t.now("Bear").abilities.is_empty());
}

/// Rule 730.2: what mutates onto the creature doesn't make a new permanent of it.
#[test]
fn something_mutates_onto_it() {
    let beast = with(
        creature("Beast", 5, 5),
        json!({"subtypes": ["Beast"], "cost": "{4}", "keywords": [{"mutate": "{0}"}]}),
    );
    let mut t = encoded(vec![beast], &[], &["Beast"]);
    let bear = t.target("Bear");
    t.cast_by_at(A, "Beast", "mutate", &[bear]);
    t.resolve();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    let Target::Object(id) = bear else { unreachable!() };
    let before = t.life(A);
    t.go_to_attackers();
    let name = t.game.name(id).to_string();
    t.attack(&[&name]);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert_eq!(t.life(A), before + 1);
}
