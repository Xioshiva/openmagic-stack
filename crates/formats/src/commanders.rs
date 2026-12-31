//! Which cards can lead a Commander deck, alone or together (rules 903.3, 702.124).

use rules_core::{CardDef, CardType, Filter, Keyword, NamedKeyword, Supertype, Value};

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
