//! Computer players. A bot gets the same view and the same list of options as
//! a person, so it cannot cheat. `docs/BOTS.md` explains how to add your own.

use rules_core::*;

mod combat;
mod rule_based;
mod value;

pub use rule_based::RuleBot;

/// A player of any kind: a bot, a person at a keyboard, or a remote client.
pub trait Agent {
    /// Returns the index of the chosen option.
    fn choose(&mut self, view: &PlayerView, decision: &Decision) -> usize;

    /// Called once when the game has ended; `view.result` says how. Bots that
    /// learn can use it.
    fn game_over(&mut self, _view: &PlayerView) {}
}

/// Picks any legal option. Good for finding engine bugs.
pub struct RandomBot(Rng);

impl RandomBot {
    pub fn new(seed: u64) -> Self {
        RandomBot(Rng::new(seed))
    }
}

impl Agent for RandomBot {
    fn choose(&mut self, _: &PlayerView, d: &Decision) -> usize {
        self.0.below(d.options.len())
    }
}

/// Plays a game to its end, or until `max_decisions` have been made.
pub fn play(
    game: &mut Game,
    agents: &mut [Box<dyn Agent>],
    max_decisions: usize,
    mut on_events: impl FnMut(&Game, &[Event]),
) -> Option<GameResult> {
    for _ in 0..max_decisions {
        let Some(d) = game.decision().cloned() else { break };
        let view = game.view(d.player);
        let index = agents[d.player.0 as usize].choose(&view, &d);
        let events = game.choose(index).expect("agents pick a listed option");
        on_events(game, &events);
    }
    if game.result().is_some() {
        for (i, a) in agents.iter_mut().enumerate() {
            a.game_over(&game.view(PlayerId(i as u8)));
        }
    }
    game.result()
}
