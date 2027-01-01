//! What a spell would do if it resolved now.

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::types::*;

impl Look<'_> {
    /// Whether these spells would destroy something that matches, without
    /// anybody having to choose something and without luck.
    pub(crate) fn would_destroy(&self, spells: &Sel, what: &Filter, ctx: &EffectCtx) -> bool {
        let hit = |id: ObjectId| {
            let c = self.map.get(&id);
            c.is_some_and(|c| !c.has(&Keyword::Indestructible)) && self.matches(id, what, ctx.pov())
        };
        let spells = self.objects(spells, ctx);
        let items = self.g.stack.iter().filter(|i| spells.contains(&i.id));
        let mut parts = items.flat_map(|i| i.parts.iter().map(move |p| (i, p)));
        parts.any(|(item, part)| {
            let ctx = EffectCtx {
                targets: part.targets.clone(),
                ..item.ctx.clone()
            };
            self.destroys(&part.effects, &ctx, &hit)
        })
    }

    fn destroys(&self, effects: &[Effect], ctx: &EffectCtx, hit: &dyn Fn(ObjectId) -> bool) -> bool {
        let mut ctx = ctx.clone();
        effects.iter().any(|e| match e {
            Effect::Destroy(s) => self.objects(s, &ctx).into_iter().any(hit),
            // "Destroy all creatures. They can't be regenerated."
            Effect::Pick(how) if how.all => {
                let all = self.live(&how.from, &ctx).into_iter();
                let all = all.filter(|id| self.matches(*id, &how.what, ctx.pov()));
                ctx.picked = all.map(Target::Object).collect();
                false
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => self.destroys(
                if self.condition(condition, &ctx) {
                    then
                } else {
                    otherwise
                },
                &ctx,
                hit,
            ),
            Effect::Repeat { times, effects } => self.value(times, &ctx) > 0 && self.destroys(effects, &ctx, hit),
            Effect::ForEach { of, effects, .. } => {
                let mut each = self.select(of, &ctx).into_iter();
                each.any(|t| {
                    let ctx = EffectCtx {
                        that: t.object().or(ctx.that),
                        that_player: t.player().or(ctx.that_player),
                        ..ctx.clone()
                    };
                    self.destroys(effects, &ctx, hit)
                })
            }
            _ => false,
        })
    }
}
