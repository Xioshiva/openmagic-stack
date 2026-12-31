use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// A deck list: card names and how many of each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deck {
    pub main: Vec<(String, u32)>,
    /// Cards that start in the command zone. They are not part of `main`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commanders: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sideboard: Vec<(String, u32)>,
}

impl Deck {
    pub fn count(cards: &[(String, u32)]) -> u64 {
        cards.iter().map(|(_, n)| *n as u64).sum()
    }
}

/// Reads the usual text form: one `4 Card Name` (or `4x Card Name`) per line
/// and the sideboard after a line that says `Sideboard`, a commander after
/// `Commander`. `//` and `#` start comment lines.
impl FromStr for Deck {
    type Err = String;

    fn from_str(text: &str) -> Result<Deck, String> {
        let mut deck = Deck::default();
        let mut part = "main";
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
                continue;
            }
            match line.trim_end_matches(':').to_lowercase().as_str() {
                "deck" | "main" | "main deck" => {
                    part = "main";
                    continue;
                }
                "sideboard" => {
                    part = "side";
                    continue;
                }
                "commander" | "commanders" => {
                    part = "commander";
                    continue;
                }
                _ => {}
            }
            let entry = line.split_once(char::is_whitespace).and_then(|(n, name)| {
                let n = n.strip_suffix(['x', 'X']).unwrap_or(n).parse().ok()?;
                Some((name.trim().to_string(), n))
            });
            let entry = entry.ok_or_else(|| format!("line {}: expected \"4 Card Name\", got {line:?}", i + 1))?;
            match part {
                "main" => deck.main.push(entry),
                "side" => deck.sideboard.push(entry),
                _ if entry.1 == 1 => deck.commanders.push(entry.0),
                _ => return Err(format!("line {}: a deck has one of each commander", i + 1)),
            }
        }
        Ok(deck)
    }
}

impl fmt::Display for Deck {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if !self.commanders.is_empty() {
            writeln!(f, "Commander")?;
            for name in &self.commanders {
                writeln!(f, "1 {name}")?;
            }
            writeln!(f, "\nDeck")?;
        }
        for (name, n) in &self.main {
            writeln!(f, "{n} {name}")?;
        }
        if !self.sideboard.is_empty() {
            writeln!(f, "\nSideboard")?;
            for (name, n) in &self.sideboard {
                writeln!(f, "{n} {name}")?;
            }
        }
        Ok(())
    }
}
