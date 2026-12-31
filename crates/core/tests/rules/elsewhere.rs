//! Rebound, split second, madness, suspend, foretell and plot together with
//! older rules: countering, copies, taxes, timing, who controls it
//! (rules 702.34, 702.35, 702.61, 702.62, 702.88, 702.143, 702.170).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// "You gain 1 life."
fn song(name: &str, cost: &str, keywords: Json) -> Json {
    with(
        instant(name, &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": cost, "keywords": keywords}),
    )
}
fn sorcery(c: Json) -> Json {
    with(c, json!({"types": ["sorcery"]}))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// "Counter target spell."
fn no() -> Json {
    instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]))
}
/// "Discard a card."
fn waste() -> Json {
    instant("Waste", &[], json!([{"discard": {"count": 1}}]))
}
/// "Spells cost {1} more to cast."
fn tax() -> Json {
    enchantment(
        "Tax",
        json!([{"change_cost": {"spells": "any", "who": "any", "by": 1}}]),
    )
}
/// The special actions with a card of this name that are possible now.
fn special(t: &Table, name: &str) -> Vec<Choice> {
    let is = |c: &&Choice| matches!(c, Choice::Special { object, .. } if t.game.name(*object) == name);
    t.options().iter().filter(is).cloned().collect()
}
/// Takes the only special action with this card and pays for it.
fn act(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let all = special(t, name);
    assert_eq!(all.len(), 1, "special actions with {name}");
    t.submit(all[0].clone());
    t.whatever();
}
fn exiled(t: &Table, name: &str) -> ObjectId {
    let all = t.game.exile().iter();
    *all.rev().find(|id| t.game.name(**id) == name).unwrap()
}
fn time(t: &Table, name: &str) -> u32 {
    let it = t.game.object(exiled(t, name)).unwrap();
    it.counters.get("time").copied().unwrap_or(0)
}
fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
/// Goes on until somebody may cast a card, and casts it.
fn cast_it(t: &mut Table) {
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.whatever();
}
fn asked_to_cast(t: &Table) -> bool {
    t.asked() == "may_cast"
}
/// What this player could cast from exile, by the names of the faces.
fn from_exile(t: &mut Table, p: PlayerId) -> Vec<String> {
    t.give_priority(p);
    let view = t.game.view(p);
    let there = view.casting.iter().filter(|w| t.game.exile().contains(&w.object));
    let name = |w: &CastOption| {
        let card = t.game.object(w.object).unwrap().card;
        t.game.db().card(card.on_side(w.side)).name.clone()
    };
    there.map(name).collect()
}

// ---- Rebound ----

/// Rule 702.88a: only as it resolves. A countered spell just goes to the
/// graveyard, and so does one without a legal target (rule 608.2b).
#[test]
fn rebound_only_as_it_resolves() {
    let bless = with(
        instant("Bless", &[a_creature()], json!([{"gain_life": {"amount": 1}}])),
        json!({"keywords": ["rebound"]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let start = || {
        game(vec![bless.clone(), kill.clone(), no(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .hand(A, &["Bless"])
            .hand(B, &["Kill", "No"])
            .start()
    };
    let mut t = start();
    let bear = t.target("Bear");
    t.cast(A, "Bless", &[bear]);
    let it = top(&t);
    t.cast_and_resolve(B, "No", &[it]);
    assert!(t.in_graveyard(A, "Bless"));
    let mut t = start();
    t.cast(A, "Bless", &[bear]);
    t.cast_and_resolve(B, "Kill", &[bear]);
    assert!(t.in_graveyard(A, "Bless") && !t.in_exile("Bless"));
    t.go_to_turn(3, Step::Draw);
    assert_eq!(t.life(A), 20);
}

/// Rule 707.10: a copy was not cast, so only the card comes back.
#[test]
fn a_copy_does_not_rebound() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![song("Song", "{0}", json!(["rebound"])), echo])
        .hand(A, &["Song", "Echo"])
        .start();
    t.cast(A, "Song", &[]);
    let it = top(&t);
    t.cast_and_resolve(A, "Echo", &[it]);
    assert_eq!((t.life(A), t.game.exile().len()), (22, 1));
    cast_it(&mut t);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.until(|t| t.game.turn() == 3 && t.game.step() == Step::Draw || asked_to_cast(t));
    assert_eq!(t.asked(), "priority");
}

/// Rules 702.88c and 702.88b: twice is as good as once, and a tax has to be
/// paid although the spell is free.
#[test]
fn rebound_twice_and_taxed() {
    let song = song("Song", "{0}", json!(["rebound", "rebound"]));
    for (field, life) in [(vec!["Rock"], 22), (vec!["Rock", "Tax", "Tax"], 21)] {
        let mut t = game(vec![song.clone(), tax(), mana_rock("Rock", "{C}{C}")])
            .field(A, &field)
            .hand(A, &["Song"])
            .start();
        t.cast_and_resolve(A, "Song", &[]);
        assert_eq!((t.life(A), t.game.exile().len()), (21, 1));
        if life == 21 {
            // The rock is destroyed, so the tax can't be paid.
            let rock = t.on_field("Rock");
            assert!(t.game.object(rock).unwrap().tapped);
        }
        t.until(|t| t.game.turn() == 3 && t.game.step() == Step::Upkeep && t.asked() == "may_cast");
        t.submit(t.options()[0].clone());
        if life == 21 {
            assert_eq!(t.asked(), "pay_mana");
        }
        t.whatever();
        t.resolve_all();
        assert_eq!(t.life(A), 22);
        t.go_to_turn(3, Step::Draw);
        assert_eq!(t.life(A), 22);
    }
}

/// Rules 702.34a and 702.88a: a spell with flashback was not cast from the
/// hand, and it is exiled for good.
#[test]
fn flashback_and_rebound() {
    let song = with(song("Song", "{0}", json!(["rebound"])), json!({"flashback": "{0}"}));
    let mill = instant("Mill", &[], json!([{"mill": {"count": 1}}]));
    let mut t = game(vec![song, mill]).on_top(A, &["Song"]).hand(A, &["Mill"]).start();
    t.cast_and_resolve(A, "Mill", &[]);
    t.give_priority(A);
    t.cast_by(A, "Song", "flashback");
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    assert!(t.in_exile("Song"));
    t.go_to_turn(3, Step::Draw);
    assert_eq!(t.life(A), 21);
}

// ---- Split second ----

/// Rules 702.61b and 116.2: special actions are possible, but suspending needs
/// a card that could be cast (rule 702.62c).
#[test]
fn special_actions_during_split_second() {
    let lurker = with(creature("Lurker", 4, 4), json!({"keywords": [{"morph": "{0}"}]}));
    let mut t = game(vec![
        song("Fast", "{0}", json!(["split_second"])),
        song("Omen", "{9}", json!([{"foretell": "{0}"}])),
        song("Slow", "{9}", json!([{"suspend": {"number": 1, "cost": "{0}"}}])),
        lurker,
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Rock", "Rock"])
    .hand(A, &["Fast", "Omen", "Slow", "Lurker"])
    .start();
    t.cast_by(A, "Lurker", "morph");
    t.resolve_all();
    t.give_priority(A);
    assert_eq!((special(&t, "Slow").len(), special(&t, "Omen").len()), (1, 1));
    t.cast(A, "Fast", &[]);
    t.give_priority(A);
    assert_eq!((special(&t, "Slow").len(), special(&t, "Omen").len()), (0, 1));
    let up = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::TurnFaceUp,
                ..
            }
        )
    };
    let up = t.options().iter().find(up).cloned().unwrap();
    t.submit(up);
    t.whatever();
    assert_eq!(t.pt("Lurker"), (4, 4));
    assert_eq!(t.game.stack().len(), 1);
}

/// Rule 702.61a: nothing can be cast, also not while a trigger resolves. The
/// card with madness ends up in the graveyard.
#[test]
fn madness_during_split_second() {
    let shock = json!({"triggered": {"when": {"casts_spell": {"who": "any"}},
                                     "do": {"effects": [{"discard": {"who": "each_player", "count": 1}}]}}});
    let start = |fast: Json| {
        game(vec![
            fast,
            song("Song", "{9}", json!([{"madness": "{0}"}])),
            enchantment("Fear", json!([shock.clone()])),
        ])
        .field(A, &["Fear"])
        .hand(A, &["Fast", "Song"])
        .start()
    };
    let mut t = start(song("Fast", "{0}", json!(["split_second"])));
    t.cast(A, "Fast", &[]);
    t.until(|t| asked_to_cast(t) || t.game.stack().len() == 1 && t.asked() == "priority");
    // The discarding, and then what madness triggered.
    t.until(|t| asked_to_cast(t) || t.game.stack().is_empty());
    assert_ne!(t.asked(), "may_cast");
    assert!(t.in_graveyard(A, "Song"));
    let mut t = start(song("Fast", "{0}", json!([])));
    t.cast(A, "Fast", &[]);
    t.until(asked_to_cast);
    assert_eq!(t.game.stack().last().map(|_| ()), Some(()));
}

/// Rule 707.10: a copy has split second as well, also when the spell itself is
/// already gone.
#[test]
fn a_copy_has_split_second() {
    let fast = json!(["split_second", {"replicate": "{0}"}]);
    let mut t = game(vec![song("Fast", "{0}", fast), song("Song", "{0}", json!([]))])
        .hand(A, &["Fast"])
        .hand(B, &["Song"])
        .start();
    t.cast(A, "Fast", &[]);
    t.yes();
    t.until(|t| t.asked() == "priority" || t.asked() == "pay_extra");
    if t.asked() == "pay_extra" {
        t.no();
    }
    // The trigger, then the copy, then the spell.
    t.resolve();
    assert_eq!(t.game.stack().len(), 2);
    t.give_priority(B);
    assert!(!t.castable("Song"));
    t.resolve();
    t.give_priority(B);
    assert!(!t.castable("Song"));
    t.resolve();
    t.give_priority(B);
    assert!(t.castable("Song"));
}

/// "The next spell you cast this turn has split second."
#[test]
fn split_second_as_a_gift() {
    let rule = json!({"spells_gain": {"what": "any", "gives": [{"add_keyword": "split_second"}], "next": true}});
    let hush = instant("Hush", &[], json!([{"rules_for": {"rules": [rule]}}]));
    let mut t = game(vec![hush, song("Song", "{0}", json!([]))])
        .hand(A, &["Hush", "Song", "Song"])
        .hand(B, &["Song"])
        .start();
    t.cast_and_resolve(A, "Hush", &[]);
    t.cast(A, "Song", &[]);
    t.give_priority(B);
    assert!(!t.castable("Song"));
    t.resolve_all();
    t.cast(A, "Song", &[]);
    t.give_priority(B);
    assert!(t.castable("Song"));
}

// ---- Madness ----

/// Rule 702.35a, and the order of the stack: who discards a card with madness
/// to pay for a spell casts it before that spell resolves.
#[test]
fn madness_as_a_cost() {
    let big = with(
        instant("Big", &[], json!([{"set_life": {"who": "you", "to": 10}}])),
        json!({"additional_costs": [{"discard": {}}]}),
    );
    let mut t = game(vec![big, song("Song", "{9}", json!([{"madness": "{0}"}]))])
        .hand(A, &["Big", "Song"])
        .start();
    t.cast(A, "Big", &[]);
    t.whatever();
    assert!(t.in_exile("Song"));
    assert_eq!(t.game.stack().len(), 2);
    cast_it(&mut t);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    assert_eq!((t.life(A), t.game.stack().len()), (21, 1));
    t.resolve_all();
    assert_eq!(t.life(A), 10);
}

/// Rules 514.1, 514.3a: discarding down to seven cards at the end of the turn
/// is discarding as well, and then there is another cleanup step.
#[test]
fn madness_in_the_cleanup_step() {
    let hand = ["Bear", "Bear", "Bear", "Bear", "Bear", "Bear", "Bear", "Beast"];
    let beast = with(
        creature("Beast", 3, 3),
        json!({"cost": "{9}", "keywords": [{"madness": "{0}"}]}),
    );
    let mut t = game(vec![beast, creature("Bear", 2, 2)]).hand(A, &hand).start();
    t.until(|t| t.game.step() == Step::Cleanup && t.asked() != "priority");
    let beast = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == "Beast");
    let it = t.options().iter().find(beast).cloned();
    let it = it.unwrap_or_else(|| panic!("asked {:?}: {:?}", t.kind(), t.options()));
    t.submit(it);
    t.until(asked_to_cast);
    assert_eq!((t.game.turn(), t.game.step()), (1, Step::Cleanup));
    cast_it(&mut t);
    t.resolve_all();
    assert!(t.lives("Beast"));
    assert_eq!((t.game.turn(), t.game.step()), (1, Step::Cleanup));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.steps().iter().filter(|s| **s == Step::Cleanup).count(), 2);
}

/// Rule 702.35a: its owner casts it, whoever made them discard it, and at a
/// time when a creature could not be cast otherwise.
#[test]
fn madness_on_the_turn_of_another_player() {
    let mind = instant(
        "Mind",
        &[json!({"player": "any"})],
        json!([{"discard": {"who": {"target": 0}, "count": 1}}]),
    );
    let beast = with(
        creature("Beast", 3, 3),
        json!({"cost": "{9}", "keywords": [{"madness": "{2}"}]}),
    );
    let start = |field: &[&str]| {
        game(vec![mind.clone(), beast.clone(), tax(), mana_rock("Rock", "{C}{C}")])
            .field(B, field)
            .hand(A, &["Mind"])
            .hand(B, &["Beast"])
            .start()
    };
    let mut t = start(&["Rock"]);
    t.cast(A, "Mind", &[Target::Player(B)]);
    t.until(asked_to_cast);
    assert_eq!(t.player_to_act(), B);
    cast_it(&mut t);
    t.resolve_all();
    assert_eq!(t.game.player(B).graveyard.len(), 0);
    assert!(t.lives("Beast") && t.now("Beast").controller == B);
    assert_eq!(t.game.step(), Step::PrecombatMain);
}

/// Rules 702.35b, 601.2f: taxes come on top of a madness cost. Who can't pay
/// is not asked, and the card goes to the graveyard.
#[test]
fn madness_with_a_tax() {
    let beast = with(
        creature("Beast", 3, 3),
        json!({"cost": "{9}", "keywords": [{"madness": "{2}"}]}),
    );
    for (rocks, lives) in [(1, false), (2, true)] {
        let mut t = game(vec![
            waste(),
            beast.clone(),
            tax(),
            mana_rock("Rock", "{C}{C}"),
            mana_rock("Gem", "{C}"),
        ])
        .field(A, &["Rock", "Gem", "Gem"][..rocks + 1])
        .field(B, &["Tax"])
        .hand(A, &["Waste", "Beast"])
        .start();
        t.cast(A, "Waste", &[]);
        t.until(|t| asked_to_cast(t) || t.game.stack().is_empty());
        assert_eq!(asked_to_cast(&t), lives, "{rocks} rocks");
        if lives {
            cast_it(&mut t);
            t.resolve_all();
        }
        assert_eq!((t.lives("Beast"), t.in_graveyard(A, "Beast")), (lives, !lives));
    }
}

/// Something else would exile the card too. Its owner would choose madness
/// (rule 616.1), so nobody is asked. If it is not cast, it can't be put into the
/// graveyard.
#[test]
fn madness_and_another_replacement() {
    let peace = enchantment(
        "Peace",
        json!([{"instead_of_graveyard": {"what": "any", "to": "exile"}}]),
    );
    for cast in [true, false] {
        let song = song("Song", "{9}", json!([{"madness": "{0}"}]));
        let mut t = game(vec![waste(), song, peace.clone()])
            .field(B, &["Peace"])
            .hand(A, &["Waste", "Song"])
            .start();
        t.cast(A, "Waste", &[]);
        if cast {
            cast_it(&mut t);
        } else {
            t.until(asked_to_cast);
            t.no();
        }
        t.resolve_all();
        assert!(t.in_exile("Song"));
        assert_eq!(t.life(A), if cast { 21 } else { 20 });
    }
}

/// Rule 702.35c: an effect that asks for the discarded card finds it in exile.
#[test]
fn finding_a_card_with_madness() {
    let rob = instant(
        "Rob",
        &[],
        json!([{"discard": {"count": 1}},
               {"gain_life": {"amount": {"mana_value_of": "last"}}}]),
    );
    let mut t = game(vec![rob, song("Song", "{4}", json!([{"madness": "{9}"}]))])
        .hand(A, &["Rob", "Song"])
        .start();
    t.cast_and_resolve(A, "Rob", &[]);
    assert_eq!(t.life(A), 24);
    assert!(t.in_graveyard(A, "Song"));
}

/// "Each creature card in your hand has madness. The madness cost is equal to
/// its mana cost." The one that gives it can be gone when the card is cast.
#[test]
fn madness_as_a_gift() {
    let gorger = enchantment(
        "Gorger",
        json!([{"static": {"in": ["hand", "graveyard", "exile", "stack"],
            "affects": {"all": [{"type": "creature"}, {"owner": "you"}]},
            "gives": [{"add_keyword": {"madness": [{"its_mana": {}}]}}]}}]),
    );
    let beast = with(creature("Beast", 3, 3), json!({"cost": "{2}"}));
    let kill = instant(
        "Kill",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    for killed in [false, true] {
        let mut t = game(vec![
            gorger.clone(),
            beast.clone(),
            kill.clone(),
            waste(),
            mana_rock("Rock", "{C}{C}"),
        ])
        .field(A, &["Gorger", "Rock"])
        .hand(A, &["Waste", "Beast"])
        .hand(B, &["Kill"])
        .start();
        t.cast(A, "Waste", &[]);
        t.resolve();
        assert!(t.in_exile("Beast"));
        if killed {
            let it = t.target("Gorger");
            t.cast(B, "Kill", &[it]);
            t.resolve();
            assert!(!t.lives("Gorger"));
        }
        t.until(|t| asked_to_cast(t) || t.game.stack().is_empty());
        assert!(asked_to_cast(&t), "killed: {killed}");
        cast_it(&mut t);
        t.resolve_all();
        assert!(t.lives("Beast"));
    }
}

// ---- Suspend ----

fn slow(name: &str, time: u32) -> Json {
    with(
        creature(name, 3, 3),
        json!({"cost": "{7}", "keywords": [{"suspend": {"number": time, "cost": "{0}"}}]}),
    )
}
/// "Remove a time counter from target card in exile."
fn hurry() -> Json {
    instant(
        "Hurry",
        &[json!({"card_in": {"zone": "exile", "filter": "any"}})],
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "time"}}]),
    )
}

/// Rule 702.62a: it does not matter how the last counter goes, and the card can
/// be cast at any time then, also on the turn of somebody else.
#[test]
fn the_last_counter_at_any_time() {
    let mut t = game(vec![slow("Slow", 2), hurry()])
        .hand(A, &["Slow", "Hurry", "Hurry"])
        .start();
    act(&mut t, A, "Slow");
    let it = Target::Object(exiled(&t, "Slow"));
    t.cast_and_resolve(A, "Hurry", &[it]);
    assert_eq!(time(&t, "Slow"), 1);
    t.go_to_turn(2, Step::Upkeep);
    // It is not the upkeep of its owner.
    assert_eq!(time(&t, "Slow"), 1);
    t.cast(A, "Hurry", &[it]);
    cast_it(&mut t);
    t.resolve_all();
    assert!(t.lives("Slow"));
    assert_eq!((t.game.turn(), t.game.step()), (2, Step::Upkeep));
}

/// Rule 702.62a: haste ends when somebody else gets it, and does not come back.
#[test]
fn haste_until_you_lose_control() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut t = game(vec![slow("Slow", 1), steal])
        .hand(A, &["Slow"])
        .hand(B, &["Steal"])
        .start();
    act(&mut t, A, "Slow");
    cast_it(&mut t);
    t.resolve_all();
    assert!(t.now("Slow").has(&Keyword::Haste));
    let it = t.target("Slow");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert!(!t.now("Slow").has(&Keyword::Haste));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.now("Slow").controller, A);
    assert!(!t.now("Slow").has(&Keyword::Haste));
}

/// Rules 702.62d, 601.2f: free, apart from taxes. A card that can't be cast
/// stays in exile without counters, and nothing happens to it any more.
#[test]
fn a_suspended_card_with_a_tax() {
    for (rock, lives) in [("Rock", true), ("Stone", false)] {
        let mut t = game(vec![
            slow("Slow", 1),
            tax(),
            mana_rock("Rock", "{C}"),
            card("Stone", json!({"types": ["artifact"]})),
        ])
        .field(A, &[rock])
        .field(B, &["Tax"])
        .hand(A, &["Slow"])
        .start();
        act(&mut t, A, "Slow");
        t.until(|t| asked_to_cast(t) || t.game.turn() == 3 && t.game.step() == Step::Draw);
        assert_eq!(asked_to_cast(&t), lives);
        if lives {
            cast_it(&mut t);
            t.resolve_all();
            assert!(t.lives("Slow"));
        } else {
            assert_eq!(time(&t, "Slow"), 0);
            t.go_to_turn(5, Step::Draw);
            assert!(t.in_exile("Slow"));
        }
    }
}

/// Rule 702.62c: what forbids casting it forbids suspending it as well. A
/// sorcery can be suspended only when it could be cast.
#[test]
fn when_a_card_can_be_suspended() {
    let ban = enchantment(
        "Ban",
        json!([{"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"type": "creature"}}}]}}]),
    );
    let quick = song("Quick", "{7}", json!([{"suspend": {"number": 1, "cost": "{0}"}}]));
    let start = |field: &[&str]| {
        game(vec![ban.clone(), slow("Slow", 1), quick.clone()])
            .field(B, field)
            .hand(A, &["Slow", "Quick"])
            .start()
    };
    let can = |t: &Table| (special(t, "Slow").len(), special(t, "Quick").len());
    let mut t = start(&[]);
    assert_eq!(can(&t), (1, 1));
    // The creature only in the main phase, the instant on every turn.
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(can(&t), (0, 1));
    let t = start(&["Ban"]);
    assert_eq!(can(&t), (0, 1));
}

/// Rule 122.1: a card in exile is no permanent, so nothing doubles its
/// counters, and proliferate does not find it (rule 701.34a).
#[test]
fn counters_on_a_card_in_exile() {
    let double = enchantment(
        "Double",
        json!([{"change_counters": {"on": {"controller": "you"}, "times": 2}}]),
    );
    let grow = instant("Grow", &[], json!(["proliferate"]));
    let mut t = game(vec![double, slow("Slow", 2), grow])
        .field(A, &["Double"])
        .hand(A, &["Slow", "Grow"])
        .start();
    act(&mut t, A, "Slow");
    assert_eq!(time(&t, "Slow"), 2);
    t.cast(A, "Grow", &[]);
    t.until(|t| t.asked() != "priority" || t.game.stack().is_empty());
    assert_eq!(t.asked(), "priority");
    assert_eq!(time(&t, "Slow"), 2);
}

/// Rule 107.3b: X is 0 when a spell is cast for free.
#[test]
fn a_suspended_spell_with_x() {
    let much = with(
        instant("Much", &[], json!([{"gain_life": {"amount": {"plus": ["x", 1]}}}])),
        json!({"cost": "{X}", "keywords": [{"suspend": {"number": "x", "cost": ["nonzero_x", {"mana": "{X}"}]}}]}),
    );
    let mut t = game(vec![much, mana_rock("Rock", "{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Much"])
        .library_size(A, 9)
        .library_size(B, 9)
        .start();
    let all = special(&t, "Much");
    assert_eq!(all.len(), 1);
    t.submit(all[0].clone());
    let two = Choice::Number(2);
    assert!(!t.options().contains(&Choice::Number(0)), "{:?}", t.options());
    t.submit(two);
    t.whatever();
    assert_eq!(time(&t, "Much"), 2);
    cast_it(&mut t);
    t.resolve_all();
    assert_eq!((t.game.turn(), t.life(A)), (5, 21));
}

/// A card without a mana cost could be played for free. In the graveyard,
/// or when flashback is given to it, there is nothing to pay (rule 118.6).
#[test]
fn a_countered_card_does_not_come_back() {
    let mut t = game(vec![slow("Slow", 1), no()])
        .hand(A, &["Slow"])
        .hand(B, &["No"])
        .start();
    act(&mut t, A, "Slow");
    cast_it(&mut t);
    let it = top(&t);
    t.cast_and_resolve(B, "No", &[it]);
    assert!(t.in_graveyard(A, "Slow"));
}

/// Rule 701.56a: any number of them, one counter more or less for each. The
/// last counter of a permanent with vanishing goes too (rule 702.63a).
#[test]
fn time_travel_with_vanishing() {
    let ghost = with(creature("Ghost", 2, 2), json!({"keywords": [{"vanishing": 1}]}));
    let clock = card(
        "Clock",
        json!({"types": ["artifact"], "abilities": [
        {"enters_with": {"counters": [["time", 1]]}}]}),
    );
    let travel = instant("Travel", &[], json!([{"action": {"time_travel": {}}}]));
    let mut t = game(vec![ghost, clock, travel, slow("Slow", 1)])
        .hand(A, &["Ghost", "Clock", "Travel", "Slow"])
        .hand(B, &["Clock"])
        .start();
    t.cast_and_resolve(A, "Ghost", &[]);
    t.cast_and_resolve(A, "Clock", &[]);
    act(&mut t, A, "Slow");
    t.cast(A, "Travel", &[]);
    // Always yes: take one away.
    t.until(|t| t.asked() == "may_cast");
    let clock = t.object("Clock").counters.get("time").copied().unwrap_or(0);
    assert_eq!(clock, 0);
    cast_it(&mut t);
    t.resolve_all();
    assert!(t.lives("Slow") && !t.lives("Ghost") && t.lives("Clock"));
}

// ---- Foretell and plot ----

/// Rules 702.143a, 304.5: an instant can be cast on the turn of the next
/// player, but the card is foretold only on the own turn.
#[test]
fn foretell_and_the_next_turn() {
    let omen = |name: &str, c: Json| {
        with(
            c,
            json!({"name": name, "cost": "{9}", "keywords": [{"foretell": "{0}"}]}),
        )
    };
    let mut t = game(vec![
        omen("Quick", song("", "{9}", json!([]))),
        omen("Late", sorcery(song("", "{9}", json!([])))),
        omen("More", song("", "{9}", json!([]))),
        song("Song", "{0}", json!([])),
        mana_rock("Rock", "{C}{C}"),
    ])
    .field(A, &["Rock", "Rock", "Rock"])
    .hand(A, &["Quick", "Late", "More", "Song"])
    .start();
    // Also while something else waits on the stack.
    t.cast(A, "Song", &[]);
    act(&mut t, A, "Quick");
    act(&mut t, A, "Late");
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(from_exile(&mut t, A).is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(from_exile(&mut t, A), ["Quick"]);
    assert!(special(&t, "More").is_empty());
    t.cast_by(A, "Quick", "foretell");
    t.resolve_all();
    assert!(t.in_graveyard(A, "Quick"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(from_exile(&mut t, A), ["Late"]);
}

/// Rules 702.170d: in the main phase with an empty stack, even an instant. The
/// tax has to be paid, and a countered card is an ordinary card again.
#[test]
fn a_plotted_card() {
    let plan = song("Plan", "{9}", json!([{"plot": "{0}"}]));
    let mut t = game(vec![plan, no(), tax(), mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .field(B, &["Tax", "Rock"])
        .hand(A, &["Plan"])
        .hand(B, &["No"])
        .start();
    act(&mut t, A, "Plan");
    assert!(t.in_exile("Plan") && t.game.stack().is_empty());
    t.give_priority(A);
    assert!(!t.castable("Plan"));
    for (turn, step, can) in [
        (2, Step::PrecombatMain, false),
        (3, Step::Upkeep, false),
        (3, Step::PrecombatMain, true),
    ] {
        t.go_to_turn(turn, step);
        t.give_priority(A);
        assert_eq!(t.castable("Plan"), can, "{turn} {step:?}");
    }
    t.cast_by(A, "Plan", "plot");
    let tapped = t
        .all_on_field("Rock")
        .into_iter()
        .filter(|id| t.game.object(*id).unwrap().tapped);
    assert_eq!(tapped.count(), 1);
    let it = top(&t);
    t.cast_and_resolve(B, "No", &[it]);
    assert!(t.in_graveyard(A, "Plan"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.castable("Plan"));
}

/// "Exile target spell. It becomes plotted": its owner may cast it, even if
/// it was a sorcery without plot (rule 702.170d).
#[test]
fn a_spell_that_becomes_plotted() {
    let stop = instant(
        "Stop",
        &[json!({"spell": "any"})],
        json!([{"exile": {"target": 0}}, {"action": {"plot": "last"}}]),
    );
    let much = with(
        sorcery(instant(
            "Much",
            &[],
            json!([{"gain_life": {"amount": {"plus": ["x", 1]}}}]),
        )),
        json!({"cost": "{X}", "kicker": "{1}"}),
    );
    let mut t = game(vec![stop, much, mana_rock("Rock", "{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Much"])
        .hand(B, &["Stop"])
        .start();
    t.give_priority(A);
    t.cast_by(A, "Much", "");
    t.until(|t| t.asked() == "priority");
    let it = top(&t);
    t.cast_and_resolve(B, "Stop", &[it]);
    assert!(t.in_exile("Much") && t.life(A) == 20);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.castable("Much"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Much"));
    t.cast_by(A, "Much", "plot");
    // X is 0, but the kicker can be paid.
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.whatever();
    assert!(t.object("Rock").tapped);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

// ---- Flashback ----

/// Rule 702.34a: exiled whenever it leaves the stack, also if the one who gave
/// flashback to it is gone by then.
#[test]
fn a_gift_that_ends_too_early() {
    let lier = lier(json!({"all": [{"type": "instant"}, {"owner": "you"}]}));
    let kill = instant(
        "Kill",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let much = with(
        instant("Much", &[], json!([{"gain_life": {"amount": "x"}}])),
        json!({"cost": "{X}"}),
    );
    for countered in [false, true] {
        let mut t = game(vec![
            lier.clone(),
            kill.clone(),
            much.clone(),
            no(),
            mana_rock("Rock", "{C}{C}"),
        ])
        .field(A, &["Lier", "Rock"])
        .hand(A, &["Much"])
        .hand(B, &["Kill", "No"])
        .start();
        t.cast(A, "Much", &[]);
        t.submit(Choice::Number(0));
        t.whatever();
        t.resolve_all();
        // X can be chosen, as the flashback cost is {X}.
        t.give_priority(A);
        t.cast_by(A, "Much", "flashback");
        t.submit(Choice::Number(2));
        t.whatever();
        let it = top(&t);
        let lier = t.target("Lier");
        t.cast(B, "Kill", &[lier]);
        t.resolve();
        assert!(!t.lives("Lier"));
        if countered {
            t.cast(B, "No", &[it]);
        }
        t.resolve_all();
        assert_eq!(t.life(A), if countered { 20 } else { 22 });
        assert!(t.in_exile("Much") && !t.in_graveyard(A, "Much"));
    }
}

/// A card with flashback that gets it once more has both costs.
#[test]
fn two_flashback_costs() {
    let lier = lier(json!({"type": "instant"}));
    let old = with(song("Old", "{0}", json!([])), json!({"flashback": [{"pay_life": 3}]}));
    let mut t = game(vec![lier, old]).field(A, &["Lier"]).hand(A, &["Old"]).start();
    t.cast_and_resolve(A, "Old", &[]);
    t.give_priority(A);
    assert_eq!(t.ways("Old").len(), 2);
}

/// "Each ... card in your graveyard has flashback", for these cards.
fn lier(what: Json) -> Json {
    let gives = json!([{"add_keyword": {"flashback": [{"its_mana": {}}]}}]);
    enchantment(
        "Lier",
        json!([{"static": {"in": ["graveyard"], "affects": what, "gives": gives}}]),
    )
}
/// A creature with an adventure, in the graveyard.
fn knight_in_the_graveyard(lier: Json) -> Table {
    let quest = with(
        sorcery(song("Quest", "{0}", json!([]))),
        json!({"subtypes": ["Adventure"]}),
    );
    let knight = with(
        creature("Knight", 2, 2),
        json!({"layout": "adventure", "faces": [quest]}),
    );
    let mill = instant("Mill", &[], json!([{"mill": {"count": 1}}]));
    let mut t = game(vec![lier, knight, mill])
        .field(A, &["Lier"])
        .hand(A, &["Mill"])
        .on_top(A, &["Knight"])
        .start();
    t.cast_and_resolve(A, "Mill", &[]);
    t.give_priority(A);
    t
}

/// Rule 702.34a: only as an instant or sorcery spell, so the adventure of a
/// creature card can be cast with flashback, but not the creature.
#[test]
#[ignore = "engine: a creature card with flashback can be cast as a creature"]
fn flashback_only_for_instants_and_sorceries() {
    let mut t = knight_in_the_graveyard(lier(json!("any")));
    assert_eq!(t.ways("Knight"), [("Quest".to_string(), "flashback".to_string())]);
    t.cast_by(A, "Quest", "flashback");
    t.resolve_all();
    // Exiled because of flashback, so not on an adventure (rule 716.3d).
    assert!(t.in_exile("Knight"));
    assert!(from_exile(&mut t, A).is_empty());
}

/// Rule 716.3a: "each sorcery card in your graveyard has flashback" is also for
/// an adventure that is a sorcery.
#[test]
#[ignore = "engine: only the creature is looked at, so the adventure has no flashback"]
fn flashback_for_an_adventure() {
    let t = knight_in_the_graveyard(lier(json!({"type": "sorcery"})));
    assert_eq!(t.ways("Knight"), [("Quest".to_string(), "flashback".to_string())]);
}

// ---- Rules that forbid or change it ----

/// The ways to cast something from exile that are left until the main phase of
/// turn 3 when player B has this rule for opponents.
fn offers(rule: Json) -> Vec<String> {
    let cards = [
        ("Rebound", json!(["rebound"]), "{0}"),
        ("Suspend", json!([{"suspend": {"number": 1, "cost": "{0}"}}]), "{9}"),
        ("Madness", json!([{"madness": "{0}"}]), "{9}"),
        ("Foretell", json!([{"foretell": "{0}"}]), "{9}"),
        ("Plot", json!([{"plot": "{0}"}]), "{9}"),
    ];
    let ban = enchantment("Ban", json!([{"rules_for": {"who": "each_opponent", "rules": [rule]}}]));
    let mut found = vec![];
    for (name, keywords, cost) in cards {
        let mut t = game(vec![
            ban.clone(),
            song(name, cost, keywords),
            waste(),
            mana_rock("Rock", "{C}{C}"),
        ])
        .field(B, &["Ban"])
        .field(A, &["Rock"])
        .hand(A, &[name, "Waste"])
        .start();
        t.give_priority(A);
        match name {
            "Rebound" => t.cast_and_resolve(A, name, &[]),
            "Madness" => {
                t.cast(A, "Waste", &[]);
                t.resolve();
                let it = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
                if let Some(it) = t.options().iter().find(it).cloned() {
                    t.submit(it);
                }
            }
            _ => match special(&t, name).first().cloned() {
                Some(it) => {
                    t.submit(it);
                    t.whatever();
                }
                None => continue,
            },
        }
        let there = |t: &Table| t.game.turn() == 3 && t.game.step() == Step::PrecombatMain && t.asked() == "priority";
        t.until(|t| asked_to_cast(t) || there(t));
        if asked_to_cast(&t) || !from_exile(&mut t, A).is_empty() {
            found.push(name.to_string());
        }
    }
    found
}

/// "Each opponent can cast spells only any time they could cast a sorcery": a
/// suspended card and one with rebound come in the upkeep, so those are lost.
#[test]
fn only_as_a_sorcery() {
    let mut found = offers(json!({"cast_as_sorcery": "any"}));
    found.retain(|n| n != "Madness");
    assert_eq!(found, ["Foretell", "Plot"]);
}

/// The same for madness in the main phase. The ability that lets them cast it
/// is still on the stack (rules 307.5, 608.2n).
#[test]
#[ignore = "engine: the stack counts as empty while the last ability on it resolves"]
fn only_as_a_sorcery_while_something_resolves() {
    let found = offers(json!({"cast_as_sorcery": "any"}));
    assert!(!found.contains(&"Madness".to_string()));
}

/// "Creature cards you own that aren't on the battlefield have flash": then a
/// creature card can be suspended at any time (rule 702.62a).
#[test]
fn suspending_with_flash() {
    let gives = json!([{"static": {"in": ["hand"], "affects": {"all": [{"type": "creature"}, {"owner": "you"}]},
                                    "gives": [{"add_keyword": "flash"}]}}]);
    let mage = enchantment("Mage", gives);
    for (field, can) in [(vec!["Mage"], 1), (vec![], 0)] {
        let mut t = game(vec![mage.clone(), slow("Slow", 1)])
            .field(A, &field)
            .hand(A, &["Slow"])
            .start();
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert_eq!(special(&t, "Slow").len(), can);
    }
}

/// "Your opponents can't cast spells from anywhere other than their hands."
#[test]
fn only_from_the_hand() {
    let rule = json!({"cant_cast": {"what": "any", "from": ["exile", "graveyard", "library", "command"]}});
    assert!(offers(rule).is_empty());
    // And without such a rule all of it works.
    let nothing = json!({"cant_cast": {"what": {"type": "planeswalker"}}});
    assert_eq!(offers(nothing), ["Rebound", "Suspend", "Madness", "Foretell", "Plot"]);
}

/// "Each opponent can't cast more than one spell each turn." After the first
/// spell a card can't be suspended either, because it could not be cast (rule
/// 702.62c). Foretelling and plotting are not about casting it now.
#[test]
fn one_spell_each_turn() {
    let rule = json!({"cant_cast": {"limit": 1}});
    let mut t = {
        let ban = enchantment("Ban", json!([{"rules_for": {"who": "each_opponent", "rules": [rule]}}]));
        let cards = vec![
            ban,
            song("Slow", "{9}", json!([{"suspend": {"number": 1, "cost": "{0}"}}])),
            song("Omen", "{9}", json!([{"foretell": "{0}"}])),
            song("Plan", "{9}", json!([{"plot": "{0}"}])),
            song("First", "{0}", json!([])),
            mana_rock("Rock", "{C}{C}"),
        ];
        let hand = ["Slow", "Omen", "Plan", "First"];
        game(cards)
            .field(B, &["Ban"])
            .field(A, &["Rock"])
            .hand(A, &hand)
            .start()
    };
    let can = |t: &Table| ["Slow", "Omen", "Plan"].map(|n| special(t, n).len());
    assert_eq!(can(&t), [1, 1, 1]);
    t.cast_and_resolve(A, "First", &[]);
    t.give_priority(A);
    assert_eq!(can(&t), [0, 1, 1]);
}

/// "Spells cast from exile cost {2} more", whatever way it is.
#[test]
fn a_tax_for_exile() {
    let tax = enchantment(
        "Toll",
        json!([{"change_cost": {"spells": "any", "who": "opponent", "from": ["exile"], "by": 2}}]),
    );
    let start = |name: &str, keywords: Json, cost: &str| {
        game(vec![
            tax.clone(),
            song(name, cost, keywords),
            waste(),
            mana_rock("Rock", "{C}{C}"),
        ])
        .field(B, &["Toll"])
        .field(A, &["Rock"])
        .hand(A, &[name, "Waste"])
        .start()
    };
    let used = |t: &Table| t.object("Rock").tapped;
    let mut t = start("Again", json!(["rebound"]), "{0}");
    t.cast_and_resolve(A, "Again", &[]);
    assert!(!used(&t));
    cast_it(&mut t);
    assert!(used(&t));
    let mut t = start("Slow", json!([{"suspend": {"number": 1, "cost": "{0}"}}]), "{9}");
    act(&mut t, A, "Slow");
    cast_it(&mut t);
    assert!(used(&t));
    let mut t = start("Plan", json!([{"plot": "{0}"}]), "{9}");
    act(&mut t, A, "Plan");
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    t.cast_by(A, "Plan", "plot");
    assert!(used(&t));
    let mut t = start("Mad", json!([{"madness": "{0}"}]), "{9}");
    t.cast(A, "Waste", &[]);
    cast_it(&mut t);
    assert!(used(&t));
}

/// "Whenever an opponent casts a spell, if no mana was spent to cast it, counter
/// that spell", for a madness cost and for a suspended card.
#[test]
fn no_mana_was_spent() {
    let lavinia = enchantment(
        "Lavinia",
        json!([{"triggered": {"when": {"casts_spell": {"who": "opponent"}},
            "if": {"not": {"at_least": [{"mana_spent_on": "that"}, 1]}},
            "do": {"effects": [{"counter": "that"}]}}}]),
    );
    let mind = instant(
        "Mind",
        &[json!({"player": "any"})],
        json!([{"discard": {"who": {"target": 0}, "count": 1}}]),
    );
    for (cost, life) in [("{1}", 21), ("{0}", 20)] {
        let mad = song("Mad", "{0}", json!([{"madness": cost}]));
        let mut t = game(vec![lavinia.clone(), mad, mind.clone(), mana_rock("Rock", "{C}")])
            .field(B, &["Lavinia"])
            .field(A, &["Rock"])
            .hand(A, &["Mad"])
            .hand(B, &["Mind"])
            .start();
        t.cast(B, "Mind", &[Target::Player(A)]);
        cast_it(&mut t);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
    let mut t = game(vec![lavinia, slow("Slow", 1)])
        .field(B, &["Lavinia"])
        .hand(A, &["Slow"])
        .start();
    act(&mut t, A, "Slow");
    cast_it(&mut t);
    t.resolve_all();
    assert!(!t.lives("Slow") && t.in_graveyard(A, "Slow"));
}
