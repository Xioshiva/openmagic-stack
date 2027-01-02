//! Combat with a trick in mind: what the cards in hand and the abilities on the table could do
//! once it is known who blocks whom.

use crate::mana;
use crate::rule_based::{could_hit_creatures, delays, price, spell_timing, RuleBot, When};
use crate::value::Eval;
use rules_core::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// An attacker and everything that blocks it.
pub type Fight = (ObjectId, Vec<ObjectId>);

/// A spell or an ability that can be used in the middle of a fight.
struct Trick<'a> {
    card: &'a CardView,
    body: &'a Body,
    cost: ManaCost,
    optional: &'a [OptionalCost],
    /// What it costs besides mana.
    costs: &'a [Cost],
    /// What a card is worth that is gone then, and an ability isn't.
    spell: bool,
}

/// Tries out fights that there could be.
pub struct Tricks<'a> {
    bot: &'a RuleBot,
    e: &'a Eval<'a>,
    all: Vec<Trick<'a>>,
    /// The game as it would be then.
    then: RefCell<PlayerView>,
    known: RefCell<HashMap<(PlayerId, Vec<Fight>), f32>>,
}

impl<'a> Tricks<'a> {
    /// `None` if this player has nothing of the kind.
    pub fn new(bot: &'a RuleBot, e: &'a Eval<'a>) -> Option<Self> {
        let mana = mana::available(e);
        let mut all = vec![];
        for card in &e.view.hand {
            let def = e.db.card(card.card);
            let (Some(body), Some(cost)) = (&def.spell, &def.cost) else {
                continue;
            };
            let instant = def.is(CardType::Instant) || def.keywords.contains(&Keyword::Flash);
            if instant && spell_timing(body, true) == When::Combat {
                all.push(Trick {
                    card,
                    body,
                    cost: cost.clone(),
                    optional: &def.optional_costs,
                    costs: &def.additional_costs,
                    spell: true,
                });
            }
        }
        for card in e.view.battlefield.iter().filter(|c| c.now.controller == e.you) {
            for (i, a) in card.now.abilities.iter().enumerate() {
                let Ability::Activated(a) = &**a else { continue };
                let slow = a.is_mana_ability() || a.sorcery_speed || a.is_loyalty();
                let taps = a.cost.contains(&Cost::Tap);
                let able = !taps || !card.tapped && !(card.sick && card.now.is_creature());
                let able = able
                    && a.condition
                        .as_ref()
                        .is_none_or(|c| e.with_source(Some(card)).condition(c));
                if !slow && able && !bot.enough(card, i) && spell_timing(&a.body, true) == When::Combat {
                    all.push(Trick {
                        card,
                        body: &a.body,
                        cost: a.mana_cost(),
                        optional: &[],
                        costs: &a.cost,
                        spell: false,
                    });
                }
            }
        }
        all.retain(|t| t.cost.with_x(0).mana_value() <= mana);
        (!all.is_empty()).then(|| Tricks {
            bot,
            e,
            all,
            then: RefCell::new(e.view.clone()),
            known: RefCell::default(),
        })
    }

    /// What the best of them adds if `foe` is attacked, or attacks, like this.
    pub fn add(&self, foe: PlayerId, fights: Vec<Fight>) -> f32 {
        if fights.is_empty() {
            return 0.0;
        }
        let key = (foe, fights);
        if let Some(v) = self.known.borrow().get(&key) {
            return *v;
        }
        let v = self.find(foe, &key.1);
        self.known.borrow_mut().insert(key, v);
        v
    }

    fn find(&self, foe: PlayerId, fights: &[Fight]) -> f32 {
        let now = self.e.view;
        let mut then = self.then.borrow_mut();
        then.step = Step::DeclareBlockers;
        if now.active == self.e.you {
            then.combat = fights
                .iter()
                .map(|(attacker, blockers)| AttackView {
                    attacker: *attacker,
                    defender: Target::Player(foe),
                    blockers: blockers.clone(),
                    blocked: !blockers.is_empty(),
                    min_blockers: 1,
                    max_blockers: None,
                    band: None,
                })
                .collect();
            for (c, old) in then.battlefield.iter_mut().zip(&now.battlefield) {
                let attacks = fights.iter().any(|f| f.0 == c.id) && !c.now.has(&Keyword::Vigilance);
                c.tapped = old.tapped || attacks;
            }
        } else {
            for a in &mut then.combat {
                if let Some((_, blockers)) = fights.iter().find(|f| f.0 == a.attacker) {
                    a.blockers.clone_from(blockers);
                    a.blocked = !blockers.is_empty();
                }
            }
        }
        let mut e = Eval::new(&then, self.e.db, self.e.you);
        e.shielded.clone_from(&self.e.shielded);
        e.borrowed.clone_from(&self.e.borrowed);
        let mana = mana::available(&e);
        e.spare = Some(mana);
        let each = self.all.iter().map(|t| {
            let base = t.cost.with_x(0).mana_value();
            if base > mana {
                return 0.0;
            }
            let mut e = e.with_source(Some(t.card));
            e.patient = t.spell && could_hit_creatures(t.body);
            let plan = self.bot.plan(&e, t.body, &t.cost, t.optional, mana);
            let all = t.cost.with_x(plan.x).mana_value() + plan.extra;
            let price = if t.spell { price(all) } else { 0.2 };
            plan.value + e.extra_costs(t.costs) - price - delays(&e, mana, all)
        });
        each.fold(0.0, f32::max)
    }
}

/// How much of what a trick would add counts when it isn't played yet.
pub const SHARE: f32 = 0.8;
