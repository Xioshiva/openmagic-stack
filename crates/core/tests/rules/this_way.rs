//! "This way", "that much" and amounts per player together with older rules:
//! regeneration, replaced events, commanders, madness, planeswalkers, players
//! who are gone (rules 107.1, 120.10, 608.2, 616).

use crate::picking::{begin, choose};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn spell(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn moved(what: Json) -> Json {
    json!({"count_sel": {"among": {"those": "moved", "what": what}}})
}
fn all_creatures() -> Json {
    json!({"each": {"type": "creature"}})
}
/// "Gain that much life."
fn gain(amount: Json) -> Json {
    json!({"gain_life": {"amount": amount}})
}
fn lives(t: &Table) -> [i32; 3] {
    [A, B, C].map(|p| t.life(p))
}

/// Rules 701.19a, 122.1c: what is regenerated or has a shield counter was not
/// destroyed this way.
#[test]
fn saved_from_destruction() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Troll", 3, 3),
        creature("Knight", 4, 4),
        instant("Save", &[a_creature()], json!([{"regenerate": {"target": 0}}])),
        instant(
            "Guard",
            &[a_creature()],
            json!([{"put_counters": {"on": {"target": 0}, "kind": "shield"}}]),
        ),
        spell(
            "Wipe",
            json!([{"destroy": all_creatures()}, gain(json!({"count_sel": "moved"}))]),
        ),
    ])
    .field(B, &["Bear", "Troll", "Knight"])
    .hand(A, &["Save", "Guard", "Wipe"])
    .start();
    let (troll, knight) = (t.target("Troll"), t.target("Knight"));
    t.cast_and_resolve(A, "Save", &[troll]);
    t.cast_and_resolve(A, "Guard", &[knight]);
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!(t.life(A), 21);
    assert!(t.lives("Troll") && t.lives("Knight"));
}

/// Rule 608.2h: what was destroyed is looked at as it last was. A land that was
/// a creature counts, and a creature with counters had its whole power.
#[test]
fn as_it_last_was() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        card("Field", json!({"types": ["land"]})),
        instant(
            "Wake",
            &[json!({"permanent": {"type": "land"}})],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [4, 4]}]}}]),
        ),
        instant(
            "Grow",
            &[a_creature()],
            json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}}]),
        ),
        spell(
            "Wipe",
            json!([
                {"destroy": all_creatures()},
                gain(moved(json!({"type": "creature"}))),
                gain(json!({"times": [10, {"greatest": {"of": "moved", "what": "power"}}]})),
                {"lose_life": {"who": "each_opponent",
                               "amount": {"count_sel": {"among": {"those": "last", "what": {"type": "creature"}}}}}}
            ]),
        ),
    ])
    .field(B, &["Bear", "Field"])
    .hand(A, &["Wake", "Grow", "Wipe"])
    .start();
    let (field, bear) = (t.target("Field"), t.target("Bear"));
    t.cast_and_resolve(A, "Wake", &[field]);
    t.cast_and_resolve(A, "Grow", &[bear]);
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!(t.life(A), 20 + 2 + 50);
    // In the graveyard, only one of them is a creature card.
    assert_eq!(t.life(B), 19);
}

/// Rule 903.9a: a commander that is exiled is in exile until the effect is
/// over, so that it can be returned by the same effect.
#[test]
fn a_commander_that_comes_back() {
    let boss = with(creature("Boss", 2, 2), json!({"supertypes": ["legendary"]}));
    let mut t = game(vec![
        boss,
        creature("Bear", 2, 2),
        spell(
            "Blink",
            json!([
                {"exile": all_creatures()},
                gain(json!({"count_sel": "moved"})),
                {"put_onto_battlefield": {"what": "last"}}
            ]),
        ),
    ])
    .commanders(A, &["Boss"])
    .field(B, &["Bear"])
    .hand(A, &["Blink"])
    .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast_and_resolve(A, "Blink", &[]);
    assert_eq!(t.asked(), "priority");
    assert!(t.lives("Boss") && t.lives("Bear"));
    assert_eq!(t.life(A), 22);
}

/// Rules 702.35a, 101.4: a card with madness was discarded this way, but it was
/// not put into the graveyard. The trigger of the active player goes onto the
/// stack first, so the other one is asked first.
#[test]
fn everybody_discards_a_card_with_madness() {
    let song = with(
        spell("Song", json!([gain(json!(10))])),
        json!({"cost": "{9}", "keywords": [{"madness": "{0}"}]}),
    );
    let mut t = game(vec![
        song,
        creature("Bear", 2, 2),
        spell(
            "Mind",
            json!([
                {"discard": {"who": "each_player", "count": 1}},
                gain(json!({"count_sel": "moved"})),
                {"lose_life": {"who": "each_opponent", "amount": {"count_sel": {"moved_to": "graveyard"}}}}
            ]),
        ),
    ])
    .players(3)
    .hand(A, &["Mind", "Song"])
    .hand(B, &["Song"])
    .hand(C, &["Bear"])
    .start();
    t.cast(A, "Mind", &[]);
    t.until(|t| t.asked() == "may_cast");
    assert_eq!(lives(&t), [23, 19, 19]);
    assert_eq!(t.player_to_act(), B);
    t.submit(t.options()[0].clone());
    t.whatever();
    t.until(|t| t.asked() == "may_cast");
    assert_eq!((t.player_to_act(), t.life(B)), (A, 29));
}

/// Rule 616.1: twice as much life is that much, and who can't gain life did not.
#[test]
fn life_that_was_changed() {
    let double = enchantment("Double", json!([{"change_life_gain": {"who": "you", "times": 2}}]));
    let never = enchantment(
        "Never",
        json!([{"rules_for": {"who": "you", "rules": ["cant_gain_life"]}}]),
    );
    let mut t = game(vec![
        double,
        never,
        spell(
            "Feast",
            json!([
                {"gain_life": {"who": "each_player", "amount": 3}},
                {"lose_life": {"who": "each_opponent", "amount": {"done_to": "you"}}},
                {"draw": {"count": {"count_sel": "affected"}}}
            ]),
        ),
        spell(
            "Party",
            json!([
                {"gain_life": {"who": "each_player", "amount": 3}},
                {"draw": {"count": {"count_sel": "affected"}}}
            ]),
        ),
    ])
    .players(3)
    .field(A, &["Double"])
    .field(C, &["Never"])
    .hand(A, &["Feast", "Party"])
    .start();
    t.cast_and_resolve(A, "Feast", &[]);
    assert_eq!(lives(&t), [26, 17, 14]);
    // Two lost life, and that was the latest effect.
    assert_eq!(t.hand_size(A), 3);
    t.cast_and_resolve(A, "Party", &[]);
    assert_eq!(t.hand_size(A), 4);
    assert_eq!(lives(&t), [32, 20, 14]);
}

/// "For each creature dealt damage this way": not for one with protection. The
/// damage that was dealt is the doubled damage (rule 120.4a).
#[test]
fn damage_that_was_changed() {
    let shield = json!([{"protection": {"color": "R"}}]);
    let fire = with(
        spell(
            "Fire",
            json!([
                {"damage": {"to": all_creatures(), "amount": 1}},
                gain(json!({"count_sel": "affected"})),
                {"damage": {"to": all_creatures(), "amount": 1}},
                {"for_each": {"of": "affected", "do": [
                    {"lose_life": {"who": "each_opponent", "amount": {"done_to": "that"}}}
                ]}}
            ]),
        ),
        json!({"colors": ["R"]}),
    );
    let double = enchantment("Double", json!([{"change_damage": {"to": "anything", "times": 2}}]));
    let mut t = game(vec![
        creature("Bear", 2, 9),
        creature("Wolf", 2, 9),
        with(creature("Saint", 2, 9), json!({"keywords": shield})),
        double,
        fire,
    ])
    .field(A, &["Double"])
    .field(B, &["Bear", "Wolf", "Saint"])
    .hand(A, &["Fire"])
    .start();
    t.cast_and_resolve(A, "Fire", &[]);
    assert_eq!((t.life(A), t.life(B)), (22, 16));
}

/// Rule 120.10: a planeswalker takes excess damage beyond its loyalty, and one
/// that is a creature too the greater of the two. Being indestructible does
/// not change what lethal damage is.
#[test]
fn excess_damage_to_others() {
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": 6, "to": {"target": 0}}}, gain(json!({"excess_on": "affected"}))]),
    );
    let wake = instant(
        "Wake",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [1, 1]}]}}]),
    );
    let sage = card("Sage", json!({"types": ["planeswalker"], "loyalty": 4}));
    let rock = with(creature("Statue", 0, 4), json!({"keywords": ["indestructible"]}));
    let start = || {
        game(vec![bolt.clone(), wake.clone(), sage.clone(), rock.clone()])
            .field(B, &["Sage", "Statue"])
            .hand(A, &["Bolt", "Bolt", "Wake"])
            .start()
    };
    let mut t = start();
    let sage = t.target("Sage");
    t.cast_and_resolve(A, "Bolt", &[sage]);
    assert_eq!(t.life(A), 22);
    let mut t = start();
    t.cast_and_resolve(A, "Wake", &[sage]);
    t.cast_and_resolve(A, "Bolt", &[sage]);
    // 2 more than its loyalty, but 5 more than its toughness.
    assert_eq!(t.life(A), 25);
    let mut t = start();
    let statue = t.target("Statue");
    t.cast_and_resolve(A, "Bolt", &[statue]);
    assert_eq!(t.life(A), 22);
    // Everything is too much now.
    t.cast_and_resolve(A, "Bolt", &[statue]);
    assert_eq!(t.life(A), 28);
}

/// Rule 107.1b: half of less than nothing is nothing, when somebody would lose
/// it. Rule 107.1a: rounded as the card says.
#[test]
fn half_of_little() {
    let half = |up: bool| json!({"half": {"of": {"life_of": "whom"}, "rounded_up": up}});
    let toll = |name: &str, up: bool| spell(name, json!([{"lose_life": {"who": "each_player", "amount": half(up)}}]));
    let alive = enchantment(
        "Alive",
        json!([{"rules_for": {"who": "you", "rules": ["no_loss_from_life"]}}]),
    );
    let hurt = spell("Hurt", json!([{"lose_life": {"who": "you", "amount": 25}}]));
    let mut t = game(vec![toll("Up", true), toll("Down", false), alive, hurt])
        .players(3)
        .field(A, &["Alive"])
        .life(B, 3)
        .life(C, 1)
        .hand(A, &["Hurt", "Down", "Up"])
        .start();
    t.cast_and_resolve(A, "Hurt", &[]);
    t.cast_and_resolve(A, "Down", &[]);
    assert_eq!(lives(&t), [-5, 2, 1]);
    t.cast_and_resolve(A, "Up", &[]);
    assert_eq!([t.life(A), t.life(B)], [-5, 1]);
    assert!(t.game.player(C).lost);
}

/// Rule 800.4i: what is asked about this turn can be about somebody who left the
/// game after that (also a ruling for Spinerock Knoll). Nothing happens to them.
#[test]
fn somebody_left() {
    let what = json!({"loses_life": "any"});
    let hurt = |total: bool| json!({"happened_to": {"what": what, "who": "whom", "total": total}});
    let echo = spell(
        "Echo",
        json!([
            gain(json!({"count_sel": {"players_who": ["each_opponent", {"at_least": [hurt(false), 1]}]}})),
            {"lose_life": {"who": "each_opponent", "amount": hurt(true)}}
        ]),
    );
    let sting = spell("Sting", json!([{"lose_life": {"who": "each_opponent", "amount": 2}}]));
    let mut t = game(vec![echo, sting]).players(4).hand(A, &["Sting", "Echo"]).start();
    t.cast_and_resolve(A, "Sting", &[]);
    t.leave(C);
    t.cast_and_resolve(A, "Echo", &[]);
    assert_eq!((t.life(A), t.life(B), t.life(D)), (23, 16, 16));
}

/// Damage in combat is damage "this turn", but only what was really dealt.
#[test]
fn dealt_damage_this_turn() {
    let hit = json!({"happened_to": {"what": {"deals_damage": {"source": {"controller": "you"}, "to": "player"}},
                                     "who": "whom", "total": true}});
    let echo = spell("Echo", json!([{"lose_life": {"who": "each_opponent", "amount": hit}}]));
    let mut t = game(vec![echo, creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .players(3)
        .field(A, &["Bear", "Wolf"])
        .field(B, &["Bear"])
        .hand(A, &["Echo"])
        .start();
    t.go_to_attackers();
    let mine = |t: &Table, name: &str| {
        let all = t.all_on_field(name).into_iter();
        let mut mine = all.filter(|id| t.game.characteristics(*id).unwrap().controller == A);
        mine.next().unwrap()
    };
    for (name, p) in [("Bear", B), ("Wolf", C)] {
        let attacker = mine(&t, name);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(p),
        });
    }
    t.to(Step::PostcombatMain);
    assert_eq!(lives(&t), [20, 18, 17]);
    t.cast_and_resolve(A, "Echo", &[]);
    assert_eq!(lives(&t), [20, 16, 14]);
}

/// Rule 614.12: creatures that enter together do not count each other for the
/// counters they enter with.
#[test]
fn entering_at_the_same_time() {
    let ooze = with(
        creature("Ooze", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", {"count": {"type": "creature"}}]]}}]}),
    );
    let show = spell(
        "Show",
        json!([
            {"pick": {"who": "each_player", "what": {"type": "creature"}, "up_to": true,
                      "from": {"cards_in": {"zone": "hand", "who": "that_player"}}}},
            {"put_onto_battlefield": {"what": "picked"}}
        ]),
    );
    let mut t = game(vec![ooze, show, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Show", "Ooze"])
        .hand(B, &["Ooze"])
        .start();
    begin(&mut t, "Show", &[]);
    choose(&mut t, "Ooze");
    choose(&mut t, "Ooze");
    t.resolve_all();
    let power = |id: ObjectId| t.game.characteristics(id).unwrap().power;
    let all: Vec<_> = t.all_on_field("Ooze").into_iter().map(power).collect();
    assert_eq!(all, [Some(2), Some(2)]);
}

/// "Each player chooses a creature they control. Destroy the rest", with a
/// stolen creature: who controls it chooses, and its owner gets it.
#[test]
fn everybody_keeps_one() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let last = spell(
        "Last",
        json!([
            {"pick": {"who": "each_player",
                      "from": {"each": {"all": [{"type": "creature"}, {"controlled_by": "that_player"}]}}}},
            {"destroy": {"each": {"all": [{"type": "creature"}, {"not": {"is": "picked"}}]}}},
            {"draw": {"who": {"owner_of": "moved"}}}
        ]),
    );
    let mut t = game(vec![
        steal,
        last,
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Elk", 4, 4),
    ])
    .field(A, &["Bear"])
    .field(B, &["Wolf", "Elk"])
    .hand(A, &["Steal", "Last"])
    .start();
    let wolf = t.target("Wolf");
    t.cast_and_resolve(A, "Steal", &[wolf]);
    begin(&mut t, "Last", &[]);
    assert_eq!(t.player_to_act(), A);
    choose(&mut t, "Bear");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Bear") && t.lives("Elk") && t.in_graveyard(B, "Wolf"));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 1));
}

/// "For each card drawn this way", when somebody can draw only one each turn
/// (rule 121.6) and somebody has only one left.
#[test]
fn drawing_less() {
    let limit = enchantment(
        "Limit",
        json!([{"rules_for": {"who": "each_opponent", "rules": [{"draw_limit": 1}]}}]),
    );
    let deal = spell(
        "Deal",
        json!([
            {"draw": {"who": "each_player", "count": 3}},
            {"for_each": {"of": "affected", "do": [
                {"gain_life": {"who": "that_player", "amount": {"done_to": "that_player"}}}
            ]}}
        ]),
    );
    let mut t = game(vec![limit, deal]).field(A, &["Limit"]).hand(A, &["Deal"]).start();
    t.cast_and_resolve(A, "Deal", &[]);
    assert_eq!((t.life(A), t.life(B)), (23, 21));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 1));
}

/// Rule 118.12: who can't pay did not agree, and who leaves the game while the
/// others think is not asked.
#[test]
fn agreed_and_gone() {
    let offer = spell(
        "Offer",
        json!([
            {"may": {"who": "each_opponent", "do": [{"lose_life": {"who": "that_player", "amount": 1}}]}},
            {"draw": {"count": {"count_sel": "agreed"}}},
            {"for_each": {"of": {"except": ["each_opponent", "agreed"]}, "do": [
                {"lose_life": {"who": "that_player", "amount": 5}}
            ]}}
        ]),
    );
    let mut t = game(vec![offer]).players(4).hand(A, &["Offer"]).start();
    begin(&mut t, "Offer", &[]);
    assert_eq!(t.player_to_act(), B);
    t.yes();
    assert_eq!(t.player_to_act(), C);
    t.leave(C);
    assert_eq!(t.player_to_act(), D);
    t.no();
    t.resolve_all();
    assert_eq!((t.life(B), t.life(D), t.hand_size(A)), (19, 15, 1));
}

/// Rule 701.21a: a token and a card that goes to its owner's hand instead were
/// sacrificed as well.
#[test]
fn sacrificed_this_way() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let phoenix = with(
        creature("Phoenix", 5, 5),
        json!({"abilities": [{"instead_of_graveyard": {"what": "this", "to": "exile"}}]}),
    );
    let mut t = game(vec![
        imp,
        phoenix,
        spell("Imps", json!([{"create_token": {"token": "Imp", "count": 2}}])),
        spell(
            "Altar",
            json!([
                {"sacrifice": {"what": {"type": "creature"}, "count": 3}},
                gain(json!({"count_sel": "moved"})),
                gain(json!({"times": [10, {"power_of": "moved"}]})),
                {"draw": {"count": {"count_sel": {"moved_to": "graveyard"}}}}
            ]),
        ),
    ])
    .field(A, &["Phoenix"])
    .hand(A, &["Imps", "Altar"])
    .start();
    t.cast_and_resolve(A, "Imps", &[]);
    t.cast_and_resolve(A, "Altar", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 3 + 70);
    assert_eq!(t.hand_size(A), 2);
}

/// Rules 122.1, 616.1: once for each counter, after they were doubled, and also
/// for those that a creature enters with (rule 122.6).
#[test]
fn once_for_each_counter() {
    let when = json!({"gets_counters": {"what": {"controller": "you"}, "kind": "+1/+1"}});
    let each = enchantment(
        "Each",
        json!([{"triggered": {"when": when, "each_counter": true, "do": {"effects": [gain(json!(1))]}}}]),
    );
    let double = enchantment(
        "Double",
        json!([{"change_counters": {"on": {"controller": "you"}, "times": 2}}]),
    );
    let ooze = with(
        creature("Ooze", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 3]]}}]}),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 2}}]),
    );
    for (field, first, second) in [(vec!["Each"], 23, 25), (vec!["Each", "Double"], 26, 30)] {
        let mut t = game(vec![each.clone(), double.clone(), ooze.clone(), grow.clone()])
            .field(A, &field)
            .hand(A, &["Ooze", "Grow"])
            .start();
        t.cast_and_resolve(A, "Ooze", &[]);
        assert_eq!(t.life(A), first);
        let it = t.target("Ooze");
        t.cast_and_resolve(A, "Grow", &[it]);
        assert_eq!(t.life(A), second);
    }
}
