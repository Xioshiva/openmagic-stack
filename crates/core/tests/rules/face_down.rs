//! Face-down spells, permanents and cards in exile (rules 702.37, 708, 701.40).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const MORPH: &str = "a face-down card";

/// A 4/4 with flying and morph {1}. Its controller gains 1 life when it is
/// turned up.
fn moth() -> Json {
    with(
        creature("Moth", 4, 4),
        json!({
            "cost": "{7}{U}",
            "keywords": ["flying", {"morph": "{1}"}],
            "abilities": [trigger(json!({"turned_face_up": "this"}), json!([{"gain_life": {"amount": 1}}]))],
        }),
    )
}

fn rocks(n: usize) -> Vec<&'static str> {
    vec!["Rock"; n]
}

fn rock() -> Json {
    mana_rock("Rock", "{1}")
}

/// The only face-down permanent.
fn hidden(t: &Table) -> ObjectId {
    let down = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
    let all: Vec<_> = t.game.battlefield().iter().filter(down).collect();
    assert_eq!(all.len(), 1, "face-down permanents");
    *all[0]
}

fn seen_by(t: &Table, p: PlayerId, id: ObjectId) -> CardView {
    let view = t.game.view(p);
    view.card(id).expect("it is visible").clone()
}

fn specials(t: &Table) -> Vec<Choice> {
    let special = |c: &&Choice| matches!(c, Choice::Special { .. });
    t.options().iter().filter(special).cloned().collect()
}

/// Takes the only special action and pays for it.
fn take_special(t: &mut Table) {
    let all = specials(t);
    assert_eq!(all.len(), 1, "{all:?}");
    t.submit(all[0].clone());
    while matches!(t.kind(), DecisionKind::PayMana { .. }) {
        t.submit(Choice::AutoPay);
    }
}

/// Rules 702.37c, 708.2, 708.5: a morph costs {3} and is a 2/2 without a name.
/// Only its controller may look at it.
#[test]
fn casting_a_morph() {
    let mut t = game(vec![moth(), rock()])
        .field(A, &rocks(4))
        .hand(A, &["Moth"])
        .start();
    assert_eq!(t.ways("Moth"), [("Moth".to_string(), "morph".to_string())]);
    t.cast_by(A, "Moth", "morph");
    let spell = t.game.stack()[0].id;
    let cast = |e: &Event| matches!(e, Event::SpellCast { card, .. } if card.is_hidden());
    assert!(t.log.iter().any(cast), "the event tells nothing about it");
    assert_eq!(t.game.view(B).stack[0].name, MORPH);
    assert_eq!(t.game.name(spell), MORPH);
    assert_eq!(t.game.view(B).stack[0].text, "Face down.");
    t.resolve();
    let id = hidden(&t);
    let c = t.game.characteristics(id).unwrap();
    assert_eq!((c.power, c.toughness, c.mana_value), (Some(2), Some(2), 0));
    assert!(c.name.is_empty() && c.colors.is_empty() && c.keywords.is_empty() && c.abilities.is_empty());
    let (mine, theirs) = (seen_by(&t, A, id), seen_by(&t, B, id));
    assert_eq!(mine.secret, t.game.db().find("Moth"));
    assert_eq!((theirs.secret, theirs.card.is_hidden()), (None, true));
    assert!(mine.known_as.starts_with("Moth") && theirs.known_as.is_empty());
    assert_eq!(theirs.face_down, Some(FaceDown::Morph));
}

/// Rules 116.2b, 702.37e, 708.8: turning it up uses no stack. It stays the same
/// permanent, and abilities that trigger on it work.
#[test]
fn turning_a_morph_up() {
    let mut t = game(vec![moth(), rock()])
        .field(A, &rocks(4))
        .hand(A, &["Moth"])
        .start();
    t.cast_by(A, "Moth", "morph");
    assert!(specials(&t).is_empty(), "a spell cannot be turned up");
    t.resolve();
    let id = hidden(&t);
    let before = t.options().to_vec();
    take_special(&mut t);
    assert_eq!(t.on_field("Moth"), id);
    assert_eq!(t.pt("Moth"), (4, 4));
    assert!(t.now("Moth").has(&Keyword::Flying));
    assert_eq!(t.game.stack().len(), 1, "only the trigger");
    t.resolve();
    assert_eq!(t.life(A), 21);
    assert!(specials(&t).is_empty() && !before.is_empty());
}

/// A special action can be taken back while it is being paid for.
#[test]
fn taking_back_a_special_action() {
    let mut t = game(vec![moth(), rock()])
        .field(A, &rocks(4))
        .hand(A, &["Moth"])
        .start();
    t.cast_by(A, "Moth", "morph");
    t.resolve();
    let action = specials(&t)[0].clone();
    t.submit(action);
    assert!(t.game.can_take_back());
    t.game.take_back().unwrap();
    assert_eq!(specials(&t).len(), 1);
    take_special(&mut t);
    assert!(!t.game.can_take_back());
}

/// Rule 702.37b: megamorph also gives a +1/+1 counter. Rule 107.3f: X of a
/// morph cost is what was chosen for it.
#[test]
fn megamorph_and_x() {
    let big = with(creature("Big", 3, 3), json!({"keywords": [{"megamorph": "{1}"}]}));
    let hydra = with(
        creature("Hydra", 0, 1),
        json!({
            "keywords": [{"morph": "{X}"}],
            "abilities": [trigger(json!({"turned_face_up": "this"}), json!([{"gain_life": {"amount": "x"}}]))],
        }),
    );
    let mut t = game(vec![big, hydra, rock()])
        .field(A, &rocks(8))
        .hand(A, &["Big", "Hydra"])
        .start();
    t.cast_by(A, "Big", "megamorph");
    t.resolve();
    take_special(&mut t);
    assert_eq!(t.pt("Big"), (4, 4));
    t.cast_by(A, "Hydra", "morph");
    t.resolve();
    let action = specials(&t)[0].clone();
    t.submit(action);
    assert_eq!(*t.kind(), DecisionKind::ChooseX);
    assert_eq!(t.options(), [Choice::Number(0), Choice::Number(1)]);
    t.submit(Choice::Number(1));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// Rule 708.9: everybody sees what it was when it leaves the battlefield. What
/// it does "when it dies" does not happen, for it had no such ability.
#[test]
fn a_morph_that_dies() {
    let martyr = with(
        creature("Martyr", 1, 1),
        json!({
            "keywords": [{"morph": "{9}"}],
            "abilities": [trigger(json!({"dies": "this"}), json!([{"gain_life": {"amount": 5}}]))],
        }),
    );
    let doom = instant("Doom", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![martyr, doom, rock()])
        .field(A, &rocks(3))
        .hand(A, &["Martyr"])
        .hand(B, &["Doom"])
        .start();
    t.cast_by(A, "Martyr", "morph");
    t.resolve();
    let id = hidden(&t);
    t.cast_and_resolve(B, "Doom", &[Target::Object(id)]);
    assert!(t.in_graveyard(A, "Martyr"));
    assert_eq!(t.life(A), 20);
    let real = t.game.db().find("Martyr");
    let shown = |e: &Event| matches!(e, Event::Moved { old, card, .. } if *old == id && *card == real);
    assert!(t.log.iter().any(shown));
}

/// Rule 702.37c: costs and permissions look at the 2/2, not at the card.
#[test]
fn the_cost_of_a_face_down_spell() {
    let ghoul = with(
        creature("Ghoul", 5, 5),
        json!({"cost": "{4}{B}", "keywords": ["flash", {"morph": "{B}"}]}),
    );
    let less = |name: &str, spells: Json| {
        let cheaper = json!({"change_cost": {"spells": spells, "by": -1}});
        card(name, json!({"types": ["artifact"], "abilities": [cheaper]}))
    };
    let t = game(vec![
        ghoul,
        less("Totem", json!({"type": "creature"})),
        less("Skull", json!({"color": "B"})),
        rock(),
    ])
    .field(A, &["Totem", "Skull", "Rock", "Rock"])
    .hand(A, &["Ghoul"])
    .start();
    let view = t.game.view(A);
    assert_eq!(view.casting.len(), 1);
    assert_eq!(view.casting[0].mana.to_string(), "{2}");
    let mut t = t;
    t.to(Step::End);
    assert!(t.ways("Ghoul").is_empty(), "face down it has no flash");
}

/// Rule 702.168a: a card with disguise has ward {2} while it is face down.
#[test]
fn disguise() {
    let spy = with(creature("Spy", 1, 1), json!({"keywords": [{"disguise": "{1}"}]}));
    let bolt = instant(
        "Bolt",
        &[a_creature()],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    );
    let mut t = game(vec![spy, bolt, rock()])
        .field(A, &rocks(4))
        .hand(A, &["Spy"])
        .hand(B, &["Bolt"])
        .start();
    t.cast_by(A, "Spy", "disguise");
    t.resolve();
    let id = hidden(&t);
    t.cast_and_resolve(B, "Bolt", &[Target::Object(id)]);
    assert!(t.in_graveyard(B, "Bolt") && t.game.object(id).is_some());
    t.give_priority(A);
    take_special(&mut t);
    assert_eq!(t.pt("Spy"), (1, 1));
    assert!(t.now("Spy").abilities.is_empty(), "the ward is gone");
}

fn manifest(name: &str, cloak: bool) -> Json {
    let what = json!({"top_cards": {"who": "you", "count": 1}});
    instant(name, &[], json!([{"manifest": {"what": what, "cloak": cloak}}]))
}

/// Rules 701.40b, 701.40c: a manifested creature card can be turned up for its
/// mana cost, or its morph cost.
#[test]
fn manifesting_creatures() {
    let bear = with(creature("Bear", 3, 3), json!({"cost": "{1}"}));
    let mut t = game(vec![bear, moth(), manifest("Show", false), rock()])
        .field(A, &rocks(2))
        .hand(A, &["Show", "Show"])
        .on_top(A, &["Bear", "Moth"])
        .start();
    t.cast_and_resolve(A, "Show", &[]);
    let private = |e: &Event| matches!(e, Event::Moved { from: Zone::Library, card, .. } if card.unwrap().is_hidden());
    assert!(t.log.iter().any(private));
    take_special(&mut t);
    assert_eq!(t.pt("Bear"), (3, 3));
    t.cast_and_resolve(A, "Show", &[]);
    // Its mana cost is too much, so there is one option.
    take_special(&mut t);
    assert_eq!(t.pt("Moth"), (4, 4));
}

/// Rules 701.40g, 708.10: other cards stay face down. An instant is only shown
/// when something would turn it up.
#[test]
fn manifesting_other_cards() {
    let ring = with(card("Ring", json!({"types": ["artifact"]})), json!({"cost": "{1}"}));
    let zap = instant("Zap", &[], json!([{"draw": {"count": 1}}]));
    let turn = instant("Turn", &[a_creature()], json!([{"turn_face_up": {"target": 0}}]));
    let mut t = game(vec![ring, zap, turn, manifest("Show", true), rock()])
        .field(A, &rocks(2))
        .hand(A, &["Show", "Show", "Turn", "Turn"])
        .on_top(A, &["Zap", "Ring"])
        .start();
    t.cast_and_resolve(A, "Show", &[]);
    assert!(specials(&t).is_empty());
    let id = hidden(&t);
    let ward = |c: &Characteristics| c.keywords.iter().any(|k| matches!(k, Keyword::Ward(_)));
    assert!(ward(t.game.characteristics(id).unwrap()), "cloaked");
    t.cast_and_resolve(A, "Turn", &[Target::Object(id)]);
    assert!(t.game.object(id).unwrap().face_down.is_some());
    let shown = |e: &Event| matches!(e, Event::Revealed { object, .. } if *object == id);
    assert!(t.log.iter().any(shown));
    t.cast_and_resolve(A, "Show", &[]);
    assert!(specials(&t).is_empty());
    let other = *t.game.battlefield().last().unwrap();
    t.cast_and_resolve(A, "Turn", &[Target::Object(other)]);
    assert_eq!(t.on_field("Ring"), other);
}

/// Rule 701.62a: manifest dread looks at two cards, and one of them goes to
/// the graveyard.
#[test]
fn manifest_dread() {
    let dread = instant("Dread", &[], json!(["manifest_dread"]));
    let mut t = game(vec![creature("Bear", 2, 2), creature("Boar", 3, 3), dread])
        .hand(A, &["Dread"])
        .on_top(A, &["Bear", "Boar"])
        .start();
    t.cast(A, "Dread", &[]);
    t.resolve();
    assert_eq!(*t.kind(), DecisionKind::ChooseToManifest);
    assert_eq!(t.game.view(A).looking_at.len(), 2);
    assert!(t.game.view(B).looking_at.is_empty());
    let boar = t.options()[1].clone();
    t.submit(boar);
    assert!(t.in_graveyard(A, "Bear"));
    assert_eq!(seen_by(&t, A, hidden(&t)).secret, t.game.db().find("Boar"));
}

/// Rule 708.11: "as it is turned face up" happens before anyone can respond.
#[test]
fn as_it_is_turned_up() {
    let grown = with(
        creature("Grown", 0, 0),
        json!({
            "keywords": [{"morph": "{0}"}],
            "abilities": [{"as_turned_face_up": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": 5}}]}],
        }),
    );
    let mut t = game(vec![grown, rock()])
        .field(A, &rocks(3))
        .hand(A, &["Grown"])
        .start();
    t.cast_by(A, "Grown", "morph");
    t.resolve();
    take_special(&mut t);
    assert_eq!(t.pt("Grown"), (5, 5));
}

/// Rule 708.2: a face-up creature that is turned face down is a 2/2 as well.
/// Counters and effects stay (rule 708.4).
#[test]
fn turning_a_creature_down() {
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mask = instant("Mask", &[a_creature()], json!([{"turn_face_down": {"target": 0}}]));
    let mut t = game(vec![moth(), grow, mask, rock()])
        .field(A, &["Moth", "Rock"])
        .hand(A, &["Grow", "Mask"])
        .start();
    let id = t.on_field("Moth");
    t.cast_and_resolve(A, "Grow", &[Target::Object(id)]);
    t.cast_and_resolve(A, "Mask", &[Target::Object(id)]);
    let c = t.game.characteristics(id).unwrap();
    assert_eq!((c.pow(), c.tough()), (3, 3));
    assert!(!c.has(&Keyword::Flying));
    take_special(&mut t);
    assert_eq!(t.pt("Moth"), (5, 5));
}

/// Rules 707.2b, 708.10: a copy of a face-down creature is a face-up 2/2
/// without a name. A face-down creature that becomes a copy still looks the
/// same until it is turned up.
#[test]
fn copies_and_face_down_creatures() {
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let turn = instant(
        "Shift",
        &[a_creature(), a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}}}]),
    );
    let mut t = game(vec![moth(), creature("Bear", 3, 3), twin, turn, rock()])
        .field(A, &["Bear", "Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Moth", "Twin", "Shift"])
        .start();
    t.cast_by(A, "Moth", "morph");
    t.resolve();
    let id = hidden(&t);
    t.cast_and_resolve(A, "Twin", &[Target::Object(id)]);
    let copy = *t.game.battlefield().last().unwrap();
    let o = t.game.object(copy).unwrap();
    assert!(o.token && o.face_down.is_none());
    let c = t.game.characteristics(copy).unwrap();
    assert_eq!((c.pow(), c.tough(), &*c.name), (2, 2, ""));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Shift", &[Target::Object(id), bear]);
    assert_eq!(t.game.characteristics(id).unwrap().pow(), 2);
    assert!(specials(&t).is_empty(), "a Bear has no morph cost");
}

/// Rules 708.2, 707.2b: what an effect says about a creature that it turns
/// face down is true for its copies as well, and ends when it is turned up.
#[test]
fn copies_of_what_an_effect_turned_face_down() {
    let horror = json!([{"turn_face_down_as": {"what": {"target": 0}, "looks": [{"set_creature_types": ["Horror"]}]}}]);
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let up = instant("Up", &[a_creature()], json!([{"turn_face_up": {"target": 0}}]));
    let mut t = game(vec![
        creature("Bear", 3, 3),
        instant("Plant", &[a_creature()], horror),
        twin,
        up,
    ])
    .field(A, &["Bear"])
    .hand(A, &["Plant", "Twin", "Up"])
    .start();
    let bear = t.on_field("Bear");
    t.cast_and_resolve(A, "Plant", &[Target::Object(bear)]);
    t.cast_and_resolve(A, "Twin", &[Target::Object(bear)]);
    let copy = *t.game.battlefield().last().unwrap();
    for id in [bear, copy] {
        let c = t.game.characteristics(id).unwrap();
        assert_eq!((c.pow(), c.tough(), &*c.name), (2, 2, ""));
        assert!(c.subtypes.contains("Horror"));
    }
    t.cast_and_resolve(A, "Up", &[Target::Object(bear)]);
    let c = t.game.characteristics(bear).unwrap();
    assert_eq!((c.pow(), &*c.name), (3, "Bear"));
    assert!(!c.subtypes.contains("Horror"));
}

/// Rules 707.10c, 708.2: a face-down spell that comes back as a copy of itself
/// is face up, and still a 2/2 without a name.
#[test]
fn a_copy_of_the_face_down_spell_it_was() {
    let delay = json!([{"exile_spell": {"what": {"target": 0}}}, {"resume_spell": "last"}]);
    let mut t = game(vec![
        moth(),
        rock(),
        instant("Delay", &[json!({"spell": "any"})], delay),
    ])
    .field(A, &rocks(4))
    .hand(A, &["Moth", "Delay"])
    .start();
    t.cast_by(A, "Moth", "morph");
    let spell = t.game.stack()[0].id;
    t.cast(A, "Delay", &[Target::Object(spell)]);
    t.resolve_all();
    let id = *t.game.battlefield().last().unwrap();
    let c = t.game.characteristics(id).unwrap();
    assert_eq!((c.pow(), c.tough(), &*c.name), (2, 2, ""));
    assert!(t.game.object(id).unwrap().face_down.is_none());
    assert!(specials(&t).is_empty());
}

/// Rule 702.143: a foretold card is exiled face down for {2}. On a later turn
/// it can be cast for its foretell cost.
#[test]
fn foretelling() {
    let omen = with(
        instant("Omen", &[], json!([{"draw": {"count": 2}}])),
        json!({"cost": "{9}", "keywords": [{"foretell": "{1}"}]}),
    );
    let mut t = game(vec![omen, rock()]).field(A, &rocks(3)).hand(A, &["Omen"]).start();
    take_special(&mut t);
    let id = t.game.exile()[0];
    let (mine, theirs) = (seen_by(&t, A, id), seen_by(&t, B, id));
    assert_eq!(mine.secret, t.game.db().find("Omen"));
    assert_eq!((theirs.secret, &*theirs.now.name), (None, ""));
    let silent = |e: &Event| {
        matches!(
            e,
            Event::Moved {
                to: Zone::Exile,
                card: None,
                ..
            }
        )
    };
    assert!(t.log.iter().any(silent));
    assert!(t.game.view(A).casting.is_empty(), "not this turn");
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    let view = t.game.view(A);
    let way = &view.casting[0];
    assert_eq!((&*way.by, way.mana.to_string()), ("foretell", "{1}".to_string()));
    t.cast_by(A, "Omen", "foretell");
    assert_eq!(t.game.name(t.game.stack()[0].id), "Omen");
    let cards = t.hand_size(A);
    t.resolve();
    assert_eq!(t.hand_size(A), cards + 2);
}

/// Rule 702.170: a plotted card is exiled face up. It is free on a later turn,
/// but only when a sorcery could be cast.
#[test]
fn plotting() {
    let scheme = with(
        creature("Scheme", 3, 3),
        json!({"cost": "{9}", "keywords": ["flash", {"plot": "{1}"}]}),
    );
    let mut t = game(vec![scheme, rock()])
        .field(A, &rocks(1))
        .hand(A, &["Scheme"])
        .start();
    take_special(&mut t);
    assert!(t.in_exile("Scheme"));
    assert!(t.game.view(A).casting.is_empty(), "not this turn");
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(t.game.view(A).casting.is_empty(), "not at instant speed");
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_by(A, "Scheme", "plot");
    t.resolve();
    assert!(t.lives("Scheme"));
}

/// Bots guess what the other player's face-down cards are.
#[test]
fn guessing_face_down_cards() {
    let mut cards = vec![moth(), rock()];
    let names: Vec<String> = (0..20).map(|i| format!("Card {i}")).collect();
    cards.extend(names.iter().map(|n| creature(n, 1, 1)));
    let mut t = game(cards)
        .field(A, &rocks(3))
        .hand(A, &["Moth"])
        .on_top(A, &names.iter().map(|n| &**n).collect::<Vec<_>>())
        .start();
    t.cast_by(A, "Moth", "morph");
    t.resolve();
    let id = hidden(&t);
    let real = t.game.object(id).unwrap().card;
    let guess = |viewer, seed| t.game.guess_hidden(viewer, seed).object(id).unwrap().card;
    assert!((0..5).all(|seed| guess(A, seed) == real));
    assert!((0..5).any(|seed| guess(B, seed) != real));
}
