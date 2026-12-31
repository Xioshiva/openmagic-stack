//! Stickers: the sheets, what they cost, and what they change on permanents and
//! on cards elsewhere (rules 107.17, 123).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn sheet(name: &str, words: [&str; 3]) -> Json {
    json!({"name": name, "token": true, "stickers": {"names": words, "art": 3,
        "abilities": [
            {"cost": 3, "text": "flying", "gives": [{"add_keyword": "flying"}]},
            {"cost": 2, "text": "when it dies, draw a card", "gives": [{"add_ability":
                {"triggered": {"when": {"dies": "this"}, "do": {"effects": [{"draw": {}}]}}}}]}],
        "sizes": [{"cost": 2, "power": 1, "toughness": 4}, {"cost": 5, "power": 8, "toughness": 6}]}})
}
fn goose() -> Json {
    sheet("Loud Purple Goose", ["Loud", "Purple", "Goose"])
}
/// "You get that many tickets, then you may put a sticker on ..."
fn stick(name: &str, tickets: u32, on: Json, more: Json) -> Json {
    let mut put = json!({ "on": on });
    put.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let get = json!({"get_counters": {"kind": "ticket", "count": tickets}});
    instant(name, &[], json!([get, {"put_sticker": put}]))
}
fn mine() -> Json {
    json!({"each": {"all": [{"not": {"type": "land"}}, {"owner": "you"}]}})
}
fn table(cards: Vec<Json>) -> Setup {
    let mut all = vec![goose(), creature("Gray Bear", 2, 2), creature("Ox", 3, 3)];
    all.extend(cards);
    let mut s = game(all);
    s.seat(A).stickers = vec!["Loud Purple Goose".into()];
    s
}
fn stickers(t: &Table) -> Vec<String> {
    let text = |c: &Choice| match c {
        Choice::Sticker(s) => Some(match s.kind {
            StickerKind::Art => format!("art {}", s.number),
            _ => s.text.clone(),
        }),
        Choice::Done => None,
        c => panic!("{c:?}"),
    };
    t.options().iter().filter_map(text).collect()
}
fn use_sticker(t: &mut Table, text: &str) {
    assert_eq!(t.asked(), "choose_sticker");
    let at = stickers(t).iter().position(|s| s == text);
    let c = t.options()[at.unwrap_or_else(|| panic!("no {text} in {:?}", stickers(t)))].clone();
    t.submit(c);
}
fn words(t: &Table) -> Vec<String> {
    let word = |c: &Choice| match c {
        Choice::Word(w) => w.clone(),
        c => panic!("{c:?}"),
    };
    t.options().iter().map(word).collect()
}
fn object(t: &mut Table, name: &str) {
    assert_eq!(t.asked(), "stick_on");
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).unwrap().clone();
    t.submit(c);
}
fn tickets(t: &Table) -> u32 {
    t.game.player(A).counters.get("ticket").copied().unwrap_or(0)
}

/// Rules 123.6b and 123.6c: the word goes to the beginning or after any of the words, and
/// later words count from the name as it is then.
#[test]
fn words_in_a_name() {
    let go = stick("Go", 0, mine(), json!({"kinds": ["name"]}));
    let mut t = table(vec![go])
        .field(A, &["Gray Bear"])
        .hand(A, &["Go", "Go", "Go", "Go"])
        .start();
    t.cast_and_resolve(A, "Go", &[]);
    assert_eq!(stickers(&t), ["Loud", "Purple", "Goose"]);
    use_sticker(&mut t, "Goose");
    assert_eq!(words(&t), ["Goose Gray Bear", "Gray Goose Bear", "Gray Bear Goose"]);
    t.submit(Choice::Word("Gray Goose Bear".into()));
    assert!(t.lives("Gray Goose Bear"));
    t.cast_and_resolve(A, "Go", &[]);
    assert_eq!(stickers(&t), ["Loud", "Purple"]);
    use_sticker(&mut t, "Loud");
    t.submit(Choice::Word("Gray Goose Loud Bear".into()));
    // It can also be nothing.
    t.cast_and_resolve(A, "Go", &[]);
    t.submit(Choice::Done);
    t.cast_and_resolve(A, "Go", &[]);
    use_sticker(&mut t, "Purple");
    t.submit(Choice::Word("Purple Gray Goose Loud Bear".into()));
    assert!(t.lives("Purple Gray Goose Loud Bear"));
}

/// Rule 123.6a: a line to write on is no word, and the first word goes on it.
#[test]
fn words_on_a_line() {
    let go = stick("Go", 0, mine(), json!({"kinds": ["name"], "up_to": 2}));
    for (name, first, one, two) in [
        ("_____ Elf", 0, vec!["Loud Elf", "_____ Elf Loud"], "Loud Purple Elf"),
        (
            "_____ _____ Elf",
            0,
            vec!["Loud _____ Elf", "_____ _____ Elf Loud"],
            "Loud Purple Elf",
        ),
        (
            "Make a _____ Elf",
            2,
            vec![
                "Loud Make a _____ Elf",
                "Make Loud a _____ Elf",
                "Make a Loud Elf",
                "Make a _____ Elf Loud",
            ],
            "Make a Loud Purple Elf",
        ),
        (
            "_____-o-elf",
            0,
            vec!["Loud-o-elf", "_____-o-elf Loud"],
            "Loud-o-elf Purple",
        ),
    ] {
        let mut t = table(vec![go.clone(), creature(name, 1, 1)])
            .field(A, &[name])
            .hand(A, &["Go"])
            .start();
        t.cast_and_resolve(A, "Go", &[]);
        use_sticker(&mut t, "Loud");
        assert_eq!(words(&t), one);
        t.submit(Choice::Word(one[first].into()));
        use_sticker(&mut t, "Purple");
        t.submit(Choice::Word(two.into()));
        assert!(t.lives(two));
    }
}

/// Rules 107.17a and 123.3c: tickets pay for abilities and sizes.
#[test]
fn tickets_pay_for_stickers() {
    let go = |name: &str, n| stick(name, n, mine(), json!({}));
    let mut t = table(vec![go("One", 1), go("Two", 2), go("Nine", 9)])
        .field(A, &["Ox", "Gray Bear"])
        .hand(A, &["One", "Two", "Nine"])
        .start();
    let free = ["Loud", "Purple", "Goose", "art 3", "art 4", "art 5"];
    t.cast_and_resolve(A, "One", &[]);
    assert_eq!(stickers(&t), free);
    t.submit(Choice::Done);
    assert_eq!(tickets(&t), 1);
    // Three tickets now.
    t.cast_and_resolve(A, "Two", &[]);
    assert_eq!(stickers(&t)[6..], ["flying", "when it dies, draw a card", "1/4"]);
    use_sticker(&mut t, "flying");
    object(&mut t, "Ox");
    assert!(t.now("Ox").has(&Keyword::Flying));
    assert_eq!(tickets(&t), 0);
    t.cast_and_resolve(A, "Nine", &[]);
    assert_eq!(stickers(&t)[6..], ["when it dies, draw a card", "1/4", "8/6"]);
    use_sticker(&mut t, "8/6");
    object(&mut t, "Ox");
    assert_eq!((t.pt("Ox"), tickets(&t)), ((8, 6), 4));
    let view = t.game.view(B);
    let ox = view.battlefield.iter().find(|c| c.now.name == "Ox").unwrap();
    assert_eq!(
        ox.stickers.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
        ["flying", "8/6"]
    );
    assert_eq!(view.players[0].stickers.len(), 8);
}

/// Rules 123.8, 613.4b, 613.7: the newest size counts, under counters and other changes, and
/// only while it is a creature.
#[test]
fn sizes() {
    let go = stick("Go", 9, mine(), json!({"kinds": ["power_and_toughness"]}));
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let wake = instant(
        "Wake",
        &[],
        json!([{"modify": {"what": {"each": {"type": "artifact"}},
        "gives": [{"add_type": "creature"}, {"set_pt": [0, 1]}]}}]),
    );
    let cup = card("Cup", json!({"types": ["artifact"]}));
    let mut t = table(vec![go, grow, wake, cup])
        .field(A, &["Ox", "Cup"])
        .hand(A, &["Go", "Go", "Go", "Grow", "Wake"])
        .start();
    t.cast_and_resolve(A, "Go", &[]);
    use_sticker(&mut t, "8/6");
    object(&mut t, "Ox");
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Grow", &[ox]);
    assert_eq!(t.pt("Ox"), (9, 7));
    t.cast_and_resolve(A, "Go", &[]);
    use_sticker(&mut t, "1/4");
    object(&mut t, "Cup");
    assert_eq!(t.now("Cup").power, None);
    // The effect is newer than the sticker.
    t.cast_and_resolve(A, "Wake", &[]);
    assert_eq!(t.pt("Cup"), (0, 1));
}

/// Rule 123.5: stickers stay on a card in public zones and come off elsewhere. Then they
/// can be used again.
#[test]
fn stickers_stay_on_a_card() {
    let go = stick("Go", 9, mine(), json!({"up_to": 3}));
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let raise = instant(
        "Raise",
        &[],
        json!([{"put_onto_battlefield": {"what":
        {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"all": [
            {"named": "Loud Ox"}, {"power_at_least": 8}, {"keyword": "flying"}]}}}}}]),
    );
    let lift = instant("Lift", &[a_creature()], json!([{"return_to_hand": {"target": 0}}]));
    let mut t = table(vec![go, kill, raise, lift])
        .field(A, &["Ox"])
        .hand(A, &["Go", "Go", "Kill", "Raise", "Lift", "Gray Bear"])
        .start();
    t.cast_and_resolve(A, "Go", &[]);
    use_sticker(&mut t, "Loud");
    t.submit(Choice::Word("Loud Ox".into()));
    use_sticker(&mut t, "8/6");
    use_sticker(&mut t, "flying");
    let ox = t.target("Loud Ox");
    t.cast_and_resolve(A, "Kill", &[ox]);
    assert!(t.in_graveyard(A, "Loud Ox"));
    // The card has the name, size and ability there too, and still when it returns.
    t.cast_and_resolve(A, "Raise", &[]);
    assert_eq!(t.pt("Loud Ox"), (8, 6));
    assert!(t.now("Loud Ox").has(&Keyword::Flying));
    let ox = t.target("Loud Ox");
    t.cast_and_resolve(A, "Lift", &[ox]);
    t.in_hand(A, "Ox");
    t.cast_and_resolve(A, "Gray Bear", &[]);
    t.cast_and_resolve(A, "Go", &[]);
    // All of the sheet: three names, three times art, two abilities and two sizes.
    assert_eq!(stickers(&t).len(), 10, "{:?}", stickers(&t));
}

/// Rule 123.3b: only on what the player owns, whoever controls it. Its controller says
/// where the word goes (rule 123.6b).
#[test]
fn on_their_own_things() {
    let go = stick(
        "Go",
        0,
        json!({"each": {"type": "creature"}}),
        json!({"kinds": ["name"]}),
    );
    let steal = |name: &str, effect: Json| instant(name, &[a_creature()], json!([effect]));
    let take = steal(
        "Take",
        json!({"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}),
    );
    let mut t = table(vec![go, take])
        .field(A, &["Gray Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Go", "Take"])
        .hand(B, &["Take"])
        .start();
    let (bear, ox) = (t.target("Gray Bear"), t.target("Ox"));
    t.cast_and_resolve(A, "Take", &[ox]);
    t.cast_and_resolve(B, "Take", &[bear]);
    t.cast_and_resolve(A, "Go", &[]);
    use_sticker(&mut t, "Loud");
    // No question about the creature: only one of them is A's.
    assert_eq!((t.asked().as_str(), t.asked_player()), ("place_word", B));
    t.submit(Choice::Word("Gray Loud Bear".into()));
    assert!(t.lives("Gray Loud Bear"));
}

/// "Whenever you put a sticker", or only one kind of them, and "when you do".
#[test]
fn whenever_you_put_a_sticker() {
    let when = |word: &str, life: i32| {
        trigger(
            json!({"does": {"who": "you", "word": word, "what": {"type": "creature"}}}),
            json!([{"gain_life": {"amount": life}}]),
        )
    };
    let fan = card(
        "Fan",
        json!({"types": ["enchantment"], "abilities": [
        when("puts a sticker", 1), when("puts an art sticker", 10), when("puts a name sticker", 100)]}),
    );
    let go = stick("Go", 9, mine(), json!({}));
    let mut t = table(vec![go, fan])
        .field(A, &["Ox", "Fan"])
        .hand(A, &["Go", "Go", "Go", "Go"])
        .start();
    for (sticker, on, life) in [
        ("art 3", "Ox", 31),
        ("Goose", "Ox", 132),
        ("art 4", "Fan", 132),
        ("1/4", "Goose Ox", 133),
    ] {
        t.cast_and_resolve(A, "Go", &[]);
        use_sticker(&mut t, sticker);
        object(&mut t, on);
        if sticker == "Goose" {
            t.submit(Choice::Word("Goose Ox".into()));
        }
        t.resolve_all();
        assert_eq!(t.life(A), life, "{sticker}");
    }
}

/// Rules 123.6d, 123.6e, 123.8a: what is counted on stickers.
#[test]
fn counting_what_is_on_them() {
    let count = |what: Json| {
        let gain = json!({"gain_life": {"amount": {"stickers": what}}});
        json!({"name": "Count", "cost": "{0}", "types": ["instant"], "spell": {"effects": [gain]}})
    };
    let all = |more: Json| with(json!({"on": {"each": "any"}}), more);
    for (what, n) in [
        (all(json!({})), 5),
        (all(json!({"kind": "name"})), 3),
        // Loud, Purple, Goose.
        (all(json!({"count": {"letter": "o"}})), 3),
        (all(json!({"count": "vowels"})), 2 + 2 + 2),
        (all(json!({"count": "vowels", "newest": true, "kind": "name"})), 2),
        (all(json!({"at_least": 5})), 2),
        (all(json!({"at_most": 5})), 2),
        (all(json!({"count": "power"})), 9),
        (all(json!({"count": "toughness"})), 10),
        (json!({"on": {"each": {"stickered": "name"}}}), 4),
        (
            json!({"on": {"each": {"all": [{"stickered": null}, {"not": {"stickered": "name"}}]}}}),
            1,
        ),
    ] {
        let go = stick("Go", 9, mine(), json!({"up_to": 9}));
        let mut t = table(vec![go, count(what.clone())])
            .field(A, &["Ox", "Gray Bear"])
            .hand(A, &["Go", "Count"])
            .start();
        t.cast_and_resolve(A, "Go", &[]);
        for (sticker, on, name) in [
            ("Loud", "Ox", "Loud Ox"),
            ("Purple", "Loud Ox", "Purple Loud Ox"),
            ("Goose", "Purple Loud Ox", "Goose Purple Loud Ox"),
            ("1/4", "Goose Purple Loud Ox", ""),
            ("8/6", "Gray Bear", ""),
        ] {
            use_sticker(&mut t, sticker);
            object(&mut t, on);
            if !name.is_empty() {
                t.submit(Choice::Word(name.into()));
            }
        }
        t.submit(Choice::Done);
        t.cast_and_resolve(A, "Count", &[]);
        assert_eq!(t.life(A), 20 + n, "{what}");
    }
}

/// "You may put an ability sticker with ticket cost X or less on it without paying", and
/// "equipped creature has all abilities of ability stickers on this Equipment".
#[test]
fn abilities_of_stickers_for_others() {
    let pins = card(
        "Pins",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "abilities": [
        {"static": {"affects": "host", "gives": [{"add_sticker_abilities": "this"}]}},
        {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"attach": {"what": "this", "to": {"target": 0}}}],
            "targets": [{"what": a_creature()}]}}}]}),
    );
    let go = |name: &str, n: u32| {
        stick(
            name,
            0,
            json!({"each": {"subtype": "Equipment"}}),
            json!({"kinds": ["ability"], "free_up_to": n}),
        )
    };
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = table(vec![pins, go("Little", 2), go("Much", 3), kill])
        .field(A, &["Pins", "Ox"])
        .hand(A, &["Little", "Much", "Kill"])
        .start();
    let ox = t.target("Ox");
    t.activate(A, "Pins", &[ox]);
    t.resolve();
    t.cast_and_resolve(A, "Little", &[]);
    assert_eq!(stickers(&t), ["when it dies, draw a card"]);
    use_sticker(&mut t, "when it dies, draw a card");
    t.cast_and_resolve(A, "Much", &[]);
    assert_eq!(stickers(&t), ["flying"]);
    use_sticker(&mut t, "flying");
    assert!(t.now("Ox").has(&Keyword::Flying) && t.now("Pins").has(&Keyword::Flying));
    let hand = t.game.player(A).hand.len();
    t.cast_and_resolve(A, "Kill", &[ox]);
    t.resolve_all();
    // One card is Kill, and one is drawn.
    assert_eq!(t.game.player(A).hand.len(), hand);
}

/// Rule 123.2a: with more than three sheets, three are chosen at random. Everybody can
/// see them.
#[test]
fn three_sheets_at_random() {
    let names: Vec<String> = (0..12).map(|i| format!("Sheet {i}")).collect();
    let mut db = CardDb::new();
    db.add(serde_json::from_value(json!({"name": "Rock", "types": ["land"]})).unwrap())
        .unwrap();
    for name in &names {
        db.add(serde_json::from_value(sheet(name, ["A", "B", "C"])).unwrap())
            .unwrap();
    }
    let db = std::sync::Arc::new(db);
    let seat = |stickers: &[String]| SeatCards {
        deck: vec![("Rock".into(), 60)],
        stickers: stickers.to_vec(),
        ..SeatCards::default()
    };
    let sheets = |seed: u64, n: usize| {
        let seats = [seat(&names[..n]), seat(&[])];
        let g = Game::with_seats(db.clone(), GameConfig::default(), &seats, seed).unwrap();
        let view = g.view(B);
        assert!(view.players[1].stickers.is_empty());
        let mut all: Vec<String> = view.players[0].stickers.iter().map(|s| s.sheet.clone()).collect();
        all.dedup();
        all
    };
    assert_eq!(sheets(1, 2), names[..2]);
    assert_eq!(sheets(1, 12).len(), 3);
    assert_eq!(sheets(1, 12), sheets(1, 12));
    assert!((2..9).any(|seed| sheets(seed, 12) != sheets(1, 12)));
    // A sheet is no card, and a card is no sheet.
    let wrong = SeatCards {
        deck: vec![("Sheet 1".into(), 60)],
        ..SeatCards::default()
    };
    assert!(Game::with_seats(db.clone(), GameConfig::default(), &[wrong, seat(&[])], 1).is_err());
    assert!(Game::with_seats(
        db.clone(),
        GameConfig::default(),
        &[seat(&["Rock".into()]), seat(&[])],
        1
    )
    .is_err());
}

/// Rule 123.5b: the stickers of a merging card are on the merged permanent. The stickers
/// count for copies of the game too.
#[test]
fn saved_and_copied() {
    let go = stick("Go", 9, mine(), json!({"up_to": 2}));
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = table(vec![go, twin]).field(A, &["Ox"]).hand(A, &["Go", "Twin"]).start();
    t.cast_and_resolve(A, "Go", &[]);
    use_sticker(&mut t, "Loud");
    t.submit(Choice::Word("Loud Ox".into()));
    use_sticker(&mut t, "flying");
    // They are not copiable (rule 123.1).
    let ox = t.target("Loud Ox");
    t.cast_and_resolve(A, "Twin", &[ox]);
    assert!(!t.now("Ox").has(&Keyword::Flying));
    let text = serde_json::to_string(&t.game).unwrap();
    let mut back: Game = serde_json::from_str(&text).unwrap();
    back.attach_db(t.game.db().clone()).unwrap();
    assert_eq!(back.view(A), t.game.view(A));
}
