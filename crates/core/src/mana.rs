//! Mana costs, mana pools and the payment solver.

use crate::card::ManaRule;
use crate::types::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, VecDeque};
use std::{fmt, str::FromStr, sync::Arc};

/// One symbol of a cost, apart from numbers and `{X}`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pip {
    One(ManaType),
    Hybrid(ManaType, ManaType),
    /// `{2/W}`: the colour, or two mana of any kind.
    TwoOr(Color),
    /// `{W/P}`: the colour, or 2 life (rule 107.4f).
    Phyrexian(Color),
    /// `{W/U/P}`
    PhyrexianHybrid(Color, Color),
    /// `{S}`: any mana from a snow permanent (rule 107.4h).
    Snow,
    /// `{1/T}`: one generic mana, or tapping an artifact or creature: a part of
    /// a waterbend cost (rule 701.67a).
    Tap,
}

impl Pip {
    pub fn any_of(self, colors: &[Color]) -> bool {
        let fits = |t: &ManaType| colors.iter().any(|c| ManaType::from(*c) == *t);
        self.options().iter().flatten().any(fits)
    }
    pub(crate) fn options(self) -> [Option<ManaType>; 2] {
        match self {
            Pip::One(a) => [Some(a), None],
            Pip::Hybrid(a, b) => [Some(a), Some(b)],
            Pip::TwoOr(c) | Pip::Phyrexian(c) => [Some(c.into()), None],
            Pip::PhyrexianHybrid(a, b) => [Some(a.into()), Some(b.into())],
            Pip::Snow | Pip::Tap => [None, None],
        }
    }
    /// Whether 2 life can pay for it.
    pub fn is_phyrexian(self) -> bool {
        matches!(self, Pip::Phyrexian(_) | Pip::PhyrexianHybrid(..))
    }
    /// Rules 202.3f, 202.3g.
    pub(crate) fn mana_value(self) -> u32 {
        if let Pip::TwoOr(_) = self {
            2
        } else {
            1
        }
    }
    /// The same, but 2 life pay for this colour, too.
    pub(crate) fn or_life(self, color: Color) -> Pip {
        let as_color = |t: ManaType| Color::ALL.into_iter().find(|c| ManaType::from(*c) == t);
        match self {
            Pip::One(t) if t == color.into() => Pip::Phyrexian(color),
            Pip::Hybrid(a, b) if a == color.into() || b == color.into() => match (as_color(a), as_color(b)) {
                (Some(a), Some(b)) => Pip::PhyrexianHybrid(a, b),
                _ => self,
            },
            _ => self,
        }
    }
    /// Whether 2 life can pay for it.
    /// The same symbol if no life can be paid for it.
    pub fn without_life(self) -> Self {
        match self {
            Pip::Phyrexian(c) => Pip::One(c.into()),
            Pip::PhyrexianHybrid(a, b) => Pip::Hybrid(a.into(), b.into()),
            other => other,
        }
    }
    pub fn takes_life(self) -> bool {
        matches!(self, Pip::Phyrexian(_) | Pip::PhyrexianHybrid(..))
    }
    /// What pays for it, apart from two mana or life. A kind that counts as
    /// nothing in `as_though` only counts as colourless mana.
    fn accepts(self, any: AnyMana, as_though: &[(ManaType, Kinds)]) -> Kinds {
        let any_mana = match any {
            AnyMana::Type => true,
            AnyMana::Color => self != Pip::One(ManaType::C),
            AnyMana::No | AnyMana::Snow | AnyMana::Colorless => false,
        };
        let c = plain(ManaType::C);
        let snow = match any {
            AnyMana::Snow if self != Pip::One(ManaType::C) => ALL_SNOW,
            AnyMana::Colorless if !matches!(self, Pip::Snow) => c | c << SNOW,
            _ => 0,
        };
        snow | match self {
            Pip::Snow => ALL_SNOW,
            Pip::Tap => ALL_MANA | HELP_COLORS | OTHER_HELP | TAPPING,
            _ if any_mana => ALL_MANA | self.helpers(),
            _ => {
                let kinds = self.options().into_iter().flatten().map(plain);
                let of = |k: Kinds| {
                    as_though
                        .iter()
                        .filter(|(_, to)| to & k != 0)
                        .fold(k, |k, (t, _)| k | plain(*t))
                };
                let all = kinds.map(of).fold(0, |all, k| all | k | k << SNOW);
                // Mana that can only be spent as though it were colourless.
                let dull = as_though.iter().filter(|(_, to)| *to == 0);
                let dull = dull.fold(0, |all, (t, _)| all | plain(*t) | plain(*t) << SNOW);
                let paid = if all & c != 0 { all | dull } else { all & !dull };
                self.helpers() | paid
            }
        }
    }
    /// The creatures that can pay for it with convoke.
    fn helpers(self) -> Kinds {
        let kinds = self.options().into_iter().flatten().map(plain);
        kinds.fold(0, |all, k| all | k << HELP) & HELP_COLORS
    }
}

impl fmt::Display for Pip {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Pip::One(t) => write!(f, "{{{t:?}}}"),
            Pip::Hybrid(a, b) => write!(f, "{{{a:?}/{b:?}}}"),
            Pip::TwoOr(c) => write!(f, "{{2/{c:?}}}"),
            Pip::Phyrexian(c) => write!(f, "{{{c:?}/P}}"),
            Pip::PhyrexianHybrid(a, b) => write!(f, "{{{a:?}/{b:?}/P}}"),
            Pip::Snow => write!(f, "{{S}}"),
            Pip::Tap => write!(f, "{{1/T}}"),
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
    /// How many of the `{X}` symbols are `{X/T}`, see [`Pip::Tap`].
    pub(crate) x_taps: u32,
    /// "Costs at least three mana to cast": how much mana has to be paid in
    /// all, also if `{2/W}` is paid with one or `{W/P}` with life.
    pub(crate) least: u32,
}

impl ManaCost {
    /// Whether {C} is a part of it.
    pub(crate) fn asks_for_colorless(&self) -> bool {
        self.pips.contains(&Pip::One(ManaType::C))
    }
    pub fn generic(n: u32) -> Self {
        ManaCost {
            generic: n,
            ..Default::default()
        }
    }
    /// Mana value with X as zero (rule 202.3).
    pub fn mana_value(&self) -> u32 {
        self.generic + self.pips.iter().map(|p| p.mana_value()).sum::<u32>()
    }
    pub fn is_free(&self) -> bool {
        self.generic == 0 && self.pips.is_empty()
    }
    /// The cost once the value of X has been announced.
    pub fn with_x(&self, x: u32) -> ManaCost {
        let mut r = self.clone();
        r.generic += (self.x - self.x_taps) * x;
        r.pips.extend((0..self.x_taps * x).map(|_| Pip::Tap));
        (r.x, r.x_taps) = (0, 0);
        r
    }
    /// The same as a waterbend cost: artifacts and creatures can be tapped for
    /// its generic mana.
    pub(crate) fn by_tapping(&self) -> ManaCost {
        let mut r = self.clone();
        r.x_taps = r.x;
        r.pips.extend((0..r.generic).map(|_| Pip::Tap));
        r.generic = 0;
        r
    }
    /// Without what is there because of [`ManaCost::by_tapping`].
    pub(crate) fn without_tapping(&self) -> ManaCost {
        let mut r = self.clone();
        r.pips.retain(|p| *p != Pip::Tap);
        r.x -= r.x_taps;
        r.x_taps = 0;
        r
    }
    pub fn plus(&self, o: &ManaCost) -> ManaCost {
        let mut r = self.clone();
        r.generic += o.generic;
        r.x += o.x;
        r.x_taps += o.x_taps;
        r.least = r.least.max(o.least);
        r.pips.extend(&o.pips);
        r
    }
    /// The same symbols in an order that does not depend on how it was written.
    pub(crate) fn in_order(&self) -> ManaCost {
        let mut r = self.clone();
        r.pips.sort_by_key(|p| p.to_string());
        r
    }
    /// Whether the same symbol is there more than once. A split card has the symbols of
    /// both halves, so {1}{R} and {1}{U} have {1} twice (rule 709.4b).
    pub(crate) fn repeats(halves: &[&ManaCost]) -> bool {
        fn twice<T: PartialEq>(all: Vec<T>) -> bool {
            all.iter().enumerate().any(|(i, x)| all[..i].contains(x))
        }
        halves.iter().map(|c| c.x).sum::<u32>() > 1
            || twice(halves.iter().flat_map(|c| &c.pips).collect())
            || twice(halves.iter().map(|c| c.generic).filter(|n| *n > 0).collect())
    }
    /// What is left once so much generic mana was paid.
    pub(crate) fn without_generic(&self, n: u32) -> ManaCost {
        ManaCost {
            generic: self.generic.saturating_sub(n),
            least: self.least.saturating_sub(n),
            ..self.clone()
        }
    }
    /// Less, as far as that is there (rule 118.7).
    pub(crate) fn minus(&self, o: &ManaCost) -> ManaCost {
        let mut r = self.clone();
        r.reduce(o, false);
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

    /// The amounts that an effect could add that adds this cost as mana (rules
    /// 106.8 to 106.11). X is 0.
    pub(crate) fn as_each_mana(&self) -> Vec<ManaPool> {
        let c = |n| ManaPool::one(ManaType::C).times(n);
        let mut all = vec![c(self.generic)];
        for pip in &self.pips {
            let halves = match *pip {
                Pip::One(t) => vec![ManaPool::one(t)],
                Pip::Hybrid(a, b) => vec![ManaPool::one(a), ManaPool::one(b)],
                Pip::TwoOr(a) => vec![ManaPool::one(a.into()), c(2)],
                Pip::Phyrexian(a) => vec![ManaPool::one(a.into())],
                Pip::PhyrexianHybrid(a, b) => vec![ManaPool::one(a.into()), ManaPool::one(b.into())],
                Pip::Snow | Pip::Tap => vec![c(1)],
            };
            let mut next: Vec<ManaPool> = vec![];
            for (so_far, half) in all.iter().flat_map(|a| halves.iter().map(move |h| (a, h))) {
                let mut sum = *so_far;
                sum.add(half);
                if !next.contains(&sum) {
                    next.push(sum);
                }
            }
            all = next;
        }
        all
    }

    /// What is left once a creature or a card has paid for a part: for a
    /// symbol of this colour, or for one generic mana.
    pub(crate) fn helped(&self, by: Help, color: Option<Color>) -> Option<ManaCost> {
        let mut rest = self.clone();
        rest.least = rest.least.saturating_sub(1);
        if by == Help::Waterbend || color.is_none() && rest.generic == 0 && rest.pips.contains(&Pip::Tap) {
            return rest.without(Pip::Tap);
        }
        if let Some(c) = color {
            // Keep the symbols that something else can pay for more easily.
            let choices = |p: &Pip| p.options().iter().flatten().count() + usize::from(p.takes_life());
            let open = rest.pips.iter().enumerate().filter(|(_, p)| p.any_of(&[c]));
            let (at, _) = open.min_by_key(|(_, p)| choices(p))?;
            rest.pips.remove(at);
        } else if rest.generic > 0 {
            rest.generic -= 1;
        } else {
            let at = rest.pips.iter().position(|p| matches!(p, Pip::TwoOr(_)))?;
            rest.pips.remove(at);
            rest.generic = 1;
        }
        Some(rest)
    }

    /// What is left without this symbol.
    pub(crate) fn without(&self, pip: Pip) -> Option<ManaCost> {
        let mut rest = self.clone();
        rest.pips.remove(rest.pips.iter().position(|p| *p == pip)?);
        Some(rest)
    }
}

impl fmt::Display for ManaCost {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        (self.x_taps..self.x).try_for_each(|_| write!(f, "{{X}}"))?;
        (0..self.x_taps).try_for_each(|_| write!(f, "{{X/T}}"))?;
        if self.generic > 0 || (self.pips.is_empty() && self.x == 0) {
            write!(f, "{{{}}}", self.generic)?;
        }
        self.pips.iter().try_for_each(|p| write!(f, "{p}"))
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
        fn color(s: &str) -> Result<Color, String> {
            let found = Color::ALL.into_iter().find(|c| format!("{c:?}") == s);
            found.ok_or_else(|| format!("unknown colour {s:?} in a mana cost"))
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
                continue;
            }
            let parts: Vec<&str> = sym.split('/').collect();
            cost.pips.push(match parts[..] {
                ["X"] => {
                    cost.x += 1;
                    continue;
                }
                ["least", n] => {
                    cost.least = n.parse().map_err(|_| format!("bad mana cost {s:?}"))?;
                    continue;
                }
                ["X", "T"] => {
                    cost.x += 1;
                    cost.x_taps += 1;
                    continue;
                }
                ["S"] => Pip::Snow,
                ["1", "T"] => Pip::Tap,
                ["2", c] => Pip::TwoOr(color(c)?),
                [c, "P"] => Pip::Phyrexian(color(c)?),
                [a, b, "P"] => Pip::PhyrexianHybrid(color(a)?, color(b)?),
                [a, b] => Pip::Hybrid(ty(a)?, ty(b)?),
                _ => Pip::One(ty(sym)?),
            });
        }
        Ok(cost)
    }
}

impl Serialize for ManaCost {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.least {
            0 => s.collect_str(self),
            n => s.collect_str(&format_args!("{self}{{least/{n}}}")),
        }
    }
}
impl<'de> Deserialize<'de> for ManaCost {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// A pool has no room for more, whatever doubles it. X is 999 at most, so
/// nothing costs that much.
const MOST_OF_A_TYPE: u32 = 2_000;

/// Amounts of mana in the order W, U, B, R, G, C.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ManaPool(pub [u32; 6]);

impl ManaPool {
    /// One mana of this type.
    pub fn one(t: ManaType) -> Self {
        let mut out = ManaPool::default();
        out.0[t as usize] = 1;
        out
    }
    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }
    pub fn add(&mut self, o: &ManaPool) {
        for i in 0..6 {
            self.0[i] = (self.0[i] + o.0[i]).min(MOST_OF_A_TYPE);
        }
    }
    pub fn subtract(&mut self, o: &ManaPool) {
        for i in 0..6 {
            self.0[i] -= o.0[i];
        }
    }
    pub fn times(&self, n: u32) -> ManaPool {
        ManaPool(self.0.map(|v| v.saturating_mul(n).min(MOST_OF_A_TYPE)))
    }
}

impl fmt::Display for ManaPool {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for t in ManaType::ALL {
            match self.0[t as usize] {
                n @ 0..100 => (0..n).try_for_each(|_| write!(f, "{{{t:?}}}"))?,
                n => write!(f, "{n}x{{{t:?}}}")?,
            }
        }
        Ok(())
    }
}

/// What kind of permanent mana came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaFrom {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub snow: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub treasure: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub creature: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artifact: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desert: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cave: bool,
    /// Only noted if something in the game minds it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub basic_land: bool,
}

/// One mana with something special about it. Its amount is in the
/// [`ManaPool`] of the player as well.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mana {
    pub kind: ManaType,
    #[serde(flatten)]
    pub from: ManaFrom,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<Arc<ManaRule>>,
}

// ---- The payment solver ----

/// What one mana, or one creature that helps, can pay for: a bit for each kind.
pub(crate) type Kinds = u32;
/// Bits 0 to 5 are the types of mana, 6 to 11 the same from snow permanents.
const SNOW: u32 = 6;
/// Bits 12 to 16 are the colours of helping creatures. Other help only pays
/// for generic mana.
const HELP: u32 = 12;
const HELP_COLORS: Kinds = 0b11111 << HELP;
const OTHER_HELP: Kinds = 1 << 17;
/// What only pays for a part of a waterbend cost.
const TAPPING: Kinds = 1 << 18;
/// Mana that can't pay generic costs.
const NOT_GENERIC: Kinds = 1 << 19;
/// Mana that can only be spent on what is paid for, not on mana abilities.
const BOUND: Kinds = 1 << 20;
const ALL_SNOW: Kinds = 0b111111 << SNOW;
const ALL_MANA: Kinds = ALL_SNOW | 0b111111;
/// How many ways to use sources with several bigger alternatives are tried.
const TRIES: u32 = 3000;

fn plain(t: ManaType) -> Kinds {
    1 << t as u32
}
/// Any of these types.
pub(crate) fn kinds_of(types: &[ManaType]) -> Kinds {
    types.iter().fold(0, |all, t| all | plain(*t))
}
fn limits(not_generic: bool, bound: bool) -> Kinds {
    let mark = |so: bool, mark: Kinds| if so { mark } else { 0 };
    mark(not_generic, NOT_GENERIC) | mark(bound, BOUND)
}
fn mana_kind(t: ManaType, snow: bool) -> Kinds {
    plain(t) << if snow { SNOW } else { 0 }
}

/// Whether mana counts as something that it is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnyMana {
    #[default]
    No,
    /// Mana from snow sources as though it were mana of any colour.
    Snow,
    /// As though it were mana of any colour.
    Color,
    /// As though it were mana of any type, which includes colourless.
    Type,
    /// Colorless mana as though it were mana of any color.
    Colorless,
}

/// How something helps to pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Help {
    /// Tap a creature (rule 702.51).
    Convoke,
    /// Tap an artifact (rule 702.126).
    Improvise,
    /// Exile a card from the graveyard (rule 702.66).
    Delve,
    /// Tap an artifact or a creature for a waterbend cost (rule 701.67).
    Waterbend,
}

/// One way to pay for a part of a cost.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offer {
    pub object: ObjectId,
    pub gives: Gives,
    /// How much it hurts. What hurts less is used first.
    pub price: u32,
    /// Life that it costs.
    pub life: u32,
    /// It does damage, which is no reason not to use it, but the engine does
    /// not kill anybody by itself.
    pub hurts: bool,
    /// The mana that is spent on the ability, once the engine has picked it.
    pub feed: Vec<Kinds>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Gives {
    /// The mana of an ability, by its position among those of the object.
    Mana {
        ability: usize,
        mana: ManaPool,
        /// The part of it that is not from the object itself.
        others: ManaPool,
        /// That part is of no use for what is paid for.
        only_own: bool,
        snow: bool,
        /// It can't pay generic costs.
        not_generic: bool,
        /// It can't pay for mana abilities.
        bound: bool,
        /// What is sacrificed, tapped... for it, apart from the object itself.
        with: Option<ObjectId>,
    },
    /// Pays for a symbol of the colour, or for generic mana.
    Help(Help, Option<Color>),
}

impl Offer {
    /// The units that it gives.
    pub fn units(&self) -> Vec<Kinds> {
        match &self.gives {
            Gives::Help(_, Some(c)) => vec![1 << (HELP + *c as u32)],
            Gives::Help(Help::Waterbend, None) => vec![TAPPING],
            Gives::Help(..) => vec![OTHER_HELP],
            Gives::Mana {
                mana,
                others,
                only_own,
                snow,
                not_generic,
                bound,
                ..
            } => {
                let each = ManaType::ALL.into_iter().zip(mana.0.into_iter().zip(others.0));
                each.flat_map(|(t, (n, others))| {
                    (0..n).map(move |i| match i < others {
                        true if *only_own => limits(true, true),
                        other => mana_kind(t, *snow && !other) | limits(*not_generic, *bound),
                    })
                })
                .collect()
            }
        }
    }
}

/// Ways to pay of which one can be used, such as the abilities of a land.
/// What hurts least comes first.
pub(crate) type ManaSource = Vec<Offer>;

/// Mana in a pool. The position is the one in `Player::marked`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InPool {
    pub kind: ManaType,
    pub snow: bool,
    pub not_generic: bool,
    pub bound: bool,
    pub marked: Option<usize>,
}

impl InPool {
    pub fn kinds(&self) -> Kinds {
        mana_kind(self.kind, self.snow) | limits(self.not_generic, self.bound)
    }
}

/// A source that costs mana itself, such as a Signet (rule 605.3a).
#[derive(Clone, Debug)]
pub(crate) struct Convert {
    /// Its position among the sources.
    pub source: usize,
    pub cost: ManaCost,
}

/// Everything there is to pay with.
#[derive(Clone, Debug, Default)]
pub(crate) struct Budget {
    pub pool: Vec<InPool>,
    pub sources: Vec<ManaSource>,
    /// How many cards can be exiled for generic mana.
    pub delve: u32,
    /// Life that may be spent on Phyrexian symbols.
    pub life: u32,
    pub any: AnyMana,
    /// Mana of this type can be spent as though it were of these.
    pub as_though: Vec<(ManaType, Kinds)>,
    /// Sources that cost mana, all of which are used, one after the other.
    /// Each of them can only be paid for with mana that is there by then.
    pub converts: Vec<Convert>,
    /// Their order is still open, so they can pay for each other. This only
    /// tells what is impossible in any order.
    pub any_order: bool,
}

/// How to pay a cost.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Payment {
    /// `(source, offer)`, in the order of the sources.
    pub uses: Vec<(usize, usize)>,
    /// Positions in the pool.
    pub spend: Vec<usize>,
    /// Cards exiled for generic mana.
    pub delve: u32,
    /// Symbols paid with 2 life each.
    pub with_life: u32,
    /// What mana has to pay, without the part of life and helpers.
    pub rest: ManaCost,
    /// For each of `Budget::converts` the mana that is spent on it, with the
    /// source that it is from unless it was there before.
    pub feeds: Vec<Vec<(Option<usize>, Kinds)>>,
}

/// One unit that can pay for something.
#[derive(Clone, Copy, Debug)]
struct Unit {
    kinds: Kinds,
    from: Origin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Origin {
    Pool(usize),
    Source(usize),
    /// Stands for one of several bigger offers.
    Guess,
}

/// Something that one unit has to pay for.
#[derive(Clone, Copy, Debug)]
struct Need {
    /// `None` is generic mana for one of `Budget::converts`.
    pip: Option<Pip>,
    accepts: Kinds,
    /// Which one of `Budget::converts` it is for.
    of: Option<usize>,
}

impl Need {
    fn takes_life(&self) -> bool {
        self.of.is_none() && self.pip.is_some_and(Pip::takes_life)
    }
}

/// The result of [`Budget::assign`].
struct Assigned {
    needs: Vec<Need>,
    /// Which symbol each unit pays for.
    owner: Vec<Option<usize>>,
    /// Generic mana that the other units pay for, after `delve`.
    generic: u32,
    delve: u32,
    with_life: u32,
}

impl ManaCost {
    /// The same cost with colours for a part of its generic mana, those with the
    /// most colours first. `{2/G}` can be two mana of any colours, too.
    pub(crate) fn in_more_colors(&self) -> Vec<ManaCost> {
        let twos = self.pips.iter().filter(|p| matches!(p, Pip::TwoOr(_))).count();
        let mut all: Vec<(usize, ManaCost)> = vec![];
        for as_two in 0..=twos {
            let mut plain = self.clone();
            let mut left = as_two;
            plain.pips.retain(|p| {
                let gone = left > 0 && matches!(p, Pip::TwoOr(_));
                left -= usize::from(gone);
                !gone
            });
            plain.generic += 2 * as_two as u32;
            let has = |c: &Color| plain.pips.contains(&Pip::One((*c).into()));
            let new = Vec::from_iter(Color::ALL.into_iter().filter(|c| !has(c)));
            for set in 1u32..1 << new.len() {
                let n = set.count_ones();
                if n <= plain.generic {
                    let chosen = new.iter().enumerate().filter(|(i, _)| set >> i & 1 == 1);
                    let mut cost = plain.clone();
                    cost.generic -= n;
                    cost.pips.extend(chosen.map(|(_, c)| Pip::One((*c).into())));
                    all.push((5 - new.len() + n as usize, cost));
                }
            }
        }
        all.sort_by_key(|(colors, _)| std::cmp::Reverse(*colors));
        all.into_iter().map(|(_, cost)| cost).collect()
    }
}

/// Whether some of this mana could pay for it, with 0 for X. Only so much of
/// it counts if the rest was for something else, such as a tax.
pub(crate) fn could_pay(cost: &ManaCost, mana: &ManaPool, most: u32) -> bool {
    let of = |t: ManaType| vec![t; mana.0[t as usize] as usize];
    let all = ManaType::ALL.into_iter().flat_map(of);
    let plain = |kind| InPool {
        kind,
        snow: false,
        not_generic: false,
        bound: false,
        marked: None,
    };
    let b = Budget {
        pool: all.map(plain).collect(),
        ..Budget::default()
    };
    let paid = b.pay(&[], &[], &cost.with_x(0));
    paid.is_some_and(|p| p.spend.len() as u32 <= most)
}

/// Finds a way to pay `cost` that uses as few sources as possible, or proves
/// that there is none.
pub(crate) fn solve(b: &Budget, cost: &ManaCost) -> Option<Payment> {
    let mut used: Vec<usize> = (0..b.sources.len()).collect();
    let first = b.pay(&used, &[], cost)?;
    if used.is_empty() {
        return Some(first);
    }
    // Life is only for what the sources cannot pay.
    let b = &Budget {
        life: first.with_life * 2,
        ..b.clone()
    };
    // What hurts most is left out first, then what is useful for most things.
    let mut order = used.clone();
    order.sort_by_key(|&i| {
        let s = &b.sources[i];
        let prices = s.iter().map(|o| o.price);
        let most = s.iter().map(|o| o.units().len()).max();
        std::cmp::Reverse((prices.clone().min(), prices.max(), s.len(), most, i))
    });
    for i in order.into_iter().filter(|i| !b.converts.iter().any(|c| c.source == *i)) {
        let fewer: Vec<usize> = used.iter().copied().filter(|j| *j != i).collect();
        if b.pay(&fewer, &[], cost).is_some() {
            used = fewer;
        }
    }
    b.pay(&used, &[], cost)
}

/// Which offers of which sources can be used without making the rest of the
/// cost impossible to pay. Help is offered for each kind of symbol.
pub(crate) fn useful(b: &Budget, cost: &ManaCost) -> Vec<Offer> {
    let mut known: Vec<(Vec<Vec<Kinds>>, Vec<bool>)> = vec![];
    let mut out: Vec<Offer> = vec![];
    for (i, source) in b.sources.iter().enumerate() {
        let others: Vec<usize> = (0..b.sources.len()).filter(|j| *j != i).collect();
        let mut offers = source.clone();
        let generic = Gives::Help(Help::Convoke, None);
        if let Some(o) = source
            .iter()
            .find(|o| matches!(o.gives, Gives::Help(Help::Convoke, Some(_))))
        {
            offers.push(Offer {
                gives: generic,
                ..o.clone()
            });
        }
        let units: Vec<Vec<Kinds>> = offers.iter().map(Offer::units).collect();
        let at = known.iter().position(|k| k.0 == units).unwrap_or_else(|| {
            let ok = |o: &Offer| match &o.gives {
                Gives::Mana { .. } => b.pay(&others, &o.units(), cost).is_some(),
                Gives::Help(by, color) => {
                    let rest = cost.helped(*by, *color);
                    rest.is_some_and(|rest| b.pay(&others, &[], &rest).is_some())
                }
            };
            known.push((units, offers.iter().map(ok).collect()));
            known.len() - 1
        });
        for (o, ok) in offers.into_iter().zip(&known[at].1) {
            if *ok && !out.contains(&o) {
                out.push(o);
            }
        }
    }
    out
}

impl Budget {
    /// Pays with these sources and `extra` units, if that is possible.
    pub fn pay(&self, sources: &[usize], extra: &[Kinds], cost: &ManaCost) -> Option<Payment> {
        debug_assert_eq!(cost.x, 0);
        let mut units: Vec<Unit> = vec![];
        for (i, m) in self.pool.iter().enumerate() {
            units.push(Unit {
                kinds: m.kinds(),
                from: Origin::Pool(i),
            });
        }
        let from = Origin::Guess;
        units.extend(extra.iter().map(|k| Unit { kinds: *k, from }));
        // Sources that give several mana in different ways need a decision.
        let mut open: Vec<(usize, Vec<Vec<Kinds>>)> = vec![];
        for &i in sources {
            let mut each: Vec<Vec<Kinds>> = self.sources[i].iter().map(Offer::units).collect();
            if self.converts.is_empty() {
                each.iter_mut().flatten().for_each(|k| *k &= !BOUND);
            }
            let from = Origin::Source(i);
            let limits = |k: Kinds| k & (NOT_GENERIC | BOUND);
            if each.iter().all(|u| u.len() == 1 && limits(u[0]) == limits(each[0][0])) {
                let kinds = each.iter().fold(0, |k, u| k | u[0]);
                units.push(Unit { kinds, from });
            } else if let [all] = &each[..] {
                units.extend(all.iter().map(|k| Unit { kinds: *k, from }));
            } else {
                open.push((i, each));
            }
        }
        if open.is_empty() {
            return self.arrange(&units, &[], sources, cost);
        }
        // As if each of them could give everything at once.
        let mut guess = units.clone();
        for (_, each) in &open {
            let kinds = each.iter().flatten().fold(0, |k, u| k | u) & !(NOT_GENERIC | BOUND);
            let most = each.iter().map(|u| u.len()).max().unwrap_or(0);
            guess.extend((0..most).map(|_| Unit { kinds, from }));
        }
        self.arrange(&guess, &[], sources, cost)?;
        self.decide(&mut units, &open, &mut vec![], sources, cost, &mut TRIES.clone())
    }

    fn decide(
        &self,
        units: &mut Vec<Unit>,
        open: &[(usize, Vec<Vec<Kinds>>)],
        chosen: &mut Vec<(usize, usize)>,
        sources: &[usize],
        cost: &ManaCost,
        tries: &mut u32,
    ) -> Option<Payment> {
        let Some((source, offers)) = open.get(chosen.len()) else {
            *tries -= 1;
            return self.arrange(units, chosen, sources, cost);
        };
        // Equal sources are interchangeable, so their offers go up.
        let least = match chosen.last() {
            Some((_, offer)) if open[chosen.len() - 1].1 == *offers => *offer,
            _ => 0,
        };
        for (offer, gives) in offers.iter().enumerate().skip(least) {
            if *tries == 0 {
                return None;
            }
            let mark = units.len();
            let from = Origin::Source(*source);
            units.extend(gives.iter().map(|k| Unit { kinds: *k, from }));
            chosen.push((*source, offer));
            let found = self.decide(units, open, chosen, sources, cost, tries);
            chosen.pop();
            units.truncate(mark);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// Gives units to the symbols of the cost; everything else is generic.
    fn arrange(
        &self,
        units: &[Unit],
        chosen: &[(usize, usize)],
        sources: &[usize],
        cost: &ManaCost,
    ) -> Option<Payment> {
        // Symbols without another way to pay come first. Doing without mana of a
        // colour is better for {2/W} than for {W/P}, unless there is no life.
        let rank = |p: &Pip, life_first: bool| match p {
            Pip::TwoOr(_) => 1 + u32::from(life_first),
            p if p.takes_life() => 2 - u32::from(life_first),
            _ => 0,
        };
        let any = |f: fn(&Pip) -> bool| cost.pips.iter().any(f);
        let both = any(|p| p.takes_life()) && any(|p| matches!(p, Pip::TwoOr(_)));
        let mut found = None;
        for life_first in [false, true] {
            if found.is_none() && (!life_first || both) {
                let mut pips = cost.pips.clone();
                pips.sort_by_key(|p| rank(p, life_first));
                found = self.assign(units, pips, cost.generic, cost.least);
            }
        }
        let a = found?;
        let mut uses = vec![];
        for &i in sources {
            let offer = match chosen.iter().find(|c| c.0 == i) {
                Some((_, offer)) => *offer,
                None => {
                    // The first offer that fits what its unit is for.
                    let mine = units.iter().position(|u| u.from == Origin::Source(i));
                    let accepts = mine.and_then(|u| a.owner[u]).map(|n| a.needs[n].accepts);
                    let fits = |o: &Offer| accepts.is_none_or(|a| o.units().iter().any(|k| k & a != 0));
                    self.sources[i].iter().position(fits).unwrap_or(0)
                }
            };
            uses.push((i, offer));
        }
        let help = |i: usize| {
            let offer = uses.iter().find(|x| x.0 == i).map(|x| &self.sources[i][x.1]);
            offer.is_some_and(|o| matches!(o.gives, Gives::Help(..)))
        };
        let helps = |u: &Unit| matches!(u.from, Origin::Source(i) if help(i));
        let mut rest = ManaCost::generic(a.generic);
        let mut feeds = vec![vec![]; self.converts.len()];
        for (i, n) in a.needs.iter().enumerate() {
            let Some(u) = a.owner.iter().position(|o| *o == Some(i)) else {
                continue;
            };
            match (n.of, n.pip) {
                (Some(k), _) => {
                    let Unit { kinds, from } = units[u];
                    feeds[k].push(match from {
                        // Of several offers, the one that was picked above.
                        Origin::Source(i) => {
                            let offer = uses.iter().find(|x| x.0 == i).map_or(0, |x| x.1);
                            let of_it = self.sources[i][offer].units();
                            (Some(i), if of_it.len() == 1 { of_it[0] } else { kinds })
                        }
                        _ => (None, kinds),
                    });
                }
                (None, Some(p)) if !helps(&units[u]) => rest.pips.push(p),
                _ => {}
            }
        }
        let help = units.iter().zip(&a.owner);
        let help = help.filter(|(u, o)| o.is_none() && u.kinds != TAPPING && helps(u));
        rest.generic = rest.generic.saturating_sub(help.count() as u32);
        Some(Payment {
            uses,
            spend: self.spend(units, &a),
            delve: a.delve,
            with_life: a.with_life,
            rest,
            feeds,
        })
    }

    /// Everything that needs a unit of its own.
    fn needs(&self, pips: &[Pip]) -> Vec<Need> {
        let mut out = vec![];
        for (k, c) in self.converts.iter().enumerate() {
            let of = Some(k);
            // What counts as another colour does so for this cost only.
            out.extend(c.cost.pips.iter().map(|p| Need {
                pip: Some(*p),
                accepts: p.accepts(AnyMana::No, &[]) & ALL_MANA,
                of,
            }));
            let generic = Need {
                pip: None,
                accepts: ALL_MANA,
                of,
            };
            out.extend((0..c.cost.generic).map(|_| generic));
        }
        out.extend(pips.iter().map(|p| Need {
            pip: Some(*p),
            accepts: p.accepts(self.any, &self.as_though),
            of: None,
        }));
        out
    }

    /// Whether this unit can pay for that.
    fn fits(&self, u: &Unit, n: &Need) -> bool {
        let there = |k: usize| {
            let from = match u.from {
                Origin::Source(i) => self.converts.iter().position(|c| c.source == i),
                _ => None,
            };
            let in_time = from.is_none_or(|j| if self.any_order { j != k } else { j < k });
            in_time && u.kinds & BOUND == 0 && (n.pip.is_some() || u.kinds & NOT_GENERIC == 0)
        };
        u.kinds & n.accepts != 0 && n.of.is_none_or(there)
    }

    /// Matches symbols with units (augmenting paths).
    fn assign(&self, units: &[Unit], pips: Vec<Pip>, mut generic: u32, least: u32) -> Option<Assigned> {
        fn place(
            need: usize,
            fits: &dyn Fn(usize, usize) -> bool,
            order: &[usize],
            owner: &mut [Option<usize>],
            seen: &mut [bool],
        ) -> bool {
            for &u in order {
                if seen[u] || !fits(u, need) {
                    continue;
                }
                seen[u] = true;
                if owner[u].is_none_or(|other| place(other, fits, order, owner, seen)) {
                    owner[u] = Some(need);
                    return true;
                }
            }
            false
        }
        /// This unit takes the place of one that could be for something else.
        fn replace(
            unit: usize,
            fits: &dyn Fn(usize, usize) -> bool,
            only_symbols: &dyn Fn(usize) -> bool,
            owner: &mut [Option<usize>],
            seen: &mut [bool],
        ) -> bool {
            for need in 0..seen.len() {
                if seen[need] || !fits(unit, need) {
                    continue;
                }
                seen[need] = true;
                let Some(other) = owner.iter().position(|o| *o == Some(need)) else {
                    continue;
                };
                if !only_symbols(other) || replace(other, fits, only_symbols, owner, seen) {
                    if owner[other] == Some(need) {
                        owner[other] = None;
                    }
                    owner[unit] = Some(need);
                    return true;
                }
            }
            false
        }
        let needs = self.needs(&pips);
        let fits = |u: usize, n: usize| self.fits(&units[u], &needs[n]);
        // What only pays for a waterbend cost is used for it before mana is.
        let mut order: Vec<usize> = (0..units.len()).collect();
        order.sort_by_key(|u| units[*u].kinds != TAPPING);
        let mut owner = vec![None; units.len()];
        let mut with_life = 0;
        for (i, n) in needs.iter().enumerate() {
            if place(i, &fits, &order, &mut owner, &mut vec![false; units.len()]) {
                continue;
            }
            match n.pip {
                Some(Pip::TwoOr(_)) if n.of.is_none() => generic += 2,
                _ if n.takes_life() => with_life += 1,
                _ => return None,
            }
        }
        // Mana that can't be generic pays for symbols in place of mana that can.
        let only_symbols = |u: usize| units[u].kinds & NOT_GENERIC != 0;
        for u in (0..units.len()).filter(|u| only_symbols(*u)) {
            if owner[u].is_none() {
                replace(u, &fits, &only_symbols, &mut owner, &mut vec![false; needs.len()]);
            }
        }
        let missing = |owner: &[Option<usize>]| {
            let usable = |k: Kinds| k != TAPPING && k & NOT_GENERIC == 0;
            let open = |(o, u): (&Option<usize>, &Unit)| o.is_none() && usable(u.kinds);
            let free = owner.iter().zip(units).filter(|x| open(*x)).count() as u32;
            let used = owner.iter().flatten().filter(|n| needs[**n].of.is_none()).count() as u32;
            let all = generic.max(least.saturating_sub(used));
            (all, free)
        };
        let delve = self.delve.min(missing(&owner).0);
        // Life can also make up for mana that is missing elsewhere.
        while missing(&owner).0 > missing(&owner).1 + delve {
            // Without this unit for a symbol, as long as that frees one that can be generic.
            let without = |u: usize| {
                owner[u].filter(|n| needs[*n].takes_life())?;
                let mut then = owner.clone();
                then[u] = None;
                let frees =
                    !only_symbols(u) || replace(u, &fits, &only_symbols, &mut then, &mut vec![false; needs.len()]);
                frees.then_some(then)
            };
            owner = (0..units.len()).rev().find_map(without)?;
            with_life += 1;
        }
        let generic = missing(&owner).0 - delve;
        (with_life * 2 <= self.life).then_some(Assigned {
            needs,
            owner,
            generic,
            delve,
            with_life,
        })
    }

    /// Which mana of the pool is spent: what cannot be used for much first.
    fn spend(&self, units: &[Unit], a: &Assigned) -> Vec<usize> {
        let mut out = vec![];
        // Mana of one type is all the same, apart from what has a mark.
        let mut free: BTreeMap<(bool, ManaType), VecDeque<usize>> = BTreeMap::new();
        for (u, o) in units.iter().zip(&a.owner) {
            match u.from {
                Origin::Pool(i) if o.is_some() => out.push(i),
                Origin::Pool(i) if u.kinds & NOT_GENERIC == 0 => {
                    let m = self.pool[i];
                    free.entry((m.marked.is_none(), m.kind)).or_default().push_back(i);
                }
                _ => {}
            }
        }
        for _ in 0..a.generic {
            let left = |t: ManaType| free.iter().filter(|x| x.0 .1 == t).map(|x| x.1.len()).sum::<usize>();
            let some = free.iter().filter(|(_, all)| !all.is_empty());
            let best = some.map(|(kind, _)| *kind).min_by_key(|(plain, t)| {
                let plenty = std::cmp::Reverse(left(*t));
                (*plain, *t != ManaType::C, plenty, *t)
            });
            let Some(best) = best else { break };
            out.extend(free.get_mut(&best).and_then(VecDeque::pop_front));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(id: u32, gives: Gives, price: u32) -> Offer {
        Offer {
            object: ObjectId(id),
            gives,
            price,
            life: 0,
            hurts: false,
            feed: vec![],
        }
    }
    fn src(id: u32, alts: &[&str]) -> ManaSource {
        let mana = |a: &&str| Gives::Mana {
            ability: 0,
            mana: cost(a).as_mana(),
            others: ManaPool::default(),
            only_own: false,
            snow: false,
            not_generic: false,
            bound: false,
            with: None,
        };
        alts.iter().map(|a| offer(id, mana(a), 1)).collect()
    }
    fn helper(id: u32, by: Help, colors: &[Color]) -> ManaSource {
        let help = |c| offer(id, Gives::Help(by, c), 3);
        match colors {
            [] => vec![help(None)],
            _ => colors.iter().map(|c| help(Some(*c))).collect(),
        }
    }
    fn cost(s: &str) -> ManaCost {
        s.parse().unwrap()
    }
    fn with(sources: &[ManaSource]) -> Budget {
        Budget {
            sources: sources.to_vec(),
            ..Default::default()
        }
    }
    fn can(b: &Budget, c: &str) -> bool {
        let all: Vec<usize> = (0..b.sources.len()).collect();
        let can = b.pay(&all, &[], &cost(c)).is_some();
        assert_eq!(solve(b, &cost(c)).is_some(), can);
        can
    }

    #[test]
    fn parses_and_prints() {
        for s in ["{X}{2}{U}{U}", "{W/B}{R}", "{0}", "{C}", "{2/W}{G/P}{W/U/P}{S}{C/B}"] {
            assert_eq!(cost(s).to_string(), s);
        }
        for s in ["{Q}", "2", "{2/2}", "{P}", "{W/U/B/P}"] {
            assert!(s.parse::<ManaCost>().is_err(), "{s}");
        }
        assert_eq!(cost("{2/W}{W/P}{S}{X}").mana_value(), 4);
        assert_eq!(cost("{2/W}{U/P}{C/B}").colors(), [Color::W, Color::U, Color::B]);
    }

    #[test]
    fn keeps_flexible_sources_for_the_colour_that_needs_them() {
        let b = with(&[src(1, &["{W}", "{U}"]), src(2, &["{W}"])]);
        let p = solve(&b, &cost("{W}{U}")).unwrap();
        assert_eq!(p.uses, [(0, 1), (1, 0)]);
        assert!(!can(&b, "{U}{U}"));
        assert_eq!(solve(&b, &cost("{W}")).unwrap().uses, [(1, 0)]);
    }

    /// Two Signets: {1}, {T}: Add {U}{B}, and {1}, {T}: Add {R}{G}.
    #[test]
    fn sources_that_cost_mana() {
        let with = |sources: &[ManaSource], converts: &[(usize, &str)], any_order| Budget {
            converts: converts
                .iter()
                .map(|(i, c)| Convert {
                    source: *i,
                    cost: cost(c),
                })
                .collect(),
            any_order,
            ..with(sources)
        };
        let all = [src(1, &["{G}"]), src(2, &["{U}{B}"]), src(3, &["{R}{G}"])];
        let b = with(&all, &[(1, "{1}"), (2, "{1}")], false);
        assert!(can(&b, "{U}{R}{G}") && can(&b, "{B}{R}{G}") && !can(&b, "{U}{B}{R}") && !can(&b, "{4}"));
        let p = solve(&b, &cost("{U}{R}{G}")).unwrap();
        assert_eq!(
            p.feeds,
            [[(Some(0), plain(ManaType::G))], [(Some(1), plain(ManaType::B))]]
        );
        // The other way round.
        let b = with(&all, &[(2, "{1}"), (1, "{1}")], false);
        assert!(can(&b, "{U}{B}{R}") && !can(&b, "{U}{R}{G}"));
        // Nothing pays for itself, and two can't pay for each other.
        let b = with(&all[1..], &[(0, "{1}"), (1, "{1}")], false);
        assert!(!can(&b, "{U}"));
        let b = with(&all[1..2], &[(0, "{1}")], true);
        assert!(!can(&b, "{U}"));
    }

    #[test]
    fn big_sources_pay_generic_and_leave_the_rest() {
        let b = with(&[src(1, &["{C}{C}"]), src(2, &["{G}"])]);
        assert!(can(&b, "{2}{G}"));
        assert!(!can(&b, "{3}{G}"));
        assert!(!can(&b, "{G}{G}"));
        assert_eq!(solve(&b, &cost("{2}")).unwrap().uses, [(0, 0)]);
    }

    #[test]
    fn hybrid_backtracks() {
        let b = with(&[src(1, &["{W}"]), src(2, &["{B}"])]);
        assert!(can(&b, "{W/B}{W}") && can(&b, "{W/B}{B}"));
    }

    #[test]
    fn big_sources_with_a_choice() {
        let lotus = |id| src(id, &["{W}{W}{W}", "{U}{U}{U}", "{B}{B}{B}"]);
        let b = with(&[lotus(1), lotus(2)]);
        assert!(can(&b, "{W}{U}{4}") && can(&b, "{W}{W}{W}{W}{W}{W}"));
        assert!(!can(&b, "{W}{U}{B}"), "two of them give two colours");
        let many: Vec<ManaSource> = (0..12).map(lotus).collect();
        assert!(!can(&with(&many), "{37}") && can(&with(&many), "{33}{W}{U}{B}"));
    }

    #[test]
    fn two_mana_or_life_instead_of_a_colour() {
        let b = with(&[src(1, &["{W}"]), src(2, &["{G}"]), src(3, &["{G}"])]);
        assert!(can(&b, "{2/W}{2/U}") && !can(&b, "{2/W}{2/U}{G}"));
        assert!(!can(&b, "{U/P}"));
        let b = Budget { life: 3, ..b };
        assert!(can(&b, "{U/P}{W/P}") && !can(&b, "{U/P}{U/P}"));
        assert_eq!(solve(&b, &cost("{W/P}{G}")).unwrap().with_life, 0);
        // Three mana for four symbols: life fills the gap.
        let p = solve(&b, &cost("{W/P}{3}")).unwrap();
        assert_eq!((p.with_life, p.rest), (1, cost("{3}")));
        // The white mana has to go to {W/P} when there is no life.
        let b = Budget { life: 0, ..b };
        assert!(can(&b, "{2/W}{W/P}"));
    }

    #[test]
    fn snow_and_any_mana() {
        let mut snowy = src(1, &["{G}"]);
        if let Gives::Mana { snow, .. } = &mut snowy[0].gives {
            *snow = true;
        }
        let b = with(&[snowy, src(2, &["{G}"])]);
        assert!(can(&b, "{S}{G}") && !can(&b, "{S}{S}"));
        assert!(!can(&b, "{U}{B}"));
        let of = |any| Budget { any, ..b.clone() };
        assert!(can(&of(AnyMana::Color), "{U}{B}") && !can(&of(AnyMana::Color), "{C}"));
        assert!(can(&of(AnyMana::Type), "{U}{C}") && !can(&of(AnyMana::Type), "{S}{S}"));
    }

    #[test]
    fn creatures_that_help() {
        use Help::*;
        let bear = helper(1, Convoke, &[Color::G]);
        let golem = helper(2, Convoke, &[]);
        let b = with(&[bear, golem, src(3, &["{G}"])]);
        assert!(can(&b, "{G}{G}{1}") && !can(&b, "{G}{G}{G}"));
        assert!(!can(&b, "{C}"));
        let p = solve(&b, &cost("{G}{G}{1}")).unwrap();
        assert_eq!((p.uses.len(), p.rest), (3, cost("{G}")));
        // Lands are used before creatures.
        assert_eq!(solve(&b, &cost("{1}")).unwrap().uses, [(2, 0)]);
        assert!(can(&b, "{2/G}{2/U}") && !can(&b, "{2/U}{2/U}"));
        assert_eq!(solve(&b, &cost("{2/G}{2/U}")).unwrap().rest.mana_value(), 1);
        // The bear could pay for {G} or {1}, the golem only for {1}.
        let offers = useful(&b, &cost("{G}{G}{1}"));
        assert_eq!(offers.len(), 3, "{offers:?}");
        assert_eq!(useful(&b, &cost("{G}{1}")).len(), 4);
    }

    #[test]
    fn cards_that_are_exiled_pay_for_generic_mana() {
        let b = Budget {
            delve: 5,
            ..with(&[src(1, &["{G}"]), src(2, &["{B}"])])
        };
        assert!(can(&b, "{6}{G}") && !can(&b, "{G}{G}") && !can(&b, "{8}"));
        let p = solve(&b, &cost("{4}{G}")).unwrap();
        assert_eq!((p.delve, p.uses), (4, vec![(0, 0)]));
    }
}
