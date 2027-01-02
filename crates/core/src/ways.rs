//! What a player can cast, and in which ways (rules 601.3, 118.9).

use crate::card::*;
use crate::cast::Offer;
use crate::chars::*;
use crate::costs::uses_x;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::elsewhere::{given_keywords, own_cost, Guise};
use crate::face_down::FaceDown;
use crate::game::*;
use crate::keywords::NamedKeyword;
use crate::mana::{AnyMana, ManaCost};
use crate::payment::{Bill, Purpose};
use crate::players::Ruled;
use crate::prepared::PREPARED;
use crate::pricing::{Price, Priced};
use crate::triggers::Waiting;
use crate::types::*;
use crate::view::CastOption;
use std::sync::Arc;

/// One way to cast a card from where it is now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CastWay {
    /// The face that is cast.
    pub side: u8,
    /// "flashback", "escape"... Empty for the usual way.
    pub name: String,
    pub mana: ManaCost,
    /// Everything else that has to be paid.
    pub costs: Vec<Cost>,
    pub body: Body,
    /// The same without words that something changed, if something did.
    pub before: Option<Box<Body>>,
    pub flash: bool,
    pub at_sorcery_speed: bool,
    pub exile_after: bool,
    pub exile_if_buried: bool,
    pub bottom_after: bool,
    pub face_down: Option<FaceDown>,
    pub any_mana: AnyMana,
    /// See [`Way::then`].
    pub then: Vec<Effect>,
    /// Other costs that can be paid, also from keywords that it is given.
    pub extras: Vec<OptionalCost>,
    /// What the spell would be.
    pub chars: Arc<Characteristics>,
    /// What the spell gets for being cast like this.
    pub gives: Vec<Modification>,
    /// What allows it, as far as that is used up.
    pub once: Vec<UsedUp>,
    /// Numbers that X can be, see [`Game::what_fits`].
    pub fits: u64,
}

/// One of the spells that a card could be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    side: u8,
    /// Face down.
    hidden: bool,
}

/// Begins the name of a way that says what a card with several types counts as.
const AS_THE: &str = "as the ";

/// What allows casting a card from where it is, apart from its own `ways`.
#[derive(Clone, Debug)]
pub(crate) struct Allowed {
    /// Without paying the mana cost (rule 118.9).
    pub free: bool,
    /// Paid instead of the mana cost.
    pub cost: Option<Costs>,
    /// Only this face.
    pub side: Option<u8>,
    /// With the back face of a double-faced card up (rule 712.14a).
    pub transformed: bool,
    /// Only face down, or only face up.
    pub face_down: Option<bool>,
    /// Face down without morph, see [`FaceDown::Masked`].
    pub masked: bool,
    pub name: String,
    pub exile_after: bool,
    pub exile_if_buried: bool,
    pub bottom_after: bool,
    pub at_sorcery_speed: bool,
    /// Lands cannot be played.
    pub only_cast: bool,
    /// Only by this way of the card, if it is not empty.
    pub way: String,
    pub any_mana: AnyMana,
    /// Paid in addition.
    pub plus: Option<Costs>,
    pub flash: bool,
    pub gives: Vec<Modification>,
    pub once: Vec<UsedUp>,
    /// Numbers that X can be, see [`Game::what_fits`].
    pub fits: u64,
}

impl Default for Allowed {
    fn default() -> Self {
        Allowed {
            free: false,
            cost: None,
            side: None,
            transformed: false,
            face_down: None,
            masked: false,
            name: String::new(),
            exile_after: false,
            exile_if_buried: false,
            bottom_after: false,
            at_sorcery_speed: false,
            only_cast: false,
            way: String::new(),
            any_mana: AnyMana::default(),
            plus: None,
            flash: false,
            gives: vec![],
            once: vec![],
            fits: ANY_X,
        }
    }
}

impl Allowed {
    /// Whether the mana cost has to be paid.
    fn is_usual(&self) -> bool {
        !self.free && self.cost.is_none()
    }

    /// Casting it face down is another cost, too (rule 702.37c).
    fn is_for(&self, s: &Shape) -> bool {
        let face = self.face_down.unwrap_or(s.hidden) == s.hidden;
        self.side.is_none_or(|x| x == s.side) && face && (self.is_usual() || !s.hidden)
    }

    /// The same with what a rule says about this spell, if it says anything.
    fn with(&self, rule: &MayPlay, once: &Option<OnceEachTurn>, shape: Shape, fits: u64) -> Option<Allowed> {
        let fits = self.fits & fits;
        if fits == 0 || shape.hidden && rule.is_other_cost() {
            return None;
        }
        let plus = [&self.plus, &rule.plus].into_iter().flatten().flat_map(|c| &c.0);
        let plus: Vec<Cost> = plus.cloned().collect();
        Some(Allowed {
            free: self.free || rule.free,
            cost: rule.cost.clone().or(self.cost.clone()),
            plus: (!plus.is_empty()).then_some(Costs(plus)),
            side: Some(shape.side),
            transformed: self.transformed,
            masked: self.masked,
            face_down: Some(shape.hidden),
            name: if rule.by.is_empty() { &self.name } else { &rule.by }.clone(),
            exile_if_buried: self.exile_if_buried || rule.exile_after,
            bottom_after: self.bottom_after,
            any_mana: self.any_mana.max(rule.any_mana),
            flash: self.flash || rule.flash,
            way: if rule.way.is_empty() { &self.way } else { &rule.way }.clone(),
            only_cast: self.only_cast || !rule.way.is_empty(),
            gives: self.gives.iter().chain(&rule.gives).cloned().collect(),
            once: (self.once.iter().cloned())
                .chain(once.clone().map(UsedUp::Rule))
                .collect(),
            fits,
            ..self.clone()
        })
    }
}

/// Every number.
pub(crate) const ANY_X: u64 = u64::MAX;

/// Whether this number is one of them. The last bit is for all the big ones.
pub(crate) fn x_fits(fits: u64, x: u32) -> bool {
    fits >> x.min(63) & 1 == 1
}

/// Whether this is a way to cast a card that may be cast from `zone` anyway.
fn works_from(w: &Way, zone: Zone) -> bool {
    w.from.is_none_or(|z| (z, zone) == (Zone::Hand, Zone::Hand))
}

/// What an optional cost is called that this source allows.
pub(crate) fn paid_for(name: &str, source: ObjectId) -> String {
    format!("{name} #{}", source.0)
}

/// What a spell does as far as targets are concerned. Auras target.
fn spell_body(def: &CardDef) -> Body {
    let card = |f: &Filter| TargetKind::CardIn {
        zone: Zone::Graveyard,
        filter: f.clone(),
    };
    match (&def.spell, &def.enchant) {
        (Some(b), _) => b.clone(),
        (None, Some(f)) => Body {
            targets: vec![TargetSpec {
                at_first: def.enchant_at_first.clone(),
                ..TargetSpec::one(TargetKind::Permanent(f.clone()))
            }],
            ..Body::default()
        },
        _ => Body {
            targets: (def.enchant_player.into_iter().map(TargetKind::Player))
                .chain(def.enchant_card.iter().map(card))
                .map(TargetSpec::one)
                .collect(),
            ..Body::default()
        },
    }
}

impl Game {
    /// The faces that can be cast or played when the card is in `zone`.
    fn playable_sides(&self, o: &Object) -> Vec<u8> {
        let zone = o.zone;
        match self.db.card(o.card.front()).layout {
            // Only a copy is ever the spell (rule 723.3).
            Layout::Prepare => vec![o.side],
            Layout::Melded => vec![],
            Layout::Normal | Layout::Transform | Layout::Flip => vec![0],
            Layout::Modal | Layout::Adventure | Layout::Omen | Layout::Prototype => vec![0, 1],
            Layout::Split | Layout::Room => vec![1, 2],
            Layout::Fuse if zone == Zone::Hand => vec![1, 2, 0],
            Layout::Fuse => vec![1, 2],
            Layout::Aftermath => vec![1],
        }
    }

    /// The back face of a double-faced card.
    fn back(&self, card: CardId) -> Option<u8> {
        self.db.is_double_faced(card).then_some(1)
    }

    /// The same with the sides that its own ways lead to, such as the Aura that
    /// a bestowed card is. Each one is looked at by itself (rules 702.103d, 712.8c).
    fn spell_sides(&self, id: ObjectId) -> Vec<u8> {
        let o = &self.objects[&id];
        let mut out = self.playable_sides(o);
        for side in out.clone() {
            let ways = &self.db.card(o.card.on_side(side)).ways;
            let here = ways.iter().filter(|w| works_from(w, o.zone) && w.side > 0);
            out.extend(here.map(|w| w.side));
        }
        let mut seen = vec![];
        out.retain(|s| {
            !seen.contains(s) && {
                seen.push(*s);
                true
            }
        });
        out
    }

    /// What this card could be cast as: one of its faces, or face down (rule 702.37c).
    fn shapes(&self, id: ObjectId) -> Vec<Shape> {
        let sides = self.spell_sides(id).into_iter();
        let mut out: Vec<Shape> = sides.map(|side| Shape { side, hidden: false }).collect();
        if self.db.card(self.objects[&id].card.front()).cast_face_down().is_some() {
            out.push(Shape { side: 0, hidden: true });
        }
        out
    }

    /// Whether this is now one of the times that it is about.
    pub(crate) fn permitted(&self, x: &Permission) -> bool {
        let ctx = EffectCtx::new(x.source, x.player);
        (x.condition.as_ref()).is_none_or(|c| self.look().condition(c, &ctx))
    }

    /// What lets `p` play this card from where it is, the cheapest way first.
    fn allowed(&self, p: PlayerId, id: ObjectId) -> Vec<Allowed> {
        let o = &self.objects[&id];
        // "An artifact spell and a creature spell": which one it counts as.
        let face = self.db.card(o.face());
        let as_one = |x: &Permission| match &x.spell {
            Some(Filter::Type(t)) if x.object == id && x.player == p && x.offer.is_some() && face.is(*t) => {
                Some(format!("{AS_THE}{}", format!("{t:?}").to_lowercase()))
            }
            _ => None,
        };
        let several = self.permissions.iter().filter_map(as_one).nth(1).is_some();
        let mut out: Vec<Allowed> = self
            .permissions
            .iter()
            .filter(|x| x.object == id && x.player == p && !(x.later && x.since == self.turn))
            .filter(|x| self.permitted(x))
            .flat_map(|x| {
                let a = Allowed {
                    free: x.free,
                    cost: x.cost.clone(),
                    plus: x.plus.clone(),
                    side: x.side,
                    name: as_one(x).filter(|_| several).unwrap_or_else(|| x.by.clone()),
                    at_sorcery_speed: x.at_sorcery_speed,
                    only_cast: x.only_cast,
                    any_mana: x.any_mana,
                    exile_if_buried: x.exile_after,
                    bottom_after: x.bottom_after,
                    gives: x.gives.clone(),
                    once: x.offer.map(|(id, _)| UsedUp::Offer(id)).into_iter().collect(),
                    ..Allowed::default()
                };
                let Some(what) = &x.spell else { return vec![a] };
                let as_shape = |s: Shape| Allowed {
                    side: Some(s.side),
                    face_down: Some(s.hidden),
                    fits: self.what_fits(p, id, s, what, Pov::new(p, x.source)),
                    ..a.clone()
                };
                let all = self.shapes(id).into_iter().filter(|s| a.is_for(s)).map(as_shape);
                all.filter(|a| a.fits != 0).collect()
            })
            .collect();
        out.sort_by_key(|a| !a.free);
        match o.zone {
            Zone::Hand if o.owner == p && out.is_empty() => out.push(Allowed::default()),
            Zone::Command if o.owner == p && self.commander_is_ready(o) && out.is_empty() => {
                out.push(Allowed::default())
            }
            Zone::Exile if out.is_empty() && self.prepared_spells(p).any(|x| x == id) => out.push(Allowed {
                name: PREPARED.into(),
                ..Allowed::default()
            }),
            Zone::Graveyard | Zone::Library | Zone::Exile | Zone::Outside => {
                let more = self.may_play_from(p, id);
                out.extend(more);
            }
            Zone::Hand if o.owner != p => out.extend(self.may_play_from(p, id)),
            _ => {}
        }
        self.with_rules(p, id, out)
    }

    /// The same with what the rules say that are about any card a player casts:
    /// other costs, "as though they had flash".
    fn with_rules(&self, p: PlayerId, id: ObjectId, mut out: Vec<Allowed>) -> Vec<Allowed> {
        let zone = self.objects[&id].zone;
        let general = |r: &&(&Arc<MayPlay>, _, _)| r.0.from.is_none_or(|z| (z, zone) == (Zone::Hand, Zone::Hand));
        let rules: Vec<_> = self.may_play(p).collect();
        let rules: Vec<_> = rules.iter().filter(general).collect();
        if rules.is_empty() || out.is_empty() {
            return out;
        }
        let shapes = self.shapes(id);
        let fits = |shape: &Shape, rule: &MayPlay, pov: Pov| self.what_fits(p, id, *shape, &rule.what, pov);
        // Only one alternative cost at a time (rule 118.9a), but as many
        // additional ones as there are (rule 118.9d).
        let mut more: Vec<Allowed> = vec![];
        let mut dearer: Vec<Allowed> = vec![];
        for (rule, once, pov) in rules.iter().filter(|r| !r.0.only_better()) {
            for a in out.iter().filter(|a| a.is_usual()) {
                for shape in shapes.iter().filter(|s| a.is_for(s)) {
                    let new = a.with(rule, once, *shape, fits(shape, rule, *pov));
                    if !rule.is_other_cost() {
                        dearer.extend(new.clone());
                    }
                    more.extend(new);
                }
            }
        }
        for (rule, once, pov) in rules.iter().filter(|r| r.0.is_other_cost()) {
            for a in &dearer {
                for shape in shapes.iter().filter(|s| a.is_for(s)) {
                    more.extend(a.with(rule, once, *shape, fits(shape, rule, *pov)));
                }
            }
        }
        out.extend(more);
        // What costs nothing is just better, not another way.
        for (rule, _, pov) in rules.iter().filter(|r| r.0.only_better()) {
            let improve = |a: &mut Allowed| {
                a.flash |= rule.flash;
                a.any_mana = a.any_mana.max(rule.any_mana);
            };
            let mut better = vec![];
            for mut a in out {
                let mine: Vec<Shape> = shapes.iter().copied().filter(|s| a.is_for(s)).collect();
                let about: Vec<bool> = mine.iter().map(|s| fits(s, rule, *pov) != 0).collect();
                if about.iter().all(|x| *x) {
                    improve(&mut a);
                }
                if about.iter().all(|x| *x == about[0]) {
                    better.push(a);
                    continue;
                }
                for (shape, about) in mine.into_iter().zip(about) {
                    let mut a = Allowed {
                        side: Some(shape.side),
                        face_down: Some(shape.hidden),
                        ..a.clone()
                    };
                    if about {
                        improve(&mut a);
                    }
                    better.push(a);
                }
            }
            out = better;
        }
        out
    }

    /// The rules that let `p` play cards, unless they were used this turn, and
    /// what is used up with them.
    #[allow(clippy::type_complexity)]
    fn may_play(&self, p: PlayerId) -> impl Iterator<Item = (&Arc<MayPlay>, Option<OnceEachTurn>, Pov<'_>)> {
        let all = self.look().rules_of(p).filter_map(|r| match &r.rule {
            PlayerRule::MayPlay(rule) => Some((rule, r)),
            _ => None,
        });
        all.filter_map(|(rule, r)| {
            let once = rule.once.then(|| OnceEachTurn {
                source: r.source,
                lasting: r.lasting,
                rule: match rule.in_all {
                    false => rule.clone(),
                    true => Arc::new(MayPlay::any_of_them()),
                },
            });
            let used = once.as_ref().is_some_and(|x| self.once_each_turn.contains(x));
            (!used).then_some((rule, once, r.pov()))
        })
    }

    /// Whether the spell or land that this would be matches, as the numbers that
    /// X can be then: bit 3 is for X = 3. All numbers if it has no X and
    /// matches (rule 601.3a).
    fn what_fits(&self, p: PlayerId, id: ObjectId, shape: Shape, what: &Filter, pov: Pov) -> u64 {
        let front = self.objects[&id].card.front();
        let card = match self.db.card(front).cast_face_down() {
            Some((how, _)) if shape.hidden => how.card(),
            None if shape.hidden => FaceDown::Masked.card(),
            _ => front.on_side(shape.side),
        };
        if *what == Filter::Any {
            return ANY_X;
        }
        let chars = self.spell_chars(p, id, card);
        let mut look = self.look_as(p, id, &chars);
        let each = self.db.card(card).cost.as_ref().map_or(0, |c| c.x);
        if each == 0 {
            return if look.matches(id, what, pov) { ANY_X } else { 0 };
        }
        let mut fits = |x: u32| {
            look.guise = look.guise.map(|g| Guise { more: each * x, ..g });
            look.matches(id, what, pov)
        };
        (0..64).filter(|x| fits(*x)).fold(0, |all, x| all | 1 << x)
    }

    /// The numbers that X can be without the spell being forbidden, as for
    /// [`Game::what_fits`] (rules 601.2e, 601.3a).
    pub(crate) fn allowed_x(&self, p: PlayerId, id: ObjectId, w: &CastWay) -> u64 {
        let mut look = self.as_cast(p, id, w);
        let choosy = |r: &Ruled| matches!(r.rule, PlayerRule::CantCast { .. });
        if w.mana.x == 0 || !self.any_rule(p, choosy) {
            return if self.cast_forbidden(p, id, look) { 0 } else { ANY_X };
        }
        let mut fits = |x: u32| {
            look.guise = look.guise.map(|g| Guise {
                more: w.mana.x * x,
                ..g
            });
            !self.cast_forbidden(p, id, look)
        };
        (0..64).filter(|x| fits(*x)).fold(0, |all, x| all | 1 << x)
    }

    /// Notes that a card was played because of this.
    pub(crate) fn use_up(&mut self, p: PlayerId, used: Vec<UsedUp>) {
        for u in used {
            match u {
                UsedUp::Rule(r) => {
                    if !r.rule.then.is_empty() {
                        let body = Body {
                            effects: r.rule.then.clone(),
                            ..Body::default()
                        };
                        let ability = Arc::new(Ability::from(Triggered::new(Trigger::WhenYouDo, body)));
                        self.waiting.push(Waiting::new(p, ability, EffectCtx::new(r.source, p)));
                    }
                    self.once_each_turn.push(r);
                }
                UsedUp::Offer(id) => self.permissions.retain_mut(|x| match &mut x.offer {
                    Some((offer, left)) if *offer == id => {
                        *left -= 1;
                        *left > 0
                    }
                    _ => true,
                }),
            }
        }
    }

    /// What is used up if `p` plays this land.
    pub(crate) fn used_for_land(&self, p: PlayerId, id: ObjectId, side: u8) -> (Vec<UsedUp>, Vec<Modification>) {
        if self.objects[&id].zone == Zone::Hand {
            return Default::default();
        }
        let mut all = self.allowed(p, id);
        all.retain(|a| !a.only_cast && a.side.is_none_or(|s| s == side));
        // The one that costs them nothing.
        let best = all
            .into_iter()
            .min_by_key(|a| (!a.once.is_empty(), !a.gives.is_empty()));
        best.map(|a| (a.once, a.gives)).unwrap_or_default()
    }

    /// Whether it is their own card, or as though it were one in their graveyard.
    fn as_their_own(&self, p: PlayerId, o: &Object) -> bool {
        let others = |r: &Ruled| r.rule == PlayerRule::OthersGraveyards;
        o.owner == p || o.zone == Zone::Graveyard && self.any_rule(p, others)
    }

    /// The faces of this card that permanents of `p` let them play from where
    /// it is. Each one is looked at by itself, and so is the face-down spell
    /// (rules 702.37c, 712.8c, 716.3a).
    fn may_play_from(&self, p: PlayerId, id: ObjectId) -> Vec<Allowed> {
        let o = &self.objects[&id];
        if o.zone == Zone::Library && self.player(o.owner).library.last() != Some(&id) {
            return vec![];
        }
        // They have to see what they play (rule 406.3b).
        if !self.knows(p, id) {
            return vec![];
        }
        let mut open: Vec<(&Filter, Pov)> = vec![];
        // "Creature cards in your graveyard gain 'You may cast this card from your graveyard'".
        for a in self.defined.get(&id).iter().flat_map(|c| &c.abilities) {
            match &**a {
                Ability::PlayFrom { zone, what } if *zone == o.zone && self.as_their_own(p, o) => {
                    open.push((what, Pov::new(p, id)))
                }
                _ => {}
            }
        }
        for (s, c) in self.acting_for(p) {
            for a in &c.abilities {
                match &**a {
                    // In exile, only what the source exiled can be somebody else's.
                    Ability::PlayFrom { zone, what }
                        if *zone == o.zone && (self.as_their_own(p, o) || o.exiled_by == Some(s)) =>
                    {
                        open.push((what, Pov::new(p, s)))
                    }
                    _ => {}
                }
            }
        }
        let shapes = self.shapes(id);
        // Any one of these is enough.
        let mut out = vec![];
        for shape in shapes.iter().filter(|_| !open.is_empty()) {
            let each = open.iter().map(|(what, pov)| self.what_fits(p, id, *shape, what, *pov));
            let fits = each.fold(0, |all, fits| all | fits);
            if fits != 0 {
                out.push(Allowed {
                    side: Some(shape.side),
                    face_down: Some(shape.hidden),
                    fits,
                    ..Allowed::default()
                });
            }
        }
        for (rule, once, pov) in self.may_play(p) {
            let its_own = o.exiled_by.is_some() && o.exiled_by == pov.source;
            if rule.from != Some(o.zone) || !(self.as_their_own(p, o) || rule.anyones || its_own) {
                continue;
            }
            for shape in &shapes {
                let fits = self.what_fits(p, id, *shape, &rule.what, pov);
                out.extend(Allowed::default().with(rule, &once, *shape, fits));
            }
        }
        out
    }

    /// A legendary instant or sorcery needs a legendary creature or planeswalker
    /// (rule 205.4e).
    fn has_its_legend(&self, p: PlayerId, spell: &Characteristics) -> bool {
        let legendary = |c: &Characteristics| c.supertypes.contains(&Supertype::Legendary);
        let leads = |c: &Characteristics| c.is(CardType::Creature) || c.is(CardType::Planeswalker);
        let needs = legendary(spell) && (spell.is(CardType::Instant) || spell.is(CardType::Sorcery));
        let here = || {
            self.controlled_by(p)
                .any(|id| legendary(&self.cache[&id]) && leads(&self.cache[&id]))
        };
        !needs || here()
    }

    /// Cards `p` might be able to play from anywhere but the hand.
    pub(crate) fn cards_elsewhere(&self, p: PlayerId) -> Vec<ObjectId> {
        let pl = self.player(p);
        let mut out = pl.graveyard.clone();
        out.extend(&pl.command);
        let own = |id: &&ObjectId| {
            let o = &self.objects[id];
            o.owner == p || (o.exiled_by.is_some() && !self.may_play_from(p, **id).is_empty())
        };
        out.extend(self.exile.iter().filter(own));
        let prepared = self.prepared_spells(p).filter(|id| self.objects[id].owner != p);
        out.extend(prepared);
        out.extend(pl.library.last().filter(|id| !self.may_play_from(p, **id).is_empty()));
        if self.may_play(p).any(|(rule, ..)| rule.from == Some(Zone::Outside)) {
            let inside = |id: &&ObjectId| self.may_come_in(&self.objects[id]);
            let own = pl.outside.iter().filter(inside);
            out.extend(own.filter(|id| !self.may_play_from(p, **id).is_empty()));
        }
        if self.may_play(p).any(|(rule, ..)| rule.anyones) {
            for q in self.players.iter().filter(|q| q.id != p) {
                let theirs = q.graveyard.iter().chain(q.library.last()).chain(&q.hand);
                out.extend(theirs.filter(|id| !self.may_play_from(p, **id).is_empty()));
            }
            let others = self.exile.iter().filter(|id| !own(id));
            out.extend(others.filter(|id| !self.may_play_from(p, **id).is_empty()));
        }
        if self.any_rule(p, |r| r.rule == PlayerRule::OthersGraveyards) {
            for q in self.players.iter().filter(|q| q.id != p) {
                let new = Vec::from_iter(q.graveyard.iter().filter(|id| !out.contains(id)).copied());
                out.extend(new);
            }
        }
        for x in self.permissions.iter().filter(|x| x.player == p) {
            if self.objects.contains_key(&x.object) && !out.contains(&x.object) {
                out.push(x.object);
            }
        }
        out
    }

    /// Every way in which `p` may cast this card from where it is, whether or
    /// not it can be paid for now. The order only depends on the definition
    /// and on what allows it.
    pub(crate) fn cast_ways(&self, p: PlayerId, id: ObjectId) -> Vec<CastWay> {
        self.cast_ways_if(p, id, &self.allowed(p, id))
    }

    pub(crate) fn cast_ways_if(&self, p: PlayerId, id: ObjectId, allowed: &[Allowed]) -> Vec<CastWay> {
        // Rule 903.8 is about every way to cast it from there.
        let there = self.objects.get(&id).is_some_and(|o| o.zone == Zone::Command);
        let tax = if there { self.commander_tax(id) } else { 0 };
        let o = &self.objects[&id];
        let card = o.card.front();
        let mut out: Vec<CastWay> = vec![];
        let words = self.words_around();
        let mut add = |side: u8, base: &Costs, w: Option<&Way>, a: &Allowed| {
            let face = self.db.card(card.on_side(side));
            if face.is(CardType::Land) {
                return;
            }
            let own = |c: &[Cost]| own_cost(c, face.cost.as_ref());
            let Some(base) = own(&base.0).map(Costs) else { return };
            let more = w.and_then(|w| w.plus.as_ref()).map_or(&[][..], |c| &c.0);
            let more = more.iter().chain(a.plus.iter().flat_map(|c| &c.0));
            let extra: Vec<Cost> = face.additional_costs.iter().chain(more).cloned().collect();
            let chars = self.spell_chars_with(p, id, card.on_side(side), &a.gives);
            // Flashback is only for what would be an instant or sorcery spell.
            let there = |c: &Condition| self.look_as(p, id, &chars).simple_condition(c, Pov::new(p, id));
            let needs = w.and_then(|w| w.condition.as_ref()).into_iter().chain(&face.cast_if);
            if !needs.into_iter().all(there) || !self.has_its_legend(p, &chars) {
                return;
            }
            // Without {X} in what is paid, X is 0 (rule 107.3b).
            if a.fits & 1 == 0 && base.mana().x == 0 && !uses_x(&base.0) {
                return;
            }
            let given = given_keywords(self.db.base(card.on_side(side)), &chars).filter_map(|k| match k {
                Keyword::Named(k) => Some(&k.parts().optional_costs),
                _ => None,
            });
            let given = given.flatten().filter_map(|c| {
                let cost = own(&c.cost.0).map(Costs)?;
                Some(OptionalCost { cost, ..c.clone() })
            });
            let body = w.and_then(|w| w.spell.clone()).unwrap_or_else(|| spell_body(face));
            let new = CastWay {
                before: (!words.is_empty()).then(|| Box::new(body.clone())),
                side,
                name: w.map_or(&a.name, |w| &w.name).clone(),
                mana: base.mana().plus(&mana_in(&extra)).plus(&ManaCost::generic(tax)),
                costs: base
                    .rest()
                    .chain(&extra)
                    .filter(|c| !matches!(c, Cost::Mana(_)))
                    .cloned()
                    .collect(),
                body: words.iter().fold(body, |b, w| w.in_body(&b)),
                flash: a.flash || w.is_some_and(|w| w.flash),
                at_sorcery_speed: a.at_sorcery_speed,
                exile_after: a.exile_after || w.is_some_and(|w| w.exile_after),
                exile_if_buried: a.exile_if_buried,
                bottom_after: a.bottom_after,
                face_down: None,
                any_mana: a.any_mana,
                then: w.map_or(vec![], |w| w.then.clone()),
                extras: (face.optional_costs.iter().cloned().chain(given))
                    .chain(self.added_costs(p, id, &chars))
                    .collect(),
                chars: chars.clone(),
                gives: a.gives.clone(),
                once: a.once.clone(),
                fits: a.fits,
            };
            if !out.contains(&new) {
                out.push(new);
            }
        };
        for a in allowed.iter().filter(|a| a.face_down != Some(true)) {
            let mut sides = match a.transformed {
                true => self.back(o.card).into_iter().collect(),
                false => self.playable_sides(o),
            };
            // One that only a way of the card leads to can't be cast otherwise.
            let only = a.side.filter(|s| !sides.contains(s));
            sides.retain(|s| only.is_some() || a.side.is_none_or(|x| x == *s));
            for side in sides {
                if only.is_some() && (a.free || a.cost.is_some()) {
                    continue;
                }
                let face = self.db.card(card.on_side(side));
                if a.free {
                    // Also a card without a mana cost can be free (rule 118.6a).
                    add(side, &Costs::default(), None, a);
                    continue;
                }
                let usual = face.cost.clone().map(Costs::from);
                let plain = only.is_none() && a.way.is_empty();
                if let Some(cost) = a.cost.as_ref().or(usual.as_ref()).filter(|_| plain) {
                    add(side, cost, None, a);
                }
                if a.cost.is_some() {
                    continue; // Only one alternative cost at a time (rule 118.9a).
                }
                let given = self.given_ways(p, id, side, true);
                let ways = face.ways.iter().filter(|w| self.still_has(id, w)).chain(&given);
                let ways = ways.filter(|w| a.way.is_empty() || w.name == a.way);
                for w in ways.filter(|w| works_from(w, o.zone)) {
                    if let Some(cost) = w.cost.as_ref().or(usual.as_ref()) {
                        let side = if w.side > 0 { w.side } else { side };
                        if only.or(a.side).is_none_or(|s| s == side) {
                            add(side, cost, Some(w), a);
                        }
                    }
                }
            }
        }
        let no_cost = Costs::default();
        if self.as_their_own(p, o) && o.zone != Zone::Hand {
            let faces = 0..=self.db.card(card).faces.len() as u8;
            let castable = self.playable_sides(o);
            for side in faces {
                let face = self.db.card(card.on_side(side));
                let given = match castable.contains(&side) {
                    true => self.given_ways(p, id, side, false),
                    false => vec![],
                };
                let ways = face.ways.iter().filter(|w| self.still_has(id, w)).chain(&given);
                for w in ways.filter(|w| w.from == Some(o.zone)) {
                    let side = if w.side > 0 { w.side } else { side };
                    let usual = self.db.card(card.on_side(side)).cost.clone().map(Costs::from);
                    let own = Allowed {
                        side: Some(side),
                        face_down: Some(false),
                        ..Allowed::default()
                    };
                    for a in self.with_rules(p, id, vec![own]) {
                        // Retrace costs something in addition, so another cost
                        // can be paid instead of the mana cost (rule 702.81a).
                        let other = !a.is_usual();
                        let cost = match &a.cost {
                            _ if other && w.cost.is_some() => continue,
                            _ if a.free => Some(&no_cost),
                            Some(c) => Some(c),
                            None => w.cost.as_ref().or(usual.as_ref()),
                        };
                        if let Some(cost) = cost {
                            add(side, cost, Some(w), &a);
                        }
                    }
                }
            }
        }
        // A 2/2 creature spell without anything else, for {3} (rule 702.37c).
        let front = |a: &&Allowed| a.side.is_none_or(|s| s == 0) && a.face_down != Some(false) && a.way.is_empty();
        let pays = |a: &&Allowed| a.masked || !a.free && a.cost.is_none();
        for a in allowed.iter().filter(front).filter(pays) {
            let how = match a.masked {
                true => Some((FaceDown::Masked, "")),
                false => self.db.card(card).cast_face_down(),
            };
            if let Some((how, name)) = how {
                let chars = self.spell_chars_with(p, id, how.card(), &a.gives);
                out.push(CastWay {
                    before: None,
                    side: 0,
                    name: name.into(),
                    mana: ManaCost::generic(if a.masked { 0 } else { 3 } + tax).plus(
                        &a.plus
                            .iter()
                            .map(|c| c.mana())
                            .fold(ManaCost::default(), |x, y| x.plus(&y)),
                    ),
                    costs: a.plus.iter().flat_map(|c| c.rest()).cloned().collect(),
                    body: Body::default(),
                    flash: a.flash,
                    at_sorcery_speed: a.at_sorcery_speed,
                    exile_after: a.exile_after,
                    exile_if_buried: a.exile_if_buried,
                    bottom_after: a.bottom_after,
                    face_down: Some(how),
                    any_mana: a.any_mana,
                    then: vec![],
                    extras: self.added_costs(p, id, &chars),
                    chars,
                    gives: a.gives.clone(),
                    once: a.once.clone(),
                    fits: a.fits,
                });
            }
        }
        out
    }

    /// What something else lets this player pay for such a spell.
    fn added_costs(&self, p: PlayerId, id: ObjectId, chars: &Characteristics) -> Vec<OptionalCost> {
        let look = self.look_as(p, id, chars);
        let added = self.look().rules_of(p).filter_map(|r| match &r.rule {
            PlayerRule::MayAddCost { what, cost } if look.matches(id, what, r.pov()) => Some(OptionalCost {
                name: paid_for(&cost.name, r.source),
                ..cost.clone()
            }),
            _ => None,
        });
        added.collect()
    }

    /// Whether `p` could begin to cast this card from the hand now, whatever
    /// it costs (rules 116.2f, 702.62c).
    pub(crate) fn could_begin(&self, p: PlayerId, id: ObjectId) -> bool {
        let free = Allowed {
            free: true,
            ..Allowed::default()
        };
        let ways = self.cast_ways_if(p, id, &[free]);
        (ways.iter()).any(|w| self.right_time(p, id, w) && self.allowed_x(p, id, w) & w.fits != 0)
    }

    /// The options for casting this card now. The first way is plain
    /// [`Choice::Cast`], the others say which one they are.
    pub(crate) fn cast_choices(&self, p: PlayerId, id: ObjectId, ways: &[CastWay], any_time: bool) -> Vec<Choice> {
        let now = |w: &CastWay| {
            if !any_time && !self.right_time(p, id, w) {
                return false;
            }
            match self.allowed_x(p, id, w) & w.fits {
                0 => false,
                fits if fits == w.fits => self.can_pay_for(p, id, w),
                fits => self.can_pay_for(p, id, &CastWay { fits, ..w.clone() }),
            }
        };
        let open: Vec<usize> = (0..ways.len()).filter(|i| now(&ways[*i])).collect();
        let choice = |i: usize| {
            if i == 0 && !ways[0].name.starts_with(AS_THE) {
                return Choice::Cast(id);
            }
            let face = self.db.card(self.objects[&id].card.on_side(ways[i].side));
            Choice::CastAs {
                object: id,
                way: i,
                name: face.name.clone(),
                by: ways[i].name.clone(),
            }
        };
        open.into_iter().map(choice).collect()
    }

    /// Explains the ways to cast among the options of a decision.
    pub(crate) fn casting_options(&self, d: &Decision) -> Vec<CastOption> {
        let mut seen: Option<(ObjectId, Vec<CastWay>)> = None;
        let mut out = vec![];
        for c in &d.options {
            let (id, i) = match c {
                Choice::Cast(id) => (*id, 0),
                Choice::CastAs { object, way, .. } => (*object, *way),
                _ => continue,
            };
            if seen.as_ref().is_none_or(|s| s.0 != id) {
                let ways = match self.agenda.last() {
                    Some(Task::MayCast(o)) => self.offered_ways(o, id),
                    _ => self.cast_ways(d.whose(), id),
                };
                seen = Some((id, ways));
            }
            let Some(w) = seen.as_ref().and_then(|s| s.1.get(i)) else {
                continue;
            };
            let look = self.as_cast(d.whose(), id, w);
            let mut ctx = EffectCtx::new(id, d.whose());
            ctx.cast.way = w.name.clone();
            let Price { mana, plus, .. } = self.adjusted_cost(look, &ctx, w.mana.clone(), Priced::Spell, &|| {
                look.open_aims(&w.body, &ctx)
            });
            let costs: Vec<Cost> = w.costs.iter().chain(&plus).cloned().collect();
            let mut price = costs.clone();
            if price.is_empty() || mana != ManaCost::default() {
                price.insert(0, Cost::Mana(mana.clone()));
            }
            out.push(CastOption {
                object: id,
                way: i,
                side: w.side,
                name: self.card_name(self.objects[&id].card.on_side(w.side)).into(),
                by: w.name.clone(),
                face_down: w.face_down,
                mana,
                costs: Costs(costs),
                price: Costs(price).to_string(),
                body: w.body.clone(),
            });
        }
        out
    }

    /// The name of what [`Choice::Cast`] casts, if it is not the front of the card,
    /// as with a defeated Siege.
    pub(crate) fn other_face_to_cast(&self, id: ObjectId) -> Option<&str> {
        let card = self.objects.get(&id)?.card;
        if self.db.card(card.front()).faces.is_empty() {
            return None;
        }
        let ways = match self.agenda.last() {
            Some(Task::MayCast(o)) => self.offered_ways(o, id),
            _ => self.cast_ways(self.decision()?.player, id),
        };
        let side = ways.first()?.side;
        (side != 0).then(|| self.card_name(card.on_side(side)))
    }

    /// The ways to cast a card that an effect offers (rule 608.2g).
    pub(crate) fn offered_ways(&self, o: &Offer, id: ObjectId) -> Vec<CastWay> {
        let allowed = Allowed {
            free: o.free,
            cost: o.cost.clone(),
            name: o.by.clone(),
            exile_if_buried: o.exile_after,
            side: o.transformed.then_some(1),
            transformed: o.transformed,
            face_down: o.masked.then_some(true),
            masked: o.masked,
            any_mana: o.any_mana,
            plus: o.plus.clone(),
            ..Allowed::default()
        };
        let mut ways = self.cast_ways_if(o.player, id, &self.with_rules(o.player, id, vec![allowed]));
        let small = o.total.map(|n| Filter::ManaValueAtMost(Box::new(Value::N(n as i32))));
        for f in o.spell.iter().chain(&small) {
            let pov = Pov {
                you: o.player,
                ..o.ctx.pov()
            };
            ways.retain(|w| self.as_cast(o.player, id, w).matches(id, f, pov));
        }
        ways
    }

    /// The game as if this card looked like the spell that it would be.
    fn as_cast<'a>(&'a self, p: PlayerId, id: ObjectId, w: &'a CastWay) -> Look<'a> {
        let mut look = self.look_as(p, id, &w.chars);
        look.guise = look.guise.map(|g| Guise {
            hidden: w.face_down.is_some(),
            ..g
        });
        look
    }

    pub(crate) fn look_as<'a>(&'a self, you: PlayerId, id: ObjectId, chars: &'a Characteristics) -> Look<'a> {
        Look {
            guise: Some(Guise {
                id,
                you,
                chars,
                more: 0,
                hidden: false,
            }),
            ..self.look()
        }
    }

    /// Ways to cast this face that effects give the card where it is, or the
    /// spell that it would be.
    fn given_ways(&self, p: PlayerId, id: ObjectId, side: u8, as_spell: bool) -> Vec<Way> {
        let o = &self.objects[&id];
        let mut all: Vec<&NamedKeyword> = vec![];
        let mut find = |base, now| {
            for k in given_keywords(base, now) {
                match k {
                    Keyword::Named(k) if !all.contains(&&**k) => all.push(k),
                    _ => {}
                }
            }
        };
        let card = o.card.on_side(side);
        // Only the face that would be cast counts (rules 712.8c, 716.3a). Both
        // halves of a split card have what the card has.
        let split = matches!(
            self.db.card(o.card.front()).layout,
            Layout::Split | Layout::Fuse | Layout::Aftermath
        );
        let other = (side != o.side && !split).then(|| self.card_chars(p, id, card));
        match &other {
            Some(now) => find(self.db.base(card), now),
            None => {
                if let Some(now) = self.defined.get(&id) {
                    find(self.db.base_of(o), now);
                }
            }
        }
        let spell = as_spell.then(|| self.spell_chars(p, id, card));
        if let Some(now) = &spell {
            find(self.db.base(card), now);
        }
        all.iter().flat_map(|k| &k.parts().ways).cloned().collect()
    }

    /// Whether the card did not lose the keyword that this is a part of.
    fn still_has(&self, id: ObjectId, w: &Way) -> bool {
        let Some(now) = self.defined.get(&id) else { return true };
        let of = |k: &&Keyword| matches!(k, Keyword::Named(k) if k.parts().ways.contains(w));
        let mut printed = self.db.base_of(&self.objects[&id]).keywords.iter().filter(of);
        printed.all(|k| now.keywords.contains(k))
    }

    fn right_time(&self, p: PlayerId, id: ObjectId, w: &CastWay) -> bool {
        let look = self.as_cast(p, id, w);
        if w.at_sorcery_speed {
            return self.sorcery_timing(p);
        }
        let here = self.defined.get(&id).is_some_and(|c| c.has(&Keyword::Flash));
        w.chars.is(CardType::Instant)
            || w.flash
            || w.chars.has(&Keyword::Flash)
            || here && w.face_down.is_none()
            || self.sorcery_timing(p)
            || self.acting_for(p).any(|(s, c)| {
                let of = |a: &Ability| matches!(a, Ability::CastAsInstant(f) if look.matches(id, f, Pov::new(p, s)));
                c.abilities.iter().any(|a| of(a))
            })
    }

    fn can_pay_for(&self, p: PlayerId, id: ObjectId, w: &CastWay) -> bool {
        let look = self.as_cast(p, id, w);
        let mut ctx = EffectCtx::new(id, p);
        ctx.cast.any_mana = w.any_mana;
        ctx.cast.way = w.name.clone();
        ctx.cast.costs_x = w.mana.x > 0 || uses_x(&w.costs);
        ctx.cast.costs_c = w.mana.asks_for_colorless();
        let all = look.open_x(&ctx, &w.costs, w.fits, |ctx| look.body_possible(&w.body, ctx));
        if all.is_empty() {
            // "If the gift was promised, instead ..." can have other targets.
            let ctx = ctx.with_x(w.fits.trailing_zeros());
            return !w.extras.is_empty() && self.can_pay_with(p, look, w, &ctx, false);
        }
        all.into_iter()
            .any(|x| self.can_pay_with(p, look, w, &ctx.with_x(x), true))
    }

    /// The same for one X. `possible` says whether there are targets for it.
    fn can_pay_with(&self, p: PlayerId, look: Look, w: &CastWay, ctx: &EffectCtx, possible: bool) -> bool {
        let bill = Bill {
            x_known: possible,
            ..Bill::new(look, ctx, Purpose::Spell)
        };
        let price = |ctx: &EffectCtx| {
            let aims = || look.open_aims(&w.body, ctx);
            self.adjusted_cost(look, ctx, w.mana.with_x(ctx.x), Priced::Spell, &aims)
        };
        let Price { mana, plus, .. } = price(ctx);
        // Paying something else can make it cheaper.
        let extras = w.extras.iter().filter(|e| e.any_number);
        let cheaper = |costs: &[Cost], more: &Costs| {
            extras.clone().any(|extra| {
                let (mut ctx, mut costs) = (ctx.clone(), costs.to_vec());
                for n in 1..1000 {
                    costs.extend(extra.cost.rest().cloned());
                    ctx.cast.paid = vec![(extra.name.clone(), n)];
                    let now = price(&ctx).mana;
                    let bill = Bill { ctx: &ctx, ..bill };
                    if !self.payable(&bill, &ManaCost::default(), &costs, &[]) {
                        return false;
                    }
                    if now.mana_value() < mana.mana_value() && self.payable(&bill, &now.plus(&more.mana()), &costs, &[])
                    {
                        return true;
                    }
                }
                false
            })
        };
        // "Spend this mana only to cast kicked spells."
        let with_extra = |extra: &OptionalCost, costs: &[Cost], more: &Costs| {
            if extra.any_number || possible && !self.mana_asks_for(p, &extra.name) {
                return false;
            }
            let (mut ctx, mut costs) = (ctx.clone(), costs.to_vec());
            costs.extend(extra.cost.rest().cloned());
            ctx.cast.paid = vec![(extra.name.clone(), 1)];
            if !possible && !look.body_possible(&w.body, &ctx) {
                return false;
            }
            let mana = price(&ctx).mana.plus(&extra.cost.mana()).plus(&more.mana());
            self.payable(&Bill { ctx: &ctx, ..bill }, &mana.with_x(0), &costs, &[])
        };
        let payable = |more: &Costs| {
            let costs: Vec<Cost> = w.costs.iter().chain(&plus).chain(more.rest()).cloned().collect();
            possible && (self.payable(&bill, &mana.plus(&more.mana()), &costs, &[]) || cheaper(&costs, more))
                || w.extras.iter().any(|extra| with_extra(extra, &costs, more))
        };
        // At least one mode has to be paid for (rule 702.172a).
        let modes = &w.body.modes;
        let no_cost = Costs::default();
        match look.fewest_modes(&w.body, ctx) > 0 && modes.iter().any(|m| m.cost.is_some()) {
            true => modes
                .iter()
                .any(|m| look.targets_possible(&m.targets, ctx) && payable(m.cost.as_ref().unwrap_or(&no_cost))),
            false => payable(&no_cost),
        }
    }

    /// Lands that can be played now: from the hand, or from elsewhere if
    /// something allows it.
    pub(crate) fn land_choices(&self, p: PlayerId) -> Vec<Choice> {
        let mut out = vec![];
        if !self.sorcery_timing(p) || self.player(p).lands_played >= self.land_limit(p) {
            return out;
        }
        for id in self.player(p).hand.iter().copied().chain(self.cards_elsewhere(p)) {
            let o = &self.objects[&id];
            let allowed = match o.zone {
                Zone::Hand if o.owner == p => vec![Allowed::default()],
                _ => self.allowed(p, id),
            };
            if !allowed.is_empty() {
                out.extend(self.as_land(p, id, &allowed));
            }
        }
        out
    }

    /// The choices to play a card as a land. Without `allowed` with any face.
    pub(crate) fn as_land(&self, p: PlayerId, id: ObjectId, allowed: &[Allowed]) -> Vec<Choice> {
        let o = &self.objects[&id];
        let mut sides = self.playable_sides(o);
        let lands = |a: &Allowed| !a.only_cast && a.face_down != Some(true);
        let fits = |s: &u8| allowed.iter().any(|a| lands(a) && a.side.is_none_or(|x| x == *s));
        sides.retain(|s| allowed.is_empty() || fits(s));
        let choice = |side: u8| {
            let (card, whole) = (o.card.on_side(side), side == 0);
            let face = self.db.card(card);
            let forbidden = || {
                let look = self.look_as(p, id, self.db.base(card));
                self.land_forbidden(p, id, if whole { self.look() } else { look })
            };
            (face.is(CardType::Land) && !forbidden()).then(|| match side {
                0 => Choice::PlayLand(id),
                _ => Choice::PlayLandAs {
                    object: id,
                    side,
                    name: face.name.clone(),
                },
            })
        };
        sides.into_iter().filter_map(choice).collect()
    }
}
