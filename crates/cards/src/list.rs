//! The document that lists every implemented card.

use rules_core::{CardDb, CardDef, CardType, Color};
use std::fmt::Write;

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn type_line(c: &CardDef) -> String {
    let mut left: Vec<String> = c.supertypes.iter().map(|t| format!("{t:?}")).collect();
    left.extend(c.types.iter().map(|t| format!("{t:?}")));
    match c.subtypes.is_empty() {
        true => left.join(" "),
        false => format!("{} - {}", left.join(" "), c.subtypes.join(" ")),
    }
}

fn stats(c: &CardDef) -> String {
    match (c.power, c.toughness, c.loyalty) {
        (Some(p), Some(t), _) => format!("{p}/{t}"),
        (_, _, Some(l)) => format!("loyalty {l}"),
        _ => String::new(),
    }
}

fn group(c: &CardDef) -> &'static str {
    if c.token {
        return "Tokens";
    }
    if c.types.contains(&CardType::Land) {
        return "Lands";
    }
    let colors = c
        .colors
        .clone()
        .unwrap_or_else(|| c.cost.iter().flat_map(|c| c.colors()).collect());
    match colors[..] {
        [] => "Colourless",
        [Color::W] => "White",
        [Color::U] => "Blue",
        [Color::B] => "Black",
        [Color::R] => "Red",
        [Color::G] => "Green",
        _ => "Multicolour",
    }
}

/// Markdown with every card in the database.
pub fn card_list(db: &CardDb) -> String {
    let count = |token| db.iter().filter(|(_, c)| c.token == token).count();
    let mut out = String::from("# Implemented cards\n\n");
    let _ = writeln!(out, "{} cards and {} tokens.\n", count(false), count(true));
    out +=
        "Generated from `crates/cards/data` by `cargo run -p rules-cards --bin card-list`. Do not edit it by hand.\n";
    out += "All names and texts are original to this project.\n";
    for g in [
        "White",
        "Blue",
        "Black",
        "Red",
        "Green",
        "Multicolour",
        "Colourless",
        "Lands",
        "Tokens",
    ] {
        let mut cards: Vec<_> = db.iter().map(|(_, c)| c).filter(|c| group(c) == g).collect();
        if cards.is_empty() {
            continue;
        }
        cards.sort_by_key(|c| c.name.clone());
        let _ = writeln!(
            out,
            "\n## {g}\n\n| Name | Cost | Type | Stats | Text |\n|---|---|---|---|---|"
        );
        for c in cards {
            let cost = c.cost.as_ref().map(|c| c.to_string()).unwrap_or_default();
            let _ = writeln!(
                out,
                "| {} | {cost} | {} | {} | {} |",
                cell(&c.name),
                type_line(c),
                stats(c),
                cell(&c.text)
            );
        }
    }
    out
}
