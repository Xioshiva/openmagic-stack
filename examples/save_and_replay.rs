//! Saves a game as JSON, opens it again and goes back to an earlier moment of it.
//!
//! cargo run --release --example save_and_replay

use rules_bots::{Agent, RuleBot};
use rules_formats::DeckRules;
use rules_session::{Record, Seat, Session};

fn main() -> Result<(), String> {
    let cards = rules_cards::full_db();
    let seat = |name: &str| -> Result<Seat, String> {
        // One of the decks that come with the engine.
        let (_, list) = rules_cards::DECKS.iter().find(|d| d.0 == name).ok_or("no such deck")?;
        let (name, deck) = (name.to_string(), list.parse()?);
        Ok(Seat { name, deck, bot: None })
    };
    let seats = vec![seat("red-green")?, seat("white-black-blue")?];
    // A session is a game with everything around it, such as names and a log.
    let mut game = Session::start(cards.clone(), &DeckRules::sixty_card(), seats, 7)?;
    let mut bot = RuleBot::new(cards.clone());
    while let Some(player) = game.waiting_for() {
        game.choose_with(player, |view, decision| bot.choose(view, decision))
            .map_err(|refusal| refusal.message)?;
    }
    println!("Turn {}: {:?}", game.game().turn(), game.result());

    // A record is the decks, the seed and the number of every choice, and nothing else.
    let saved = serde_json::to_string(&game.record()).map_err(|e| e.to_string())?;
    println!("{} choices are {} bytes", game.revision(), saved.len());
    let mut record: Record = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
    let again = Session::from_record(cards.clone(), &record)?;
    assert!(again.log().eq(game.log()));

    // The first half of the choices is the game at half time.
    record.actions.truncate(record.actions.len() / 2);
    record.summary = None;
    let half = Session::from_record(cards, &record)?;
    println!("Half way it was turn {}", half.game().turn());
    Ok(())
}
