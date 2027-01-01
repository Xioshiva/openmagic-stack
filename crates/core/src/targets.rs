//! Which targets can be chosen together (rule 601.2c): "another target", "two
//! target creatures that share a creature type", "target creature that player
//! controls".

use crate::card::*;
use crate::cast::chosen_by;
use crate::chars::{Look, Pov};
use crate::effects::EffectCtx;
use crate::game::{StackItem, StackKind};
use crate::types::*;
use std::borrow::Cow;

pub(crate) struct TargetSet<'a> {
    look: Look<'a>,
    ctx: &'a EffectCtx,
    specs: &'a [TargetSpec],
    /// Legal targets for each, as long as they don't depend on earlier ones.
    lists: Vec<Vec<Target>>,
}

impl<'a> TargetSet<'a> {
    pub fn new(look: Look<'a>, ctx: &'a EffectCtx, specs: &'a [TargetSpec]) -> Self {
        let list = |s: &TargetSpec| match s.depends() {
            true => vec![],
            false => look.for_chooser(s, ctx),
        };
        TargetSet {
            look,
            ctx,
            specs,
            lists: specs.iter().map(list).collect(),
        }
    }

    /// The targets that can be added to entry `i` now, so that enough are left
    /// for everything that comes after.
    pub fn open(&self, i: usize, chosen: &[Vec<Target>]) -> Vec<Target> {
        let mut open = self.legal(i, chosen).into_owned();
        open.retain(|t| {
            let mut trial = chosen.to_vec();
            self.goes(i, *t, chosen) && {
                trial[i].push(*t);
                self.fits((i, 0), &mut trial)
            }
        });
        open
    }

    pub fn possible(&self) -> bool {
        self.fits((0, 0), &mut vec![vec![]; self.specs.len()])
    }

    pub fn legal(&self, i: usize, chosen: &[Vec<Target>]) -> Cow<'_, [Target]> {
        if !self.specs[i].depends() {
            return Cow::Borrowed(&self.lists[i]);
        }
        let ctx = EffectCtx {
            targets: chosen.to_vec(),
            ..self.ctx.clone()
        };
        Cow::Owned(self.look.for_chooser(&self.specs[i], &ctx))
    }

    /// Whether it is no legal target only because of the earlier ones.
    pub fn is_left_out(&self, i: usize, t: Target, chosen: &[Vec<Target>]) -> bool {
        self.specs[i].depends() && !self.legal(i, chosen).contains(&t)
    }

    /// Whether it can be chosen for entry `i` next to what was chosen already.
    pub fn goes(&self, i: usize, t: Target, chosen: &[Vec<Target>]) -> bool {
        let spec = &self.specs[i];
        if chosen[i].contains(&t) || (spec.another && chosen[..i].iter().flatten().any(|x| *x == t)) {
            return false;
        }
        let Some(limit) = &spec.limit else { return true };
        let all = chosen[i].iter().chain([&t]).filter_map(|t| t.object());
        self.look.within(limit, &Vec::from_iter(all), self.ctx)
    }

    /// Whether entries `from..` can still reach their minimum. The order inside
    /// an entry does not matter, so `from` only looks at its list from `next` on.
    fn fits(&self, (from, next): (usize, usize), chosen: &mut Vec<Vec<Target>>) -> bool {
        let specs = self.specs;
        let missing = |i: usize| (number(&specs[i].min) as usize).saturating_sub(chosen[i].len());
        let Some(i) = (from..specs.len()).find(|&i| missing(i) > 0) else {
            return true;
        };
        let need = missing(i);
        let skip = if i == from { next } else { 0 };
        let list = self.legal(i, chosen);
        let free: Vec<usize> = (skip..list.len()).filter(|k| self.goes(i, list[*k], chosen)).collect();
        if free.len() < need {
            return false;
        }
        if specs[i].limit.is_none() && !specs[i + 1..].iter().any(|s| s.another || s.depends()) {
            // Nothing cares which ones it takes.
            return self.fits((i + 1, 0), chosen);
        }
        free[..=free.len() - need].iter().any(|k| {
            chosen[i].push(list[*k]);
            let ok = self.fits((i, k + 1), chosen);
            chosen[i].pop();
            ok
        })
    }
}

/// A number in the targets of something on its way to the stack.
pub(crate) fn number(v: &Value) -> u32 {
    match v {
        Value::N(n) => (*n).max(0) as u32,
        _ => 1,
    }
}

impl TargetSpec {
    /// The same in one list with the targets of other modes.
    pub(crate) fn next_to_others(&self) -> TargetSpec {
        TargetSpec {
            another: true,
            ..self.clone()
        }
    }

    /// Whether what it can be depends on targets that are chosen before it.
    pub(crate) fn depends(&self) -> bool {
        fn kind(k: &TargetKind) -> bool {
            match k {
                TargetKind::Permanent(f) | TargetKind::Spell(f) | TargetKind::Ability(f) => f.about(&aimed),
                TargetKind::CardIn { filter, .. } => filter.about(&aimed),
                TargetKind::AnyOf(all) => all.iter().any(kind),
                TargetKind::PlayerWho(w) => w.one_of.about(&aimed),
                TargetKind::AnyTarget | TargetKind::Player(_) => false,
            }
        }
        fn aimed(s: &Sel) -> bool {
            matches!(s, Sel::Target(_))
        }
        kind(&self.what) || self.at_first.as_ref().is_some_and(|f| f.about(&aimed))
    }
}

impl Look<'_> {
    /// Legal targets. As long as nobody knows which opponent chooses one, it is
    /// what any of them could choose.
    fn for_chooser(&self, s: &TargetSpec, ctx: &EffectCtx) -> Vec<Target> {
        let known = ctx.chosen.as_ref().is_some_and(|c| !c.players.is_empty());
        let mut all: Vec<Target> = vec![];
        let mut open = match &s.chosen_by {
            Some(by) if !known => {
                let mut who = self.players(by, ctx);
                if who.is_empty() {
                    who = self.g.players.iter().map(|p| p.id).collect(); // "That opponent", of a target not chosen yet.
                }
                for p in who {
                    let new = self.legal_targets(&s.what, &chosen_by(ctx, p));
                    all.extend(new.into_iter().filter(|t| !all.contains(t)).collect::<Vec<_>>());
                }
                all
            }
            _ => self.legal_targets(&s.what, ctx),
        };
        if let Some(f) = &s.at_first {
            open.retain(|t| t.object().is_some_and(|id| self.matches(id, f, ctx.pov())));
        }
        open
    }

    /// A spell or ability that is or was on the stack.
    pub(crate) fn on_stack(&self, id: ObjectId) -> Option<&StackItem> {
        self.g.stack.iter().chain(&self.g.past).find(|i| i.id == id)
    }

    pub(crate) fn is_spell(&self, id: ObjectId) -> bool {
        self.on_stack(id).is_some_and(StackItem::is_spell)
    }

    /// Whether a filter describes a spell or ability. What is not about the
    /// ability itself is about its source: "an ability from an artifact source".
    pub(crate) fn is_like(&self, i: &StackItem, f: &Filter, pov: Pov) -> bool {
        match f {
            Filter::All(v) => v.iter().all(|f| self.is_like(i, f, pov)),
            Filter::AnyOf(v) => v.iter().any(|f| self.is_like(i, f, pov)),
            Filter::Not(f) => !self.is_like(i, f, pov),
            Filter::ActivatedAbility => i.kind == StackKind::Activated,
            Filter::TriggeredAbility => i.kind == StackKind::Triggered,
            Filter::AbilityCalled(name) => i.ctx.ability.as_ref().is_some_and(|a| a.is_called(name)),
            Filter::Controller(w) if !i.is_spell() => w.is(i.controller, pov.you),
            Filter::SingleTarget => i.targets().count() == 1,
            Filter::WithTargets => i.targets().next().is_some(),
            Filter::Targets(kind) => i.targets().any(|t| self.is_kind(kind, t, pov)),
            Filter::TargetsOnly(kind) => {
                let mut all = i.targets();
                let first = all.next();
                first.is_some_and(|t| all.all(|x| x == t) && self.is_kind(kind, t, pov))
            }
            _ => self.matches(i.source, f, pov),
        }
    }

    pub(crate) fn everything(&self) -> Vec<Target> {
        let players = self.g.players.iter().map(|p| Target::Player(p.id));
        players
            .chain(self.g.objects.keys().copied().map(Target::Object))
            .collect()
    }

    /// What kind of thing it is, whether or not it can be targeted.
    pub(crate) fn is_kind(&self, kind: &TargetKind, t: Target, pov: Pov) -> bool {
        match (kind, t) {
            (TargetKind::AnyTarget, Target::Player(_)) => true,
            (TargetKind::AnyTarget, Target::Object(o)) => self.chars(o).is_some_and(|c| c.can_be_dealt_damage()),
            (TargetKind::Player(w), Target::Player(p)) => w.is(p, pov.you),
            (TargetKind::PlayerWho(_), Target::Player(_)) => true,
            (TargetKind::Permanent(f), Target::Object(o)) => {
                self.object(o).is_some_and(|x| x.zone == Zone::Battlefield) && self.matches(o, f, pov)
            }
            (TargetKind::Spell(f), Target::Object(o)) => self.is_spell(o) && self.matches(o, f, pov),
            (TargetKind::Ability(f), Target::Object(o)) => self
                .on_stack(o)
                .is_some_and(|i| !i.is_spell() && self.is_like(i, f, pov)),
            (TargetKind::CardIn { zone, filter }, Target::Object(o)) => {
                self.object(o).is_some_and(|x| x.zone == *zone) && self.matches(o, filter, pov)
            }
            (TargetKind::AnyOf(all), t) => all.iter().any(|k| self.is_kind(k, t, pov)),
            _ => false,
        }
    }

    /// Whether everything that it targets could be this one instead.
    pub(crate) fn could_aim_at(&self, i: &StackItem, t: Target) -> bool {
        i.targets().next().is_some()
            && i.parts.iter().all(|part| {
                let aimed: Vec<Vec<Target>> = part.targets.iter().map(|slot| vec![t; slot.len()]).collect();
                let ctx = EffectCtx {
                    targets: aimed.clone(),
                    ..i.ctx.clone()
                };
                let others = |spec: &TargetSpec| spec.another && aimed.iter().map(Vec::len).sum::<usize>() > 1;
                part.specs.iter().zip(&aimed).all(|(spec, slot)| {
                    slot.is_empty()
                        || slot.len() == 1 && !others(spec) && self.is_legal_target(&spec.what, t, &ctx) && {
                            let limit = spec.limit.as_ref();
                            limit.is_none_or(|l| self.within(l, &Vec::from_iter(t.object()), &ctx))
                        }
                })
            })
    }
}

/// Whether a selector like this is part of it.
impl Filter {
    pub(crate) fn about(&self, like: &dyn Fn(&Sel) -> bool) -> bool {
        match self {
            Filter::All(v) | Filter::AnyOf(v) => v.iter().any(|f| f.about(like)),
            Filter::Not(f) | Filter::HasAttached(f) | Filter::AttackingA(f) | Filter::Under { what: f, .. } => {
                f.about(like)
            }
            Filter::ControlledBy(s) | Filter::OwnedBy(s) => s.about(like),
            Filter::Blocks(s) | Filter::BlockedBy(s) | Filter::BandedWith(s) => s.about(like),
            Filter::AttackingPlayer(s) | Filter::AttackingNear(s) | Filter::ProtectedBy(s) => s.about(like),
            Filter::AttachedTo(s) | Filter::Is(s) => s.about(like),
            Filter::CouldEnchant(s) | Filter::EnchantableBy(s) => s.about(like),
            Filter::Shares { with, .. } => with.about(like),
            Filter::PowerAtLeast(v)
            | Filter::PowerAtMost(v)
            | Filter::ToughnessAtMost(v)
            | Filter::ManaValueAtLeast(v)
            | Filter::ManaValueAtMost(v) => v.about(like),
            Filter::Where(is) => is.about(like),
            Filter::ThisTurn(t) => t.about(like),
            _ => false,
        }
    }
}

impl Trigger {
    fn about(&self, like: &dyn Fn(&Sel) -> bool) -> bool {
        match self {
            Trigger::AnyOf(all) => all.iter().any(|t| t.about(like)),
            Trigger::Attacks(f) | Trigger::Blocks(f) | Trigger::BecomesTapped(f) => f.about(like),
            Trigger::BlocksOne { who, what } => who.about(like) || what.about(like),
            Trigger::BlockedBy { who, by } => who.about(like) || by.about(like),
            Trigger::DealsDamage { source, .. } => source.about(like),
            _ => false,
        }
    }
}

impl Condition {
    pub(crate) fn about(&self, like: &dyn Fn(&Sel) -> bool) -> bool {
        match self {
            Condition::All(v) | Condition::AnyOf(v) => v.iter().any(|c| c.about(like)),
            Condition::Not(c) => c.about(like),
            Condition::AtLeast(a, b) => a.about(like) || b.about(like),
            Condition::Matches(s, f) => s.about(like) || f.about(like),
            _ => false,
        }
    }
}

impl TargetKind {
    fn about(&self, like: &dyn Fn(&Sel) -> bool) -> bool {
        match self {
            TargetKind::Permanent(f) | TargetKind::Spell(f) | TargetKind::Ability(f) => f.about(like),
            TargetKind::CardIn { filter, .. } => filter.about(like),
            TargetKind::PlayerWho(w) => w.one_of.about(like),
            TargetKind::AnyOf(all) => all.iter().any(|k| k.about(like)),
            TargetKind::AnyTarget | TargetKind::Player(_) => false,
        }
    }
}

impl Sel {
    pub(crate) fn about(&self, like: &dyn Fn(&Sel) -> bool) -> bool {
        like(self)
            || match self {
                Sel::Each(f) => f.about(like),
                Sel::OnStack(kind) => kind.about(like),
                Sel::CardsIn { who, filter, .. } => who.about(like) || filter.about(like),
                Sel::Among { those, what } => those.about(like) || what.about(like),
                Sel::TopCards { who, count } | Sel::BottomCards { who, count } => who.about(like) || count.about(like),
                Sel::TopOfGraveyard { who, count, what, .. } => {
                    who.about(like) || count.about(like) || what.about(like)
                }
                Sel::ControllerOf(s)
                | Sel::OwnerOf(s)
                | Sel::PartnerOf(s)
                | Sel::Defending(s)
                | Sel::Now(s)
                | Sel::SplicedOnto(s)
                | Sel::AttackedBy(s)
                | Sel::HurtBy(s)
                | Sel::StartingWith(s)
                | Sel::LeftOf(s)
                | Sel::RightOf(s)
                | Sel::TargetsOf(s) => s.about(like),
                Sel::Except(a, b) => a.about(like) || b.about(like),
                Sel::Together(all) => all.iter().any(|s| s.about(like)),
                Sel::PlayersWho(s, _) => s.about(like),
                _ => false,
            }
    }
}

impl Value {
    pub(crate) fn about(&self, like: &dyn Fn(&Sel) -> bool) -> bool {
        match self {
            Value::Count(f) => f.about(like),
            Value::CountSel(s)
            | Value::DoneTo(s)
            | Value::ExcessOn(s)
            | Value::PowerOf(s)
            | Value::ToughnessOf(s)
            | Value::BasePowerOf(s)
            | Value::BaseToughnessOf(s)
            | Value::ManaValueOf(s)
            | Value::ManaSymbols { of: s, .. }
            | Value::GenericOf(s)
            | Value::TimesMutated(s)
            | Value::StationPowerOf(s)
            | Value::ToxicOf(s)
            | Value::TypesNotedFor(s)
            | Value::KeywordOf { of: s, .. }
            | Value::LifeOf(s)
            | Value::HandSizeOf(s)
            | Value::PoisonOf(s)
            | Value::ManaSpentOn(s)
            | Value::ColorsSpentOn(s)
            | Value::XOf(s)
            | Value::Party(s)
            | Value::VotesFor(s)
            | Value::CommandZoneCasts(s)
            | Value::CountersOn { on: s, .. }
            | Value::HappenedTo { who: s, .. }
            | Value::Kinds { of: s, .. }
            | Value::Greatest { of: s, .. }
            | Value::Alike { of: s, .. } => s.about(like),
            Value::Plus(v) | Value::Times(v) => v.iter().any(|v| v.about(like)),
            Value::Half { of, .. } | Value::PowerOfTwo(of) => of.about(like),
            Value::Share { of, parts, .. } => of.about(like) || parts.about(like),
            Value::AddedUp(s) | Value::UnspentMana(s) | Value::UnspentManaOf { who: s, .. } => s.about(like),
            Value::Highest { among, value } | Value::Lowest { among, value } => among.about(like) || value.about(like),
            Value::If {
                condition,
                then,
                otherwise,
            } => condition.about(like) || then.about(like) || otherwise.about(like),
            Value::Happened(t) => t.about(like),
            Value::Stickers(v) => v.on.about(like),
            _ => false,
        }
    }
}
