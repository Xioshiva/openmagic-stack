//! The document that lists every implemented card.

use rules_core::{action_table, keyword_table, CardDb, CardDef, CardType, Color, Takes};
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
    match (c.power, c.toughness, c.loyalty.or(c.defense)) {
        (Some(p), Some(t), _) => format!("{p}/{t}"),
        (_, _, Some(n)) if c.defense.is_some() => format!("defense {n}"),
        (_, _, Some(n)) => format!("loyalty {n}"),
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

/// Markdown about the keywords that the engine has as data.
pub fn keyword_list() -> String {
    let mut out = String::from("# Keywords that are data\n\n");
    out += "Generated from `crates/core/src/keywords.json` by `cargo run -p rules-cards --bin card-list`. Do not edit it by\n";
    out += "hand. A card has them in `keywords`, and `add_keyword` gives them to others. See\n";
    out += "[CARD_FORMAT.md](CARD_FORMAT.md#keywords) for how to add one.\n\n";
    out += "| Keyword | What it does |\n|---|---|\n";
    for k in keyword_table() {
        let part = |t: &Takes| match t {
            Takes::Number => ("number", "N"),
            Takes::Cost => ("cost", "COST"),
            Takes::Filter => ("filter", "FILTER"),
        };
        let all: Vec<_> = k.takes.iter().map(part).collect();
        let shown = match &all[..] {
            [] => format!("\"{}\"", k.name),
            [(_, one)] => format!("{{\"{}\": {one}}}", k.name),
            _ => {
                let parts: Vec<String> = all.iter().map(|(n, v)| format!("\"{n}\": {v}")).collect();
                format!("{{\"{}\": {{{}}}}}", k.name, parts.join(", "))
            }
        };
        let _ = writeln!(out, "| `{shown}` | {} |", k.text);
    }
    out += "\n# Keyword actions that are data\n\n";
    out += "Generated from `crates/core/src/actions.json`. They are effects. What an action comes with stands in brackets,\n";
    out += "with what it is if a card does not say it. An action that takes only one thing gets it directly:\n";
    out += "`{\"bolster\": 2}`.\n\n";
    out += "| Action | What it does |\n|---|---|\n";
    for a in action_table() {
        let part = |(name, usual): (&String, &serde_json::Value)| match usual.is_null() {
            true => format!("`{name}`"),
            false => format!("`{name}`: `{usual}`"),
        };
        let takes: Vec<String> = a.takes.iter().map(part).collect();
        let takes = if takes.is_empty() {
            String::new()
        } else {
            format!(" ({})", takes.join(", "))
        };
        let _ = writeln!(out, "| `{}`{takes} | {} |", a.name, a.text);
    }
    out
}

/// Markdown with the names of all cards, for sets that are too big for a table.
#[cfg(feature = "magic")]
pub fn name_list(db: &CardDb, total: usize) -> String {
    let count = |token| {
        let same = |c: &CardDef| c.token == token && c.stickers.is_none() && c.rooms.is_empty();
        db.iter().filter(|(_, c)| same(c)).count()
    };
    let mut out = String::from("# Real Magic cards that the engine can play\n\n");
    let _ = writeln!(
        out,
        "{} of {total} cards that are or were allowed in Vintage, and {} tokens.\n",
        count(false),
        count(true)
    );
    out += "Generated by `cargo run -p rules-cards --features magic --bin card-list`. Do not edit it by hand.\n";
    out += "A card that is not here is not supported yet. The names belong to Wizards of the Coast, see\n";
    out += "[NOTICE.md](../NOTICE.md). `tools/cardgen` writes the definitions.\n";
    let mut groups = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for (_, c) in db.iter().filter(|(_, c)| !c.token) {
        groups.entry(group(c)).or_default().push(&c.name);
    }
    for g in [
        "White",
        "Blue",
        "Black",
        "Red",
        "Green",
        "Multicolour",
        "Colourless",
        "Lands",
    ] {
        let mut names = groups.remove(g).unwrap_or_default();
        names.sort();
        let _ = writeln!(out, "\n## {g}: {}\n", names.len());
        // One line per first letter keeps changes readable.
        for part in names.chunk_by(|a, b| a.chars().next() == b.chars().next()) {
            let _ = writeln!(out, "- {}", part.join(" \u{b7} "));
        }
    }
    let _ = writeln!(out, "\n## Sheets of stickers: {}\n", db.sheets().len());
    for id in db.sheets() {
        let _ = writeln!(out, "- {}", db.card(*id).name);
    }
    out
}
