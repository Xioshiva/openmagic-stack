//! Players who leave a game that goes on (rule 800.4), in the middle of things.

use crate::commander::{kill, legend, mourner};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn steal(until: &str) -> Json {
    instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": until}}]),
    )
}

/// Puts a card from any graveyard onto the battlefield under your control.
fn raise() -> Json {
    instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}, "yours": true}}]),
    )
}

/// A card in a player's graveyard, as a target.
pub fn buried(t: &Table, p: PlayerId, name: &str) -> Target {
    let yard = &t.game.player(p).graveyard;
    let found = yard.iter().find(|id| t.game.name(**id) == name);
    Target::Object(*found.unwrap_or_else(|| panic!("no {name} in the graveyard")))
}

fn attack(t: &mut Table, name: &str, defender: PlayerId) {
    let attacker = t.on_field(name);
    t.submit(Choice::Attack {
        attacker,
        defender: Target::Player(defender),
    });
}

/// An instant or creature for every kind of question its player can be asked.
fn odd_cards() -> Vec<(&'static str, Json)> {
    let spell = |fields: Json| with(card("Odd", json!({"types": ["instant"]})), fields);
    let effects = |list: Json| spell(json!({"spell": {"effects": list}}));
    let creature_target = json!({"what": a_creature()});
    vec![
        (
            "choose_mode",
            spell(json!({"spell": {"choose": 1, "modes": [
                {"effects": [{"draw": {}}]}, {"effects": [{"gain_life": {"amount": 1}}]}
            ]}})),
        ),
        (
            "pay_extra",
            spell(json!({"kicker": "{1}", "spell": {"effects": [{"draw": {}}]}})),
        ),
        (
            "choose_x",
            spell(json!({"cost": "{X}", "spell": {"effects": [{"draw": {"count": "x"}}]}})),
        ),
        (
            "choose_target",
            spell(json!({"spell": {
                "targets": [creature_target], "effects": [{"destroy": {"target": 0}}]
            }})),
        ),
        (
            "divide",
            spell(json!({"spell": {
                "targets": [{"what": "any_target", "min": 2, "max": 2, "divide": 3}],
                "effects": [{"damage_divided": 0}]
            }})),
        ),
        (
            "sacrifice",
            spell(json!({
                "additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}],
                "spell": {"effects": [{"draw": {}}]}
            })),
        ),
        (
            "choose_cost",
            spell(json!({
                "additional_costs": [{"one_of": [[{"pay_life": 1}], [{"sacrifice": {"what": {"type": "creature"}}}]]}],
                "spell": {"effects": [{"draw": {}}]}
            })),
        ),
        (
            "pay_with",
            spell(json!({
                "additional_costs": [{"tap_others": {"what": {"type": "creature"}}}],
                "spell": {"effects": [{"draw": {}}]}
            })),
        ),
        (
            "may_pay",
            effects(json!([{"pay": {"cost": {"pay_life": 1}, "then": [{"draw": {}}]}}])),
        ),
        (
            "pay_mana",
            spell(json!({"cost": "{1}", "spell": {"effects": [{"draw": {}}]}})),
        ),
        ("discard", effects(json!([{"draw": {"count": 2}}, {"discard": {}}]))),
        (
            "search",
            effects(json!([{"search": {"what": {"type": "land"}, "to": "hand"}}])),
        ),
        ("to_bottom", effects(json!([{"scry": 2}]))),
        ("to_graveyard", effects(json!([{"surveil": 2}]))),
        ("choose_to_manifest", effects(json!(["manifest_dread"]))),
        ("order_top", effects(json!([{"scry": 2}]))),
        ("may", effects(json!([{"may": {"do": [{"draw": {}}]}}]))),
        ("choose_mana", effects(json!([{"add_mana": {"mana": ["{R}", "{G}"]}}]))),
        (
            "may_cast",
            effects(json!([{"cast": {"what": {"cards_in": {
                "zone": "hand", "who": "you", "filter": {"type": "creature"}
            }}}}])),
        ),
        (
            "keep_legend",
            effects(json!([{"create_copy": {"of": {"each": {"named": "Queen"}}}}])),
        ),
        (
            "choose_copy",
            with(
                keywords(creature("Odd", 0, 0), &["flash"]),
                json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
            ),
        ),
    ]
}

/// Player C casts the card and is being asked.
fn asked_about(ask: &str, odd: Json) -> Table {
    let mut t = game(vec![
        odd,
        creature("Bear", 2, 2),
        creature("Elk", 3, 3),
        legend("Queen", 2, 2),
        mana_rock("Rock", "{C}"),
    ])
    .players(3)
    .field(A, &["Elk"])
    .field(C, &["Bear", "Queen", "Rock", "Rock"])
    .hand(C, &["Odd", "Bear"])
    .start();
    t.give_priority(C);
    let is_odd = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.name(*id) == "Odd");
    let cast = t.options().iter().find(is_odd).expect("it can be cast").clone();
    t.submit(cast);
    for _ in 0..20 {
        if t.asked() == ask {
            break;
        }
        // Looking at cards and keeping them all leads to ordering them.
        let c = match t.asked().as_str() {
            "priority" => Choice::Pass,
            "to_bottom" => Choice::Done,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!((t.asked().as_str(), t.player_to_act()), (ask, C));
    t
}

/// Rule 800.4a: whatever the player was being asked, the game goes on without
/// them, and nothing of theirs stays behind.
#[test]
fn leaving_during_every_kind_of_choice() {
    for (ask, odd) in odd_cards() {
        let mut t = asked_about(ask, odd);
        t.leave(C);
        assert!(t.game.player(C).lost, "{ask}");
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("priority", A), "{ask}");
        assert!(t.game.stack().is_empty(), "{ask}");
        for id in t.game.battlefield().iter().chain(t.game.exile()) {
            assert_ne!(t.game.object(*id).unwrap().owner, C, "{ask}");
        }
        assert!(t.lives("Elk"), "{ask}");
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.game.active_player(), B);
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.game.active_player(), A);
    }
}

/// Rule 800.4a: a player who has left has nothing to sacrifice. Leaving the
/// game is not dying.
#[test]
fn leaving_instead_of_sacrificing() {
    let edict = instant(
        "Edict",
        &[],
        json!([{"sacrifice": {"who": "each_opponent", "what": {"type": "creature"}}}]),
    );
    let mut t = game(vec![edict, mourner(), creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .players(3)
        .field(A, &["Mourner"])
        .field(C, &["Bear", "Wolf"])
        .hand(A, &["Edict"])
        .start();
    t.cast(A, "Edict", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("sacrifice", C));
    t.leave(C);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// Rule 800.4a: the same for discarding.
#[test]
fn leaving_instead_of_discarding() {
    let rot = instant("Rot", &[], json!([{"discard": {"who": "each_opponent"}}]));
    let mut t = game(vec![
        rot,
        watcher("Miser", json!({"discards": "opponent"})),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .players(3)
    .field(A, &["Miser"])
    .hand(A, &["Rot"])
    .hand(C, &["Bear", "Wolf"])
    .start();
    t.cast(A, "Rot", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("discard", C));
    t.leave(C);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// Rule 800.4a: both legends leave the game, so neither goes to the graveyard.
#[test]
fn leaving_instead_of_choosing_a_legend() {
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = game(vec![twin, mourner(), legend("Queen", 2, 2)])
        .players(3)
        .field(A, &["Mourner"])
        .field(C, &["Queen"])
        .hand(C, &["Twin"])
        .start();
    t.cast(C, "Twin", &[t.target("Queen")]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("keep_legend", C));
    t.leave(C);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// Rules 104.3a, 800.4a: a spell that was not finished when its player left
/// was never cast.
#[test]
fn leaving_while_casting() {
    let snipe = with(
        instant("Snipe", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        json!({"cost": "{1}"}),
    );
    for ask in ["choose_target", "pay_mana"] {
        let mut t = game(vec![
            snipe.clone(),
            watcher("Ear", json!({"casts_spell": {"who": "opponent"}})),
            watcher("Eye", json!({"becomes_target": {"what": "any", "by": "opponent"}})),
            mana_rock("Rock", "{C}"),
            creature("Bear", 2, 2),
        ])
        .players(3)
        .field(A, &["Bear", "Ear", "Eye"])
        .field(C, &["Rock"])
        .hand(C, &["Snipe"])
        .start();
        t.give_priority(C);
        let snipe = t.game.player(C).hand[0];
        t.submit(Choice::Cast(snipe));
        if ask == "pay_mana" {
            t.submit(Choice::Target(t.target("Bear")));
        }
        assert_eq!(t.asked(), ask);
        t.leave(C);
        t.resolve_all();
        assert!(t.lives("Bear"));
        assert_eq!(t.life(A), 20, "asked: {ask}");
    }
}

/// Rule 800.4a: the creatures of the attacking player leave with them, so
/// they deal no combat damage.
#[test]
fn leaving_while_dividing_combat_damage() {
    let mut t = game(vec![
        keywords(creature("Ox", 5, 5), &["trample"]),
        creature("Bear", 2, 2),
        creature("Elk", 3, 3),
    ])
    .players(3)
    .field(A, &["Ox", "Elk"])
    .field(B, &["Bear"])
    .start();
    t.go_to_attackers();
    attack(&mut t, "Ox", B);
    attack(&mut t, "Elk", C);
    t.block(&[("Bear", "Ox")]);
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), A);
    t.leave(A);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.lives("Bear"));
    assert_eq!((t.life(B), t.life(C)), (20, 20));
}

/// Rule 800.4a: attackers that were not all chosen yet never attacked.
#[test]
fn leaving_while_declaring_attackers() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        watcher("Drum", json!({"attacks": "any"})),
    ])
    .players(3)
    .field(A, &["Bear", "Wolf"])
    .field(B, &["Drum"])
    .start();
    t.go_to_attackers();
    attack(&mut t, "Bear", B);
    assert_eq!(t.asked(), "declare_attackers");
    t.leave(A);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(B), 20);
}

/// Rule 800.4a with 702.111b: a player leaves with half a block against a
/// menace attacker. The blocks of the others stand.
#[test]
fn leaving_while_declaring_blockers() {
    let mut t = game(vec![
        keywords(creature("Brute", 3, 3), &["menace"]),
        creature("Ogre", 4, 4),
        creature("Wall", 0, 5),
        creature("Bear", 2, 2),
        creature("Elk", 2, 2),
    ])
    .players(3)
    .field(A, &["Brute", "Ogre"])
    .field(B, &["Wall"])
    .field(C, &["Bear", "Elk"])
    .start();
    t.go_to_attackers();
    attack(&mut t, "Ogre", B);
    attack(&mut t, "Brute", C);
    t.go_to_blockers();
    let (blocker, attacker) = (t.on_field("Wall"), t.on_field("Ogre"));
    t.submit(Choice::Block { blocker, attacker });
    if t.player_to_act() == B {
        t.submit(Choice::Done);
    }
    let (blocker, attacker) = (t.on_field("Bear"), t.on_field("Brute"));
    t.submit(Choice::Block { blocker, attacker });
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("declare_blockers", C));
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("priority", A));
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    assert_eq!(t.object("Wall").damage, 4);
    assert_eq!(t.object("Brute").damage, 0);
}

/// Rules 506.4, 800.4e: an attacker stays an attacking creature when the
/// player it attacks leaves. It only has nobody to damage.
#[test]
fn attackers_of_a_gone_player_still_attack() {
    let mut t = game(vec![creature("Bear", 2, 2)])
        .players(3)
        .field(A, &["Bear"])
        .start();
    t.attack_what(Target::Player(C), &["Bear"]);
    t.leave(C);
    assert_eq!(t.game.step(), Step::DeclareAttackers);
    let bear = t.on_field("Bear");
    let attacking = &t.game.combat().unwrap().attackers;
    assert!(attacking.iter().any(|a| a.id == bear));
}

/// Rule 800.4j: the turn of a player who left goes on to its end. Their
/// spells are gone, and those of the others still resolve.
#[test]
fn leaving_during_ones_own_turn() {
    let gain = |name: &str| instant(name, &[], json!([{"gain_life": {"amount": 3}}]));
    let mut t = game(vec![
        gain("Tonic"),
        instant(
            "Curse",
            &[],
            json!([
                {"lose_life": {"who": "each_opponent", "amount": 5}}
            ]),
        ),
    ])
    .players(3)
    .hand(A, &["Curse"])
    .hand(B, &["Tonic"])
    .start();
    t.cast(A, "Curse", &[]);
    t.cast(B, "Tonic", &[]);
    t.leave(A);
    assert_eq!((t.game.stack().len(), t.player_to_act()), (1, B));
    t.resolve_all();
    assert_eq!((t.life(B), t.life(C)), (23, 20));
    assert_eq!((t.game.active_player(), t.player_to_act()), (A, B));
    t.to(Step::End);
    assert_eq!((t.game.turn(), t.player_to_act()), (1, B));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.active_player(), B);
}

/// Rule 800.4a: triggers that were waiting go away with their controller.
#[test]
fn leaving_while_ordering_triggers() {
    let drain = |name, amount: u32| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [trigger(
                json!({"step_begins": {"step": "upkeep", "whose": "any"}}),
                json!([{"lose_life": {"who": "each_opponent", "amount": amount}}]),
            )]}),
        )
    };
    let mut t = game(vec![drain("Leech", 1), drain("Tick", 2)])
        .players(3)
        .field(C, &["Leech", "Tick"])
        .start();
    t.until(|t| t.asked() == "order_triggers");
    assert_eq!(t.player_to_act(), C);
    t.leave(C);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
}

/// Rule 800.4c: when an effect that gives control ends and the player who
/// would get the permanent back has left, it is exiled.
#[test]
fn control_does_not_go_back_to_a_player_who_left() {
    let mut t = game(vec![creature("Bear", 2, 2), kill(), raise(), steal("end_of_turn")])
        .players(3)
        .field(A, &["Bear"])
        .hand(A, &["Kill"])
        .hand(B, &["Steal"])
        .hand(C, &["Raise"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    let bear = buried(&t, A, "Bear");
    t.cast_and_resolve(C, "Raise", &[bear]);
    t.cast_and_resolve(B, "Steal", &[t.target("Bear")]);
    t.leave(C);
    assert_eq!(t.now("Bear").controller, B, "B still has it this turn");
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Bear") && t.in_exile("Bear"));
}

/// Rule 800.4a: first the effects that give the player control end, then what
/// they still control is exiled. Here that is only the borrowed Aura.
#[test]
fn control_effects_end_before_things_are_exiled() {
    let yoke = card(
        "Yoke",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": ["gain_control"]}}]}),
    );
    let smash = instant(
        "Smash",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![yoke, smash, raise(), creature("Bear", 2, 2)])
        .players(3)
        .field(C, &["Bear"])
        .hand(A, &["Yoke", "Smash"])
        .hand(B, &["Raise"])
        .start();
    t.cast_and_resolve(A, "Yoke", &[t.target("Bear")]);
    assert_eq!(t.now("Bear").controller, A);
    t.cast_and_resolve(A, "Smash", &[t.target("Yoke")]);
    let yoke = buried(&t, A, "Yoke");
    t.cast_and_resolve(B, "Raise", &[yoke]);
    assert_eq!(t.now("Bear").controller, B);
    t.leave(B);
    assert!(t.lives("Bear") && !t.in_exile("Bear"));
    assert_eq!(t.now("Bear").controller, C);
    assert!(t.in_exile("Yoke"));
}

/// Rule 800.4m: "until your next turn" ends when that turn would have begun.
#[test]
fn until_the_next_turn_of_a_player_who_left() {
    let bless = instant(
        "Bless",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [2, 2]}], "until": "your_next_turn"}}]),
    );
    let mut t = game(vec![bless, creature("Bear", 2, 2)])
        .players(3)
        .field(A, &["Bear"])
        .hand(C, &["Bless"])
        .start();
    t.cast_and_resolve(C, "Bless", &[t.target("Bear")]);
    t.leave(C);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.game.active_player(), t.pt("Bear")), (B, (4, 4)));
    // The turn of C would have come between these two.
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.game.active_player(), t.pt("Bear")), (A, (2, 2)));
}

/// Rules 113.7a, 608.2h: an ability uses the last known information about its
/// source, also when the source left the game with its owner.
#[test]
fn abilities_of_creatures_whose_owner_left() {
    let giant = with(
        keywords(creature("Giant", 5, 5), &["lifelink"]),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {
            "targets": [{"what": "any_target"}],
            "effects": [{"damage": {"amount": {"power_of": "this"}, "to": {"target": 0}}}]
        }}}]}),
    );
    let haste = instant(
        "Borrow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control", {"add_keyword": "haste"}]}}]),
    );
    let mut t = game(vec![giant, haste])
        .players(3)
        .field(C, &["Giant"])
        .hand(A, &["Borrow"])
        .start();
    t.cast_and_resolve(A, "Borrow", &[t.target("Giant")]);
    t.activate(A, "Giant", &[Target::Player(B)]);
    t.leave(C);
    assert!(!t.lives("Giant"));
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (25, 15));
}

/// Rule 800.4b: a player who left gets no tokens.
#[test]
fn tokens_for_a_player_who_left() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let swap = instant(
        "Swap",
        &[a_creature()],
        json!([{"later": {
            "when": {"step_begins": {"step": "end", "whose": "any"}},
            "do": [{"create_token": {"token": "Imp", "who": {"owner_of": {"target": 0}}}}]
        }}]),
    );
    for leaves in [true, false] {
        let mut t = game(vec![imp.clone(), swap.clone(), creature("Bear", 2, 2)])
            .players(3)
            .field(C, &["Bear"])
            .hand(A, &["Swap"])
            .start();
        t.cast_and_resolve(A, "Swap", &[t.target("Bear")]);
        if leaves {
            t.leave(C);
        }
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.lives("Imp"), !leaves);
    }
}

/// Rule 800.4a: a card another player was allowed to play leaves with its owner,
/// and one that is already a spell leaves the stack.
#[test]
fn playing_cards_of_a_player_who_left() {
    let rob = instant(
        "Rob",
        &[],
        json!([
            {"exile": {"top_cards": {"who": "each_opponent"}}},
            {"may_play": {"what": "last", "free": true}}
        ]),
    );
    for cast in [true, false] {
        let mut t = game(vec![rob.clone(), creature("Bear", 2, 2)])
            .players(3)
            .on_top(C, &["Bear"])
            .hand(A, &["Rob"])
            .start();
        t.cast_and_resolve(A, "Rob", &[]);
        let bear = *t.game.exile().iter().find(|id| t.game.name(**id) == "Bear").unwrap();
        assert!(t.options().contains(&Choice::Cast(bear)));
        if cast {
            t.submit(Choice::Cast(bear));
            assert_eq!(t.game.stack().len(), 1);
        }
        t.leave(C);
        assert!(t.game.stack().is_empty());
        assert!(!t.options().iter().any(|c| matches!(c, Choice::Cast(_))));
        t.resolve_all();
        assert!(!t.lives("Bear") && !t.in_exile("Bear"));
    }
}

/// Rules 800.4a, 903.9a: a borrowed commander is exiled when the borrower
/// leaves, and its owner may put it into the command zone.
#[test]
fn a_borrowed_commander_comes_home() {
    let mut t = game(vec![legend("Boss", 3, 3), kill(), raise()])
        .players(3)
        .commanders(A, &["Boss"])
        .hand(A, &["Kill"])
        .hand(B, &["Raise"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast(A, "Kill", &[t.target("Boss")]);
    t.resolve();
    t.no();
    let boss = buried(&t, A, "Boss");
    t.cast_and_resolve(B, "Raise", &[boss]);
    assert_eq!(t.now("Boss").controller, B);
    t.leave(B);
    assert!(matches!(t.kind(), DecisionKind::CommandZone { to: Zone::Exile, .. }));
    assert_eq!(t.player_to_act(), A);
    t.yes();
    assert!(t.in_command(A, "Boss").is_some());
}

/// Rule 800.4a: a commander leaves the game with its owner, whoever controls
/// it. The damage it dealt stays dealt (rule 903.10a).
#[test]
fn a_stolen_commander_leaves_with_its_owner() {
    let boss = keywords(legend("Boss", 7, 7), &["flash"]);
    let mut t = game(vec![boss, steal("forever")])
        .players(3)
        .commanders(C, &["Boss"])
        .hand(A, &["Steal"])
        .start();
    t.cast_commander(C, "Boss");
    t.resolve_all();
    t.cast_and_resolve(A, "Steal", &[t.target("Boss")]);
    t.go_to_turn(4, Step::PrecombatMain);
    t.attack(&["Boss"]);
    t.to(Step::EndCombat);
    t.leave(C);
    assert!(!t.lives("Boss") && t.game.player(C).command.is_empty());
    assert_eq!(t.life(B), 13);
    assert_eq!(t.game.commanders()[0].damage, [0, 7, 0]);
    assert_eq!(t.asked(), "priority");
}

/// Rule 800.4a: somebody else leaves while a player is being asked. That
/// player still answers, and the game goes on.
#[test]
fn another_player_leaves_during_every_kind_of_choice() {
    for (ask, odd) in odd_cards() {
        for gone in [A, B] {
            let mut t = asked_about(ask, odd.clone());
            t.leave(gone);
            // With one target less there may be nothing left to choose.
            if t.asked() != "priority" {
                assert_eq!(t.player_to_act(), C, "{ask}");
            }
            for c in t.options() {
                if let Choice::Target(Target::Player(p)) = c {
                    assert_ne!(*p, gone, "{ask}");
                }
                if let Choice::Target(Target::Object(o)) | Choice::Object(o) = c {
                    assert_ne!(t.game.object(*o).map(|o| o.owner), Some(gone), "{ask}");
                }
            }
            while t.asked() != "priority" {
                t.submit(t.options()[0].clone());
            }
            t.resolve_all();
            t.go_to_turn(3, Step::Upkeep);
            assert_ne!(t.game.active_player(), gone, "{ask}");
            for id in t.game.battlefield() {
                assert_ne!(t.game.object(*id).unwrap().owner, gone, "{ask}");
            }
        }
    }
}

/// Rules 800.4a, 608.2b: the target leaves the game while the spell is being
/// paid for. The spell is cast and does nothing.
#[test]
fn a_target_leaves_with_its_owner_during_payment() {
    let snipe = with(
        instant(
            "Snipe",
            &[a_creature()],
            json!([
                {"destroy": {"target": 0}}, {"gain_life": {"amount": 5}}
            ]),
        ),
        json!({"cost": "{1}"}),
    );
    let mut t = game(vec![snipe, mana_rock("Rock", "{C}"), creature("Bear", 2, 2)])
        .players(3)
        .field(A, &["Rock"])
        .field(C, &["Bear"])
        .hand(A, &["Snipe"])
        .start();
    let snipe = t.game.player(A).hand[0];
    t.submit(Choice::Cast(snipe));
    t.submit(Choice::Target(t.target("Bear")));
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_mana", A));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    assert!(t.in_graveyard(A, "Snipe"));
}

/// Rule 800.4a: cards that were picked to pay with leave with their owner. The
/// others are picked instead, or the ability is taken back (rule 733.1).
#[test]
fn what_was_picked_for_a_cost_leaves_with_its_owner() {
    let grunt = card(
        "Grunt",
        json!({"types": ["enchantment"], "abilities": [{"activated": {"cost": [{"put": {"count": 2, "from": "graveyard", "to": "exile", "anyones": true}}, "same_owner"],
            "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    for (others, life) in [(1, 20), (2, 21)] {
        let mut setup = game(vec![grunt.clone()]).players(3).field(A, &["Grunt"]);
        setup.seat(B).graveyard = vec!["Pebble".into(); others];
        setup.seat(C).graveyard = vec!["Pebble".into(); 2];
        let mut t = setup.start();
        let ability = t.activations("Grunt")[0].clone();
        t.submit(ability);
        let theirs = t.game.player(C).graveyard[0];
        t.submit(Choice::Object(theirs));
        t.leave(C);
        if others == 2 {
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_with", A));
            while t.asked() == "pay_with" {
                t.submit(t.options()[0].clone());
            }
            t.resolve_all();
            assert!(t.game.player(B).graveyard.is_empty());
        } else {
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("priority", A));
            assert!(t.activations("Grunt").is_empty());
        }
        assert_eq!(t.life(A), life);
    }
}

/// The same while the mana is being paid: then all of it is taken back, and
/// nothing else has become impossible by that.
#[test]
fn what_a_spell_is_paid_with_leaves_with_its_owner() {
    let cry = with(
        instant("Cry", &[], json!([{"gain_life": {"amount": 5}}])),
        json!({"cost": "{1}", "additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    let seize = instant(
        "Seize",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    for stolen in ["Bear", "Rock"] {
        let rock = mana_rock("Rock", "{C}");
        let cards = vec![
            cry.clone(),
            seize.clone(),
            rock,
            creature("Bear", 2, 2),
            creature("Wolf", 2, 2),
        ];
        let mut t = game(cards)
            .players(3)
            .field(A, if stolen == "Rock" { &["Wolf"] } else { &["Wolf", "Rock"] })
            .field(C, &[stolen])
            .hand(A, &["Cry", "Seize"])
            .start();
        t.cast_and_resolve(A, "Seize", &[t.target(stolen)]);
        let cry = t.in_hand(A, "Cry");
        t.submit(Choice::Cast(cry));
        if t.asked() == "sacrifice" {
            let given_up = if stolen == "Rock" { "Wolf" } else { "Bear" };
            t.submit(Choice::Object(t.on_field(given_up)));
        }
        assert_eq!(t.asked(), "pay_mana", "{stolen}");
        t.leave(C);
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("priority", A), "{stolen}");
        assert!(t.holds(A, "Cry") && t.lives("Wolf"), "{stolen}");
        assert!(t.options().contains(&Choice::Pass));
        assert!(!t.castable("Cry"), "not offered again right away");
    }
}

/// Rules 800.4a, 508.1b: a player leaves while attackers are being chosen.
/// The attacker chosen for them hits nobody, and the rest goes on.
#[test]
fn a_defender_leaves_while_attackers_are_declared() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .players(3)
        .field(A, &["Bear", "Wolf"])
        .start();
    t.go_to_attackers();
    attack(&mut t, "Bear", C);
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("declare_attackers", A));
    let at_c = |c: &Choice| matches!(c, Choice::Attack { defender: Target::Player(p), .. } if *p == C);
    assert!(!t.options().iter().any(at_c));
    attack(&mut t, "Wolf", B);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(B), 17);
}

/// Rules 800.4a, 510.1: a blocker leaves with its owner while damage is being
/// divided. What was assigned to it is chosen again.
#[test]
fn a_blocking_player_leaves_during_the_division() {
    let mut t = game(vec![
        creature("Ox", 5, 5),
        creature("Ogre", 4, 5),
        creature("Bear", 2, 2),
        creature("Elk", 2, 2),
        creature("Ant", 1, 9),
        creature("Bee", 1, 9),
    ])
    .players(3)
    .field(A, &["Ox", "Ogre"])
    .field(B, &["Bear", "Elk"])
    .field(C, &["Ant", "Bee"])
    .start();
    t.go_to_attackers();
    attack(&mut t, "Ogre", B);
    attack(&mut t, "Ox", C);
    t.go_to_blockers();
    for (b, a) in [("Bear", "Ogre"), ("Elk", "Ogre"), ("Ant", "Ox"), ("Bee", "Ox")] {
        let (blocker, attacker) = (t.on_field(b), t.on_field(a));
        if !t.options().contains(&Choice::Block { blocker, attacker }) {
            t.submit(Choice::Done);
        }
        t.submit(Choice::Block { blocker, attacker });
    }
    t.go_to_damage_choice();
    t.submit(Choice::Number(2));
    t.leave(C);
    t.to(Step::EndCombat);
    assert!(!t.lives("Bear") && !t.lives("Elk"));
    assert_eq!((t.object("Ox").damage, t.object("Ogre").damage), (0, 4));
    assert_eq!(t.life(B), 20);
}

/// Rules 604.2, 104.3: an ability that looks at the opponents sees at once
/// that one has lost, also when that ends the game.
#[test]
fn abilities_see_who_is_left() {
    let phantom = with(
        creature("Phantom", 1, 1),
        json!({"abilities": [{"static": {
            "affects": "this",
            "gives": [{"add_pt": [4, 4]}],
            "if": {"any_player": ["each_opponent", {"at_least": [{"life_of": "that_player"}, 15]}]}
        }}]}),
    );
    for players in [2, 3] {
        let mut t = game(vec![phantom.clone()])
            .players(players)
            .life(PlayerId(players as u8 - 1), 10)
            .life(B, 20)
            .field(A, &["Phantom"])
            .start();
        assert_eq!(t.pt("Phantom"), (5, 5));
        t.leave(B);
        assert_eq!(t.pt("Phantom"), (1, 1));
    }
}
