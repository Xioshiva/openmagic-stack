//! Which cards can lead a deck, alone or together (rules 903.3, 903.12c, 702.124).

use crate::{Deck, DeckRules, Format};
use rules_core::{CardDb, CardDef, CardType, Filter, Keyword, NamedKeyword, Supertype, Value};
use serde::{Deserialize, Serialize};

/// Which cards lead the decks of a format with commanders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leaders {
    /// A legendary creature, Vehicle or Spacecraft, or two cards that say so.
    #[default]
    Commander,
    /// Legendary planeswalkers as well (rule 903.12c).
    Brawl,
    /// A planeswalker and its signature spell, an instant or a sorcery.
    Oathbreaker,
}

impl Leaders {
    /// Whether it can be the only one.
    pub fn can_lead(self, d: &CardDef) -> bool {
        match self {
            Leaders::Commander => can_lead(d),
            Leaders::Brawl => can_lead(d) || is_legendary(d, CardType::Planeswalker),
            Leaders::Oathbreaker => false,
        }
    }

    /// Whether it can lead a deck, alone or together with one that is chosen for it.
    pub(crate) fn can_come_first(self, d: &CardDef) -> bool {
        match self {
            Leaders::Oathbreaker => d.types.contains(&CardType::Planeswalker),
            _ => self.can_lead(d),
        }
    }

    /// Whether these two can lead a deck together.
    pub fn can_lead_together(self, a: &CardDef, b: &CardDef) -> bool {
        match self {
            Leaders::Oathbreaker => is_signed(a, b) || is_signed(b, a),
            _ => can_lead_together(a, b),
        }
    }
}

fn is_signed(walker: &CardDef, spell: &CardDef) -> bool {
    walker.types.contains(&CardType::Planeswalker) && is_spell(spell)
}

/// Whether it can only be a signature spell. Its colours do not count for the deck.
pub(crate) fn is_spell(d: &CardDef) -> bool {
    d.types.contains(&CardType::Instant) || d.types.contains(&CardType::Sorcery)
}

impl DeckRules {
    /// The deck with each of its cards that can lead it: what the list itself says
    /// comes first, and then those that the other cards fit best. Empty if there is
    /// none, and in formats without commanders.
    pub fn with_leaders(&self, deck: &Deck, db: &CardDb) -> Vec<Deck> {
        if !self.commander {
            return vec![];
        }
        let deck = &deck.with_short_names(db);
        let main = deck.main.iter().filter(|c| c.1 > 0).map(|c| &c.0);
        let names: Vec<&String> = deck.commanders.iter().chain(main).collect();
        let cards: Vec<(&String, &CardDef)> = names
            .iter()
            .enumerate()
            .filter(|(i, n)| !names[..*i].contains(n))
            .filter_map(|(_, n)| Some((*n, &**db.read(db.find(n)?).ok()?)))
            .collect();
        let alone = cards.iter().filter(|(_, d)| self.leaders.can_lead(d));
        let mut found: Vec<Vec<&String>> = alone.map(|(n, _)| vec![*n]).collect();
        for (i, (a, x)) in cards.iter().enumerate() {
            let partners = cards[i + 1..]
                .iter()
                .filter(|(_, y)| self.leaders.can_lead_together(x, y));
            // The planeswalker stands before its spell.
            let pair = |b| if is_spell(x) { vec![b, *a] } else { vec![*a, b] };
            found.extend(partners.map(|(b, _)| pair(*b)));
        }
        let mut decks: Vec<(u64, Deck)> = found
            .into_iter()
            .map(|leaders| {
                let led = deck.led_by(&leaders);
                let wrong = self.check(&led, db).into_iter().filter_map(|p| p.card);
                let copies = |card: String| led.main.iter().filter(|c| c.0 == card).map(|c| c.1 as u64).sum::<u64>();
                (wrong.map(copies).sum(), led)
            })
            .collect();
        decks.sort_by_key(|d| d.0);
        let said = Some(deck).filter(|d| !d.commanders.is_empty());
        let others = decks.into_iter().map(|d| d.1);
        said.cloned()
            .into_iter()
            .chain(others.filter(|d| d.commanders != deck.commanders))
            .collect()
    }
}

impl Deck {
    /// The same cards with these commanders. Those that led it before go into the main deck.
    fn led_by(&self, leaders: &[&String]) -> Deck {
        let mut out = self.clone();
        out.main.extend(out.commanders.drain(..).map(|c| (c, 1)));
        for name in leaders {
            let line = out.main.iter_mut().find(|c| c.0 == **name && c.1 > 0);
            line.expect("it is in the deck").1 -= 1;
            out.commanders.push(name.to_string());
        }
        out.main.retain(|c| c.1 > 0);
        out
    }
}

fn keyword<'a>(d: &'a CardDef, name: &str) -> Option<&'a NamedKeyword> {
    d.keywords.iter().find_map(|k| match k {
        Keyword::Named(k) if k.name == name => Some(&**k),
        _ => None,
    })
}

fn is_legendary(d: &CardDef, t: CardType) -> bool {
    d.supertypes.contains(&Supertype::Legendary) && d.types.contains(&t)
}

fn has_subtype(d: &CardDef, s: &str) -> bool {
    d.subtypes.iter().any(|t| t == s)
}

/// Whether it can be the only commander.
pub(crate) fn can_lead(d: &CardDef) -> bool {
    let ship = has_subtype(d, "Vehicle") || has_subtype(d, "Spacecraft") && d.power.is_some();
    is_legendary(d, CardType::Creature)
        || is_legendary(d, CardType::Artifact) && ship
        || keyword(d, "can_be_commander").is_some()
}

/// Whether these two can lead a deck together.
pub(crate) fn can_lead_together(a: &CardDef, b: &CardDef) -> bool {
    // Both need the same one, and different ones do not mix (rule 702.124f).
    let both = [
        "partner",
        "friends_forever",
        "character_select",
        "father_and_son",
        "survivors",
    ];
    if can_lead(a) && can_lead(b) && both.iter().any(|k| keyword(a, k).is_some() && keyword(b, k).is_some()) {
        return true;
    }
    let names = |a: &CardDef, b: &CardDef| {
        let with = keyword(a, "partner_with").and_then(|k| k.filter.as_ref());
        with == Some(&Filter::Named(b.name.clone()))
    };
    let helps = |a: &CardDef, b: &CardDef| {
        let background = is_legendary(b, CardType::Enchantment) && has_subtype(b, "Background");
        let doctor = is_legendary(b, CardType::Creature)
            && has_subtype(b, "Doctor")
            && has_subtype(b, "Time Lord")
            && b.subtypes.len() == 2;
        can_lead(a)
            && (keyword(a, "choose_a_background").is_some() && background
                || keyword(a, "doctors_companion").is_some() && doctor)
    };
    let both_lead = can_lead(a) && can_lead(b);
    both_lead && names(a, b) && names(b, a) || helps(a, b) || helps(b, a)
}

/// How many copies a deck may have, if the card itself says something about it.
pub(crate) fn own_limit(d: &CardDef) -> Option<u64> {
    if keyword(d, "any_number_in_deck").is_some() {
        return Some(u64::MAX);
    }
    match keyword(d, "number_in_deck")?.number {
        Some(Value::N(n)) => u64::try_from(n).ok(),
        _ => None,
    }
}
