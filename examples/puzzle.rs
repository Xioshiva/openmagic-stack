//! Sets up a situation and finds out how to win this turn, whatever the other player does,
//! by trying everything that the rules allow.
//!
//! cargo run --release --example puzzle

use rules_core::*;

const ME: PlayerId = PlayerId(0);

fn main() -> Result<(), String> {
    let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let seats = [
        SeatSetup {
            hand: names(&["Fling"]),
            battlefield: names(&["Mountain", "Mountain", "Hill Giant", "Bloodrock Cyclops"]),
            ..SeatSetup::default()
        },
        SeatSetup {
            life: Some(6),
            battlefield: names(&["Forest", "Forest", "Grizzly Bears"]),
            ..SeatSetup::default()
        },
    ];
    // It is the first main phase of the first player.
    let game = Game::from_position(rules_cards::full_db(), GameConfig::default(), &seats, 1)?;
    match win(&game) {
        Some(plan) => println!("{}", plan.join("\n")),
        None => println!("There is no way to win this turn."),
    }
    Ok(())
}

/// What to do to win this turn, if that is possible.
fn win(game: &Game) -> Option<Vec<String>> {
    if let Some(result) = game.result() {
        return (result == GameResult::Won(ME)).then(Vec::new);
    }
    let decision = game.decision().filter(|_| game.turn() == 1)?;
    // Which lands to tap makes no difference here, so the engine chooses them.
    let pays = |option: &Choice| matches!(option, Choice::TapForMana { .. });
    let pays_itself = decision.options.contains(&Choice::AutoPay);
    let options = decision.options.iter().enumerate();
    let options: Vec<(usize, &Choice)> = options
        .filter(|(_, o)| !pays(o) && (!pays_itself || **o == Choice::AutoPay))
        .collect();
    // A copy of the game shows where an option leads to.
    let after = |option: usize| {
        let mut copy = game.clone();
        copy.choose(option).ok().and_then(|_| win(&copy))
    };
    if decision.player == ME {
        // One good option is enough.
        return options.iter().find_map(|(i, option)| {
            let mut plan = after(*i)?;
            if **option != Choice::Pass {
                plan.insert(0, format!("{:?}: {}", game.step(), game.describe(option)));
            }
            Some(plan)
        });
    }
    // All of the other player's have to be good.
    let mut plan = vec![];
    for (i, option) in &options {
        let rest = after(*i)?;
        if options.len() == 1 {
            return Some(rest);
        }
        plan.push(format!("If the other player answers \"{}\":", game.describe(option)));
        plan.extend(rest.iter().map(|line| format!("    {line}")));
    }
    Some(plan)
}
