//! Targets that another player chooses, players that are targets for what they
//! have, kinds of counters, and "as though it had haste".

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn bear(name: &str) -> Json {
    creature(name, 2, 2)
}
/// An instant with whole target entries.
fn spell(name: &str, targets: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["instant"], "spell": {"targets": targets, "effects": effects}}),
    )
}
fn theirs(who: &str) -> Json {
    json!({"permanent": {"all": [{"type": "creature"}, {"controlled_by": who}]}})
}
fn begin(t: &mut Table, name: &str) {
    t.give_priority(A);
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
}
fn aim(t: &mut Table, who: PlayerId, name: &str) {
    assert_eq!((t.asked().as_str(), t.asked_player()), ("choose_target", who));
    t.submit(Choice::Target(t.target(name)));
}
fn finish(t: &mut Table) {
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
}

/// "Target creature you control fights target creature of an opponent's
/// choice": with several opponents, the player says who chooses.
#[test]
fn a_creature_of_an_opponents_choice() {
    let targets = json!([{"what": theirs("you")}, {"what": theirs("chosen_player"), "chosen_by": "each_opponent"}]);
    let duel = spell("Duel", targets, json!([{"fight": [{"target": 0}, {"target": 1}]}]));
    let cards = vec![
        bear("Ann"),
        bear("Bob"),
        bear("Ben"),
        creature("Cat", 1, 1),
        creature("Cub", 1, 1),
        duel,
    ];
    let mut t = game(cards.clone())
        .field(A, &["Ann"])
        .field(B, &["Bob", "Ben"])
        .hand(A, &["Duel"])
        .start();
    begin(&mut t, "Duel");
    aim(&mut t, A, "Ann");
    aim(&mut t, B, "Ben");
    finish(&mut t);
    assert!(!t.lives("Ann") && !t.lives("Ben") && t.lives("Bob"));

    let mut t = game(cards)
        .players(3)
        .field(A, &["Ann"])
        .field(B, &["Bob", "Ben"])
        .field(C, &["Cat", "Cub"])
        .hand(A, &["Duel"])
        .start();
    begin(&mut t, "Duel");
    aim(&mut t, A, "Ann");
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Player(C));
    aim(&mut t, C, "Cub");
    finish(&mut t);
    assert!(t.lives("Ann") && !t.lives("Cub") && t.lives("Cat"));
}

/// An opponent who has nothing that can be the target cannot be chosen, and
/// without such an opponent the spell can't be cast.
#[test]
fn an_opponent_without_a_target() {
    let targets = json!([{"what": theirs("chosen_player"), "chosen_by": "each_opponent"}]);
    let cards = vec![
        bear("Bob"),
        bear("Ben"),
        keywords(bear("Shy"), &["hexproof"]),
        spell("Fall", targets, json!([{"destroy": {"target": 0}}])),
    ];
    let mut t = game(cards.clone())
        .players(3)
        .field(B, &["Bob", "Ben"])
        .field(C, &["Shy"])
        .hand(A, &["Fall"])
        .start();
    begin(&mut t, "Fall");
    aim(&mut t, B, "Bob");
    finish(&mut t);
    assert!(!t.lives("Bob"));
    let t = game(cards).field(B, &["Shy"]).hand(A, &["Fall"]).start();
    assert!(!t.castable("Fall"));
}

/// "At the beginning of each player's upkeep, destroy target creature that
/// player controls of their choice." It is still a target of the ability's
/// controller (hexproof).
#[test]
fn chosen_by_the_player_whose_turn_it_is() {
    let when = json!({"step_begins": {"step": "upkeep", "whose": "any"}});
    let what = json!({"effects": [{"destroy": {"target": 0}}], "targets": [{"what": theirs("that_player"), "chosen_by": "that_player"}]});
    let cards = vec![
        card(
            "Abyss",
            json!({"types": ["enchantment"], "abilities": [{"triggered": {"when": when, "do": what}}]}),
        ),
        bear("Ann"),
        bear("Bob"),
        bear("Ben"),
        keywords(bear("Shy"), &["hexproof"]),
    ];
    let mut t = game(cards)
        .field(A, &["Abyss", "Ann"])
        .field(B, &["Bob", "Ben", "Shy"])
        .start();
    t.until(|t| t.game.turn() == 2 && t.asked() == "choose_target");
    assert_eq!((t.asked_player(), t.options().len()), (B, 2));
    aim(&mut t, B, "Ben");
    t.resolve_all();
    assert!(!t.lives("Ben") && t.lives("Bob") && t.lives("Ann"));
    t.go_to_turn(3, Step::Draw);
    assert!(!t.lives("Ann"));
}

/// "For each opponent, gain control of up to one target ..." is another thing
/// than "for each opponent, gain control of target ...": there are as many as
/// there can be.
#[test]
fn one_for_each_opponent() {
    let what = json!({"permanent": {"all": [{"type": "creature"}, {"controller": "opponent"}]}});
    let take = |all: bool| {
        let targets = json!([{
            "what": what, "min": if all { 1 } else { 0 }, "max": {"count_sel": "each_opponent"},
            "limit": {"different": "controller"}, "as_many_as_possible": all
        }]);
        spell("Raid", targets, json!([{"destroy": {"target": 0}}]))
    };
    let start = |all| {
        let mut t = game(vec![take(all), bear("Bob"), bear("Ben"), bear("Cat")])
            .players(4)
            .field(B, &["Bob", "Ben"])
            .field(C, &["Cat"])
            .hand(A, &["Raid"])
            .start();
        begin(&mut t, "Raid");
        t
    };
    let mut t = start(true);
    aim(&mut t, A, "Bob");
    if !t.has_priority() {
        assert!(!t.options().contains(&Choice::Done));
        aim(&mut t, A, "Cat");
    }
    finish(&mut t);
    assert!(!t.lives("Bob") && t.lives("Ben") && !t.lives("Cat"));

    let mut t = start(false);
    aim(&mut t, A, "Bob");
    t.submit(Choice::Done);
    finish(&mut t);
    assert!(!t.lives("Bob") && t.lives("Cat"));
}

/// "Target player who has more cards in hand than you": it has to be true as
/// the ability resolves too, but not for "... as you activate this ability".
#[test]
fn a_player_for_what_they_have() {
    let more = json!({"players_who": ["each_opponent", {"at_least": [{"hand_size_of": "whom"}, {"plus": [{"hand_size_of": "you"}, 1]}]}]});
    let keeper = |at_first: bool| {
        let what = json!({"player_who": {"one_of": more, "at_first": at_first}});
        let body =
            json!({"effects": [{"lose_life": {"who": {"target": 0}, "amount": 1}}], "targets": [{ "what": what }]});
        card(
            "Keeper",
            json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [], "do": body}}]}),
        )
    };
    let drops = instant(
        "Drop",
        &[],
        json!([{"discard": {"who": "you", "count": {"hand_size_of": "you"}}}]),
    );
    for at_first in [false, true] {
        let mut t = game(vec![keeper(at_first), drops.clone(), bear("Bob")])
            .players(3)
            .field(A, &["Keeper"])
            .hand(A, &["Bob"])
            .hand(B, &["Drop", "Bob"])
            .start();
        let c = t.activations("Keeper")[0].clone();
        t.submit(c);
        // Only B has more.
        if t.asked() == "choose_target" {
            assert_eq!(t.options(), [Choice::Target(Target::Player(B))]);
            t.submit(Choice::Target(Target::Player(B)));
        }
        t.cast(B, "Drop", &[]);
        t.resolve();
        while !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        t.resolve_all();
        assert_eq!(t.hand_size(B), 0);
        assert_eq!(t.life(B), if at_first { 19 } else { 20 }, "{at_first}");
    }
}

fn counter(kind: &str) -> Json {
    instant(
        kind,
        &[json!({"any_of": [{"permanent": "any"}, {"player": "any"}]})],
        json!([{"put_counters": {"on": {"target": 0}, "kind": kind}}]),
    )
}

/// "Choose a kind of counter on it. Put another one on it", also on players.
#[test]
fn a_kind_of_counter() {
    let on = json!({"any_of": [{"permanent": "any"}, {"player": "any"}]});
    let more = json!([
        {"choose": {"what": {"counter_kind": {"target": 0}}}},
        {"put_counters": {"on": {"target": 0}, "kind": "chosen"}}
    ]);
    let cards = vec![
        bear("Bear"),
        counter("+1/+1"),
        counter("flying"),
        counter("poison"),
        counter("energy"),
        instant("More", &[on], more),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .hand(
            A,
            &["+1/+1", "flying", "poison", "energy", "More", "More", "More", "More"],
        )
        .start();
    let bear = t.target("Bear");
    // Nothing happens without counters.
    t.cast_and_resolve(A, "More", &[bear]);
    assert!(t.has_priority() && t.object("Bear").counters.is_empty());
    t.cast_and_resolve(A, "+1/+1", &[bear]);
    t.cast_and_resolve(A, "More", &[bear]);
    assert_eq!(t.pt("Bear"), (4, 4));
    t.cast_and_resolve(A, "flying", &[bear]);
    t.cast(A, "More", &[bear]);
    t.resolve();
    assert_eq!(t.options().len(), 2);
    t.submit(Choice::Word("flying".into()));
    assert_eq!(t.object("Bear").counters.get("flying"), Some(&2));
    let b = Target::Player(B);
    t.cast_and_resolve(A, "poison", &[b]);
    t.cast_and_resolve(A, "energy", &[b]);
    t.cast(A, "More", &[b]);
    t.resolve();
    t.submit(Choice::Word("poison".into()));
    let has = |k: &str| t.game.player(B).counters.get(k).copied();
    assert_eq!((has("poison"), has("energy")), (Some(2), Some(1)));
}

/// "For each kind of counter on target permanent or player, give it another
/// counter of that kind."
#[test]
fn one_more_of_each_kind() {
    let each = json!([{"for_each_kind": {"on": {"each": {"type": "creature"}}, "do": [
        {"pick": {"from": {"each": {"type": "creature"}}}},
        {"put_counters": {"on": "picked", "kind": "chosen"}}
    ]}}]);
    let cards = vec![
        bear("Bear"),
        bear("Ox"),
        counter("+1/+1"),
        counter("flying"),
        instant("Each", &[], each),
    ];
    let mut t = game(cards)
        .field(A, &["Bear", "Ox"])
        .hand(A, &["+1/+1", "+1/+1", "flying", "Each"])
        .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.cast_and_resolve(A, "+1/+1", &[bear]);
    t.cast_and_resolve(A, "+1/+1", &[ox]);
    t.cast_and_resolve(A, "flying", &[bear]);
    t.cast(A, "Each", &[]);
    t.resolve();
    // Two kinds, so two times one of both.
    for _ in 0..2 {
        assert_eq!(t.options().len(), 2);
        let ox = t.on_field("Ox");
        t.submit(Choice::Object(ox));
    }
    assert!(t.has_priority());
    let has = |n: &str, k: &str| t.object(n).counters.get(k).copied().unwrap_or(0);
    assert_eq!((has("Ox", "+1/+1"), has("Ox", "flying")), (2, 1));
    assert_eq!((has("Bear", "+1/+1"), has("Bear", "flying")), (1, 1));
}

fn aura_rule(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": [gives]}}]}),
    )
}
fn tapper() -> Json {
    let tap = json!({"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}});
    with(bear("Monk"), json!({ "abilities": [tap] }))
}

/// "... can attack as though it had haste" says nothing about abilities, and
/// the other way round (rule 702.10). Neither gives haste.
#[test]
fn as_though_it_had_haste() {
    let yours = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    let cards = vec![
        tapper(),
        aura_rule("Rush", yours.clone(), json!({"rule": "attacks_with_haste"})),
        aura_rule("Elixir", yours, json!({"rule": "abilities_with_haste"})),
    ];
    let start = |with: &str| {
        let mut t = game(cards.clone()).field(A, &[with]).hand(A, &["Monk"]).start();
        t.cast_and_resolve(A, "Monk", &[]);
        assert!(t.now("Monk").keywords.is_empty());
        let active = t.activations("Monk").len();
        t.until(|t| t.asked() == "declare_attackers" || t.game.turn() == 2);
        (active, t.game.turn() == 1)
    };
    assert_eq!(start("Rush"), (0, true));
    assert_eq!(start("Elixir"), (1, false));
}

/// "Creatures can attack your opponents as though those creatures had haste":
/// with several players it depends on whom they attack.
#[test]
fn haste_against_some_players() {
    let gives = json!({"combat": {"haste_against": {"near": "each_opponent"}}});
    let cards = vec![
        bear("Bear"),
        aura_rule("Brute", json!({"type": "creature"}), gives),
        instant(
            "Flash",
            &[],
            json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you"}}}}]),
        ),
    ];
    // The creature of B can attack C and D right away, but not A.
    let mut t = game(cards)
        .players(4)
        .field(A, &["Brute"])
        .hand(B, &["Flash", "Bear"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Flash", &[]);
    t.go_to_attackers();
    let mut who: Vec<Target> = vec![];
    for c in t.options() {
        if let Choice::Attack { defender, .. } = c {
            who.push(*defender);
        }
    }
    assert_eq!(who, [C, D].map(Target::Player));
}

/// "When you cycle this card" on a card that is no permanent, also with a target.
#[test]
fn cycling_an_instant() {
    let when = json!({"cycles": {"what": "this"}});
    let hits =
        json!({"effects": [{"damage": {"amount": 1, "to": {"target": 0}}}], "targets": [{"what": "any_target"}]});
    let bolt = with(
        instant(
            "Bolt",
            &[json!("any_target")],
            json!([{"damage": {"amount": 4, "to": {"target": 0}}}]),
        ),
        json!({
            "keywords": [{"cycling": "{0}"}],
            "abilities": [{"triggered": {"when": when, "from": "graveyard", "do": hits}}]
        }),
    );
    let mut t = game(vec![bolt]).hand(A, &["Bolt", "Bolt"]).start();
    let c = |t: &Table| {
        t.options()
            .iter()
            .find(|c| matches!(c, Choice::Activate { .. }))
            .cloned()
    };
    let cycle = c(&t).expect("it can be cycled");
    t.submit(cycle);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (19, 2));
}
