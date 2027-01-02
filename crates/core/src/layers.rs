//! The layer system (rule 613): what every permanent is right now, after all
//! continuous effects.

use crate::card::*;
use crate::chars::*;
use crate::chosen::Chosen;
use crate::effects::EffectCtx;
use crate::game::{Game, Object, Player};
use crate::keywords::plain_keyword;
use crate::prepared::PREPARED;
use crate::stickers::{with_word, Placed};
use crate::subtypes::subtype_of;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Layer {
    /// Worked out before, by [`Game::note_copies`].
    Copy,
    /// "Saddled" and the like, which everything else can ask about.
    Marks,
    Control,
    Text,
    Type,
    Color,
    Ability,
    PtDefine,
    PtSet,
    PtModify,
    PtSwitch,
    Rules,
}
pub(crate) const LAYERS: [Layer; 11] = [
    Layer::Marks,
    Layer::Control,
    Layer::Text,
    Layer::Type,
    Layer::Color,
    Layer::Ability,
    Layer::PtDefine,
    Layer::PtSet,
    Layer::PtModify,
    Layer::PtSwitch,
    Layer::Rules,
];

pub(crate) fn layer_of(m: &Modification) -> Layer {
    use Modification::*;
    match m {
        NoManaCost | StartingLoyalty(_) | ThisAbility | Become(_) => Layer::Copy,
        GainControl | ControlledBy(_) | Controller(_) => Layer::Control,
        SetName(_)
        | EveryCreatureName
        | AddWord { .. }
        | ChangeWord(_)
        | TextBox(_)
        | FullTextOf(_)
        | FullText(_)
        | BecomeNoted => Layer::Text,
        Chosen(ChosenAs::ColorWords | ChosenAs::SetName) => Layer::Text,
        AddType(_)
        | RemoveType(_)
        | SetTypes(_)
        | AddSubtype(_)
        | SetCreatureTypes(_)
        | SetSubtypes(_)
        | SetCreatureTypesOf(_)
        | SetLandTypes(_)
        | EveryCreatureType
        | AddSupertype(_)
        | RemoveSupertype(_) => Layer::Type,
        AddColor(_) | SetColors(_) | Chosen(ChosenAs::AddColor | ChosenAs::SetColor) => Layer::Color,
        Chosen(_) => Layer::Type,
        AddKeyword(_)
        | RemoveKeyword(_)
        | LoseNamed(_)
        | CantHave(_)
        | AddAbility(_)
        | LoseThisAbility
        | LoseAbility(_)
        | Enchants(_)
        | AddAbilitiesOf { .. }
        | AddKeywordsOf { .. }
        | AddStickerAbilities(_)
        | LoseNonManaAbilities
        | LoseAllAbilities => Layer::Ability,
        DefinePt(..) => Layer::PtDefine,
        SetPt(..) => Layer::PtSet,
        AddPt(..) => Layer::PtModify,
        SwitchPt => Layer::PtSwitch,
        Rule(_)
        | BlockMore(_)
        | MoreLoyalty(_)
        | ManaCostsLife(_)
        | MoreUses { .. }
        | BlockedOnlyBy(_)
        | BlocksOnly(_)
        | Combat(_)
        | CrewPower(_)
        | AttachedOnlyTo(_)
        | MaxCounters { .. }
        | SaddlePower(_)
        | CrewTimes(_)
        | StationTimes(_)
        | CantBeTargetOf(_)
        | CantBeAttached(_)
        | EntersWith(_) => Layer::Rules,
        Mark(_) => Layer::Marks,
        LateMark(_) => Layer::Rules,
    }
}

/// What effects read and change, to find out which could depend on another.
pub(crate) mod about {
    pub const CONTROL: u16 = 1;
    pub const TYPES: u16 = 2;
    pub const COLORS: u16 = 4;
    pub const KEYWORDS: u16 = 8;
    pub const POWER: u16 = 16;
    /// Whether an ability is still there.
    pub const ABILITIES: u16 = 32;
    /// Which abilities there are, for effects that give the same ones to others.
    pub const GIVEN: u16 = 64;
    /// What [`super::Scene`] has: whose turn it is, life, hands, graveyards, attackers.
    pub const SCENE: u16 = 128;
    /// Anything that neither [`super::Basis`] nor [`super::Scene`] notes: what is tapped, cards
    /// in exile, what happened before. While such an effect is there, everything is worked
    /// out again each time. A new filter, value, condition or modification gets this
    /// unless it only looks at characteristics or at what those two have.
    pub const OUTSIDE: u16 = 256;
}

fn changes(m: &Modification) -> u16 {
    use Modification::*;
    match m {
        LoseAllAbilities | LoseNonManaAbilities => about::KEYWORDS | about::ABILITIES | about::GIVEN,
        SetLandTypes(_) | Chosen(ChosenAs::SetLandType) => {
            about::TYPES | about::KEYWORDS | about::ABILITIES | about::GIVEN
        }
        AddKeyword(_) | RemoveKeyword(_) | LoseNamed(_) | CantHave(_) => about::KEYWORDS | about::GIVEN,
        AddKeywordsOf { .. } | AddStickerAbilities(_) => about::KEYWORDS | about::GIVEN,
        AddAbility(_) | AddAbilitiesOf { .. } => about::GIVEN,
        LoseAbility(_) => about::ABILITIES | about::GIVEN,
        _ => match layer_of(m) {
            Layer::Control => about::CONTROL,
            Layer::Type => about::TYPES,
            Layer::Color => about::COLORS,
            Layer::Copy | Layer::Marks | Layer::Text | Layer::Ability | Layer::Rules => 0,
            Layer::PtDefine | Layer::PtSet | Layer::PtModify | Layer::PtSwitch => about::POWER,
        },
    }
}

fn filter_reads(f: &Filter) -> u16 {
    match f {
        Filter::Type(_) | Filter::Supertype(_) | Filter::Subtype(_) => about::TYPES,
        Filter::Color(_) | Filter::Colorless => about::COLORS,
        Filter::Keyword(_) | Filter::HasKeyword(_) => about::KEYWORDS,
        Filter::NoAbilities => about::KEYWORDS | about::ABILITIES,
        Filter::Controller(_) | Filter::ControlledByPlayer(_) | Filter::Chosen(Topic::Player) => about::CONTROL,
        Filter::Chosen(Topic::Color) => about::COLORS,
        Filter::Chosen(_) => about::TYPES,
        Filter::ControlledBy(s) => about::CONTROL | sel_reads(s),
        Filter::OwnedBy(s) | Filter::Is(s) | Filter::AttachedTo(s) => sel_reads(s),
        Filter::Blocks(s)
        | Filter::BlockedBy(s)
        | Filter::BandedWith(s)
        | Filter::AttackingPlayer(s)
        | Filter::AttackingNear(s)
        | Filter::ProtectedBy(s)
        | Filter::CouldBeTargetOf(s)
        | Filter::CouldEnchant(s)
        | Filter::EnchantableBy(s)
        | Filter::Was(s) => about::OUTSIDE | sel_reads(s),
        Filter::SummoningSick => about::OUTSIDE | about::TYPES | about::KEYWORDS,
        Filter::PowerAtLeast(v) | Filter::PowerAtMost(v) | Filter::ToughnessAtMost(v) => {
            about::POWER | about::TYPES | value_reads(v)
        }
        Filter::MoreToughnessThanPower
        | Filter::MoreThanBasePower
        | Filter::BasePower(_)
        | Filter::Odd(_)
        | Filter::OddAsChosen(_)
        | Filter::BaseToughness(_) => about::POWER | about::TYPES,
        Filter::HasActivated
        | Filter::ActivatedAtLeast(_)
        | Filter::HasTapAbility
        | Filter::HasManaAbility
        | Filter::HasOtherAbility => about::ABILITIES | about::KEYWORDS | about::TYPES | about::GIVEN,
        Filter::RepeatsManaSymbol | Filter::ManaCosts(_) => about::OUTSIDE,
        Filter::Under { what, .. } => about::OUTSIDE | filter_reads(what),
        Filter::Where(c) => condition_reads(c),
        Filter::ManaValueAtLeast(v) | Filter::ManaValueAtMost(v) => value_reads(v),
        Filter::All(v) | Filter::AnyOf(v) => v.iter().fold(0, |r, f| r | filter_reads(f)),
        Filter::Not(f) | Filter::HasAttached(f) => filter_reads(f),
        Filter::AttackingA(f) | Filter::Keeps(f) => about::OUTSIDE | filter_reads(f),
        // It looks at what was true then, seen by whoever controls the source now.
        Filter::ThisTurn(_) => about::OUTSIDE | about::CONTROL,
        Filter::Any
        | Filter::This
        | Filter::Other
        | Filter::Host
        | Filter::Token
        | Filter::Owner(_)
        | Filter::Named(_)
        | Filter::HasCounter(_)
        | Filter::HasCounters
        | Filter::OnBattlefield => 0,
        Filter::Giver
        | Filter::Tapped
        | Filter::Blocking
        | Filter::Unblocked
        | Filter::Blocked
        | Filter::FaceDown
        | Filter::CardType(_)
        | Filter::HasLockedDoor
        | Filter::DoubleFaced
        | Filter::Transformed
        | Filter::ExiledWithThis
        | Filter::ExiledBy(_)
        | Filter::InZone(_)
        | Filter::Goaded
        | Filter::HadToAttack
        | Filter::HasDealtDamage
        | Filter::HasDealtCombatDamage
        | Filter::Marked(_)
        | Filter::Commander
        | Filter::SingleTarget
        | Filter::WithTargets
        | Filter::ActivatedAbility
        | Filter::TriggeredAbility
        | Filter::AbilityCalled(_)
        | Filter::CastAs(_)
        | Filter::Modal
        | Filter::CastFrom(_)
        | Filter::MayBeCast(_)
        | Filter::XInCost
        | Filter::HasAdventure
        | Filter::Paid(_) => about::OUTSIDE,
        Filter::Attacking => about::SCENE,
        Filter::OutsideIdentity => about::OUTSIDE | about::COLORS | about::CONTROL,
        Filter::FirstEachTurn(_) => about::OUTSIDE | about::CONTROL,
        Filter::CastAsNumber(_)
        | Filter::BeganUntapped
        | Filter::NewlyControlled
        | Filter::CouldAttack
        | Filter::WasExiledWithThis
        | Filter::CreatedWithThis => about::OUTSIDE,
        Filter::HasEnchant(_) => about::OUTSIDE | about::ABILITIES,
        Filter::Drafted { .. } => about::OUTSIDE | about::TYPES | about::COLORS,
        Filter::CouldProduce(_) => about::OUTSIDE | about::ABILITIES | about::TYPES | about::CONTROL | about::GIVEN,
        Filter::TargetsOnly(kind) | Filter::Targets(kind) => about::OUTSIDE | kind_reads(kind),
        Filter::Shares { what, with, .. } => quality_reads(*what) | sel_reads(with),
        Filter::RingBearer => about::OUTSIDE | about::CONTROL,
        Filter::AttachedToOwn => about::CONTROL,
        Filter::Paired | Filter::Noted | Filter::Stickered(_) => about::OUTSIDE,
    }
}

fn kind_reads(k: &TargetKind) -> u16 {
    match k {
        TargetKind::AnyTarget => about::TYPES,
        TargetKind::Player(_) => 0,
        TargetKind::PlayerWho(w) => sel_reads(&w.one_of),
        TargetKind::Permanent(f) | TargetKind::Spell(f) | TargetKind::Ability(f) => filter_reads(f),
        TargetKind::CardIn { filter, .. } => filter_reads(filter),
        TargetKind::AnyOf(all) => all.iter().fold(0, |n, k| n | kind_reads(k)),
    }
}

fn quality_reads(q: Quality) -> u16 {
    match q {
        Quality::CardType
        | Quality::PermanentType
        | Quality::Supertype
        | Quality::Subtype
        | Quality::CreatureType
        | Quality::PlaneswalkerType
        | Quality::BasicLandType => about::TYPES,
        Quality::Color => about::COLORS,
        Quality::Power | Quality::Toughness => about::POWER,
        Quality::Controller => about::CONTROL,
        Quality::Name | Quality::ManaValue | Quality::ManaCost | Quality::Owner => 0,
        Quality::Life | Quality::Counter | Quality::DamageDealt => about::OUTSIDE,
    }
}

fn sel_reads(s: &Sel) -> u16 {
    match s {
        Sel::Each(f) => filter_reads(f),
        Sel::OnStack(_) | Sel::DamageSources => about::OUTSIDE,
        Sel::CardsIn { zone, who, filter } => {
            let zone = match zone {
                Zone::Graveyard => about::SCENE,
                _ => about::OUTSIDE,
            };
            zone | sel_reads(who) | filter_reads(filter)
        }
        Sel::TopCards { who, count } | Sel::BottomCards { who, count } => {
            about::OUTSIDE | sel_reads(who) | value_reads(count)
        }
        Sel::TopOfGraveyard { who, count, what, .. } => {
            about::OUTSIDE | sel_reads(who) | value_reads(count) | filter_reads(what)
        }
        Sel::Among { those, what } => sel_reads(those) | filter_reads(what),
        Sel::ControllerOf(s) => about::CONTROL | sel_reads(s),
        Sel::OwnerOf(s) | Sel::AttachedTo(s) => sel_reads(s),
        Sel::PartnerOf(s)
        | Sel::Defending(s)
        | Sel::Now(s)
        | Sel::SplicedOnto(s)
        | Sel::AttackedBy(s)
        | Sel::TargetsOf(s)
        | Sel::HurtBy(s)
        | Sel::Newest(s)
        | Sel::Became(s) => about::OUTSIDE | sel_reads(s),
        Sel::Except(a, b) => sel_reads(a) | sel_reads(b),
        Sel::Together(all) => all.iter().fold(0, |r, s| r | sel_reads(s)),
        Sel::PlayersWho(s, c) => sel_reads(s) | condition_reads(c),
        // They all look at who controls the source.
        Sel::You => about::CONTROL,
        Sel::EachOpponent => about::SCENE | about::CONTROL,
        Sel::EachPlayer => about::SCENE,
        // Here it is only said of one player after the other: "an opponent has 10 or less life".
        Sel::ThatPlayer => 0,
        Sel::This | Sel::That | Sel::Host | Sel::EnchantedPlayer | Sel::These(_) => 0,
        Sel::Target(_)
        | Sel::Those
        | Sel::ThosePlayers
        | Sel::Last
        | Sel::Damaged
        | Sel::Drawn
        | Sel::Affected
        | Sel::Moved
        | Sel::MovedTo(_)
        | Sel::Paid
        | Sel::Convoked
        | Sel::Promised
        | Sel::Voters(_)
        | Sel::VotersOfNumber(_)
        | Sel::Voted
        | Sel::MostVoted
        | Sel::VotedAsYou
        | Sel::VotedDifferently
        | Sel::Giver
        | Sel::Aimed
        | Sel::ChosenPlayer
        | Sel::YourCommanders
        | Sel::Picked
        | Sel::Rest
        | Sel::Dug
        | Sel::Searched
        | Sel::Agreed
        | Sel::Whom
        | Sel::AttackedPlayers
        | Sel::NotedPlayers(_)
        | Sel::ObjectsOf(_)
        | Sel::LastOf(_)
        | Sel::LastNoted
        | Sel::AllNoted => about::OUTSIDE,
        Sel::StartingWith(s) | Sel::LeftOf(s) | Sel::RightOf(s) => about::OUTSIDE | sel_reads(s),
    }
}

fn value_reads(v: &Value) -> u16 {
    match v {
        Value::N(_) | Value::StartingLife => 0,
        Value::Count(f) => filter_reads(f),
        Value::CountSel(s) | Value::ManaValueOf(s) | Value::ToxicOf(s) | Value::KeywordOf { of: s, .. } => sel_reads(s),
        Value::CountersOn { on, .. } => sel_reads(on),
        Value::PowerOf(s) | Value::ToughnessOf(s) | Value::BasePowerOf(s) | Value::BaseToughnessOf(s) => {
            about::POWER | sel_reads(s)
        }
        Value::Kinds { of, what }
        | Value::Alike { of, what }
        | Value::Greatest { of, what }
        | Value::Least { of, what } => quality_reads(*what) | sel_reads(of),
        Value::Plus(v) | Value::Times(v) => v.iter().fold(0, |r, v| r | value_reads(v)),
        Value::Half { of, .. } | Value::PowerOfTwo(of) => value_reads(of),
        Value::Share { of, parts, .. } => value_reads(of) | value_reads(parts),
        Value::Highest { among, value } | Value::Lowest { among, value } => sel_reads(among) | value_reads(value),
        Value::If {
            condition,
            then,
            otherwise,
        } => condition_reads(condition) | value_reads(then) | value_reads(otherwise),
        Value::DoneTo(s)
        | Value::ExcessOn(s)
        | Value::ManaSymbols { of: s, .. }
        | Value::GenericOf(s)
        | Value::TimesMutated(s)
        | Value::StationPowerOf(s)
        | Value::TypesNotedFor(s) => about::OUTSIDE | sel_reads(s),
        Value::LifeOf(s)
        | Value::HandSizeOf(s)
        | Value::PoisonOf(s)
        | Value::Tally {
            who: s,
            of: Tally::Speed,
        } => about::SCENE | sel_reads(s),
        Value::Devotion(_)
        | Value::Happened(_)
        | Value::TotalOf(_)
        | Value::MostOf(_)
        | Value::ObjectsOf(_)
        | Value::PlayersOf(_) => about::OUTSIDE | about::CONTROL,
        Value::HappenedTo { who, .. } => about::OUTSIDE | about::CONTROL | sel_reads(who),
        Value::Stickers(v) => about::OUTSIDE | sel_reads(&v.on),
        Value::AlikeStored(s)
        | Value::RemovedFor(s)
        | Value::LifePaidFor(s)
        | Value::SacrificedFor(s)
        | Value::ModesChosen(s)
        | Value::LifeBefore(s)
        | Value::VotedNumber(s) => about::OUTSIDE | sel_reads(s),
        Value::WouldBeExcess { amount, on } => about::OUTSIDE | value_reads(amount) | sel_reads(on),
        Value::VotesFor(s)
        | Value::CommandZoneCasts(s)
        | Value::ManaSpentOn(s)
        | Value::ColorsSpentOn(s)
        | Value::XOf(s)
        | Value::TimesPaidFor { of: s, .. }
        | Value::HandAtTurnStart(s)
        | Value::LifeAtTurnStart(s)
        | Value::SpentOf { on: Some(s), .. } => about::OUTSIDE | sel_reads(s),
        Value::UnlockedDoors(f) => about::OUTSIDE | filter_reads(f),
        Value::Party(s) => about::OUTSIDE | about::TYPES | about::CONTROL | sel_reads(s),
        Value::Tally { who, .. } => about::OUTSIDE | sel_reads(who),
        Value::AddedUp(s) | Value::UnspentMana(s) | Value::UnspentManaOf { who: s, .. } => {
            about::OUTSIDE | sel_reads(s)
        }
        Value::X
        | Value::ThatMuch
        | Value::TimesPaid(_)
        | Value::ManaSpent
        | Value::Votes(_)
        | Value::HighestVote
        | Value::LowestVote
        | Value::CountedAsCast(_)
        | Value::ColorsSpent
        | Value::ChosenNumber
        | Value::Rolled
        | Value::HighestRoll
        | Value::LowestRoll
        | Value::OtherRoll
        | Value::DifferentRolls
        | Value::AlikeRolls
        | Value::RollsOf(_)
        | Value::EvenRolls
        | Value::OddRolls
        | Value::CountersRemoved
        | Value::PlayerCounters { .. }
        | Value::SnowSpent
        | Value::PaidWithLife
        | Value::IdentityColors
        | Value::PlayersLost
        | Value::DraftNumber(_)
        | Value::DraftRemoved { .. }
        | Value::CastThisGame(_)
        | Value::CycledThisGame(_)
        | Value::TimesResolved
        | Value::AttackPower
        | Value::SpentOf { on: None, .. } => about::OUTSIDE,
    }
}

/// Whether it only chooses cards that are not on the battlefield.
fn in_other_zones(s: &Sel) -> bool {
    match s {
        Sel::CardsIn { zone, .. } => *zone != Zone::Battlefield,
        Sel::TopCards { .. } | Sel::BottomCards { .. } | Sel::TopOfGraveyard { .. } => true,
        _ => false,
    }
}

fn condition_reads(c: &Condition) -> u16 {
    match c {
        Condition::AtLeast(a, b) => value_reads(a) | value_reads(b),
        Condition::Prime(n) => value_reads(n),
        Condition::Matches(s, f) => sel_reads(s) | filter_reads(f),
        Condition::AreAmong(a, b) => sel_reads(a) | sel_reads(b),
        Condition::Not(c) => condition_reads(c),
        Condition::All(v) | Condition::AnyOf(v) => v.iter().fold(0, |r, c| r | condition_reads(c)),
        Condition::SharesProducedColor(s) => about::OUTSIDE | about::COLORS | sel_reads(s),
        Condition::YourTurn => about::SCENE | about::CONTROL,
        Condition::TurnOf(s) => about::SCENE | sel_reads(s),
        Condition::During(_) => about::SCENE,
        Condition::ExtraTurn | Condition::StartingPlayer | Condition::PoolUsed => about::OUTSIDE | about::CONTROL,
        Condition::FirstUpkeep(s) | Condition::HasTitle { who: s, .. } => about::OUTSIDE | sel_reads(s),
        Condition::CameSinceUpkeep(s) => about::OUTSIDE | about::CONTROL | sel_reads(s),
        Condition::CompletedDungeon(_) => about::OUTSIDE | about::CONTROL,
        Condition::WouldDestroy { spell, what } => about::OUTSIDE | sel_reads(spell) | filter_reads(what),
        Condition::AnyPlayer(s, c) => about::SCENE | sel_reads(s) | condition_reads(c),
        Condition::LastTurn { is: c, .. } | Condition::LastCombat { is: c, .. } => about::OUTSIDE | condition_reads(c),
        Condition::ThisCombat(c) | Condition::ThisStep(c) => about::OUTSIDE | condition_reads(c),
        Condition::StruckBy { .. }
        | Condition::Time(_)
        | Condition::Kicked
        | Condition::Done
        | Condition::Paid(_)
        | Condition::CastAs(_)
        | Condition::WasCast
        | Condition::CastOffTime
        | Condition::Chose(_)
        | Condition::AsCast(_)
        | Condition::CastFrom(_) => about::OUTSIDE,
    }
}

pub(crate) fn numbers(m: &Modification) -> [Option<&Value>; 2] {
    match m {
        Modification::DefinePt(p, t) | Modification::SetPt(p, t) => [p.as_ref(), t.as_ref()],
        Modification::AddPt(p, t) => [Some(p), Some(t)],
        Modification::BlockMore(n) => [Some(n), None],
        _ => [None, None],
    }
}

/// What +X/+X or -X/-X comes to, where X is 0 if it would be negative (rule
/// 107.1b). A minus sign in front of it is a factor of -1.
pub(crate) fn added(v: &Value, number: &dyn Fn(&Value) -> i32, is: &dyn Fn(&Condition) -> bool) -> i32 {
    match v {
        Value::N(n) => *n,
        Value::Times(all) => all.iter().map(|v| added(v, number, is)).fold(1, i32::saturating_mul),
        Value::If {
            condition,
            then,
            otherwise,
        } => added(if is(condition) { then } else { otherwise }, number, is),
        v => number(v).max(0),
    }
}

/// The same once they are numbers.
pub(crate) fn fixed_numbers(m: &Modification) -> [Option<i32>; 2] {
    numbers(m).map(|v| match v {
        Some(Value::N(n)) => Some(*n),
        _ => None,
    })
}

/// An ability of a permanent: which one it is, and how many equal ones the
/// permanent has before it.
type Key = (ObjectId, usize, usize);

/// What a permanent is before any effect, so that it is not worked out (and copied)
/// each time again.
#[derive(Clone, Debug)]
pub(crate) struct Start {
    base: Arc<Characteristics>,
    prepared: bool,
    now: Arc<Characteristics>,
    /// The same after the layer for types, if nothing changed it until then.
    typed: Arc<Characteristics>,
}

impl Start {
    fn new(base: &Arc<Characteristics>, o: &Object) -> Self {
        let mut now = base.clone();
        if now.controller != o.controller {
            Arc::make_mut(&mut now).controller = o.controller;
        }
        if o.prepared.is_some() {
            Arc::make_mut(&mut now).marks.insert(PREPARED.into());
        }
        let mut typed = now.clone();
        finish_types(&mut typed);
        Start {
            base: base.clone(),
            prepared: o.prepared.is_some(),
            now,
            typed,
        }
    }

    /// Whether the permanent still starts like this.
    fn fits(&self, base: &Arc<Characteristics>, o: &Object) -> bool {
        Arc::ptr_eq(&self.base, base) && self.now.controller == o.controller && self.prepared == o.prepared.is_some()
    }
}

/// What follows from the types of a permanent.
fn finish_types(c: &mut Arc<Characteristics>) {
    // Basic land types bring their mana ability (rule 305.6).
    if c.is(CardType::Land) {
        for (name, color) in BASIC_LAND_TYPES {
            if c.subtypes.contains(name) {
                Arc::make_mut(c).abilities.push(basic_land_ability(color));
            }
        }
    }
    // What becomes a creature and is not told how large it is, is 0/0.
    if c.is_creature() && (c.power.is_none() || c.toughness.is_none()) {
        let c = Arc::make_mut(c);
        c.power.get_or_insert(0);
        c.toughness.get_or_insert(0);
        (c.base_power, c.base_toughness) = (c.power, c.toughness);
    }
}

/// What the characteristics were last worked out from. Most of the time something
/// happens, this stays the same, and then so do they, unless an effect looks at more
/// than that (see [`about::SCENE`] and [`about::OUTSIDE`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct Basis {
    /// The permanents, and then what acts from elsewhere.
    objects: Vec<Noted>,
    floating: Vec<Acting>,
    beyond: CharMap,
    /// What else effects look at, if they look at anything there.
    scene: Option<Scene>,
    /// Whether an effect looks at more than that.
    outside: bool,
    /// Whether an ability does something to cards outside the battlefield.
    elsewhere: bool,
}

/// What effects can see beside the permanents, as far as it is often asked for.
#[derive(Clone, Debug, PartialEq)]
struct Scene {
    active: PlayerId,
    step: Step,
    players: Vec<Seat>,
    attackers: Vec<ObjectId>,
}

/// The part of it that is about a player.
#[derive(Clone, Debug, PartialEq)]
struct Seat {
    life: i32,
    hand: usize,
    poison: u32,
    speed: u32,
    lost: bool,
    graveyard: Vec<ObjectId>,
}

impl Scene {
    fn of(g: &Game) -> Self {
        let player = |p: &Player| Seat {
            life: p.life,
            hand: p.hand.len(),
            poison: p.poison(),
            speed: p.status.speed,
            lost: p.lost,
            graveyard: p.graveyard.clone(),
        };
        let attackers = g.combat.iter().flat_map(|c| &c.attackers);
        Scene {
            active: g.active,
            step: g.step,
            players: g.players.iter().map(player).collect(),
            attackers: attackers.map(|a| a.id).collect(),
        }
    }
}

/// What a permanent is before any effect, and what else effects can see about it.
#[derive(Clone, Debug)]
struct Noted {
    id: ObjectId,
    base: Arc<Characteristics>,
    controller: PlayerId,
    prepared: bool,
    timestamp: u64,
    attached_to: Option<ObjectId>,
    on_player: Option<PlayerId>,
    chosen: Option<Arc<Chosen>>,
    counters: BTreeMap<String, u32>,
    counter_times: BTreeMap<String, u64>,
    stickers: Vec<Placed>,
}

impl Noted {
    fn new(base: &Arc<Characteristics>, o: &Object) -> Self {
        Noted {
            id: o.id,
            base: base.clone(),
            controller: o.controller,
            prepared: o.prepared.is_some(),
            timestamp: o.timestamp,
            attached_to: o.attached_to,
            on_player: o.on_player,
            chosen: o.chosen.clone(),
            counters: o.counters.clone(),
            counter_times: o.counter_times.clone(),
            stickers: o.stickers.clone(),
        }
    }

    fn fits(&self, base: &Arc<Characteristics>, o: &Object) -> bool {
        self.id == o.id
            && Arc::ptr_eq(&self.base, base)
            && self.controller == o.controller
            && self.prepared == o.prepared.is_some()
            && self.timestamp == o.timestamp
            && self.attached_to == o.attached_to
            && self.on_player == o.on_player
            && self.chosen == o.chosen
            && self.counters == o.counters
            && self.counter_times == o.counter_times
            && self.stickers == o.stickers
    }
}

/// One of [`Game::floating`]. What it does stays the same from its beginning.
#[derive(Clone, Debug)]
struct Acting {
    /// See [`Game::acts_now`].
    now: bool,
    timestamp: u64,
    source: ObjectId,
    controller: PlayerId,
    objects: Vec<ObjectId>,
}

impl Acting {
    fn new(f: &FloatingEffect, now: bool) -> Self {
        Acting {
            now,
            timestamp: f.timestamp,
            source: f.source,
            controller: f.controller,
            objects: f.objects.clone(),
        }
    }

    fn fits(&self, f: &FloatingEffect, now: bool) -> bool {
        self.now == now
            && self.timestamp == f.timestamp
            && self.source == f.source
            && self.controller == f.controller
            && self.objects == f.objects
    }
}

/// What a modification reads as it is applied.
fn modification_reads(m: &Modification) -> u16 {
    use Modification::*;
    match m {
        DefinePt(a, b) | SetPt(a, b) => [a, b].into_iter().flatten().fold(0, |r, v| r | value_reads(v)),
        AddPt(a, b) => value_reads(a) | value_reads(b),
        BlockMore(n) => value_reads(n),
        AddAbilitiesOf { of, .. }
        | AddKeywordsOf { of, .. }
        | AddStickerAbilities(of)
        | FullTextOf(of)
        | ControlledBy(of)
        | SetCreatureTypesOf(of) => sel_reads(of),
        BecomeNoted => about::OUTSIDE,
        // [`Basis`] has what was chosen for a permanent. What they give is given as it is,
        // and only asks something later.
        Chosen(_)
        | NoManaCost
        | StartingLoyalty(_)
        | ThisAbility
        | Become(_)
        | GainControl
        | Controller(_)
        | SetName(_)
        | EveryCreatureName
        | AddWord { .. }
        | ChangeWord(_)
        | TextBox(_)
        | FullText(_)
        | AddType(_)
        | RemoveType(_)
        | SetTypes(_)
        | AddSubtype(_)
        | SetCreatureTypes(_)
        | SetSubtypes(_)
        | SetLandTypes(_)
        | EveryCreatureType
        | AddSupertype(_)
        | RemoveSupertype(_)
        | AddColor(_)
        | SetColors(_)
        | AddKeyword(_)
        | RemoveKeyword(_)
        | LoseNamed(_)
        | CantHave(_)
        | AddAbility(_)
        | LoseThisAbility
        | LoseAbility(_)
        | Enchants(_)
        | LoseNonManaAbilities
        | LoseAllAbilities
        | SwitchPt
        | Rule(_)
        | MoreLoyalty(_)
        | ManaCostsLife(_)
        | MoreUses { .. }
        | BlockedOnlyBy(_)
        | BlocksOnly(_)
        | Combat(_)
        | CrewPower(_)
        | AttachedOnlyTo(_)
        | MaxCounters { .. }
        | SaddlePower(_)
        | CrewTimes(_)
        | StationTimes(_)
        | CantBeTargetOf(_)
        | CantBeAttached(_)
        | EntersWith(_)
        | Mark(_)
        | LateMark(_) => 0,
    }
}

fn all_reads(gives: &[Modification]) -> u16 {
    gives.iter().fold(0, |r, m| r | modification_reads(m))
}

impl Static {
    /// What it looks at, see [`about`].
    fn looks_at(&self) -> u16 {
        let condition = self.condition.as_ref().map_or(0, condition_reads);
        condition | filter_reads(&self.affects) | all_reads(&self.gives)
    }
}

impl FloatingEffect {
    fn looks_at(&self) -> u16 {
        // Its source can be anything that once was there.
        let chosen = |m: &Modification| matches!(m, Modification::Chosen(_));
        let source = if self.gives.iter().any(chosen) {
            about::OUTSIDE
        } else {
            0
        };
        source | self.matching.as_ref().map_or(0, filter_reads) | all_reads(&self.gives)
    }
}

/// A set of layers.
#[derive(Clone, Copy, Default)]
struct Layers(u16);

impl Layers {
    fn of(mods: &[Modification]) -> Self {
        Layers(mods.iter().fold(0, |all, m| all | 1 << layer_of(m) as u16))
    }
    fn has(self, layer: Layer) -> bool {
        self.0 & 1 << layer as u16 != 0
    }
    fn only(self, these: &[Layer]) -> Self {
        Layers(these.iter().fold(0, |all, l| all | self.0 & 1 << *l as u16))
    }
}

/// A static ability of something on the battlefield.
#[derive(Clone)]
struct Standing {
    key: Key,
    ability: Arc<Ability>,
    layers: Layers,
    /// The later of the permanent's timestamp and that of the effect that gave
    /// the ability (rule 613.7a).
    time: u64,
    /// Defines a characteristic of its own card, so it goes first (rule 613.3).
    defining: bool,
}

impl Standing {
    fn stat(&self) -> &Static {
        match &*self.ability {
            Ability::Static(s) => s,
            _ => unreachable!("only static abilities are collected"),
        }
    }
}

#[derive(Clone)]
enum Source {
    /// Index into [`Game::floating`].
    Floating(usize),
    Static(Standing),
    /// Began in an earlier layer, so it keeps its objects (rule 613.6).
    Continuing(usize),
    /// Counters of one kind on one permanent.
    Counters(ObjectId, String, Vec<Modification>),
    /// A sticker on a permanent, by its timestamp there.
    Sticker(ObjectId, u64, Vec<Modification>),
}

impl Source {
    /// What counters and stickers give.
    fn fixed(&self) -> &[Modification] {
        match self {
            Source::Counters(_, _, gives) | Source::Sticker(_, _, gives) => gives,
            _ => &[],
        }
    }
}

#[derive(Clone)]
struct Candidate {
    /// Defining abilities first, then by timestamp.
    order: (bool, u64),
    source: Source,
}

/// What an effect would do in this layer.
#[derive(PartialEq)]
struct Outcome {
    objects: Vec<ObjectId>,
    /// Which of them can have the subtypes that it gives.
    takes: Vec<bool>,
    you: PlayerId,
    numbers: Vec<[i32; 2]>,
    /// What it gives because something else has it.
    copied: Vec<Modification>,
}

/// What has already been applied in this layer.
#[derive(Default)]
struct Done {
    floating: BTreeSet<usize>,
    statics: BTreeSet<Key>,
    counters: BTreeSet<(ObjectId, String)>,
    stickers: BTreeSet<(ObjectId, u64)>,
}

struct Work<'a> {
    g: &'a Game,
    m: CharMap,
    /// The objects in `m`, in the same order.
    objects: Vec<&'a Object>,
    /// For each permanent, and then for everything that acts from elsewhere.
    statics: BTreeMap<(bool, ObjectId), Vec<Standing>>,
    /// Permanents whose `statics` have to be collected again.
    stale: BTreeSet<ObjectId>,
    /// The layers in which each effect in [`Game::floating`] does something.
    floating: Vec<(usize, Layers)>,
    /// What counters and stickers do, which stays the same meanwhile.
    attached: Vec<(Layers, Candidate)>,
    /// When abilities were given by effects.
    given: BTreeMap<Key, u64>,
    /// Effects of static abilities that have begun, with their objects.
    started: Vec<(Standing, Vec<ObjectId>)>,
    /// What the effects looked at, see [`about`].
    looked: u16,
}

/// What a counter does by itself (rules 122.1a, 122.1b, 122.1j).
pub(crate) fn counter_effect(kind: &str, count: u32) -> Option<Modification> {
    let n = count as i32;
    if kind == counters::HONE {
        return Some(Modification::AddPt(Value::N(n), Value::N(0)));
    }
    if let Some((p, t)) = kind.split_once('/') {
        let read = |s: &str| s.parse::<i32>().ok().map(|x| Value::N(x * n));
        return Some(Modification::AddPt(read(p)?, read(t)?));
    }
    use Keyword::*;
    let k = match kind {
        "flying" => Flying,
        "first_strike" => FirstStrike,
        "double_strike" => DoubleStrike,
        "deathtouch" => Deathtouch,
        "haste" => Haste,
        "hexproof" => Hexproof,
        "indestructible" => Indestructible,
        "lifelink" => Lifelink,
        "menace" => Menace,
        "reach" => Reach,
        "trample" => Trample,
        "vigilance" => Vigilance,
        "decayed" | "exalted" | "shadow" => plain_keyword(kind)?,
        _ => return None,
    };
    Some(Modification::AddKeyword(k))
}

fn index_of(abilities: &[Arc<Ability>], at: usize) -> (usize, usize) {
    let a = &abilities[at];
    let equal = abilities[..at].iter().filter(|b| Arc::ptr_eq(a, b)).count();
    (Arc::as_ptr(a) as *const u8 as usize, equal)
}

/// Whether this ability defines a characteristic of its own card (rule 604.3).
pub(crate) fn is_defining(s: &Static) -> bool {
    let defines = |m: &Modification| {
        matches!(
            m,
            Modification::DefinePt(..)
                | Modification::SetColors(_)
                | Modification::EveryCreatureType
                | Modification::AddSubtype(_)
        )
    };
    s.zones.is_empty() && s.affects == Filter::This && s.condition.is_none() && s.gives.iter().all(defines)
}

/// What an effect gives a permanent defines nothing (rule 604.3a), so its power and
/// toughness are set in the order of the timestamps like by any other effect.
fn just_sets_pt(s: &Static) -> Arc<Ability> {
    let sets = |m: &Modification| match m {
        Modification::DefinePt(p, t) => Modification::SetPt(p.clone(), t.clone()),
        m => m.clone(),
    };
    Arc::new(Ability::Static(Static {
        gives: s.gives.iter().map(sets).collect(),
        ..s.clone()
    }))
}

/// Whether a card defines its own power or toughness.
pub(crate) fn defines_power(card: &CardDef) -> bool {
    card.all_abilities().any(|a| match &**a {
        Ability::Static(s) => is_defining(s) && s.gives.iter().any(|m| matches!(m, Modification::DefinePt(..))),
        _ => false,
    })
}

impl Game {
    /// Works out the characteristics of every permanent.
    pub(crate) fn compute_characteristics(&self) -> CharMap {
        self.work_out_layers().0
    }

    /// The same, and what the effects looked at, see [`about`].
    pub(crate) fn work_out_layers(&self) -> (CharMap, u16) {
        let start = |id: &ObjectId| (*id, self.start(*id).now);
        let m: CharMap = self.battlefield.iter().map(start).collect();
        let acting = self.floating.iter().enumerate().filter(|(_, f)| self.acts_now(f));
        let mut w = Work {
            g: self,
            objects: m.keys().map(|id| &self.objects[id]).collect(),
            stale: m.keys().copied().collect(),
            statics: BTreeMap::new(),
            floating: acting.map(|(i, f)| (i, Layers::of(&f.gives))).collect(),
            attached: self.attached_effects(&m),
            m,
            given: BTreeMap::new(),
            started: vec![],
            looked: 0,
        };
        w.looked = (w.floating.iter()).fold(0, |r, (i, _)| r | self.floating[*i].looks_at());
        for (id, c) in &self.beyond {
            w.collect(*id, c, true);
        }
        LAYERS.into_iter().for_each(|l| w.layer(l));
        (w.m, w.looked)
    }

    /// What this permanent is before any effect.
    fn start(&self, id: ObjectId) -> Start {
        let o = &self.objects[&id];
        let base = self.db.base_of(o);
        match self.starts.get(&id) {
            Some(s) if s.fits(base, o) => s.clone(),
            _ => Start::new(base, o),
        }
    }

    /// Whether the characteristics are still worked out from the same things.
    pub(crate) fn same_basis(&self, beyond: &CharMap) -> bool {
        let b = &self.basis;
        let mut noted = b.objects.iter();
        let mut acting = b.floating.iter();
        let same = |o: &Object| noted.next().is_some_and(|n| n.fits(self.db.base_of(o), o));
        self.objects_of_basis(beyond).all(same)
            && noted.next().is_none()
            && (self.floating.iter()).all(|f| acting.next().is_some_and(|a| a.fits(f, self.acts_now(f))))
            && acting.next().is_none()
            && b.beyond == *beyond
    }

    fn objects_of_basis<'a>(&'a self, beyond: &'a CharMap) -> impl Iterator<Item = &'a Object> {
        let all = self.battlefield.iter().chain(beyond.keys());
        all.filter_map(|id| self.objects.get(id))
    }

    /// Whether they can only change if that does.
    pub(crate) fn follows_from_basis(&self) -> bool {
        let b = &self.basis;
        !b.outside && b.scene.as_ref().is_none_or(|s| *s == Scene::of(self))
    }

    /// Notes what the characteristics are worked out from now.
    pub(crate) fn note_basis(&mut self, beyond: &CharMap) {
        if self.same_basis(beyond) {
            return;
        }
        let noted = |o: &Object| Noted::new(self.db.base_of(o), o);
        self.basis = Arc::new(Basis {
            objects: self.objects_of_basis(beyond).map(noted).collect(),
            floating: (self.floating.iter())
                .map(|f| Acting::new(f, self.acts_now(f)))
                .collect(),
            beyond: beyond.clone(),
            ..Basis::clone(&self.basis)
        });
        self.note_starts();
    }

    /// Notes what was found out while the characteristics were worked out.
    pub(crate) fn note_found(&mut self, looked: u16) {
        let outside = looked & about::OUTSIDE != 0;
        let scene = (looked & about::SCENE != 0 && !outside).then(|| Scene::of(self));
        let zones = |a: &Arc<Ability>| matches!(&**a, Ability::Static(s) if !s.zones.is_empty());
        let elsewhere = self.acting().any(|(_, c)| c.abilities.iter().any(zones));
        let b = &self.basis;
        if (b.outside, b.elsewhere, &b.scene) != (outside, elsewhere, &scene) {
            let b = Arc::make_mut(&mut self.basis);
            (b.outside, b.elsewhere, b.scene) = (outside, elsewhere, scene);
        }
    }

    /// Whether a static ability does something to cards outside the battlefield.
    pub(crate) fn acts_on_elsewhere(&self) -> bool {
        self.basis.elsewhere
    }

    /// Remembers how all permanents start.
    fn note_starts(&mut self) {
        let new: Vec<(ObjectId, Start)> = (self.battlefield.iter())
            .filter(|id| {
                let o = &self.objects[id];
                !(self.starts.get(id)).is_some_and(|s| s.fits(self.db.base_of(o), o))
            })
            .map(|id| (*id, self.start(*id)))
            .collect();
        if new.is_empty() && self.starts.len() == self.battlefield.len() {
            return;
        }
        let starts = Arc::make_mut(&mut self.starts);
        starts.extend(new);
        if starts.len() > self.battlefield.len() {
            let there: BTreeSet<ObjectId> = self.battlefield.iter().copied().collect();
            starts.retain(|id, _| there.contains(id));
        }
    }

    /// What the counters and stickers on these permanents do.
    fn attached_effects(&self, m: &CharMap) -> Vec<(Layers, Candidate)> {
        let mut out = vec![];
        for id in m.keys() {
            let o = &self.objects[id];
            for (kind, n) in o.counters.iter().filter(|(_, n)| **n > 0) {
                let Some(gives) = counter_effect(kind, *n) else {
                    continue;
                };
                let gives = vec![gives];
                let order = (true, counter_time(o, kind));
                let source = Source::Counters(*id, kind.clone(), gives);
                out.push((Layers::of(source.fixed()), Candidate { order, source }));
            }
        }
        for id in m.keys() {
            let o = &self.objects[id];
            for s in &o.stickers {
                let order = (true, s.time);
                let source = Source::Sticker(*id, s.time, self.sticker_effect(o.owner, s));
                let layers = Layers::of(source.fixed()).only(&[Layer::Text, Layer::Ability, Layer::PtSet]);
                out.push((layers, Candidate { order, source }));
            }
        }
        out
    }
}

impl Work<'_> {
    fn layer(&mut self, layer: Layer) {
        let mut done = Done::default();
        loop {
            let mut cands = self.candidates(layer, &done);
            if cands.is_empty() {
                break;
            }
            cands.sort_by_key(|c| c.order);
            let reads: Vec<u16> = cands.iter().map(|c| self.reads(layer, c)).collect();
            let writes: Vec<u16> = cands.iter().map(|c| self.writes(layer, c)).collect();
            let all = writes.iter().fold(0, |a, b| a | b);
            let grants = cands.iter().any(|c| self.gives(c).iter().any(grants_static));
            if !grants && reads.iter().all(|r| r & all == 0) {
                // Nothing here can depend on anything else.
                for c in cands {
                    self.carry_out(layer, c, &mut done);
                }
            } else {
                let next = self.next(layer, &cands, &reads, &writes);
                self.carry_out(layer, cands.swap_remove(next), &mut done);
            }
        }
        if layer == Layer::Type {
            self.finish_types();
        }
    }

    fn finish_types(&mut self) {
        for (id, c) in &mut self.m {
            match self.g.starts.get(id) {
                Some(s) if Arc::ptr_eq(&s.now, c) => {
                    if !Arc::ptr_eq(&s.typed, c) {
                        *c = s.typed.clone();
                    }
                }
                _ => finish_types(c),
            }
        }
    }

    /// Finds the static abilities of `id`, which is `c` now.
    fn collect(&mut self, id: ObjectId, c: &Characteristics, beyond: bool) {
        self.statics.remove(&(beyond, id));
        // A card that is on its way to the battlefield is gone from the graveyard.
        let Some(o) = self.g.objects.get(&id) else { return };
        let mut all = vec![];
        for (i, a) in c.abilities.iter().enumerate() {
            let Ability::Static(s) = &**a else { continue };
            if !s.zones.is_empty() && !s.zones.contains(&Zone::Battlefield) {
                continue; // See `elsewhere.rs`.
            }
            let (ptr, nth) = index_of(&c.abilities, i);
            let key = (id, ptr, nth);
            let given = self.given.get(&key).copied();
            let ability = match given {
                Some(_) if s.gives.iter().any(|m| matches!(m, Modification::DefinePt(..))) => just_sets_pt(s),
                _ => a.clone(),
            };
            let Ability::Static(s) = &*ability else { continue };
            self.looked |= s.looks_at();
            all.push(Standing {
                key,
                ability: ability.clone(),
                layers: Layers::of(&s.gives),
                time: o.timestamp.max(given.unwrap_or(0)),
                defining: given.is_none() && is_defining(s),
            });
        }
        if !all.is_empty() {
            self.statics.insert((beyond, id), all);
        }
    }

    fn candidates(&mut self, layer: Layer, done: &Done) -> Vec<Candidate> {
        for id in std::mem::take(&mut self.stale) {
            if let Some(c) = self.m.get(&id).cloned() {
                self.collect(id, &c, false);
            }
        }
        let mut out = vec![];
        for (i, layers) in &self.floating {
            if layers.has(layer) && !done.floating.contains(i) {
                out.push(Candidate {
                    order: (true, self.g.floating[*i].timestamp),
                    source: Source::Floating(*i),
                });
            }
        }
        for (i, (s, _)) in self.started.iter().enumerate() {
            if s.layers.has(layer) && !done.statics.contains(&s.key) {
                out.push(Candidate {
                    order: (!s.defining, s.time),
                    source: Source::Continuing(i),
                });
            }
        }
        for s in self.statics.values().flatten().filter(|s| s.layers.has(layer)) {
            let begun = |s: &Standing| self.started.iter().any(|(x, _)| x.key == s.key);
            if !done.statics.contains(&s.key) && !begun(s) && self.holds(&self.m, s) {
                out.push(Candidate {
                    order: (!s.defining, s.time),
                    source: Source::Static(s.clone()),
                });
            }
        }
        for (_, c) in self.attached.iter().filter(|(layers, _)| layers.has(layer)) {
            let used = match &c.source {
                Source::Counters(id, kind, _) => done.counters.iter().any(|(i, k)| i == id && k == kind),
                Source::Sticker(id, time, _) => done.stickers.contains(&(*id, *time)),
                _ => false,
            };
            if !used {
                out.push(c.clone());
            }
        }
        out
    }

    /// What has the static ability, also outside the battlefield.
    fn source<'b>(&'b self, m: &'b CharMap, id: ObjectId) -> &'b Characteristics {
        m.get(&id).unwrap_or_else(|| &self.g.beyond[&id])
    }

    /// Whether the condition of a static ability is true.
    fn holds(&self, m: &CharMap, s: &Standing) -> bool {
        let pov = Pov::new(self.source(m, s.key.0).controller, s.key.0);
        let condition = s.stat().condition.as_ref();
        condition.is_none_or(|c| Look::new(self.g, m).simple_condition(c, pov))
    }

    fn gives<'b>(&'b self, c: &'b Candidate) -> &'b [Modification] {
        match &c.source {
            Source::Floating(i) => &self.g.floating[*i].gives,
            Source::Static(s) => &s.stat().gives,
            Source::Continuing(i) => &self.started[*i].0.stat().gives,
            Source::Counters(_, _, gives) | Source::Sticker(_, _, gives) => gives,
        }
    }

    fn pov(&self, m: &CharMap, c: &Candidate) -> Pov<'static> {
        let of = |id: ObjectId| Pov::new(self.source(m, id).controller, id);
        match &c.source {
            Source::Floating(i) => {
                let f = &self.g.floating[*i];
                Pov::new(f.controller, f.source)
            }
            Source::Static(s) => of(s.key.0),
            Source::Continuing(i) => of(self.started[*i].0.key.0),
            Source::Counters(id, ..) | Source::Sticker(id, ..) => of(*id),
        }
    }

    fn reads(&self, layer: Layer, c: &Candidate) -> u16 {
        let mut out = 0;
        for m in self.gives(c).iter().filter(|m| layer_of(m) == layer) {
            for v in numbers(m).into_iter().flatten() {
                out |= value_reads(v);
            }
            if gives_subtypes(m) {
                out |= about::TYPES;
            }
            match m {
                // Nothing here gives abilities to cards in other zones.
                Modification::AddAbilitiesOf { of, .. } if in_other_zones(of) => out |= sel_reads(of),
                Modification::AddAbilitiesOf { of, .. } => out |= about::GIVEN | sel_reads(of),
                Modification::AddKeywordsOf { of, .. } => out |= about::KEYWORDS | sel_reads(of),
                Modification::AddStickerAbilities(of)
                | Modification::FullTextOf(of)
                | Modification::ControlledBy(of) => out |= sel_reads(of),
                Modification::SetCreatureTypesOf(of) => out |= about::TYPES | sel_reads(of),
                _ => {}
            }
        }
        match &c.source {
            Source::Static(s) => {
                let s = s.stat();
                out |= about::ABILITIES | filter_reads(&s.affects);
                out |= s.condition.as_ref().map_or(0, condition_reads);
                if layer == Layer::Control {
                    out |= about::CONTROL; // Whoever controls the source gains control.
                }
            }
            Source::Floating(i) => out |= self.g.floating[*i].matching.as_ref().map_or(0, filter_reads),
            Source::Continuing(_) | Source::Counters(..) | Source::Sticker(..) => {}
        }
        out
    }

    fn writes(&self, layer: Layer, c: &Candidate) -> u16 {
        let here = self.gives(c).iter().filter(|m| layer_of(m) == layer);
        here.fold(0, |w, m| w | changes(m))
    }

    /// The effect to apply next: the first in order that does not depend on
    /// another one (rule 613.8). Effects in a loop ignore dependency.
    fn next(&self, layer: Layer, cands: &[Candidate], reads: &[u16], writes: &[u16]) -> usize {
        let n = cands.len();
        let mut after: Vec<Option<CharMap>> = vec![None; n];
        let mut row = |a: usize| -> Vec<bool> {
            let maybe = |b: usize| a != b && reads[a] & writes[b] != 0 && cands[a].order.0 == cands[b].order.0;
            if !(0..n).any(maybe) {
                return vec![false; n];
            }
            let now = self.outcome(&self.m, layer, &cands[a]);
            let mut depends = |b: usize| {
                let m = after[b].get_or_insert_with(|| {
                    let mut m = self.m.clone();
                    let objects = self.affected(&self.m, &cands[b]);
                    self.apply(&mut m, layer, &cands[b], &objects);
                    m
                });
                self.outcome(m, layer, &cands[a]) != now
            };
            (0..n).map(|b| maybe(b) && depends(b)).collect()
        };
        let first = row(0);
        if !first.contains(&true) {
            return 0;
        }
        let mut depends = vec![first];
        depends.extend((1..n).map(row));
        let mut reach = depends.clone();
        for k in 0..n {
            for i in 0..n {
                for j in 0..n {
                    reach[i][j] |= reach[i][k] && reach[k][j];
                }
            }
        }
        (0..n)
            .find(|&a| (0..n).all(|b| !depends[a][b] || reach[b][a]))
            .unwrap_or(0)
    }

    /// What an effect would do with these characteristics. `None` if it is not
    /// there any more.
    fn outcome(&self, m: &CharMap, layer: Layer, c: &Candidate) -> Option<Outcome> {
        if let Source::Static(s) = &c.source {
            let (id, ptr, nth) = s.key;
            let equal = |a: &&Arc<Ability>| Arc::as_ptr(a) as *const u8 as usize == ptr;
            if self.source(m, id).abilities.iter().filter(equal).count() <= nth || !self.holds(m, s) {
                return None;
            }
        }
        let pov = self.pov(m, c);
        let look = Look::new(self.g, m);
        let here = self.gives(c).iter().filter(|m| layer_of(m) == layer);
        let objects = self.affected(m, c);
        // What it adds itself does not depend on anything else.
        let own = here
            .clone()
            .any(|m| matches!(m, Modification::AddType(_) | Modification::SetTypes(_)));
        let subtypes = here.clone().filter(|m| gives_subtypes(m) && !own);
        let takes = subtypes.flat_map(|g| objects.iter().map(|id| m[id].takes(g))).collect();
        Some(Outcome {
            objects,
            takes,
            you: pov.you,
            copied: here
                .clone()
                .filter(|g| {
                    matches!(
                        g,
                        Modification::AddAbilitiesOf { .. }
                            | Modification::AddKeywordsOf { .. }
                            | Modification::AddStickerAbilities(_)
                            | Modification::SetCreatureTypesOf(_)
                    )
                })
                .flat_map(|g| look.settled_choice(g, pov))
                .map(|g| g.into_owned())
                .collect(),
            numbers: here
                .map(|g| numbers(g).map(|v| v.map_or(0, |v| look.simple_value(v, pov))))
                .collect(),
        })
    }

    fn affected(&self, m: &CharMap, c: &Candidate) -> Vec<ObjectId> {
        let look = Look::new(self.g, m);
        let matching = |f: &Filter| {
            let pov = self.pov(m, c);
            let all = m.iter().zip(&self.objects).map(|((id, c), o)| Found {
                id: *id,
                c,
                o,
                here: true,
            });
            all.filter(|it| look.fits(*it, f, pov)).map(|it| it.id).collect()
        };
        match &c.source {
            Source::Floating(i) => {
                let f = &self.g.floating[*i];
                match &f.matching {
                    Some(filter) => matching(filter),
                    None => f.objects.iter().copied().filter(|o| m.contains_key(o)).collect(),
                }
            }
            Source::Static(s) => match &s.stat().affects {
                Filter::This => Vec::from_iter(Some(s.key.0).filter(|id| m.contains_key(id))),
                f => matching(f),
            },
            Source::Continuing(i) => self.started[*i].1.clone(),
            Source::Counters(id, kind, _) if kind == counters::HONE => {
                let it = &self.g.objects[id];
                let host = it.attached_to.filter(|h| m.contains_key(h));
                let equips = m[id].subtypes.contains("Equipment");
                host.filter(|_| equips).into_iter().collect()
            }
            Source::Counters(id, ..) => vec![*id],
            // A size is only for creatures (rule 123.8).
            Source::Sticker(id, _, gives) => {
                let size = gives.iter().any(|m| matches!(m, Modification::SetPt(..)));
                Vec::from_iter((!size || m[id].is_creature()).then_some(*id))
            }
        }
    }

    /// Applies an effect for good.
    fn carry_out(&mut self, layer: Layer, c: Candidate, done: &mut Done) {
        let objects = self.affected(&self.m, &c);
        let mut m = std::mem::take(&mut self.m);
        self.note_grants(&m, &c, &objects);
        self.apply(&mut m, layer, &c, &objects);
        self.m = m;
        if matches!(layer, Layer::Text | Layer::Type | Layer::Ability) {
            self.stale.extend(&objects);
        }
        match c.source {
            Source::Floating(i) => {
                done.floating.insert(i);
            }
            Source::Continuing(i) => {
                done.statics.insert(self.started[i].0.key);
            }
            Source::Static(s) => {
                done.statics.insert(s.key);
                // Only effects that go on in a later layer have to be remembered.
                if s.stat().gives.iter().any(|m| layer_of(m) > layer) {
                    self.started.push((s, objects));
                }
            }
            Source::Counters(id, kind, _) => {
                done.counters.insert((id, kind));
            }
            Source::Sticker(id, time, _) => {
                done.stickers.insert((id, time));
            }
        }
    }

    /// Remembers since when permanents have the static abilities they get now.
    fn note_grants(&mut self, m: &CharMap, c: &Candidate, objects: &[ObjectId]) {
        let new: Vec<Arc<Ability>> = self
            .gives(c)
            .iter()
            .flat_map(granted)
            .filter(|a| matches!(***a, Ability::Static(_)))
            .cloned()
            .collect();
        for (i, a) in new.iter().enumerate() {
            let ptr = Arc::as_ptr(a) as *const u8 as usize;
            let earlier = new[..i].iter().filter(|b| Arc::ptr_eq(a, b)).count();
            for id in objects {
                let there = m[id].abilities.iter().filter(|b| Arc::ptr_eq(a, b)).count();
                self.given.insert((*id, ptr, there + earlier), c.order.1);
            }
        }
    }

    fn apply(&self, m: &mut CharMap, layer: Layer, c: &Candidate, objects: &[ObjectId]) {
        let pov = self.pov(m, c);
        let giver = match &c.source {
            Source::Floating(i) => Some(Giver::Effect(self.g.floating[*i].timestamp)),
            Source::Static(s) => Some(Giver::Object(s.key.0)),
            Source::Continuing(i) => Some(Giver::Object(self.started[*i].0.key.0)),
            Source::Counters(..) | Source::Sticker(..) => None,
        };
        let settled = self.gives(c).iter().filter(|g| layer_of(g) == layer);
        let gives: Vec<_> = settled
            .flat_map(|g| Look::new(self.g, m).settled_choice(g, pov))
            .collect();
        for g in subtypes_last(gives.iter().map(|g| &**g)) {
            // Values are read before anything changes.
            let look = Look::new(self.g, m);
            let number = |v: &Value, id: ObjectId| match g {
                Modification::AddPt(..) => {
                    let ctx = || {
                        let ctx = pov.ctx.cloned().unwrap_or_else(|| look.plain_ctx(pov));
                        let that = ctx.that.or(Some(id));
                        EffectCtx { that, ..ctx }
                    };
                    let is = |c: &Condition| look.condition(c, &ctx());
                    added(v, &|v| look.value_for(v, pov, id), &is)
                }
                _ => look.value_for(v, pov, id),
            };
            let each = |id: ObjectId| match numbers(g) {
                // "+X/+X": counting once is enough.
                [Some(v), Some(w)] if v == w => [Some(number(v, id)); 2],
                two => two.map(|v| v.map(|v| number(v, id))),
            };
            let pts: Vec<_> = objects.iter().map(|id| each(*id)).collect();
            for (id, pt) in objects.iter().zip(pts) {
                let Some(c) = m.get_mut(id) else { continue };
                let c = Arc::make_mut(c);
                c.modify(g, pov.you, pt);
                if let (Modification::Combat(rule), Some(source)) = (g, pov.source) {
                    c.take_duty(rule, pov.you, source);
                }
                if let (Modification::CantBeTargetOf(rule), Some(source)) = (g, pov.source) {
                    let (rule, you) = (rule.clone(), pov.you);
                    c.untargetable.push(Ban { rule, you, source });
                }
                if let (Modification::CantBeAttached(what), Some(source)) = (g, pov.source) {
                    let (what, you) = (what.clone(), pov.you);
                    c.repels.push(Repelled { what, you, source });
                }
                if let (Modification::EntersWith(_), Some((_, giver))) = (g, c.enters.last_mut()) {
                    *giver = pov.source;
                }
                if let (Modification::AddAbility(_), Some(giver)) = (g, giver) {
                    c.given.push((c.abilities.len() - 1, giver));
                }
            }
        }
    }
}

fn gives_subtypes(m: &Modification) -> bool {
    use Modification::*;
    matches!(
        m,
        AddSubtype(_) | SetCreatureTypes(_) | SetSubtypes(_) | EveryCreatureType
    )
}

/// Card types come first, because subtypes need them (rule 205.3d).
pub(crate) fn subtypes_last<'a>(
    all: impl Iterator<Item = &'a Modification> + Clone,
) -> impl Iterator<Item = &'a Modification> {
    let subtypes = all.clone().filter(|m| gives_subtypes(m));
    all.filter(|m| !gives_subtypes(m)).chain(subtypes)
}

fn grants_static(m: &Modification) -> bool {
    granted(m).iter().any(|a| matches!(**a, Ability::Static(_)))
}

/// The abilities that this gives, also through a keyword from the table.
pub(crate) fn granted(m: &Modification) -> &[Arc<Ability>] {
    match m {
        Modification::AddAbility(a) => std::slice::from_ref(a),
        Modification::AddKeyword(Keyword::Named(k)) => k.abilities(),
        _ => &[],
    }
}

/// When the counters of this kind were last added to (rule 613.7c).
fn counter_time(o: &Object, kind: &str) -> u64 {
    o.counter_times.get(kind).copied().unwrap_or(o.timestamp)
}

impl Modification {
    /// Whether it can give or take away a keyword.
    pub(crate) fn touches_keywords(&self) -> bool {
        changes(self) & about::KEYWORDS != 0
    }
}

impl Characteristics {
    /// Carries out one modification, with its numbers worked out.
    pub(crate) fn modify(&mut self, m: &Modification, you: PlayerId, [p, t]: [Option<i32>; 2]) {
        use Modification::*;
        match m {
            _ if !self.takes(m) => {}
            // `settled_choice` has made something else of them.
            ThisAbility
            | LoseThisAbility
            | Become(_)
            | Chosen(_)
            | AddAbilitiesOf { .. }
            | AddKeywordsOf { .. }
            | AddStickerAbilities(_)
            | FullTextOf(_)
            | ControlledBy(_)
            | BecomeNoted
            | SetCreatureTypesOf(_) => {}
            // It needs to know what says so: see `take_duty`.
            Combat(_) | CantBeTargetOf(_) | CantBeAttached(_) => {}
            SetName(name) => self.name = name.clone(),
            EveryCreatureName => self.every_creature_name = true,
            AddWord { word, after } => self.name = with_word(&self.name, word, *after),
            ChangeWord(word) => word.change(self),
            TextBox(text) => text.replace(self),
            FullText(text) => {
                *self = Characteristics {
                    controller: self.controller,
                    marks: std::mem::take(&mut self.marks),
                    ..(**text).clone()
                }
            }
            NoManaCost => self.mana_value = 0,
            // It only counts as it enters.
            StartingLoyalty(_) => {}
            GainControl => self.controller = you,
            Controller(p) => self.controller = *p,
            AddType(t) => {
                self.types.insert(*t);
            }
            RemoveType(t) => {
                self.types.remove(t);
                self.drop_stray_subtypes();
            }
            SetTypes(all) => {
                self.types = all.iter().copied().collect();
                self.drop_stray_subtypes();
            }
            AddSubtype(s) => {
                self.subtypes.insert(s.clone());
            }
            SetCreatureTypes(all) => {
                self.subtypes.retain(|s| subtype_of(s) != CardType::Creature);
                self.every_creature_type = false;
                self.subtypes.extend(all.iter().cloned());
            }
            SetSubtypes(all) => {
                let kinds: Vec<CardType> = all.iter().map(|s| subtype_of(s)).collect();
                self.subtypes
                    .retain(|s| !all.is_empty() && !kinds.contains(&subtype_of(s)));
                self.subtypes.extend(all.iter().cloned());
            }
            SetLandTypes(all) => {
                // Rule 305.7: it loses what its text says, not what effects gave.
                self.subtypes.retain(|s| subtype_of(s) != CardType::Land);
                self.subtypes.extend(all.iter().cloned());
                self.abilities.clear();
                self.given.clear();
                self.keywords.clear();
            }
            EveryCreatureType => self.every_creature_type = true,
            AddSupertype(s) => {
                self.supertypes.insert(*s);
            }
            RemoveSupertype(s) => {
                self.supertypes.remove(s);
            }
            AddColor(x) => {
                self.colors.insert(*x);
            }
            SetColors(x) => self.colors = x.iter().copied().collect(),
            AddKeyword(k) if self.cant_have.contains(k.name()) => {}
            AddKeyword(k) => {
                self.keywords.push(k.clone());
                self.abilities.extend(keyword_abilities(k));
            }
            RemoveKeyword(k) => self.lose_keyword(k),
            LoseNamed(name) | CantHave(name) => {
                if matches!(m, CantHave(_)) {
                    self.cant_have.insert(name.clone());
                }
                while let Some(k) = self.keywords.iter().find(|k| k.name() == name).cloned() {
                    self.lose_keyword(&k);
                }
            }
            AddAbility(a) => self.abilities.push(a.clone()),
            LoseAbility(a) => {
                if let Some(at) = self.abilities.iter().position(|x| x == a) {
                    self.abilities.remove(at);
                    self.given.retain(|(i, _)| *i != at);
                    self.given.iter_mut().for_each(|(i, _)| *i -= usize::from(*i > at));
                }
            }
            Enchants(f) => self.enchant = Some(f.clone()),
            LoseAllAbilities => {
                self.keywords.clear();
                self.more_abilities = false;
                self.abilities.clear();
                self.given.clear();
            }
            LoseNonManaAbilities => {
                self.keywords.clear();
                let keeps: Vec<bool> = self.abilities.iter().map(|a| a.is_for_mana()).collect();
                let at = |i: usize| keeps[..i].iter().filter(|k| **k).count();
                self.given.retain(|(i, _)| keeps[*i]);
                self.given.iter_mut().for_each(|(i, _)| *i = at(*i));
                let mut keep = keeps.iter();
                self.abilities.retain(|_| *keep.next().unwrap());
            }
            DefinePt(..) | SetPt(..) => {
                self.power = p.or(self.power);
                self.toughness = t.or(self.toughness);
                (self.base_power, self.base_toughness) = (self.power, self.toughness);
            }
            AddPt(..) => {
                let more =
                    |x: Option<i32>, by: Option<i32>| x.map(|x| x.saturating_add(by.unwrap_or(0)).clamp(-MOST, MOST));
                self.power = more(self.power, p);
                self.toughness = more(self.toughness, t);
            }
            SwitchPt => std::mem::swap(&mut self.power, &mut self.toughness),
            Rule(r) => {
                self.restrictions.insert(*r);
            }
            BlockMore(_) => self.extra_blocks += p.unwrap_or(0).max(0) as u32,
            MoreLoyalty(n) => self.more_loyalty += n,
            ManaCostsLife(n) => {
                for a in &mut self.abilities {
                    if let Ability::Activated(x) = &**a {
                        if x.is_mana_ability() {
                            let mut x = x.clone();
                            x.cost.push(Cost::PayLife(Value::N(*n as i32)));
                            *a = Arc::new(Ability::Activated(x));
                        }
                    }
                }
            }
            MoreUses { called, times } => self.more_uses.push((called.clone(), *times)),
            BlockedOnlyBy(f) => self.blocked_only_by.push(f.clone()),
            BlocksOnly(f) => self.blocks_only.push(f.clone()),
            AttachedOnlyTo(f) => self.attached_only_to.push(f.clone()),
            MaxCounters { kind, count } => self.max_counters.push((kind.clone(), *count)),
            CrewPower(n) => self.crew_power += n,
            SaddlePower(n) => self.saddle_power += n,
            CrewTimes(n) => self.crew_times = self.crew_times.max(1) * n,
            StationTimes(n) => self.station_times = self.station_times.max(1) * n,
            EntersWith(how) => self.enters.push(((**how).clone(), None)),
            Mark(word) | LateMark(word) => {
                self.marks.insert(word.clone());
            }
        }
    }

    fn lose_keyword(&mut self, k: &Keyword) {
        // Rule 702.11g: "hexproof from" something goes as well.
        // Nor does it band with others without banding (rule 702.22b).
        let also = |x: &Keyword| match x {
            Keyword::HexproofFrom(_) => *k == Keyword::Hexproof,
            Keyword::BandsWithOther(_) => *k == Keyword::Banding,
            _ => false,
        };
        self.keywords.retain(|x| x != k && !also(x));
        for a in keyword_abilities(k) {
            for (i, _) in &mut self.given {
                *i -= self.abilities[..*i].iter().filter(|x| **x == a).count();
            }
            self.abilities.retain(|x| **x != *a);
        }
    }

    fn take_duty(&mut self, rule: &CombatRule, you: PlayerId, source: ObjectId) {
        // A player can goad a creature only once (rule 701.15d).
        let again = |d: &CombatDuty| d.rule == CombatRule::Goaded && d.you == you;
        if *rule == CombatRule::Goaded && self.combat.iter().any(again) {
            return;
        }
        let rule = rule.clone();
        self.combat.push(CombatDuty { rule, you, source });
    }

    /// Whether it can have the subtypes that this gives (rule 205.3d).
    fn takes(&self, m: &Modification) -> bool {
        match m {
            Modification::AddSubtype(s) => fits(&self.types, subtype_of(s)),
            Modification::SetSubtypes(all) => all.iter().all(|s| fits(&self.types, subtype_of(s))),
            Modification::SetCreatureTypes(_) | Modification::EveryCreatureType => {
                fits(&self.types, CardType::Creature)
            }
            _ => true,
        }
    }

    /// Subtypes only stay with a card type they belong to (rule 205.1a).
    fn drop_stray_subtypes(&mut self) {
        let types = &self.types;
        self.subtypes.retain(|s| fits(types, subtype_of(s)));
        if !fits(types, CardType::Creature) {
            self.every_creature_type = false;
        }
    }
}

/// Whether something with these types can have subtypes of `kind`.
fn fits(types: &BTreeSet<CardType>, kind: CardType) -> bool {
    types.contains(&kind) || (kind == CardType::Creature && types.contains(&CardType::Kindred))
}
