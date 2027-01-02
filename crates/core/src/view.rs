//! What one player is allowed to see. Interfaces and bots should use this and
//! never the [`Game`] itself.

use crate::card::*;
use crate::cast::CastInfo;
use crate::chars::Characteristics;
use crate::chosen::Chosen;
use crate::db::{gift, keyword_text};
use crate::decision::*;
use crate::dice::RollTo;
use crate::effects::EffectCtx;
use crate::event::*;
use crate::face_down::FaceDown;
use crate::game::*;
use crate::mana::{Help, Mana, ManaCost, ManaPool};
use crate::payment::{harm, simple_mana};
use crate::special::SpecialAction;
use crate::stickers::{same_deed, StickerView, PUTS};
use crate::titles::{is_ordinary, Status};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Face-down cards have no name (rule 708.2).
const NAMELESS: &str = "a face-down card";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardView {
    /// Changes each time the card goes to another zone (rule 400.7).
    pub id: ObjectId,
    /// Its definition.
    pub card: CardId,
    pub owner: PlayerId,
    pub zone: Zone,
    /// As printed, such as "{2}{R}". Lands have none.
    pub mana_cost: Option<String>,
    /// Name, types, power and so on, as they are now.
    pub now: Arc<Characteristics>,
    pub token: bool,
    pub tapped: bool,
    /// Whether its controller didn't have it all the time since their turn began. Then a
    /// creature can't attack or pay {T} costs without haste (rule 302.6).
    pub sick: bool,
    /// Marked on it this turn.
    pub damage: u32,
    /// How many counters of each kind are on it, such as "+1/+1" or "loyalty".
    pub counters: BTreeMap<String, u32>,
    /// What this Aura, Equipment or Fortification is attached to.
    pub attached_to: Option<ObjectId>,
    /// The player that this Aura is attached to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_player: Option<PlayerId>,
    /// The creature that it is paired with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paired_with: Option<ObjectId>,
    /// The numbers that are lit up on this Attraction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<u8>,
    /// What is stuck on it (rule 123).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stickers: Vec<StickerView>,
    /// The rules in this project's own words, ready to show.
    pub text: String,
    /// Whether this card is somebody's commander.
    pub commander: bool,
    /// Set for face-down cards. Then `card` stands for what everyone sees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_down: Option<FaceDown>,
    /// What a face-down card really is, if the viewer may look at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<CardId>,
    /// The same as text, with its name, cost and rules, for players without
    /// the card definitions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub known_as: String,
    /// What was chosen for it, such as a colour or a creature type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Arc<Chosen>>,
    /// What exiled it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiled_by: Option<ObjectId>,
    /// The doors of a Room on the battlefield.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<DoorView>,
    /// What is under it, from the top to the bottom, if other creatures merged
    /// with it (rule 731).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub under: Vec<CardId>,
    /// Who protects this battle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protector: Option<PlayerId>,
}

/// One half of a Room (rule 709.5). Only an unlocked one does something.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DoorView {
    pub name: String,
    pub cost: Option<ManaCost>,
    pub text: String,
    pub unlocked: bool,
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
    /// Of the spell, or of what the ability comes from.
    pub name: String,
    pub kind: StackKind,
    pub controller: PlayerId,
    /// The spell itself, or what the ability comes from.
    pub source: ObjectId,
    /// The card, for spells.
    pub card: Option<CardId>,
    /// What the card says that it is or comes from.
    pub text: String,
    /// The part of `text` about this ability. If something else gave it, this is
    /// what that says. Empty if it is not clear.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub own_text: String,
    /// All of them, in the order of the text.
    pub targets: Vec<Target>,
    /// The number that was chosen for X, 0 without one.
    pub x: u32,
    /// How it was cast: which way, optional costs and so on.
    pub cast: CastInfo,
    /// The modes that were chosen, counted from 0 as its card lists them. They
    /// are left out if it has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<usize>,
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
    /// What the card says that it is or comes from.
    pub text: String,
    /// The part of `text` about this ability. If something else gave it, this is
    /// what that says. Empty if it is not clear.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub own_text: String,
    pub triggered: bool,
    /// All targets, modes and effects as printed.
    pub body: Body,
    /// What has been chosen so far.
    pub modes: Vec<usize>,
    pub targets: Vec<Target>,
    pub x: u32,
    pub cast: CastInfo,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerSummary {
    pub id: PlayerId,
    /// Who makes their decisions now, if they don't (rule 724).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controlled_by: Option<PlayerId>,
    pub life: i32,
    pub poison: u32,
    /// All counters, such as energy.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub counters: BTreeMap<String, u32>,
    /// The mana pool: white, blue, black, red, green, colourless.
    pub mana: ManaPool,
    /// The part of `mana` that has something special about it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marked: Vec<Mana>,
    /// The part of `mana` that is lost if the step or phase ends now.
    #[serde(default)]
    pub mana_leaves: ManaPool,
    /// What is in the hand is only in `hand` and `looking_at`.
    pub hand_size: usize,
    pub library_size: usize,
    /// How many cards they have outside the game. Everybody may count them.
    #[serde(default, skip_serializing_if = "no_cards")]
    pub sideboard_size: usize,
    /// How many cards are left in the Attraction deck.
    #[serde(default, skip_serializing_if = "no_cards")]
    pub attractions_left: usize,
    /// The stickers that they can still put on something.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stickers: Vec<StickerView>,
    /// The last one is on top.
    pub graveyard: Vec<CardView>,
    /// Cards in the command zone.
    pub command: Vec<CardView>,
    /// Their cards that are at stake (rule 407).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ante: Vec<CardView>,
    /// In formats with commanders, wherever they are.
    pub commanders: Vec<CommanderView>,
    /// The companion that they can still put into their hand (rule 702.139).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<CardView>,
    /// In this turn.
    pub lands_played: u32,
    /// How many they can play in one turn.
    pub land_limit: u32,
    /// What is different for this player, such as hexproof.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<PlayerRule>,
    /// The monarch, dungeons, the Ring and so on.
    #[serde(default, skip_serializing_if = "is_ordinary")]
    pub status: Status,
    /// The room of the dungeon that this player is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Room>,
    /// Whether they are out of the game.
    pub lost: bool,
}

fn no_game(n: &u32) -> bool {
    *n == 0
}

fn no_cards(n: &usize) -> bool {
    *n == 0
}

fn one() -> usize {
    1
}

fn is_one(n: &usize) -> bool {
    *n == 1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttackView {
    pub attacker: ObjectId,
    /// The player, planeswalker or battle that it attacks.
    pub defender: Target,
    /// What blocks it now.
    pub blockers: Vec<ObjectId>,
    /// Stays true when the blockers are gone.
    pub blocked: bool,
    /// Fewer creatures than this can't block it, as with menace. Left out if one
    /// is enough.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub min_blockers: usize,
    /// More creatures than this can't block it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_blockers: Option<usize>,
    /// Attackers with the same number are a band.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerView {
    /// The seat that this is for.
    pub viewer: PlayerId,
    /// 1 for a game within the game (rule 730), 2 for one within that.
    #[serde(default, skip_serializing_if = "no_game")]
    pub within: u32,
    /// 1 is the first turn of the game.
    pub turn: u32,
    /// Whose turn it is.
    pub active: PlayerId,
    pub step: Step,
    /// Day or night, once a card cares about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<DayTime>,
    /// In the order of the seats, so `players[2]` is seat 2.
    pub players: Vec<PlayerSummary>,
    /// The viewer's own.
    pub hand: Vec<CardView>,
    /// The viewer's cards outside the game.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sideboard: Vec<CardView>,
    /// Everybody's permanents. `now.controller` says whose side they are on.
    pub battlefield: Vec<CardView>,
    /// Permanents that are phased out, as they were then. They don't exist for
    /// the game.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phased_out: Vec<CardView>,
    /// Everybody's. `owner` says whose card it is.
    pub exile: Vec<CardView>,
    /// The last one is on top and resolves first.
    pub stack: Vec<StackView>,
    /// Set while a player chooses modes, targets or payment.
    pub announcing: Option<Announcement>,
    /// All attackers, until the combat is over.
    pub combat: Vec<AttackView>,
    /// Whether anything attacked in this combat, even if it is gone now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attacked: bool,
    /// Cards the viewer may play from unusual places, and whether that is
    /// free. It may still be the wrong moment for it.
    pub may_play: Vec<(ObjectId, bool)>,
    /// What each way to cast among the viewer's options costs right now.
    pub casting: Vec<CastOption>,
    /// Cards in libraries and other hands that the viewer can see: the ones to
    /// choose from, what is being looked at, top cards that something shows them,
    /// and the hands of players that they control.
    pub looking_at: Vec<CardView>,
    /// Who has to decide.
    pub waiting_for: Option<PlayerId>,
    /// Only filled in when it is the viewer's decision.
    pub decision: Option<Decision>,
    /// Set when the game is over.
    pub result: Option<GameResult>,
}

/// What a [`Choice::Cast`] (way 0) or [`Choice::CastAs`] stands for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CastOption {
    /// The card.
    pub object: ObjectId,
    /// The number in the choice: 0 is the usual way.
    pub way: usize,
    /// The face that is cast, see [`CardId::on_side`].
    pub side: u8,
    /// The name of that face.
    #[serde(default)]
    pub name: String,
    /// "flashback", "evoke"... Empty for the usual way.
    pub by: String,
    /// Set if it is cast face down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_down: Option<FaceDown>,
    /// With taxes and reductions, before choosing X and optional costs.
    pub mana: ManaCost,
    /// What else has to be paid.
    pub costs: Costs,
    /// Both together as text, such as "{2}{R}, pay 3 life".
    pub price: String,
    /// All targets, modes and effects.
    pub body: Body,
}

impl PlayerView {
    /// Finds a card or permanent the viewer can see.
    pub fn card(&self, id: ObjectId) -> Option<&CardView> {
        let others = self.players.iter();
        let others = others.flat_map(|p| p.graveyard.iter().chain(&p.command).chain(&p.companion));
        self.battlefield
            .iter()
            .chain(&self.phased_out)
            .chain(&self.hand)
            .chain(&self.looking_at)
            .chain(&self.exile)
            .chain(&self.sideboard)
            .chain(others)
            .find(|c| c.id == id)
    }
    pub fn me(&self) -> &PlayerSummary {
        &self.players[self.viewer.0 as usize]
    }
}

impl Game {
    fn card_view(&self, id: ObjectId, viewer: PlayerId) -> CardView {
        let mut now = self.look().shared_chars(id).unwrap();
        let controller = self.look().controller(id).unwrap();
        if now.controller != controller {
            Arc::make_mut(&mut now).controller = controller;
        }
        self.view_of(&self.objects[&id], now, viewer)
    }

    fn view_of(&self, o: &Object, now: Arc<Characteristics>, viewer: PlayerId) -> CardView {
        let id = o.id;
        let def = self.db.card(o.face());
        let secret = (o.face_down.is_some() && self.sees(viewer, id)).then(|| o.true_face());
        let known_as = secret.map(|card| {
            let real = self.db.card(card);
            let cost = real.cost.as_ref().map(|c| format!(" {c}")).unwrap_or_default();
            format!("{}{cost}: {}", real.name, real.text)
        });
        let mut text = match o.note.is_empty() {
            true => self.db.text(o.face()).into(),
            false => o.note.clone(),
        };
        for card in o.below().filter(|c| !c.is_built_in() && o.face_down.is_none()) {
            let card = self.db.card(card);
            text = format!("{text} From {} under it: {}", card.name, card.text);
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
            on_player: o.on_player,
            paired_with: o.paired_with,
            lights: o.lights().to_vec(),
            stickers: self.stickers_on(o),
            text,
            commander: o.commander.is_some() && self.sees(viewer, id),
            face_down: o.face_down,
            secret,
            known_as: known_as.unwrap_or_default(),
            chosen: (o.choices())
                .filter(|c| self.sees(viewer, id) && c.secret.is_none_or(|p| p == viewer))
                .cloned(),
            exiled_by: o.exiled_by,
            doors: self.door_views(id),
            under: o.below().collect(),
            protector: o.protector,
        }
    }

    fn commanders_of(&self, owner: PlayerId, viewer: PlayerId) -> Vec<CommanderView> {
        let visible = |id: &ObjectId| {
            let zone = self.objects.get(id).map(|o| o.zone);
            let in_hand = || self.eyes(viewer).contains(&owner);
            zone.is_some_and(|z| z != Zone::Library && (z != Zone::Hand || in_hand())) && self.sees(viewer, *id)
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

    /// Top cards of libraries that `viewer` may look at all the time (rule 401.5).
    fn shown_top_cards(&self, viewer: PlayerId) -> Vec<ObjectId> {
        let mut out = vec![];
        for (_, c) in self.acting() {
            let shows = |a: &Arc<Ability>| matches!(&**a, Ability::SeeTopCard { everyone } if *everyone || c.controller == viewer);
            if c.abilities.iter().any(shows) {
                out.extend(self.player(c.controller).library.last());
            }
        }
        for r in &self.rules {
            if matches!(r.rule, PlayerRule::SeesTopCard { everyone, by_you }
                if everyone || viewer == if by_you { r.you } else { r.player })
            {
                out.extend(self.player(r.player).library.last());
            }
        }
        out
    }

    /// The game as `viewer` sees it. While a subgame is played, this is that
    /// one. For [`SPECTATOR`] it only has what everybody can see.
    pub fn view(&self, viewer: PlayerId) -> PlayerView {
        match &self.subgame {
            Some(g) => {
                let mut view = g.view(viewer);
                view.within += 1;
                view
            }
            None => self.own_view(viewer),
        }
    }

    pub(crate) fn own_view(&self, viewer: PlayerId) -> PlayerView {
        let cards = |ids: &[ObjectId]| ids.iter().map(|i| self.card_view(*i, viewer)).collect::<Vec<_>>();
        let decision = self.pending.clone().filter(|d| d.player == viewer);
        let mut looking_at: Vec<CardView> = decision
            .iter()
            .flat_map(|d| &d.options)
            .filter_map(|c| match c {
                Choice::Object(o)
                | Choice::Cast(o)
                | Choice::PlayLand(o)
                | Choice::CastAs { object: o, .. }
                | Choice::PlayLandAs { object: o, .. }
                    if self.objects.get(o).is_some_and(|o| o.zone == Zone::Library) =>
                {
                    Some(self.card_view(*o, viewer))
                }
                _ => None,
            })
            .collect();
        // What somebody sees is also there for whoever controls them (rule 724.4).
        let eyes = self.eyes(viewer);
        let here = |id: &ObjectId| {
            self.objects
                .get(id)
                .is_some_and(|o| o.zone != Zone::Outside || o.owner == viewer)
        };
        let shown = self.shown.iter().filter(|(p, id)| eyes.contains(p) && here(id));
        let shown = shown.map(|(_, id)| *id);
        let hands = eyes[1..].iter().flat_map(|p| self.player(*p).hand.clone());
        let tops = eyes.iter().flat_map(|p| self.shown_top_cards(*p));
        let open = |p: &&Player| p.id != viewer && self.has_rule(p.id, &PlayerRule::HandRevealed);
        let open = self.players.iter().filter(open).flat_map(|p| p.hand.clone());
        let others = self.players.iter().filter(|p| p.id != viewer);
        let played_open = others.flat_map(|p| self.look().cards_played_open(p.id));
        let open = open.chain(played_open);
        for id in shown.chain(hands).chain(tops).chain(open) {
            if looking_at.iter().all(|c| c.id != id) {
                looking_at.push(self.card_view(id, viewer));
            }
        }
        let own = self.players.get(viewer.0 as usize);
        PlayerView {
            viewer,
            within: 0,
            turn: self.turn,
            active: self.active,
            step: self.step,
            time: self.time,
            players: self
                .players
                .iter()
                .map(|p| PlayerSummary {
                    id: p.id,
                    controlled_by: Some(self.master_of(p.id)).filter(|by| *by != p.id),
                    life: p.life,
                    poison: p.poison(),
                    counters: p.counters.clone(),
                    mana: p.mana,
                    marked: p.marked.clone(),
                    mana_leaves: self.mana_leaves(p.id),
                    hand_size: p.hand.len(),
                    library_size: p.library.len(),
                    sideboard_size: p.outside.len(),
                    attractions_left: p.attractions.len(),
                    stickers: self.stickers_left(p.id),
                    graveyard: cards(&p.graveyard),
                    command: cards(&p.command),
                    ante: cards(&p.ante),
                    commanders: self.commanders_of(p.id, viewer),
                    companion: self.companion(p.id).map(|id| self.card_view(id, viewer)),
                    lands_played: p.lands_played,
                    land_limit: self.land_limit(p.id),
                    rules: self
                        .rules
                        .iter()
                        .filter(|r| r.player == p.id)
                        .map(|r| r.rule.clone())
                        .collect(),
                    status: p.status.clone(),
                    room: p.status.dungeon.map(|(id, at)| self.rooms(id)[at].clone()),
                    lost: p.lost,
                })
                .collect(),
            hand: cards(own.map_or(&[], |p| &p.hand)),
            sideboard: cards(own.map_or(&[], |p| &p.outside)),
            battlefield: cards(&self.battlefield),
            phased_out: (self.phased.iter())
                .map(|x| self.view_of(&x.object, x.chars.clone(), viewer))
                .collect(),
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
                    text: self.text(i.source),
                    own_text: self.text_of(&i.ctx),
                    targets: i.targets().collect(),
                    x: i.ctx.x,
                    cast: i.ctx.cast.clone(),
                    modes: i.modes.clone(),
                    parts: i.parts.clone(),
                })
                .collect(),
            announcing: match self.agenda.last() {
                Some(Task::Cast(c)) if self.pending.is_some() && !c.is_payment() => Some(self.announcement(c)),
                _ => None,
            },
            combat: self
                .combat
                .iter()
                .flat_map(|c| &c.attackers)
                .map(|a| (a, self.cache.get(&a.id).map(|_| self.blockers_needed(a.id))))
                .map(|(a, needed)| AttackView {
                    min_blockers: needed.map_or(1, |n| n.0),
                    max_blockers: needed.map(|n| n.1).filter(|n| *n < usize::MAX),
                    attacker: a.id,
                    defender: a.defender,
                    blockers: a.blockers.clone(),
                    blocked: a.blocked,
                    band: a.band,
                })
                .collect(),
            attacked: self.combat.as_ref().is_some_and(|c| c.attacked),
            may_play: {
                let mine = self.permissions.iter().filter(|x| x.player == viewer);
                let there = mine.filter(|x| self.objects.contains_key(&x.object) && self.permitted(x));
                there.map(|x| (x.object, x.free)).collect()
            },
            casting: decision.iter().flat_map(|d| self.casting_options(d)).collect(),
            looking_at,
            waiting_for: self.pending.as_ref().map(|d| d.player),
            decision,
            result: self.result(),
        }
    }

    /// Name of an object, also shortly after it is gone. Do not show it for
    /// cards in hidden zones.
    pub fn name(&self, id: ObjectId) -> String {
        if let Some(g) = self.subgame.as_ref().filter(|g| g.look().object(id).is_some()) {
            return g.name(id);
        }
        if let Some(c) = self.look().chars(id) {
            return if let (true, Some(room)) = (c.name.is_empty(), self.room(id)) {
                format!("{} (locked)", self.card_name(room))
            } else if c.name.is_empty() {
                NAMELESS.into()
            } else {
                c.name.clone()
            };
        }
        match self.stack.iter().find(|i| i.id == id) {
            Some(i) => format!("ability of {}", self.name(i.source)),
            None => "something".into(),
        }
    }

    /// What the card says, also shortly after it is gone.
    pub(crate) fn text(&self, id: ObjectId) -> String {
        let object = self.look().object(id);
        object.map_or(String::new(), |o| match o.note.is_empty() {
            true => self.db.text(o.face()).into(),
            false => o.note.clone(),
        })
    }

    /// What a card says about this ability of the object, or nothing if it is
    /// not clear which part that is. If something else gave it the ability,
    /// these are the words of whatever gave it.
    pub(crate) fn own_text(&self, id: ObjectId, ability: &Ability) -> String {
        let look = self.look();
        let own = look.object(id).and_then(|o| match o.note.is_empty() {
            true => self.db.own_text(o.face(), ability),
            false => o.noted_text(ability),
        });
        let given = || {
            let c = look.chars(id)?;
            let of_keyword = || keyword_text(&c.keywords, ability);
            let mut same = (0..c.abilities.len()).filter(|i| *c.abilities[*i] == *ability);
            let giver = same.find_map(|i| c.given_by(i, &self.floating));
            giver.and_then(|g| self.given_text(g, ability)).or_else(of_keyword)
        };
        own.or_else(given).unwrap_or_default()
    }

    /// The same for a spell or ability as it is cast, activated or put on the
    /// stack. Its source may not have the ability any more.
    pub(crate) fn text_of(&self, ctx: &EffectCtx) -> String {
        let Some(a) = &ctx.ability else { return String::new() };
        match self.own_text(ctx.source, a) {
            t if t.is_empty() => ctx.giver.and_then(|g| self.given_text(g, a)).unwrap_or_default(),
            t => t,
        }
    }

    /// What something says about an ability that it gives to others. Nobody is
    /// told what a face-down card says.
    fn given_text(&self, giver: ObjectId, ability: &Ability) -> Option<String> {
        let o = self.look().object(giver).filter(|o| o.face_down.is_none())?;
        match o.note.is_empty() {
            true => self.db.given_text(o.face(), ability),
            false => {
                let own = o.shown()?.except.iter().filter_map(|m| match m {
                    Modification::AddAbility(a) => serde_json::to_value(a).ok(),
                    _ => None,
                });
                let own: Vec<_> = own.collect();
                // The words of an emblem are free: "Your creatures can tap to ...".
                let whole = || (own.len() == 1).then(|| o.note.clone());
                gift(&o.note, &own.clone().into(), ability).or_else(whole)
            }
        }
    }

    /// What one of several effects that change the same event does.
    fn said_of_change(&self, source: ObjectId, index: usize) -> String {
        let look = self.look();
        let of = |a: Option<&Arc<Ability>>| a.map(|a| self.own_text(source, a)).unwrap_or_default();
        let abilities = || look.chars(source).map_or(&[][..], |c| &c.abilities);
        match self.agenda.last() {
            Some(Task::DealDamage(e)) => self.said_of_damage(e, index),
            Some(Task::Drawing(d)) => {
                let all = self.instead_of_draw(d);
                let says = |a: &&Arc<Ability>| {
                    let rule = all.get(index).map(|r| &r.rule);
                    matches!(&***a, Ability::RulesFor { rules, .. } if rule.is_some_and(|r| rules.contains(r)))
                };
                of(abilities().iter().find(says))
            }
            _ => of(abilities().get(index)),
        }
    }

    pub(crate) fn card_name(&self, id: CardId) -> &str {
        match &*self.db.card(id).name {
            "" => NAMELESS,
            name => name,
        }
    }

    pub(crate) fn target_name(&self, t: Target) -> String {
        match t {
            Target::Object(o) => self.name(o),
            Target::Player(p) => p.to_string(),
        }
    }

    /// A choice in plain English, for menus, logs and language models. Only
    /// meant for the player who decides.
    pub fn describe(&self, c: &Choice) -> String {
        if let Some(g) = &self.subgame {
            return g.describe(c);
        }
        // For the player who has to choose, who may know a face-down card.
        let asked = self.decision().map(|d| d.player);
        let with_id = |o: &ObjectId| {
            let name = asked.map_or_else(|| self.name(*o), |p| self.known_name(p, *o));
            format!("{name} #{}", o.0)
        };
        let played = |o: &ObjectId| match asked.and_then(|p| self.known_card(p, *o)) {
            Some(name) => format!("{name} #{}", o.0),
            None => with_id(o),
        };
        let ability_text = |o: ObjectId, i: usize| {
            let what = self
                .look()
                .chars(o)
                .and_then(|c| c.abilities.get(i))
                .map(|a| match &**a {
                    Ability::Activated(a) => Costs(a.cost.clone()).to_string(),
                    _ => String::new(),
                });
            what.unwrap_or_default()
        };
        match c {
            Choice::Keep => "Keep this hand".into(),
            Choice::Mulligan => "Mulligan".into(),
            Choice::Pass => "Pass".into(),
            Choice::PlayLand(o) => format!("Play {}", played(o)),
            Choice::PlayLandAs { object, name, .. } => format!("Play {name} #{}", object.0),
            Choice::Cast(o) => match self.other_face_to_cast(*o) {
                Some(name) => format!("Cast {name} #{}", o.0),
                None => format!("Cast {}", played(o)),
            },
            Choice::CastAs { object, name, by, .. } if by.is_empty() => format!("Cast {name} #{}", object.0),
            Choice::CastAs { object, name, by, .. } => format!("Cast {name} #{} ({by})", object.0),
            Choice::Activate { object, ability } => {
                format!("Use {} ({})", with_id(object), ability_text(*object, *ability))
            }
            Choice::Special { object, action, cost } => {
                let real = self.objects.get(object).map(|o| self.card_name(o.true_face()));
                let name = format!("{} #{}", real.unwrap_or_default(), object.0);
                match action {
                    SpecialAction::TurnFaceUp => format!("Turn {name} face up ({cost})"),
                    SpecialAction::Foretell => format!("Foretell {name} ({cost})"),
                    SpecialAction::Plot => format!("Plot {name} ({cost})"),
                    SpecialAction::Suspend => format!("Suspend {name} ({cost})"),
                    SpecialAction::Companion => format!("Put {name} into your hand ({cost})"),
                    SpecialAction::Offered => format!("Pay for {name} ({cost})"),
                    SpecialAction::AtMulligan => format!("Use {name} instead"),
                    SpecialAction::EndEffect => format!("End the effect of {name} ({cost})"),
                    SpecialAction::Unlock(door) => {
                        format!("Unlock {} #{} ({cost})", self.door_name(*object, *door), object.0)
                    }
                }
            }
            Choice::TapForMana {
                object,
                ability,
                mana,
                with,
            } => {
                let with = with.map(|w| format!(", using {}", with_id(&w))).unwrap_or_default();
                let look = self.look();
                let hurts = match look.chars(*object).map(|c| (c.controller, &*c.abilities[*ability])) {
                    Some((you, Ability::Activated(a))) => {
                        let s = simple_mana(look, a, &crate::EffectCtx::new(*object, you));
                        s.map_or(0, |s| harm(s.more))
                    }
                    _ => 0,
                };
                let hurts = if hurts > 0 {
                    format!(" and lose {hurts} life")
                } else {
                    String::new()
                };
                let cost = ability_text(*object, *ability);
                match cost == Cost::Tap.to_string() {
                    true => format!("Tap {} for {mana}{hurts}", with_id(object)),
                    false => format!("Use {} for {mana}{hurts} ({cost}{with})", with_id(object)),
                }
            }
            Choice::Help { object, by, color } => {
                let verb = if *by == Help::Delve { "Exile" } else { "Tap" };
                let what = color.map_or("{1}".into(), |c| format!("{{{c:?}}}"));
                format!("{verb} {} to pay for {what}", with_id(object))
            }
            Choice::PayLife(symbol) => format!("Pay 2 life for {symbol}"),
            Choice::AutoPay => "Pay automatically".into(),
            Choice::Attack { attacker, defender } => {
                format!("Attack {} with {}", self.target_name(*defender), with_id(attacker))
            }
            Choice::Band { creature, with } => {
                format!("{} attacks in a band with {}", with_id(creature), with_id(with))
            }
            Choice::Block { blocker, attacker } => format!("Block {} with {}", with_id(attacker), with_id(blocker)),
            Choice::Target(Target::Player(p)) => format!("Target {p}"),
            Choice::Target(Target::Object(o)) => format!("Target {}", with_id(o)),
            Choice::Object(o) => with_id(o),
            Choice::Mode(m) => match self.say_numbered(*m) {
                Some(does) => format!("Mode {}: {does}", m + 1),
                None => format!("Mode {}", m + 1),
            },
            Choice::Number(n) => n.to_string(),
            Choice::Color(c) => c.name().into(),
            Choice::Word(w) => w.clone(),
            Choice::Roll { die, to } => match to {
                RollTo::Again => format!("roll the {die} again"),
                RollTo::Number(n) => format!("make the {die} a {n}"),
                RollTo::Power(n) => format!("exchange the {die} with the base power {n}"),
                RollTo::Toughness(n) => format!("exchange the {die} with the base toughness {n}"),
                RollTo::Ignored => format!("ignore the {die}"),
            },
            Choice::Sticker(s) => match s.cost {
                0 => format!("Use the {s}"),
                n => format!("Use the {s} (ticket cost {n})"),
            },
            Choice::Door { object, door } => {
                let open = self.objects.get(object).is_some_and(|o| o.is_open(*door));
                format!(
                    "{} {}",
                    if open { "Lock" } else { "Unlock" },
                    self.door_name(*object, *door)
                )
            }
            Choice::Player(p) => p.to_string(),
            Choice::Mana(m) => format!("Add {m}"),
            Choice::Trigger { source, index } => {
                let Some(w) = self.waiting.get(*index) else {
                    return format!("Trigger of {}", with_id(source));
                };
                let look = self.look();
                let open = |o: &Object| {
                    matches!(o.zone, Zone::Battlefield | Zone::Stack | Zone::Graveyard) && o.face_down.is_none()
                };
                let about = match (w.ctx.that, w.ctx.that_player) {
                    (Some(o), _) if o != *source && look.object(o).is_some_and(open) => {
                        format!(" about {}", with_id(&o))
                    }
                    (None, Some(p)) => format!(" about {p}"),
                    _ => String::new(),
                };
                match self.own_text(*source, &w.ability) {
                    t if t.is_empty() => format!("Trigger of {} ({}){about}", with_id(source), index + 1),
                    t => format!("Trigger of {}{about}: {t}", with_id(source)),
                }
            }
            Choice::Replacement { source, index } => {
                // The other ones still come after it, or only this one happens.
                let in_order = |d: &Decision| matches!(d.kind, DecisionKind::OrderReplacements { .. });
                let first = if self.pending.as_ref().is_some_and(in_order) {
                    " first"
                } else {
                    ""
                };
                match self.said_of_change(*source, *index) {
                    t if t.is_empty() => format!("Apply {}{first}", with_id(source)),
                    t => format!("Apply {}{first}: {t}", with_id(source)),
                }
            }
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
        let what = |item: ObjectId, source: Option<ObjectId>| match source {
            Some(source) => format!("ability of {}", self.name(source)),
            None => self.name(item),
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
                format!("{} goes to the command zone", self.card_name(*c))
            }
            Event::Moved {
                card: Some(c),
                to: Zone::Ante,
                ..
            } => {
                format!("{} is put into the ante", self.card_name(*c))
            }
            Event::Moved {
                card: Some(c),
                from,
                to: Zone::Battlefield,
                ..
            } if *from != Zone::Command => {
                format!("{} enters the battlefield", self.card_name(*c))
            }
            Event::Moved {
                card: Some(c),
                from: Zone::Battlefield,
                to,
                ..
            } => {
                format!("{} goes to {to:?}", self.card_name(*c))
            }
            Event::TokenCreated { card, controller, .. } => {
                format!("{controller} creates {}", self.card_name(*card))
            }
            Event::Drew { player, .. } => format!("{player} draws a card"),
            Event::Discarded { player, card } => format!("{player} discards {}", self.name(*card)),
            Event::SpellCast {
                player, card, targets, ..
            } => {
                format!("{player} casts {}{}", self.card_name(*card), list(targets))
            }
            Event::ManaAbilityUsed { player, source, .. } => format!("{player} uses {}", self.name(*source)),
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
            Event::DidNotResolve { item, source } => format!("{} does nothing", what(*item, *source)),
            Event::Countered { item, source } => format!("{} is countered", what(*item, *source)),
            Event::Damage { source, to, amount, .. } => {
                format!("{} deals {amount} to {}", self.name(*source), self.target_name(*to))
            }
            Event::DamagePrevented { to, amount } => {
                format!("{amount} damage to {} is prevented", self.target_name(*to))
            }
            Event::Revealed { player, card, .. } => format!("{player} reveals {}", self.card_name(*card)),
            Event::TurnedFaceUp { card, .. } => format!("{} is turned face up", self.card_name(*card)),
            Event::TurnedFaceDown { .. } => "A creature is turned face down".into(),
            Event::BecameCopy { card, .. } => format!("It becomes a copy of {}", self.card_name(*card)),
            Event::Transformed { object, .. } => format!("It turns into {}", self.name(*object)),
            Event::Did { object, word, to } => {
                let to = to.map(|o| format!(" {}", self.name(o)));
                format!("{} {word}{}", self.name(*object), to.unwrap_or_default())
            }
            // Every mana that is spent on a spell tells this, and every choice
            // of a mode.
            Event::PlayerDid { word, .. } if word.starts_with("expends ") || word == "faces a dilemma" => return None,
            Event::PlayerDid {
                player,
                word,
                object: Some(id),
                ..
            } if same_deed(PUTS, word) => format!("{player} {word} on {}", self.name(*id)),
            Event::PlayerDid { player, word, .. } => format!("{player} {word}"),
            Event::Marked { object, word } => format!("{} becomes {word}", self.name(*object)),
            Event::Regenerated { object, .. } => format!("{} regenerates", self.name(*object)),
            Event::ControlChanged {
                object, to: Some(to), ..
            } => format!("{to} controls {} now", self.name(*object)),
            Event::ControlChanged { object, from, .. } => format!("{from} loses control of {}", self.name(*object)),
            Event::CardFlipped {
                player,
                object,
                turned,
                touched,
            } => {
                let touched: Vec<_> = touched.iter().map(|id| self.name(*id)).collect();
                let result = match (turned, &touched[..]) {
                    (false, _) => "doesn't turn over completely".into(),
                    (true, []) => "touches nothing".into(),
                    (true, all) => format!("touches {}", all.join(" and ")),
                };
                format!("{player} flips {} onto the table, and it {result}", self.name(*object))
            }
            Event::SubgameBegan => "A game within the game begins".into(),
            Event::GameRestarted { by } => format!("{by} restarts the game"),
            Event::SubgameEnded { winner: Some(p) } => format!("{p} wins the game within the game"),
            Event::SubgameEnded { winner: None } => "Nobody wins the game within the game".into(),
            Event::OwnerChanged { object, to, .. } => format!("{to} owns {} now", self.name(*object)),
            Event::LifeGained { player, amount } => format!("{player} gains {amount} life"),
            Event::PlayerGotCounters {
                player, kind, count, ..
            } => format!("{player} gets {count} {kind} counters"),
            Event::Proliferated { player } => format!("{player} proliferates"),
            Event::TitleGained { player, title } => match title {
                Title::Monarch => format!("{player} becomes the monarch"),
                Title::Initiative => format!("{player} takes the initiative"),
                Title::CitysBlessing => format!("{player} gets the city's blessing"),
                Title::EnduringStory => format!("{player} has an enduring story"),
            },
            Event::RingTempted { player, bearer: None } => format!("The Ring tempts {player}"),
            Event::RingTempted {
                player,
                bearer: Some(id),
            } => format!("The Ring tempts {player}, whose Ring-bearer is {}", self.name(*id)),
            Event::Ventured { player, dungeon, room } => {
                let card = self.look().object(*dungeon)?.card;
                let room = &self.db.card(card).rooms.get(*room)?.name;
                format!("{player} ventures into {room} ({})", self.card_name(card))
            }
            Event::Unlocked {
                player, object, door, ..
            } => format!("{player} unlocks {}", self.door_name(*object, *door)),
            Event::DungeonCompleted { player, card } => format!("{player} completes {}", self.card_name(*card)),
            Event::SpeedChanged { player, speed } => format!("{player} has speed {speed}"),
            Event::TimeChanged { now, .. } => match now {
                DayTime::Day => "It becomes day".into(),
                DayTime::Night => "It becomes night".into(),
            },
            Event::CoinFlipped { player, won, uncalled } => match (uncalled, won) {
                (true, true) => format!("The coin of {player} comes up heads"),
                (true, false) => format!("The coin of {player} comes up tails"),
                (false, true) => format!("{player} wins a coin flip"),
                (false, false) => format!("{player} loses a coin flip"),
            },
            Event::DiceRolled {
                player, planar: true, ..
            } => format!("{player} rolls the planar die"),
            Event::DiceRolled {
                player,
                sides,
                natural,
                result,
                ..
            } => match natural == result {
                true => format!("{player} rolls {result} on a d{sides}"),
                false => format!("{player} rolls {natural} on a d{sides}, which makes {result}"),
            },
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

impl std::fmt::Display for Costs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let real = self.0.iter().filter(|c| match c {
            // What is noted tells two ways of paying apart.
            Cost::Do(effects) => matches!(effects[..], [Effect::Note(_)]),
            Cost::Named(_)
            | Cost::NonzeroX
            | Cost::XAtMost(_)
            | Cost::XIsOneOf { .. }
            | Cost::XOf(_)
            | Cost::OnlyChosenColor => false,
            _ => true,
        });
        let parts: Vec<String> = real.map(|c| c.to_string()).collect();
        write!(f, "{}", parts.join(", "))
    }
}

impl std::fmt::Display for Cost {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let n = |v: &Value| match v {
            Value::N(n) => n.to_string(),
            Value::X => "X".into(),
            _ => "some".into(),
        };
        match self {
            Cost::Mana(m) => write!(f, "{m}"),
            Cost::Tap => write!(f, "{{T}}"),
            Cost::Untap => write!(f, "{{Q}}"),
            Cost::SacrificeThis => write!(f, "sacrifice it"),
            Cost::DiscardThis => write!(f, "discard it"),
            Cost::ExileThis => write!(f, "exile it"),
            Cost::ReturnThis => write!(f, "return it to hand"),
            Cost::Sacrifice { power: Some(p), .. } => {
                write!(f, "sacrifice creatures with total power {}", n(p))
            }
            Cost::Sacrifice { count, .. } => write!(f, "sacrifice {}", n(count)),
            Cost::Discard { count, random, .. } => {
                write!(f, "discard {}{}", n(count), if *random { " at random" } else { "" })
            }
            Cost::DiscardHand => write!(f, "discard your hand"),
            Cost::RevealHand => write!(f, "reveal your hand"),
            Cost::ThisToBottom => write!(f, "put it on the bottom of your library"),
            Cost::Behold { count, exile, .. } => {
                write!(f, "behold {}{}", n(count), if *exile { " and exile it" } else { "" })
            }
            Cost::Put {
                count,
                from,
                to,
                bottom,
                ..
            } => {
                let place = if *bottom {
                    "the bottom of the library"
                } else {
                    &format!("{to:?}")
                };
                write!(f, "put {} from {from:?} into {place}", n(count))
            }
            Cost::RevealThis => write!(f, "reveal it"),
            Cost::PromiseOpponent => write!(f, "promise it to an opponent"),
            Cost::Do(effects) => match &effects[..] {
                [Effect::Note(word)] => write!(f, "{word}"),
                _ => Ok(()),
            },
            Cost::Reveal { count, .. } => write!(f, "reveal {}", n(count)),
            Cost::Exile {
                mana_value,
                until,
                count,
                from,
                or_from,
                ..
            } => {
                match mana_value {
                    Some(v) => write!(f, "exile cards with total mana value {} from {from:?}", n(v)),
                    None if until.is_some() => write!(f, "exile any number of cards from {from:?}"),
                    None => write!(f, "exile {} from {from:?}", n(count)),
                }?;
                or_from.map_or(Ok(()), |z| write!(f, " or {z:?}"))
            }
            Cost::UntapOthers { count, .. } => write!(f, "untap {}", n(count)),
            Cost::Unattach { count, .. } => write!(f, "unattach {}", n(count)),
            Cost::Return { count, .. } => write!(f, "return {} to hand", n(count)),
            Cost::TapOthers { power: Some(p), .. } => write!(f, "tap creatures with total power {}", n(p)),
            Cost::TapOthers { count, .. } => write!(f, "tap {}", n(count)),
            Cost::Mill(v) => write!(f, "mill {}", n(v)),
            Cost::ExileTop(v) => write!(f, "exile the top {} of your library", n(v)),
            Cost::PayLife(v) => write!(f, "pay {} life", n(v)),
            Cost::RemoveCounters { kind, count, .. } => {
                write!(f, "remove {} {}", n(count), kind.as_deref().unwrap_or("counters"))
            }
            Cost::PayCounters { kind, count } => write!(f, "pay {} {kind}", n(count)),
            Cost::AddCounters {
                kind, count, on: None, ..
            } => write!(f, "put {} {kind} on it", n(count)),
            Cost::AddCounters { kind, count, .. } => write!(f, "put {} {kind} on a permanent", n(count)),
            Cost::ExertThis => write!(f, "exert it"),
            Cost::Named(word) => write!(f, "{word}"),
            Cost::Waterbend(m) => write!(f, "waterbend {m}"),
            Cost::NonzeroX => write!(f, "X is not 0"),
            Cost::XAtMost(_) => write!(f, "X has a limit"),
            Cost::XIsOneOf { .. } => write!(f, "X is a certain number"),
            Cost::XOf(colors) => write!(f, "X only with mana of these colors: {colors:?}"),
            Cost::OnlyChosenColor => write!(f, "only with mana of the chosen color"),
            Cost::Generic(_) => write!(f, "{{X}}"),
            Cost::ManaXTimes(m) => write!(f, "{m} any number of times"),
            Cost::LessForIt(Value::ManaValueOf(_)) => write!(f, "its mana value less to pay"),
            Cost::LessForIt(Value::PowerOf(_)) => write!(f, "its power less to pay"),
            Cost::PlusItsCost => write!(f, "pay its mana cost"),
            Cost::LessItsCost => write!(f, "its mana cost less to pay"),
            Cost::LessForIt(_) => write!(f, "less to pay for it"),
            Cost::DifferentNames => write!(f, "all of them with different names"),
            Cost::SameOwner => write!(f, "all of them with the same owner"),
            Cost::Sharing(q) => write!(f, "with the same {}", format!("{q:?}").to_lowercase()),
            Cost::ToDo { action, .. } => write!(f, "its {action:?} cost").map(|_| ()),
            Cost::ItsMana { less, as_generic, .. } => {
                let what = if *as_generic { "mana value" } else { "mana cost" };
                write!(f, "its {what}")?;
                match less.is_free() {
                    true => Ok(()),
                    false => write!(f, " reduced by {less}"),
                }
            }
            Cost::Loyalty(n) => write!(f, "{n:+}"),
            Cost::LoyaltyMinusX => write!(f, "-X"),
            Cost::OneOf(all) => {
                let all: Vec<String> = all.iter().map(|c| c.to_string()).collect();
                write!(f, "{}", all.join(" or "))
            }
        }
    }
}
