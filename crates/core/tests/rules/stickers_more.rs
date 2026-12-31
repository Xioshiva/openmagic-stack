//! Stickers (rule 123) with copies, face-down and merged permanents, commanders, other
//! names and sizes, thieves and controlled players.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const SHEET: &str = "Loud Purple Goose";

/// Three words, one art sticker, flying for three tickets and two sizes.
fn sheet() -> Json {
    json!({"name": SHEET, "token": true, "stickers": {"names": ["Loud", "Purple", "Goose"], "art": 1,
        "abilities": [{"cost": 3, "text": "flying", "gives": [{"add_keyword": "flying"}]}],
        "sizes": [{"cost": 2, "power": 1, "toughness": 4}, {"cost": 5, "power": 8, "toughness": 6}]}})
}
/// An instant that does this to any permanent.
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn change(name: &str, gives: Json) -> Json {
    does(
        name,
        json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": "forever"}}]),
    )
}
fn get(tickets: u32) -> Json {
    json!({"get_counters": {"kind": "ticket", "count": tickets}})
}
/// Both players hold "Go", which gives ten tickets and puts a sticker on something, and
/// some other instants. Only A has a sheet.
fn table(cards: Vec<Json>) -> Setup {
    let more = vec![
        sheet(),
        creature("Gray Bear", 2, 2),
        creature("Ox", 3, 3),
        does("Go", json!([get(10), {"put_sticker": {"on": {"target": 0}}}])),
        does("Kill", json!([{"destroy": {"target": 0}}])),
        does("Lift", json!([{"return_to_hand": {"target": 0}}])),
        does(
            "Blink",
            json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
        ),
        change("Take", json!(["gain_control"])),
        instant(
            "Raise",
            &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
            json!([{"put_onto_battlefield": {"what": {"target": 0}, "yours": true}}]),
        ),
    ];
    let hand = ["Go", "Go", "Go", "Go", "Kill", "Kill", "Lift", "Blink", "Take", "Raise"];
    let mut s = game([more, cards].concat()).hand(A, &hand).hand(B, &hand);
    s.seat(A).stickers = vec![SHEET.into()];
    s
}
fn stickers(t: &Table) -> Vec<String> {
    let text = |c: &Choice| match c {
        Choice::Sticker(s) => Some(s.text.clone()),
        _ => None,
    };
    t.options().iter().filter_map(text).collect()
}
fn take(t: &mut Table, text: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Sticker(s) if s.text == text);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {text} in {:?}", t.options())));
}
/// Casts "Go", and takes this sticker and this name.
fn stick(t: &mut Table, on: Target, text: &str, name: &str) {
    t.cast_and_resolve(A, "Go", &[on]);
    take(t, text);
    if !name.is_empty() && !t.has_priority() {
        t.submit(Choice::Word(name.into()));
    }
    assert!(t.has_priority(), "{}", t.asked());
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}
fn flies(t: &Table, name: &str) -> bool {
    t.now(name).has(&Keyword::Flying)
}
fn tickets(t: &Table, p: PlayerId) -> u32 {
    t.game.player(p).counters.get("ticket").copied().unwrap_or(0)
}

/// Rule 123.6c: the word keeps its place after the third word when the creature becomes a
/// copy of something, and goes to the end if there are fewer words.
#[test]
fn a_copy_with_another_word() {
    let copy = instant(
        "Copy",
        &[a_creature(), a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "forever"}}]),
    );
    let names = ["It That Hums", "Rider of the Dawn"];
    let mut t = table(vec![copy, creature(names[0], 1, 1), creature(names[1], 4, 4)])
        .field(A, &["Ox", names[0], names[1]])
        .hand(A, &["Go", "Copy", "Copy"])
        .start();
    let it = t.on_field(names[0]);
    stick(&mut t, at(it), "Loud", "It That Hums Loud");
    for (of, now) in [(names[1], "Rider of the Loud Dawn"), ("Ox", "Ox Loud")] {
        let of = t.target(of);
        t.cast_and_resolve(A, "Copy", &[at(it), of]);
        assert_eq!(t.game.name(it), now);
        assert_eq!(t.on_field(now), it);
    }
}

/// Rule 123.6c: the other half of a card has the word too, at its end if it is shorter, and
/// back in exile it is where it was.
#[test]
fn a_word_on_an_adventure() {
    let fae = with(
        creature("Fae of Dreams", 1, 4),
        json!({"layout": "adventure", "faces": [{"name": "Given", "cost": "{0}", "types": ["instant"],
            "subtypes": ["Adventure"], "spell": {"effects": [{"gain_life": {"amount": 5}}]}}]}),
    );
    let again = card(
        "Again",
        json!({"types": ["enchantment"], "abilities": [
        {"rules_for": {"who": "you", "rules": [{"may_play": {"from": "graveyard"}}]}}]}),
    );
    let mut t = table(vec![fae, again]).field(A, &["Fae of Dreams", "Again"]).start();
    let it = t.target("Fae of Dreams");
    stick(&mut t, it, "Loud", "Fae of Loud Dreams");
    t.cast_and_resolve(B, "Kill", &[it]);
    assert!(t.in_graveyard(A, "Fae of Loud Dreams"));
    t.give_priority(A);
    let way = t.ways("Fae of Loud Dreams").into_iter().find(|w| w.0 == "Given");
    t.cast_by(A, "Given", &way.unwrap().1);
    let spell = t.game.stack()[0].id;
    assert_eq!(t.game.name(spell), "Given Loud");
    t.resolve();
    assert_eq!(t.life(A), 25);
    assert!(t.in_exile("Fae of Loud Dreams"));
}

/// Rule 123.6c: a name that is set later takes the word away, and a word that is put there
/// after that is added to the new name.
#[test]
#[ignore = "engine: names from other effects are set before all stickers"]
fn another_name_for_it() {
    let rename = change("Rename", json!([{"set_name": "Husk"}]));
    let mut t = table(vec![rename])
        .field(A, &["Ox"])
        .hand(A, &["Go", "Go", "Rename"])
        .start();
    let it = t.on_field("Ox");
    stick(&mut t, at(it), "Loud", "Loud Ox");
    t.cast_and_resolve(A, "Rename", &[at(it)]);
    assert_eq!(t.game.name(it), "Husk");
    stick(&mut t, at(it), "Goose", "Goose Husk");
    assert_eq!(t.game.name(it), "Goose Husk");
}

/// Rule 613.7k: when the permanent gets a new timestamp its stickers get newer ones, so they
/// count for more than what came before.
#[test]
#[ignore = "engine: stickers keep their old timestamps"]
fn newer_than_before() {
    let wall = with(
        creature("Shy Wall", 0, 5),
        json!({"layout": "transform", "faces": [
            {"name": "Bold Wall", "cost": null, "colors": [], "types": ["creature"], "power": 5, "toughness": 5}]}),
    );
    let flat = card(
        "Flat",
        json!({"types": ["enchantment"], "abilities": [
        {"static": {"affects": {"type": "creature"}, "gives": [{"set_pt": [1, 1]}, {"remove_keyword": "flying"}]}}]}),
    );
    let turn = does("Turn", json!([{"transform": {"target": 0}}]));
    let mut t = table(vec![wall, flat, turn])
        .field(A, &["Shy Wall", "Ox"])
        .hand(A, &["Go", "Go", "Blink", "Flat", "Turn"])
        .start();
    let (it, ox) = (t.target("Shy Wall"), t.target("Ox"));
    stick(&mut t, it, "8/6", "");
    stick(&mut t, ox, "1/4", "");
    t.cast_and_resolve(A, "Flat", &[]);
    assert_eq!((t.pt("Shy Wall"), t.pt("Ox")), ((1, 1), (1, 1)));
    // Turning it over (613.7g) and entering the battlefield (613.7d).
    t.cast_and_resolve(A, "Turn", &[it]);
    t.cast_and_resolve(A, "Blink", &[ox]);
    assert_eq!((t.pt("Bold Wall"), t.pt("Ox")), ((8, 6), (1, 4)));
}

/// Rule 123.5b: the stickers of both are on the merged permanent. Rule 123.5c: when it falls
/// apart, its owner says which of the cards keeps them.
#[test]
#[ignore = "engine: the first card keeps them, and nobody is asked"]
fn merged_and_apart() {
    let beast = with(
        creature("Beast", 5, 5),
        json!({"subtypes": ["Beast"], "cost": "{4}", "keywords": [{"mutate": "{0}"}]}),
    );
    let on_spell = instant(
        "Mark",
        &[json!({"spell": "any"})],
        json!([get(3), {"put_sticker": {"on": {"target": 0}, "kinds": ["ability"]}}]),
    );
    for keeps in ["Beast", "Ox"] {
        let mut t = table(vec![beast.clone(), on_spell.clone()])
            .field(A, &["Ox"])
            .hand(A, &["Go", "Beast", "Mark", "Kill"])
            .start();
        let ox = t.target("Ox");
        stick(&mut t, ox, "Loud", "Loud Ox");
        t.cast_by_at(A, "Beast", "mutate", &[ox]);
        let spell = t.game.stack()[0].id;
        t.cast(A, "Mark", &[at(spell)]);
        t.resolve();
        take(&mut t, "flying");
        t.until(|t| t.asked() == "merge_on_top");
        t.yes();
        assert_eq!(t.pt("Loud Beast"), (5, 5));
        assert!(flies(&t, "Loud Beast"));
        t.cast_and_resolve(A, "Kill", &[ox]);
        assert!(!t.has_priority(), "nobody was asked");
        assert_eq!(t.player_to_act(), A);
        let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id).contains(keeps));
        let c = t.options().iter().find(is).unwrap().clone();
        t.submit(c);
        t.whatever();
        for name in ["Beast", "Ox"] {
            let name = if name == keeps {
                format!("Loud {name}")
            } else {
                name.into()
            };
            assert!(t.in_graveyard(A, &name), "{name}");
        }
    }
}

/// Rule 123.5a: the stickers of two cards that meld are on the melded permanent.
#[test]
fn two_halves_with_stickers() {
    let mine = json!({"all": [{"type": "creature"}, {"named": "Loud Left"}, {"controller": "you"}]});
    let meld = json!([
        {"pick": {"from": {"each": mine}}},
        {"exile": {"together": ["this", "last"]}},
        {"meld": {"what": "last", "into": "Whole Thing"}}
    ]);
    let ability = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": meld}}});
    let whole = json!({"token": true, "layout": "melded", "melds": ["Left", "Right"], "cost": null, "mana_value": 7});
    let halves = vec![
        creature("Left", 1, 1),
        with(creature("Right", 2, 2), json!({"abilities": [ability]})),
        with(creature("Whole Thing", 9, 9), whole),
    ];
    let mut t = table(halves).field(A, &["Left", "Right"]).start();
    let (left, right) = (t.target("Left"), t.target("Right"));
    stick(&mut t, left, "Loud", "Loud Left");
    stick(&mut t, right, "flying", "");
    t.activate(A, "Right", &[]);
    t.resolve_all();
    assert!(flies(&t, "Loud Whole Thing"));
    assert_eq!(t.pt("Loud Whole Thing"), (9, 9));
}

/// Rules 704.5j, 123.1: two legends with different names can stay, and a copy has the name
/// without the word.
#[test]
fn legends_with_other_names() {
    let queen = with(creature("Queen", 4, 4), json!({"supertypes": ["legendary"]}));
    let twin = does("Twin", json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = table(vec![queen, twin])
        .field(A, &["Queen"])
        .hand(A, &["Go", "Queen", "Twin"])
        .start();
    let first = t.target("Queen");
    stick(&mut t, first, "Loud", "Loud Queen");
    t.cast_and_resolve(A, "Queen", &[]);
    assert!(t.has_priority() && t.lives("Loud Queen") && t.lives("Queen"));
    t.cast_and_resolve(A, "Twin", &[first]);
    assert_eq!(t.asked(), "keep_legend");
    assert_eq!(t.options().len(), 2);
    t.whatever();
    assert!(t.lives("Loud Queen"));
}

/// Rule 123.6: cards in public zones have the new name too, so an effect that stops spells
/// with a name doesn't stop this one.
#[test]
#[ignore = "engine: what a card would be as a spell leaves out its stickers"]
fn a_spell_with_another_name() {
    let ban = card(
        "Ban",
        json!({"types": ["artifact"], "abilities": [{"as_enters": [{"choose": {"what": {"name": "any"}}}]},
            {"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"chosen": "name"}}}]}}]}),
    );
    let again = card(
        "Again",
        json!({"types": ["enchantment"], "abilities": [
        {"rules_for": {"who": "you", "rules": [{"may_play": {"from": "graveyard"}}]}}]}),
    );
    let mut t = table(vec![ban, again])
        .field(A, &["Ox", "Again"])
        .hand(A, &["Go", "Kill", "Ban", "Ox"])
        .start();
    let it = t.target("Ox");
    stick(&mut t, it, "Loud", "Loud Ox");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.cast(A, "Ban", &[]);
    t.resolve();
    t.submit(Choice::Word("Ox".into()));
    t.give_priority(A);
    assert!(!t.castable("Ox"));
    assert!(t.castable("Loud Ox"));
    let id = t
        .game
        .player(A)
        .graveyard
        .iter()
        .copied()
        .find(|c| t.game.name(*c) == "Loud Ox");
    t.submit(Choice::Cast(id.unwrap()));
    t.resolve_all();
    assert!(t.lives("Loud Ox"));
}

/// The same with its size: a creature that costs less if it is big.
#[test]
#[ignore = "engine: what a card would be as a spell leaves out its stickers"]
fn a_spell_of_another_size() {
    let big = json!({"all": [{"type": "creature"}, {"power_at_least": 5}]});
    let guide = card(
        "Guide",
        json!({"types": ["enchantment"], "abilities": [
            {"change_cost": {"spells": big, "by": -3}},
            {"rules_for": {"who": "you", "rules": [{"may_play": {"from": "graveyard"}}]}}]}),
    );
    let cub = with(creature("Cub", 1, 1), json!({"cost": "{3}"}));
    let mut t = table(vec![guide, cub])
        .field(A, &["Cub", "Guide"])
        .hand(A, &["Go", "Kill"])
        .start();
    let it = t.target("Cub");
    stick(&mut t, it, "8/6", "");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.give_priority(A);
    assert!(t.castable("Cub"));
    t.submit(Choice::Cast(t.game.player(A).graveyard[1]));
    t.resolve_all();
    assert_eq!(t.pt("Cub"), (8, 6));
}

/// Rules 123.5, 903.9: the command zone is public, so a commander takes its stickers there and
/// back, by way of the graveyard or instead of the hand.
#[test]
fn a_commander_with_stickers() {
    let queen = with(
        creature("Queen", 2, 2),
        json!({"supertypes": ["legendary"], "cost": "{4}"}),
    );
    for how in ["Kill", "Lift"] {
        let mut t = table(vec![queen.clone(), mana_rock("Rock", "{C}{C}{C}{C}{C}")])
            .commanders(A, &["Queen"])
            .field(A, &["Rock", "Rock", "Rock"])
            .hand(A, &["Go", "Go", how])
            .start();
        t.cast_commander(A, "Queen");
        t.resolve_all();
        let it = t.target("Queen");
        stick(&mut t, it, "Loud", "Loud Queen");
        stick(&mut t, it, "8/6", "");
        t.cast(A, how, &[it]);
        t.resolve();
        t.yes();
        assert!(t.in_command(A, "Loud Queen").is_some(), "{how}");
        t.cast_commander(A, "Loud Queen");
        t.resolve_all();
        assert_eq!(t.pt("Loud Queen"), (8, 6), "{how}");
    }
}

/// Rule 123.6b: something without a name gets the word as its name. Turned up the word is at
/// the beginning of the real one.
#[test]
fn face_down_with_stickers() {
    let mole = with(creature("Shy Mole", 2, 1), json!({"keywords": [{"morph": "{0}"}]}));
    let mut t = table(vec![mole, mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Go", "Go", "Go", "Shy Mole"])
        .start();
    t.cast_by(A, "Shy Mole", "morph");
    t.resolve_all();
    let is = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
    let it = *t.game.battlefield().iter().find(is).unwrap();
    stick(&mut t, at(it), "Loud", "Loud");
    stick(&mut t, at(it), "flying", "");
    assert_eq!(t.game.name(it), "Loud");
    let now = t.game.characteristics(it).unwrap();
    assert!(now.has(&Keyword::Flying) && now.power == Some(2));
    stick(&mut t, at(it), "8/6", "");
    let up = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::TurnFaceUp,
                ..
            }
        )
    };
    let up = t.options().iter().find(up).unwrap().clone();
    t.submit(up);
    assert_eq!(t.on_field("Loud Shy Mole"), it);
    assert_eq!(t.pt("Loud Shy Mole"), (8, 6));
    assert!(flies(&t, "Loud Shy Mole"));
}

/// Rules 123.3, 702.26d: a sticker on something phased out is still in use, and one on a
/// token that is gone isn't.
#[test]
fn which_stickers_are_free() {
    let fade = does("Fade", json!([{"phase_out": {"what": {"target": 0}}}]));
    let twin = does("Twin", json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = table(vec![fade, twin])
        .field(A, &["Ox", "Gray Bear"])
        .hand(A, &["Go", "Go", "Go", "Go", "Fade", "Twin", "Kill"])
        .start();
    let (ox, bear) = (t.target("Ox"), t.target("Gray Bear"));
    stick(&mut t, ox, "Loud", "Loud Ox");
    t.cast_and_resolve(A, "Fade", &[ox]);
    t.cast_and_resolve(A, "Twin", &[bear]);
    let both = t.all_on_field("Gray Bear");
    let token = at(*both.iter().find(|id| at(**id) != bear).unwrap());
    stick(&mut t, token, "Goose", "Goose Gray Bear");
    t.cast_and_resolve(A, "Go", &[bear]);
    assert_eq!(stickers(&t)[0], "Purple");
    t.submit(Choice::Done);
    t.cast_and_resolve(A, "Kill", &[token]);
    t.cast_and_resolve(A, "Go", &[bear]);
    assert_eq!(stickers(&t)[..2], ["Purple", "Goose"]);
    t.submit(Choice::Done);
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.lives("Loud Ox"));
}

/// Rules 123.3b, 123.5: a thief keeps what is on the creature, also when they take it from the
/// graveyard, and can't put their own stickers there.
#[test]
fn stolen_with_its_stickers() {
    let mut s = table(vec![]).field(A, &["Ox"]).field(B, &["Gray Bear"]);
    s.seat(B).stickers = vec![SHEET.into()];
    let mut t = s.start();
    let it = t.target("Ox");
    stick(&mut t, it, "Loud", "Loud Ox");
    stick(&mut t, it, "8/6", "");
    t.cast_and_resolve(B, "Take", &[it]);
    assert_eq!((t.now("Loud Ox").controller, t.pt("Loud Ox")), (B, (8, 6)));
    t.cast_and_resolve(B, "Go", &[it]);
    assert!(t.has_priority(), "{}", t.asked());
    t.cast_and_resolve(B, "Kill", &[it]);
    let dead = t
        .game
        .player(A)
        .graveyard
        .iter()
        .copied()
        .find(|c| t.game.name(*c) == "Loud Ox");
    t.cast_and_resolve(B, "Raise", &[at(dead.unwrap())]);
    assert_eq!((t.now("Loud Ox").controller, t.pt("Loud Ox")), (B, (8, 6)));
    // B's own sheet has the same words, and all of them are still there.
    let bear = t.target("Gray Bear");
    t.cast_and_resolve(B, "Go", &[bear]);
    assert_eq!(stickers(&t).len(), 7);
}

/// Rule 723.5: whoever controls a player chooses their stickers, and they pay with their own
/// tickets.
#[test]
fn stickers_of_a_controlled_player() {
    let mind = instant(
        "Mind",
        &[json!({"player": "any"})],
        json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]),
    );
    let mut s = table(vec![mind]).field(B, &["Ox"]).hand(A, &["Mind"]);
    s.seat(B).stickers = vec![SHEET.into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    let ox = t.target("Ox");
    t.cast_and_resolve(B, "Go", &[ox]);
    assert_eq!(
        (t.asked().as_str(), t.player_to_act(), t.asked_player()),
        ("choose_sticker", B, A)
    );
    take(&mut t, "8/6");
    assert_eq!((tickets(&t, A), tickets(&t, B)), (0, 5));
    assert_eq!(t.pt("Ox"), (8, 6));
}

/// Rules 613.7, 123.7a: whoever loses all abilities also loses those of older stickers, but
/// they are still on the stickers for others.
#[test]
fn abilities_that_are_lost() {
    let blank = change("Blank", json!(["lose_all_abilities"]));
    let heir = with(
        creature("Heir", 1, 1),
        json!({"abilities": [{"static": {"affects": "this", "gives": [
            {"add_sticker_abilities": {"each": {"all": [{"not": "this"}, {"type": "creature"}]}}}]}}]}),
    );
    let mut t = table(vec![blank, heir])
        .field(A, &["Ox", "Heir"])
        .hand(A, &["Go", "Blank"])
        .start();
    let ox = t.target("Ox");
    assert!(!flies(&t, "Heir"));
    stick(&mut t, ox, "flying", "");
    assert!(flies(&t, "Ox") && flies(&t, "Heir"));
    t.cast_and_resolve(A, "Blank", &[ox]);
    assert!(!flies(&t, "Ox") && flies(&t, "Heir"));
}

/// Rule 123.8: a Vehicle has the size of the sticker while it is a creature, and a creature
/// whose size is counted has it too.
#[test]
fn a_size_for_a_vehicle() {
    let cart = card(
        "Cart",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 3, "toughness": 3, "keywords": [{"crew": 1}]}),
    );
    let all = json!({"count": {"type": "creature"}});
    let crowd = with(
        creature("Crowd", 0, 0),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"define_pt": [all, all]}]}}]}),
    );
    let mut t = table(vec![cart, crowd]).field(A, &["Cart", "Crowd", "Ox"]).start();
    let (cart, crowd) = (t.target("Cart"), t.target("Crowd"));
    assert_eq!(t.pt("Crowd"), (2, 2));
    stick(&mut t, cart, "8/6", "");
    stick(&mut t, crowd, "1/4", "");
    assert_eq!(t.now("Cart").power, Some(3));
    assert_eq!(t.pt("Crowd"), (1, 4));
    t.activate(A, "Cart", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Cart"), (8, 6));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.now("Cart").power, Some(3));
}

/// Rules 702.33h, 707.10: a copy of the spell was kicked too, but nothing was paid for it, so
/// there is no ticket and no sticker.
#[test]
fn a_copied_kick() {
    let clown = with(
        creature("Clown", 1, 1),
        json!({"keywords": [{"sticker_kicker": "{0}"}], "abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": {"matches": ["this", {"paid": "kicker"}]},
             "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    let twice = instant(
        "Twice",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = table(vec![clown, twice]).hand(A, &["Clown", "Twice"]).start();
    let id = t.in_hand(A, "Clown");
    t.submit(Choice::Cast(id));
    while t.asked() != "choose_sticker" {
        let yes = t.options().contains(&Choice::Yes);
        let c = if yes { Choice::Yes } else { t.options()[0].clone() };
        t.submit(c);
    }
    assert_eq!(stickers(&t), ["Loud", "Purple", "Goose", ""]);
    take(&mut t, "Loud");
    t.submit(Choice::Word("Clown Loud".into()));
    let spell = t.game.stack()[0].id;
    assert_eq!(t.game.name(spell), "Clown Loud");
    t.cast_and_resolve(A, "Twice", &[at(spell)]);
    t.resolve_all();
    assert!(t.lives("Clown Loud") && t.lives("Clown"));
    assert_eq!((tickets(&t, A), t.life(A)), (1, 22));
}

/// Rule 123.3b with somebody else's card: they get the ticket, but there is nothing to put a
/// sticker on.
#[test]
fn a_kick_for_a_stolen_card() {
    let clown = with(
        creature("Clown", 1, 1),
        json!({"keywords": [{"sticker_kicker": "{0}"}]}),
    );
    let again = card(
        "Rob",
        json!({"types": ["enchantment"], "abilities": [
        {"rules_for": {"who": "you", "rules": [{"may_play": {"from": "graveyard", "anyones": true}}]}}]}),
    );
    let mut s = table(vec![clown, again]).field(A, &["Rob"]);
    s.seat(B).graveyard = vec!["Clown".into()];
    let mut t = s.start();
    let id = t.game.player(B).graveyard[0];
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        assert_ne!(t.asked(), "choose_sticker");
        let yes = t.options().contains(&Choice::Yes);
        let c = if yes { Choice::Yes } else { t.options()[0].clone() };
        t.submit(c);
    }
    assert_eq!(tickets(&t, A), 1);
    t.resolve_all();
    assert!(t.lives("Clown"));
}

/// Rule 800.4a: a player who leaves while choosing a sticker doesn't hold up the others.
#[test]
fn leaving_with_a_sheet() {
    let mut t = table(vec![]).players(3).field(A, &["Ox"]).start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Go", &[ox]);
    assert_eq!(t.asked(), "choose_sticker");
    t.leave(A);
    assert!(!t.lives("Ox"));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.game.active_player(), B);
}
