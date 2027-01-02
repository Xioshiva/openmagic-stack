//! Draft against seven bots in the terminal, and get your deck as a list.
//!
//! cargo run --release -p rules-draft --example draft -- [fdn|blb|m10] [seed]

use rules_core::PlayerId;
use rules_draft::{Advice, CardSet, Draft, DraftSeat};
use std::io::{self, BufRead};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let code = args.next().unwrap_or("fdn".into());
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let (_, text) = rules_cards::MAGIC_SETS
        .iter()
        .find(|(c, _)| *c == code)
        .ok_or("there is no such set")?;
    let set: CardSet = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut seats = vec![DraftSeat::person("You")];
    seats.extend((1..8).map(|i| DraftSeat::bot(&format!("Bot {i}"), "rules")));
    let db = rules_cards::full_db();
    let mut draft = Draft::open(db.clone(), seats, &[&set, &set, &set], seed)?;
    println!(
        "{}. Answer with a number, or with Enter for what the bot would do.",
        set.name
    );

    let you = PlayerId(0);
    let mut answers = io::stdin().lock().lines();
    while let Some(pack) = draft.view(you).pack {
        let Advice::Pick(advice) = draft.ask_bot(you, "rules")? else {
            break;
        };
        println!();
        for (i, c) in pack.iter().enumerate() {
            let card = db.card(db.find(&c.name).ok_or("unknown card")?);
            let cost = card.cost.as_ref().map(|c| c.to_string()).unwrap_or_default();
            let mark = if i == advice { "*" } else { " " };
            println!(
                "{mark}{i:>2}  {} {cost} {} {}  ({})",
                c.name,
                card.type_line(),
                card.stats(),
                c.sheet
            );
        }
        let answer = answers.next().transpose().map_err(|e| e.to_string())?;
        let card = answer.and_then(|a| a.trim().parse().ok()).unwrap_or(advice);
        if let Err(no) = draft.pick(you, card) {
            println!("{no}");
        }
    }
    if let Advice::Deck(deck) = draft.ask_bot(you, "rules")? {
        println!("\nA deck out of your cards:\n\n{deck}");
    }
    Ok(())
}
