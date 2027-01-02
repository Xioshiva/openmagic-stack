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
