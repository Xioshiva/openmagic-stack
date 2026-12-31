//! Characteristics of objects and the layer system (rule 613).

use crate::card::*;
use crate::effects::EffectCtx;
use crate::game::{Game, Object};
use crate::mana::ManaCost;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// What an object is right now, after all continuous effects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Characteristics {
    pub name: String,
    pub controller: PlayerId,
    pub mana_value: u32,
    pub colors: BTreeSet<Color>,
    pub types: BTreeSet<CardType>,
    pub supertypes: BTreeSet<Supertype>,
    pub subtypes: BTreeSet<String>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub keywords: Vec<Keyword>,
    pub abilities: Vec<Arc<Ability>>,
    pub restrictions: BTreeSet<Restriction>,
    /// How many creatures it can block beyond the first.
    #[serde(default)]
    pub extra_blocks: u32,
    /// Each blocker has to match all of these.
    #[serde(default)]
    pub blocked_only_by: Vec<Filter>,
}

impl Characteristics {
    pub(crate) fn printed(def: &CardDef) -> Self {
        let mut c = Characteristics {
            name: def.name.clone(),
            controller: PlayerId(0),
            mana_value: def.cost.as_ref().map_or(0, |c| c.mana_value()),
            colors: match &def.colors {
                Some(c) => c.iter().copied().collect(),
                None => def.cost.iter().flat_map(|c| c.colors()).collect(),
            },
            types: def.types.iter().copied().collect(),
            supertypes: def.supertypes.iter().copied().collect(),
            subtypes: def.subtypes.iter().cloned().collect(),
            power: def.power,
            toughness: def.toughness,
            keywords: def.keywords.clone(),
            abilities: def.abilities.clone(),
            restrictions: BTreeSet::new(),
            extra_blocks: 0,
            blocked_only_by: vec![],
        };
        let kws: Vec<_> = c.keywords.iter().filter_map(keyword_ability).collect();
        c.abilities.extend(kws);
        c
    }
    pub fn is(&self, t: CardType) -> bool {
        self.types.contains(&t)
    }
    pub fn is_creature(&self) -> bool {
        self.is(CardType::Creature)
    }
    pub fn has(&self, k: &Keyword) -> bool {
        self.keywords.contains(k)
    }
    pub fn restricted(&self, r: Restriction) -> bool {
        self.restrictions.contains(&r)
    }
    pub fn pow(&self) -> i32 {
        self.power.unwrap_or(0)
    }
    pub fn tough(&self) -> i32 {
        self.toughness.unwrap_or(0)
    }
}

/// Keywords that stand for an activated or triggered ability.
pub(crate) fn keyword_ability(k: &Keyword) -> Option<Arc<Ability>> {
    let your_creature = Filter::All(vec![Filter::Type(CardType::Creature), Filter::Controller(Who::You)]);
    let a = match k {
        Keyword::Prowess => Ability::Triggered(Triggered::new(
            Trigger::CastsSpell {
                who: Who::You,
                what: Filter::Not(Box::new(Filter::Type(CardType::Creature))),
                targets: None,
                copies: false,
            },
            Body {
                effects: vec![Effect::Modify {
                    what: Sel::This,
                    gives: vec![Modification::AddPt(Value::N(1), Value::N(1))],
                    until: Duration::EndOfTurn,
                }],
                ..Default::default()
            },
        )),
        Keyword::Ward(cost) => Ability::Triggered(Triggered::new(
            Trigger::BecomesTarget {
                what: Filter::This,
                by: Who::Opponent,
            },
            Body {
                effects: vec![Effect::CounterUnlessPays {
                    what: Sel::That,
                    cost: cost.clone(),
                }],
                ..Default::default()
            },
        )),
        Keyword::Equip(cost) => Ability::Activated(Activated {
            cost: cost.0.clone(),
            body: Body {
                targets: vec![TargetSpec::one(TargetKind::Permanent(your_creature))],
                effects: vec![Effect::Attach {
                    what: Sel::This,
                    to: Sel::Target(0),
                }],
                ..Default::default()
            },
            sorcery_speed: true,
            ..Default::default()
        }),
        Keyword::Cycling(cost) => Ability::Activated(Activated {
            cost: cost.0.iter().cloned().chain([Cost::DiscardThis]).collect(),
            body: Body {
                effects: vec![Effect::Draw {
                    who: Sel::You,
                    count: Value::N(1),
                }],
                ..Default::default()
            },
            from: Zone::Hand,
            cycling: true,
            ..Default::default()
        }),
        _ => return None,
    };
    Some(Arc::new(a))
}

fn basic_land_ability(c: Color) -> Arc<Ability> {
    static CELL: OnceLock<Vec<Arc<Ability>>> = OnceLock::new();
    CELL.get_or_init(|| {
        Color::ALL
            .into_iter()
            .map(|c| {
                Arc::new(Ability::Activated(Activated {
                    cost: vec![Cost::Tap],
                    body: Body {
                        effects: vec![Effect::AddMana {
                            mana: vec![format!("{{{c:?}}}").parse::<ManaCost>().unwrap()],
                            times: Value::N(1),
                        }],
                        ..Default::default()
                    },
                    ..Default::default()
                }))
            })
            .collect()
    })[c as usize]
        .clone()
}

/// Shared, so that views, last known information and copies of a game are cheap.
pub(crate) type CharMap = BTreeMap<ObjectId, Arc<Characteristics>>;

/// A continuous effect from a resolved spell or ability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingEffect {
    pub timestamp: u64,
    pub source: ObjectId,
    pub controller: PlayerId,
    /// Fixed when the effect starts (rule 611.2c).
    pub objects: Vec<ObjectId>,
    /// Set instead for effects that change no characteristics, such as
    /// "creatures can't block": they also reach later objects (rule 611.2c).
    pub matching: Option<Filter>,
    pub gives: Vec<Modification>,
    pub until: Duration,
    /// The turn it began.
    pub since: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Layer {
    Control,
    Type,
    Color,
    Ability,
    PtDefine,
    PtSet,
    PtModify,
    PtSwitch,
    Rules,
}
const LAYERS: [Layer; 9] = [
    Layer::Control,
    Layer::Type,
    Layer::Color,
    Layer::Ability,
    Layer::PtDefine,
    Layer::PtSet,
    Layer::PtModify,
    Layer::PtSwitch,
    Layer::Rules,
];

fn layer_of(m: &Modification) -> Layer {
    use Modification::*;
    match m {
        GainControl => Layer::Control,
        AddType(_) | AddSubtype(_) => Layer::Type,
        AddColor(_) | SetColors(_) => Layer::Color,
        AddKeyword(_) | RemoveKeyword(_) | AddAbility(_) | LoseAllAbilities => Layer::Ability,
        DefinePt(..) => Layer::PtDefine,
        SetPt(..) => Layer::PtSet,
        AddPt(..) => Layer::PtModify,
        SwitchPt => Layer::PtSwitch,
        Rule(_) | BlockMore(_) | BlockedOnlyBy(_) => Layer::Rules,
    }
}

/// Where a filter or value is read from: who "you" are and what "this" is.
#[derive(Clone, Copy, Debug)]
pub struct Pov<'a> {
    pub you: PlayerId,
    pub source: Option<ObjectId>,
    /// What the spell or ability knows, if there is one.
    pub ctx: Option<&'a EffectCtx>,
}

impl Pov<'_> {
    pub fn new(you: PlayerId, source: ObjectId) -> Self {
        Pov {
            you,
            source: Some(source),
            ctx: None,
        }
    }
}

/// Reads the game through a particular set of characteristics.
#[derive(Clone, Copy)]
pub(crate) struct Look<'a> {
    pub g: &'a Game,
    pub map: &'a CharMap,
    /// Looks at this object as if it were another card: a card that could be
    /// cast is judged by the face it would have as a spell (rule 601.3e).
    pub guise: Option<(ObjectId, CardId)>,
}

impl<'a> Look<'a> {
    pub fn new(g: &'a Game, map: &'a CharMap) -> Self {
        Look { g, map, guise: None }
    }

    /// Current characteristics, or last known information (rule 608.2h).
    pub fn chars(&self, id: ObjectId) -> Option<&'a Characteristics> {
        if let Some(c) = self.map.get(&id) {
            return Some(&**c);
        }
        if let Some((_, card)) = self.guise.filter(|g| g.0 == id) {
            return Some(self.g.db.base(card));
        }
        if let Some(o) = self.g.objects.get(&id) {
            return Some(self.g.db.base(o.face()));
        }
        self.g.lki.get(&id).map(|l| &*l.chars)
    }

    pub fn shared_chars(&self, id: ObjectId) -> Option<Arc<Characteristics>> {
        if let Some(c) = self.map.get(&id) {
            return Some(c.clone());
        }
        match self.g.objects.get(&id) {
            Some(o) => Some(self.g.db.base(o.face()).clone()),
            None => self.g.lki.get(&id).map(|l| l.chars.clone()),
        }
    }

    pub fn object(&self, id: ObjectId) -> Option<&'a Object> {
        self.g
            .objects
            .get(&id)
            .or_else(|| self.g.lki.get(&id).map(|l| &l.object))
    }

    /// Controller; for cards outside the battlefield and stack, the owner.
    pub fn controller(&self, id: ObjectId) -> Option<PlayerId> {
        if let Some(c) = self.map.get(&id) {
            return Some(c.controller);
        }
        if let Some(i) = self.g.stack.iter().find(|i| i.id == id) {
            return Some(i.controller);
        }
        if let Some(o) = self.g.objects.get(&id) {
            return Some(o.controller);
        }
        self.g.lki.get(&id).map(|l| l.chars.controller)
    }

    pub fn matches(&self, id: ObjectId, f: &Filter, pov: Pov) -> bool {
        let (Some(c), Some(o)) = (self.chars(id), self.object(id)) else {
            return false;
        };
        match f {
            Filter::Any => true,
            Filter::This => pov.source == Some(id),
            Filter::Other => pov.source != Some(id),
            Filter::Host => pov.source.and_then(|s| self.object(s)).and_then(|s| s.attached_to) == Some(id),
            Filter::Type(t) => c.types.contains(t),
            Filter::Supertype(t) => c.supertypes.contains(t),
            Filter::Subtype(s) => c.subtypes.contains(s),
            Filter::Color(x) => c.colors.contains(x),
            Filter::Colorless => c.colors.is_empty(),
            Filter::Keyword(k) => c.keywords.contains(k),
            Filter::Token => o.token,
            Filter::Tapped => o.tapped,
            Filter::Attacking => self
                .g
                .combat
                .as_ref()
                .is_some_and(|x| x.attackers.iter().any(|a| a.id == id)),
            Filter::Blocking => self
                .g
                .combat
                .as_ref()
                .is_some_and(|x| x.attackers.iter().any(|a| a.blockers.contains(&id))),
            Filter::Controller(w) => self.controller(id).is_some_and(|p| w.is(p, pov.you)),
            Filter::Owner(w) => w.is(o.owner, pov.you),
            Filter::PowerAtLeast(n) => c.power.is_some_and(|p| p >= self.simple_value(n, pov)),
            Filter::PowerAtMost(n) => c.power.is_some_and(|p| p <= self.simple_value(n, pov)),
            Filter::ToughnessAtMost(n) => c.toughness.is_some_and(|p| p <= self.simple_value(n, pov)),
            Filter::ManaValueAtLeast(n) => self.mana_value(id) as i32 >= self.simple_value(n, pov),
            Filter::ManaValueAtMost(n) => self.mana_value(id) as i32 <= self.simple_value(n, pov),
            Filter::Named(n) => c.name.split(" // ").any(|name| name == n),
            Filter::HasCounter(k) => o.counters.get(k).is_some_and(|n| *n > 0),
            Filter::HasCounters => o.counters.values().any(|n| *n > 0),
            Filter::HasAttached(f) => self.g.battlefield.iter().any(|a| {
                let on = |o: &Object| o.attached_to == Some(id);
                self.g.objects.get(a).is_some_and(on) && self.matches(*a, f, pov)
            }),
            Filter::ThisTurn(t) => self.happened(t, pov).any(|a| a.that == Some(id)),
            Filter::All(v) => v.iter().all(|f| self.matches(id, f, pov)),
            Filter::AnyOf(v) => v.iter().any(|f| self.matches(id, f, pov)),
            Filter::Not(f) => !self.matches(id, f, pov),
        }
    }

    /// Mana value; on the stack, X counts as its chosen value (rule 202.3e).
    pub fn mana_value(&self, id: ObjectId) -> u32 {
        let base = self.chars(id).map_or(0, |c| c.mana_value);
        let x = self.g.stack.iter().find(|i| i.id == id && i.is_spell()).map_or(0, |i| {
            let o = &self.g.objects[&id];
            self.g.db.card(o.face()).cost.as_ref().map_or(0, |c| c.x * i.ctx.x)
        });
        base + x
    }
}

struct Started {
    key: (ObjectId, usize, usize),
    stat: Static,
    you: PlayerId,
    objects: Vec<ObjectId>,
}

#[derive(Clone)]
enum Candidate {
    Floating(usize),
    /// Ability of a permanent, by occurrence key.
    Static((ObjectId, usize, usize), Box<Static>, PlayerId),
    /// Began in an earlier layer, so it keeps its objects (rule 613.6).
    Continuing(usize),
}

impl Game {
    /// Works out the characteristics of every permanent.
    pub(crate) fn compute_characteristics(&self) -> CharMap {
        let mut m = CharMap::new();
        for &id in &self.battlefield {
            let o = &self.objects[&id];
            let mut c = self.db.base(o.face()).clone();
            if c.controller != o.controller {
                Arc::make_mut(&mut c).controller = o.controller;
            }
            m.insert(id, c);
        }
        let mut started: Vec<Started> = vec![];

        for layer in LAYERS {
            let mut floating_done = vec![false; self.floating.len()];
            let mut static_done: BTreeSet<(ObjectId, usize, usize)> = BTreeSet::new();
            loop {
                let mut cands = self.candidates(&m, layer, &started, &floating_done, &static_done);
                if cands.is_empty() {
                    break;
                }
                cands.sort_by_key(|(ts, c)| (*ts, matches!(c, Candidate::Floating(_))));
                let pick = if cands.len() > 1 && layer <= Layer::Ability {
                    self.first_independent(&m, layer, &cands, &started)
                } else {
                    0
                };
                let cand = cands.swap_remove(pick).1;
                let affected = self.affected(&m, &cand, &started);
                self.apply(&mut m, layer, &cand, &affected, &started);
                match cand {
                    Candidate::Floating(i) => floating_done[i] = true,
                    Candidate::Continuing(i) => {
                        static_done.insert(started[i].key);
                    }
                    Candidate::Static(key, stat, you) => {
                        static_done.insert(key);
                        started.push(Started {
                            key,
                            stat: *stat,
                            you,
                            objects: affected,
                        });
                    }
                }
            }
            if layer == Layer::Type {
                // Basic land types bring their mana ability (rule 305.6).
                for c in m.values_mut().filter(|c| c.is(CardType::Land)).map(Arc::make_mut) {
                    for (name, color) in BASIC_LAND_TYPES {
                        if c.subtypes.contains(name) {
                            c.abilities.push(basic_land_ability(color));
                        }
                    }
                }
            }
            if layer == Layer::PtModify {
                for (id, c) in m.iter_mut() {
                    let o = &self.objects[id];
                    let n = |k: &str| o.counters.get(k).copied().unwrap_or(0) as i32;
                    let d = n(counters::PLUS_ONE) - n(counters::MINUS_ONE);
                    if d != 0 {
                        let c = Arc::make_mut(c);
                        c.power = c.power.map(|p| p + d);
                        c.toughness = c.toughness.map(|t| t + d);
                    }
                }
            }
        }
        m
    }

    fn candidates(
        &self,
        m: &CharMap,
        layer: Layer,
        started: &[Started],
        floating_done: &[bool],
        static_done: &BTreeSet<(ObjectId, usize, usize)>,
    ) -> Vec<(u64, Candidate)> {
        let here = |mods: &[Modification]| mods.iter().any(|x| layer_of(x) == layer);
        let mut out = vec![];
        for (i, f) in self.floating.iter().enumerate() {
            if !floating_done[i] && here(&f.gives) {
                out.push((f.timestamp, Candidate::Floating(i)));
            }
        }
        for (i, s) in started.iter().enumerate() {
            if !static_done.contains(&s.key) && here(&s.stat.gives) {
                out.push((self.objects[&s.key.0].timestamp, Candidate::Continuing(i)));
            }
        }
        let look = Look::new(self, m);
        for (&id, c) in m {
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::Static(s) = &**a else { continue };
                if !here(&s.gives) {
                    continue;
                }
                let ptr = Arc::as_ptr(a) as *const u8 as usize;
                let nth = c.abilities[..i].iter().filter(|b| Arc::ptr_eq(a, b)).count();
                let key = (id, ptr, nth);
                if static_done.contains(&key) || started.iter().any(|s| s.key == key) {
                    continue;
                }
                let pov = Pov::new(c.controller, id);
                if s.condition.as_ref().is_some_and(|x| !look.simple_condition(x, pov)) {
                    continue;
                }
                out.push((
                    self.objects[&id].timestamp,
                    Candidate::Static(key, Box::new(s.clone()), c.controller),
                ));
            }
        }
        out
    }

    fn affected(&self, m: &CharMap, c: &Candidate, started: &[Started]) -> Vec<ObjectId> {
        match c {
            Candidate::Floating(i) => {
                let f = &self.floating[*i];
                let look = Look::new(self, m);
                let pov = Pov::new(f.controller, f.source);
                let fits = |o: &ObjectId| match &f.matching {
                    Some(filter) => look.matches(*o, filter, pov),
                    None => f.objects.contains(o),
                };
                m.keys().copied().filter(fits).collect()
            }
            Candidate::Continuing(i) => started[*i].objects.clone(),
            Candidate::Static(key, s, _) => {
                let look = Look::new(self, m);
                let you = m[&key.0].controller;
                let pov = Pov::new(you, key.0);
                m.keys()
                    .copied()
                    .filter(|&o| look.matches(o, &s.affects, pov))
                    .collect()
            }
        }
    }

    /// Dependency (rule 613.8): an effect waits for another one that would
    /// change whether it exists or what it applies to.
    fn first_independent(&self, m: &CharMap, layer: Layer, cands: &[(u64, Candidate)], started: &[Started]) -> usize {
        // Only statics that have not started can depend on something.
        let is_open = |c: &Candidate| {
            matches!(c, Candidate::Static(_, s, _) if s.affects != Filter::This && s.affects != Filter::Host || s.condition.is_some())
                || (layer == Layer::Ability && matches!(c, Candidate::Static(..)))
        };
        let plain = |c: &Candidate| {
            // Granting or removing single keywords cannot matter unless a filter looks at them.
            let gives = match c {
                Candidate::Floating(i) => &self.floating[*i].gives,
                Candidate::Continuing(i) => &started[*i].stat.gives,
                Candidate::Static(_, s, _) => &s.gives,
            };
            gives
                .iter()
                .filter(|g| layer_of(g) == layer)
                .all(|g| matches!(g, Modification::AddKeyword(_) | Modification::AddAbility(_)))
        };
        let reads_keywords = |c: &Candidate| matches!(c, Candidate::Static(_, s, _) if format!("{:?}{:?}", s.affects, s.condition).contains("Keyword("));
        let mut after: Vec<Option<(CharMap, Vec<ObjectId>)>> = vec![None; cands.len()];
        let mut depends = vec![vec![false; cands.len()]; cands.len()];
        for a in 0..cands.len() {
            if !is_open(&cands[a].1) {
                continue;
            }
            for b in 0..cands.len() {
                if a == b || (plain(&cands[b].1) && !reads_keywords(&cands[a].1)) {
                    continue;
                }
                let (m2, _) = after[b].get_or_insert_with(|| {
                    let mut m2 = m.clone();
                    let aff = self.affected(m, &cands[b].1, started);
                    self.apply(&mut m2, layer, &cands[b].1, &aff, started);
                    (m2, aff)
                });
                let Candidate::Static(key, s, _) = &cands[a].1 else {
                    continue;
                };
                let look = Look::new(self, m2);
                let pov = Pov::new(m2[&key.0].controller, key.0);
                let still = m2[&key.0]
                    .abilities
                    .iter()
                    .any(|x| Arc::as_ptr(x) as *const u8 as usize == key.1)
                    && s.condition.as_ref().is_none_or(|c| look.simple_condition(c, pov));
                depends[a][b] =
                    !still || self.affected(m, &cands[a].1, started) != self.affected(m2, &cands[a].1, started);
            }
        }
        // Effects in a dependency loop ignore dependency (rule 613.8b).
        let n = cands.len();
        let mut reach = depends.clone();
        for k in 0..n {
            for i in 0..n {
                for j in 0..n {
                    reach[i][j] |= reach[i][k] && reach[k][j];
                }
            }
        }
        (0..n)
            .find(|&a| (0..n).all(|b| !depends[a][b] || reach[b][a]))
            .unwrap_or(0)
    }

    fn apply(&self, m: &mut CharMap, layer: Layer, c: &Candidate, objects: &[ObjectId], started: &[Started]) {
        let (gives, pov) = match c {
            Candidate::Floating(i) => {
                let f = &self.floating[*i];
                (f.gives.clone(), Pov::new(f.controller, f.source))
            }
            Candidate::Continuing(i) => {
                let s = &started[*i];
                let you = m.get(&s.key.0).map_or(s.you, |c| c.controller);
                (s.stat.gives.clone(), Pov::new(you, s.key.0))
            }
            Candidate::Static(k, s, _) => (s.gives.clone(), Pov::new(m[&k.0].controller, k.0)),
        };
        for g in gives.iter().filter(|g| layer_of(g) == layer) {
            // Values are read before anything changes, so all objects see the same number.
            let pt = match g {
                Modification::DefinePt(p, t) | Modification::SetPt(p, t) | Modification::AddPt(p, t) => {
                    let look = Look::new(self, m);
                    (look.simple_value(p, pov), look.simple_value(t, pov))
                }
                _ => (0, 0),
            };
            for id in objects {
                let Some(c) = m.get_mut(id).map(Arc::make_mut) else {
                    continue;
                };
                match g {
                    Modification::GainControl => c.controller = pov.you,
                    Modification::AddType(t) => {
                        c.types.insert(*t);
                    }
                    Modification::AddSubtype(s) => {
                        c.subtypes.insert(s.clone());
                    }
                    Modification::AddColor(x) => {
                        c.colors.insert(*x);
                    }
                    Modification::SetColors(x) => c.colors = x.iter().copied().collect(),
                    Modification::AddKeyword(k) => {
                        c.keywords.push(k.clone());
                        c.abilities.extend(keyword_ability(k));
                    }
                    Modification::RemoveKeyword(k) => {
                        c.keywords.retain(|x| x != k);
                        if let Some(a) = keyword_ability(k) {
                            c.abilities.retain(|x| **x != *a);
                        }
                    }
                    Modification::AddAbility(a) => c.abilities.push(a.clone()),
                    Modification::LoseAllAbilities => {
                        c.keywords.clear();
                        c.abilities.clear();
                    }
                    Modification::DefinePt(..) | Modification::SetPt(..) => {
                        c.power = Some(pt.0);
                        c.toughness = Some(pt.1);
                    }
                    Modification::AddPt(..) => {
                        c.power = c.power.map(|p| p + pt.0);
                        c.toughness = c.toughness.map(|t| t + pt.1);
                    }
                    Modification::SwitchPt => std::mem::swap(&mut c.power, &mut c.toughness),
                    Modification::Rule(r) => {
                        c.restrictions.insert(*r);
                    }
                    Modification::BlockMore(n) => c.extra_blocks += n,
                    Modification::BlockedOnlyBy(f) => c.blocked_only_by.push(f.clone()),
                }
            }
        }
    }
}
