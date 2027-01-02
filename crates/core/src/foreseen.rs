//! How a fight would end if nobody did anything about it any more, for players
//! who are about to attack or block.

use crate::combat::Attacker;
use crate::decision::*;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use crate::Keyword;
use serde::Serialize;

/// See [`Game::foresee_fight`].
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Foreseen {
    /// Permanents that leave the battlefield, mostly creatures that die.
    pub gone: Vec<ObjectId>,
    /// Creatures that die or not, as somebody divides damage.
    pub may_go: Vec<ObjectId>,
    /// Attackers that a single creature could block and kill. Only known until
    /// blocks are declared.
    pub at_risk: Vec<ObjectId>,
    /// Everybody who is different after it.
    pub players: Vec<ForeseenPlayer>,
    /// Somebody would have to choose something, or it takes luck or a card that the
    /// player doesn't know. Then this is the fight without any triggered abilities.
    pub unsure: bool,
}

/// How a player is after the fight.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ForeseenPlayer {
    pub player: PlayerId,
    /// The combat damage that they are dealt.
    pub damage: u32,
    pub life: i32,
    pub poison: u32,
    /// They lose the game.
    pub lost: bool,
}

/// What divides its damage among these, and those of them that it could kill alone.
struct Divided {
    among: Vec<ObjectId>,
    mortal: Vec<ObjectId>,
}

/// More questions than that in one fight are an endless loop.
const MOST_QUESTIONS: usize = 2_000;

impl Game {
    /// How this fight ends if everybody passes from now on. `plan` holds what
    /// `viewer`, who is asked for attackers or blockers, has in mind: who attacks or
    /// blocks whom. It is empty for the fight as it stands.
    ///
    /// It is played on a copy in which everything that `viewer` can't see is
    /// guessed, so it never tells anything about that. Damage is divided in the usual
    /// way: enough for each in turn, and the rest to the player if it tramples.
    ///
    /// `None` if there is no fight, or the plan is not allowed.
    pub fn foresee_fight(&self, viewer: PlayerId, plan: &[(ObjectId, Target)]) -> Option<Foreseen> {
        if let Some(inner) = &self.subgame {
            return inner.foresee_fight(viewer, plan);
        }
        self.combat.as_ref()?;
        // The rules want to hear of all who block one attacker before they hear of another one.
        let mut order = plan.to_vec();
        order.sort_by_key(|(_, whom)| plan.iter().position(|(_, other)| other == whom));
        let plan = &order[..];
        let copy = self.guess_hidden(viewer, 0);
        let real = copy.clone().fight_to_the_end(viewer, plan);
        real.or_else(|| {
            // What is on the stack might ask something, too.
            let mut quiet = copy;
            quiet.quiet = true;
            quiet.waiting.clear();
            // Nothing resolves while triggers are put in order either, see `place_trigger`.
            if matches!(
                quiet.pending.as_ref()?.kind,
                DecisionKind::Priority | DecisionKind::OrderTriggers
            ) {
                quiet.stack.clear();
            }
            let seen = quiet.fight_to_the_end(viewer, plan)?;
            Some(Foreseen { unsure: true, ..seen })
        })
    }

    /// Plays on until combat damage was dealt. `None` if that takes a choice that
    /// nobody can foresee. Without triggers, chance doesn't matter.
    fn fight_to_the_end(mut self, viewer: PlayerId, plan: &[(ObjectId, Target)]) -> Option<Foreseen> {
        let before = (self.battlefield.clone(), self.players.clone());
        let (turn, rng) = (self.turn, self.rng.clone());
        // Face-down permanents are guessed, and what they do when they die is, too.
        let secret = |id: &ObjectId| self.objects[id].face_down.is_some() && !self.sees(viewer, *id);
        let secrets: Vec<ObjectId> = self.battlefield.iter().copied().filter(secret).collect();
        let mut events = vec![];
        for (creature, whom) in plan {
            let choice = match (&self.pending.as_ref()?.kind, *whom) {
                (DecisionKind::DeclareAttackers, defender) => Choice::Attack {
                    attacker: *creature,
                    defender,
                },
                (DecisionKind::DeclareBlockers, Target::Object(attacker)) => Choice::Block {
                    blocker: *creature,
                    attacker,
                },
                _ => return None,
            };
            events.extend(self.submit(&choice).ok()?);
        }
        let mut out = Foreseen::default();
        let mut divided: Vec<Divided> = vec![];
        let mut planning = !plan.is_empty();
        for _ in 0..MOST_QUESTIONS {
            let Some(d) = self.pending.clone() else { break };
            if self.turn != turn || !in_combat(self.step) {
                break;
            }
            let pending = |t: &Task| matches!(t, Task::Damage(_) | Task::DealDamage(_) | Task::AssignAgain);
            let dealt = self.step == Step::CombatDamage && !self.agenda.iter().any(pending);
            let done = d.options.iter().position(|o| *o == Choice::Done);
            let option = match &d.kind {
                DecisionKind::Priority if dealt => break,
                DecisionKind::Priority => d.options.iter().position(|o| *o == Choice::Pass)?,
                DecisionKind::DeclareAttackers if planning => done?,
                DecisionKind::DeclareBlockers if planning && d.player == viewer => {
                    planning = false;
                    done?
                }
                DecisionKind::DeclareBlockers => {
                    self.note_risks(d.whose(), &mut out.at_risk);
                    // Somebody has to block, and nobody knows how.
                    out.unsure |= done.is_none();
                    done.unwrap_or(0)
                }
                DecisionKind::DeclareAttackers | DecisionKind::FormBands => done.unwrap_or(0),
                DecisionKind::AssignDamage { attacker, to, .. } => {
                    if let (Target::Object(_), true) = (to, d.options.len() > 1) {
                        divided.extend(self.divides(*attacker));
                    }
                    0
                }
                // Whatever is chosen, it is gone from the fight.
                DecisionKind::CommandZone { .. }
                | DecisionKind::SaveIt { .. }
                | DecisionKind::InsteadOfGraveyard { .. } => 0,
                DecisionKind::OrderTriggers if dealt => break,
                DecisionKind::OrderTriggers => 0,
                // Something triggered after the last blow.
                _ if dealt => break,
                _ => d.options.iter().position(|o| *o == Choice::AutoPay)?,
            };
            if !matches!(d.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers) {
                planning = false;
            }
            events.extend(self.choose(option).ok()?);
        }
        let told = || secrets.iter().any(|id| !self.battlefield.contains(id)) || events.iter().any(shows_a_card);
        if !self.quiet && (self.rng != rng || told()) {
            return None;
        }
        Some(self.sum_up(out, &divided, &before.0, &before.1, &events))
    }

    fn sum_up(
        &self,
        mut out: Foreseen,
        divided: &[Divided],
        battlefield: &[ObjectId],
        players: &[Player],
        events: &[Event],
    ) -> Foreseen {
        let gone = |id: &ObjectId| !self.battlefield.contains(id);
        // A token that comes during the fight has no number yet that anybody knows.
        let known = |id: &ObjectId| battlefield.contains(id);
        out.gone = battlefield.iter().copied().filter(gone).collect();
        for d in divided.iter().filter(|d| !d.mortal.iter().all(gone)) {
            let open = d.among.iter().filter(|id| d.mortal.contains(id) && known(id));
            for id in open.filter(|id| !out.may_go.contains(id)).collect::<Vec<_>>() {
                out.may_go.push(*id);
            }
        }
        out.gone.retain(|id| !out.may_go.contains(id));
        out.at_risk
            .retain(|id| known(id) && !out.gone.contains(id) && !out.may_go.contains(id));
        for (now, old) in self.players.iter().zip(players) {
            let hits = events.iter().map(|e| match e {
                Event::Damage {
                    to,
                    amount,
                    combat: true,
                    ..
                } if *to == Target::Player(now.id) => *amount,
                _ => 0,
            });
            let one = ForeseenPlayer {
                player: now.id,
                damage: hits.fold(0, u32::saturating_add),
                life: now.life,
                poison: now.poison(),
                lost: now.lost && !old.lost,
            };
            if one.damage > 0 || one.lost || now.life != old.life || one.poison != old.poison() {
                out.players.push(one);
            }
        }
        out
    }

    /// The fighters among which this one divides its damage now.
    fn divides(&self, by: ObjectId) -> Option<Divided> {
        let fights: &[Attacker] = &self.combat.as_ref()?.attackers;
        let among: Vec<ObjectId> = match fights.iter().find(|a| a.id == by) {
            Some(a) => a.blockers.clone(),
            None => fights
                .iter()
                .filter(|a| a.blockers.contains(&by))
                .map(|a| a.id)
                .collect(),
        };
        let mortal = among.iter().copied().filter(|id| self.kills(by, *id)).collect();
        Some(Divided { among, mortal })
    }

    /// Whether all damage from this creature is enough for that one.
    fn kills(&self, by: ObjectId, whom: ObjectId) -> bool {
        let Some(c) = self.cache.get(&whom) else { return false };
        let power = self.combat_power(by);
        power > 0 && !c.has(&Keyword::Indestructible) && power >= self.lethal(by, whom, &[])
    }

    /// Adds the attackers that one creature of this player could block and kill alone.
    fn note_risks(&self, defending: PlayerId, out: &mut Vec<ObjectId>) {
        let attackers = self.combat.iter().flat_map(|c| &c.attackers);
        for a in attackers.filter(|a| a.defending == defending) {
            let alone = self.blockers_needed(a.id).0 <= 1;
            let falls = |b: ObjectId| {
                let first = self.strikes_first(a.id) && !self.strikes_first(b) && self.kills(a.id, b);
                self.can_block(b, a.id) && self.kills(b, a.id) && !first
            };
            if alone && !out.contains(&a.id) && self.controlled_by(defending).any(falls) {
                out.push(a.id);
            }
        }
    }
}

fn in_combat(s: Step) -> bool {
    use Step::*;
    matches!(
        s,
        BeginCombat | DeclareAttackers | DeclareBlockers | FirstStrikeDamage | CombatDamage
    )
}

/// Whether this depends on a card that somebody didn't know. Drawing one shows nothing.
fn shows_a_card(e: &Event) -> bool {
    match e {
        Event::Moved { from, to, .. } => *from == Zone::Library && *to != Zone::Hand,
        Event::Revealed { .. } | Event::Milled { .. } | Event::Searched { .. } | Event::TurnedFaceUp { .. } => true,
        _ => false,
    }
}
