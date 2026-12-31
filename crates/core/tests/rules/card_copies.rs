//! Copies of cards that are cast (rule 707.12): several at once, cards with several
//! faces, permanent cards, costs, bans, and what becomes of the copy (rule 704.5e).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: u32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn sorcery(name: &str, cost: &str, effects: Json) -> Json {
    json!({"name": name, "types": ["sorcery"], "cost": cost, "spell": {"effects": effects}})
}
/// Exiles a card from a graveyard, copies it and lets you cast the copies.
fn echo(count: u32, free: bool) -> Json {
    instant(
        "Echo",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([
            {"exile": {"target": 0}},
            {"copy_cards": {"what": "last", "count": count}},
            {"cast": {"what": "last", "free": free}},
            {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [{"lose_life": {"amount": 1}}]}}
        ]),
    )
}
fn enchantment(name: &str, ability: Json) -> Json {
    with(
        card(name, json!({"types": ["enchantment"]})),
        json!({"abilities": [ability]}),
    )
}
/// The table with this card in the graveyard of A, or of B.
fn grave(owner: PlayerId, name: &str, cards: Vec<Json>, field: &[&str], hand: &[&str]) -> Table {
    let mut s = game(cards).field(A, field).hand(A, hand);
    s.seat(owner).graveyard = vec![name.to_string()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t
}
/// Casts Echo for the only card in that graveyard, up to the question what to cast.
fn begin(t: &mut Table, owner: PlayerId) {
    let it = Target::Object(t.game.player(owner).graveyard[0]);
    t.cast(A, "Echo", &[it]);
    // What triggered on casting it comes first.
    for _ in 0..t.game.stack().len() {
        t.resolve();
    }
}
/// The spells that are offered now, by the names of their faces.
fn offered(t: &Table) -> Vec<String> {
    let mut all: Vec<String> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Cast(id) => Some(t.game.name(*id).to_string()),
            Choice::CastAs { name, by, .. } => Some(format!("{name}{by}")),
            _ => None,
        })
        .collect();
    all.sort();
    all
}
fn take(t: &mut Table, n: usize) {
    let c = t.options()[n].clone();
    t.submit(c);
}
fn in_grave(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).graveyard.len()
}

/// Rule 707.12a: each of the copies can be cast or not, and those that aren't are gone.
/// Every one of them is cast, so it is seen as such.
#[test]
fn three_copies() {
    let critic = enchantment(
        "Critic",
        trigger(
            json!({"casts_spell": {}}),
            json!([{"put_counters": {"on": "this", "kind": "seen"}}]),
        ),
    );
    for n in 0..=3 {
        let cards = vec![sorcery("Song", "{5}", json!([gain(3)])), echo(3, true), critic.clone()];
        let mut t = grave(A, "Song", cards, &["Critic"], &["Echo"]);
        begin(&mut t, A);
        for left in (0..3).rev().take(n) {
            assert_eq!(offered(&t).len(), left + 1);
            take(&mut t, 0);
        }
        if n < 3 {
            t.no();
        }
        assert_eq!(t.game.exile().len(), 1, "only the card itself");
        t.resolve_all();
        let seen = t.object("Critic").counters.values().sum::<u32>() as usize;
        assert_eq!(seen, 1 + n);
        let lost = i32::from(n > 0);
        assert_eq!(t.life(A), 20 + 3 * n as i32 - lost);
        assert_eq!(in_grave(&t, A), 1, "Echo is the only card there");
    }
}

/// Rule 709.3: either half of a split card.
#[test]
fn a_split_card() {
    let half = |name: &str, n: u32| sorcery(name, "{3}", json!([gain(n)]));
    let split = json!({"name": "Left // Right", "layout": "split", "faces": [half("Left", 1), half("Right", 5)]});
    let mut t = grave(A, "Left // Right", vec![split, echo(2, true)], &[], &["Echo"]);
    begin(&mut t, A);
    assert_eq!(offered(&t).len(), 4);
    let right = |c: &&Choice| matches!(c, Choice::CastAs { name, .. } if name == "Right");
    let c = t.options().iter().find(right).unwrap().clone();
    t.submit(c);
    let left = |c: &&Choice| !right(c);
    let c = t.options().iter().find(left).unwrap().clone();
    t.submit(c);
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 5 + 1 - 1);
    assert_eq!((t.game.exile().len(), in_grave(&t, A)), (1, 1));
}

fn knight() -> Json {
    with(
        creature("Knight", 3, 3),
        json!({"cost": "{2}", "layout": "adventure", "faces": [
            {"name": "Quest", "cost": "{3}", "types": ["instant"], "subtypes": ["Adventure"], "spell": {"effects": [gain(5)]}}
        ]}),
    )
}

/// Rule 715.3d: a copy that went on an adventure is not there to come back as a
/// creature. Cast as a creature, it becomes a token.
#[test]
fn an_adventurer() {
    for quest in [false, true] {
        let mut t = grave(A, "Knight", vec![knight(), echo(1, true)], &[], &["Echo"]);
        begin(&mut t, A);
        assert_eq!(offered(&t), ["Knight", "Quest"]);
        let is_quest = |c: &&Choice| matches!(c, Choice::CastAs { name, .. } if name == "Quest");
        let c = t.options().iter().find(|c| is_quest(c) == quest).unwrap().clone();
        t.submit(c);
        t.resolve_all();
        assert_eq!(t.life(A), if quest { 24 } else { 19 });
        assert_eq!(t.all_on_field("Knight").len(), usize::from(!quest));
        assert_eq!(t.game.exile().len(), 1);
        t.give_priority(A);
        assert!(!t.castable("Knight"), "neither the copy nor the card itself");
    }
}

/// Rule 712.11b: either face of a modal double-faced card, except a land.
#[test]
fn a_modal_card() {
    for (kind, faces) in [("land", 1), ("artifact", 2)] {
        let c = with(
            creature("Golem", 3, 3),
            json!({"cost": "{3}", "layout": "modal", "faces": [{"name": "Tower", "types": [kind], "cost": if kind == "land" { Json::Null } else { json!("{2}") }}]}),
        );
        let mut t = grave(A, "Golem", vec![c, echo(1, true)], &[], &["Echo"]);
        begin(&mut t, A);
        assert_eq!(offered(&t).len(), faces);
        take(&mut t, faces - 1);
        t.resolve_all();
        let name = ["Golem", "Tower"][faces - 1];
        assert!(t.object(name).token);
    }
}

/// Rule 608.3f: a permanent spell that is a copy becomes a token. It was cast, but the
/// token is not "created", and it is no commander.
#[test]
fn a_permanent_card() {
    let bear = with(
        creature("Bear", 2, 2),
        json!({"cost": "{4}", "abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": "was_cast", "do": {"effects": [gain(10)]}}},
            {"triggered": {"when": {"enters": "this"}, "if": {"cast_from": "exile"}, "do": {"effects": [gain(100)]}}}
        ]}),
    );
    let mint = enchantment("Mint", trigger(json!({"creates": {}}), json!([gain(1)])));
    let bounce = instant("Bounce", &[a_creature()], json!([{"return_to_hand": {"target": 0}}]));
    let cards = vec![bear, mint, bounce, echo(1, true)];
    let mut t = grave(B, "Bear", cards, &["Mint"], &["Echo", "Bounce"]);
    begin(&mut t, B);
    take(&mut t, 0);
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 110 - 1);
    let it = t.object("Bear");
    assert!(it.token && it.owner == A);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Bounce", &[bear]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 0));
    assert_eq!(t.game.exile().len(), 1);
}

/// Rules 107.3b, 118.8: X is 0 and extra costs are paid if it is free. If it is not, it
/// is paid for in any way that the card allows, and X can be chosen (rulings).
#[test]
fn what_it_costs() {
    let star = with(
        sorcery("Star", "{X}{R}", json!([{"gain_life": {"amount": {"plus": ["x", 1]}}}])),
        json!({"kicker": "{1}", "ways": [{"name": "overload", "cost": [{"mana": "{R}{R}{R}"}], "spell": {"effects": [gain(50)]}}]}),
    );
    let gem = mana_rock("Gem", "{R}");
    let start = |free: bool, field: &[&str]| {
        let mut t = grave(
            A,
            "Star",
            vec![star.clone(), gem.clone(), echo(1, free)],
            field,
            &["Echo"],
        );
        begin(&mut t, A);
        t
    };
    let mut t = start(true, &["Gem", "Gem", "Gem"]);
    assert_eq!(
        offered(&t),
        ["Star"],
        "no other cost together with \"without paying its mana cost\""
    );
    take(&mut t, 0);
    assert_eq!(t.asked(), "pay_extra", "the kicker");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 1 - 1);

    let t = start(false, &[]);
    assert_eq!(t.asked(), "priority", "nobody can pay for it");
    let mut t = start(false, &["Gem", "Gem", "Gem"]);
    assert_eq!(offered(&t), ["Star", "Staroverload"]);
    let other = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::CastAs { .. }))
        .unwrap()
        .clone();
    let usual = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(other);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 50 - 1);
    let mut t = start(false, &["Gem", "Gem", "Gem"]);
    t.submit(usual);
    while t.asked() != "priority" {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(2),
            "pay_extra" => Choice::No,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 3 - 1);
}

/// Rule 118.8c: without the extra cost it can't be cast at all.
#[test]
fn an_extra_cost() {
    let rite = with(
        sorcery("Rite", "{4}", json!([gain(8)])),
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    for (field, casts) in [(&[][..], 0), (&["Bear"], 1), (&["Bear", "Bear"], 2)] {
        let cards = vec![rite.clone(), creature("Bear", 2, 2), echo(2, true)];
        let mut t = grave(A, "Rite", cards, field, &["Echo"]);
        begin(&mut t, A);
        while t.asked() != "priority" {
            take(&mut t, 0);
        }
        t.resolve_all();
        assert_eq!(t.life(A), 20 + 8 * casts - i32::from(casts > 0));
        assert!(t.all_on_field("Bear").is_empty());
    }
}

/// The usual timing doesn't matter while something resolves, but bans do (rule 101.2),
/// and it is cast from the zone where the card is.
#[test]
fn bans_and_timing() {
    for (from, what, fine) in [
        ("exile", "any", false),
        ("graveyard", "any", true),
        ("exile", "instant", true),
        ("exile", "sorcery", false),
    ] {
        let filter = if what == "any" {
            json!("any")
        } else {
            json!({"type": what})
        };
        let calm = enchantment(
            "Calm",
            json!({"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": filter, "from": [from]}}]}}),
        );
        let cards = vec![sorcery("Song", "{5}", json!([gain(3)])), echo(1, true), calm];
        let mut t = grave(A, "Song", cards, &["Calm"], &["Echo"]);
        t.to(Step::End);
        begin(&mut t, A);
        assert_eq!(t.asked() == "may_cast", fine, "{what} from {from}");
    }
}

/// Whatever happens to the spell, the copy is gone afterwards (rule 704.5e). Rebound and
/// flashback don't bring it back.
#[test]
fn it_is_gone() {
    for (name, effect) in [
        ("No", json!({"counter": {"target": 0}})),
        ("Hand", json!({"return_to_hand": {"target": 0}})),
        ("Away", json!({"exile": {"target": 0}})),
        ("Top", json!({"put_on_library": {"what": {"target": 0}}})),
    ] {
        let song = with(
            sorcery("Song", "{5}", json!([gain(3)])),
            json!({"keywords": ["rebound", {"flashback": "{0}"}]}),
        );
        let stop = instant(name, &[json!({"spell": "any"})], json!([effect]));
        let mut t = grave(A, "Song", vec![song, stop, echo(1, true)], &[], &["Echo", name]);
        let library = t.game.player(A).library.len();
        begin(&mut t, A);
        take(&mut t, 0);
        let it = Target::Object(t.game.stack().last().unwrap().id);
        t.cast(A, name, &[it]);
        t.resolve_all();
        assert_eq!(t.life(A), 19, "{name}");
        assert_eq!((t.hand_size(A), t.game.exile().len()), (0, 1), "{name}");
        assert_eq!(
            (in_grave(&t, A), t.game.player(A).library.len()),
            (2, library),
            "{name}"
        );
    }
}

/// "Copy a card in your hand, you may cast the copy": it is cast from the hand, the card
/// stays there, and the copy with rebound is exiled and gone.
#[test]
fn from_the_hand() {
    let song = with(
        sorcery("Song", "{5}", json!([gain(3)])),
        json!({"keywords": ["rebound"]}),
    );
    let muse = instant(
        "Muse",
        &[],
        json!([
            {"pick": {"from": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "sorcery"}}}}},
            {"copy_cards": {"what": "picked"}},
            {"cast": {"what": "last"}}
        ]),
    );
    let ear = enchantment(
        "Ear",
        trigger(
            json!({"casts_spell": {"what": {"cast_from": ["hand"]}}}),
            json!([gain(1)]),
        ),
    );
    let mut t = game(vec![song, muse, ear])
        .field(A, &["Ear"])
        .hand(A, &["Muse", "Song"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Muse", &[]);
    t.resolve_all();
    if t.asked() == "pick" || t.asked() == "choose" {
        take(&mut t, 0);
    }
    assert_eq!(t.asked(), "may_cast");
    take(&mut t, 0);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (20 + 1 + 1 + 3, 1));
    assert!(t.game.exile().is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.life(A), 25);
}

/// Copies next to cards in a graveyard are no cards there: nothing counts them, and
/// nothing triggers when they come and go.
#[test]
fn next_to_a_graveyard() {
    let muse = instant(
        "Muse",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "sorcery"}}})],
        json!([
            {"copy_cards": {"what": {"target": 0}, "count": 2}},
            {"gain_life": {"amount": {"count_sel": {"cards_in": {"zone": "graveyard", "who": "you"}}}}},
            {"cast": {"what": "last"}}
        ]),
    );
    let ghost = enchantment(
        "Ghost",
        trigger(
            json!({"moves": {"what": {"not": "token"}, "from": "graveyard"}}),
            json!([gain(100)]),
        ),
    );
    let rest = enchantment(
        "Rest",
        trigger(
            json!({"moves": {"what": {"all": [{"type": "sorcery"}, {"not": "token"}]}, "to": "graveyard"}}),
            json!([gain(1000)]),
        ),
    );
    let cards = vec![sorcery("Song", "{5}", json!([gain(3)])), muse, ghost, rest];
    let mut t = grave(A, "Song", cards, &["Ghost", "Rest"], &["Muse"]);
    let it = Target::Object(t.game.player(A).graveyard[0]);
    t.cast(A, "Muse", &[it]);
    t.resolve();
    assert_eq!(t.life(A), 21);
    assert_eq!(offered(&t).len(), 2);
    take(&mut t, 0);
    t.no();
    t.resolve_all();
    assert_eq!((t.life(A), in_grave(&t, A)), (24, 2));
}

/// Rule 723.2b: a copy of a preparation card is a creature spell, and the token has its
/// own prepare spell.
#[test]
fn a_preparation_card() {
    let eater = with(
        creature("Eater", 2, 2),
        json!({"cost": "{3}", "layout": "prepare", "faces": [sorcery("Bite", "{0}", json!([gain(3)]))],
            "abilities": [{"enters_with": {"prepared": true}}]}),
    );
    let mut t = grave(A, "Eater", vec![eater, echo(1, true)], &[], &["Echo"]);
    begin(&mut t, A);
    assert_eq!(offered(&t), ["Eater"]);
    take(&mut t, 0);
    t.resolve_all();
    assert_eq!(t.game.exile().len(), 2);
    t.cast_by(A, "Bite", "prepared");
    t.resolve_all();
    assert_eq!((t.life(A), t.game.exile().len()), (22, 1));
}

/// Rule 702.37c: a copy of a card with morph can be cast face down, but not for free,
/// because that is another cost.
#[test]
fn face_down() {
    let imp = with(
        creature("Imp", 5, 5),
        json!({"cost": "{9}", "keywords": [{"morph": "{1}"}]}),
    );
    for free in [true, false] {
        let cards = vec![imp.clone(), echo(1, free), mana_rock("Gem", "{R}")];
        let mut t = grave(A, "Imp", cards, &["Gem", "Gem", "Gem"], &["Echo"]);
        begin(&mut t, A);
        assert_eq!(offered(&t).len(), 1);
        take(&mut t, 0);
        t.whatever();
        t.resolve_all();
        let shape = |id: &ObjectId| {
            t.game
                .characteristics(*id)
                .is_some_and(|c| c.power == Some(if free { 5 } else { 2 }))
        };
        let field: Vec<_> = t.game.battlefield().iter().copied().filter(shape).collect();
        assert_eq!(field.len(), 1, "{free}");
        assert!(t.game.object(field[0]).unwrap().token);
    }
}

/// A player who leaves takes the copies along, also while they are on the stack.
#[test]
fn a_player_leaves() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut s = game(vec![creature("Bear", 2, 2), echo(1, true), steal])
        .players(4)
        .hand(A, &["Echo"])
        .hand(B, &["Steal"]);
    s.seat(C).graveyard = vec!["Bear".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    begin(&mut t, C);
    take(&mut t, 0);
    t.resolve_all();
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Steal", &[bear]);
    // The token belongs to whoever cast the copy, not to the owner of the card.
    t.leave(C);
    assert!(t.lives("Bear") && t.game.exile().is_empty());
    t.leave(A);
    assert!(!t.lives("Bear"));
}
