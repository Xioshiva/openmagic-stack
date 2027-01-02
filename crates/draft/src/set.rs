//! Sets of cards to draft, and opening their packs.

use crate::draft::can_be_drafted;
use crate::DraftCard;
use rules_core::{CardDb, Rng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What one player opens.
pub type Pack = Vec<DraftCard>;

/// A set, and what is in one of its packs. Plain data: `docs/DRAFT.md` explains how to
/// write one, also for a list of your own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardSet {
    /// Short and unique, such as "fdn".
    pub code: String,
    /// For people.
    pub name: String,
    /// Where the numbers in `pack` come from, if somebody wants to know.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The names of the cards, in groups. The groups are called after their rarity, or what
    /// else their cards have in common.
    pub sheets: BTreeMap<String, Vec<String>>,
    /// What is in a pack, one place after the other.
    pub pack: Vec<Slot>,
    /// Whether each name in the list stands for a single card, as in a cube. Once it was in
    /// a pack, no other pack has it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single: bool,
    /// How good cards are for the built-in bots, if somebody has measured it. Around 1 is a
    /// usual card, and below -4 a deck is better off without it. The bots work out the
    /// others by themselves.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ratings: BTreeMap<String, f32>,
    /// How good they are for people, if somebody knows, on the same scale. Whoever asks what a
    /// bot would do is a person, so that goes by these.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub people: BTreeMap<String, f32>,
    /// Who has to be named for the ratings. Show it to people where the ratings are used.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub credit: String,
}

/// Some cards of a pack that come from the same place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    #[serde(default = "one")]
    pub cards: u32,
    /// The groups that each of these cards can come from, and how often: with
    /// `{"rare": 6, "mythic": 1}` every seventh is from the second group.
    pub from: BTreeMap<String, u32>,
}
fn one() -> u32 {
    1
}

/// More than any real pack has. Stops a typo or a hostile client from using up the memory.
const MAX_PACK: u32 = 100;

impl CardSet {
    /// How many cards are in a pack.
    pub fn pack_size(&self) -> u32 {
        self.pack.iter().fold(0, |n, s| n.saturating_add(s.cards))
    }

    /// Whether packs can be made of it, with cards that can be in a deck of the format `limited`.
    pub fn check(&self, db: &CardDb) -> Result<(), String> {
        let wrong = |what: String| Err(format!("the set {}: {what}", self.name));
        if !(1..=MAX_PACK).contains(&self.pack_size()) {
            return wrong(format!("a pack has to have 1 to {MAX_PACK} cards"));
        }
        for sheet in self.pack.iter().flat_map(|s| s.from.keys()) {
            if self.sheets.get(sheet).is_none_or(Vec::is_empty) {
                return wrong(format!("there are no cards in {sheet:?}"));
            }
        }
        if let Some(name) = self
            .ratings
            .keys()
            .chain(self.people.keys())
            .find(|name| db.find(name).is_none())
        {
            return wrong(format!("{name} is not a known card"));
        }
        let names = self.sheets.values().flatten().map(String::as_str);
        can_be_drafted(names, db).or_else(wrong)
    }
}

/// The packs for a draft: for each round, one for each seat. `rounds` says which set is
/// opened when. No pack has the same card twice.
pub fn open_packs(rounds: &[&CardSet], seats: usize, seed: u64) -> Result<Vec<Vec<Pack>>, String> {
    let mut rng = Rng::new(seed);
    let mut boxes: BTreeMap<&str, Box> = BTreeMap::new();
    let mut out = vec![];
    for set in rounds {
        let from = boxes.entry(&set.code).or_insert_with(|| Box::new(set));
        if from.set != *set {
            return Err(format!("two different sets have the code {:?}", set.code));
        }
        out.push((0..seats).map(|_| from.pack(&mut rng)).collect::<Result<_, _>>()?);
    }
    Ok(out)
}

/// Where the packs of a set come from.
struct Box<'a> {
    set: &'a CardSet,
    left: BTreeMap<&'a str, Vec<&'a str>>,
}

impl<'a> Box<'a> {
    fn new(set: &'a CardSet) -> Self {
        let names = |list: &'a Vec<String>| list.iter().map(String::as_str).collect();
        let left = set.sheets.iter().map(|(s, list)| (s.as_str(), names(list)));
        let left = left.collect();
        Box { set, left }
    }

    fn pack(&mut self, rng: &mut Rng) -> Result<Pack, String> {
        let mut pack: Pack = vec![];
        for slot in &self.set.pack {
            for _ in 0..slot.cards {
                // The places on each sheet with a card that the pack doesn't have.
                let open = slot.from.iter().map(|(sheet, often)| {
                    let list = self.left.get(sheet.as_str()).map_or(&[][..], |l| l);
                    let new = |i: &usize| pack.iter().all(|c| c.name != list[*i]);
                    (sheet, *often as usize, (0..list.len()).filter(new).collect::<Vec<_>>())
                });
                let open: Vec<_> = open
                    .filter(|(_, often, cards)| *often > 0 && !cards.is_empty())
                    .collect();
                let all: usize = open.iter().map(|(_, often, _)| often).sum();
                if all == 0 {
                    return Err(format!(
                        "the set {} has too few cards for this many packs",
                        self.set.name
                    ));
                }
                let mut n = rng.below(all);
                let found = open.iter().find(|(_, often, _)| {
                    let here = n < *often;
                    n = n.saturating_sub(*often);
                    here
                });
                let (sheet, _, cards) = found.expect("it is less than all together");
                let at = cards[rng.below(cards.len())];
                let list = self.left.get_mut(sheet.as_str()).expect("it has cards");
                let name = if self.set.single { list.remove(at) } else { list[at] };
                pack.push(DraftCard {
                    name: name.into(),
                    sheet: sheet.to_string(),
                });
            }
        }
        Ok(pack)
    }
}
