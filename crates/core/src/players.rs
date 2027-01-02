//! What is different for a player: hexproof, more lands each turn, no maximum
//! hand size, what they can't do. Also emblems and other abilities that work
//! outside the battlefield.

use crate::builtin;
use crate::card::*;
use crate::chars::*;
use crate::copies::Copied;
use crate::db::sentences;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;
use std::sync::Arc;

/// What can be activated on the battlefield can be activated here as well.
fn from_command(a: Arc<Ability>) -> Arc<Ability> {
    match &*a {
        Ability::Activated(own) if own.from == Zone::Battlefield => Arc::new(Ability::Activated(Box::new(Activated {
            from: Zone::Command,
            ..(**own).clone()
        }))),
        _ => a,
    }
}

impl Object {
    /// What an emblem says about one of its abilities.
    pub(crate) fn noted_text(&self, ability: &Ability) -> Option<String> {
        let has = |m: &Modification| matches!(m, Modification::AddAbility(a) if **a == *ability);
        let all = &self.shown()?.except;
        let (at, words) = (all.iter().position(has)?, sentences(&self.note));
        match words.len() == all.len() {
            true => Some(words[at].into()),
            false => (all.len() == 1).then(|| self.note.clone()),
        }
    }
}

/// A rule for one player, and where it comes from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ruled {
    pub player: PlayerId,
    pub rule: PlayerRule,
    pub you: PlayerId,
    pub source: ObjectId,
    /// The effect that this is from, if it is not a permanent.
    pub lasting: Option<u64>,
    ctx: Option<Arc<EffectCtx>>,
}

impl Ruled {
    /// For what the rule does.
    pub fn ctx(&self) -> EffectCtx {
        let own = || EffectCtx::new(self.source, self.you);
        self.ctx.as_deref().cloned().unwrap_or_else(own)
    }

    pub fn pov(&self) -> Pov<'static> {
        Pov::new(self.you, self.source)
    }
}

impl<'a> Look<'a> {
    /// What changes the costs of this player's spells and abilities.
    pub(crate) fn cost_rules(&self, p: PlayerId) -> impl Iterator<Item = (&'a CostChange, EffectCtx)> + 'a {
        self.rules_of(p).filter_map(|r| match &r.rule {
            PlayerRule::ChangeCost(c) => Some((&**c, EffectCtx::new(r.source, r.you))),
            _ => None,
        })
    }

    /// The cards in this hand that are played with revealed, apart from a whole
    /// hand.
    pub(crate) fn cards_played_open(&self, p: PlayerId) -> Vec<ObjectId> {
        let hand = self.g.player(p).hand.iter().copied();
        let open =
            |id: &ObjectId, r: &Ruled| matches!(&r.rule, PlayerRule::Reveals(f) if self.matches(*id, f, r.pov()));
        hand.filter(|id| self.rules_of(p).any(|r| open(id, r))).collect()
    }

    pub(crate) fn rules_of(&self, p: PlayerId) -> impl Iterator<Item = &'a Ruled> + 'a {
        self.g.rules.iter().filter(move |r| r.player == p)
    }

    fn has_rule(&self, p: PlayerId, rule: &PlayerRule) -> bool {
        self.rules_of(p).any(|r| r.rule == *rule)
    }

    /// Whether a source of `by` can target this player.
    pub(crate) fn can_target_player(&self, p: PlayerId, source: ObjectId, by: PlayerId) -> bool {
        !self.g.player(p).lost
            && !self.has_rule(p, &PlayerRule::Shroud)
            && (p == by
                || !self.has_rule(p, &PlayerRule::Hexproof) && !self.player_hexproof_from(p, source)
                || self.has_rule(by, &PlayerRule::IgnoresHexproofOfOpponents))
            && !self.player_protected(p, source)
    }

    /// Whether this player can target the permanent as though it didn't have hexproof.
    pub(crate) fn ignores_hexproof(&self, p: PlayerId, id: ObjectId) -> bool {
        self.rules_of(p).any(|r| match &r.rule {
            PlayerRule::IgnoresHexproof(f) => self.matches(id, f, r.pov()),
            _ => false,
        })
    }

    /// The same for shroud.
    pub(crate) fn ignores_shroud(&self, p: PlayerId, id: ObjectId) -> bool {
        self.rules_of(p).any(|r| match &r.rule {
            PlayerRule::IgnoresShroud(f) => self.matches(id, f, r.pov()),
            _ => false,
        })
    }

    /// Whether this player can't target it, whatever with.
    pub(crate) fn cant_target(&self, p: PlayerId, id: ObjectId) -> bool {
        self.rules_of(p)
            .any(|r| matches!(&r.rule, PlayerRule::CantTarget(f) if self.matches(id, f, r.pov())))
    }

    fn player_hexproof_from(&self, p: PlayerId, source: ObjectId) -> bool {
        self.rules_of(p).any(|r| match &r.rule {
            PlayerRule::HexproofFrom(f) => self.matches(source, f, r.pov()),
            _ => false,
        })
    }

    pub(crate) fn player_protected(&self, p: PlayerId, source: ObjectId) -> bool {
        self.rules_of(p).any(|r| match &r.rule {
            PlayerRule::Protection(f) => self.matches(source, f, r.pov()),
            _ => false,
        })
    }
}

impl Game {
    // ---- Abilities that work outside the battlefield ----

    /// Emblems, and cards with abilities for the zone that they are in, with
    /// the abilities that work there.
    pub(crate) fn acting_elsewhere(&self) -> CharMap {
        let mut out = CharMap::new();
        let only_ability = |m| match m {
            Modification::AddAbility(a) => Some(a),
            _ => None,
        };
        let mut add = |o: &Object, abilities: Option<Vec<Arc<Ability>>>| {
            let mut c = self.db.base_of(o).clone();
            let c_ = Arc::make_mut(&mut c);
            c_.controller = o.owner;
            c_.abilities = abilities.unwrap_or(std::mem::take(&mut c_.abilities));
            out.insert(o.id, c);
        };
        for p in self.players.iter().filter(|p| !p.lost) {
            let emblems = p.command.iter().map(|id| &self.objects[id]);
            let acts = |o: &&Object| {
                let plots = || o.face_down.is_none() && self.is_conspiracy(o);
                o.is_emblem() || p.status.dungeon.is_some_and(|(id, _)| id == o.id) || plots()
            };
            emblems.filter(acts).for_each(|o| add(o, None));
        }
        if self.reaches {
            for o in self.objects.values().filter(|o| o.zone != Zone::Battlefield) {
                let here = |a: &Arc<Ability>| match &**a {
                    Ability::In { zone, ability } if *zone == o.zone => Some(ability.clone()),
                    _ => None,
                };
                let stuck = o.stickers.iter().flat_map(|s| self.sticker_effect(o.owner, s));
                let stuck: Vec<Arc<Ability>> = stuck.filter_map(only_ability).collect();
                let all = self.db.base_of(o).abilities.iter().chain(&stuck);
                let here: Vec<_> = all.filter_map(here).collect();
                if !here.is_empty() {
                    add(o, Some(here));
                }
            }
        }
        out
    }

    /// The same without the abilities that these cards have lost.
    pub(crate) fn kept(&self, mut acting: CharMap) -> CharMap {
        acting.retain(|id, c| {
            let Some(now) = self.defined.get(id) else { return true };
            let has = |a: &Arc<Ability>| {
                // Emblems and dungeons have theirs as they are.
                let is = |x: &Arc<Ability>| x == a || matches!(&**x, Ability::In { ability, .. } if ability == a);
                now.abilities.iter().any(is)
            };
            if !c.abilities.iter().all(has) {
                Arc::make_mut(c).abilities.retain(has);
            }
            !c.abilities.is_empty()
        });
        acting
    }

    /// Everything whose abilities work now, and who controls it.
    pub(crate) fn acting(&self) -> impl Iterator<Item = (ObjectId, &Arc<Characteristics>)> {
        self.cache.iter().chain(&self.beyond).map(|(id, c)| (*id, c))
    }

    pub(crate) fn acting_for(&self, p: PlayerId) -> impl Iterator<Item = (ObjectId, &Arc<Characteristics>)> {
        self.acting().filter(move |(_, c)| c.controller == p)
    }

    /// One of them.
    pub(crate) fn actor(&self, id: ObjectId) -> &Arc<Characteristics> {
        self.cache.get(&id).unwrap_or_else(|| &self.beyond[&id])
    }

    pub(crate) fn make_emblem(
        &mut self,
        owner: PlayerId,
        card: CardId,
        abilities: Vec<Arc<Ability>>,
        text: String,
    ) -> ObjectId {
        let id = self.new_object(card, owner, Zone::Command);
        let o = self.objects.get_mut(&id).unwrap();
        o.note = text;
        if !abilities.is_empty() {
            let except = abilities.into_iter().map(from_command).map(Modification::AddAbility);
            o.copies = Some(Arc::new(Copied::new(card, except.collect())));
        }
        self.players[owner.0 as usize].command.push(id);
        self.dirty = true;
        id
    }

    /// Effects of a permanent that leaves which go on until the turn ends.
    pub(crate) fn linger(&mut self, was: Option<&Characteristics>) {
        let Some(c) = was else { return };
        for a in &c.abilities {
            if matches!(&**a, Ability::Static(s) if s.lingers) {
                let id = self.make_emblem(c.controller, crate::builtin::EFFECT, vec![a.clone()], String::new());
                let passes = Some((Duration::EndOfTurn, self.turn));
                self.objects.get_mut(&id).unwrap().passes = passes;
            }
        }
    }

    // ---- Rules for players ----

    /// Not if it is only for a turn that comes later.
    pub(crate) fn acts_now(&self, f: &FloatingEffect) -> bool {
        match &f.until {
            Duration::NextTurnOf(p) => f.since < self.turn && self.is_about(p),
            _ => true,
        }
    }

    /// Whether these are the active player.
    pub(crate) fn is_about(&self, p: &Sel) -> bool {
        matches!(p, Sel::These(p) if p.contains(&Target::Player(self.active)))
    }

    pub(crate) fn rules_for_players(&self) -> Vec<Ruled> {
        let mut out = vec![];
        for (source, c) in self.acting() {
            for a in &c.abilities {
                self.rules_from(a, c.controller, source, &mut out);
            }
        }
        for f in self.floating.iter().filter(|f| self.acts_now(f)) {
            for &player in &f.players {
                out.extend(f.rules.iter().map(|rule| Ruled {
                    player,
                    rule: rule.clone(),
                    you: f.controller,
                    source: f.source,
                    lasting: Some(f.timestamp),
                    ctx: f.ctx.clone(),
                }));
            }
        }
        out
    }

    /// The rules that this ability stands for now.
    pub(crate) fn rules_from(&self, a: &Ability, you: PlayerId, source: ObjectId, out: &mut Vec<Ruled>) {
        let Ability::RulesFor { who, rules, condition } = a else {
            return;
        };
        let look = self.look();
        let ctx = look.plain_ctx(Pov::new(you, source));
        for player in look.players(who, &ctx) {
            let there = |c: &Condition| {
                let ctx = EffectCtx {
                    that_player: Some(player),
                    ..ctx.clone()
                };
                look.condition(c, &ctx)
            };
            if condition.as_ref().is_none_or(there) {
                out.extend(rules.iter().map(|rule| Ruled {
                    player,
                    rule: rule.clone(),
                    you,
                    source,
                    lasting: None,
                    ctx: None,
                }));
            }
        }
    }

    /// Whether an effect gives this player this rule, such as "can't lose".
    pub fn has_rule(&self, p: PlayerId, rule: &PlayerRule) -> bool {
        self.look().has_rule(p, rule)
    }

    pub(crate) fn any_rule(&self, p: PlayerId, test: impl Fn(&Ruled) -> bool) -> bool {
        !self.rules.is_empty() && self.look().rules_of(p).any(test)
    }

    /// `None` if there is no maximum. The later rule counts (rule 402.2).
    pub(crate) fn max_hand_size(&self, p: PlayerId) -> Option<u32> {
        let mut size = Some(self.config.max_hand_size as i32);
        for r in self.look().rules_of(p) {
            let n = |v: &Value| self.look().simple_value(v, r.pov());
            match &r.rule {
                PlayerRule::NoMaxHandSize => size = None,
                PlayerRule::MaxHandSize(v) => size = Some(n(v)),
                PlayerRule::ChangeHandSize(v) => size = size.map(|s| s + n(v)),
                _ => {}
            }
        }
        size.map(|s| s.max(0) as u32)
    }

    /// How many lands they can play in a turn (rule 305.2).
    pub(crate) fn land_limit(&self, p: PlayerId) -> u32 {
        let mut n = 1u32;
        for r in self.look().rules_of(p) {
            match r.rule {
                PlayerRule::CantPlayLands => return 0,
                PlayerRule::ExtraLands(more) => n = n.saturating_add(more),
                PlayerRule::AnyNumberOfLands => n = u32::MAX,
                _ => {}
            }
        }
        n
    }

    /// Whether an opponent's spell or ability tries to make a player do what it can't.
    pub(crate) fn spared(&self, p: PlayerId, what: Forced) -> bool {
        self.cause().is_some_and(|c| c.controller != p)
            && self.any_rule(
                p,
                |r| matches!(&r.rule, PlayerRule::CantBeMadeTo(all) if all.contains(&what)),
            )
    }

    /// Only what the player controls (rule 701.21a).
    pub(crate) fn can_sacrifice(&self, p: PlayerId, id: ObjectId) -> bool {
        let safe = |c: &Arc<Characteristics>| c.restricted(Restriction::CantBeSacrificed) || c.controller != p;
        !self.cache.get(&id).is_some_and(safe) && !self.spared(p, Forced::Sacrifice) && !self.spared_by_triggers(id)
    }

    /// Whether what happens now is a triggered ability of its controller that
    /// can't make them sacrifice or exile this.
    pub(crate) fn spared_by_triggers(&self, id: ObjectId) -> bool {
        let Some(c) = self.cache.get(&id) else { return false };
        self.cause()
            .is_some_and(|x| x.controller == c.controller && x.triggered)
            && self.any_rule(c.controller, |r| match &r.rule {
                PlayerRule::SparedByTriggers(f) => self.look().matches(id, f, r.pov()),
                _ => false,
            })
    }

    /// Whether something forbids playing this face of a land.
    pub(crate) fn land_forbidden(&self, p: PlayerId, id: ObjectId, look: Look) -> bool {
        self.any_rule(p, |r| match &r.rule {
            PlayerRule::CantPlay(what) => look.matches(id, what, r.pov()),
            _ => false,
        })
    }

    /// Whether something forbids casting this, which `look` shows as the spell
    /// that it would be.
    pub(crate) fn cast_forbidden(&self, p: PlayerId, id: ObjectId, look: Look) -> bool {
        self.split_second()
            || self.any_rule(p, |r| match &r.rule {
                PlayerRule::CantCast { what, from, limit, .. } => {
                    let ctx = EffectCtx {
                        that_player: Some(p),
                        ..EffectCtx::new(r.source, r.you)
                    };
                    (from.is_empty() || from.contains(&self.objects[&id].zone))
                        && look.matches(id, what, ctx.pov())
                        && limit.is_none_or(|n| self.spells_cast(p, what, r.pov()) >= n as usize)
                }
                PlayerRule::CastAsSorcery(what) => !self.sorcery_timing(p) && look.matches(id, what, r.pov()),
                _ => false,
            })
    }

    /// Spells like this that the player cast this turn.
    pub(crate) fn spells_cast(&self, p: PlayerId, what: &Filter, pov: Pov) -> usize {
        let cast = Trigger::CastsSpell {
            who: Who::Any,
            what: what.clone(),
            targets: None,
            copies: false,
        };
        let all = self.look().happened(&cast, pov).filter(|a| a.player == Some(p)).count();
        all
    }

    /// Whether something forbids activating abilities of this object.
    pub(crate) fn use_forbidden(&self, p: PlayerId, id: ObjectId, a: &Activated) -> bool {
        self.any_rule(p, |r| match &r.rule {
            PlayerRule::CantActivate {
                what,
                mana,
                cards,
                called,
                except_called,
            } => {
                let there = *cards || self.cache.contains_key(&id);
                let one = called.as_ref().is_none_or(|n| a.is_called(n));
                let other = except_called.as_ref().is_none_or(|n| !a.is_called(n));
                let fits = there && one && other && (*mana || !a.is_mana_ability());
                fits && self.look().matches(id, what, r.pov())
            }
            _ => false,
        })
    }

    /// Who decides something for this player: the one whose effect began last.
    pub(crate) fn decided_by(&self, player: PlayerId, rule: PlayerRule) -> PlayerId {
        let look = self.look();
        let rules = look.rules_of(player).filter(|r| r.rule == rule);
        let last = rules.max_by_key(|r| r.lasting);
        last.map(|r| r.ctx().controller)
            .filter(|p| !self.player(*p).lost)
            .unwrap_or(player)
    }

    /// Whether a rule for its controller says that this can't counter it.
    pub(crate) fn is_safe_on_stack(&self, id: ObjectId, controller: PlayerId, by: &EffectCtx) -> bool {
        let look = self.look();
        self.any_rule(controller, |r| match &r.rule {
            PlayerRule::SpellsCantBeCountered(what) => look.is_spell(id) && look.matches(id, what, r.pov()),
            PlayerRule::CantBeCountered { what, by: only } => {
                look.is_kind(what, Target::Object(id), r.pov())
                    && only.as_ref().is_none_or(|only| look.comes_from(by, only, r.pov()))
            }
            _ => false,
        })
    }

    pub(crate) fn attack_forbidden(&self, attacker: ObjectId, defender: Target) -> bool {
        let Some(p) = self.defending_player(defender) else {
            return true;
        };
        self.any_rule(p, |r| match &r.rule {
            PlayerRule::CantBeAttacked {
                by,
                planeswalkers,
                battles,
            } => {
                let near = match self.look().is_player_or_walker(defender) {
                    true => *planeswalkers,
                    false => *battles,
                };
                (near || defender.player().is_some()) && self.look().matches(attacker, by, r.pov())
            }
            _ => false,
        })
    }

    /// Whether an effect says that the legend rule does not count for this
    /// permanent, for this player.
    pub fn ignores_legend_rule(&self, p: PlayerId, id: ObjectId) -> bool {
        self.any_rule(p, |r| match &r.rule {
            PlayerRule::NoLegendRule(what) => self.look().matches(id, what, r.pov()),
            _ => false,
        })
    }

    /// Whether an effect makes it assign its combat damage as though nothing
    /// blocked it.
    pub(crate) fn hits_as_unblocked(&self, id: ObjectId) -> bool {
        self.controller(id).is_some_and(|p| {
            self.any_rule(p, |r| match &r.rule {
                PlayerRule::HitsAsUnblocked(what) => self.look().matches(id, what, r.pov()),
                _ => false,
            })
        })
    }

    pub(crate) fn cannot_be_prevented(&self, source: ObjectId, combat: bool) -> bool {
        self.rules.iter().any(|r| match &r.rule {
            PlayerRule::CantPreventDamage(from) => self.look().matches(source, from, r.pov()),
            PlayerRule::CantPreventCombatDamage(from) => combat && self.look().matches(source, from, r.pov()),
            _ => false,
        })
    }

    pub(crate) fn can_draw(&self, p: PlayerId) -> bool {
        self.may_draw(p) > 0
    }

    /// How many more cards they can draw this turn.
    pub(crate) fn may_draw(&self, p: PlayerId) -> usize {
        let limits = self.look().rules_of(p).filter_map(|r| match r.rule {
            PlayerRule::DrawLimit(n) => Some(n as usize),
            _ => None,
        });
        limits
            .min()
            .map_or(usize::MAX, |n| n.saturating_sub(self.cards_drawn(p)))
    }

    pub(crate) fn skips_step(&mut self, p: PlayerId, s: Step) -> bool {
        if self.has_rule(p, &PlayerRule::SkipStep(s)) {
            return true;
        }
        let skips = &mut self.players[p.0 as usize].skips;
        let at = skips.iter().position(|x| *x == s);
        if at.map(|at| skips.remove(at)).is_some() {
            return true;
        }
        let skips = &mut self.players[p.0 as usize].skips_now;
        let at = skips.iter().position(|x| *x == s);
        at.map(|at| skips.remove(at)).is_some()
    }

    /// Life that can be paid (rule 119.8).
    pub(crate) fn life_to_pay(&self, p: PlayerId) -> i32 {
        match self.has_rule(p, &PlayerRule::CantLoseLife) {
            true => 0,
            false => self.player(p).life,
        }
    }

    /// Unspent mana that stays.
    pub(crate) fn mana_kept(&self, p: PlayerId) -> Vec<ManaType> {
        let mine = self.look().rules_of(p);
        let kept = mine.filter_map(|r| match &r.rule {
            PlayerRule::KeepsMana(kinds) => Some(kinds),
            _ => None,
        });
        kept.flatten().copied().collect()
    }

    pub(crate) fn mana_becomes(&self, p: PlayerId) -> Option<ManaType> {
        let look = self.look();
        let mut mine = look.rules_of(p);
        mine.find_map(|r| match &r.rule {
            PlayerRule::ManaBecomes(kind) => Some(*kind),
            _ => None,
        })
    }

    pub(crate) fn set_life(&mut self, p: PlayerId, to: i32) {
        let now = self.player(p).life;
        if to > now {
            self.gain_life(p, (to - now) as u32);
        } else {
            self.lose_life(p, (now - to) as u32);
        }
    }

    /// Whether nothing stops this life total from becoming another one.
    fn life_can_become(&self, p: PlayerId, to: i32) -> bool {
        match to.cmp(&self.player(p).life) {
            std::cmp::Ordering::Less => !self.has_rule(p, &PlayerRule::CantLoseLife),
            std::cmp::Ordering::Equal => true,
            std::cmp::Ordering::Greater => self.can_gain_life(p),
        }
    }

    /// Nothing happens if one of them can't make the change (rule 701.12d).
    /// Says who lost life and how much.
    pub(crate) fn exchange_life(&mut self, a: PlayerId, b: PlayerId) -> Vec<(PlayerId, u32)> {
        let (x, y) = (self.player(a).life, self.player(b).life);
        if a == b || !self.life_can_become(a, y) || !self.life_can_become(b, x) {
            return vec![];
        }
        self.set_life(a, y);
        self.set_life(b, x);
        let loser = if x > y { (a, x) } else { (b, y) };
        vec![(loser.0, (loser.1 - self.player(loser.0).life).max(0) as u32)]
    }

    /// The same with the power or toughness of a creature (rule 701.12g).
    pub(crate) fn exchange_life_with(&mut self, p: PlayerId, id: ObjectId, toughness: bool, ctx: &EffectCtx) {
        let Some(c) = self.cache.get(&id).filter(|c| c.is_creature()) else {
            return;
        };
        let (life, now) = (self.player(p).life, if toughness { c.tough() } else { c.pow() });
        if !self.life_can_become(p, now) {
            return;
        }
        self.set_life(p, now);
        let life = Some(Value::N(life));
        let set = match toughness {
            true => Modification::SetPt(None, life),
            false => Modification::SetPt(life, None),
        };
        self.modify(vec![id], None, vec![set], Duration::Forever, ctx);
    }
}

impl Look<'_> {
    /// "With the same mana value as that spell" is about the one that it has now.
    fn settled_mana_values(&self, f: &Filter, ctx: &EffectCtx) -> Filter {
        let all = |v: &[Filter]| v.iter().map(|f| self.settled_mana_values(f, ctx)).collect();
        let now = |v: &Value| Box::new(Value::N(self.value(v, ctx)));
        match f {
            Filter::All(v) => Filter::All(all(v)),
            Filter::AnyOf(v) => Filter::AnyOf(all(v)),
            Filter::Not(f) => Filter::Not(Box::new(self.settled_mana_values(f, ctx))),
            Filter::ManaValueAtMost(v) => Filter::ManaValueAtMost(now(v)),
            Filter::ManaValueAtLeast(v) => Filter::ManaValueAtLeast(now(v)),
            _ => f.clone(),
        }
    }

    /// Rules with what was chosen written into them, for an effect that begins.
    pub(crate) fn settled_rule(&self, r: &PlayerRule, ctx: &EffectCtx) -> PlayerRule {
        let f = |f: &Filter| self.settled_filter(f, ctx.pov());
        let v = |v: &Value| Value::N(self.value(v, ctx));
        match r {
            PlayerRule::Protection(x) => PlayerRule::Protection(f(x)),
            PlayerRule::HexproofFrom(x) => PlayerRule::HexproofFrom(f(x)),
            PlayerRule::IgnoresHexproof(x) => PlayerRule::IgnoresHexproof(f(x)),
            PlayerRule::IgnoresShroud(x) => PlayerRule::IgnoresShroud(f(x)),
            PlayerRule::ChangeMana(m) => PlayerRule::ChangeMana(ManaChange {
                what: f(&m.what),
                into: self.mana_into(m, ctx.pov()),
                into_chosen: false,
                ..m.clone()
            }),
            PlayerRule::MaxHandSize(x) => PlayerRule::MaxHandSize(v(x)),
            PlayerRule::ChangeHandSize(x) => PlayerRule::ChangeHandSize(v(x)),
            PlayerRule::CantCast {
                what,
                from,
                limit,
                from_now,
            } => {
                let before = match from_now {
                    true => self.g.spells_cast(ctx.controller, what, ctx.pov()) as u32,
                    false => 0,
                };
                PlayerRule::CantCast {
                    what: self.settled_mana_values(&f(what), ctx),
                    from: from.clone(),
                    limit: limit.map(|n| n + before),
                    from_now: false,
                }
            }
            PlayerRule::CantPlay(x) => PlayerRule::CantPlay(f(x)),
            PlayerRule::Reveals(x) => PlayerRule::Reveals(f(x)),
            PlayerRule::TapsOthers { what, only } => PlayerRule::TapsOthers {
                what: f(what),
                only: only.clone(),
            },
            PlayerRule::MayAddCost { what, cost } => PlayerRule::MayAddCost {
                what: f(what),
                cost: cost.clone(),
            },
            PlayerRule::CastAsSorcery(x) => PlayerRule::CastAsSorcery(f(x)),
            PlayerRule::UntapsAtMost { what, count } => PlayerRule::UntapsAtMost {
                what: f(what),
                count: v(count),
            },
            PlayerRule::CantActivate {
                what,
                mana,
                cards,
                called,
                except_called,
            } => PlayerRule::CantActivate {
                what: f(what),
                mana: *mana,
                cards: *cards,
                called: called.clone(),
                except_called: except_called.clone(),
            },
            PlayerRule::SpellsCantBeCountered(x) => PlayerRule::SpellsCantBeCountered(f(x)),
            PlayerRule::CantBeCountered { what, by } => PlayerRule::CantBeCountered {
                what: what.clone(),
                by: by.as_ref().map(|x| Untargetable {
                    from: f(&x.from),
                    ..x.clone()
                }),
            },
            PlayerRule::CantBeAttacked {
                by,
                planeswalkers,
                battles,
            } => PlayerRule::CantBeAttacked {
                by: f(by),
                planeswalkers: *planeswalkers,
                battles: *battles,
            },
            PlayerRule::AttackCost(a) => PlayerRule::AttackCost(Box::new(AttackToll {
                toll: self.settled_toll(&a.toll, ctx),
                by: f(&a.by),
                ..(**a).clone()
            })),
            PlayerRule::BlockCost(t) => PlayerRule::BlockCost(self.settled_toll(t, ctx)),
            PlayerRule::HitsAsUnblocked(x) => PlayerRule::HitsAsUnblocked(f(x)),
            PlayerRule::NoLegendRule(x) => PlayerRule::NoLegendRule(f(x)),
            PlayerRule::ExiledUnlessCast(x) => PlayerRule::ExiledUnlessCast(f(x)),
            PlayerRule::ShuffledInsteadOfEntering { what, from } => PlayerRule::ShuffledInsteadOfEntering {
                what: f(what),
                from: from.clone(),
            },
            PlayerRule::CantEnter { what, from } => PlayerRule::CantEnter {
                what: f(what),
                from: from.clone(),
            },
            PlayerRule::ExiledInsteadOfGraveyard(x) => PlayerRule::ExiledInsteadOfGraveyard(f(x)),
            PlayerRule::CantTarget(x) => PlayerRule::CantTarget(f(x)),
            PlayerRule::CantBeTargetOf(x) => PlayerRule::CantBeTargetOf(Untargetable {
                from: f(&x.from),
                ..x.clone()
            }),
            PlayerRule::MustTarget(x) => PlayerRule::MustTarget(f(x)),
            PlayerRule::CantPreventDamage(x) => PlayerRule::CantPreventDamage(f(x)),
            PlayerRule::CantPreventCombatDamage(x) => PlayerRule::CantPreventCombatDamage(f(x)),
            PlayerRule::MayLookAt(x) => PlayerRule::MayLookAt(f(x)),
            PlayerRule::MayPlay(m) => PlayerRule::MayPlay(Arc::new(MayPlay {
                what: f(&m.what),
                ..(**m).clone()
            })),
            PlayerRule::ChangeCost(c) => PlayerRule::ChangeCost(Box::new(CostChange {
                spells: c.spells.as_ref().map(f),
                abilities: c.abilities.as_ref().map(f),
                targets: c.targets.as_ref().map(f),
                by: v(&c.by),
                times: v(&c.times),
                ..(**c).clone()
            })),
            PlayerRule::SpellsGain { what, gives, next } => PlayerRule::SpellsGain {
                what: f(what),
                gives: gives.clone(),
                next: *next,
            },
            r => r.clone(),
        }
    }
}

impl Object {
    pub(crate) fn is_emblem(&self) -> bool {
        self.card.front().0 >= builtin::EMBLEM.0
    }
}
