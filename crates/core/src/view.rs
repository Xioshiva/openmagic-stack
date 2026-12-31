//! What one player is allowed to see. Interfaces and bots should use this and
//! never the [`Game`] itself.

use crate::card::*;
use crate::chars::Characteristics;
use crate::decision::*;
use crate::event::*;
use crate::game::*;
use crate::mana::ManaPool;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardView {
    pub id: ObjectId,
    pub card: CardId,
    pub owner: PlayerId,
    pub zone: Zone,
    pub mana_cost: Option<String>,
    /// Name, types, power and so on, as they are now.
    pub now: Arc<Characteristics>,
    pub token: bool,
    pub tapped: bool,
    pub sick: bool,
    pub damage: u32,
    pub counters: BTreeMap<String, u32>,
    pub attached_to: Option<ObjectId>,
    pub text: String,
    /// Whether this card is somebody's commander.
    pub commander: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommanderView {
    pub card: CardId,
    /// What it is now, if the viewer may know.
    pub object: Option<ObjectId>,
    /// How often it was cast from the command zone. It costs {2} more for each.
    pub casts: u32,
    /// Combat damage it dealt to each player.
    pub damage: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StackView {
    pub id: ObjectId,
    pub name: String,
    pub kind: StackKind,
    pub controller: PlayerId,
    pub source: ObjectId,
    /// The card, for spells.
    pub card: Option<CardId>,
    pub targets: Vec<Target>,
    pub x: u32,
    pub kicked: bool,
    /// What it will do: effects and targets of every chosen mode.
    pub parts: Vec<Part>,
}

/// A spell or ability that is being announced and is not on the stack yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Announcement {
    pub controller: PlayerId,
    /// The spell itself, or the permanent the ability comes from.
    pub source: ObjectId,
    pub name: String,
    /// The card, for spells.
    pub card: Option<CardId>,
    pub triggered: bool,
    /// All targets, modes and effects as printed.
    pub body: Body,
    /// What has been chosen so far.
    pub modes: Vec<usize>,
    pub targets: Vec<Target>,
    pub x: u32,
    pub kicked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerSummary {
    pub id: PlayerId,
    pub life: i32,
    pub poison: u32,
    pub mana: ManaPool,
    pub hand_size: usize,
    pub library_size: usize,
    pub graveyard: Vec<CardView>,
    /// Cards in the command zone.
    pub command: Vec<CardView>,
    pub commanders: Vec<CommanderView>,
    pub lands_played: u32,
    pub lost: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttackView {
    pub attacker: ObjectId,
    pub defender: Target,
    pub blockers: Vec<ObjectId>,
    pub blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerView {
    pub viewer: PlayerId,
    pub turn: u32,
    pub active: PlayerId,
    pub step: Step,
    pub players: Vec<PlayerSummary>,
    pub hand: Vec<CardView>,
    pub battlefield: Vec<CardView>,
    pub exile: Vec<CardView>,
    pub stack: Vec<StackView>,
    /// Set while a player chooses modes, targets or payment.
    pub announcing: Option<Announcement>,
    pub combat: Vec<AttackView>,
    /// Cards the viewer may play from unusual places, and whether that is
    /// free. It may still be the wrong moment for it.
    pub may_play: Vec<(ObjectId, bool)>,
    /// Library cards the viewer is choosing from right now.
    pub looking_at: Vec<CardView>,
    /// Who has to decide.
    pub waiting_for: Option<PlayerId>,
    /// Only filled in when it is the viewer's decision.
    pub decision: Option<Decision>,
    pub result: Option<GameResult>,
}

impl PlayerView {
    /// Finds a card or permanent the viewer can see.
    pub fn card(&self, id: ObjectId) -> Option<&CardView> {
        let others = self.players.iter().flat_map(|p| p.graveyard.iter().chain(&p.command));
        self.battlefield
            .iter()
            .chain(&self.hand)
            .chain(&self.looking_at)
            .chain(&self.exile)
            .chain(others)
            .find(|c| c.id == id)
    }
    pub fn me(&self) -> &PlayerSummary {
        &self.players[self.viewer.0 as usize]
    }
}

impl Game {
    fn card_view(&self, id: ObjectId) -> CardView {
        let o = &self.objects[&id];
        let def = self.db.card(o.face());
        let mut now = self.look().shared_chars(id).unwrap();
        let controller = self.look().controller(id).unwrap();
        if now.controller != controller {
            Arc::make_mut(&mut now).controller = controller;
        }
        CardView {
            id,
            card: o.face(),
            owner: o.owner,
            zone: o.zone,
            mana_cost: def.cost.as_ref().map(|c| c.to_string()),
            now,
            token: o.token,
            tapped: o.tapped,
            sick: o.sick,
            damage: o.damage,
            counters: o.counters.clone(),
            attached_to: o.attached_to,
            text: def.text.clone(),
            commander: o.commander.is_some(),
        }
    }

    fn commanders_of(&self, owner: PlayerId, viewer: PlayerId) -> Vec<CommanderView> {
        let visible = |id: &ObjectId| {
            let zone = self.objects.get(id).map(|o| o.zone);
            zone.is_some_and(|z| z != Zone::Library && (z != Zone::Hand || owner == viewer))
        };
        let mine = self.commanders.iter().filter(|c| c.owner == owner);
        mine.map(|c| CommanderView {
            card: c.card,
            object: Some(c.object).filter(visible),
            casts: c.casts,
            damage: c.damage.clone(),
        })
        .collect()
    }

    /// The game as `viewer` sees it.
    pub fn view(&self, viewer: PlayerId) -> PlayerView {
        let cards = |ids: &[ObjectId]| ids.iter().map(|i| self.card_view(*i)).collect::<Vec<_>>();
        let decision = self.pending.clone().filter(|d| d.player == viewer);
        let looking_at = decision
            .iter()
            .flat_map(|d| &d.options)
            .filter_map(|c| match c {
                Choice::Object(o) | Choice::Cast(o) | Choice::PlayLand(o)
                    if self.objects.get(o).is_some_and(|o| o.zone == Zone::Library) =>
                {
                    Some(self.card_view(*o))
                }
                _ => None,
            })
            .collect();
        PlayerView {
            viewer,
            turn: self.turn,
            active: self.active,
            step: self.step,
            players: self
                .players
                .iter()
                .map(|p| PlayerSummary {
                    id: p.id,
                    life: p.life,
                    poison: p.poison,
                    mana: p.mana,
                    hand_size: p.hand.len(),
                    library_size: p.library.len(),
                    graveyard: cards(&p.graveyard),
                    command: cards(&p.command),
                    commanders: self.commanders_of(p.id, viewer),
                    lands_played: p.lands_played,
                    lost: p.lost,
                })
                .collect(),
            hand: cards(&self.player(viewer).hand),
            battlefield: cards(&self.battlefield),
            exile: cards(&self.exile),
            stack: self
                .stack
                .iter()
                .map(|i| StackView {
                    id: i.id,
                    name: self.name(i.source),
                    kind: i.kind,
                    controller: i.controller,
                    source: i.source,
                    card: self.objects.get(&i.id).filter(|_| i.is_spell()).map(|o| o.face()),
                    targets: i.targets().collect(),
                    x: i.ctx.x,
                    kicked: i.ctx.kicked,
                    parts: i.parts.clone(),
                })
                .collect(),
            announcing: match self.agenda.last() {
                Some(Task::Cast(c)) if self.pending.is_some() => Some(self.announcement(c)),
                _ => None,
            },
            combat: self
                .combat
                .iter()
                .flat_map(|c| &c.attackers)
                .map(|a| AttackView {
                    attacker: a.id,
                    defender: a.defender,
                    blockers: a.blockers.clone(),
                    blocked: a.blocked,
                })
                .collect(),
            may_play: {
                let mine = self.permissions.iter().filter(|x| x.player == viewer);
                let there = mine.filter(|x| self.objects.contains_key(&x.object));
                there.map(|x| (x.object, x.free)).collect()
            },
            looking_at,
            waiting_for: self.pending.as_ref().map(|d| d.player),
            decision,
            result: self.result(),
        }
    }

    /// Name of an object, also shortly after it is gone. Do not show it for
    /// cards in hidden zones.
    pub fn name(&self, id: ObjectId) -> String {
        if let Some(c) = self.look().chars(id) {
            return c.name.clone();
        }
        match self.stack.iter().find(|i| i.id == id) {
            Some(i) => format!("ability of {}", self.name(i.source)),
            None => "something".into(),
        }
    }

    fn target_name(&self, t: Target) -> String {
        match t {
            Target::Object(o) => self.name(o),
            Target::Player(p) => p.to_string(),
        }
    }

    /// A choice in plain English, for menus, logs and language models. Only
    /// meant for the player who decides.
    pub fn describe(&self, c: &Choice) -> String {
        let with_id = |o: &ObjectId| format!("{} #{}", self.name(*o), o.0);
        let ability_text = |o: ObjectId, i: usize| {
            let what = self
                .look()
                .chars(o)
                .and_then(|c| c.abilities.get(i))
                .map(|a| match &**a {
                    Ability::Activated(a) => a.cost.iter().map(describe_cost).collect::<Vec<_>>().join(", "),
                    _ => String::new(),
                });
            what.unwrap_or_default()
        };
        match c {
            Choice::Keep => "Keep this hand".into(),
            Choice::Mulligan => "Mulligan".into(),
            Choice::Pass => "Pass".into(),
            Choice::PlayLand(o) => format!("Play {}", with_id(o)),
            Choice::Cast(o) => format!("Cast {}", with_id(o)),
            Choice::Activate { object, ability } => {
                format!("Use {} ({})", with_id(object), ability_text(*object, *ability))
            }
            Choice::TapForMana { object, mana, .. } => format!("Tap {} for {mana}", with_id(object)),
            Choice::AutoPay => "Pay automatically".into(),
            Choice::Attack { attacker, defender } => {
                format!("Attack {} with {}", self.target_name(*defender), with_id(attacker))
            }
            Choice::Block { blocker, attacker } => format!("Block {} with {}", with_id(attacker), with_id(blocker)),
            Choice::Target(Target::Player(p)) => format!("Target {p}"),
            Choice::Target(Target::Object(o)) => format!("Target {}", with_id(o)),
            Choice::Object(o) => with_id(o),
            Choice::Mode(m) => format!("Mode {}", m + 1),
            Choice::Number(n) => n.to_string(),
            Choice::Mana(m) => format!("Add {m}"),
            Choice::Trigger { source, index } => format!("Trigger of {} ({})", with_id(source), index + 1),
            Choice::Replacement { source, .. } => format!("Apply {} first", with_id(source)),
            Choice::Yes => "Yes".into(),
            Choice::No => "No".into(),
            Choice::Done => "Done".into(),
        }
    }

    /// An event in plain English, or nothing if it is not worth a line.
    pub fn describe_event(&self, e: &Event) -> Option<String> {
        let list = |t: &[Target]| match t {
            [] => String::new(),
            t => format!(
                " targeting {}",
                t.iter().map(|t| self.target_name(*t)).collect::<Vec<_>>().join(", ")
            ),
        };
        Some(match e {
            Event::GameStarted { first } => format!("{first} goes first"),
            Event::Mulligan { player } => format!("{player} takes a mulligan"),
            Event::HandKept { player } => format!("{player} keeps"),
            Event::TurnBegan { player, turn } => format!("--- Turn {turn}: {player} ---"),
            Event::Moved {
                card: Some(c),
                to: Zone::Command,
                ..
            } => {
                format!("{} goes to the command zone", self.db().card(*c).name)
            }
            Event::Moved {
                card: Some(c),
                from,
                to: Zone::Battlefield,
                ..
            } if *from != Zone::Command => {
                format!("{} enters the battlefield", self.db().card(*c).name)
            }
            Event::Moved {
                card: Some(c),
                from: Zone::Battlefield,
                to,
                ..
            } => {
                format!("{} goes to {to:?}", self.db().card(*c).name)
            }
            Event::TokenCreated { card, controller, .. } => {
                format!("{controller} creates {}", self.db().card(*card).name)
            }
            Event::Drew { player, .. } => format!("{player} draws a card"),
            Event::Discarded { player, card } => format!("{player} discards {}", self.name(*card)),
            Event::SpellCast {
                player, card, targets, ..
            } => {
                format!("{player} casts {}{}", self.db().card(*card).name, list(targets))
            }
            Event::AbilityActivated {
                player,
                source,
                targets,
                ..
            } => {
                format!("{player} uses {}{}", self.name(*source), list(targets))
            }
            Event::AbilityTriggered { source, targets, .. } => {
                format!("{} triggers{}", self.name(*source), list(targets))
            }
            Event::StackCopied { player, item, .. } => format!("{player} copies {}", self.name(*item)),
            Event::DidNotResolve { item } => format!("{} does nothing", self.name(*item)),
            Event::Countered { item } => format!("{} is countered", self.name(*item)),
            Event::Damage { source, to, amount, .. } => {
                format!("{} deals {amount} to {}", self.name(*source), self.target_name(*to))
            }
            Event::DamagePrevented { to, amount } => {
                format!("{amount} damage to {} is prevented", self.target_name(*to))
            }
            Event::Regenerated { object } => format!("{} regenerates", self.name(*object)),
            Event::LifeGained { player, amount } => format!("{player} gains {amount} life"),
            Event::PoisonAdded { player, amount } => format!("{player} gets {amount} poison counters"),
            Event::Attacked { attacker, defender } => {
                format!("{} attacks {}", self.name(*attacker), self.target_name(*defender))
            }
            Event::Blocked { blocker, attacker, .. } => {
                format!("{} blocks {}", self.name(*blocker), self.name(*attacker))
            }
            Event::PlayerLost { player, reason } => format!("{player} loses ({reason:?})"),
            Event::GameOver {
                result: GameResult::Won(p),
            } => format!("{p} wins"),
            Event::GameOver {
                result: GameResult::Draw,
            } => "The game is a draw".into(),
            _ => return None,
        })
    }
}

fn describe_cost(c: &Cost) -> String {
    match c {
        Cost::Mana(m) => m.to_string(),
        Cost::Tap => "{T}".into(),
        Cost::SacrificeThis => "sacrifice it".into(),
        Cost::DiscardThis => "discard it".into(),
        Cost::ExileThis => "exile it".into(),
        Cost::Sacrifice { count, .. } => format!("sacrifice {count}"),
        Cost::Discard { count } => format!("discard {count}"),
        Cost::PayLife(n) => format!("pay {n} life"),
        Cost::RemoveCounters { kind, count } => format!("remove {count} {kind}"),
        Cost::Loyalty(n) => format!("{n:+}"),
    }
}
