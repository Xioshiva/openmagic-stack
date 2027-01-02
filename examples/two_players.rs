//! The smallest program that plays a game. Both players always take the first option.
//!
//! cargo run --release --example two_players

use rules_core::{Game, GameConfig};

fn main() -> Result<(), String> {
    let cards = rules_cards::full_db();
    let deck = vec![("Forest".to_string(), 24), ("Llanowar Elves".to_string(), 36)];
    // The last number is the seed: the same seed and the same choices are the same game.
    let mut game = Game::new(cards, GameConfig::default(), &[deck.clone(), deck], 42)?;

    // The engine stops whenever somebody has to decide something.
    while let Some(decision) = game.decision().cloned() {
        // What this player may see. Show it, or give it to a bot.
        let view = game.view(decision.player);
        if decision.options.len() > 1 {
            println!(
                "Turn {}, {} life, {}:",
                view.turn,
                view.me().life,
                game.question(&decision)
            );
            for (i, option) in decision.options.iter().enumerate() {
                println!("  {i}: {}", game.describe(option));
            }
        }
        // The answer is the number of an option. What happened comes back as events.
        for event in game.choose(0)? {
            if let Some(text) = game.describe_event(&event) {
                println!("{text}");
            }
        }
    }
    println!("{:?}", game.result());
    Ok(())
}
