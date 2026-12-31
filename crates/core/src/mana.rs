//! Mana costs, mana pools and the payment solver.

use crate::types::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

/// One coloured, colourless or hybrid symbol: any of the listed types pays it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pip {
    One(ManaType),
    Hybrid(ManaType, ManaType),
}

impl Pip {
    pub fn any_of(self, colors: &[Color]) -> bool {
        let fits = |t: &ManaType| colors.iter().any(|c| ManaType::from(*c) == *t);
        self.options().iter().flatten().any(fits)
    }
    fn options(self) -> [Option<ManaType>; 2] {
        match self {
            Pip::One(a) => [Some(a), None],
            Pip::Hybrid(a, b) => [Some(a), Some(b)],
        }
    }
}

/// A mana cost, written as in `{2}{U}{W/B}{X}`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Hash)]
pub struct ManaCost {
    pub generic: u32,
    /// Number of `{X}` symbols.
    pub x: u32,
    pub pips: Vec<Pip>,
}

impl ManaCost {
    pub fn generic(n: u32) -> Self {
        ManaCost {
            generic: n,
            ..Default::default()
        }
    }
    /// Mana value with X as zero (rule 202.3).
    pub fn mana_value(&self) -> u32 {
        self.generic + self.pips.len() as u32
    }
    pub fn is_free(&self) -> bool {
        self.generic == 0 && self.pips.is_empty()
    }
    /// The cost once the value of X has been announced.
    pub fn with_x(&self, x: u32) -> ManaCost {
        ManaCost {
            generic: self.generic + self.x * x,
            x: 0,
            pips: self.pips.clone(),
        }
    }
    pub fn plus(&self, o: &ManaCost) -> ManaCost {
        let mut r = self.clone();
        r.generic += o.generic;
        r.x += o.x;
        r.pips.extend(&o.pips);
        r
    }
    pub fn colors(&self) -> Vec<Color> {
        Color::ALL
            .into_iter()
            .filter(|c| self.pips.iter().any(|p| p.options().contains(&Some((*c).into()))))
            .collect()
    }
    /// The cost read as an amount of mana to add. Generic counts as colourless.
    pub fn as_mana(&self) -> ManaPool {
        let mut p = ManaPool::default();
        p.0[ManaType::C as usize] = self.generic;
        for s in &self.pips {
            if let Pip::One(t) = s {
                p.0[*t as usize] += 1;
            }
        }
        p
    }
}

impl fmt::Display for ManaCost {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for _ in 0..self.x {
            write!(f, "{{X}}")?;
        }
        if self.generic > 0 || (self.pips.is_empty() && self.x == 0) {
            write!(f, "{{{}}}", self.generic)?;
        }
        for p in &self.pips {
            match p {
                Pip::One(t) => write!(f, "{{{t:?}}}")?,
                Pip::Hybrid(a, b) => write!(f, "{{{a:?}/{b:?}}}")?,
            }
        }
        Ok(())
    }
}

impl FromStr for ManaCost {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        fn ty(s: &str) -> Result<ManaType, String> {
            ManaType::ALL
                .into_iter()
                .find(|t| format!("{t:?}") == s)
                .ok_or_else(|| format!("unknown mana symbol {{{s}}}"))
        }
        let mut cost = ManaCost::default();
        let mut rest = s.trim();
        while !rest.is_empty() {
            let inner = rest.strip_prefix('{').ok_or_else(|| format!("bad mana cost {s:?}"))?;
            let end = inner.find('}').ok_or_else(|| format!("bad mana cost {s:?}"))?;
            let sym = &inner[..end];
            rest = &inner[end + 1..];
            if let Ok(n) = sym.parse::<u32>() {
                cost.generic += n;
            } else if sym == "X" {
                cost.x += 1;
            } else if let Some((a, b)) = sym.split_once('/') {
                cost.pips.push(Pip::Hybrid(ty(a)?, ty(b)?));
            } else {
                cost.pips.push(Pip::One(ty(sym)?));
            }
        }
        Ok(cost)
    }
}

impl Serialize for ManaCost {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for ManaCost {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// Amounts of mana in the order W, U, B, R, G, C.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ManaPool(pub [u32; 6]);

impl ManaPool {
    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }
    pub fn add(&mut self, o: &ManaPool) {
        for i in 0..6 {
            self.0[i] += o.0[i];
        }
    }
    pub fn subtract(&mut self, o: &ManaPool) {
        for i in 0..6 {
            self.0[i] -= o.0[i];
        }
    }
    pub fn times(&self, n: u32) -> ManaPool {
        ManaPool(self.0.map(|v| v * n))
    }
}

impl fmt::Display for ManaPool {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for t in ManaType::ALL {
            for _ in 0..self.0[t as usize] {
                write!(f, "{{{t:?}}}")?;
            }
        }
        Ok(())
    }
}

/// A mana ability that can be used while paying.
#[derive(Clone, Debug)]
pub struct ManaSource {
    pub object: ObjectId,
    /// What it can add; the player picks one.
    pub alternatives: Vec<ManaPool>,
    /// Which ability gives the alternative at the same position.
    pub abilities: Vec<usize>,
    /// Using it gives up the permanent, so the solver keeps it for last.
    pub sacrifices: bool,
}

/// How to pay a cost: which sources to use, and what to spend afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payment {
    /// `(source index, alternative index)`.
    pub uses: Vec<(usize, usize)>,
    pub spend: ManaPool,
}

/// Finds a way to pay `cost`, or proves that none exists.
pub fn solve(pool: &ManaPool, sources: &[ManaSource], cost: &ManaCost) -> Option<Payment> {
    debug_assert_eq!(cost.x, 0);
    let most: u32 = sources
        .iter()
        .map(|s| s.alternatives.iter().map(|a| a.total()).max().unwrap_or(0))
        .sum();
    if pool.total() + most < cost.mana_value() {
        return None;
    }
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by_key(|&i| {
        let s = &sources[i];
        let biggest = s.alternatives.iter().map(|a| a.total()).max().unwrap_or(0);
        (s.sacrifices, s.alternatives.len(), biggest)
    });
    let mut pips = cost.pips.clone();
    pips.sort_by_key(|p| matches!(p, Pip::Hybrid(..)));
    let mut search = Search {
        sources,
        order,
        pips,
        generic: cost.generic,
        used: vec![false; sources.len()],
        uses: vec![],
    };
    let spend = search.pay(0, *pool, ManaPool::default())?;
    Some(Payment {
        uses: search.uses,
        spend,
    })
}

struct Search<'a> {
    sources: &'a [ManaSource],
    order: Vec<usize>,
    pips: Vec<Pip>,
    generic: u32,
    used: Vec<bool>,
    uses: Vec<(usize, usize)>,
}

impl Search<'_> {
    fn pay(&mut self, i: usize, free: ManaPool, spent: ManaPool) -> Option<ManaPool> {
        let Some(&pip) = self.pips.get(i) else {
            return self.pay_generic(free, spent);
        };
        // Mana that is already available.
        for t in pip.options().into_iter().flatten() {
            if free.0[t as usize] > 0 {
                let (mut f, mut s) = (free, spent);
                f.0[t as usize] -= 1;
                s.0[t as usize] += 1;
                if let Some(r) = self.pay(i + 1, f, s) {
                    return Some(r);
                }
            }
        }
        // Otherwise use a source; identical sources are only tried once.
        let mut tried: Vec<ManaPool> = vec![];
        for k in 0..self.order.len() {
            let si = self.order[k];
            if self.used[si] {
                continue;
            }
            let src = &self.sources[si];
            for (ai, alt) in src.alternatives.iter().enumerate() {
                let Some(t) = pip.options().into_iter().flatten().find(|t| alt.0[*t as usize] > 0) else {
                    continue;
                };
                // Two sources with one identical alternative can still differ in the others.
                if src.alternatives.len() == 1 {
                    if tried.contains(alt) {
                        continue;
                    }
                    tried.push(*alt);
                }
                let (mut f, mut s) = (free, spent);
                f.add(alt);
                f.0[t as usize] -= 1;
                s.0[t as usize] += 1;
                self.used[si] = true;
                self.uses.push((si, ai));
                if let Some(r) = self.pay(i + 1, f, s) {
                    return Some(r);
                }
                self.uses.pop();
                self.used[si] = false;
            }
        }
        None
    }

    fn pay_generic(&mut self, mut free: ManaPool, mut spent: ManaPool) -> Option<ManaPool> {
        let mark = self.uses.len();
        for k in 0..self.order.len() {
            if free.total() >= self.generic {
                break;
            }
            let si = self.order[k];
            if self.used[si] {
                continue;
            }
            let alts = &self.sources[si].alternatives;
            let Some(ai) = (0..alts.len()).max_by_key(|&a| (alts[a].total(), std::cmp::Reverse(a))) else {
                continue;
            };
            free.add(&alts[ai]);
            self.used[si] = true;
            self.uses.push((si, ai));
        }
        if free.total() < self.generic {
            for (si, _) in self.uses.drain(mark..) {
                self.used[si] = false;
            }
            return None;
        }
        for _ in 0..self.generic {
            // Colourless first, then whatever there is most of.
            let t = if free.0[5] > 0 {
                5
            } else {
                (0..5).max_by_key(|&t| (free.0[t], std::cmp::Reverse(t))).unwrap()
            };
            free.0[t] -= 1;
            spent.0[t] += 1;
        }
        Some(spent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(id: u32, alts: &[&str]) -> ManaSource {
        ManaSource {
            object: ObjectId(id),
            abilities: vec![0; alts.len()],
            alternatives: alts.iter().map(|a| a.parse::<ManaCost>().unwrap().as_mana()).collect(),
            sacrifices: false,
        }
    }
    fn cost(s: &str) -> ManaCost {
        s.parse().unwrap()
    }

    #[test]
    fn parses_and_prints() {
        for s in ["{X}{2}{U}{U}", "{W/B}{R}", "{0}", "{C}"] {
            assert_eq!(cost(s).to_string().parse::<ManaCost>().unwrap(), cost(s));
        }
        assert!("{Q}".parse::<ManaCost>().is_err());
        assert!("2".parse::<ManaCost>().is_err());
    }

    #[test]
    fn keeps_flexible_sources_for_the_colour_that_needs_them() {
        let s = [src(1, &["{W}", "{U}"]), src(2, &["{W}"])];
        let p = solve(&ManaPool::default(), &s, &cost("{W}{U}")).unwrap();
        assert_eq!(p.spend, cost("{W}{U}").as_mana());
        assert!(solve(&ManaPool::default(), &s, &cost("{U}{U}")).is_none());
    }

    #[test]
    fn big_sources_pay_generic_and_leave_the_rest() {
        let s = [src(1, &["{C}{C}"]), src(2, &["{G}"])];
        assert!(solve(&ManaPool::default(), &s, &cost("{2}{G}")).is_some());
        assert!(solve(&ManaPool::default(), &s, &cost("{3}{G}")).is_none());
        assert!(solve(&ManaPool::default(), &s, &cost("{G}{G}")).is_none());
    }

    #[test]
    fn hybrid_backtracks() {
        let s = [src(1, &["{W}"]), src(2, &["{B}"])];
        assert!(solve(&ManaPool::default(), &s, &cost("{W/B}{W}")).is_some());
        assert!(solve(&ManaPool::default(), &s, &cost("{W/B}{B}")).is_some());
    }
}
