//! Casting spells, activating abilities, choosing targets (rules 601, 602,
//! 603.3), and resolving (rule 608).

use crate::card::*;
use crate::chars::*;
use crate::costs::{least_x, picks_by_x, uses_x, MOST_MANA_VALUE};
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::entering::{Arrival, Asked, Entering, Then};
use crate::event::Event;
use crate::game::*;
use crate::mana::{AnyMana, ManaCost, ManaPool, Pip};
use crate::pay::Paying;
use crate::payment::{assisting, Bill, Paid, Purpose, Reserved, Spent};
use crate::prepared::PREPARED;
use crate::pricing::{Aims, Price, Priced};
use crate::special::SpecialAction;
use crate::targets::{number, TargetSet};
use crate::triggers::Waiting;
use crate::types::*;
use crate::view::Announcement;
use crate::ways::{x_fits, CastWay, ANY_X};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CastKind {
    Spell,
    Ability {
        index: usize,
    },
    Trigger,
    /// Only a cost, while something else resolves.
    Payment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Stage {
    Agree,
    Extras,
    Splice,
    OneOf,
    Modes,
    X,
    Targets,
    Divide,
    CostChoices,
    /// Another player may help to pay (rule 702.132a).
    Assist,
    Mana,
    Rest,
    Finish,
    /// What was chosen to pay with is gone: this is taken back.
    Lost,
}

/// Another player pays a part of the mana.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Assistant {
    player: PlayerId,
    /// What they still have to pay, once they have said how much it is.
    cost: Option<ManaCost>,
}

/// How a spell was cast. The permanent it becomes remembers it (rule 607.2q).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CastInfo {
    /// The zone it was cast from. Empty if it was not cast.
    pub from: Option<Zone>,
    /// "flashback", "escape"... Empty for the usual way.
    pub way: String,
    pub x: u32,
    /// Optional costs, and how often each was paid.
    pub paid: Vec<(String, u32)>,
    pub spent: ManaPool,
    /// How much of it was from snow permanents.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub snow_spent: u32,
    /// The same for Treasures and for creatures.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub treasure_spent: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub creature_spent: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub artifact_spent: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub desert_spent: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cave_spent: u32,
    /// For how many Phyrexian mana symbols life was paid.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub paid_with_life: u32,
    /// The costs contain {X}.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub costs_x: bool,
    /// They contain {C}.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub costs_c: bool,
    /// Cards that were spliced onto it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spliced: Vec<ObjectId>,
    /// Mana could be spent on it as though it were something else.
    #[serde(default, skip_serializing_if = "crate::card::is_no")]
    pub any_mana: AnyMana,
    /// What the spell and the permanent it becomes got from the mana.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gained: Vec<(Vec<Modification>, Duration)>,
    /// Which of the conditions in `as_cast` of the card were true.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub as_cast: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counted_as_cast: Vec<i32>,
    /// How many modes were chosen, if it has modes.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub modes: u32,
    /// Mana of these types was from snow permanents.
    #[serde(default, skip_serializing_if = "is_no_mana")]
    pub snow_mana: ManaPool,
    /// It is exiled instead of going anywhere else from the stack.
    pub exile_after: bool,
    /// What happens right after the permanent entered, see [`Way::then`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<Effect>,
    /// It is exiled instead of going to the graveyard from the stack.
    #[serde(default)]
    pub exile_if_buried: bool,
    /// Whose effect says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiler: Option<ObjectId>,
    /// It goes to the bottom of its owner's library instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bottom_after: bool,
    /// What was sacrificed, discarded, exiled... to pay the costs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<ObjectId>,
    /// A sorcery couldn't have been cast at that time.
    #[serde(default, skip_serializing_if = "crate::card::is_false")]
    pub off_time: bool,
    /// The creatures that convoked it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub convoked: Vec<ObjectId>,
    /// Who was promised a gift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promised: Option<PlayerId>,
    /// What was spent on the latest payment while it resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) payment: Option<Box<CastInfo>>,
}

impl CastInfo {
    /// The mana that was spent since it was like `before`.
    pub(crate) fn spent_since(&self, before: &CastInfo) -> CastInfo {
        let mut spent = self.spent;
        for (n, b) in spent.0.iter_mut().zip(before.spent.0) {
            *n = n.saturating_sub(b);
        }
        CastInfo {
            spent,
            snow_spent: self.snow_spent - before.snow_spent,
            treasure_spent: self.treasure_spent - before.treasure_spent,
            creature_spent: self.creature_spent - before.creature_spent,
            artifact_spent: self.artifact_spent - before.artifact_spent,
            desert_spent: self.desert_spent - before.desert_spent,
            cave_spent: self.cave_spent - before.cave_spent,
            ..CastInfo::default()
        }
    }
}

/// Cards that an effect lets somebody cast while it resolves (rule 608.2g).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Offer {
    pub player: PlayerId,
    /// What the effect knows.
    pub ctx: EffectCtx,
    pub objects: Vec<ObjectId>,
    pub free: bool,
    pub cost: Option<Costs>,
    pub by: String,
    /// What the spell has to be.
    pub spell: Option<Filter>,
    /// How many of them can still be cast.
    pub left: u32,
    /// How much mana value they can still have together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u32>,
    /// They can't refuse, unless something that is free costs mana after all.
    #[serde(default)]
    pub must: bool,
    /// Lands can be played too.
    #[serde(default)]
    pub play: bool,
    #[serde(default)]
    pub rest: bool,
    pub exile_after: bool,
    /// With the back face up.
    #[serde(default)]
    pub transformed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub masked: bool,
    #[serde(default)]
    pub any_mana: AnyMana,
    /// Paid on top of its other costs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Costs>,
    pub cast: Vec<Target>,
}

fn is_no_mana(m: &ManaPool) -> bool {
    m.total() == 0
}
pub(crate) fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Whether an amount depends on targets that are chosen before. It's worked out
/// once they are.
fn about_targets(v: &Value) -> bool {
    v.about(&|s| matches!(s, Sel::Target(_)))
}

impl CastInfo {
    /// How often this cost was paid. "kicker" is about every kicker, also
    /// about "kicker {R}" of a card with two of them (rule 702.33c).
    pub fn times_paid(&self, name: &str) -> u32 {
        let same = |p: &str| p == name || name == "kicker" && p.starts_with("kicker ");
        self.paid.iter().filter(|p| same(&p.0)).map(|p| p.1).sum()
    }
    /// How much of this kind of mana was spent on it.
    pub(crate) fn spent_of(&self, what: SpentKind) -> u32 {
        let of = |kind: ManaType| self.spent.0[kind as usize];
        match what {
            SpentKind::Nothing => 0,
            SpentKind::W => of(ManaType::W),
            SpentKind::U => of(ManaType::U),
            SpentKind::B => of(ManaType::B),
            SpentKind::R => of(ManaType::R),
            SpentKind::G => of(ManaType::G),
            SpentKind::C => of(ManaType::C),
            SpentKind::Snow => self.snow_spent,
            SpentKind::Treasure => self.treasure_spent,
            SpentKind::Creature => self.creature_spent,
            SpentKind::Artifact => self.artifact_spent,
            SpentKind::Desert => self.desert_spent,
            SpentKind::Cave => self.cave_spent,
            SpentKind::BasicLand | SpentKind::SnowOfItsColors => 0,
        }
    }
    /// Forgets the mana that was spent.
    pub(crate) fn no_mana(&mut self) {
        self.spent = ManaPool::default();
        self.snow_spent = 0;
        self.snow_mana = ManaPool::default();
        self.treasure_spent = 0;
        self.creature_spent = 0;
        self.artifact_spent = 0;
        self.desert_spent = 0;
        self.cave_spent = 0;
        self.costs_x = false;
        self.costs_c = false;
    }
    pub fn kicked(&self) -> bool {
        self.times_paid("kicker") > 0
    }
}

/// What [`Choice::Mode`] stands for.
pub(crate) enum Numbered<'a> {
    Cost(&'a Costs),
    Mode(&'a Mode),
}

/// A spell or ability on its way to the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Casting {
    kind: CastKind,
    stage: Stage,
    body: Body,
    condition: Option<Condition>,
    pub(crate) ctx: EffectCtx,
    modes: Vec<usize>,
    parts: Vec<Part>,
    /// What it does, and its parts, without words that something changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<Box<Body>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    printed: Option<Vec<Part>>,
    /// How many target slots are settled.
    slots: usize,
    /// Who chooses the targets of this slot, if that is not up to the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chooser: Option<(usize, PlayerId)>,
    mana: ManaCost,
    /// Optional costs that were not asked about yet.
    extras: Vec<OptionalCost>,
    costs: Vec<Cost>,
    /// Cards that were spliced onto the spell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spliced: Vec<ObjectId>,
    /// Objects chosen for each entry of `costs`.
    chosen: Vec<Vec<ObjectId>>,
    /// How many entries of `costs` have all their objects.
    ready: usize,
    paying: Option<Paying>,
    /// A chapter ability of a Saga.
    chapter: bool,
    /// What is paid for, if that is a special action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    action: Option<SpecialAction>,
    /// Numbers that X can be, see [`Game::what_fits`].
    #[serde(default = "any_x")]
    fits: u64,
    /// The mana that was spent and does something once this has been cast.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spent: Vec<Arc<ManaRule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assistant: Option<Assistant>,
    /// What a triggered ability will be on the stack, see [`Waiting::item`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    item: Option<ObjectId>,
}

/// The same with this one as the chosen player.
pub(crate) fn chosen_by(ctx: &EffectCtx, p: PlayerId) -> EffectCtx {
    let mut chosen = ctx.chosen.as_deref().cloned().unwrap_or_default();
    chosen.players = vec![p];
    EffectCtx {
        chosen: Some(Arc::new(chosen)),
        ..ctx.clone()
    }
}

fn any_x() -> u64 {
    ANY_X
}

impl Casting {
    pub fn controller(&self) -> PlayerId {
        self.ctx.controller
    }
    /// Somebody else left who was choosing a target for it or helped to pay. Both
    /// are asked again from the start (rule 800.4g). What was chosen to pay with
    /// and has left with them is chosen again, if that isn't over yet.
    pub fn without(&mut self, p: PlayerId, gone: &[ObjectId]) {
        if self.chooser == Some((self.slots, p)) {
            self.chooser = None;
            let all = self.parts.iter_mut().flat_map(|part| &mut part.targets);
            if let Some(now) = all.into_iter().nth(self.slots) {
                now.clear();
            }
        }
        if let Some(a) = self.assistant.take_if(|a| a.player == p) {
            self.mana = self.mana.plus(&a.cost.unwrap_or_default());
        }
        if let Some(i) = self.chosen_among(gone) {
            if self.stage == Stage::CostChoices {
                self.ready = self.ready.min(i);
                self.chosen
                    .iter_mut()
                    .for_each(|all| all.retain(|id| !gone.contains(id)));
            } else if self.stage != Stage::Finish {
                self.stage = Stage::Lost;
            }
        }
    }
    /// The first cost that one of these was chosen for.
    pub fn chosen_among(&self, these: &[ObjectId]) -> Option<usize> {
        let one = |all: &Vec<ObjectId>| all.iter().any(|id| these.contains(id));
        self.chosen.iter().position(one)
    }
    /// A payment that is not made after all.
    pub fn unpaid(self) -> Option<(PlayerId, Paying)> {
        Some((self.ctx.controller, self.paying?))
    }
    pub fn new(kind: CastKind, body: Body, condition: Option<Condition>, ctx: EffectCtx) -> Self {
        Casting {
            kind,
            stage: if kind == CastKind::Trigger {
                Stage::Modes
            } else {
                Stage::Extras
            },
            body,
            condition,
            ctx,
            modes: vec![],
            parts: vec![],
            before: None,
            printed: None,
            slots: 0,
            chooser: None,
            mana: ManaCost::default(),
            extras: vec![],
            costs: vec![],
            spliced: vec![],
            chosen: vec![],
            ready: 0,
            paying: None,
            chapter: false,
            action: None,
            fits: ANY_X,
            spent: vec![],
            assistant: None,
            item: None,
        }
    }
    pub fn called(self, item: Option<ObjectId>) -> Self {
        Casting { item, ..self }
    }
    /// What is paid while something resolves, and what happens then.
    pub fn paying(&self) -> Option<&Paying> {
        self.paying.as_ref()
    }

    /// The cost that objects are chosen for now, and how many there are so far.
    pub fn being_paid(&self) -> Option<(&Cost, usize)> {
        let n = self.chosen.get(self.ready).map_or(0, |all| all.len());
        self.costs.get(self.ready).map(|c| (c, n))
    }

    /// What can be paid as well, if that is what is asked now.
    pub fn extra(&self) -> Option<&Costs> {
        self.extras.first().map(|e| &e.cost)
    }

    /// How many modes there are to choose from.
    pub fn modes(&self) -> usize {
        self.body.modes.len()
    }

    /// What is chosen by a number now.
    pub fn numbered(&self, n: usize) -> Option<Numbered<'_>> {
        match self.stage {
            Stage::OneOf => self.costs.iter().find_map(|c| match c {
                Cost::OneOf(all) => all.get(n).map(Numbered::Cost),
                _ => None,
            }),
            Stage::Modes => self.body.modes.get(n).map(Numbered::Mode),
            _ => None,
        }
    }

    pub fn payment(ctx: EffectCtx, cost: &Costs, paying: Paying) -> Self {
        Casting {
            stage: Stage::Agree,
            mana: cost.mana(),
            costs: cost.rest().cloned().collect(),
            paying: Some(paying),
            ..Casting::new(CastKind::Payment, Body::default(), None, ctx)
        }
    }
    /// A payment that the player has decided on already.
    pub fn agreed(self) -> Self {
        Casting {
            stage: Stage::Extras,
            ..self
        }
    }
    pub fn for_action(self, action: SpecialAction) -> Self {
        let action = Some(action);
        Casting { action, ..self }
    }
    pub fn chapter(self, chapter: bool) -> Self {
        Casting { chapter, ..self }
    }
    /// The cards for these costs, which are paid in another way.
    pub fn take_out(&mut self, mut paid: impl FnMut(&Cost, Vec<ObjectId>)) {
        for (cost, picked) in self.costs.iter_mut().zip(&self.chosen) {
            if matches!(cost, Cost::Sacrifice { .. } | Cost::Discard { random: false, .. }) {
                paid(cost, picked.clone());
                *cost = Cost::Mana(ManaCost::default());
            }
        }
    }
    /// Whether a number for X has to be announced.
    fn costs_x(&self) -> bool {
        self.mana.x > 0 || uses_x(&self.costs)
    }
    /// Pays an extra cost once more.
    fn pay_also(&mut self, extra: &OptionalCost) {
        self.mana = self.mana.plus(&extra.cost.mana());
        self.costs.extend(extra.cost.rest().cloned());
        match self.ctx.cast.paid.iter_mut().find(|p| p.0 == extra.name) {
            Some(paid) => paid.1 += 1,
            None => self.ctx.cast.paid.push((extra.name.clone(), 1)),
        }
    }
    /// Adds what choosing this mode next costs.
    fn pay_for_mode(&mut self, mode: usize) {
        if let Some(cost) = self.body.price(mode, self.modes.len()).cloned() {
            self.mana = self.mana.plus(&cost.mana());
            self.costs.extend(cost.rest().cloned());
        }
    }
    fn take_mode(&mut self, mode: usize) {
        self.pay_for_mode(mode);
        self.modes.push(mode);
    }
    pub fn is_payment(&self) -> bool {
        self.kind == CastKind::Payment
    }
    fn purpose(&self) -> Purpose {
        match self.kind {
            CastKind::Spell => Purpose::Spell,
            CastKind::Ability { .. } | CastKind::Trigger => Purpose::Ability,
            CastKind::Payment => self.action.map_or(Purpose::Other, Purpose::Action),
        }
    }
}

impl EffectCtx {
    pub(crate) fn with_x(&self, x: u32) -> Self {
        let mut ctx = self.clone();
        (ctx.x, ctx.cast.x) = (x, x);
        ctx
    }
}

impl Look<'_> {
    /// The numbers that X could be as long as it was not announced. They
    /// matter for "target creature with mana value X": only the smallest one
    /// that `works`, or all of them if other costs are about X too.
    pub(crate) fn open_x(
        &self,
        ctx: &EffectCtx,
        costs: &[Cost],
        fits: u64,
        works: impl Fn(&EffectCtx) -> bool,
    ) -> Vec<u32> {
        let least = least_x(costs).max(fits.trailing_zeros());
        if !ctx.cast.costs_x {
            return Vec::from_iter(works(ctx).then_some(ctx.x));
        }
        let most = self.most_x(costs, ctx).min(MOST_MANA_VALUE);
        let all = std::iter::once(least).chain(least + 1..=most);
        let all = all.filter(|x| (*x == least || x_fits(fits, *x)) && works(&ctx.with_x(*x)));
        let picky = costs.iter().any(picks_by_x);
        all.take(if picky { usize::MAX } else { 1 }).collect()
    }

    pub fn body_possible(&self, b: &Body, ctx: &EffectCtx) -> bool {
        let mut always = std::iter::once(&b.targets).chain(b.spliced.iter().map(|m| &m.targets));
        if !always.all(|t| self.targets_possible(t, ctx)) {
            return false;
        }
        if b.modes.is_empty() {
            return true;
        }
        let open = |i: &usize| self.mode_open(b, *i, ctx) && self.targets_possible(&b.modes[*i].targets, ctx);
        let ok: Vec<usize> = (0..b.modes.len()).filter(open).collect();
        let fewest = self.fewest_modes(b, ctx).max(0) as usize;
        let apart = b.modes.iter().flat_map(|m| &m.targets).any(|s| s.apart);
        ok.len() >= fewest && (!apart || self.fit_together(b, &mut vec![], &ok, fewest, ctx))
    }

    /// Whether so many of these modes can be chosen together with the others.
    fn fit_together(&self, b: &Body, with: &mut Vec<usize>, of: &[usize], n: usize, ctx: &EffectCtx) -> bool {
        with.len() >= n
            || of.iter().enumerate().any(|(i, m)| {
                self.goes_with(b, with, *m, ctx) && {
                    with.push(*m);
                    let fits = self.fit_together(b, with, &of[i + 1..], n, ctx);
                    with.pop();
                    fits
                }
            })
    }

    /// Whether a mode can still be chosen if each of them is chosen only once.
    fn mode_open(&self, b: &Body, mode: usize, ctx: &EffectCtx) -> bool {
        let Some(since) = b.unchosen else { return true };
        let before = self.object(ctx.source).map_or(&[][..], |o| &o.modes_chosen);
        !before
            .iter()
            .any(|(of, m, turn)| *m == mode && **of == *b && (since == Unchosen::Ever || *turn == self.g.turn))
    }

    /// Whether there are targets for a mode next to those of the modes that
    /// are chosen already, if they have to be different ones.
    fn goes_with(&self, b: &Body, chosen: &[usize], mode: usize, ctx: &EffectCtx) -> bool {
        let all = chosen.iter().chain([&mode]).flat_map(|m| &b.modes[*m].targets);
        let all = Vec::from_iter(all.filter(|s| s.apart).map(TargetSpec::next_to_others));
        all.len() < 2 || self.targets_possible(&all, ctx)
    }

    /// How many different modes have to be chosen at least.
    pub(crate) fn fewest_modes(&self, b: &Body, ctx: &EffectCtx) -> i32 {
        if b.or_none {
            return 0;
        }
        let n = self.value(b.at_least.as_ref().unwrap_or(&b.choose), ctx);
        if b.repeat {
            n.min(1)
        } else {
            n
        }
    }

    /// The same targets with numbers instead of X and the like.
    fn settled(&self, specs: &[TargetSpec], ctx: &EffectCtx) -> Vec<TargetSpec> {
        let fix = |v: &Value| Value::N(self.value(v, ctx));
        let there = |s: &TargetSpec| {
            let all = self.legal_targets(&s.what, ctx);
            match &s.limit {
                Some(PickLimit::Different(q)) => {
                    let all = Vec::from_iter(all.iter().filter_map(|t| t.object()));
                    self.kinds_of(&all, *q)
                }
                _ => all.len() as i32,
            }
        };
        let one = |s: &TargetSpec| TargetSpec {
            min: match s.as_many_as_possible {
                true => Value::N(self.value(&s.max, ctx).min(there(s))),
                false => fix(&s.min),
            },
            max: match about_targets(&s.max) {
                true => s.max.clone(),
                false => fix(&s.max),
            },
            ..s.clone()
        };
        specs.iter().map(one).collect()
    }

    pub(crate) fn targets_possible(&self, specs: &[TargetSpec], ctx: &EffectCtx) -> bool {
        let specs = self.settled(specs, ctx);
        // Each of them gets at least 1 of what is divided (rule 601.2d).
        let enough = |s: &TargetSpec| {
            let all = s.divide.as_ref().map(|d| self.value(d, ctx));
            all.is_none_or(|all| self.value(&s.min, ctx) <= all)
        };
        if !specs.iter().all(enough) {
            return false;
        }
        match &specs[..] {
            // One is enough, whichever it is. That is quicker with many permanents.
            [s] if number(&s.min) == 1 && s.chosen_by.is_none() && s.at_first.is_none() && s.limit.is_none() => {
                self.has_target(&s.what, ctx)
            }
            specs => TargetSet::new(*self, ctx, specs).possible(),
        }
    }

    fn has_target(&self, kind: &TargetKind, ctx: &EffectCtx) -> bool {
        match kind {
            TargetKind::AnyOf(kinds) => kinds.iter().any(|k| self.has_target(k, ctx)),
            _ => self
                .what_it_could_target(kind)
                .any(|t| self.is_legal_target(kind, t, ctx)),
        }
    }

    /// Everything of the right sort. One of several sorts isn't handled here.
    fn what_it_could_target<'b>(&self, kind: &'b TargetKind) -> Box<dyn Iterator<Item = Target> + 'b>
    where
        Self: 'b,
    {
        let g = self.g;
        let permanents = || g.battlefield.iter().map(|o| Target::Object(*o));
        let players = || g.apnap().into_iter().map(Target::Player);
        match kind {
            TargetKind::AnyTarget => Box::new(players().chain(permanents())),
            TargetKind::Permanent(_) => Box::new(permanents()),
            TargetKind::Player(_) | TargetKind::PlayerWho(_) => Box::new(players()),
            TargetKind::Spell(_) | TargetKind::Ability(_) => Box::new(g.stack.iter().map(|i| Target::Object(i.id))),
            TargetKind::CardIn { zone, .. } => {
                let there = g.objects.values().filter(move |o| o.zone == *zone);
                Box::new(there.map(|o| Target::Object(o.id)))
            }
            TargetKind::AnyOf(_) => Box::new(std::iter::empty()),
        }
    }

    pub fn legal_targets(&self, kind: &TargetKind, ctx: &EffectCtx) -> Vec<Target> {
        let TargetKind::AnyOf(kinds) = kind else {
            let all = self.what_it_could_target(kind);
            return all.filter(|t| self.is_legal_target(kind, *t, ctx)).collect();
        };
        let mut all = vec![];
        for t in kinds.iter().flat_map(|k| self.legal_targets(k, ctx)) {
            if !all.contains(&t) {
                all.push(t);
            }
        }
        all
    }

    pub fn is_legal_target(&self, kind: &TargetKind, t: Target, ctx: &EffectCtx) -> bool {
        let (g, source, p) = (self.g, ctx.source, ctx.controller);
        let permanent = |id: ObjectId| {
            self.map.get(&id).is_some_and(|c| {
                (!c.has(&Keyword::Shroud) || self.ignores_shroud(p, id))
                    && !(c.controller != p
                        && (c.has(&Keyword::Hexproof) || self.hexproof_from(id, source))
                        && !self.ignores_hexproof(p, id))
                    && !self.protected(id, source)
                    && !self.untargetable(c, kind, ctx)
                    && !self.cant_target(p, id)
            })
        };
        match (kind, t) {
            (_, Target::Player(q)) if self.player_untargetable(q, kind, ctx) => false,
            (TargetKind::AnyTarget, Target::Player(q)) => self.can_target_player(q, source, p),
            (TargetKind::AnyTarget, Target::Object(o)) => permanent(o) && self.map[&o].can_be_dealt_damage(),
            (TargetKind::Permanent(f), Target::Object(o)) => permanent(o) && self.matches(o, f, ctx.pov()),
            (TargetKind::Player(w), Target::Player(q)) => w.is(q, p) && self.can_target_player(q, source, p),
            (TargetKind::PlayerWho(w), Target::Player(q)) => {
                self.players(&w.one_of, ctx).contains(&q) && self.can_target_player(q, source, p)
            }
            (TargetKind::Spell(f), Target::Object(o)) => {
                o != source && g.stack.iter().any(|i| i.id == o && i.is_spell()) && self.matches(o, f, ctx.pov())
            }
            (TargetKind::Ability(f), Target::Object(o)) => g
                .stack
                .iter()
                .any(|i| i.id == o && i.id != ctx.item && !i.is_spell() && self.is_like(i, f, ctx.pov())),
            (TargetKind::CardIn { zone, filter }, Target::Object(o)) => {
                g.objects
                    .get(&o)
                    .is_some_and(|x| x.zone == *zone && !x.copy_of_a_card())
                    && !self.cant_target(p, o)
                    && self.matches(o, filter, ctx.pov())
            }
            (TargetKind::AnyOf(kinds), t) => kinds.iter().any(|k| self.is_legal_target(k, t, ctx)),
            _ => false,
        }
    }

    /// Whether something says that a spell or ability like this can't target it.
    fn untargetable(&self, c: &Characteristics, kind: &TargetKind, ctx: &EffectCtx) -> bool {
        let mut bans = c.untargetable.iter();
        bans.any(|b| aims_like(kind, &b.rule) && self.comes_from(ctx, &b.rule, Pov::new(b.you, b.source)))
    }

    fn player_untargetable(&self, p: PlayerId, kind: &TargetKind, ctx: &EffectCtx) -> bool {
        self.rules_of(p).any(|r| match &r.rule {
            PlayerRule::CantBeTargetOf(u) => aims_like(kind, u) && self.comes_from(ctx, u, r.pov()),
            _ => false,
        })
    }

    /// Whether this spell or ability is such a one.
    pub(crate) fn comes_from(&self, ctx: &EffectCtx, of: &Untargetable, pov: Pov) -> bool {
        let spell = || {
            let cast = |o: &Object| o.zone == Zone::Stack && ctx.item == ctx.source;
            ctx.ability.is_none()
                && (self.guise.is_some_and(|g| g.id == ctx.source) || self.g.objects.get(&ctx.source).is_some_and(cast))
        };
        let kind = |only| match only {
            SpellsOr::Spells => spell(),
            SpellsOr::Abilities => !spell(),
            SpellsOr::SpellsAndActivated => !ctx.is_trigger(),
        };
        of.only.is_none_or(kind) && of.by.is(ctx.controller, pov.you) && self.matches(ctx.source, &of.from, pov)
    }
}

/// "Spells that can target only Walls" have to say so.
fn aims_like(kind: &TargetKind, u: &Untargetable) -> bool {
    let Some(only) = &u.aimed_only_at else { return true };
    match kind {
        TargetKind::Permanent(Filter::All(v)) => v.contains(only),
        TargetKind::Permanent(f) => f == only,
        TargetKind::AnyOf(kinds) => kinds.iter().all(|k| aims_like(k, u)),
        _ => false,
    }
}

impl Game {
    pub(crate) fn announcement(&self, c: &Casting) -> Announcement {
        let spell = matches!(c.kind, CastKind::Spell);
        Announcement {
            controller: c.ctx.controller,
            source: c.ctx.source,
            name: self.name(c.ctx.source),
            card: self.objects.get(&c.ctx.source).filter(|_| spell).map(|o| o.face()),
            text: self.text(c.ctx.source),
            own_text: self.text_of(&c.ctx),
            triggered: c.kind == CastKind::Trigger,
            body: c.body.clone(),
            modes: c.modes.clone(),
            targets: c
                .parts
                .iter()
                .flat_map(|p| p.targets.iter().flatten().copied())
                .collect(),
            x: c.ctx.x,
            cast: c.ctx.cast.clone(),
        }
    }

    // ---- What is possible ----

    /// Abilities of `id` that `p` can activate now, apart from simple mana
    /// abilities, which [`Game::mana_choices`] lists.
    /// Whether a spell keeps everybody from casting spells and activating
    /// abilities (rule 702.61a).
    pub(crate) fn split_second(&self) -> bool {
        let look = self.look();
        let has = |id| look.chars(id).is_some_and(|c| c.has_named("split_second"));
        self.stack.iter().any(|i| i.is_spell() && has(i.id))
    }

    pub(crate) fn activatable(&self, p: PlayerId, id: ObjectId) -> Vec<usize> {
        let o = &self.objects[&id];
        let look = self.look();
        let Some(c) = look.chars(id) else { return vec![] };
        let mut out = vec![];
        for (i, a) in c.abilities.iter().enumerate() {
            let Ability::Activated(a) = &**a else { continue };
            if a.from != o.zone {
                continue;
            }
            if !self.may_activate(a, id, p) || self.use_forbidden(p, id, a) {
                continue;
            }
            let ctx = EffectCtx {
                giver: c.giver(i),
                ..EffectCtx::new(id, p)
            };
            if self.is_one_step(&c.abilities[i], &ctx) {
                continue;
            }
            if self.split_second() && !a.is_mana_ability() {
                continue;
            }
            if (a.sorcery_speed || a.is_loyalty()) && !self.sorcery_timing(p) && !self.at_instant_speed(p, id, a) {
                continue;
            }
            let often = c.more_loyalty + c.restricted(Restriction::LoyaltyTwice) as u32;
            if o.used_up(c, i) || (a.is_loyalty() && o.loyalty_used > often) {
                continue;
            }
            let mut ctx = EffectCtx {
                giver: c.giver(i),
                ability: Some(c.abilities[i].clone()),
                ..EffectCtx::new(id, p)
            };
            let Some(a) = look.with_known_costs(a, &ctx) else {
                continue;
            };
            let a = &*a;
            ctx.cast.costs_x = a.mana_cost().x > 0 || uses_x(&a.cost);
            ctx.cast.costs_c = a.mana_cost().asks_for_colorless();
            let what = Purpose::Ability;
            let payable = |x: u32| {
                let ctx = &ctx.with_x(x);
                let aims = || look.open_aims(&a.body, ctx);
                let price = self.adjusted_cost(
                    look,
                    ctx,
                    self.settled_mana(&a.mana_cost(), &a.cost, x, ctx),
                    Priced::Ability(a),
                    &aims,
                );
                let costs = price.with(&a.cost);
                let bill = Bill {
                    x_known: true,
                    ..Bill::new(look, ctx, what)
                };
                self.payable(&bill, &price.mana, &costs, &[])
            };
            let possible = |ctx: &EffectCtx| look.body_possible(&a.body, ctx);
            if look.open_x(&ctx, &a.cost, ANY_X, possible).into_iter().any(payable) {
                out.push(i);
            }
        }
        out
    }

    /// "You may activate equip abilities any time you could cast an instant."
    fn at_instant_speed(&self, p: PlayerId, id: ObjectId, a: &Activated) -> bool {
        self.look().rules_of(p).any(|r| match &r.rule {
            PlayerRule::ActivatesAsInstant { called, of } => {
                a.is_called(called) && self.look().matches(id, of, r.pov())
            }
            _ => false,
        })
    }

    /// The mana with this X, and with what the other costs say about it.
    fn settled_mana(&self, mana: &ManaCost, costs: &[Cost], x: u32, ctx: &EffectCtx) -> ManaCost {
        let mut out = mana.with_x(x);
        let colored = |out: &mut ManaCost, n: u32, colors: &[Color]| {
            let pip = match colors {
                [a] => Pip::One((*a).into()),
                [a, b] => Pip::Hybrid((*a).into(), (*b).into()),
                _ => return,
            };
            out.generic -= n.min(out.generic);
            out.pips.extend(std::iter::repeat_n(pip, n as usize));
        };
        for c in costs {
            match c {
                Cost::XOf(colors) => colored(&mut out, x * mana.x, colors),
                Cost::OnlyChosenColor => {
                    let look = self.look();
                    let colors = look.chosen(ctx.pov()).find(|c| !c.colors.is_empty());
                    let n = out.generic;
                    colored(&mut out, n, colors.map_or(&[], |c| &c.colors));
                }
                _ => {}
            }
        }
        out
    }

    // ---- The casting process ----

    /// Starts casting a card in one of its [`Game::cast_ways`]. Returns the spell.
    pub(crate) fn begin_cast(&mut self, p: PlayerId, id: ObjectId, way: CastWay) -> ObjectId {
        let from = self.objects[&id].zone;
        let fits = way.fits & self.allowed_x(p, id, &way);
        self.helped.clear();
        self.life_for_mana = 0;
        let gave = self.gave_the_way(p, id, &way);
        let off_time = !self.sorcery_timing(p);
        let new = self.move_objects(vec![Move {
            controller: Some(p),
            side: way.side,
            face_down: way.face_down,
            ..Move::new(id, Zone::Stack)
        }])[0]
            .expect("cards keep existing on the stack");
        let mut ctx = EffectCtx::new(new, p);
        ctx.cast = CastInfo {
            from: Some(from),
            way: way.name,
            exile_after: way.exile_after,
            any_mana: way.any_mana,
            then: way.then,
            exile_if_buried: way.exile_if_buried,
            bottom_after: way.bottom_after,
            gained: match gave.is_empty() {
                true => vec![],
                false => vec![(gave, Duration::Forever)],
            },
            off_time,
            ..CastInfo::default()
        };
        self.objects.get_mut(&new).unwrap().cast = ctx.cast.clone();
        self.use_up(p, way.once);
        self.dirty = true;
        // From now on, so that it counts for what the spell costs: "that spell
        // has undaunted".
        if !way.gives.is_empty() {
            self.modify(vec![new], None, way.gives, Duration::Forever, &ctx);
        }
        let mut c = Casting::new(CastKind::Spell, way.body, None, ctx);
        c.mana = way.mana;
        c.costs = way.costs;
        c.extras = way.extras;
        c.before = way.before;
        c.fits = fits;
        self.agenda.push(Task::Cast(Box::new(c)));
        new
    }

    /// Offers cards for casting while something else resolves (rule 608.2g).
    pub(crate) fn may_cast(&mut self, mut o: Box<Offer>, answer: Option<Choice>) {
        let land = match &answer {
            Some(Choice::PlayLand(id)) => Some((*id, 0)),
            Some(Choice::PlayLandAs { object, side, .. }) => Some((*object, *side)),
            _ => None,
        };
        if let Some((id, side)) = land {
            o.objects.retain(|x| *x != id);
            o.left -= 1;
            let p = o.player;
            self.agenda.push(Task::MayCast(o));
            return self.put_land(p, id, side, vec![]);
        }
        let picked = match answer {
            Some(Choice::Cast(id)) => Some((id, 0)),
            Some(Choice::CastAs { object, way, .. }) => Some((object, way)),
            Some(_) => {
                o.left = 0;
                None
            }
            None => None,
        };
        if let Some((id, way)) = picked {
            o.objects.retain(|x| *x != id);
            o.left -= 1;
            let at = self.agenda.len();
            let way = self.offered_ways(&o, id).swap_remove(way);
            let spell = self.begin_cast(o.player, id, way);
            let worth = self.look().mana_value(spell);
            o.total = o.total.map(|n| n.saturating_sub(worth));
            o.cast.push(Target::Object(spell));
            self.agenda.insert(at, Task::MayCast(o));
            return;
        }
        let there = |id: &ObjectId| {
            let zone = self.objects.get(id).map(|o| o.zone);
            zone.is_some_and(|z| !matches!(z, Zone::Battlefield | Zone::Stack))
        };
        o.objects.retain(there);
        let choices = |id: &ObjectId| self.cast_choices(o.player, *id, &self.offered_ways(&o, *id), true);
        let mut options: Vec<Choice> = match o.left {
            0 => vec![],
            _ => o.objects.iter().flat_map(choices).collect(),
        };
        let lands = o.play && o.left > 0 && self.active == o.player;
        if lands && self.player(o.player).lands_played < self.land_limit(o.player) {
            options.extend(o.objects.iter().flat_map(|id| self.as_land(o.player, *id, &[])));
        }
        if options.is_empty() {
            if o.rest {
                self.set_rest(o.objects.into_iter().map(Target::Object).collect());
            }
            return self.set_last(o.cast);
        }
        let for_nothing = |id: &ObjectId| self.offered_ways(&o, *id).iter().any(|w| w.mana.is_free());
        // Who has to cast it for free is not forced to pay mana for it.
        if !(o.must && (!o.free || o.objects.iter().any(for_nothing))) {
            options.push(Choice::No);
        }
        let kind = DecisionKind::MayCast {
            objects: o.objects.clone(),
            free: o.free,
        };
        self.ask(o.player, kind, options, Task::MayCast(o));
    }

    pub(crate) fn begin_activate(&mut self, p: PlayerId, id: ObjectId, index: usize) {
        let chars = self.look().shared_chars(id).unwrap();
        let ability = chars.abilities[index].clone();
        let Ability::Activated(a) = &*ability else { return };
        let mut ctx = EffectCtx::new(id, p);
        ctx.giver = chars.giver(index);
        ctx.cast = self.objects[&id].cast.clone();
        // From now on it is the mana for the ability that counts.
        ctx.cast.no_mana();
        ctx.ability = Some(ability.clone());
        let Some(a) = self.look().with_known_costs(a, &ctx) else {
            return;
        };
        let mut c = Casting::new(CastKind::Ability { index }, a.body.clone(), None, ctx);
        c.mana = a.mana_cost();
        c.costs = a.cost.iter().filter(|c| !matches!(c, Cost::Mana(_))).cloned().collect();
        self.agenda.push(Task::Cast(Box::new(c)));
    }

    /// Whether everything announced so far can be paid for, with this X or more.
    fn can_go_on(&self, c: &Casting, x: u32) -> bool {
        self.can_pay_x(c, x.max(least_x(&c.costs)), false)
    }
    fn can_pay_x(&self, c: &Casting, x: u32, x_known: bool) -> bool {
        let mut ctx = c.ctx.with_x(x);
        ctx.cast.costs_x |= c.costs_x();
        ctx.cast.costs_c |= c.mana.asks_for_colorless();
        let price = self.final_price(c, x);
        let bill = Bill {
            x_known,
            ..self.bill(c, &ctx)
        };
        self.payable(&bill, &price.mana, &price.with(&c.costs), &c.chosen)
    }

    /// Whether there are targets if the next extra cost is not paid.
    fn works_without(&self, c: &Casting) -> bool {
        let possible = |ctx: &EffectCtx| self.look().body_possible(&c.body, ctx);
        !self.open_x(c, possible).is_empty()
            || c.extras.iter().skip(1).any(|extra| {
                let mut with = c.clone();
                with.pay_also(extra);
                self.can_work(&with)
            })
    }

    /// The numbers that X could be, see [`Look::open_x`].
    fn open_x(&self, c: &Casting, works: impl Fn(&EffectCtx) -> bool) -> Vec<u32> {
        let mut ctx = c.ctx.clone();
        ctx.cast.costs_x |= c.costs_x();
        self.look().open_x(&ctx, &c.costs, c.fits, works)
    }

    /// Whether there are targets for a number that can be paid for.
    fn can_work(&self, c: &Casting) -> bool {
        let all = self.open_x(c, |ctx| self.look().body_possible(&c.body, ctx));
        all.into_iter().any(|x| self.can_pay_x(c, x, true))
    }

    /// How often this extra cost can be paid.
    fn how_often(&self, c: &Casting, extra: &OptionalCost) -> Vec<u32> {
        let mut with = c.clone();
        let mut out = vec![];
        for n in 0..1000 {
            if !self.payable(
                &self.bill(&with, &with.ctx),
                &ManaCost::default(),
                &with.costs,
                &with.chosen,
            ) {
                break;
            }
            if self.can_go_on(&with, 0) {
                out.push(n);
            }
            with.pay_also(extra);
        }
        out
    }

    fn bill<'a>(&'a self, c: &Casting, ctx: &'a EffectCtx) -> Bill<'a> {
        Bill::new(self.look(), ctx, c.purpose())
    }

    /// Runs the casting process until it needs an answer or is complete.
    pub(crate) fn continue_cast(&mut self, mut c: Casting, mut answer: Option<Choice>) {
        let p = c.ctx.controller;
        loop {
            match c.stage {
                Stage::Agree => match answer.take() {
                    None if self.can_go_on(&c, 0) => {
                        let mut cost = Costs(c.costs.clone());
                        let mana = c.mana.without_tapping();
                        if mana != ManaCost::default() || cost.0.is_empty() {
                            cost.0.insert(0, Cost::Mana(mana));
                        }
                        let kind = self.payment_kind(cost, c.paying.as_ref().unwrap());
                        self.ask(p, kind, vec![Choice::Yes, Choice::No], Task::Cast(Box::new(c)));
                        return;
                    }
                    Some(Choice::Yes) => c.stage = Stage::OneOf,
                    _ => {
                        self.settle_payment(p, c.paying.unwrap(), None);
                        return;
                    }
                },
                Stage::Extras => {
                    let Some(extra) = c.extras.first().cloned() else {
                        c.stage = Stage::Splice;
                        continue;
                    };
                    if extra.any_number {
                        if let Some(Choice::Number(n)) = answer.take() {
                            (0..n).for_each(|_| c.pay_also(&extra));
                            c.extras.remove(0);
                            continue;
                        }
                        let options = self.how_often(&c, &extra);
                        if options.iter().all(|n| *n == 0) {
                            c.extras.remove(0);
                            continue;
                        }
                        let kind = DecisionKind::PayExtra {
                            name: extra.name.clone(),
                            cost: extra.cost.to_string(),
                        };
                        let options = options.into_iter().map(Choice::Number).collect();
                        self.ask(p, kind, options, Task::Cast(Box::new(c)));
                        return;
                    }
                    let mut with = c.clone();
                    with.pay_also(&extra);
                    match answer.take() {
                        Some(Choice::Yes) => {
                            c = with;
                            if !extra.repeat {
                                c.extras.remove(0);
                            }
                        }
                        // Then it could need more modes or targets.
                        None if self.can_work(&with) => {
                            let kind = DecisionKind::PayExtra {
                                name: extra.name.clone(),
                                cost: extra.cost.to_string(),
                            };
                            let mut options = vec![Choice::Yes, Choice::No];
                            options.truncate(if self.works_without(&c) { 2 } else { 1 });
                            self.ask(p, kind, options, Task::Cast(Box::new(c)));
                            return;
                        }
                        _ => {
                            c.extras.remove(0);
                        }
                    }
                }
                Stage::Splice => {
                    if let Some(Choice::Object(card)) = answer {
                        if let Some(with) = self.spliced(&c, card) {
                            self.reveal(p, card);
                            c = with;
                        }
                    }
                    let open = match answer.take() {
                        Some(Choice::Done) => vec![],
                        _ => self.can_splice(&c),
                    };
                    if open.is_empty() {
                        c.stage = Stage::OneOf;
                        continue;
                    }
                    let options = open.into_iter().map(Choice::Object).chain([Choice::Done]);
                    let kind = DecisionKind::Splice { onto: c.ctx.source };
                    self.ask(p, kind, options.collect(), Task::Cast(Box::new(c)));
                    return;
                }
                Stage::OneOf => {
                    let Some(i) = c.costs.iter().position(|x| matches!(x, Cost::OneOf(_))) else {
                        c.stage = Stage::Modes;
                        continue;
                    };
                    let Cost::OneOf(options) = c.costs[i].clone() else {
                        unreachable!()
                    };
                    let with = |n: usize| {
                        let mut with = c.clone();
                        with.mana = with.mana.plus(&options[n].mana());
                        with.costs.splice(i..=i, options[n].rest().cloned());
                        with
                    };
                    if let Some(Choice::Mode(n)) = answer.take() {
                        c = with(n);
                        continue;
                    }
                    let mut open: Vec<Choice> = (0..options.len())
                        .filter(|n| self.can_go_on(&with(*n), 0))
                        .map(Choice::Mode)
                        .collect();
                    if open.len() < 2 {
                        answer = open.pop();
                        if answer.is_none() {
                            self.give_up(c);
                            return;
                        }
                        continue;
                    }
                    let costs = options.iter().map(|o| o.to_string()).collect();
                    self.ask(p, DecisionKind::ChooseCost { costs }, open, Task::Cast(Box::new(c)));
                    return;
                }
                Stage::Modes => match self.choose_modes(&mut c, answer.take()) {
                    Some(true) => c.stage = Stage::X,
                    Some(false) => return,
                    None => {
                        self.give_up(c);
                        return;
                    }
                },
                Stage::X => {
                    if c.costs_x() {
                        let Some(Choice::Number(x)) = answer.take() else {
                            let mut options = vec![];
                            let picky = c.costs.iter().any(picks_by_x);
                            for x in least_x(&c.costs)..=self.look().most_x(&c.costs, &c.ctx) {
                                if picky && x <= MOST_MANA_VALUE {
                                    let ctx = EffectCtx { x, ..c.ctx.clone() };
                                    let price = self.final_price(&c, x);
                                    if !self.payable_for_x(
                                        &self.bill(&c, &ctx),
                                        &price.mana,
                                        &price.with(&c.costs),
                                        &c.chosen,
                                    ) {
                                        continue;
                                    }
                                } else if picky || !self.can_go_on(&c, x) {
                                    break;
                                }
                                if !x_fits(c.fits, x) {
                                    continue;
                                }
                                // X targets need as many legal ones.
                                let mut ctx = c.ctx.clone();
                                (ctx.x, ctx.cast.x) = (x, x);
                                let look = self.look();
                                if c.body
                                    .parts(&c.modes)
                                    .iter()
                                    .all(|m| look.targets_possible(c.body.part(*m).0, &ctx))
                                {
                                    options.push(Choice::Number(x));
                                }
                            }
                            if options.is_empty() {
                                self.give_up(c);
                                return;
                            }
                            self.ask(p, DecisionKind::ChooseX, options, Task::Cast(Box::new(c)));
                            return;
                        };
                        (c.ctx.x, c.ctx.cast.x) = (x, x);
                        c.ctx.cast.costs_x = true;
                    }
                    c.printed = c.before.take().map(|body| {
                        let parts = body.parts(&c.modes).into_iter().map(|m| {
                            let (specs, effects) = body.part(m);
                            Part {
                                targets: vec![],
                                divided: vec![],
                                specs: self.look().settled(specs, &c.ctx),
                                effects: effects.to_vec(),
                            }
                        });
                        parts.collect()
                    });
                    for m in c.body.parts(&c.modes) {
                        let (specs, effects) = c.body.part(m);
                        let specs = self.look().settled(specs, &c.ctx);
                        if !self.look().targets_possible(&specs, &c.ctx) {
                            self.give_up(c);
                            return;
                        }
                        c.parts.push(Part {
                            targets: vec![vec![]; specs.len()],
                            divided: vec![vec![]; specs.len()],
                            specs,
                            effects: effects.to_vec(),
                        });
                    }
                    c.stage = Stage::Targets;
                }
                Stage::Targets => {
                    if !self.choose_targets(&mut c, answer.take()) {
                        return;
                    }
                    c.stage = Stage::Divide;
                }
                Stage::Divide => {
                    if !self.divide(&mut c, answer.take()) {
                        return;
                    }
                    if c.kind == CastKind::Trigger {
                        c.stage = Stage::Finish;
                        continue;
                    }
                    let price = self.final_price(&c, c.ctx.x);
                    c.costs = price.with(&c.costs).into_owned();
                    c.mana = price.mana;
                    c.chosen = vec![vec![]; c.costs.len()];
                    // A cost can be about what was chosen.
                    if let Some(p) = c.parts.first().filter(|p| !p.specs.is_empty()) {
                        c.ctx.targets = p.targets.clone();
                    }
                    c.stage = Stage::CostChoices;
                }
                Stage::CostChoices => {
                    let i = c.ready;
                    if i == c.costs.len() {
                        c.mana = c.mana.saved(&self.reserved(self.look(), &c.ctx, &c.costs, &c.chosen));
                        c.stage = Stage::Assist;
                        continue;
                    }
                    if matches!(c.costs[i], Cost::PromiseOpponent) {
                        let mut all = self.look().players(&Sel::EachOpponent, &c.ctx);
                        all.retain(|p| {
                            let mut with = c.ctx.clone();
                            with.cast.promised = Some(*p);
                            let mut then = c.costs.iter();
                            then.all(|x| !matches!(x, Cost::Do(e) if !self.can_do(e, &with, 1)))
                        });
                        c.ctx.cast.promised = match answer.take() {
                            Some(Choice::Player(p)) => Some(p),
                            _ if all.len() < 2 => all.first().copied(),
                            _ => {
                                let kind = DecisionKind::Choose {
                                    source: c.ctx.source,
                                    topic: Topic::Player,
                                    flips: vec![],
                                };
                                let options = all.into_iter().map(Choice::Player).collect();
                                return self.ask(p, kind, options, Task::Cast(Box::new(c)));
                            }
                        };
                        c.ready += 1;
                        continue;
                    }
                    if let Cost::RemoveCounters {
                        kind: None,
                        count,
                        from,
                    } = &c.costs[i]
                    {
                        // Counters of any kind: one after the other, so that each kind is known.
                        let n = self.look().value(count, &c.ctx).max(0) as usize;
                        if n != 1 {
                            let one = Cost::RemoveCounters {
                                kind: None,
                                count: Value::N(1),
                                from: from.clone(),
                            };
                            c.costs.splice(i..=i, vec![one; n]);
                            c.chosen.splice(i..=i, vec![vec![]; n]);
                            continue;
                        }
                        let mut kinds = self.kinds_to_pay_with(&c.ctx, &c.costs, &c.chosen, i);
                        let picked = match answer.take() {
                            Some(Choice::Word(k)) => Some(k),
                            _ if kinds.len() < 2 => kinds.pop(),
                            _ => None,
                        };
                        if let (Some(k), Cost::RemoveCounters { kind, .. }) = (picked, &mut c.costs[i]) {
                            *kind = Some(k);
                            continue;
                        }
                        if kinds.is_empty() {
                            self.give_up(c);
                            return;
                        }
                        let kind = DecisionKind::ChooseCounters {
                            source: c.ctx.source,
                            object: c.ctx.source,
                            moved: None,
                        };
                        self.ask(
                            p,
                            kind,
                            kinds.into_iter().map(Choice::Word).collect(),
                            Task::Cast(Box::new(c)),
                        );
                        return;
                    }
                    let Some(mut cands) = self.cost_candidates(&c.ctx, &c.costs[i], &c.costs) else {
                        c.ready += 1;
                        continue;
                    };
                    match answer.take() {
                        Some(Choice::Object(o)) => c.chosen[i].push(o),
                        Some(_) => {
                            c.ready += 1;
                            continue;
                        }
                        None => {}
                    }
                    let counters = |c: &Cost| match c {
                        Cost::RemoveCounters { kind, .. } => Some(kind.clone()),
                        _ => None,
                    };
                    let same_use = |j: &usize| {
                        let other = *j != i && !c.chosen[*j].is_empty();
                        !other
                            || counters(&c.costs[*j]) == counters(&c.costs[i])
                                && self
                                    .cost_candidates(&c.ctx, &c.costs[*j], &c.costs)
                                    .is_some_and(|x| x.how == cands.how)
                    };
                    let taken: Vec<usize> = (0..c.chosen.len()).filter(same_use).collect();
                    for used in taken.iter().flat_map(|j| &c.chosen[*j]) {
                        // Objects with several counters are listed several times.
                        if let Some(at) = cands.objects.iter().position(|x| x == used) {
                            cands.objects.remove(at);
                        }
                    }
                    let enough = self.enough(&cands, &c.chosen[i]);
                    // Nothing to choose if it takes all of them, such as "sacrifice all lands you control".
                    let missing = (cands.count as usize).saturating_sub(c.chosen[i].len());
                    if c.costs[i].takes_all() && !cands.any_number() && cands.objects.len() == missing {
                        c.chosen[i].append(&mut cands.objects);
                        c.ready += 1;
                        continue;
                    }
                    // More creatures than needed can crew (rule 702.122a).
                    if enough && (!cands.any_number() || cands.objects.is_empty()) {
                        c.ready += 1;
                        continue;
                    }
                    let mut cands = cands.objects;
                    cands.dedup();
                    let mut options: Vec<Choice> = cands
                        .into_iter()
                        .filter(|o| {
                            let mut chosen = c.chosen.clone();
                            chosen[i].push(*o);
                            self.payable(&self.bill(&c, &c.ctx), &c.mana, &c.costs, &chosen)
                        })
                        .map(Choice::Object)
                        .collect();
                    if enough {
                        options.push(Choice::Done);
                    }
                    if options.is_empty() {
                        // Cannot happen for costs checked by `payable`, but never get stuck.
                        self.give_up(c);
                        return;
                    }
                    let kind = match c.costs[i] {
                        Cost::Discard { .. } => DecisionKind::Discard,
                        Cost::Sacrifice { .. } => DecisionKind::Sacrifice,
                        _ => DecisionKind::PayWith {
                            cost: c.costs[i].to_string(),
                        },
                    };
                    self.ask(p, kind, options, Task::Cast(Box::new(c)));
                    return;
                }
                Stage::Assist => {
                    if !self.assist(&mut c, answer.take()) {
                        return;
                    }
                    c.stage = Stage::Mana;
                }
                Stage::Mana => {
                    if !c.mana.is_free() {
                        let r = self.kept_for_costs(&c);
                        let mut again = Box::new(c.clone());
                        let again = |mana| {
                            again.mana = mana;
                            Task::Cast(again)
                        };
                        c.ctx.cast.costs_c = c.mana.asks_for_colorless();
                        match self.pay_mana(c.purpose(), &c.ctx, c.mana.clone(), &r, answer.take(), again) {
                            Paid::Yes(spent) => {
                                c.spent = spent.rules.clone();
                                c.spent.retain(|r| r.when_spent.is_some());
                                if c.kind == CastKind::Spell {
                                    self.expend(p, spent.mana.total());
                                }
                                if c.purpose() != Purpose::Other || c.is_payment() {
                                    self.note_mana(&mut c.ctx, spent, c.kind == CastKind::Spell);
                                }
                            }
                            Paid::NotYet => return,
                            Paid::Impossible => {
                                self.give_up(c);
                                return;
                            }
                        }
                    }
                    c.stage = Stage::Rest;
                }
                Stage::Rest => {
                    // Rule 903.9b: also as a cost.
                    if let Some((object, to)) = self.commander_in_costs(c.ctx.source, &c.costs, &c.chosen) {
                        self.agenda.push(Task::Cast(Box::new(c)));
                        self.agenda.push(Task::CommandZone {
                            object,
                            to,
                            instead: true,
                        });
                        return;
                    }
                    if c.paying.as_ref().is_some_and(|p| p.together) {
                        self.snapshot = None;
                        return self.hold_payment(c);
                    }
                    self.pay_costs(&mut c.ctx, &c.costs, &c.chosen);
                    self.diverted.clear();
                    c.stage = Stage::Finish;
                }
                Stage::Finish => {
                    match c.paying {
                        Some(paying) => {
                            self.snapshot = None;
                            self.settle_payment(p, paying, Some(c.ctx));
                        }
                        None => self.finish_cast(c),
                    }
                    return;
                }
                Stage::Lost => return self.give_up(c),
            }
        }
    }

    /// What can't be used for the mana, because other costs need it.
    fn kept_for_costs(&self, c: &Casting) -> Reserved {
        Reserved {
            saves: 0,
            less: ManaCost::default(),
            ..self.reserved(self.look(), &c.ctx, &c.costs, &c.chosen)
        }
    }

    /// What is paid for if the question is how to pay the mana of a spell, an ability or an effect.
    pub(crate) fn mana_asked(&self) -> Option<(Purpose, &EffectCtx, &ManaCost, Reserved)> {
        match self.agenda.last() {
            Some(Task::Cast(c)) if c.stage == Stage::Mana => {
                Some((c.purpose(), &c.ctx, &c.mana, self.kept_for_costs(c)))
            }
            _ => None,
        }
    }

    /// Pays what was chosen for a payment before.
    pub(crate) fn pay_the_rest(&mut self, mut c: Casting) -> Option<(PlayerId, Paying, EffectCtx)> {
        self.pay_costs(&mut c.ctx, &c.costs, &c.chosen);
        self.diverted.clear();
        Some((c.ctx.controller, c.paying?, c.ctx))
    }

    /// Whether all modes are chosen; if not, a decision is pending. `None` if
    /// not enough of them are possible.
    fn choose_modes(&mut self, c: &mut Casting, answer: Option<Choice>) -> Option<bool> {
        let mut p = c.ctx.controller;
        if c.body.modes.is_empty() {
            return Some(true);
        }
        if c.body.opponent_chooses {
            match answer {
                Some(Choice::Player(q)) => c.ctx.that_player = Some(q),
                None => c.ctx.that_player = None,
                _ => {}
            }
            p = match c.ctx.that_player {
                Some(q) => q,
                None => match self.look().players(&Sel::EachOpponent, &c.ctx)[..] {
                    [] => return None,
                    [q] => q,
                    ref all => {
                        let kind = DecisionKind::Choose {
                            source: c.ctx.source,
                            topic: Topic::Player,
                            flips: vec![],
                        };
                        let options = all.iter().copied().map(Choice::Player).collect();
                        self.ask(p, kind, options, Task::Cast(Box::new(c.clone())));
                        return Some(false);
                    }
                },
            };
            c.ctx.that_player = Some(p);
        }
        let finished = answer == Some(Choice::Done);
        if let Some(Choice::Mode(m)) = answer {
            c.take_mode(m);
        }
        let look = self.look();
        let most = look.value(&c.body.choose, &c.ctx).max(0) as usize;
        let least = match &c.body.at_least {
            Some(v) => look.value(v, &c.ctx).max(0) as usize,
            None if c.body.or_none && c.modes.is_empty() => 0,
            None => most,
        };
        let worth = |m: &usize| c.body.modes[*m].worth as usize;
        let so_far: usize = c.modes.iter().map(worth).sum();
        // A mode without a cheaper target may be too expensive.
        let matters = c.modes.len() + 1 >= least && self.targets_matter(c);
        let affordable = |m: usize, x: u32| {
            let mut with = c.clone();
            with.take_mode(m);
            with.stage = Stage::Targets;
            self.can_pay_x(&with, x, true)
        };
        let open: Vec<usize> = (0..c.body.modes.len())
            .filter(|m| c.body.repeat || !c.modes.contains(m))
            .filter(|m| so_far + worth(m) <= most.max(1))
            .filter(|m| look.mode_open(&c.body, *m, &c.ctx) && look.goes_with(&c.body, &c.modes, *m, &c.ctx))
            .filter(|m| {
                let targets = &c.body.modes[*m].targets;
                let free = c.body.price(*m, c.modes.len()).is_none();
                let mut with = c.clone();
                with.pay_for_mode(*m);
                self.open_x(c, |ctx| look.targets_possible(targets, ctx))
                    .into_iter()
                    .any(|x| {
                        let paid = free && x <= c.ctx.x || self.can_pay_x(&with, x, true);
                        paid && (!matters || affordable(*m, x))
                    })
            })
            .collect();
        if !finished && so_far < most {
            if !c.body.repeat && least == most && c.modes.len() + open.len() == most && c.body.modes.len() == most {
                // All of them, as for a fused spell.
                c.modes.extend(open);
            } else if c.body.random && !open.is_empty() {
                c.take_mode(open[self.rng.below(open.len())]);
                return self.choose_modes(c, None);
            } else if !open.is_empty() {
                let mut options: Vec<Choice> = open.into_iter().map(Choice::Mode).collect();
                if c.modes.len() >= least {
                    options.push(Choice::Done);
                }
                self.ask(p, DecisionKind::ChooseMode, options, Task::Cast(Box::new(c.clone())));
                return Some(false);
            } else if c.modes.len() < least {
                return None;
            }
        }
        c.modes.sort();
        // Rule 603.3c.
        if c.modes.is_empty() && matches!(c.kind, CastKind::Trigger) {
            return None;
        }
        // Rule 700.17. A fused spell has both halves, but no modes.
        let fused = self.look().object(c.ctx.source).map(|o| o.card);
        let fused = fused.is_some_and(|card| self.db.card(card.on_side(0)).layout == Layout::Fuse);
        c.ctx.cast.modes = if fused { 0 } else { c.modes.len() as u32 };
        if !c.modes.is_empty() && !fused {
            self.player_did(p, "faces a dilemma", 1);
        }
        if c.body.unchosen.is_some() {
            let (body, turn) = (Arc::new(c.body.clone()), self.turn);
            let gone = self.lki.get_mut(&c.ctx.source).map(|l| &mut l.object);
            if let Some(o) = self.objects.get_mut(&c.ctx.source).or(gone) {
                o.modes_chosen.extend(c.modes.iter().map(|m| (body.clone(), *m, turn)));
            }
        }
        Some(true)
    }

    /// The spell with the text of this card as well (rule 702.47), if that is
    /// possible.
    fn spliced(&self, c: &Casting, card: ObjectId) -> Option<Casting> {
        let look = self.look();
        let onto = |k: &Keyword| match k {
            Keyword::Named(k) if k.name == "splice" => {
                let fits = |f: &Filter| look.matches(c.ctx.source, f, c.ctx.pov());
                k.cost.clone().filter(|_| k.filter.as_ref().is_some_and(fits))
            }
            _ => None,
        };
        let cost = look.chars(card)?.keywords.iter().find_map(onto)?;
        let o = self.objects.get(&card)?;
        let text = self.db.card(o.card.on_side(o.side)).spell.clone()?;
        let mut with = c.clone();
        with.pay_also(&OptionalCost {
            name: "splice".into(),
            cost,
            repeat: false,
            any_number: false,
        });
        with.spliced.push(card);
        with.ctx.cast.spliced.push(card);
        let mode = Mode {
            text: self.name(card),
            targets: text.targets,
            effects: text.effects,
            cost: None,
            worth: 1,
        };
        // It is a part of the spell now.
        let reworded = Body {
            spliced: vec![mode.clone()],
            ..Body::default()
        };
        let reworded = self.words_around().iter().fold(reworded, |b, w| w.in_body(&b));
        with.body.spliced.extend(reworded.spliced);
        with.before.iter_mut().for_each(|b| b.spliced.push(mode.clone()));
        Some(with)
    }

    /// Cards in the hand that can be spliced onto this spell now.
    fn can_splice(&self, c: &Casting) -> Vec<ObjectId> {
        if c.kind != CastKind::Spell {
            return vec![];
        }
        let hand = self.player(c.ctx.controller).hand.iter().copied();
        let new = hand.filter(|id| !c.spliced.contains(id));
        let works = |with: Casting| self.can_work(&with);
        new.filter(|id| self.spliced(c, *id).is_some_and(works)).collect()
    }

    /// Whether that is settled. The amount is said before the caster uses mana
    /// abilities, not after it.
    fn assist(&mut self, c: &mut Casting, answer: Option<Choice>) -> bool {
        let spell = c.ctx.source;
        let kind = DecisionKind::Assist { spell };
        let (player, cost, answer) = match (c.assistant.take(), answer) {
            (None, None) => {
                let mut who = self.assistants(&self.bill(c, &c.ctx), &c.mana);
                who.retain(|(_, n)| *n > 0);
                if who.is_empty() {
                    return true;
                }
                let who = who.into_iter().map(|(p, _)| Choice::Target(Target::Player(p)));
                let options = [Choice::Done].into_iter().chain(who).collect();
                self.ask(c.controller(), kind, options, Task::Cast(Box::new(c.clone())));
                return false;
            }
            (None, Some(Choice::Target(Target::Player(player)))) => {
                let who = self.assistants(&self.bill(c, &c.ctx), &c.mana);
                let most = who.iter().find(|(p, _)| *p == player).map_or(0, |(_, n)| *n);
                c.assistant = Some(Assistant { player, cost: None });
                let options = (0..=most).map(Choice::Number).collect();
                self.ask(player, kind, options, Task::Cast(Box::new(c.clone())));
                return false;
            }
            (None, _) => return true,
            (Some(a), Some(Choice::Number(n))) if a.cost.is_none() => {
                c.mana = c.mana.without_generic(n);
                (a.player, ManaCost::generic(n), None)
            }
            (Some(a), answer) => (a.player, a.cost.unwrap_or_default(), answer),
        };
        if cost.is_free() {
            return true;
        }
        let mut again = Box::new(c.clone());
        let again = |cost| {
            let cost = Some(cost);
            again.assistant = Some(Assistant { player, cost });
            Task::Cast(again)
        };
        let ctx = assisting(spell, player);
        match self.pay_mana(Purpose::Assist, &ctx, cost, &Reserved::default(), answer, again) {
            Paid::Yes(spent) => {
                self.expend(player, spent.mana.total());
                self.note_mana(&mut c.ctx, spent, true);
                true
            }
            Paid::NotYet => false,
            // Cannot happen, because they were only asked for what they have.
            Paid::Impossible => true,
        }
    }

    /// Notes mana that somebody spent on a spell. "Whenever you expend 4" is
    /// about the fourth of a turn (rule 700.14).
    fn expend(&mut self, player: PlayerId, mana: u32) {
        let pl = &mut self.players[player.0 as usize];
        let before = pl.expended;
        pl.expended += mana;
        for n in before + 1..=before + mana {
            self.player_did(player, &format!("expends {n}"), n);
        }
    }

    /// What a spell or ability remembers of the mana that was spent on it.
    fn note_mana(&self, ctx: &mut EffectCtx, spent: Spent, is_spell: bool) {
        for r in &spent.rules {
            if is_spell && !r.gives.is_empty() && self.look().matches(ctx.source, &r.to, ctx.pov()) {
                ctx.cast.gained.push((r.gives.clone(), r.until.clone()));
            }
        }
        ctx.cast.spent.add(&spent.mana);
        ctx.cast.snow_spent += spent.snow;
        ctx.cast.snow_mana.add(&spent.snow_mana);
        ctx.cast.treasure_spent += spent.treasure;
        ctx.cast.creature_spent += spent.creature;
        ctx.cast.artifact_spent += spent.artifact;
        ctx.cast.desert_spent += spent.desert;
        ctx.cast.cave_spent += spent.cave;
        ctx.cast.paid_with_life += spent.with_life;
    }

    fn still_watches(&self, p: PlayerId, r: &ManaRule) -> bool {
        let there = r.source.and_then(|id| self.cache.get(&id));
        there.is_some_and(|c| {
            let same = |a: &Arc<Ability>| matches!(&**a, Ability::WhenManaSpent { body, .. } if Some(body) == r.when_spent.as_ref());
            c.controller == p && c.abilities.iter().any(same)
        })
    }

    /// "When you spend this mana to cast a creature spell, scry 1."
    fn mana_was_spent(&mut self, p: PlayerId, (item, of): (ObjectId, ObjectId), kind: StackKind, r: &ManaRule) {
        let on = match kind {
            StackKind::Spell => Some(&r.to),
            StackKind::Activated => r.to_abilities.as_ref(),
            StackKind::Triggered => None,
        };
        let (Some(body), Some(source), Some(on)) = (&r.when_spent, r.source, on) else {
            return;
        };
        self.refresh();
        // What the ability is of can be gone.
        if *on == Filter::Any || self.look().matches(of, on, Pov::new(p, source)) {
            let ability = Arc::new(Ability::from(Triggered::new(Trigger::WhenYouDo, body.clone())));
            let ctx = EffectCtx {
                that: Some(item),
                ..EffectCtx::new(source, p)
            };
            self.waiting.push(Waiting::new(p, ability, ctx));
        }
    }

    /// Something cannot be put on the stack after all. A trigger is removed
    /// (rules 603.3c, 603.3d) and a payment is not made. A spell or ability is
    /// taken back (rule 734.1), and is not offered again right away.
    fn give_up(&mut self, c: Casting) {
        let player = c.ctx.controller;
        match (c.kind, c.paying) {
            (CastKind::Trigger, _) => {}
            (_, Some(paying)) => self.settle_payment(player, paying, None),
            _ => self.rewind(player),
        }
    }

    fn final_price(&self, c: &Casting, x: u32) -> Price {
        self.priced(c, x, &|ctx| self.aims(c, ctx))
    }

    fn priced(&self, c: &Casting, x: u32, aims: &dyn Fn(&EffectCtx) -> Aims) -> Price {
        let mut cost = self.settled_mana(&c.mana, &c.costs, x, &c.ctx);
        for each in &c.costs {
            if let Cost::ManaXTimes(m) = each {
                cost = (0..x).fold(cost, |sum, _| sum.plus(m));
            }
        }
        let what = match (c.kind, c.ctx.ability.as_deref()) {
            (CastKind::Spell, _) => Priced::Spell,
            (CastKind::Ability { .. }, Some(Ability::Activated(a))) => Priced::Ability(a),
            _ => return Price::from(cost),
        };
        let mut ctx = c.ctx.clone();
        ctx.x = x;
        // "Kicked spells cost {1} less": how it is cast is known by now.
        let look = Look {
            being_cast: (c.kind == CastKind::Spell).then_some(&ctx),
            ..self.look()
        };
        self.adjusted_cost(look, &ctx, cost, what, &|| aims(&ctx))
    }

    /// Whether the cost depends on the targets.
    fn targets_matter(&self, c: &Casting) -> bool {
        let asked = Cell::new(false);
        self.priced(c, c.ctx.x, &|_| {
            asked.set(true);
            Aims::default()
        });
        asked.get()
    }

    /// The targets so far, and what is possible for the rest.
    fn aims(&self, c: &Casting, ctx: &EffectCtx) -> Aims {
        let look = self.look();
        if matches!(
            c.stage,
            Stage::Agree | Stage::Extras | Stage::Splice | Stage::OneOf | Stage::Modes
        ) {
            return look.open_aims(&c.body, ctx);
        }
        let mut out = Aims::default();
        if c.parts.is_empty() {
            for m in c.body.parts(&c.modes) {
                let specs = look.settled(c.body.part(m).0, ctx);
                let open = |s: &TargetSpec| (number(&s.min), number(&s.max), look.legal_targets(&s.what, ctx));
                let open = specs.iter().map(open);
                out.open.extend(open);
            }
            return out;
        }
        let slots = c.parts.iter().flat_map(|p| p.specs.iter().zip(&p.targets));
        for (i, (s, chosen)) in slots.enumerate() {
            out.chosen.extend(chosen);
            if i >= c.slots && chosen.len() < number(&s.max) as usize {
                let more = |v: &Value| number(v).saturating_sub(chosen.len() as u32);
                let possible = look.legal_targets(&s.what, ctx);
                out.open.push((more(&s.min), more(&s.max), possible));
            }
        }
        out
    }

    /// The player who chooses the targets of this slot, or `None` if the
    /// controller has to say first who that is.
    fn chooser(
        &mut self,
        c: &mut Casting,
        slot: (usize, usize),
        index: usize,
        answer: &mut Option<Choice>,
    ) -> Option<PlayerId> {
        let you = c.ctx.controller;
        let (part, i) = slot;
        let Some(by) = &c.parts[part].specs[i].chosen_by else {
            return Some(you);
        };
        if let Some((at, p)) = c.chooser {
            if at == index {
                return Some(p);
            }
        }
        let p = match *answer {
            Some(Choice::Player(p)) => {
                *answer = None;
                p
            }
            _ => {
                let look = self.look();
                // It can be about a target before it: "that opponent chooses target creature".
                let so_far = EffectCtx {
                    targets: c.parts[part].targets.clone(),
                    ..c.ctx.clone()
                };
                let mut all = look.players(by, &so_far);
                if all.is_empty() && self.players.iter().any(|p| p.lost) {
                    // It was up to somebody who left.
                    all = self.seats_from(you);
                    all.retain(|p| *p != you);
                }
                if all.len() > 1 {
                    all.retain(|p| {
                        let ctx = chosen_by(&c.ctx, *p);
                        let part = &c.parts[part];
                        !TargetSet::new(look, &ctx, &part.specs)
                            .open(i, &part.targets)
                            .is_empty()
                    });
                }
                match all[..] {
                    [] => return Some(you),
                    [p] => p,
                    _ => {
                        let kind = DecisionKind::Choose {
                            source: c.ctx.source,
                            topic: Topic::Player,
                            flips: vec![],
                        };
                        let options = all.into_iter().map(Choice::Player).collect();
                        self.ask(you, kind, options, Task::Cast(Box::new(c.clone())));
                        return None;
                    }
                }
            }
        };
        c.ctx = chosen_by(&c.ctx, p);
        c.chooser = Some((index, p));
        Some(p)
    }

    /// Returns false if a decision is pending, or the trigger was dropped.
    fn choose_targets(&mut self, c: &mut Casting, answer: Option<Choice>) -> bool {
        let mut answer = answer;
        let mut finished = false;
        let matters = self.targets_matter(c);
        // Find the first open slot. `Done` closes the one that was asked about.
        let mut entries = 0;
        for part in 0..c.parts.len() {
            let specs = c.parts[part].specs.clone();
            for (i, s) in specs.iter().enumerate() {
                let index = entries;
                entries += 1;
                if c.slots > index {
                    continue; // This slot is closed.
                }
                let Some(p) = self.chooser(c, (part, i), index, &mut answer) else {
                    return false;
                };
                match answer.take() {
                    Some(Choice::Target(t)) => c.parts[part].targets[i].push(t),
                    Some(_) => finished = true,
                    None => {}
                }
                let chosen = &c.parts[part].targets;
                let n = chosen[i].len() as u32;
                // "Where X is the number of black permanents that player controls."
                let most = match about_targets(&s.max) {
                    true => {
                        let targets = chosen.clone();
                        let ctx = EffectCtx {
                            targets,
                            ..c.ctx.clone()
                        };
                        self.look().value(&s.max, &ctx).max(0) as u32
                    }
                    false => number(&s.max),
                };
                // Every target of a divided amount needs at least 1.
                let max = match &s.divide {
                    Some(v) => most.min(self.look().value(v, &c.ctx).max(1) as u32),
                    None => most,
                };
                let mut options: Vec<Choice> = vec![];
                if !finished && n < max {
                    let mut open = match s.apart {
                        true => self.open_apart(c, (part, i)),
                        false => TargetSet::new(self.look(), &c.ctx, &specs).open(i, chosen),
                    };
                    if matters {
                        open.retain(|t| {
                            let mut with = c.clone();
                            with.parts[part].targets[i].push(*t);
                            self.can_go_on(&with, c.ctx.x)
                        });
                    }
                    options.extend(open.into_iter().map(Choice::Target));
                }
                let owed = self.owed_targets(c, (part, i), &options);
                // Either now or with the next target of this slot.
                let now = n + 1 >= max;
                if now && !owed.is_empty() {
                    options = owed.iter().cloned().map(Choice::Target).collect();
                }
                if !options.is_empty() {
                    let affordable = || {
                        let mut with = c.clone();
                        with.slots += 1;
                        self.can_go_on(&with, c.ctx.x)
                    };
                    if s.random {
                        let at = self.rng.below(options.len());
                        if let Choice::Target(t) = options[at] {
                            c.parts[part].targets[i].push(t);
                        }
                        c.slots += 1;
                        continue;
                    }
                    if n >= number(&s.min) && owed.is_empty() && (!matters || affordable()) {
                        options.push(Choice::Done);
                    }
                    let kind = DecisionKind::ChooseTarget {
                        source: c.ctx.source,
                        index,
                    };
                    self.ask(p, kind, options, Task::Cast(Box::new(c.clone())));
                    return false;
                }
                finished = false;
                c.slots += 1;
            }
        }
        true
    }

    /// Those of these targets of which the player has to choose one, because
    /// something says so, they have not done it yet, and no later entry can have
    /// one of them. See [`PlayerRule::MustTarget`].
    fn owed_targets(&self, c: &Casting, (part, i): (usize, usize), options: &[Choice]) -> Vec<Target> {
        if !matches!(c.kind, CastKind::Spell | CastKind::Ability { .. }) {
            return vec![];
        }
        let look = self.look();
        let rules = look.rules_of(c.ctx.controller).filter_map(|r| match &r.rule {
            PlayerRule::MustTarget(f) => Some((f, r.pov())),
            _ => None,
        });
        for (f, pov) in rules {
            let like = |t: &Target| matches!(t, Target::Object(id) if self.cache.contains_key(id) && look.matches(*id, f, pov));
            if c.parts.iter().flat_map(|p| &p.targets).flatten().any(like) {
                continue;
            }
            let places = c.parts.iter().enumerate();
            let mut later = places.flat_map(|(n, p)| p.specs.iter().enumerate().map(move |(k, s)| ((n, k), s)));
            if later.any(|(at, s)| at > (part, i) && look.legal_targets(&s.what, &c.ctx).iter().any(like)) {
                continue;
            }
            let here = options.iter().filter_map(|o| match o {
                Choice::Target(t) => Some(*t),
                _ => None,
            });
            let owed: Vec<Target> = here.filter(like).collect();
            if !owed.is_empty() {
                return owed;
            }
        }
        vec![]
    }

    /// The targets that this entry can have if no two modes have the same one.
    fn open_apart(&self, c: &Casting, at: (usize, usize)) -> Vec<Target> {
        let (mut specs, mut chosen, mut index) = (vec![], vec![], 0);
        for (part, p) in c.parts.iter().enumerate() {
            for (i, s) in p.specs.iter().enumerate().filter(|(_, s)| s.apart) {
                if (part, i) == at {
                    index = specs.len();
                }
                specs.push(s.next_to_others());
                chosen.push(p.targets[i].clone());
            }
        }
        TargetSet::new(self.look(), &c.ctx, &specs).open(index, &chosen)
    }

    /// Splits divided amounts among the chosen targets (rule 601.2d).
    fn divide(&mut self, c: &mut Casting, mut answer: Option<Choice>) -> bool {
        for part in 0..c.parts.len() {
            for i in 0..c.parts[part].specs.len() {
                let Some(v) = &c.parts[part].specs[i].divide else {
                    continue;
                };
                let total = self.look().value(v, &c.ctx).max(0) as u32;
                let less = c.parts[part].specs[i].divide_less;
                while c.parts[part].divided[i].len() < c.parts[part].targets[i].len() {
                    let p = &c.parts[part];
                    let done = p.divided[i].len();
                    let target = p.targets[i][done];
                    let after = (p.targets[i].len() - done - 1) as u32;
                    let remaining = total.saturating_sub(p.divided[i].iter().map(|d| d.1).sum());
                    let most = remaining.saturating_sub(after);
                    let share = match answer.take() {
                        Some(Choice::Number(n)) => n,
                        _ if after == 0 && !less || most <= 1 => most,
                        _ => {
                            let options = (1..=most).map(Choice::Number).collect();
                            let kind = DecisionKind::Divide { target, remaining };
                            self.ask(c.ctx.controller, kind, options, Task::Cast(Box::new(c.clone())));
                            return false;
                        }
                    };
                    c.parts[part].divided[i].push((target, share));
                }
            }
        }
        true
    }

    fn finish_cast(&mut self, mut c: Casting) {
        self.snapshot = None;
        let p = c.ctx.controller;
        if c.kind == CastKind::Spell {
            c.ctx.cast.with = c.ctx.paid.clone();
            c.ctx.cast.convoked = self.convoked(c.ctx.source);
            let face = self.objects[&c.ctx.source].face();
            let ask = |x: &Condition| self.look().condition(x, &c.ctx);
            c.ctx.cast.as_cast = self.db.card(face).as_cast.iter().map(ask).collect();
            let count = |v: &Value| self.look().value(v, &c.ctx);
            c.ctx.cast.counted_as_cast = self.db.card(face).counted_as_cast.iter().map(count).collect();
        }
        let targets: Vec<Target> = c
            .parts
            .iter()
            .flat_map(|p| p.targets.iter().flatten().copied())
            .collect();
        (c.ctx.cast.costs_x, c.ctx.cast.costs_c) = (false, false);
        let mut cycled = None;
        let called = match c.ctx.ability.as_deref() {
            Some(Ability::Activated(a)) if a.is_loyalty() => "loyalty".into(),
            Some(Ability::Activated(a)) => a.called.clone(),
            _ => String::new(),
        };
        let (id, kind) = match c.kind {
            CastKind::Spell => {
                let o = self.objects.get_mut(&c.ctx.source).unwrap();
                o.cast = c.ctx.cast.clone();
                // "If this spell was kicked, it has split second."
                self.dirty |= self.reaches || self.spells_change;
                if let (Some(Zone::Command), Some(i)) = (c.ctx.cast.from, o.commander) {
                    self.commanders[i as usize].casts += 1;
                    self.dirty = true;
                }
                self.keep_what_it_got(&c.ctx);
                if c.ctx.cast.way == PREPARED {
                    self.no_longer_prepared(c.ctx.source);
                }
                (c.ctx.source, StackKind::Spell)
            }
            CastKind::Ability { index } => {
                let loyalty = |x: &Cost| matches!(x, Cost::Loyalty(_) | Cost::LoyaltyMinusX);
                cycled = self.cycling(c.ctx.source, index);
                // "When you cycle this card": it knows the X that was paid.
                if let Some(card) = cycled.and_then(|id| self.objects.get_mut(&id)) {
                    card.cast.x = c.ctx.x;
                }
                let used = self.look().chars(c.ctx.source).and_then(|x| x.limited(index));
                if let Some(o) = self.objects.get_mut(&c.ctx.source) {
                    o.note_use(used);
                    o.loyalty_used += c.costs.iter().any(loyalty) as u32;
                }
                let mana = Activated {
                    cost: c.costs.clone(),
                    body: c.body.clone(),
                    ..Default::default()
                };
                if mana.is_mana_ability() {
                    if let Some(Ability::Activated(a)) = c.ctx.ability.clone().as_deref() {
                        let mana = self.mana_to_come(a, &c.ctx);
                        self.note_mana_ability(p, c.ctx.source, a, mana);
                    }
                    if self.watches_taps {
                        self.giving = Some((c.ctx.source, c.costs.contains(&Cost::Tap)));
                    }
                    let queue = c.body.effects.into();
                    self.agenda.push(Task::Effects { ctx: c.ctx, queue });
                    return;
                }
                (self.new_id(), StackKind::Activated)
            }
            CastKind::Trigger | CastKind::Payment => (c.item.unwrap_or_else(|| self.new_id()), StackKind::Triggered),
        };
        match (c.kind, c.ctx.ability.as_deref()) {
            (CastKind::Spell, _) => self.use_up_changes(&c.ctx, Priced::Spell),
            (CastKind::Ability { .. }, Some(Ability::Activated(a))) => {
                self.use_up_changes(&c.ctx, Priced::Ability(a));
            }
            _ => {}
        }
        self.helped.clear();
        c.ctx.item = id;
        let source = c.ctx.source;
        let helpers = c.ctx.paid.clone();
        self.stack.push(StackItem {
            id,
            controller: p,
            source,
            kind,
            condition: c.condition,
            chapter: c.chapter,
            // A fused spell has both halves, but no modes.
            modes: if c.ctx.cast.modes == 0 { vec![] } else { c.modes },
            parts: c.parts,
            printed: c.printed,
            ctx: c.ctx,
        });
        match c.kind {
            CastKind::Spell => {
                let card = self.objects[&id].face();
                self.players[p.0 as usize].has_cast.push(card);
                self.emit(Event::SpellCast {
                    player: p,
                    spell: id,
                    card,
                    targets: targets.clone(),
                });
            }
            CastKind::Ability { .. } => {
                let does = match called.as_str() {
                    "crew" => "crews",
                    "saddle" => "saddles",
                    _ => "",
                };
                self.emit(Event::AbilityActivated {
                    player: p,
                    source,
                    item: id,
                    targets: targets.clone(),
                    called,
                    taps: c.costs.contains(&Cost::Tap),
                });
                for object in helpers.into_iter().filter(|_| !does.is_empty()) {
                    let word = does.into();
                    let to = Some(source);
                    self.emit(Event::Did { object, word, to });
                }
            }
            CastKind::Trigger | CastKind::Payment => {
                self.emit(Event::AbilityTriggered {
                    player: p,
                    source,
                    item: id,
                    targets: targets.clone(),
                });
                if self.is_final_chapter(self.stack.last().unwrap()) {
                    let word = "final chapter triggers".into();
                    self.emit(Event::Did {
                        object: source,
                        word,
                        to: None,
                    });
                }
            }
        }
        let mut seen = vec![];
        for r in c.spent {
            if r.watched && (seen.contains(&r.source) || !self.still_watches(p, &r)) {
                continue;
            }
            seen.extend(r.watched.then_some(r.source));
            self.mana_was_spent(p, (id, source), kind, &r);
        }
        if let Some(card) = cycled {
            let was = self.objects[&card].card;
            self.players[p.0 as usize].has_cycled.push(was);
            self.emit(Event::Cycled { player: p, card });
        }
        if c.body.target_is_chosen {
            let players = targets.iter().filter_map(|t| t.player()).collect();
            self.choose_players(source, players);
        }
        let mut told = vec![];
        for target in targets {
            if !told.contains(&target) {
                told.push(target);
                self.emit(Event::BecameTarget {
                    target,
                    item: id,
                    by: p,
                });
            }
        }
    }

    // ---- Resolving ----

    pub(crate) fn resolve_top(&mut self) {
        let Some(mut item) = self.stack.last().cloned() else {
            return;
        };
        let id = item.id;
        self.piled = false;
        self.reword_spell(&mut item);
        // Rule 608.2a, 608.2b: recheck the "if" and the targets.
        let mut stopped = item
            .condition
            .as_ref()
            .is_some_and(|c| !self.look().condition(c, &item.ctx));
        let had = item.targets().count();
        for part in &mut item.parts {
            let look = self.look();
            let ctx = EffectCtx {
                targets: part.targets.clone(),
                ..item.ctx.clone()
            };
            for (spec, list) in part.specs.iter().zip(&mut part.targets) {
                let now = match &spec.what {
                    // Only what is always asked for is asked again.
                    TargetKind::PlayerWho(w) if w.at_first => &TargetKind::Player(Who::Any),
                    what => what,
                };
                list.retain(|t| look.is_legal_target(now, *t, &ctx));
                let objects = || Vec::from_iter(list.iter().filter_map(|t| t.object()));
                if spec.limit.as_ref().is_some_and(|l| !look.within(l, &objects(), &ctx)) {
                    list.clear();
                }
            }
        }
        let needed = |p: &Part| !p.specs.iter().any(|s| s.resolves_without);
        let homeless = had > 0 && item.targets().count() == 0 && item.parts.iter().all(needed);
        if homeless && !stopped && item.is_spell() && (self.stop_bestowing(id) || self.stop_mutating(id)) {
            // It goes on as a creature spell (rules 608.3b, 702.103e, 702.140b).
            item.parts.clear();
        } else {
            stopped |= homeless;
        }
        if stopped {
            self.off_stack(id);
            let source = item.ability_of();
            self.events.push(Event::DidNotResolve { item: id, source });
            if item.is_spell() {
                self.leave_stack(id);
            }
            return;
        }
        self.life_before = self.players.iter().map(|p| p.life).collect();
        self.events.push(Event::Resolved { item: id });
        if item.is_spell() {
            let card = self.objects[&id].face();
            self.players[item.controller.0 as usize].resolved.push(card);
        }
        if let Some(with) = self.mutates(&item) {
            return self.ask_how_to_merge(item.controller, id, with);
        }
        let permanent = item.is_spell() && self.db.card(self.objects[&id].face()).is_permanent();
        if permanent {
            let mut arrival = Arrival {
                attach: item.targets().next(),
                chosen: item.ctx.chosen.clone(),
                ..Arrival::new(id, item.controller)
            };
            // An Aura that can't be attached to its target (rule 608.3c).
            let host = arrival.attach.and_then(Target::object);
            if host.is_some_and(|h| self.db.card(self.objects[&id].face()).is_aura() && self.look().repels(h, id)) {
                match self.stop_bestowing(id) {
                    true => arrival.attach = None,
                    false => (arrival.instead, arrival.asked) = (Some(Zone::Graveyard), Asked::Everything),
                }
            }
            return self.enter(Entering {
                all: vec![arrival],
                then: Then::Nothing,
            });
        }
        if item.is_spell() {
            // The card stays on the stack until everything is done (rule 608.2n).
            self.agenda.push(Task::FinishSpell(id));
            let chars = self.look().shared_chars(id);
            let all = chars.iter().flat_map(|c| {
                c.abilities
                    .iter()
                    .enumerate()
                    .map(|(i, a)| (c.given_by(i, &self.floating), a))
            });
            for (exiler, a) in all {
                if let Ability::AsResolves(effects) = &**a {
                    self.agenda.push(Task::Effects {
                        ctx: EffectCtx {
                            exiler,
                            ..item.ctx.clone()
                        },
                        queue: effects.clone().into(),
                    });
                }
            }
        } else {
            self.off_stack(id);
            if self.watches_states {
                self.resolving = item.ctx.ability.clone().map(|a| (item.source, a));
            }
        }
        if self.is_final_chapter(&item) {
            let word = "final chapter resolves".into();
            self.agenda.push(Task::Effects {
                ctx: item.ctx.clone(),
                queue: [Effect::Does {
                    what: Sel::This,
                    who: None,
                    word,
                    amount: None,
                    to: None,
                }]
                .into(),
            });
        }
        for part in item.parts.into_iter().rev() {
            let mut ctx = item.ctx.clone();
            if !part.specs.is_empty() {
                ctx.targets = part.targets;
                ctx.divided = part.divided;
            }
            self.agenda.push(Task::Effects {
                ctx,
                queue: part.effects.into(),
            });
        }
    }

    /// Whether this is the chapter ability with the greatest number that a
    /// Saga has (rule 714.2d). "II, III" are two of them.
    fn is_final_chapter(&self, item: &StackItem) -> bool {
        let last = self.look().shared_chars(item.source).and_then(|c| c.last_chapter());
        item.chapter && last.is_some_and(|n| item.ctx.amount == n as i32)
    }

    pub(crate) fn finish_spell(&mut self, id: ObjectId) {
        let Some(item) = self.off_stack(id) else { return };
        let o = &self.objects[&id];
        let (owner, side, token) = (o.owner, o.side, o.token);
        let layout = self.db.card(o.card.front()).layout;
        if o.cast.times_paid("buyback") > 0 {
            self.move_objects(vec![Move::new(id, Zone::Hand)]);
        } else if side == 1 && layout == Layout::Adventure && !token {
            // Whoever cast it can cast it from there as the permanent later (rule 716.3d).
            if let Some(object) = self.move_objects(vec![Move::new(id, Zone::Exile)])[0] {
                self.permissions.push(Permission {
                    side: Some(0),
                    only_cast: true,
                    spell: None,
                    ..Permission::new(object, item.controller, object, self.turn)
                });
            }
        } else if side == 1 && layout == Layout::Omen {
            self.move_objects(vec![Move::new(id, Zone::Library)]);
            self.shuffle(owner);
        } else {
            let haunts = self.look().chars(id).is_some_and(|c| c.has_named("haunt"));
            self.leave_stack(id);
            let new = self.lki.get(&id).and_then(|l| l.became).filter(|_| haunts);
            if let Some(object) = new.filter(|new| self.objects.get(new).is_some_and(|o| o.zone == Zone::Graveyard)) {
                let word = "is put into the graveyard as it resolves".to_string();
                self.emit(Event::Did { object, word, to: None });
            }
        }
    }

    /// Where spells go that do nothing any more.
    pub(crate) fn leave_stack(&mut self, id: ObjectId) {
        self.move_objects(vec![Move::new(id, Zone::Graveyard)]);
    }
}
