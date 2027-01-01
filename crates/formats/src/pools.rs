//! Card pools: which cards belong to a format. They are long, so they stand in a
//! text of their own instead of the format's JSON.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

/// Which cards are in which pools, from a text. Its first line names the pools and
/// gives each a letter, as in `standard=s modern=m every=*`, where `*` means every card
/// of the text. Every other line holds the letters of one card, or `-`, and then its
/// name. The lines are sorted by name.
#[derive(Clone)]
pub struct Pools {
    text: Arc<Cow<'static, str>>,
    letters: Vec<(String, char)>,
}

impl Pools {
    pub fn new(text: impl Into<Cow<'static, str>>) -> Result<Pools, String> {
        let text = text.into();
        let (head, cards) = text.split_once('\n').unwrap_or((&text, ""));
        let letters = head.split_whitespace().map(|one| {
            let (name, letter) = one.split_once('=')?;
            let mut letter = letter.chars();
            Some((name.to_string(), letter.next().filter(|_| letter.next().is_none())?))
        });
        let letters = letters
            .collect::<Option<_>>()
            .ok_or_else(|| format!("expected pools such as \"modern=m\", got {head:?}"))?;
        let mut last = "";
        for line in cards.lines() {
            let (_, name) = split(line).ok_or_else(|| format!("expected letters and a name, got {line:?}"))?;
            if name <= last {
                return Err(format!("{name:?} stands after {last:?} in the card pools"));
            }
            last = name;
        }
        let text = Arc::new(text);
        Ok(Pools { text, letters })
    }

    /// Whether a card is in a pool. Nothing if there is no such pool.
    pub fn has(&self, pool: &str, card: &str) -> Option<bool> {
        let letter = self.letters.iter().find(|l| l.0 == pool)?.1;
        Some(
            self.letters_of(card)
                .is_some_and(|l| letter == '*' || l.contains(letter)),
        )
    }

    fn letters_of(&self, card: &str) -> Option<&str> {
        let bytes = self.text.as_bytes();
        let end = |at: usize| {
            bytes[at..]
                .iter()
                .position(|b| *b == b'\n')
                .map_or(bytes.len(), |n| at + n)
        };
        // Both always stand at the start of a line, or behind the last one.
        let (mut low, mut high) = (end(0) + 1, bytes.len());
        while low < high {
            let middle = (low + high) / 2;
            let start = bytes[low..middle]
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(low, |n| low + n + 1);
            let stop = end(start);
            // Git can write the file with other line ends on Windows.
            let (letters, name) = split(self.text[start..stop].trim_end_matches('\r'))?;
            match name.cmp(card) {
                std::cmp::Ordering::Equal => return Some(letters),
                std::cmp::Ordering::Less => low = stop + 1,
                std::cmp::Ordering::Greater => high = start,
            }
        }
        None
    }
}

fn split(line: &str) -> Option<(&str, &str)> {
    line.split_once(' ').filter(|(a, b)| !a.is_empty() && !b.is_empty())
}

impl PartialEq for Pools {
    fn eq(&self, other: &Pools) -> bool {
        Arc::ptr_eq(&self.text, &other.text) || self.text == other.text
    }
}

impl fmt::Debug for Pools {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Pools({:?})", self.letters)
    }
}
