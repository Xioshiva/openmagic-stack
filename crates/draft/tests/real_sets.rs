//! The sets with real cards that come with the engine.

use rules_cards::MAGIC_SETS;
use rules_core::{CardType, Game, GameConfig, PlayerId};
use rules_draft::*;
use rules_formats::{DeckRules, Format};
use std::collections::BTreeSet;

#[test]
fn bots_draft_every_set_and_build_decks_that_can_be_played() {
    let db = rules_cards::full_db();
    assert!(!MAGIC_SETS.is_empty());
    for (i, (code, text)) in MAGIC_SETS.iter().enumerate() {
        let set: CardSet = serde_json::from_str(text).unwrap();
        assert_eq!(set.code, *code);
        set.check(&db).unwrap_or_else(|e| panic!("{code}: {e}"));
        let all = || set.sheets.values().flatten();
        assert_eq!(
            all().count(),
            all().collect::<BTreeSet<_>>().len(),
            "{code}: a card is in two sheets"
        );

        let seats = (0..8).map(|n| DraftSeat::bot(&format!("Bot {n}"), "rules")).collect();
        let draft = Draft::open(db.clone(), seats, &[&set, &set, &set], i as u64).unwrap();
        assert!(draft.is_over(), "{code}: everybody is a bot");
        let mut decks = vec![];
        for seat in (0..8).map(PlayerId) {
            let deck = draft.deck(seat).unwrap();
            let problems = DeckRules::limited().check(&deck, &db);
            assert!(problems.is_empty(), "{code}: {problems:?}");
            let count = |basic: bool| -> u32 {
                let cards = deck.main.iter();
                let is_basic = |n: &str| ["Plains", "Island", "Swamp", "Mountain", "Forest"].contains(&n);
                cards.filter(|(n, _)| is_basic(n) == basic).map(|(_, n)| n).sum()
            };
            assert_eq!(count(true) + count(false), 40, "{code}: {deck}");
            assert!((14..=20).contains(&count(true)), "{code}: {deck}");
            if count(true) > 18 {
                // Then there was nothing left that its lands could pay for.
                let card = |n: &str| db.card(db.find(n).unwrap());
                let colors: BTreeSet<_> = deck.main.iter().flat_map(|(n, _)| card(n).color_identity()).collect();
                let mut left = deck.sideboard.iter().filter(|(n, _)| !card(n).is(CardType::Land));
                assert!(
                    left.all(|(n, _)| !card(n).color_identity().is_subset(&colors)),
                    "{code}: {deck}"
                );
            }
            decks.push(deck.main.clone());
        }
        Game::new(db.clone(), GameConfig::default(), &decks[..2], 1).unwrap();
        let again = Draft::from_record(db.clone(), draft.record().clone()).unwrap();
        assert_eq!(again.record(), draft.record());
    }
}

/// Who gives us numbers wants to be named, and what the judge works out by itself has to have
/// something to do with what the games say.
#[test]
fn ratings_have_a_source_and_make_sense() {
    let db = rules_cards::full_db();
    for (code, text) in MAGIC_SETS {
        let set: CardSet = serde_json::from_str(text).unwrap();
        assert_eq!(set.people.is_empty(), set.credit.is_empty(), "{code}");
        assert!(
            set.people.is_empty() || set.people.keys().eq(set.ratings.keys()),
            "{code}"
        );
        let judge = Judge::new(db.clone(), set.sheets.values().flatten().map(String::as_str));
        let (cards, measured): (Vec<_>, Vec<_>) = set.ratings.iter().unzip();
        let alone: Vec<f32> = cards.iter().map(|name| judge.rating(name)).collect();
        let same = correlation(&alone, &measured.into_iter().copied().collect::<Vec<_>>());
        assert!(same > 0.4, "{code}: {same}");
    }
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let middle = |x: &[f32]| x.iter().sum::<f32>() / x.len() as f32;
    let (ma, mb) = (middle(a), middle(b));
    let both = |f: &dyn Fn(f32, f32) -> f32| a.iter().zip(b).map(|(a, b)| f(a - ma, b - mb)).sum::<f32>();
    both(&|a, b| a * b) / (both(&|a, _| a * a) * both(&|_, b| b * b)).sqrt()
}

#[test]
fn every_card_can_be_drafted_or_is_refused() {
    let db = rules_cards::full_db();
    let set = |cards: &[&str]| CardSet {
        code: "all".into(),
        name: "All".into(),
        source: String::new(),
        sheets: [("all".to_string(), cards.iter().map(|c| c.to_string()).collect())].into(),
        pack: vec![Slot {
            cards: 30,
            from: [("all".to_string(), 1)].into(),
        }],
        single: true,
        ratings: Default::default(),
        people: Default::default(),
        credit: String::new(),
    };
    let refused = |name: &str| set(&[name]).check(&db).err();
    let (mut cards, mut reasons) = (vec![], BTreeSet::new());
    for (_, name) in db.names() {
        match refused(name) {
            Some(why) => {
                _ = reasons.insert(
                    why.rsplit_once(&format!("{name} "))
                        .expect("it says which card")
                        .1
                        .to_string(),
                )
            }
            None => cards.push(name),
        }
    }
    // No deck can have them, so nobody who took one could build theirs.
    let expected = [
        "belongs into the Attraction deck",
        "is a token and cannot be in a deck",
        "is only for games that are played for ante",
    ];
    assert_eq!(reasons, expected.map(String::from).into());

    // Bots take each of the others once, and build decks.
    assert!(cards.contains(&"Backup Plan"), "a conspiracy");
    for some in cards.as_chunks::<60>().0 {
        let seats = ["A", "B"].map(|name| DraftSeat::bot(name, "rules")).into();
        assert!(Draft::open(db.clone(), seats, &[&set(some)], 1).unwrap().is_over());
    }
}
