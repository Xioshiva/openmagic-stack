//! What lands and other sources give, and what is missing.

use crate::value::{mana_value, Eval};
use rules_core::*;
use std::sync::Arc;

/// What something adds when it is tapped for mana.
#[derive(Default)]
pub struct Gives {
    /// All the alternatives together.
    pub each: ManaPool,
    /// The most at once.
    pub most: u32,
}

fn add(e: &Eval, list: &[Effect], out: &mut Gives) {
    for x in list {
        match x {
            Effect::AddMana { mana, of, times, .. } => {
                let times = match times {
                    Value::N(n) => *n,
                    v => e.number(v),
                };
                if times <= 0 {
                    continue;
                }
                for m in mana {
                    let m = m.as_mana();
                    out.each.add(&m);
                    out.most = out.most.max(m.total() * times as u32);
                }
                // Which colours isn't worked out.
                if of.is_some() {
                    (0..5).for_each(|i| out.each.0[i] += 1);
                    out.most = out.most.max(1);
                }
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => add(e, if e.condition(condition) { then } else { otherwise }, out),
            _ => {}
        }
    }
}

/// What this permanent or land gives, if it is untapped.
pub fn gives(e: &Eval, c: &CardView) -> Gives {
    let mut out = Gives::default();
    let here = e.with_source(Some(c));
    for a in &c.now.abilities {
        let Ability::Activated(a) = &**a else { continue };
        if a.is_mana_ability() && a.condition.as_ref().is_none_or(|c| here.condition(c)) {
            let mut one = Gives::default();
            add(&here, &a.body.effects, &mut one);
            out.each.add(&one.each);
            let price = a.mana_cost().mana_value();
            out.most = out.most.max(one.most.saturating_sub(price));
        }
    }
    out
}

/// Mana that the viewer could spend now.
pub fn available(e: &Eval) -> u32 {
    let ready = e.view.battlefield.iter().filter(|c| {
        let sick = c.sick && c.now.is_creature() && !c.now.has(&Keyword::Haste);
        c.now.controller == e.view.viewer && !c.tapped && !sick && !c.now.abilities.is_empty()
    });
    ready.map(|c| gives(e, c).most).sum::<u32>() + e.view.me().mana.total()
}

/// Whether a search for this finds a land.
pub fn is_land(f: &Filter) -> bool {
    match f {
        Filter::Type(CardType::Land) | Filter::Supertype(Supertype::Basic) => true,
        Filter::Subtype(t) => BASIC_LAND_TYPES.iter().any(|(b, _)| b == t),
        Filter::AnyOf(all) => !all.is_empty() && all.iter().all(is_land),
        Filter::All(all) => all.iter().any(is_land),
        _ => false,
    }
}

/// Whether a search for this is worth a card: for anything but a land it is, and for a land as
/// long as there are few, or not enough for the cards in hand.
pub fn wants_land(e: &Eval, what: &Filter) -> bool {
    let land = |c: &CardId| e.db.card(*c).is(CardType::Land);
    let mine = e.view.battlefield.iter().filter(|c| c.now.controller == e.you);
    let hand = || e.view.hand.iter().map(|c| c.card);
    let have = mine.filter(|c| c.now.is(CardType::Land)).count() + hand().filter(land).count();
    let most = hand().filter(|c| !land(c)).map(|c| mana_value(e.db.card(c))).max();
    !is_land(what) || have < 4 || have < most.unwrap_or(0) as usize
}

/// Which basic land types something like "a Forest or Plains card" names.
fn types(f: &Filter, out: &mut [bool; 5]) {
    match f {
        Filter::Subtype(t) => {
            if let Some(i) = BASIC_LAND_TYPES.iter().position(|(b, _)| b == t) {
                out[i] = true;
            }
        }
        Filter::Supertype(Supertype::Basic) => *out = [true; 5],
        Filter::AnyOf(all) => all.iter().for_each(|f| types(f, out)),
        // "Basic Forest card" is only a Forest.
        Filter::All(all) => {
            let mut named = [false; 5];
            let others = all.iter().filter(|f| !matches!(f, Filter::Supertype(_)));
            others.for_each(|f| types(f, &mut named));
            if named == [false; 5] {
                all.iter().for_each(|f| types(f, out));
            } else {
                (0..5).for_each(|i| out[i] |= named[i]);
            }
        }
        _ => {}
    }
}

/// The colours of the lands that this land can be exchanged for.
fn fetches(abilities: &[Arc<Ability>]) -> [bool; 5] {
    let mut out = [false; 5];
    for a in abilities {
        let Ability::Activated(a) = &**a else { continue };
        for x in &a.body.effects {
            if let Effect::Search {
                what,
                to: Zone::Battlefield,
                ..
            } = x
            {
                types(what, &mut out);
            }
        }
    }
    out
}

/// How much each colour is missing for the cards in hand.
pub fn need(e: &Eval) -> [f32; 6] {
    let mut have = [0u32; 6];
    for c in e.view.battlefield.iter().filter(|c| c.now.controller == e.view.viewer) {
        for (n, more) in have.iter_mut().zip(gives(e, c).each.0) {
            *n += more;
        }
    }
    let mut need = [0.0; 6];
    for c in &e.view.hand {
        if let Some(cost) = &e.db.card(c.card).cost {
            for (i, n) in cost.as_mana().0.iter().enumerate().take(5) {
                need[i] += *n as f32 / (1.0 + have[i] as f32 * have[i] as f32);
            }
        }
    }
    need
}

/// How well a land fits what is needed.
pub fn land(e: &Eval, c: &CardView, need: &[f32; 6], short: bool) -> f32 {
    let (each, types) = (gives(e, c).each.0, fetches(&c.now.abilities));
    let has = |i: usize| each[i] > 0 || i < 5 && types[i];
    let colors = (0..6).filter(|i| has(*i)).map(|i| 0.1 + need[i]).sum::<f32>();
    let tapped = e.db.card(c.card).abilities.iter().any(|a| match &**a {
        Ability::EntersWith(w) => w.tapped && w.condition.as_ref().is_none_or(|c| e.condition(c)),
        _ => false,
    });
    // Tapped ones come when the mana isn't needed.
    colors
        + match (tapped, short) {
            (true, true) => -1.0,
            (true, false) => 0.4,
            _ => 0.0,
        }
}

/// Whether this finds a land whose mana is used this turn.
pub fn at_once(e: &Eval, x: &Effect) -> bool {
    match x {
        Effect::Search {
            who,
            what,
            to: Zone::Battlefield,
            tapped: false,
            ..
        } => is_land(what) && e.players(who).contains(&e.you) && short(e),
        _ => false,
    }
}

/// Whether one more mana would be used this turn.
pub fn short(e: &Eval) -> bool {
    if e.you != e.view.viewer || e.view.active != e.you || !e.view.step.is_main() {
        return false;
    }
    let mana = available(e);
    let costs = || {
        let cards = e.view.hand.iter().map(|c| e.db.card(c.card));
        cards.filter(|d| !d.is(CardType::Land)).map(|d| mana_value(d))
    };
    costs().sum::<u32>() > mana && costs().any(|n| n <= mana + 1)
}

/// What the cards in hand that wait for the main phase after combat are worth, with this much
/// mana: the best of them together.
pub fn later(e: &Eval, mana: u32) -> f32 {
    if e.view.active != e.you || e.view.step >= Step::PostcombatMain {
        return 0.0;
    }
    // For each amount of mana the most that it can do.
    let mut best = vec![0.0f32; mana as usize + 1];
    for c in &e.view.hand {
        let d = e.db.card(c.card);
        let waits = d.is_permanent() && !d.is(CardType::Land) && !d.keywords.contains(&Keyword::Flash);
        let cost = mana_value(d) as usize;
        if !waits || cost > mana as usize || e.source.is_some_and(|s| s.id == c.id) {
            continue;
        }
        let worth = e.card(d);
        for m in (cost..best.len()).rev() {
            best[m] = best[m].max(best[m - cost] + worth);
        }
    }
    best[mana as usize]
}
