//! Extra turns, excess damage, "exile it if it wasn't cast", milling, proliferating
//! and copying more, and symbols that life pays for, with older rules.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn rule(name: &str, who: &str, r: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "cost": "{0}", "abilities": [{"rules_for": {"who": who, "rules": [r]}}]}),
    )
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
/// "Take an extra turn after this one. At the beginning of that turn's end step,
/// you lose the game."
fn fortune() -> Json {
    let lose =
        json!({"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"lose_game": "you"}]}});
    free("Fortune", json!([{"extra_turn_with": {"begins": [lose]}}]))
}
fn more() -> Json {
    free("More", json!([{"extra_turn": "you"}]))
}
/// "5 damage to target creature. Excess damage is dealt to that creature's
/// controller instead."
fn spill(from: Json) -> Json {
    let mut damage = json!({"amount": 5, "to": {"target": 0}, "excess": {"controller_of": "that"}});
    if from != Json::Null {
        damage["from"] = from;
    }
    instant("Spill", &[json!({"permanent": "any"})], json!([{ "damage": damage }]))
}
fn priest() -> Json {
    let what = json!({"all": [{"type": "creature"}, {"not": "token"}]});
    with(
        creature("Priest", 2, 2),
        json!({"cost": "{0}", "abilities": [{"rules_for": {"who": "each_player", "rules": [{"exiled_unless_cast": what}]}}]}),
    )
}
fn bear() -> Json {
    with(creature("Bear", 2, 2), json!({"cost": "{0}"}))
}
fn buried(t: &Table, p: PlayerId, name: &str) -> Target {
    let mut all = t.game.player(p).graveyard.iter();
    Target::Object(*all.find(|id| t.game.name(**id) == name).unwrap())
}

/// Rule 500.7: the turn that was added last is taken first, and each turn keeps
/// what belongs to it.
#[test]
fn the_last_turn_comes_first() {
    for (order, last) in [(["Fortune", "More"], 3), (["More", "Fortune"], 2)] {
        let mut t = game(vec![fortune(), more()]).hand(A, &order).start();
        t.cast_and_resolve(A, order[0], &[]);
        t.cast_and_resolve(A, order[1], &[]);
        t.until(|t| t.game.result().is_some());
        assert_eq!((t.game.turn(), t.game.active_player()), (last, A), "{order:?}");
        assert_eq!(t.game.result(), Some(GameResult::Won(B)));
    }
}

/// Rule 500.7: each player who gets one takes it, the active player's first in
/// the order they are added, so the last one of them first.
#[test]
fn an_extra_turn_for_everybody() {
    let all = free("All", json!([{"extra_turn": "each_player"}]));
    let mut t = game(vec![all]).hand(A, &["All"]).start();
    t.cast_and_resolve(A, "All", &[]);
    let mut who = vec![];
    for turn in 2..=5 {
        t.go_to_turn(turn, Step::Upkeep);
        who.push(t.game.active_player());
    }
    assert_eq!(who, [B, A, B, A]);
}

/// Rule 502.1: without an untap step nothing phases in either. The next turn is
/// like any other.
#[test]
fn no_untap_step_no_phasing() {
    let savor = free(
        "Savor",
        json!([{"extra_turn_with": {"begins": [{"skip_step": {"who": "you", "step": "untap"}}]}}]),
    );
    let fade = instant(
        "Fade",
        &[json!({"permanent": "any"})],
        json!([{"phase_out": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![savor, fade, bear()])
        .field(A, &["Bear"])
        .hand(A, &["Savor", "Fade"])
        .start();
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Savor", &[]);
    t.cast_and_resolve(A, "Fade", &[it]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.game.active_player(), t.lives("Bear")), (A, false));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!((t.game.active_player(), t.lives("Bear")), (A, true));
}

/// Rule 500.11: a skipped turn never begins, so nobody loses, and the next turn
/// has an untap step.
#[test]
fn what_belongs_to_a_skipped_turn() {
    let hold = rule("Hold", "each_opponent", json!("skips_extra_turns"));
    let mut t = game(vec![fortune(), more(), hold])
        .field(B, &["Hold"])
        .hand(A, &["Fortune", "More"])
        .hand(B, &["More"])
        .start();
    t.cast_and_resolve(A, "Fortune", &[]);
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(B, "More", &[]);
    let mut who = vec![];
    for turn in 2..=5 {
        t.go_to_turn(turn, Step::Upkeep);
        who.push(t.game.active_player());
    }
    assert_eq!((who, t.game.result()), (vec![B, B, A, B], None));
}

/// Rule 500.8: the phase that was added last comes first.
#[test]
fn two_extra_combats() {
    let gain = |n: i32| json!({"extra_combat": {"begins": [{"gain_life": {"amount": n}}]}});
    let (one, ten) = (free("One", json!([gain(1)])), free("Ten", json!([gain(10)])));
    let mut t = game(vec![one, ten]).hand(A, &["One", "Ten"]).start();
    t.cast_and_resolve(A, "One", &[]);
    t.cast_and_resolve(A, "Ten", &[]);
    let mut lives = vec![];
    t.until(|t| t.game.turn() == 2 || t.life(A) != 20);
    lives.push(t.life(A));
    t.go_to_turn(2, Step::Upkeep);
    lives.push(t.life(A));
    assert_eq!(lives, [30, 31]);
}

/// Rule 120.4a: with deathtouch everything above 1 is excess damage, and damage
/// that is already there counts.
#[test]
fn what_is_more_than_lethal() {
    let snake = with(creature("Snake", 1, 1), json!({"keywords": ["deathtouch"]}));
    let from = json!({"each": {"all": [{"type": "creature"}, {"controller": "you"}]}});
    let ping = instant(
        "Ping",
        &[a_creature()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    let mut t = game(vec![snake, spill(from), creature("Giant", 6, 6)])
        .field(A, &["Snake"])
        .field(B, &["Giant"])
        .hand(A, &["Spill"])
        .start();
    let giant = t.target("Giant");
    t.cast_and_resolve(A, "Spill", &[giant]);
    assert_eq!((t.life(B), t.lives("Giant")), (16, false));

    let mut t = game(vec![ping, spill(Json::Null), creature("Ox", 1, 5)])
        .field(B, &["Ox"])
        .hand(A, &["Spill", "Ping"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Ping", &[ox]);
    t.cast_and_resolve(A, "Spill", &[ox]);
    assert_eq!((t.life(B), t.lives("Ox")), (17, false));
}

/// Rule 120.4: first it is divided, and only then doubled or prevented.
#[test]
fn divided_before_it_changes() {
    let double = card(
        "Double",
        json!({"types": ["enchantment"], "abilities": [{"change_damage": {"times": 2}}]}),
    );
    let shield = card(
        "Shield",
        json!({"types": ["enchantment"], "abilities": [
            {"change_damage": {"to": {"permanents": {"type": "creature"}}, "prevent": "that_much"}}
        ]}),
    );
    for (field, life, lives) in [("Double", 14, false), ("Shield", 17, true)] {
        let mut t = game(vec![double.clone(), shield.clone(), spill(Json::Null), bear()])
            .field(A, &[field])
            .field(B, &["Bear"])
            .hand(A, &["Spill"])
            .start();
        let it = t.target("Bear");
        t.cast_and_resolve(A, "Spill", &[it]);
        assert_eq!((t.life(B), t.lives("Bear")), (life, lives), "{field}");
    }
}

/// Rule 120.4a: for a planeswalker it is what is more than its loyalty. An
/// indestructible creature needs no more than its toughness.
#[test]
fn excess_for_other_permanents() {
    let walker = card("Walker", json!({"types": ["planeswalker"], "loyalty": 2}));
    let rock = with(creature("Rock", 0, 3), json!({"keywords": ["indestructible"]}));
    for (name, life, lives) in [("Walker", 17, false), ("Rock", 18, true)] {
        let mut t = game(vec![walker.clone(), rock.clone(), spill(Json::Null)])
            .field(B, &["Walker", "Rock"])
            .hand(A, &["Spill"])
            .start();
        let it = t.target(name);
        t.cast_and_resolve(A, "Spill", &[it]);
        assert_eq!((t.life(B), t.lives(name)), (life, lives), "{name}");
    }
}

/// Rule 305.1: playing a land isn't casting it, so a land that is a creature goes
/// into exile, and so does a manifested card. A face-down spell was cast.
#[test]
fn not_cast_but_played() {
    let grove = with(
        creature("Grove", 1, 1),
        json!({"types": ["land", "creature"], "cost": null}),
    );
    let show = free("Show", json!([{"manifest": {"what": {"top_cards": {"count": 1}}}}]));
    let spy = with(
        creature("Spy", 4, 4),
        json!({"cost": "{9}", "keywords": [{"morph": "{9}"}]}),
    );
    let mut t = game(vec![priest(), grove, show, spy, bear(), mana_rock("Rock", "{C}{C}{C}")])
        .field(B, &["Priest"])
        .field(A, &["Rock"])
        .hand(A, &["Grove", "Show", "Spy"])
        .on_top(A, &["Bear"])
        .start();
    let id = t.in_hand(A, "Grove");
    t.submit(Choice::PlayLand(id));
    assert!(t.in_exile("Grove"));
    t.cast_and_resolve(A, "Show", &[]);
    let hidden = |t: &Table| {
        let is = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
        t.game.battlefield().iter().filter(is).count()
    };
    assert_eq!((hidden(&t), t.game.player(A).library.len()), (0, 10));
    t.cast_by(A, "Spy", "morph");
    t.resolve();
    assert_eq!(hidden(&t), 1);
}

/// Rulings of such creatures: what enters at the same time as they do isn't
/// stopped, and what comes back from exile stays there.
#[test]
fn together_with_the_priest() {
    let back = free(
        "Back",
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}}}}]),
    );
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut s = game(vec![priest(), bear(), back, blink]).hand(A, &["Back", "Blink"]);
    s.seat(A).graveyard = vec!["Bear".into(), "Priest".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Back", &[]);
    assert!(t.lives("Priest") && t.lives("Bear"));
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Blink", &[it]);
    assert!(t.in_exile("Bear") && !t.lives("Bear"));
}

/// Rule 614.12: whether it is a creature is looked at as it would be on the
/// battlefield. A copy of a creature spell is a token that nobody cast (707.10f).
#[test]
fn as_it_would_be_there() {
    let mirror = card(
        "Mirror",
        json!({"types": ["artifact"], "cost": "{0}", "abilities": [{"enters_as_copy": {"of": {"type": "creature"}}}]}),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"owner": "you"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let mut s = game(vec![priest(), mirror, raise])
        .field(B, &["Priest"])
        .hand(A, &["Raise", "Mirror"]);
    s.seat(A).graveyard = vec!["Mirror".into()];
    let mut t = s.start();
    let id = buried(&t, A, "Mirror");
    t.cast(A, "Raise", &[id]);
    t.resolve();
    while !t.has_priority() {
        let copy = t
            .options()
            .iter()
            .find(|c| !matches!(c, Choice::Done | Choice::No))
            .cloned();
        t.submit(copy.unwrap());
    }
    assert!(t.in_exile("Mirror"));

    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let moon = |what: Json| rule("Moon", "each_player", json!({ "exiled_unless_cast": what }));
    for (what, bears) in [
        (json!({"type": "creature"}), 1),
        (json!({"all": [{"type": "creature"}, {"not": "token"}]}), 2),
    ] {
        let mut t = game(vec![moon(what), bear(), twin.clone()])
            .field(B, &["Moon"])
            .hand(A, &["Bear", "Twin"])
            .start();
        t.cast(A, "Bear", &[]);
        let it = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(A, "Twin", &[it]);
        assert_eq!(t.all_on_field("Bear").len(), bears);
    }
}

/// Rule 616.1: whoever would mill chooses which of the two changes comes first.
/// Nothing is added to no cards.
#[test]
fn milling_more_in_any_order() {
    let double = rule("Double", "each_opponent", json!({"change_mill": {"times": 2}}));
    let four = rule("Four", "each_opponent", json!({"change_mill": {"plus": 4}}));
    let mill = |name: &str, n: u32| free(name, json!([{"mill": {"count": n, "who": "each_opponent"}}]));
    let mut t = game(vec![double, four, mill("Mill", 3), mill("None", 0)])
        .field(A, &["Double", "Four"])
        .hand(A, &["Mill", "None"])
        .library_size(B, 40)
        .start();
    t.cast_and_resolve(A, "None", &[]);
    assert_eq!(t.game.player(B).graveyard.len(), 0);
    t.cast(A, "Mill", &[]);
    t.resolve();
    if !t.has_priority() {
        assert_eq!(t.player_to_act(), B);
        t.whatever();
    }
    let n = t.game.player(B).graveyard.len();
    assert!(n == 10 || n == 14, "{n}");
}

/// Rule 701.34 with rule 614.5: "proliferate twice instead", two times.
#[test]
fn proliferating_four_times() {
    let grow = free("Grow", json!(["proliferate"]));
    let old = with(
        creature("Old", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 1]]}}], "cost": "{0}"}),
    );
    for (field, power) in [(&[] as &[&str], 3), (&["Twice"], 4), (&["Twice", "Twice"], 6)] {
        let twice = rule("Twice", "you", json!("proliferates_twice"));
        let mut t = game(vec![twice, grow.clone(), old.clone()])
            .field(A, field)
            .hand(A, &["Grow", "Old"])
            .start();
        t.cast_and_resolve(A, "Old", &[]);
        t.cast(A, "Grow", &[]);
        t.resolve();
        let old = t.on_field("Old");
        while !t.has_priority() {
            let is = |c: &&Choice| matches!(c, Choice::Target(Target::Object(o)) | Choice::Object(o) if *o == old);
            let pick = t.options().iter().find(is).cloned();
            t.submit(pick.unwrap_or(Choice::Done));
        }
        assert_eq!(t.pt("Old").0, power);
    }
}

/// "If you would copy a spell one or more times": not if there is nothing to copy,
/// one more for storm, and one more for each copy of a copy.
#[test]
fn one_more_copy_for_storm() {
    let staff = || rule("Staff", "you", json!("copies_spells_once_more"));
    let storm = with(
        free("Storm", json!([{"gain_life": {"amount": 1}}])),
        json!({"keywords": ["storm"]}),
    );
    let start = |hand: &[&str]| {
        game(vec![staff(), storm.clone(), free("Idea", json!([]))])
            .field(A, &["Staff"])
            .hand(A, hand)
            .start()
    };
    let mut t = start(&["Storm"]);
    t.cast_and_resolve(A, "Storm", &[]);
    assert_eq!(t.life(A), 21);
    let mut t = start(&["Idea", "Idea", "Storm"]);
    t.cast_and_resolve(A, "Idea", &[]);
    t.cast_and_resolve(A, "Idea", &[]);
    t.cast_and_resolve(A, "Storm", &[]);
    assert_eq!(t.life(A), 24);
}

/// Rule 701.14b: a creature without another one to fight doesn't fight, nor does
/// one that isn't a creature any more.
#[test]
fn more_of_them_than_of_those() {
    let war = free(
        "War",
        json!([
            {"pick": {"from": {"each": {"all": [{"type": "creature"}, {"controller": "opponent"}]}}, "all": true}},
            {"create_token": {"token": "Imp", "count": {"count": {"all": [{"type": "creature"}, {"controller": "opponent"}]}}}},
            {"fight_each": {"each": "last", "different": "picked"}}
        ]),
    );
    let imp = with(creature("Imp", 4, 4), json!({"token": true}));
    let twice = card(
        "Twice",
        json!({"types": ["enchantment"], "abilities": [{"change_tokens": {"times": 2}}]}),
    );
    let mut t = game(vec![war, imp, twice, creature("Giant", 3, 5), creature("Elf", 1, 1)])
        .field(A, &["Twice"])
        .field(B, &["Giant", "Elf"])
        .hand(A, &["War"])
        .start();
    t.cast(A, "War", &[]);
    t.resolve();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    let mut damage: Vec<u32> = (t.all_on_field("Imp").iter())
        .map(|b| t.game.object(*b).unwrap().damage)
        .collect();
    damage.sort();
    assert_eq!((t.object("Giant").damage, t.lives("Elf")), (4, false));
    assert_eq!(damage, [0, 0, 1, 3]);
}

/// Several limits on what untaps hold together, and there is no choice to
/// untap fewer (rule 502.3).
#[test]
fn only_so_many_untap() {
    let limit = |what: Json, n: u32| json!({"rules_for": {"who": "each_player", "rules": [{"untaps_at_most": {"what": what, "count": n}}]}});
    let orbs = enchantment(
        "Orbs",
        json!([limit(json!({"type": "land"}), 1), limit(json!({"type": "creature"}), 2)]),
    );
    let nap = instant("Nap", &[], json!([{"tap": {"each": {"controller": "you"}}}]));
    let mut t = game(vec![orbs, nap, creature("Bear", 2, 2)])
        .field(A, &["Orbs", "Bear", "Bear", "Bear", "Pebble", "Pebble", "Pebble"])
        .hand(A, &["Nap"])
        .start();
    t.cast_and_resolve(A, "Nap", &[]);
    t.go_to_turn(3, Step::Upkeep);
    let awake = |n: &str| {
        let all = t.all_on_field(n).into_iter();
        all.filter(|id| !t.game.object(*id).unwrap().tapped).count()
    };
    assert_eq!((awake("Bear"), awake("Pebble"), awake("Orbs")), (2, 1, 1));
}

/// Each deals its own damage, all at once, and "whom" is the one that does.
#[test]
fn several_deal_damage() {
    let charge = instant(
        "Charge",
        &[a_creature()],
        json!([{"damage": {"amount": {"power_of": "whom"}, "each": true, "to": {"target": 0},
            "from": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}}}]),
    );
    let watch = creature("Ox", 9, 9);
    let counter = trigger(
        json!({"is_dealt": {"what": "this", "source": true}}),
        json!([{"gain_life": {"amount": "that_much"}}]),
    );
    let ox = with(watch, json!({"abilities": [counter]}));
    let mut t = game(vec![charge, ox, creature("Bear", 2, 2), creature("Cat", 3, 1)])
        .field(A, &["Bear", "Cat"])
        .hand(A, &["Charge"])
        .field(B, &["Ox"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Charge", &[ox]);
    assert_eq!((t.object("Ox").damage, t.life(B)), (5, 25));
    assert_eq!(t.damage_by(t.on_field("Cat")), [(ox, 3)]);
}

/// All damage to you that is prevented at the same time is one event, whatever
/// prevents it (rule 615.13).
#[test]
fn damage_that_was_prevented() {
    let ward = enchantment(
        "Ward",
        json!([
            {"change_damage": {"from": {"type": "creature"}, "to": "you", "prevent": "that_much"}},
            trigger(json!({"damage_prevented": {}}), json!([{"draw": {}}, {"gain_life": {"amount": "that_much"}}])),
        ]),
    );
    let mut t = game(vec![ward, creature("Bear", 2, 2), creature("Cat", 3, 1)])
        .field(A, &["Bear", "Cat"])
        .field(B, &["Ward"])
        .start();
    t.go_to_attackers();
    t.attack(&["Bear", "Cat"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(B)), (25, 1));
}

/// X divided evenly among as many as there are.
#[test]
fn an_even_share() {
    let some = json!([{"what": "any_target", "min": 0, "max": 9}]);
    let share = json!({"share": {"of": 7, "parts": {"count_sel": {"target": 0}}}});
    let effects = json!([{"damage": {"amount": share, "to": {"target": 0}}}]);
    let storm = card(
        "Storm",
        json!({"types": ["instant"], "spell": {"effects": effects, "targets": some}}),
    );
    let mut t = game(vec![storm, creature("Ox", 9, 9)])
        .field(B, &["Ox"])
        .hand(A, &["Storm", "Storm"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Storm", &[ox, Target::Player(B)]);
    assert_eq!((t.object("Ox").damage, t.life(B)), (3, 17));
    t.cast_and_resolve(A, "Storm", &[]);
    assert_eq!((t.object("Ox").damage, t.life(B)), (3, 17));
}

/// A cost that gives life to an opponent needs one who can gain it.
#[test]
fn life_for_an_opponent_as_a_cost() {
    let way = json!([{"name": "other", "cost": ["promise_opponent", {"do": [{"gain_life": {"who": "promised", "amount": 3}}]}]}]);
    let gift = card(
        "Gift",
        json!({"cost": "{9}", "types": ["instant"], "ways": way, "spell": {"effects": [{"draw": {}}]}}),
    );
    let vow = enchantment("Vow", json!([{"change_life_gain": {"who": "opponent", "times": 0}}]));
    let mut t = game(vec![gift.clone(), vow.clone()]).hand(A, &["Gift"]).start();
    t.cast_by(A, "Gift", "other");
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (23, 1));
    let t = game(vec![gift, vow]).field(A, &["Vow"]).hand(A, &["Gift"]).start();
    assert!(!t.castable("Gift"));
}
