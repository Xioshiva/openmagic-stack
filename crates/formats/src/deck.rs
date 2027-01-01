use rules_core::{CardDb, DraftNote};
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
    /// An Attraction deck: "Name", or "Name (2, 6)" for the version of the card
    /// on which these numbers are lit up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attractions: Vec<(String, u32)>,
    /// Sheets of stickers, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stickers: Vec<String>,
    /// What its owner noted as they drafted it, for cards that ask for it. Deck
    /// lists as text leave it out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drafted: Vec<DraftNote>,
}

impl Deck {
    pub fn count(cards: &[(String, u32)]) -> u64 {
        cards.iter().map(|(_, n)| *n as u64).sum()
    }

    /// Everything that belongs to it, also beside the main deck.
    pub fn size(&self) -> u64 {
        let lists: u64 = [&self.main, &self.sideboard, &self.attractions]
            .map(|l| Self::count(l))
            .iter()
            .sum();
        let notes: usize = self.drafted.iter().map(DraftNote::size).sum();
        lists + (self.commanders.len() + self.stickers.len() + notes) as u64
    }

    /// With every card under the one name that the database has for it, for
    /// `Front // Back` finds the same card as `Front`.
    pub(crate) fn with_short_names(&self, db: &CardDb) -> Deck {
        let short = |name: &mut String| {
            if let Some((front, _)) = name.split_once(" // ") {
                let id = db.find(front);
                if id.is_some() && id == db.find(name) {
                    *name = front.to_string();
                }
            }
        };
        let mut out = self.clone();
        out.main
            .iter_mut()
            .chain(&mut out.sideboard)
            .for_each(|c| short(&mut c.0));
        out.commanders.iter_mut().for_each(short);
        out
    }
}

/// Reads the usual text form: one `4 Card Name` (or `4x Card Name`) per line
/// and the sideboard after a line that says `Sideboard`, a commander after
/// `Commander`, Attractions after `Attractions` and sheets of stickers after
/// `Stickers`. `//` and `#` start comment lines. For lists from elsewhere, see [`import`].
///
/// [`import`]: crate::import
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
                // A companion is in the sideboard (rule 702.139a).
                "sideboard" | "companion" => {
                    part = "side";
                    continue;
                }
                "attraction" | "attractions" => {
                    part = "attraction";
                    continue;
                }
                "sticker" | "stickers" => {
                    part = "sticker";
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
                "attraction" => deck.attractions.push(entry),
                "sticker" => deck
                    .stickers
                    .extend(std::iter::repeat_n(entry.0, entry.1.min(100) as usize)),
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
        for (title, cards) in [("Sideboard", &self.sideboard), ("Attractions", &self.attractions)] {
            if !cards.is_empty() {
                writeln!(f, "\n{title}")?;
            }
            for (name, n) in cards {
                writeln!(f, "{n} {name}")?;
            }
        }
        if !self.stickers.is_empty() {
            writeln!(f, "\nStickers")?;
        }
        for name in &self.stickers {
            writeln!(f, "1 {name}")?;
        }
        Ok(())
    }
}
