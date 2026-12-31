//! Tokens that are created together or attached to something, Role tokens, what
//! is exiled instead of dying, and permanents that are given to another player.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn token(c: Json) -> Json {
    with(c, json!({"token": true}))
}
fn role(name: &str, gives: Json) -> Json {
    let c = json!({"types": ["enchantment"], "subtypes": ["Aura", "Role"], "enchant": {"type": "creature"},
                   "abilities": [{"static": {"affects": "host", "gives": gives}}], "token": true});
    with(card(name, c), json!({"cost": null}))
}
fn make(name: &str, on: Json) -> Json {
    json!({"create_token": {"token": name, "attached": on}})
}
fn on_target(name: &str, effects: Json) -> Json {
    instant(name, &[a_creature()], effects)
}
fn on(t: &Table, id: ObjectId) -> Option<String> {
    t.game
        .object(id)
        .unwrap()
        .attached_to
        .map(|to| t.game.name(to).to_string())
}
fn counters(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("+1/+1").copied().unwrap_or(0)
}
fn grows() -> Json {
    json!([{"put_counters": {"on": "this", "kind": "+1/+1"}}])
}

// ---- Several tokens at the same time ----

/// Rule 603.6a: tokens that one effect creates see each other enter, and what
/// triggers once for "one or more" of them does so once.
#[test]
fn a_cat_and_a_dog() {
    let sees = |name: &str, once: bool| {
        let what = json!({"all": [{"type": "creature"}, "other"]});
        let mut own = trigger(json!({ "enters": what }), grows());
        if once {
            own["triggered"]["one_or_more"] = json!(true);
        }
        with(creature(name, 1, 1), json!({ "abilities": [own] }))
    };
    let both = json!([{"create_together": [{"create_token": {"token": "Cat"}}, {"create_token": {"token": "Dog", "count": 2}}]}]);
    let mut t = game(vec![
        token(sees("Cat", false)),
        token(creature("Dog", 1, 1)),
        sees("Warden", false),
        sees("Shepherd", true),
        instant("Pets", &[], both),
    ])
    .field(A, &["Warden", "Shepherd"])
    .hand(A, &["Pets"])
    .start();
    t.cast_and_resolve(A, "Pets", &[]);
    t.resolve_all();
    assert_eq!(
        (counters(&t, "Cat"), counters(&t, "Warden"), counters(&t, "Shepherd")),
        (2, 3, 1)
    );
}

// ---- Attached tokens ----

/// "Create a Wicked token attached to target creature." If that is not
/// possible, it isn't created (rule 303.4g).
#[test]
fn a_token_aura() {
    let shy = with(
        creature("Monk", 1, 1),
        json!({"keywords": [{"protection": {"type": "enchantment"}}]}),
    );
    let mut t = game(vec![
        role("Wicked", json!([{"add_pt": [1, 1]}])),
        on_target("Curse", json!([make("Wicked", json!({"target": 0}))])),
        instant(
            "Gift",
            &[],
            json!([make("Wicked", json!({"each": {"subtype": "Wall"}}))]),
        ),
        instant(
            "Plague",
            &[],
            json!([{"for_each": {"of": {"each": {"type": "creature"}}, "do": [make("Wicked", json!("that"))]}}]),
        ),
        shy,
        creature("Ox", 2, 4),
    ])
    .field(A, &["Ox", "Monk"])
    .hand(A, &["Curse", "Gift", "Plague"])
    .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Curse", &[ox]);
    assert_eq!((t.pt("Ox"), on(&t, t.on_field("Wicked"))), ((3, 5), Some("Ox".into())));
    // Nothing to enchant.
    t.cast_and_resolve(A, "Gift", &[]);
    assert_eq!(t.all_on_field("Wicked").len(), 1);
    // The Monk doesn't get one, and the newer one replaces the other on the Ox.
    t.cast_and_resolve(A, "Plague", &[]);
    assert_eq!(t.all_on_field("Wicked").len(), 1);
    assert_eq!((t.pt("Ox"), t.pt("Monk")), ((3, 5), (1, 1)));
}

/// An Equipment token stays without being attached (rule 301.5e).
#[test]
fn a_token_equipment() {
    let blade = json!({"types": ["artifact"], "subtypes": ["Equipment"], "token": true,
                       "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 0]}]}}]});
    let monk = with(
        creature("Monk", 1, 1),
        json!({"keywords": [{"protection": {"type": "artifact"}}]}),
    );
    let mut t = game(vec![
        card("Blade", blade),
        on_target("Forge", json!([make("Blade", json!({"target": 0}))])),
        monk,
        creature("Ox", 2, 4),
    ])
    .field(A, &["Ox", "Monk"])
    .hand(A, &["Forge", "Forge"])
    .start();
    let (ox, monk) = (t.target("Ox"), t.target("Monk"));
    t.cast_and_resolve(A, "Forge", &[ox]);
    assert_eq!(t.pt("Ox"), (4, 4));
    t.cast_and_resolve(A, "Forge", &[monk]);
    let all: Vec<_> = t.all_on_field("Blade").into_iter().map(|id| on(&t, id)).collect();
    assert_eq!(all, [Some("Ox".into()), None]);
}

/// Rule 704.5y: of the Roles that a player controls on a permanent only the newest
/// stays. Each player counts alone.
#[test]
fn roles_on_one_creature() {
    let royal = |name: &str| on_target(name, json!([make("Royal", json!({"target": 0}))]));
    let mut t = game(vec![
        role("Royal", json!([{"add_pt": [1, 1]}])),
        role("Young", json!([{"set_pt": [1, 1]}])),
        royal("Crown"),
        on_target("Youth", json!([make("Young", json!({"target": 0}))])),
        creature("Ox", 2, 4),
        creature("Elk", 3, 3),
    ])
    .field(A, &["Ox", "Elk"])
    .hand(A, &["Crown", "Crown", "Youth"])
    .hand(B, &["Crown"])
    .start();
    let (ox, elk) = (t.target("Ox"), t.target("Elk"));
    t.cast_and_resolve(A, "Crown", &[ox]);
    t.cast_and_resolve(A, "Crown", &[elk]);
    assert_eq!((t.pt("Ox"), t.pt("Elk")), ((3, 5), (4, 4)));
    t.cast_and_resolve(B, "Crown", &[ox]);
    assert_eq!(t.pt("Ox"), (4, 6));
    t.cast_and_resolve(A, "Youth", &[ox]);
    assert_eq!((t.pt("Ox"), t.all_on_field("Royal").len()), ((2, 2), 2));
}

// ---- Exiled instead of dying ----

fn reaper(then: Json) -> Json {
    let what = json!({"all": [{"type": "creature"}, {"not": "token"}, {"controller": "opponent"}]});
    enchantment("Reaper", json!([{"instead_of_dying": {"what": what, "do": then}}]))
}

/// "If a nontoken creature an opponent controls would die, instead exile it and
/// create a Zombie." With two of them it is replaced once (rule 616.1).
#[test]
fn exiled_and_something_else() {
    let zombie = json!([{"create_token": {"token": "Zombie"}}]);
    let run = |field: &[&str]| {
        let dies = watcher("Mourner", json!({"dies": {"type": "creature"}}));
        let wrath = instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
        let mut t = game(vec![
            reaper(zombie.clone()),
            token(creature("Zombie", 2, 2)),
            dies,
            wrath,
            creature("Ox", 2, 4),
            creature("Elk", 3, 3),
        ])
        .field(A, &[field, &["Mourner"]].concat())
        .field(B, &["Ox", "Elk"])
        .hand(A, &["Wrath"])
        .start();
        t.cast(A, "Wrath", &[]);
        t.resolve();
        t.whatever();
        assert!(t.in_exile("Ox") && t.in_exile("Elk") && t.game.stack().is_empty());
        t.all_on_field("Zombie").len()
    };
    assert_eq!(run(&["Reaper"]), 2);
    assert_eq!(run(&["Reaper", "Reaper"]), 2);
}

/// `that` is the exiled card.
#[test]
fn what_was_exiled_instead() {
    let then = json!([{"gain_life": {"amount": {"power_of": "that"}}}]);
    let kill = on_target("Kill", json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![reaper(then), kill, creature("Elk", 3, 3)])
        .field(A, &["Reaper"])
        .field(B, &["Elk"])
        .hand(A, &["Kill"])
        .start();
    let elk = t.target("Elk");
    t.cast_and_resolve(A, "Kill", &[elk]);
    assert_eq!((t.life(A), t.in_exile("Elk")), (23, true));
}

// ---- Given to somebody else ----

/// "Target opponent gains control of target permanent you control." It has just
/// come under control of that player and can't attack (rule 302.6).
#[test]
fn a_present() {
    let to = json!([{"give_control": {"what": {"target": 1}, "to": {"target": 0}}}]);
    let targets = [
        json!({"player": "opponent"}),
        json!({"permanent": {"controller": "you"}}),
    ];
    let mut t = game(vec![instant("Present", &targets, to), creature("Ox", 2, 4)])
        .field(A, &["Ox"])
        .hand(A, &["Present"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Present", &[Target::Player(B), ox]);
    assert_eq!(t.now("Ox").controller, B);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!((t.now("Ox").controller, t.object("Ox").owner), (B, A));
}

/// "Each player gains control of all creatures they own" is newer than what took
/// them. Until end of turn it is only that long.
#[test]
fn everything_goes_back() {
    let steal = json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]);
    let home = |name: &str, until: &str| {
        instant(
            name,
            &[],
            json!([{"give_control": {"what": {"each": {"type": "creature"}}, "until": until}}, {"draw": {"count": {"count_sel": "last"}}}]),
        )
    };
    let mut t = game(vec![
        on_target("Steal", steal),
        home("Home", "forever"),
        home("Visit", "end_of_turn"),
        creature("Ox", 2, 4),
        creature("Elk", 3, 3),
    ])
    .field(A, &["Elk"])
    .field(B, &["Ox"])
    .hand(A, &["Steal", "Home", "Visit"])
    .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Steal", &[ox]);
    t.cast_and_resolve(A, "Visit", &[]);
    assert_eq!((t.now("Ox").controller, t.now("Elk").controller), (B, A));
    // Only the Ox changed control.
    assert_eq!(t.hand_size(A), 2);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.now("Ox").controller, A);
    t.cast_and_resolve(A, "Home", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.now("Ox").controller, B);
}
