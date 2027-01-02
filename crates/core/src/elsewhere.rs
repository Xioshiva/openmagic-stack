//! What effects change about cards and spells outside the battlefield: "each
//! instant and sorcery card in your graveyard has flashback", "spells you cast
//! have cascade". Permanents are in `layers.rs`.

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::keywords::NamedKeyword;
use crate::layers::{is_defining, layer_of, numbers, subtypes_last, Layer, LAYERS};
use crate::mana::ManaCost;
use crate::types::*;
use crate::ways::CastWay;
use std::borrow::Cow;
use std::sync::Arc;

/// A card that is looked at as the spell that somebody could cast it as (rule 601.3e).
#[derive(Clone, Copy)]
pub(crate) struct Guise<'a> {
    pub id: ObjectId,
    pub you: PlayerId,
    pub chars: &'a Characteristics,
    /// What X adds to the mana value.
    pub more: u32,
    /// It would be cast face down.
    pub hidden: bool,
}

/// How the objects are looked at whose characteristics are worked out.
#[derive(Clone, Copy)]
enum Seen {
    AsItIs,
    /// The only one of them, as if this player cast it.
    AsSpell(PlayerId),
    /// The only one of them, as if it only had one of its other faces.
    WithFace(PlayerId),
}

/// An effect on objects outside the battlefield.
struct Change<'a> {
    gives: Cow<'a, [Modification]>,
    to: To<'a>,
    pov: Pov<'static>,
    giver: Giver,
    time: u64,
}

enum To<'a> {
    These(&'a [ObjectId]),
    /// What a sticker is on.
    Stuck(ObjectId),
    /// Whatever matches in one of these zones.
    Zones(&'a [Zone], &'a Filter),
    /// Spells of this player as they are cast.
    Casting(PlayerId, &'a Filter),
}

impl To<'_> {
    fn spells(&self) -> bool {
        match self {
            To::These(_) => false,
            // The card keeps it as it is cast (rule 123.5).
            To::Stuck(_) => true,
            To::Zones(zones, _) => zones.contains(&Zone::Stack),
            To::Casting(..) => true,
        }
    }
}

impl Look<'_> {
    pub(crate) fn as_spell(&self, id: ObjectId) -> Option<Guise<'_>> {
        self.guise.filter(|g| g.id == id)
    }

    /// Whether this is the first spell like that of its controller this turn.
    /// How many spells were cast this turn up to this one.
    pub(crate) fn cast_as_number(&self, id: ObjectId) -> Option<u32> {
        let t = Trigger::CastsSpell {
            who: Who::Any,
            what: Filter::Any,
            targets: None,
            copies: false,
        };
        let you = self.controller(id)?;
        let at = self.happened(&t, Pov::new(you, id)).position(|a| a.that == Some(id));
        at.map(|n| n as u32 + 1)
    }

    pub(crate) fn first_each_turn(&self, id: ObjectId, f: &Filter) -> bool {
        let Some(you) = self.controller(id) else { return false };
        let t = Trigger::CastsSpell {
            who: Who::You,
            what: f.clone(),
            targets: None,
            copies: false,
        };
        let first = self.happened(&t, Pov::new(you, id)).next();
        first.is_none_or(|a| a.that == Some(id))
    }
}

impl Game {
    fn changes_elsewhere(&self) -> Vec<Change<'_>> {
        let look = self.look();
        let mut out = vec![];
        for (id, c) in self.acting().filter(|_| self.acts_on_elsewhere()) {
            let Some(o) = self.objects.get(&id) else { continue };
            for a in &c.abilities {
                let Ability::Static(s) = &**a else { continue };
                let pov = Pov::new(c.controller, id);
                let there = |c: &Condition| look.simple_condition(c, pov);
                if !s.zones.is_empty() && s.condition.as_ref().is_none_or(there) {
                    out.push(Change {
                        gives: Cow::Borrowed(&s.gives[..]),
                        to: To::Zones(&s.zones, &s.affects),
                        pov,
                        giver: Giver::Object(id),
                        time: o.timestamp,
                    });
                }
            }
        }
        for f in &self.floating {
            let elsewhere = |id: &ObjectId| self.objects.get(id).is_some_and(|o| o.zone != Zone::Battlefield);
            if f.objects.iter().any(elsewhere) {
                out.push(Change {
                    gives: Cow::Borrowed(&f.gives[..]),
                    to: To::These(&f.objects),
                    pov: Pov::new(f.controller, f.source),
                    giver: Giver::Effect(f.timestamp),
                    time: f.timestamp,
                });
            }
        }
        for r in &self.rules {
            if let PlayerRule::SpellsGain { what, gives, .. } = &r.rule {
                out.push(Change {
                    gives: Cow::Borrowed(&gives[..]),
                    to: To::Casting(r.player, what),
                    pov: r.pov(),
                    giver: Giver::Object(r.source),
                    time: u64::MAX,
                });
            }
        }
        for o in self.stickers_elsewhere() {
            out.extend(o.stickers.iter().map(|s| Change {
                gives: Cow::Owned(self.sticker_effect(o.owner, s)),
                to: To::Stuck(o.id),
                pov: Pov::new(o.controller, o.id),
                giver: Giver::Object(o.id),
                time: s.time,
            }));
        }
        // The colour that was chosen for a commander (rule 607.2p).
        for c in &self.commanders {
            let o = self.objects.get(&c.object).filter(|o| o.face_down.is_none());
            let (Some(o), Some(color)) = (o, c.color) else { continue };
            out.push(Change {
                gives: Cow::Owned(vec![Modification::SetColors(vec![color])]),
                to: To::Stuck(o.id),
                pov: Pov::new(o.controller, o.id),
                giver: Giver::Object(o.id),
                time: o.timestamp,
            });
        }
        out.sort_by_key(|c| c.time);
        out
    }

    /// Whether this spell is still being cast (rule 601.2).
    fn being_cast(&self, id: ObjectId) -> bool {
        self.objects.get(&id).is_some_and(|o| o.zone == Zone::Stack) && !self.stack.iter().any(|i| i.id == id)
    }

    /// Works out everything outside the battlefield that is not as printed.
    /// Also whether something changes what spells are.
    pub(crate) fn work_out_elsewhere(&self) -> (CharMap, bool) {
        let changes = self.changes_elsewhere();
        let spells = changes.iter().any(|c| c.to.spells());
        let mut out = CharMap::new();
        if !changes.is_empty() || self.defines {
            let there = self.objects.values().filter(|o| o.zone != Zone::Battlefield);
            let there: Vec<ObjectId> = there.map(|o| o.id).collect();
            self.change_elsewhere(&changes, &mut out, &there, Seen::AsItIs);
        }
        (out, spells)
    }

    /// What this card would be as a spell of `p`.
    pub(crate) fn spell_chars(&self, p: PlayerId, id: ObjectId, card: CardId) -> Arc<Characteristics> {
        self.spell_chars_with(p, id, card, &[])
    }

    /// The same if what lets `p` cast it gives the spell something.
    pub(crate) fn spell_chars_with(
        &self,
        p: PlayerId,
        id: ObjectId,
        card: CardId,
        gives: &[Modification],
    ) -> Arc<Characteristics> {
        let mut base = self.db.base(card).clone();
        if !self.spells_change && gives.is_empty() {
            return base;
        }
        Arc::make_mut(&mut base).controller = p;
        let mut out = CharMap::from([(id, base)]);
        let mut changes = self.changes_elsewhere();
        changes.retain(|c| c.to.spells());
        let this = [id];
        changes.push(Change {
            gives: Cow::Borrowed(gives),
            to: To::These(&this),
            pov: Pov::new(p, id),
            giver: Giver::Object(id),
            time: u64::MAX,
        });
        self.change_elsewhere(&changes, &mut out, &[id], Seen::AsSpell(p));
        out.remove(&id).unwrap()
    }

    /// What this card would be where it is if it only had this face: "each sorcery
    /// card in your graveyard has flashback" is also for an adventure (rule 716.3a).
    pub(crate) fn card_chars(&self, p: PlayerId, id: ObjectId, card: CardId) -> Arc<Characteristics> {
        let mut base = self.db.base(card).clone();
        Arc::make_mut(&mut base).controller = p;
        let mut out = CharMap::from([(id, base)]);
        self.change_elsewhere(&self.changes_elsewhere(), &mut out, &[id], Seen::WithFace(p));
        out.remove(&id).unwrap()
    }

    /// Applies the changes to `objects`.
    fn change_elsewhere(&self, changes: &[Change], out: &mut CharMap, objects: &[ObjectId], seen: Seen) {
        fn look<'a>(g: &'a Game, out: &'a CharMap, spell: Option<(ObjectId, PlayerId)>) -> Look<'a> {
            let guise = |(id, you)| Guise {
                id,
                you,
                chars: &out[&id],
                more: 0,
                hidden: false,
            };
            Look {
                beside: if spell.is_some() { &g.defined } else { out },
                guise: spell.map(guise),
                ..g.look()
            }
        }
        let as_spell = matches!(seen, Seen::AsSpell(_));
        let spell = match seen {
            Seen::AsItIs => None,
            Seen::AsSpell(p) | Seen::WithFace(p) => Some((objects[0], p)),
        };
        // An effect that began in an earlier layer keeps its objects (rule 613.6).
        let mut begun: Vec<Option<Vec<ObjectId>>> = changes.iter().map(|_| None).collect();
        for layer in LAYERS {
            if layer == Layer::PtDefine && self.defines {
                objects.iter().for_each(|id| self.define_power(*id, out));
            }
            for (c, begun) in changes.iter().zip(&mut begun) {
                let here = c.gives.iter().filter(|g| layer_of(g) == layer);
                if here.clone().next().is_none() {
                    continue;
                }
                let now = look(self, out, spell);
                let zone = |id: &ObjectId| match as_spell {
                    true => Zone::Stack,
                    false => self.objects[id].zone,
                };
                let fits = |id: &&ObjectId| match &c.to {
                    To::These(all) => all.contains(id),
                    // Not an instant or sorcery (rule 123.8).
                    To::Stuck(o) => o == *id && (layer != Layer::PtSet || now.has_size(**id)),
                    To::Zones(zones, f) => zones.contains(&zone(id)) && now.matches(**id, f, c.pov),
                    To::Casting(p, f) => {
                        let cast = as_spell || self.being_cast(**id);
                        cast && now.controller(**id) == Some(*p) && now.matches(**id, f, c.pov)
                    }
                };
                let ids = begun.get_or_insert_with(|| objects.iter().filter(fits).copied().collect());
                let gives: Vec<_> = here.flat_map(|g| now.settled_choice(g, c.pov)).collect();
                for g in subtypes_last(gives.iter().map(|g| &**g)) {
                    let now = look(self, out, spell);
                    let each = |id: &ObjectId| numbers(g).map(|v| v.map(|v| now.value_for(v, c.pov, *id)));
                    let pts: Vec<_> = ids.iter().map(each).collect();
                    for (id, pt) in ids.iter().zip(pts) {
                        let base = || self.db.base_of(&self.objects[id]).clone();
                        let chars = Arc::make_mut(out.entry(*id).or_insert_with(base));
                        let had = chars.abilities.len();
                        chars.modify(g, c.pov.you, pt);
                        match g {
                            Modification::AddAbility(_) => chars.given.push((had, c.giver)),
                            Modification::AddKeyword(_) => {
                                let new = chars.abilities.split_off(had);
                                let mana = self.db.card(self.objects[id].face()).cost.as_ref();
                                chars
                                    .abilities
                                    .extend(new.iter().filter_map(|a| with_own_cost(a, mana)));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    /// Cards that define their own power and toughness do so in every zone (rule 604.3).
    fn define_power(&self, id: ObjectId, out: &mut CharMap) {
        let o = &self.objects[&id];
        let base = self.db.base_of(o);
        // It may have lost them (rule 613.1f).
        let now = out.get(&id).map(|c| c.abilities.clone());
        let still = |a: &&Arc<Ability>| now.as_ref().is_none_or(|all| all.iter().any(|b| Arc::ptr_eq(a, b)));
        for a in base.abilities.iter().filter(still) {
            let Ability::Static(s) = &**a else { continue };
            for g in s.gives.iter().filter(|_| is_defining(s)) {
                if let Modification::DefinePt(p, t) = g {
                    let look = Look {
                        beside: out,
                        ..self.look()
                    };
                    let pov = Pov::new(o.controller, o.id);
                    let read = |v: &Option<Value>| v.as_ref().map(|v| look.simple_value(v, pov));
                    let (p, t) = (read(p), read(t));
                    let c = Arc::make_mut(out.entry(o.id).or_insert_with(|| base.clone()));
                    c.power = p.or(c.power);
                    c.toughness = t.or(c.toughness);
                }
            }
        }
    }

    /// What stays of a keyword that was given to a card and lets `p` cast it this
    /// way: "creature cards in your hand have evoke" (rule 400.7g).
    pub(crate) fn gave_the_way(&self, p: PlayerId, id: ObjectId, way: &CastWay) -> Vec<Modification> {
        let Some(now) = self.defined.get(&id) else {
            return vec![];
        };
        let o = &self.objects[&id];
        let spell = self.spell_chars(p, id, o.card.on_side(way.side));
        let gave = given_keywords(self.db.base_of(o), now).find_map(|k| match k {
            Keyword::Named(n) if n.parts().ways.iter().any(|w| w.name == way.name) => Some((k, n)),
            _ => None,
        });
        // The others are found once the spell is on the stack.
        gave.filter(|(k, _)| !spell.keywords.contains(k))
            .map_or(vec![], |(_, n)| what_stays(n))
    }

    /// What a spell got as it was cast stays, also with the permanent that it
    /// becomes: "the next spell you cast this turn has cascade".
    pub(crate) fn keep_what_it_got(&mut self, ctx: &EffectCtx) {
        let (id, p) = (ctx.source, ctx.controller);
        for (gives, until) in ctx.cast.gained.clone() {
            self.modify(vec![id], None, gives, until, ctx);
        }
        if !self.spells_change {
            return;
        }
        self.refresh();
        let look = self.look();
        let mut new: Vec<Vec<Modification>> = vec![];
        for r in look.rules_of(p) {
            if let PlayerRule::SpellsGain { what, gives, .. } = &r.rule {
                if look.matches(id, what, r.pov()) {
                    new.push(gives.clone());
                }
            }
        }
        // A keyword such as offspring has a part that works on the battlefield.
        // It is there if the spell was cast for it.
        let now = look.chars(id).expect("it is being cast");
        for k in given_keywords(self.db.base_of(&self.objects[&id]), now) {
            let Keyword::Named(k) = k else { continue };
            let ways = k.parts().ways.iter().any(|w| w.name == ctx.cast.way);
            if ways
                || k.parts()
                    .optional_costs
                    .iter()
                    .any(|c| ctx.cast.times_paid(&c.name) > 0)
            {
                new.push(what_stays(k));
            }
        }
        let used = |f: &FloatingEffect| {
            let pov = Pov::new(f.controller, f.source);
            let next = |r: &PlayerRule| matches!(r, PlayerRule::SpellsGain { what, next: true, .. } if look.matches(id, what, pov));
            f.players.contains(&p) && f.rules.iter().any(next)
        };
        let used: Vec<u64> = self.floating.iter().filter(|f| used(f)).map(|f| f.timestamp).collect();
        for f in self.floating.iter_mut().filter(|f| used.contains(&f.timestamp)) {
            f.players.retain(|q| *q != p);
        }
        self.dirty = true;
        for gives in new.into_iter().filter(|g| !g.is_empty()) {
            self.modify(vec![id], None, gives, Duration::Forever, ctx);
        }
        self.dirty = true;
    }
}

/// The abilities of a keyword that work on the battlefield.
fn what_stays(k: &NamedKeyword) -> Vec<Modification> {
    let there = |a: &&Arc<Ability>| match &***a {
        Ability::Triggered(t) => t.from == Zone::Battlefield,
        Ability::Activated(a) => a.from == Zone::Battlefield,
        Ability::ChangeCost(_) => false,
        _ => true,
    };
    let stay = k.abilities().iter().filter(there).cloned();
    stay.map(Modification::AddAbility).collect()
}

/// The keywords that something has and that are not printed on it.
pub(crate) fn given_keywords<'a>(
    base: &Characteristics,
    now: &'a Characteristics,
) -> impl Iterator<Item = &'a Keyword> {
    let mut left = base.keywords.clone();
    now.keywords.iter().filter(move |k| {
        let printed = left.iter().position(|x| x == *k);
        printed.map(|i| left.remove(i)).is_none()
    })
}

fn mana_cost_as(m: &ManaCost, less: &ManaCost, as_generic: bool, waterbend: bool) -> Cost {
    let m = match as_generic {
        true => ManaCost::generic(m.mana_value()),
        false => m.clone(),
    };
    match waterbend {
        true => Cost::Waterbend(m.minus(less)),
        false => Cost::Mana(m.minus(less)),
    }
}

impl Look<'_> {
    /// Replaces "that spell's mana cost". Without a mana cost it can't be paid.
    pub(crate) fn known_costs<'b>(&self, costs: &'b [Cost], ctx: &EffectCtx) -> Option<Cow<'b, [Cost]>> {
        let unknown = |c: &Cost| {
            matches!(
                c,
                Cost::ItsMana { of: Some(_), .. } | Cost::ToDo { .. } | Cost::Generic(_)
            )
        };
        if !costs.iter().any(unknown) {
            return Some(Cow::Borrowed(costs));
        }
        let one = |c: &Cost| match c {
            Cost::Generic(v) => Some(vec![Cost::Mana(ManaCost::generic(self.value(v, ctx).max(0) as u32))]),
            Cost::ItsMana {
                of: Some(s),
                less,
                as_generic,
                waterbend,
            } => {
                let id = *self.objects(s, ctx).first()?;
                let x = self.on_stack(id).map_or(0, |i| i.ctx.x);
                let m = self.g.db.card(self.object(id)?.face()).cost.as_ref()?;
                Some(vec![mana_cost_as(&m.with_x(x), less, *as_generic, *waterbend)])
            }
            Cost::ToDo { action, with } => {
                let c = self.chars(*self.objects(with, ctx).first()?)?;
                let all = c.keywords.iter().filter_map(|k| match k {
                    Keyword::Named(k) => Some(&k.parts().special),
                    _ => None,
                });
                let it = all.flatten().find(|s| s.action == *action)?;
                Some(it.cost.0.clone())
            }
            c => Some(vec![c.clone()]),
        };
        let all = costs.iter().map(one).collect::<Option<Vec<Vec<Cost>>>>();
        all.map(|c| Cow::Owned(c.concat()))
    }

    /// The same for the cost of an ability.
    pub(crate) fn with_known_costs<'b>(&self, a: &'b Activated, ctx: &EffectCtx) -> Option<Cow<'b, Activated>> {
        Some(match self.known_costs(&a.cost, ctx)? {
            Cow::Borrowed(_) => Cow::Borrowed(a),
            Cow::Owned(cost) => Cow::Owned(Activated { cost, ..a.clone() }),
        })
    }
}

/// Replaces "its mana cost". Without a mana cost it cannot be paid (rule 118.6).
pub(crate) fn own_cost(costs: &[Cost], mana: Option<&ManaCost>) -> Option<Vec<Cost>> {
    let one = |c: &Cost| match c {
        Cost::ItsMana {
            less,
            as_generic,
            waterbend,
            ..
        } => mana.map(|m| mana_cost_as(m, less, *as_generic, *waterbend)),
        c => Some(c.clone()),
    };
    costs.iter().map(one).collect()
}

fn with_own_cost(a: &Arc<Ability>, mana: Option<&ManaCost>) -> Option<Arc<Ability>> {
    match &**a {
        Ability::Activated(x) if x.cost.iter().any(|c| matches!(c, Cost::ItsMana { .. })) => {
            let cost = own_cost(&x.cost, mana)?;
            Some(Arc::new(Ability::Activated(Box::new(Activated {
                cost,
                ..(**x).clone()
            }))))
        }
        _ => Some(a.clone()),
    }
}
