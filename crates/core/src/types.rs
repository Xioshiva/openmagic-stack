//! Small shared vocabulary types.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! id_type {
    ($(#[$m:meta])* $name:ident, $inner:ty) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub $inner);
    };
}

id_type!(
    /// An object (card, token, spell or ability). An object that changes zones
    /// becomes a new object with a new id (rule 400.7).
    ObjectId,
    u32
);
id_type!(
    /// Seat number, starting at 0.
    PlayerId,
    u8
);
id_type!(
    /// A card definition inside a [`crate::CardDb`], and which of its sides:
    /// the front has the position of the card as its number.
    CardId,
    u32
);

/// Nobody's seat: whoever only watches. [`crate::Game::view`] then only has
/// what everybody can see.
pub const SPECTATOR: PlayerId = PlayerId(u8::MAX);

/// Life, damage, power, counters and mana stop growing here, however often
/// something doubles them. So there is always room to add a few of them up.
pub(crate) const MOST: i32 = 100_000_000;

/// Adding up numbers that can all be that large, and many of them.
pub(crate) trait AddUp: Iterator + Sized {
    fn add_up(self) -> i32
    where
        Self: Iterator<Item = i32>,
    {
        self.fold(0, i32::saturating_add)
    }
}
impl<I: Iterator> AddUp for I {}

impl CardId {
    const SIDE: u32 = 28;
    /// Numbers from here on belong to the rules themselves, not to a card.
    pub(crate) const BUILT_IN: u32 = (1 << Self::SIDE) - 64;
    /// The first of them stand for face-down cards, see [`crate::FaceDown`].
    pub(crate) const FACE_DOWN: u32 = 3;

    /// Whether this stands for a face-down card. It has no name then, and
    /// [`crate::CardDb::names`] does not list it.
    pub fn is_hidden(self) -> bool {
        self.is_built_in() && self.front().0 < Self::BUILT_IN + Self::FACE_DOWN
    }
    /// Whether this stands for something that is not a card, such as a
    /// face-down card or an emblem. [`crate::CardDb::card`] describes it.
    pub fn is_built_in(self) -> bool {
        self.front().0 >= Self::BUILT_IN
    }
    pub(crate) fn index(self) -> usize {
        self.front().0 as usize
    }
    /// The card itself: the front of a double-faced card, both halves of a split card.
    pub fn front(self) -> CardId {
        CardId(self.0 & ((1 << Self::SIDE) - 1))
    }
    /// 0 for the card itself, 1 for the first of its other faces.
    pub fn side(self) -> u8 {
        (self.0 >> Self::SIDE) as u8
    }
    pub fn on_side(self, side: u8) -> CardId {
        CardId(self.front().0 | (side as u32) << Self::SIDE)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Color {
    W,
    U,
    B,
    R,
    G,
}

impl Color {
    pub const ALL: [Color; 5] = [Color::W, Color::U, Color::B, Color::R, Color::G];

    pub fn name(self) -> &'static str {
        ["white", "blue", "black", "red", "green"][self as usize]
    }
    /// The colour that one of the letters "WUBRG" stands for.
    pub fn from_letter(letter: &str) -> Option<Color> {
        Color::ALL.into_iter().find(|c| format!("{c:?}") == letter)
    }
}

/// The six types of mana (rule 106.1b).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum ManaType {
    W,
    U,
    B,
    R,
    G,
    C,
}

impl ManaType {
    pub const ALL: [ManaType; 6] = [
        ManaType::W,
        ManaType::U,
        ManaType::B,
        ManaType::R,
        ManaType::G,
        ManaType::C,
    ];
}

impl From<Color> for ManaType {
    fn from(c: Color) -> Self {
        ManaType::ALL[c as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Stack,
    Exile,
    Command,
    /// The sideboard, which is outside the game (rule 400.11).
    Outside,
    /// What the winner will own (rule 407).
    Ante,
}

impl Zone {
    /// Not everybody can look at the cards there (rule 400.2).
    pub(crate) fn is_secret(self) -> bool {
        matches!(self, Zone::Library | Zone::Hand | Zone::Outside)
    }
}

/// One zone or several, which are a list in JSON. Any zone if there are none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Zones(pub Vec<Zone>);

impl Zones {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn allow(&self, z: Zone) -> bool {
        self.0.is_empty() || self.0.contains(&z)
    }
}

impl<'de> Deserialize<'de> for Zones {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Form {
            One(Zone),
            Several(Vec<Zone>),
        }
        Ok(Zones(match Form::deserialize(d)? {
            Form::One(z) => vec![z],
            Form::Several(all) => all,
        }))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardType {
    Artifact,
    Battle,
    /// Stays in the command zone for the whole game (rule 315).
    Conspiracy,
    Creature,
    /// Waits outside the game until somebody ventures into it (rule 309).
    Dungeon,
    Enchantment,
    Instant,
    Kindred,
    Land,
    Planeswalker,
    Sorcery,
}

impl CardType {
    pub const ALL: [CardType; 11] = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Conspiracy,
        CardType::Creature,
        CardType::Dungeon,
        CardType::Enchantment,
        CardType::Instant,
        CardType::Kindred,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Sorcery,
    ];

    /// What it is called in card definitions.
    pub fn word(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Supertype {
    Basic,
    Legendary,
    Snow,
    World,
}

/// Whether it is day or night (rule 732).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayTime {
    Day,
    Night,
}

/// Steps and main phases in turn order (rule 500.1).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Untap,
    Upkeep,
    Draw,
    PrecombatMain,
    BeginCombat,
    DeclareAttackers,
    DeclareBlockers,
    FirstStrikeDamage,
    CombatDamage,
    EndCombat,
    PostcombatMain,
    End,
    Cleanup,
}

impl Step {
    pub fn is_main(self) -> bool {
        matches!(self, Step::PrecombatMain | Step::PostcombatMain)
    }
}

/// Something that can be targeted, attacked or dealt damage.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Object(ObjectId),
    Player(PlayerId),
}

impl Target {
    pub fn object(self) -> Option<ObjectId> {
        match self {
            Target::Object(o) => Some(o),
            _ => None,
        }
    }
    pub fn player(self) -> Option<PlayerId> {
        match self {
            Target::Player(p) => Some(p),
            _ => None,
        }
    }
}

pub mod counters {
    pub const PLUS_ONE: &str = "+1/+1";
    pub const MINUS_ONE: &str = "-1/-1";
    pub const LOYALTY: &str = "loyalty";
    /// The defense of a battle (rule 310.4c).
    pub const DEFENSE: &str = "defense";
    pub const LORE: &str = "lore";
    /// On players. Energy, experience and others need no name here.
    pub const POISON: &str = "poison";
    pub const RAD: &str = "rad";
    /// Players pay with them for stickers (rule 107.17).
    pub const TICKET: &str = "ticket";
    /// It loses one of these instead of untapping (rule 122.1d).
    pub const STUN: &str = "stun";
    /// It loses one of these instead of being destroyed by an effect or dealt
    /// damage (rule 122.1c).
    pub const SHIELD: &str = "shield";
    /// It is exiled instead of going to the graveyard (rule 122.1h).
    pub const FINALITY: &str = "finality";
    /// On an Equipment: the creature that it is attached to gets +1/+0 for each
    /// (rule 122.1j).
    pub const HONE: &str = "hone";
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Player {}", u32::from(self.0) + 1)
    }
}
