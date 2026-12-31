//! Values that compare many objects with each other.

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::subtypes::subtype_of;
use crate::types::*;
use std::collections::BTreeSet;

impl Look<'_> {
    fn numbers(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> Vec<i32> {
        if what == Quality::Life {
            return (self.players(of, ctx).into_iter())
                .map(|p| self.g.player(p).life)
                .collect();
        }
        let number = |id: ObjectId| match what {
            Quality::Power => self.chars(id)?.power,
            Quality::Toughness => self.chars(id)?.toughness,
            Quality::ManaValue => Some(self.mana_value(id) as i32),
            _ => None,
        };
        self.objects(of, ctx).into_iter().filter_map(number).collect()
    }

    /// Hybrid symbols count once, also if both colours are asked for (rule 700.5a).
    pub(crate) fn devotion(&self, colors: &[Color], you: PlayerId) -> i32 {
        let mine = self
            .g
            .battlefield
            .iter()
            .filter(|id| self.controller(**id) == Some(you));
        let symbols = |id: &ObjectId| {
            let card = self.g.db.card(self.g.objects[id].face());
            let pips = card.cost.iter().flat_map(|c| &c.pips);
            pips.filter(|p| p.any_of(colors)).count() as i32
        };
        mine.map(symbols).sum()
    }

    pub(crate) fn greatest(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> i32 {
        self.numbers(of, what, ctx).into_iter().max().unwrap_or(0)
    }

    pub(crate) fn least(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> i32 {
        self.numbers(of, what, ctx).into_iter().min().unwrap_or(0)
    }

    pub(crate) fn kinds(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> i32 {
        if matches!(
            what,
            Quality::Power | Quality::Toughness | Quality::ManaValue | Quality::Life
        ) {
            return BTreeSet::from_iter(self.numbers(of, what, ctx)).len() as i32;
        }
        let basic = |s: &String| BASIC_LAND_TYPES.iter().any(|(t, _)| t == s);
        let creature = |s: &String| subtype_of(s) == CardType::Creature;
        let mut seen = BTreeSet::new();
        for c in self.objects(of, ctx).into_iter().filter_map(|id| self.chars(id)) {
            match what {
                Quality::CardType => seen.extend(c.types.iter().map(|t| format!("{t:?}"))),
                Quality::Color => seen.extend(c.colors.iter().map(|t| format!("{t:?}"))),
                Quality::CreatureType => seen.extend(c.subtypes.iter().filter(|s| creature(s)).cloned()),
                Quality::BasicLandType => seen.extend(c.subtypes.iter().filter(|s| basic(s)).cloned()),
                // Nameless objects have no name in common, and none of their own (rule 201.2b).
                _ if c.name.is_empty() => {}
                _ => {
                    seen.insert(c.name.clone());
                }
            }
        }
        seen.len() as i32
    }
}
