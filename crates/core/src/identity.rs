//! Colour identity (rule 903.4).

use crate::card::*;
use crate::layers::is_defining;
use crate::mana::ManaCost;
use crate::types::*;
use std::collections::BTreeSet;

impl CardDef {
    /// The colours a commander gives its deck, and that a card needs from it:
    /// every coloured mana symbol on the card, and the colours of basic land
    /// types. "Any colour" has no symbol and does not count.
    pub fn color_identity(&self) -> BTreeSet<Color> {
        let mut out = Symbols(self.colors.iter().flatten().copied().collect());
        self.cost.iter().for_each(|c| out.mana(c));
        self.additional_costs.iter().for_each(|c| out.cost(c));
        self.optional_costs.iter().for_each(|o| out.costs(&o.cost));
        for w in &self.ways {
            w.cost.iter().chain(&w.plus).for_each(|c| out.costs(c));
            w.spell.iter().for_each(|b| out.body(b));
        }
        for f in &self.faces {
            out.0.extend(f.color_identity());
        }
        self.keywords.iter().for_each(|k| out.keyword(k));
        self.spell.iter().for_each(|b| out.body(b));
        self.abilities.iter().for_each(|a| out.ability(a));
        let types = BASIC_LAND_TYPES
            .iter()
            .filter(|(t, _)| self.subtypes.iter().any(|s| s == t));
        out.0.extend(types.map(|(_, c)| *c));
        out.0
    }
}

struct Symbols(BTreeSet<Color>);

impl Symbols {
    fn mana(&mut self, c: &ManaCost) {
        self.0.extend(c.colors());
    }

    fn cost(&mut self, c: &Cost) {
        match c {
            Cost::Mana(c) => self.mana(c),
            Cost::OneOf(all) => all.iter().for_each(|c| self.costs(c)),
            _ => {}
        }
    }

    fn costs(&mut self, c: &Costs) {
        c.0.iter().for_each(|c| self.cost(c));
    }

    fn keyword(&mut self, k: &Keyword) {
        use Keyword::*;
        if let Named(k) = k {
            // Not what it stands for: extort has no colours of its own.
            k.cost.iter().for_each(|c| self.costs(c));
        }
        if let Ward(c) | Equip(c) | Cycling(c) | Morph(c) | Megamorph(c) | Disguise(c) = k {
            self.costs(c);
        }
    }

    fn cost_change(&mut self, c: &CostChange) {
        c.more.iter().chain(&c.less).for_each(|m| self.mana(m));
    }

    fn ability(&mut self, a: &Ability) {
        match a {
            Ability::Activated(a) => {
                a.cost.iter().for_each(|c| self.cost(c));
                a.costs.iter().for_each(|c| self.cost_change(c));
                self.body(&a.body);
            }
            Ability::ChangeCost(c) => self.cost_change(c),
            Ability::Triggered(t) => self.body(&t.body),
            Ability::Static(s) => {
                self.modifications(&s.gives);
                if is_defining(s) {
                    // It defines its own colours (rule 604.3).
                    let own = s.gives.iter().filter_map(|m| match m {
                        Modification::SetColors(c) => Some(c),
                        _ => None,
                    });
                    self.0.extend(own.flatten());
                }
            }
            Ability::AttackCost(a) => self.costs(&a.toll.cost),
            Ability::EntersAsCopy(c) => {
                self.modifications(&c.except);
                c.if_it.iter().for_each(|(_, more)| self.modifications(more));
                c.when_you_do.iter().for_each(|b| self.body(b));
            }
            Ability::AsTurnedFaceUp(effects)
            | Ability::AsTransforms(effects)
            | Ability::AsAttached(effects)
            | Ability::AsEnters(effects)
            | Ability::AsAttacks(effects)
            | Ability::AsDrawn { effects, .. }
            | Ability::OpeningHand { effects, .. }
            | Ability::InsteadOfDying { effects, .. }
            | Ability::InsteadOfDestroying { effects, .. }
            | Ability::InsteadOfUntapping { effects, .. }
            | Ability::AfterEntering { effects, .. }
            | Ability::AsResolves(effects) => self.effects(effects),
            Ability::RulesFor { rules, .. } => self.rules(rules),
            Ability::In { ability, .. } => self.ability(ability),
            _ => {}
        }
    }

    fn rules(&mut self, all: &[PlayerRule]) {
        for r in all {
            match r {
                PlayerRule::InsteadOfDraw(i) => self.effects(&i.effects),
                PlayerRule::MaySkipStep { effects, .. } | PlayerRule::MaySkipTurn { effects } => self.effects(effects),
                PlayerRule::MayDo { cost, effects } => {
                    self.costs(cost);
                    self.effects(effects);
                }
                PlayerRule::InsteadOfLosing(i) => self.effects(&i.effects),
                PlayerRule::ChangeCost(c) => self.cost_change(c),
                PlayerRule::AttackCost(a) => self.costs(&a.toll.cost),
                PlayerRule::BlockCost(t) => self.costs(&t.cost),
                PlayerRule::SpellsGain { gives, .. } => self.modifications(gives),
                PlayerRule::MayAddCost { cost, .. } => self.costs(&cost.cost),
                PlayerRule::MayPlay(m) => {
                    m.cost.iter().chain(&m.plus).for_each(|c| self.costs(c));
                    self.modifications(&m.gives);
                }
                _ => {}
            }
        }
    }

    fn modifications(&mut self, all: &[Modification]) {
        for m in all {
            match m {
                Modification::AddKeyword(k) => self.keyword(k),
                Modification::AddAbility(a) => self.ability(a),
                Modification::Combat(CombatRule::AttackCost(t) | CombatRule::BlockCost { toll: t, .. }) => {
                    self.costs(&t.cost)
                }
                _ => {}
            }
        }
    }

    fn body(&mut self, b: &Body) {
        self.effects(&b.effects);
        b.escalate.iter().for_each(|c| self.costs(c));
        for m in &b.modes {
            m.cost.iter().for_each(|c| self.costs(c));
            self.effects(&m.effects);
        }
    }

    fn effects(&mut self, all: &[Effect]) {
        for e in all {
            match e {
                Effect::AddMana { mana, .. } => {
                    let colors: BTreeSet<Color> = mana.iter().flat_map(|m| m.colors()).collect();
                    let any_color = mana.len() >= 5 && colors.len() == 5;
                    if !any_color {
                        self.0.extend(colors);
                    }
                }
                Effect::CounterUnlessPays { cost, .. } => self.costs(cost),
                Effect::Modify { gives, .. }
                | Effect::BecomeCopy { except: gives, .. }
                | Effect::CreateToken { except: gives, .. }
                | Effect::PutOntoBattlefield {
                    face_down: Some(gives), ..
                }
                | Effect::CreateCopy { except: gives, .. } => self.modifications(gives),
                Effect::MayPlay { cost: Some(c), .. } => self.costs(c),
                Effect::Action(a) => self.effects(a.effects()),
                Effect::WhenYouDo(b) => self.body(b),
                Effect::RulesFor { rules, .. } => self.rules(rules),
                Effect::Later { effects, .. }
                | Effect::ForEach { effects, .. }
                | Effect::Repeat { effects, .. }
                | Effect::CreateTogether(effects) => self.effects(effects),
                Effect::Emblem { abilities, .. } => abilities.iter().for_each(|a| self.ability(a)),
                Effect::Pay {
                    cost, then, otherwise, ..
                } => {
                    self.costs(cost);
                    self.effects(then);
                    self.effects(otherwise);
                }
                Effect::RollDice { dice, .. } => dice.results.iter().for_each(|r| self.effects(&r.effects)),
                Effect::FlipCoins { coins, .. } => {
                    self.effects(&coins.win);
                    self.effects(&coins.lose);
                }
                Effect::May { effects, otherwise, .. }
                | Effect::If {
                    then: effects,
                    otherwise,
                    ..
                } => {
                    self.effects(effects);
                    self.effects(otherwise);
                }
                _ => {}
            }
        }
    }
}
