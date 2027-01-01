//! Explains the words that stand on cards, for people who are new to the game.
//! Keywords and actions that are data bring their own text along; the others
//! stand in `words.json`.

use crate::actions::action_table;
use crate::keywords::keyword_table;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// A word and what it means, in our own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub name: String,
    pub text: String,
    /// How it stands on cards, if that isn't only the name.
    #[serde(default, skip_serializing)]
    finds: Vec<String>,
}

/// Every word that has an explanation, in no particular order.
pub fn glossary() -> &'static [Term] {
    static CELL: OnceLock<Vec<Term>> = OnceLock::new();
    CELL.get_or_init(|| {
        let mut all: Vec<Term> = serde_json::from_str(include_str!("words.json")).expect("checked by a test");
        let keywords = keyword_table().map(|k| (k.name, k.text));
        for (name, text) in keywords.chain(action_table().map(|a| (a.name, a.text))) {
            let name = name.replace('_', " ");
            if all.iter().all(|t| t.name != name) {
                let finds = match &*name {
                    "landwalk" => vec!["walk".into()],
                    _ => vec![],
                };
                let text = text.into();
                all.push(Term { name, text, finds });
            }
        }
        all
    })
}

/// The words in a text that have an explanation, in the order in which they stand
/// there. Give it what a card says, and the keywords that it has at the moment.
pub fn terms_in(text: &str) -> Vec<&'static Term> {
    let text = text.to_lowercase();
    let mut found: Vec<_> = glossary()
        .iter()
        .filter_map(|t| {
            let own = [t.name.clone()];
            let words = if t.finds.is_empty() { &own[..] } else { &t.finds[..] };
            let (at, len) = words.iter().filter_map(|w| Some((find(&text, w)?, w.len()))).min()?;
            Some((at, std::cmp::Reverse(len), t))
        })
        .collect();
    found.sort_by_key(|f| (f.0, f.1));
    // "Protection" is not a second word in "hexproof from".
    let mut end = 0;
    found.retain(|(at, len, _)| {
        let new = *at >= end;
        end = end.max(at + len.0);
        new
    });
    found.into_iter().map(|f| f.2).collect()
}

/// Where a word stands in a text, but not as a part of a longer one. Only
/// "walk" is the end of one, as in "islandwalk".
fn find(text: &str, word: &str) -> Option<usize> {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut all = text.match_indices(word).map(|(at, _)| at);
    all.find(|at| {
        let inside = letter(text[..*at].chars().next_back());
        inside == (word == "walk") && !letter(text[at + word.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<&str> {
        terms_in(text).iter().map(|t| &*t.name).collect()
    }

    #[test]
    fn every_word_is_explained_once() {
        let all = glossary();
        for (i, t) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|o| o.name != t.name), "{} is there twice", t.name);
            assert!(t.text.ends_with('.') && !t.text.contains('`'), "{}: {}", t.name, t.text);
            assert_eq!(t.name, t.name.to_lowercase());
        }
    }

    #[test]
    fn words_in_a_text() {
        let angel = "Flying, first strike, lifelink, protection from Demon.";
        assert_eq!(names(angel), ["flying", "first strike", "lifelink", "protection"]);
        assert_eq!(
            names("Hexproof from black. Flashback {2}{R}."),
            ["hexproof from", "flashback"]
        );
        assert_eq!(
            names("Tap: put 2 +1/+1 counters on this, then scry 1."),
            ["tap", "+1/+1 counter", "scry"]
        );
        assert_eq!(names("Counter target spell."), ["counter a spell"]);
        assert_eq!(names("Islandwalk."), ["landwalk"]);
        // Parts of other words don't count, and each word only once.
        assert_eq!(
            names("When this reaches the wardrobe: you walk. Flying and flying."),
            ["flying"]
        );
        assert!(names("").is_empty());
    }
}
