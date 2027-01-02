//! A bot of your own, and how well it does against the one that comes with the engine.
//!
//! cargo run --release --example own_bot

use rules_bots::{play, Agent, RuleBot};
use rules_core::*;

/// Casts whatever it can, attacks with everything and never blocks.
struct Hothead;

impl Agent for Hothead {
    fn choose(&mut self, view: &PlayerView, decision: &Decision) -> usize {
        let liking = |option: &Choice| match option {
            Choice::PlayLand(_) => 5,
            // The most expensive spell first.
            Choice::Cast(card) => 10 + view.card(*card).map_or(0, |c| c.now.mana_value),
            Choice::Attack { .. } => 5,
            // Everything goes to the face.
            Choice::Target(Target::Player(player)) if *player != view.viewer => 5,
            Choice::Block { .. } => 0,
            _ => 1,
        };
        let options = decision.options.iter().enumerate();
        options
            .max_by_key(|(i, option)| (liking(option), std::cmp::Reverse(*i)))
            .unwrap()
            .0
    }
}

fn main() -> Result<(), String> {
    let cards = rules_cards::full_db();
    let deck: rules_formats::Deck = "
        20 Mountain
        4 Raging Goblin
        4 Mons's Goblin Raiders
        4 Goblin Piker
        4 Hill Giant
        4 Fire Elemental
        4 Lightning Bolt
        4 Shock
        4 Volcanic Hammer
        4 Lava Axe
        4 Gray Ogre"
        .parse()?;
    let games = 200;
    let mut won = 0;
    for seed in 0..games {
        let decks = [deck.main.clone(), deck.main.clone()];
        let mut game = Game::new(cards.clone(), GameConfig::default(), &decks, seed)?;
        // `play` asks them until the game is over. After too many decisions it gives up.
        let mut bots: [Box<dyn Agent>; 2] = [Box::new(Hothead), Box::new(RuleBot::new(cards.clone()))];
        let result = play(&mut game, &mut bots, 100_000, |_, _| {});
        won += u32::from(result == Some(GameResult::Won(PlayerId(0))));
    }
    println!("The hothead won {won} of {games} games.");
    Ok(())
}
