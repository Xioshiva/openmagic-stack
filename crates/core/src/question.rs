//! Decisions as questions.

use crate::card::{Cost, Costs, Effect, Topic, Value};
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::{Game, Task};
use crate::saying::{all_to_pay, done_to_pay, so_many, to_pay};
use crate::types::*;

fn if_not(no: Option<String>) -> String {
    no.map_or(String::new(), |no| format!(" If not, {no}."))
}

/// The first letter as at the beginning of a sentence.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

impl Game {
    /// What the player is being asked, in plain English, for menus and language
    /// models. Goes with [`Game::describe`], and is only meant for the player
    /// who decides.
    pub fn question(&self, d: &Decision) -> String {
        if let Some(g) = &self.subgame {
            return g.question(d);
        }
        let text = self.plain_question(d);
        match d.acts_for {
            Some(p) => format!("For {p}: {text}"),
            None => text,
        }
    }

    fn plain_question(&self, d: &Decision) -> String {
        let name = |o: &ObjectId| self.name_for(d.player, *o);
        let target = |t: &Target| match t {
            Target::Player(p) => p.to_string(),
            Target::Object(o) => format!("{} #{}", name(o), o.0),
        };
        // " for Fireball", while it is cast or used.
        let for_what = || match self.waits_for(d) {
            Some(Task::Cast(c)) => format!(" for {}", name(&c.ctx.source)),
            _ => String::new(),
        };
        match &d.kind {
            DecisionKind::Mulligan { .. } => "Keep this hand?".into(),
            DecisionKind::Priority => "What do you do?".into(),
            DecisionKind::ChooseMode => format!("Choose a mode{}.", for_what()),
            DecisionKind::PayExtra { name: what, cost } => self.ask_for_more(d, what, cost),
            DecisionKind::ChooseCost { costs } => format!("Which cost do you pay: {}?", costs.join(", or ")),
            DecisionKind::PayWith { cost } => {
                let (said, so_far) = match self.waits_for(d) {
                    Some(Task::Cast(c)) => c.being_paid().map_or((None, 0), |(c, n)| (Some(to_pay(c)), n)),
                    _ => (None, 0),
                };
                let cost = said.filter(|c| !c.is_empty()).unwrap_or_else(|| cost.clone());
                match so_far {
                    0 => format!("Choose what to use: {cost}."),
                    n => format!("Choose what to use, {n} so far: {cost}."),
                }
            }
            DecisionKind::MayPay { source, cost, pay, .. } => {
                let done = || {
                    let (effects, times) = done_to_pay(pay)?;
                    let ctx = EffectCtx::new(*source, d.player);
                    let words = self.say_effects(effects, &ctx, (d.player, d.player), None)?;
                    Some(if times > 1 {
                        format!("{words}, {times} times")
                    } else {
                        words
                    })
                };
                let words = Some(all_to_pay(pay)).filter(|p| !p.is_empty()).or_else(done);
                match self.say_payment(d) {
                    (None, None) => format!("Pay for {}: {}?", name(source), words.unwrap_or_else(|| cost.clone())),
                    (yes, no) => {
                        let yes = yes.map_or(String::new(), |yes| format!(" to {yes}"));
                        let pay = words.unwrap_or("pay its cost".into());
                        format!("{}: {pay}{yes}?{}", name(source), if_not(no))
                    }
                }
            }
            DecisionKind::ChooseX => format!("Choose X{}.", for_what()),
            DecisionKind::ChooseTarget { source, .. } => format!("Choose a target for {}.", name(source)),
            DecisionKind::PayMana { cost, life: 0 } => format!("Pay {cost}."),
            DecisionKind::PayMana { cost, life } => format!("Pay {cost}. Paying automatically costs {life} life."),
            DecisionKind::DeclareAttackers => "Declare attackers, one at a time.".into(),
            DecisionKind::DeclareBlockers => "Declare blockers, one at a time.".into(),
            DecisionKind::PutIntoPile { creature, piles } => format!(
                "Which of the {piles} piles does {} go into (0 for none)? Chance says which attacker each pile blocks.",
                name(creature)
            ),
            DecisionKind::UseManaAbility { object } => format!("Which mana ability of {} do you use?", name(object)),
            DecisionKind::AssignDamage {
                attacker,
                to,
                remaining,
            } => format!(
                "{} has {remaining} damage left. How much goes to {}?",
                name(attacker),
                target(to)
            ),
            DecisionKind::Divide {
                target: t, remaining, ..
            } => format!("{remaining} left to divide. How much for {}?", target(t)),
            DecisionKind::ChooseCounters { object, moved, .. } => {
                let only = matches!(d.options.first(), Some(Choice::Number(_)));
                let what = if only { "How many counters" } else { "Which counter" };
                match moved {
                    Some(to) => format!("{what} of {} do you move to {}?", name(object), name(to)),
                    None => format!("{what} of {} do you remove?", name(object)),
                }
            }
            DecisionKind::Pick { source, left, then } => {
                let more = if *left > 1 {
                    format!(", up to {left} more")
                } else {
                    String::new()
                };
                let (who, ctx) = ((d.player, d.player), EffectCtx::new(*source, d.player));
                let first = d.options.iter().find_map(|c| match c {
                    Choice::Object(o) => Some(self.battlefield.contains(o)),
                    _ => None,
                });
                let chosen = Some(first.unwrap_or(false));
                let (what, which) = match self.waits_for(d) {
                    Some(Task::Select(s)) => self.say_picks(s),
                    _ => (None, None),
                };
                let mut text = match what {
                    Some(what) => format!("Choose {what} for {}{more}", name(source)),
                    None => format!("Choose for {}{more}", name(source)),
                };
                if let Some(which) = which {
                    text += &format!(", {which}");
                }
                if let Some(then) = self.say_effects(&then[..then.len().min(2)], &ctx, who, chosen) {
                    text += &format!(": {then}");
                }
                text + "."
            }
            DecisionKind::Vote {
                source, no_vote: true, ..
            } => match d.options.first() {
                Some(Choice::Number(_)) => format!("Choose a number for {}.", name(source)),
                _ => format!("Choose one for {}.", name(source)),
            },
            DecisionKind::Vote { source, player, .. } if *player == d.player => format!("Vote for {}.", name(source)),
            DecisionKind::Vote { source, player, .. } => format!("How does {player} vote for {}?", name(source)),
            DecisionKind::WhichNext { source, .. } => format!("Which one is next for {}?", name(source)),
            DecisionKind::InsteadOfDraw { .. } => "You would draw a card. What do you do instead?".into(),
            DecisionKind::InsteadOfLosing { .. } => "You would lose the game. What happens instead?".into(),
            DecisionKind::ChoosePile { source, piles, .. } => {
                let pile = |ids: &Vec<ObjectId>| match ids.len() {
                    0 => "nothing".into(),
                    _ => ids.iter().map(&name).collect::<Vec<_>>().join(", "),
                };
                let (a, b) = (pile(&piles[0]), pile(&piles[1]));
                format!("Which pile do you choose for {}: {a}; or {b}?", name(source))
            }
            DecisionKind::ChooseDoor { source } => format!("Which door do you choose for {}?", name(source)),
            DecisionKind::Look { source } => format!("{} shows you these cards.", name(source)),
            DecisionKind::SearchToo { source } => format!("Search a library as well for {}?", name(source)),
            DecisionKind::Proliferate => "Choose what gets another counter of each kind that it has.".into(),
            DecisionKind::Choose { source, flips, .. } if !flips.is_empty() => {
                let first = &flips[0];
                let mut text = format!(
                    "{}: {} coins were flipped, {} of them good. Which result counts?",
                    name(source),
                    first.coins,
                    first.good
                );
                if flips.len() > 1 {
                    let more = flips[1..].iter().map(|f| format!("{} of {}", f.good, f.coins));
                    text += &format!(" Good ones in the next: {}.", more.collect::<Vec<_>>().join(", "));
                }
                text
            }
            DecisionKind::Choose { source, topic, .. } => {
                let what = match topic {
                    Topic::Color => "a colour",
                    Topic::CreatureType => "a creature type",
                    Topic::LandType => "a land type",
                    Topic::CardType => "a card type",
                    Topic::Name => "a card name",
                    Topic::Player => "a player",
                    Topic::Number => "a number",
                    Topic::Word => "one",
                    Topic::OldWord => "the word that is replaced",
                    Topic::NewWord => "the word that takes its place",
                };
                format!("Choose {what} for {}.", name(source))
            }
            DecisionKind::ChooseCopy { object } => format!("Choose what {} copies.", name(object)),
            DecisionKind::OrderTriggers => "Which trigger goes on the stack next? The last one resolves first.".into(),
            DecisionKind::OrderReplacements { .. } => "Which effect changes the damage first?".into(),
            DecisionKind::Discard => self.say_loss(d, "Discard", "card"),
            DecisionKind::Sacrifice => self.say_loss(d, "Sacrifice", &self.type_of_all(d)),
            DecisionKind::Search => "Choose a card you found.".into(),
            DecisionKind::ChooseToManifest => "Which card do you manifest? The other goes to your graveyard.".into(),
            DecisionKind::ToBottom => {
                "Choose a card for the bottom of your library; the last one ends up lowest.".into()
            }
            DecisionKind::ToGraveyard => "Choose a card for your graveyard.".into(),
            DecisionKind::OrderTop { bottom: false } => "Put these back; the last one ends up on top.".into(),
            DecisionKind::OrderTop { bottom: true } => {
                "Put these on the bottom of the library; the last one ends up above the others.".into()
            }
            DecisionKind::RingBearer => "The Ring tempts you. Which creature is your Ring-bearer?".into(),
            DecisionKind::Venture { enter: true } => "Which dungeon do you enter?".into(),
            DecisionKind::Venture { enter: false } => "Which room do you go to?".into(),
            DecisionKind::LeaveTapped => "Which of these stay tapped?".into(),
            DecisionKind::FirstTurn => "Who takes the first turn?".into(),
            DecisionKind::Companion => {
                "Which companion do you show? You can put it into your hand for {3} later.".into()
            }
            DecisionKind::Conspiracy => "Which conspiracy do you start the game with?".into(),
            DecisionKind::Assist { spell } if matches!(d.options[0], Choice::Number(_)) => {
                format!("How much mana do you pay for {}?", name(spell))
            }
            DecisionKind::Assist { spell } => format!("Who may help to pay for {}?", name(spell)),
            DecisionKind::SaveIt { object } => format!("What happens instead of destroying {}?", name(object)),
            DecisionKind::KeepLegend => "Which one do you keep?".into(),
            DecisionKind::LastExiled { source } => format!("Which card is the last one that {} exiled?", name(source)),
            DecisionKind::AttachTo { aura } => format!("What does {} attach to?", name(aura)),
            DecisionKind::MergeOnTop { spell, with } => {
                format!(
                    "Put {} on top of {}? It goes under it if you say no.",
                    name(spell),
                    name(with)
                )
            }
            DecisionKind::May { source, effects, .. } => match self.say_offer(d, *source, effects) {
                (Some(yes), no) => format!("{}: {yes}?{}", name(source), if_not(no)),
                _ => format!("Use the effect of {}?", name(source)),
            },
            DecisionKind::PayToSave { item, cost, pay } => {
                let words = Some(all_to_pay(pay)).filter(|w| !w.is_empty());
                let pay = words.unwrap_or_else(|| cost.clone());
                format!("{} so {} is not countered?", capital(&pay), name(item))
            }
            DecisionKind::ChooseMana => "Which mana do you add?".into(),
            DecisionKind::OntoLibrary { object } => {
                let card = name(object);
                format!("{card} goes to the graveyard. Put it on top of its owner's library instead?")
            }
            DecisionKind::InsteadOfGraveyard { object } => {
                format!("What happens instead of putting {} into a graveyard?", name(object))
            }
            DecisionKind::CommandZone { object, to } => {
                let card = name(object);
                let place = match to {
                    Zone::Graveyard => "the graveyard".into(),
                    Zone::Library => "the library".into(),
                    to => format!("{to:?}").to_lowercase(),
                };
                format!("{card} goes to {place}. Put it into the command zone instead?")
            }
            DecisionKind::FormBands => "Which creatures attack together as a band?".into(),
            DecisionKind::AttackWhat { attacker } => format!("What does {} attack?", name(attacker)),
            DecisionKind::Splice { onto } => format!("Splice a card onto {}?", name(onto)),
            DecisionKind::ChooseSticker { source } => format!("Put a sticker on something for {}?", name(source)),
            DecisionKind::KeepStickers => "Which of these cards keeps the stickers?".into(),
            DecisionKind::StickOn { sticker } => format!("What do you put the {sticker} on?"),
            DecisionKind::PlaceWord { object } => format!("What is {} called with the new word?", name(object)),
            DecisionKind::ChangeRoll { source, player, rolls } => {
                let rolls: Vec<String> = rolls.iter().map(|n| n.to_string()).collect();
                format!(
                    "{player} rolled {}. Change that with {}?",
                    rolls.join(", "),
                    name(source)
                )
            }
            DecisionKind::MayCast { objects, free } => {
                let free = if *free { " for free" } else { "" };
                match &objects[..] {
                    [object] => {
                        let known = || self.known_card(d.player, *object);
                        let (verb, free) = match d.options[0] {
                            Choice::PlayLand(_) | Choice::PlayLandAs { .. } => ("Play", ""),
                            _ => ("Cast", free),
                        };
                        let what = self.other_face_to_cast(*object).or_else(known);
                        let price = self.say_price(d, *object);
                        format!(
                            "{verb} {}{free}?{price}",
                            what.map_or_else(|| name(object), String::from)
                        )
                    }
                    _ => format!("Which card do you cast{free}?"),
                }
            }
            DecisionKind::NewTarget { item, old } => {
                format!("Choose a new target for {} instead of {}.", name(item), target(old))
            }
        }
    }

    /// "Pay {3} for kicker?", "Sacrifice a creature for casualty?"
    fn ask_for_more(&self, d: &Decision, what: &str, cost: &str) -> String {
        // "kicker {G}" is one of two, and the cost says which.
        let what = what.split([' ', '#']).next().filter(|w| *w == "kicker").unwrap_or(what);
        let what = what.split(" #").next().unwrap_or_default();
        let costs = match self.waits_for(d) {
            Some(Task::Cast(c)) => c.extra().map(all_to_pay),
            _ => None,
        };
        let pay = || format!("pay {}", cost.strip_prefix("pay ").unwrap_or(cost));
        let costs = costs.filter(|c| !c.is_empty()).unwrap_or_else(pay);
        // Nobody has a name for these, they are only there for the card itself.
        let what = match what {
            "additional" | "more" | "gift" | "red" | "green" => String::new(),
            what if what.contains(' ') => String::new(),
            what => format!(" for {what}"),
        };
        if matches!(d.options[0], Choice::Number(_)) {
            return format!("How often do you {costs}{what}?");
        }
        format!("{}{what}?", capital(&costs))
    }

    /// What casting this costs, if an effect says so instead of the card.
    fn say_price(&self, d: &Decision, id: ObjectId) -> String {
        let Some(Task::MayCast(offer)) = self.waits_for(d) else {
            return String::new();
        };
        let Some(costs) = &offer.cost else {
            return String::new();
        };
        let n = |v: &Value| Value::N(self.look().value(v, &EffectCtx::new(id, offer.player)));
        let known = |c: &Cost| match c {
            Cost::PayLife(v) => Cost::PayLife(n(v)),
            Cost::PayCounters { kind, count } => Cost::PayCounters {
                kind: kind.clone(),
                count: n(count),
            },
            c => c.clone(),
        };
        let costs = all_to_pay(&Costs(costs.0.iter().map(known).collect()));
        if costs.is_empty() {
            return costs;
        }
        format!(" To do that, {costs}.")
    }

    /// What is waiting for the answer to this, if it is what is asked now.
    fn waits_for(&self, d: &Decision) -> Option<&Task> {
        self.agenda.last().filter(|_| self.pending.as_ref() == Some(d))
    }

    /// "Discard 2 cards.", or what is sacrificed: one at a time is asked for.
    fn say_loss(&self, d: &Decision, verb: &str, thing: &str) -> String {
        let may_stop = d.options.contains(&Choice::Done);
        match self.waits_for(d) {
            Some(Task::Pick(p)) => {
                let left = p.max.saturating_sub(p.picked.len() as u32).max(1);
                so_many(verb, thing, left, !p.picked.is_empty(), may_stop)
            }
            Some(Task::Cast(c)) => {
                let (cost, n) = c.being_paid().map_or((String::new(), 0), |(c, n)| (to_pay(c), n));
                match n {
                    _ if cost.is_empty() => so_many(verb, thing, 1, false, may_stop),
                    0 => format!("{}.", capital(&cost)),
                    n => format!("{}, {n} so far.", capital(&cost)),
                }
            }
            _ => so_many(verb, thing, 1, false, may_stop),
        }
    }

    /// "creature", if everything that can be chosen is one, or "permanent".
    fn type_of_all(&self, d: &Decision) -> String {
        let all = d.options.iter().filter_map(|c| match c {
            Choice::Object(o) => self.cache.get(o),
            _ => None,
        });
        let all: Vec<_> = all.collect();
        let types = [
            CardType::Creature,
            CardType::Land,
            CardType::Artifact,
            CardType::Enchantment,
        ];
        let shared = types.iter().find(|t| all.iter().all(|c| c.is(**t)));
        shared.map_or("permanent".into(), |t| t.word())
    }

    /// What happens if somebody says yes, and what if they say no.
    fn say_offer(&self, d: &Decision, source: ObjectId, effects: &[Effect]) -> (Option<String>, Option<String>) {
        let who = (d.player, d.acts_for.unwrap_or(d.player));
        match self.waits_for(d) {
            Some(Task::May { ctx, yes, no, .. }) => self.say_both(ctx, yes, no, who),
            _ => self.say_both(&EffectCtx::new(source, who.1), effects, &[], who),
        }
    }

    /// The same for somebody who may pay.
    fn say_payment(&self, d: &Decision) -> (Option<String>, Option<String>) {
        let who = (d.player, d.acts_for.unwrap_or(d.player));
        match self.waits_for(d) {
            Some(Task::Cast(c)) => c
                .paying()
                .map_or((None, None), |p| self.say_both(&p.ctx, &p.then, &p.otherwise, who)),
            _ => (None, None),
        }
    }

    fn say_both(
        &self,
        ctx: &EffectCtx,
        yes: &[Effect],
        no: &[Effect],
        who: (PlayerId, PlayerId),
    ) -> (Option<String>, Option<String>) {
        let mut ctx = ctx.clone();
        if who.1 != ctx.controller {
            ctx.that_player = Some(who.1);
        }
        let say = |effects| self.say_effects(effects, &ctx, who, None);
        (say(yes), say(no))
    }

    /// The name of an object, unless it is in a hidden zone where `viewer`
    /// can't see it. They may know what a face-down card is.
    pub(crate) fn name_for(&self, viewer: PlayerId, id: ObjectId) -> String {
        let hidden = |zone| matches!(zone, Zone::Library | Zone::Hand | Zone::Outside);
        let secret = self.objects.get(&id).is_some_and(|o| hidden(o.zone));
        if secret && !self.is_arriving(id) && self.view(viewer).card(id).is_none() {
            return "a card".into();
        }
        self.known_name(viewer, id)
    }

    /// The card that lies face down here, for those who may look at it. Whoever
    /// plays it from exile plays it face up, so its name is enough.
    pub(crate) fn known_card(&self, viewer: PlayerId, id: ObjectId) -> Option<&str> {
        let o = self.objects.get(&id).filter(|o| o.face_down.is_some())?;
        self.knows(viewer, id).then(|| self.card_name(o.card.front()))
    }

    /// The name of an object, also of a face-down card for those who may look at it.
    pub(crate) fn known_name(&self, viewer: PlayerId, id: ObjectId) -> String {
        match self.known_card(viewer, id) {
            Some(name) => format!("{name} (face down)"),
            None => self.name(id),
        }
    }
}
