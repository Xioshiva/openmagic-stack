//! Decisions as questions.

use crate::card::Topic;
use crate::decision::*;
use crate::game::Game;
use crate::types::*;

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
        match &d.kind {
            DecisionKind::Mulligan { .. } => "Keep this hand?".into(),
            DecisionKind::Priority => "What do you do?".into(),
            DecisionKind::ChooseMode => "Choose a mode.".into(),
            DecisionKind::PayExtra { name: what, cost } => {
                let what = what.split(" #").next().unwrap_or_default();
                let cost = cost.strip_prefix("pay ").unwrap_or(cost);
                format!("Pay {cost} for {what}?")
            }
            DecisionKind::ChooseCost { costs } => format!("Which cost do you pay: {}?", costs.join(", or ")),
            DecisionKind::PayWith { cost } => format!("Choose what to use: {cost}."),
            DecisionKind::MayPay { source, cost, .. } => format!("Pay for {}: {cost}?", name(source)),
            DecisionKind::ChooseX => "Choose X.".into(),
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
            DecisionKind::Pick { source, left, .. } => {
                let more = if *left > 1 {
                    format!(", up to {left} more")
                } else {
                    String::new()
                };
                format!("Choose for {}{more}.", name(source))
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
            DecisionKind::ChooseCopy { .. } => "Choose what to copy.".into(),
            DecisionKind::OrderTriggers => "Which trigger goes on the stack next? The last one resolves first.".into(),
            DecisionKind::OrderReplacements { .. } => "Which effect changes the damage first?".into(),
            DecisionKind::Discard => "Discard a card.".into(),
            DecisionKind::Sacrifice => "Sacrifice a permanent.".into(),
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
            DecisionKind::AttachTo { aura } => format!("What does {} attach to?", name(aura)),
            DecisionKind::MergeOnTop { spell, with } => {
                format!(
                    "Put {} on top of {}? It goes under it if you say no.",
                    name(spell),
                    name(with)
                )
            }
            DecisionKind::May { source, .. } => format!("Use the effect of {}?", name(source)),
            DecisionKind::PayToSave { item, cost, .. } => {
                let cost = cost.strip_prefix("pay ").unwrap_or(cost);
                format!("Pay {cost} so {} is not countered?", name(item))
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
                format!("{card} goes to {to:?}. Put it into the command zone instead?")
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
                        match self.other_face_to_cast(*object).or_else(known) {
                            Some(name) => format!("{verb} {name}{free}?"),
                            None => format!("{verb} {}{free}?", name(object)),
                        }
                    }
                    _ => format!("Which card do you cast{free}?"),
                }
            }
            DecisionKind::NewTarget { item, old } => {
                format!("Choose a new target for {} instead of {}.", name(item), target(old))
            }
        }
    }

    /// The name of an object, unless it is in a hidden zone where `viewer`
    /// can't see it. They may know what a face-down card is.
    fn name_for(&self, viewer: PlayerId, id: ObjectId) -> String {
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
