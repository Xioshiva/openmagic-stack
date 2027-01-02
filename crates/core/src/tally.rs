//! Values that compare many objects with each other.

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::history::Past;
use crate::subtypes::subtype_of;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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
            Quality::DamageDealt => {
                let by = |e: &Arc<Past>| match e.event {
                    Event::Damage { source, amount, .. } if source == id => amount as i32,
                    _ => 0,
                };
                Some(self.past.unwrap_or(&self.g.this_turn).iter().map(by).sum())
            }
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
            .filter(|id| self.controller(**id) == Some(you) && self.g.arriving != Some(**id));
        let symbols = |id: &ObjectId| {
            let card = self.g.db.card(self.g.objects[id].face());
            let pips = card.cost.iter().flat_map(|c| &c.pips);
            pips.filter(|p| p.any_of(colors)).count() as i32
        };
        let more = self.rules_of(you).map(|r| match r.rule {
            PlayerRule::MoreDevotion(n) => n as i32,
            _ => 0,
        });
        mine.map(symbols).sum::<i32>() + more.sum::<i32>()
    }

    /// The size of a player's party: up to one each of these creature types
    /// (rule 700.8). A creature with several of them counts for only one.
    pub(crate) fn party(&self, p: PlayerId) -> u32 {
        let roles = ["Cleric", "Rogue", "Warrior", "Wizard"];
        let of = |c: &Characteristics| (0..4).filter(|i| c.is_a(roles[*i])).collect::<Vec<_>>();
        // Which sets of roles can be filled, a bit for each set.
        let mut filled: u16 = 1;
        for c in self.map.values().filter(|c| c.controller == p && c.is_creature()) {
            let before = filled;
            for role in of(c) {
                let without = (0..16).filter(|set| before >> set & 1 == 1 && set >> role & 1 == 0);
                filled |= without.fold(0, |all, set: u16| all | 1 << (set | 1 << role));
            }
        }
        (0..16u32)
            .filter(|set| filled >> set & 1 == 1)
            .map(u32::count_ones)
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn greatest(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> i32 {
        self.numbers(of, what, ctx).into_iter().max().unwrap_or(0)
    }

    pub(crate) fn least(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> i32 {
        self.numbers(of, what, ctx).into_iter().min().unwrap_or(0)
    }

    pub(crate) fn kinds(&self, of: &Sel, what: Quality, ctx: &EffectCtx) -> i32 {
        if what == Quality::Life {
            return BTreeSet::from_iter(self.numbers(of, what, ctx)).len() as i32;
        }
        self.kinds_of(&self.objects(of, ctx), what)
    }

    /// What the number is for each of these.
    pub(crate) fn for_each_of(&self, who: &Sel, n: &Value, ctx: &EffectCtx) -> impl Iterator<Item = i32> {
        let who = self.select(who, ctx).into_iter();
        who.map(|t| {
            let ctx = EffectCtx {
                that_player: t.player().or(ctx.that_player),
                ..ctx.whose(t)
            };
            self.value(n, &ctx)
        })
        .collect::<Vec<_>>()
        .into_iter()
    }

    pub(crate) fn kinds_of(&self, of: &[ObjectId], what: Quality) -> i32 {
        let seen: BTreeSet<String> = match what {
            // Nameless objects have no name in common, and none of their own (rule 201.2b).
            Quality::Name => {
                let there = |id: &&ObjectId| self.object(**id).is_some_and(|o| o.zone == Zone::Battlefield);
                let whole = |id: &ObjectId| self.chars(*id).map(|c| c.name.clone());
                // A Room with two unlocked doors has two names (ruling).
                let (field, others): (Vec<ObjectId>, Vec<ObjectId>) = of.iter().partition(there);
                let names = field.iter().flat_map(|id| self.traits(*id, what));
                let names = names.chain(others.iter().filter_map(whole));
                names.filter(|n| !n.is_empty()).collect()
            }
            _ => of.iter().flat_map(|id| self.traits(*id, what)).collect(),
        };
        seen.len() as i32
    }

    /// What it has of this kind: its colours, its creature types, its power...
    fn traits(&self, id: ObjectId, what: Quality) -> BTreeSet<String> {
        let Some(c) = self.chars(id) else {
            return BTreeSet::new();
        };
        let number = |n: Option<i32>| n.iter().map(i32::to_string).collect();
        let basic = |s: &&String| BASIC_LAND_TYPES.iter().any(|(t, _)| t == *s);
        let creature = |s: &&String| subtype_of(s) == CardType::Creature;
        let walker = |s: &&String| subtype_of(s) == CardType::Planeswalker;
        match what {
            Quality::CardType => c.types.iter().map(|t| format!("{t:?}")).collect(),
            Quality::PermanentType => {
                let other = [CardType::Instant, CardType::Sorcery, CardType::Kindred];
                let types = c.types.iter().filter(|t| !other.contains(t));
                types.map(|t| format!("{t:?}")).collect()
            }
            Quality::Supertype => c.supertypes.iter().map(|t| format!("{t:?}")).collect(),
            Quality::Subtype => c.subtypes.iter().cloned().collect(),
            Quality::Color => c.colors.iter().map(|t| format!("{t:?}")).collect(),
            Quality::CreatureType => c.subtypes.iter().filter(creature).cloned().collect(),
            Quality::PlaneswalkerType => c.subtypes.iter().filter(walker).cloned().collect(),
            Quality::BasicLandType => c.subtypes.iter().filter(basic).cloned().collect(),
            // Both halves of a split card count (rule 201.2).
            Quality::Name => c
                .name
                .split(" // ")
                .filter(|n| !n.is_empty())
                .map(String::from)
                .collect(),
            Quality::Controller => BTreeSet::from([format!("{:?}", c.controller)]),
            Quality::Owner => self.object(id).map(|o| format!("{:?}", o.owner)).into_iter().collect(),
            Quality::Power => number(c.power),
            Quality::Toughness => number(c.toughness),
            Quality::ManaValue => number(Some(self.mana_value(id) as i32)),
            Quality::ManaCost => {
                let cost = self.object(id).and_then(|o| self.g.db.card(o.face()).cost.as_ref());
                cost.map(|c| c.in_order().to_string()).into_iter().collect()
            }
            Quality::Life | Quality::DamageDealt => BTreeSet::new(),
            Quality::Counter => self
                .object(id)
                .map(|o| {
                    o.counters
                        .iter()
                        .filter(|(_, n)| **n > 0)
                        .map(|(k, _)| k.clone())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// The most of them that have one in common.
    pub(crate) fn alike(&self, of: &[ObjectId], what: Quality) -> usize {
        if let (Quality::Name, [a, b]) = (what, of) {
            let (Some(c), Some(d)) = (self.chars(*a), self.chars(*b)) else {
                return of.len().min(1);
            };
            if self.g.db.share_a_name(c, d) {
                return 2;
            }
        }
        let any = |id: &&ObjectId| {
            let all = what == Quality::CreatureType;
            all && self.chars(**id).is_some_and(|c| c.every_creature_type)
        };
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for t in of.iter().filter(|id| !any(id)).flat_map(|id| self.traits(*id, what)) {
            *seen.entry(t).or_default() += 1;
        }
        of.iter().filter(any).count() + seen.into_values().max().unwrap_or(0)
    }

    /// Whether these two have one in common. Coat of Arms and its like ask this
    /// for every two creatures, so the usual questions have a quick answer.
    pub(crate) fn share(&self, a: ObjectId, b: ObjectId, what: Quality) -> bool {
        let (Some(c), Some(d)) = (self.chars(a), self.chars(b)) else {
            return false;
        };
        let creature = |s: &String| subtype_of(s) == CardType::Creature;
        match what {
            Quality::CreatureType => match (c.every_creature_type, d.every_creature_type) {
                (true, true) => true,
                (true, false) => d.subtypes.iter().any(creature),
                (false, true) => c.subtypes.iter().any(creature),
                (false, false) => c.subtypes.iter().any(|s| d.subtypes.contains(s) && creature(s)),
            },
            Quality::Color => c.colors.iter().any(|x| d.colors.contains(x)),
            Quality::CardType => c.types.iter().any(|t| d.types.contains(t)),
            _ => self.alike(&[a, b], what) == 2,
        }
    }

    /// Whether these can be chosen together.
    pub(crate) fn within(&self, limit: &PickLimit, all: &[ObjectId], ctx: &EffectCtx) -> bool {
        match limit {
            PickLimit::Total { of, at_most } => {
                let of = |id: &ObjectId| self.numbers(&Sel::These(vec![Target::Object(*id)]), *of, ctx);
                all.iter().flat_map(of).sum::<i32>() <= self.value(at_most, ctx)
            }
            PickLimit::Different(what) => {
                let rest = |i: usize| all[i + 1..].iter().map(move |b| [all[i], *b]);
                (0..all.len()).flat_map(rest).all(|two| self.kinds_of(&two, *what) > 1)
            }
            PickLimit::Same(what) => self.alike(all, *what) == all.len(),
            PickLimit::EachOf(kinds) => {
                let mut taken: Vec<Option<usize>> = vec![None; kinds.len()];
                (0..all.len()).all(|i| self.stands_for(i, all, kinds, ctx, &mut taken, &mut vec![]))
            }
        }
    }

    /// Finds a kind for this one that no other needs.
    fn stands_for(
        &self,
        i: usize,
        all: &[ObjectId],
        kinds: &[Filter],
        ctx: &EffectCtx,
        taken: &mut Vec<Option<usize>>,
        tried: &mut Vec<usize>,
    ) -> bool {
        for (k, kind) in kinds.iter().enumerate() {
            if tried.contains(&k) || !self.matches(all[i], kind, ctx.pov()) {
                continue;
            }
            tried.push(k);
            if taken[k].is_none_or(|other| self.stands_for(other, all, kinds, ctx, taken, tried)) {
                taken[k] = Some(i);
                return true;
            }
        }
        false
    }
}
