//! Puts a number on cards, permanents and effects. The numbers are in rough
//! "points": a plain 2/2 creature is worth 3.5, a card in hand about 2.
//!
//! Everything is worked out from the card *definitions*, never from card
//! names, so new cards need no changes here.

use crate::combat::{outcome, prospects, Boost, Fighter, Lanes, Lives, Prospects, WIN};
use crate::mana;
use rules_core::*;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

fn counter_worth(kind: &str) -> f32 {
    match kind {
        counters::PLUS_ONE => 1.5,
        counters::MINUS_ONE => -1.5,
        counters::STUN => -1.2,
        counters::SHIELD => 2.0,
        counters::FINALITY => 0.0,
        _ => 0.5,
    }
}

/// What it means to a player to have this rule.
fn player_rule(r: &PlayerRule) -> f32 {
    use PlayerRule::*;
    match r {
        CantPlayLands
        | CantPlay(_)
        | CantCast { .. }
        | CastAsSorcery(_)
        | CantActivate { .. }
        | SkipStep(_)
        | UntapsAtMost { .. }
        | SpecialAction { .. }
        | AttacksWithAtMost(_)
        | MustAttackWithOne(_)
        | BlocksWithAtMost(_)
        | BlocksInAll(_)
        | BlockCost(_) => -1.5,
        CantGainLife
        | CantWin
        | CantGetCounters
        | CantGetMore(_)
        | CantGainTitle(_)
        | CantPhaseIn
        | DrawLimit(_)
        | CantSearch
        | CantMakeThemselvesSearch
        | FacesChoicesAgain
        | SearchesTop(_)
        | ControlledWhileSearching
        | ExilesWhatTheyFind
        | SkipsExtraTurns
        | ExiledUnlessCast(_)
        | ShuffledInsteadOfEntering { .. }
        | CantEnter { .. }
        | ChangeMill { .. } => -0.5,
        InsteadOfDraw(i) if i.effects.is_empty() => -1.5,
        CantLose | CantLoseLife | SurviveDamage | DamageLeaves(_) | NoLossFromLife | InsteadOfLosing(_) => 3.0,
        DamageCostsNoLife => 2.5,
        DamageAsInfect | DamageAsWither => -0.5,
        MaxHandSize(_)
        | ChangeHandSize(_)
        | CantPreventDamage(_)
        | CantPreventCombatDamage(_)
        | MayLookAt(_)
        | SparedByTriggers(_)
        | DiscardsOnLibrary
        | OthersGraveyards
        | SeesTopCard { .. }
        | NoMaxHandSize => 0.3,
        HandRevealed => -0.3,
        MayDo { .. } => 0.2,
        _ => 1.0,
    }
}

fn player_counter_worth(kind: &str) -> f32 {
    match kind {
        counters::POISON => -2.0,
        counters::RAD => -1.0,
        _ => 0.4,
    }
}

/// Value of a life total. Each point matters more the fewer are left.
pub fn life_value(life: i32) -> f32 {
    if life <= 0 {
        -WIN
    } else {
        12.0 * (1.0 + life as f32).ln()
    }
}

pub const CARD: f32 = 2.2;

/// An ability of a creature that isn't a keyword.
pub const ABILITY: f32 = 0.8;

/// What a mana is worth that is used this turn and not only in the next.
const NOW: f32 = 1.5;

/// What part of its worth damage has, if a card that could do something else later deals it
/// or prevents it, by the life that is left.
fn in_time(left: i32) -> f32 {
    if left > 8 {
        0.5
    } else {
        1.0
    }
}

fn creature(power: i32, toughness: i32, keywords: &[Keyword], abilities: usize) -> f32 {
    let p = power.max(0) as f32;
    let mut v = 0.5 + p + 0.5 * toughness.max(0) as f32 + ABILITY * abilities as f32;
    for k in keywords {
        v += match k {
            Keyword::Flying => 0.3 + 0.5 * p,
            Keyword::DoubleStrike => 0.8 * p,
            Keyword::Lifelink => 0.5 * p,
            Keyword::FirstStrike => 0.3 * p,
            Keyword::Deathtouch => 1.5,
            Keyword::Indestructible => 2.0,
            Keyword::Menace | Keyword::Vigilance | Keyword::Trample => 0.4,
            Keyword::Reach | Keyword::Haste | Keyword::Prowess => 0.3,
            Keyword::Hexproof | Keyword::Shroud | Keyword::Ward(_) | Keyword::Protection(_) => 0.7,
            Keyword::HexproofFrom(_) => 0.4,
            Keyword::Defender => -0.7 * p,
            Keyword::Wither | Keyword::Toxic(_) => 0.7,
            Keyword::Infect => 0.3 * p,
            Keyword::Flash | Keyword::Equip(_) | Keyword::Cycling(_) => 0.0,
            Keyword::Morph(_) | Keyword::Megamorph(_) | Keyword::Disguise(_) => 0.2,
            Keyword::Crew(_) | Keyword::Saddle(_) => 0.0,
            Keyword::Banding => 0.5,
            Keyword::BandsWithOther(_) => 0.2,
            Keyword::Convoke | Keyword::Improvise | Keyword::Delve => 0.0,
            Keyword::Daybound | Keyword::Nightbound | Keyword::Ascend | Keyword::Storied => 0.0,
            Keyword::StartYourEngines => 0.5,
            Keyword::Named(k) => match &*k.name {
                "fear" | "intimidate" | "shadow" | "horsemanship" => 0.2 + 0.4 * p,
                "skulk" | "landwalk" => 0.2 * p,
                "decayed" => -1.0,
                "echo" | "vanishing" | "fading" => -0.6,
                "cumulative_upkeep" => -1.2,
                _ => 0.6 * k.abilities().len().min(2) as f32,
            },
        };
    }
    v
}

/// Reads the visible game from the point of view of one player and one source.
#[derive(Clone)]
pub struct Eval<'a> {
    pub view: &'a PlayerView,
    pub db: &'a CardDb,
    /// Who controls the effect. Scores are from this player's side.
    pub you: PlayerId,
    pub source: Option<&'a CardView>,
    /// Targets chosen so far, per entry of the target list.
    pub targets: Vec<Vec<Target>>,
    /// Per entry, the amount that is divided among its targets.
    pub divided: Vec<i32>,
    pub x: u32,
    pub cast: CastInfo,
    pub rolled: i32,
    /// What was picked before, and what was left over then.
    pub last: Vec<Target>,
    pub rest: Vec<Target>,
    /// What the effect before moves, and how much it does to whom.
    moved: Vec<Target>,
    done: Vec<(Target, i32)>,
    /// What a `for_each` is about.
    that: Option<Target>,
    /// Whom an amount is for.
    whom: Option<Target>,
    /// The votes, for what comes after them.
    pub votes: Vec<(PlayerId, Choice)>,
    /// Creatures that already have a shield (rule 701.19). Nothing shows that.
    pub shielded: Vec<ObjectId>,
    /// Creatures of others that go back when this turn ends.
    pub borrowed: Vec<ObjectId>,
    /// What is about to happen. Then tricks are only worth what they save from it.
    pub threat: Option<Threat>,
    /// This costs a card that could do more than hurt a player a little.
    pub patient: bool,
    /// The mana that is left for ward. Nobody counts what it costs without this.
    pub spare: Option<u32>,
    /// Where effects write down what they do to creatures this turn, to work out all of it
    /// together at the end.
    notes: Option<Notes>,
    /// Whether it counts how this turn's attack changes, and how good it is without a change.
    pub attack: Option<Rc<OnceCell<Prospects>>>,
    guards: Arc<[Guard<'a>]>,
}

type Notes = Rc<RefCell<Vec<(ObjectId, Boost)>>>;

/// Ward, or another ability that counters what aims at a permanent or a player
/// unless somebody pays.
struct Guard<'a> {
    card: &'a CardView,
    ability: &'a Triggered,
    price: &'a Costs,
}

/// What paying for ward takes, all together.
#[derive(Clone, Default)]
struct Price {
    mana: u32,
    cards: usize,
    life: i32,
}

fn guards<'a>(view: &'a PlayerView) -> Arc<[Guard<'a>]> {
    let of = |card: &'a CardView| {
        card.now.abilities.iter().filter_map(move |a| {
            let Ability::Triggered(ability) = &**a else { return None };
            match (&ability.when, &ability.body.effects[..]) {
                (Trigger::BecomesTarget { .. }, [Effect::CounterUnlessPays { what: Sel::That, cost }]) => {
                    let price = cost;
                    Some(Guard { card, ability, price })
                }
                _ => None,
            }
        })
    };
    view.battlefield.iter().flat_map(of).collect()
}

/// What something on the stack does to permanents when it resolves.
#[derive(Clone, Debug, Default)]
pub struct Threat {
    harms: Vec<(ObjectId, Harm)>,
    /// What it targets.
    aims: Vec<ObjectId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Harm {
    Damage(i32),
    /// Less toughness.
    Shrink(i32),
    Destroy,
    /// Exile and the like.
    Gone,
}

impl<'a> Eval<'a> {
    pub fn new(view: &'a PlayerView, db: &'a CardDb, you: PlayerId) -> Self {
        Eval {
            view,
            db,
            you,
            source: None,
            targets: vec![],
            divided: vec![],
            x: 0,
            cast: CastInfo::default(),
            rolled: 1,
            last: vec![],
            rest: vec![],
            moved: vec![],
            done: vec![],
            that: None,
            whom: None,
            votes: vec![],
            shielded: vec![],
            borrowed: vec![],
            threat: None,
            patient: false,
            spare: None,
            notes: None,
            attack: None,
            guards: guards(view),
        }
    }
    pub fn with_source(&self, source: Option<&'a CardView>) -> Self {
        Eval { source, ..self.clone() }
    }

    fn numbers_voted(&self) -> impl Iterator<Item = (PlayerId, i32)> + '_ {
        self.votes.iter().filter_map(|(p, v)| match v {
            Choice::Number(n) => Some((*p, *n as i32)),
            _ => None,
        })
    }

    fn votes_for(&self, t: Target) -> usize {
        let same = |v: &Choice| match (v, t) {
            (Choice::Object(a), Target::Object(b)) => *a == b,
            (Choice::Player(a), Target::Player(b)) => *a == b,
            _ => false,
        };
        self.votes.iter().filter(|(_, v)| same(v)).count()
    }

    /// How good this vote of the player is for the one who controls the effect.
    pub fn vote(&self, by: PlayerId, vote: &Choice, known: &[(PlayerId, Choice)], then: &[Effect]) -> f32 {
        let mut votes = known.to_vec();
        votes.push((by, vote.clone()));
        Eval { votes, ..self.clone() }.effects(then)
    }

    // ---- Reading the board ----

    pub fn creatures(&self, p: PlayerId) -> impl Iterator<Item = &'a CardView> {
        let all = self.view.battlefield.iter();
        all.filter(move |c| c.now.is_creature() && c.now.controller == p)
    }

    /// Everybody who is still in the game in turn order, beginning with the next
    /// player. Where several are as good, the first is not the same one for all bots.
    pub fn around(&self) -> impl Iterator<Item = &'a PlayerSummary> {
        let (before, after) = self.view.players.split_at(self.you.0 as usize + 1);
        after.iter().chain(before).filter(|p| !p.lost)
    }

    pub fn opponents(&self) -> impl Iterator<Item = &'a PlayerSummary> {
        let you = self.you;
        self.around().filter(move |p| p.id != you)
    }

    /// Next to nothing, and more the later it is this player's turn.
    pub fn late(&self, p: PlayerId) -> f32 {
        let n = self.view.players.len();
        0.001 * ((p.0 as usize + n - self.you.0 as usize) % n) as f32
    }

    fn sign(&self, p: PlayerId) -> f32 {
        if p == self.you {
            1.0
        } else {
            -1.0
        }
    }

    fn who(&self, w: Who, p: PlayerId) -> bool {
        match w {
            Who::Any => true,
            Who::You => p == self.you,
            Who::Opponent => p != self.you,
        }
    }

    pub fn matches(&self, c: &CardView, f: &Filter) -> bool {
        let source = self.source.map(|s| s.id);
        match f {
            Filter::Any => true,
            Filter::This => source == Some(c.id),
            Filter::Other => source != Some(c.id),
            Filter::Host => self.source.and_then(|s| s.attached_to) == Some(c.id),
            Filter::Giver => false,
            Filter::Type(t) => c.now.is(*t),
            Filter::Supertype(t) => c.now.supertypes.contains(t),
            Filter::Subtype(s) => c.now.subtypes.contains(s),
            Filter::Color(x) => c.now.colors.contains(x),
            Filter::Colorless => c.now.colors.is_empty(),
            Filter::NoAbilities => c.now.keywords.is_empty() && c.now.abilities.is_empty(),
            Filter::XInCost => c.now.x_in_cost,
            Filter::HasAdventure => c.now.has_adventure,
            Filter::Keyword(k) => c.now.has(k),
            Filter::HasKeyword(name) => c.now.keywords.iter().any(|k| k.name() == name),
            Filter::Token => c.token,
            Filter::Tapped => c.tapped,
            Filter::Attacking => self.view.combat.iter().any(|a| a.attacker == c.id),
            Filter::Blocking => self.view.combat.iter().any(|a| a.blockers.contains(&c.id)),
            Filter::Unblocked => self
                .view
                .combat
                .iter()
                .any(|a| a.attacker == c.id && a.blockers.is_empty()),
            Filter::Blocked => self
                .view
                .combat
                .iter()
                .any(|a| a.attacker == c.id && !a.blockers.is_empty()),
            Filter::Blocks(s) => {
                let of = self.select(s);
                let mut all = self.view.combat.iter();
                all.any(|a| a.blockers.contains(&c.id) && of.contains(&Target::Object(a.attacker)))
            }
            Filter::BlockedBy(s) => {
                let by = self.select(s);
                let mut all = self.view.combat.iter();
                all.any(|a| a.attacker == c.id && a.blockers.iter().any(|b| by.contains(&Target::Object(*b))))
            }
            Filter::BandedWith(s) => {
                let of = self.select(s);
                let band = self
                    .view
                    .combat
                    .iter()
                    .find(|a| a.attacker == c.id)
                    .and_then(|a| a.band);
                let with = |a: &AttackView| a.band == band && of.contains(&Target::Object(a.attacker));
                band.is_some() && self.view.combat.iter().any(|a| a.attacker != c.id && with(a))
            }
            Filter::Controller(w) => self.who(*w, c.now.controller),
            Filter::Owner(w) => self.who(*w, c.owner),
            Filter::Chosen(topic) => self.chosen(c, *topic),
            Filter::ControlledByPlayer(p) => c.now.controller == *p,
            // Which player it is about is not known here.
            Filter::ControlledBy(_) | Filter::OwnedBy(_) => true,
            Filter::AttackingPlayer(_) | Filter::AttackingNear(_) => {
                self.view.combat.iter().any(|a| a.attacker == c.id)
            }
            Filter::AttackingA(f) => {
                let mut all = self.view.combat.iter().filter(|a| a.attacker == c.id);
                all.any(|a| {
                    a.defender
                        .object()
                        .and_then(|o| self.view.card(o))
                        .is_some_and(|o| self.matches(o, f))
                })
            }
            Filter::ProtectedBy(_) => c.protector.is_some(),
            Filter::PowerAtLeast(n) => c.now.power.is_some_and(|p| p >= self.number(n)),
            Filter::PowerAtMost(n) => c.now.power.is_some_and(|p| p <= self.number(n)),
            Filter::ToughnessAtMost(n) => c.now.toughness.is_some_and(|p| p <= self.number(n)),
            Filter::MoreToughnessThanPower => c.now.toughness > c.now.power,
            Filter::Paired => c.paired_with.is_some(),
            Filter::Noted => false,
            Filter::Stickered(kind) => c.stickers.iter().any(|s| kind.is_none_or(|k| k == s.kind)),
            Filter::AttachedToOwn => {
                let host = c.attached_to.and_then(|id| self.view.card(id));
                host.is_some_and(|h| h.now.controller == c.now.controller)
            }
            Filter::MoreThanBasePower => c.now.power > c.now.base_power,
            Filter::BasePower(n) => c.now.base_power == Some(*n),
            Filter::BaseToughness(n) => c.now.base_toughness == Some(*n),
            Filter::Odd(of) => self.is_odd(c, *of),
            Filter::OddAsChosen(of) => match self.source.and_then(|s| s.chosen.as_ref()) {
                Some(w) if w.words.iter().any(|w| w == "even") => !self.is_odd(c, *of),
                _ => self.is_odd(c, *of),
            },
            Filter::ManaValueAtLeast(n) => c.now.mana_value as i32 >= self.number(n),
            Filter::ManaValueAtMost(n) => c.now.mana_value as i32 <= self.number(n),
            Filter::Named(n) => c.now.name == *n,
            Filter::HasCounter(k) => c.counters.get(k).is_some_and(|n| *n > 0),
            Filter::HasCounters => c.counters.values().any(|n| *n > 0),
            Filter::InZone(z) => c.zone == *z,
            Filter::ExiledWithThis => c.exiled_by.is_some() && c.exiled_by == source,
            Filter::Goaded => c.now.is_goaded(),
            Filter::HadToAttack | Filter::HasDealtDamage | Filter::HasDealtCombatDamage => false,
            Filter::RingBearer => self.view.players[c.now.controller.0 as usize].status.ring_bearer == Some(c.id),
            Filter::FaceDown => c.face_down.is_some(),
            // Only asked about the cards of a deck, before the game.
            Filter::HasActivated
            | Filter::ActivatedAtLeast(_)
            | Filter::HasOtherAbility
            | Filter::HasTapAbility
            | Filter::HasManaAbility
            | Filter::RepeatsManaSymbol => true,
            Filter::CouldAttack => c.now.is_creature() && !c.tapped && !c.now.has(&Keyword::Defender),
            Filter::ManaCosts(these) => {
                c.now.mana_value as i32 <= these.iter().map(|m| m.mana_value() as i32).max().unwrap_or(0)
            }
            // The engine only offers what is legal.
            Filter::Where(_) => true,
            // What a face-down card is, only its owner knows.
            Filter::CardType(t) => c.face_down.is_none() && c.now.is(*t),
            // The card shows only the side that is up.
            Filter::DoubleFaced | Filter::Transformed => false,
            Filter::HasLockedDoor => c.doors.iter().any(|d| !d.unlocked),
            Filter::Commander => c.commander,
            Filter::Is(s) => self.select(s).contains(&Target::Object(c.id)),
            Filter::OnBattlefield => c.zone == Zone::Battlefield,
            Filter::NewlyControlled => c.sick,
            Filter::SummoningSick => c.sick && c.now.is_creature() && !c.now.has(&Keyword::Haste),
            Filter::CastAsNumber(n) => *n <= 2,
            Filter::BeganUntapped => !c.tapped,
            Filter::WasExiledWithThis | Filter::CreatedWithThis | Filter::ExiledBy(_) => false,
            Filter::HasEnchant(_) | Filter::Drafted { .. } => false,
            Filter::CouldProduce(_) => c.now.types.contains(&CardType::Land),
            Filter::SingleTarget
            | Filter::WithTargets
            | Filter::Modal
            | Filter::TargetsOnly(_)
            | Filter::Targets(_)
            | Filter::CouldBeTargetOf(_)
            | Filter::Was(_)
            | Filter::ActivatedAbility
            | Filter::TriggeredAbility
            | Filter::AbilityCalled(_) => false,
            Filter::CastAs(_) | Filter::Paid(_) | Filter::CastFrom(_) | Filter::MayBeCast(_) => false,
            Filter::FirstEachTurn(f) => self.matches(c, f),
            Filter::Shares { what, with, .. } => self.cards(with).into_iter().any(|o| match what {
                Quality::Color => !c.now.colors.is_disjoint(&o.now.colors),
                Quality::CardType | Quality::PermanentType => !c.now.types.is_disjoint(&o.now.types),
                Quality::Name => c.now.name == o.now.name,
                Quality::Power => c.now.power == o.now.power,
                Quality::Toughness => c.now.toughness == o.now.toughness,
                Quality::ManaValue | Quality::ManaCost => c.now.mana_value == o.now.mana_value,
                Quality::Supertype => !c.now.supertypes.is_disjoint(&o.now.supertypes),
                Quality::Subtype | Quality::CreatureType | Quality::PlaneswalkerType | Quality::BasicLandType => {
                    !c.now.subtypes.is_disjoint(&o.now.subtypes)
                }
                Quality::Controller => c.now.controller == o.now.controller,
                Quality::Owner => c.owner == o.owner,
                Quality::Counter => c.counters.keys().any(|k| o.counters.contains_key(k)),
                Quality::Life | Quality::DamageDealt => false,
            }),
            Filter::Marked(word) => c.now.marks.contains(word),
            Filter::HasAttached(f) => {
                let on = |a: &&CardView| a.attached_to == Some(c.id);
                self.view.battlefield.iter().filter(on).any(|a| self.matches(a, f))
            }
            Filter::AttachedTo(s) => {
                let to = self.select(s);
                c.attached_to.is_some_and(|id| to.contains(&Target::Object(id)))
            }
            Filter::Keeps(_) | Filter::Under { .. } => true,
            // The engine only offers what fits.
            Filter::CouldEnchant(_) | Filter::EnchantableBy(_) => true,
            Filter::OutsideIdentity => !c.now.colors.is_empty(),
            // The view does not tell what happened earlier; assume the card is good.
            Filter::ThisTurn(_) => true,
            Filter::All(v) => v.iter().all(|f| self.matches(c, f)),
            Filter::AnyOf(v) => v.iter().any(|f| self.matches(c, f)),
            Filter::Not(f) => !self.matches(c, f),
        }
    }

    /// Whether it has what was chosen. Before that, this bot expects to choose
    /// what its own cards have.
    fn chosen(&self, c: &CardView, topic: Topic) -> bool {
        let Some(chosen) = self.source.and_then(|s| s.chosen.as_deref()) else {
            return match topic {
                Topic::Player => c.now.controller != self.you,
                _ => c.now.controller == self.you,
            };
        };
        match topic {
            Topic::Color => chosen.colors.iter().any(|x| c.now.colors.contains(x)),
            Topic::CreatureType => chosen.creature_types.iter().any(|t| c.now.subtypes.contains(t)),
            Topic::LandType => chosen.land_types.iter().any(|t| c.now.subtypes.contains(t)),
            Topic::CardType => chosen.card_types.iter().any(|t| c.now.is(*t)),
            Topic::Name => chosen.names.contains(&c.now.name),
            Topic::Player => chosen.players.contains(&c.now.controller),
            Topic::Number => chosen.number == Some(c.now.mana_value),
            Topic::Word | Topic::OldWord | Topic::NewWord => false,
        }
    }

    /// How much this bot wants to choose this for a card.
    pub fn choice(&self, topic: Topic, c: &Choice) -> f32 {
        let v = self.view;
        let mine = (v.battlefield.iter().filter(|c| c.now.controller == self.you)).chain(&v.hand);
        let theirs = v.battlefield.iter().filter(|c| c.now.controller != self.you);
        match c {
            Choice::Color(x) => {
                // Protection should be from what the others have.
                let against = self.source.is_some_and(|s| {
                    let gives = format!("{:?}", self.db.card(s.card));
                    gives.contains("Protection(Chosen") || gives.contains("HexproofFrom(Chosen")
                });
                let has = |c: &&CardView| c.now.colors.contains(x);
                // From what is on the stack even more.
                let coming = v.stack.iter().filter(|i| i.controller != self.you);
                let now = coming.filter_map(|i| i.card.or(v.card(i.source).map(|c| c.card)));
                let now = now.filter(|c| colors(self.db.card(*c)).contains(x)).count();
                match against {
                    true => theirs.filter(has).count() as f32 + 100.0 * now as f32,
                    false => mine.filter(has).count() as f32,
                }
            }
            Choice::Word(w) => match topic {
                Topic::CreatureType | Topic::LandType => mine.filter(|c| c.now.subtypes.contains(w)).count() as f32,
                Topic::CardType if w == "creature" => 1.0,
                Topic::Name => {
                    let known = theirs.filter(|c| c.now.name == *w && !c.token);
                    known.map(|c| self.permanent(c)).fold(0.0, f32::max)
                }
                _ => 0.0,
            },
            Choice::Player(p) if *p != self.you => 100.0 - v.players[p.0 as usize].life as f32 - self.late(*p),
            Choice::Number(n) => *n as f32,
            _ => 0.0,
        }
    }

    fn is_odd(&self, c: &CardView, of: Quality) -> bool {
        let n = match of {
            Quality::Power => c.now.power,
            Quality::Toughness => c.now.toughness,
            _ => Some(c.now.mana_value as i32),
        };
        n.is_some_and(|n| n % 2 != 0)
    }

    /// Whether `object` has protection from `from`.
    pub fn protected(&self, object: &'a CardView, from: &CardView) -> bool {
        let mut e = self.with_source(Some(object));
        e.you = object.now.controller;
        object.now.keywords.iter().any(|k| match k {
            Keyword::Protection(f) => e.matches(from, f),
            _ => false,
        })
    }

    /// Whether `object` has hexproof from `from`.
    fn hexproof_from(&self, object: &'a CardView, from: &CardView) -> bool {
        let mut e = self.with_source(Some(object));
        e.you = object.now.controller;
        object.now.keywords.iter().any(|k| match k {
            Keyword::HexproofFrom(f) => e.matches(from, f),
            _ => false,
        })
    }

    // ---- Ward ----

    /// The same once this much mana is spent.
    pub fn spend(&self, mana: u32) -> Self {
        let spare = self.spare.map(|s| s.saturating_sub(mana));
        Eval { spare, ..self.clone() }
    }

    /// What these effects are worth after paying for what protects their targets
    /// (rule 702.21). They do nothing if that is more than `you` can pay.
    pub fn guarded(&self, list: &[Effect]) -> f32 {
        self.toll(&self.targets).map_or(0.0, |t| self.effects(list) + t.0)
    }

    /// What it costs to aim at these, as a value and as mana. `None` if `you`
    /// can't pay all of it.
    pub fn toll(&self, targets: &[Vec<Target>]) -> Option<(f32, u32)> {
        let Some(spare) = self.spare.filter(|_| !self.guards.is_empty()) else {
            return Some((0.0, 0));
        };
        let (mut worth, mut price) = (0.0, Price::default());
        for g in self.guards.iter() {
            let payer = self.with_source(Some(g.card));
            for (i, t) in targets.iter().flatten().enumerate() {
                let again = targets.iter().flatten().take(i).any(|u| u == t);
                if !again && self.stops(g, *t) {
                    worth += payer.costs(g.price);
                    if !g.price.0.iter().all(|c| self.can_pay(&payer, c, &mut price)) {
                        return None;
                    }
                }
            }
        }
        (price.mana <= spare).then_some((worth, price.mana))
    }

    /// Whether the ability triggers as `you` aim at this with `source`.
    fn stops(&self, g: &Guard, t: Target) -> bool {
        let Trigger::BecomesTarget {
            what, by, of, player, ..
        } = &g.ability.when
        else {
            return false;
        };
        let mut e = self.with_source(Some(g.card));
        e.you = g.card.now.controller;
        // Some only look at spells. Most abilities come from the battlefield.
        let fits = |s: &CardView| *of == Filter::Any || s.zone != Zone::Battlefield && e.matches(s, of);
        let aimed = match t {
            Target::Object(o) => {
                let card = self.view.battlefield.iter().find(|c| c.id == o);
                card.is_some_and(|c| e.matches(c, what))
            }
            Target::Player(p) => player.is_some_and(|w| e.who(w, p)),
        };
        aimed && e.who(*by, self.you) && self.source.is_none_or(fits)
    }

    /// Whether `you` have what this costs.
    pub fn affords(&self, costs: &Costs) -> bool {
        let mut price = Price::default();
        costs.0.iter().all(|c| self.can_pay(self, c, &mut price))
    }

    /// Whether there is enough for this as well, after what `price` already takes.
    fn can_pay(&self, payer: &Eval, c: &Cost, price: &mut Price) -> bool {
        let count = |n: &Value| payer.number(n).max(0) as usize;
        match c {
            Cost::Mana(m) | Cost::Waterbend(m) => {
                let helps = |c: &&CardView| {
                    let able = c.now.is_creature() || c.now.is(CardType::Artifact);
                    able && c.now.controller == self.you && !c.tapped
                };
                let help = match c {
                    Cost::Waterbend(_) => self.view.battlefield.iter().filter(helps).count() as u32,
                    _ => 0,
                };
                price.mana += m.mana_value().saturating_sub(help);
            }
            Cost::Generic(n) => price.mana += count(n) as u32,
            Cost::PayLife(n) => {
                price.life += payer.number(n);
                return price.life <= self.view.players[self.you.0 as usize].life;
            }
            Cost::Discard { what, count: n, .. } => {
                // The spell itself has left the hand by then.
                let rest = self
                    .view
                    .hand
                    .iter()
                    .filter(|c| self.source.is_none_or(|s| s.id != c.id));
                let fits = rest.filter(|c| payer.matches(c, what)).count();
                price.cards += count(n);
                return price.cards <= fits;
            }
            Cost::Sacrifice { what, count: n, .. } => {
                let mine = self.view.battlefield.iter().filter(|c| c.now.controller == self.you);
                return mine.filter(|c| payer.matches(c, what)).count() >= count(n);
            }
            Cost::Exile {
                from: Zone::Graveyard,
                mana_value: Some(n),
                ..
            } => {
                let cards = &self.view.players[self.you.0 as usize].graveyard;
                let all: u32 = cards.iter().map(|c| mana_value(self.db.card(c.card))).sum();
                return all as usize >= count(n);
            }
            Cost::OneOf(all) => {
                let ways = all.iter().filter_map(|way| {
                    let mut p = price.clone();
                    let able = way.0.iter().all(|c| self.can_pay(payer, c, &mut p));
                    (able && self.spare.is_none_or(|s| p.mana <= s)).then_some(p)
                });
                match ways.min_by_key(|p| p.mana) {
                    Some(p) => *price = p,
                    None => return false,
                }
            }
            Cost::Reveal { what, count: n } => {
                let others = self
                    .view
                    .hand
                    .iter()
                    .filter(|c| self.source.is_none_or(|s| s.id != c.id));
                return others.filter(|c| payer.matches(c, what)).count() >= count(n);
            }
            Cost::Behold {
                what,
                count: n,
                from: Zone::Hand,
                ..
            } => {
                let others = self
                    .view
                    .hand
                    .iter()
                    .filter(|c| self.source.is_none_or(|s| s.id != c.id));
                let mine = self.view.battlefield.iter().filter(|c| c.now.controller == self.you);
                return others.chain(mine).filter(|c| payer.matches(c, what)).count() >= count(n);
            }
            // The rest is rare, and mostly possible.
            _ => {}
        }
        true
    }

    /// Targets that look legal. The engine has the last word.
    pub fn legal_targets(&self, kind: &TargetKind) -> Vec<Target> {
        let players = |ok: &dyn Fn(PlayerId) -> bool| -> Vec<Target> {
            let living = self.around().filter(|p| ok(p.id));
            living.map(|p| Target::Player(p.id)).collect()
        };
        let permanents = |ok: &dyn Fn(&CardView) -> bool| -> Vec<Target> {
            let open = self.view.battlefield.iter().filter(|c| {
                !c.now.has(&Keyword::Shroud)
                    && !(c.now.has(&Keyword::Hexproof) && c.now.controller != self.you)
                    && !self.source.is_some_and(|s| {
                        self.protected(c, s) || c.now.controller != self.you && self.hexproof_from(c, s)
                    })
                    && ok(c)
            });
            open.map(|c| Target::Object(c.id)).collect()
        };
        match kind {
            TargetKind::AnyTarget => {
                let mut all = players(&|_| true);
                all.extend(permanents(&|c| c.now.is_creature() || c.now.is(CardType::Planeswalker)));
                all
            }
            TargetKind::Permanent(f) => permanents(&|c| self.matches(c, f)),
            TargetKind::Player(w) => players(&|p| self.who(*w, p)),
            TargetKind::PlayerWho(w) => self.select(&w.one_of),
            TargetKind::Spell(f) => {
                let spells = self.view.stack.iter().filter(|i| i.kind == StackKind::Spell);
                spells
                    .filter(|i| i.card.is_some_and(|c| self.spell_matches(i, self.db.card(c), f)))
                    .map(|i| Target::Object(i.id))
                    .collect()
            }
            TargetKind::Ability(f) => {
                let abilities = self.view.stack.iter().filter(|i| i.kind != StackKind::Spell);
                let source = |i: &&StackView| self.view.card(i.source).is_none_or(|c| self.matches(c, f));
                abilities.filter(source).map(|i| Target::Object(i.id)).collect()
            }
            TargetKind::AnyOf(kinds) => {
                let mut all: Vec<Target> = kinds.iter().flat_map(|k| self.legal_targets(k)).collect();
                let mut seen = vec![];
                all.retain(|t| {
                    !seen.contains(t) && {
                        seen.push(*t);
                        true
                    }
                });
                all
            }
            TargetKind::CardIn { zone, filter } => {
                let cards = match zone {
                    Zone::Graveyard => self.view.players.iter().flat_map(|p| &p.graveyard).collect(),
                    Zone::Exile => self.view.exile.iter().collect(),
                    Zone::Ante => self.view.players.iter().flat_map(|p| &p.ante).collect(),
                    _ => vec![],
                };
                let ok = cards.into_iter().filter(|c| self.matches(c, filter));
                ok.map(|c| Target::Object(c.id)).collect()
            }
        }
    }

    fn spell_matches(&self, i: &StackView, d: &CardDef, f: &Filter) -> bool {
        match f {
            Filter::Any | Filter::Other => true,
            Filter::Type(t) => d.is(*t),
            Filter::Supertype(t) => d.supertypes.contains(t),
            Filter::Subtype(s) => d.subtypes.contains(s),
            Filter::Controller(w) | Filter::Owner(w) => self.who(*w, i.controller),
            Filter::ManaValueAtLeast(n) => mana_value(d) as i32 >= self.number(n),
            Filter::ManaValueAtMost(n) => mana_value(d) as i32 <= self.number(n),
            Filter::Color(c) => colors(d).contains(c),
            Filter::Colorless => colors(d).is_empty(),
            Filter::All(v) => v.iter().all(|f| self.spell_matches(i, d, f)),
            Filter::AnyOf(v) => v.iter().any(|f| self.spell_matches(i, d, f)),
            Filter::Not(f) => !self.spell_matches(i, d, f),
            _ => false,
        }
    }

    // ---- Values of cards ----

    /// A permanent on the battlefield, for whoever controls it.
    pub fn permanent(&self, c: &CardView) -> f32 {
        let n = &c.now;
        let own = n.abilities.len().saturating_sub(keyword_abilities(&n.keywords));
        if n.is_creature() {
            let power = if n.restricted(Restriction::DamageByToughness) {
                n.tough()
            } else {
                n.pow()
            };
            let mut v = creature(power, n.tough(), &n.keywords, own);
            if n.restricted(Restriction::CantAttack) {
                v -= 0.6 * power.max(0) as f32;
            }
            if n.restricted(Restriction::CantBlock) {
                v -= 0.5;
            }
            v.max(0.1)
        } else if n.is(CardType::Planeswalker) {
            3.0 + 0.5 * c.counters.get(counters::LOYALTY).copied().unwrap_or(0) as f32
        } else if n.is(CardType::Land) {
            // One that gives no mana waits to be exchanged for another.
            let mana = |a: &Arc<Ability>| matches!(&**a, Ability::Activated(a) if a.is_mana_ability());
            if n.abilities.iter().any(mana) {
                2.0
            } else {
                1.0
            }
        } else {
            1.0 + 0.6 * n.mana_value as f32
        }
    }

    /// A card that is not on the battlefield, if its owner could play it.
    pub fn card(&self, d: &CardDef) -> f32 {
        if d.is(CardType::Land) {
            1.5
        } else if d.is(CardType::Creature) {
            let base = creature(
                d.power.unwrap_or(0),
                d.toughness.unwrap_or(0),
                &d.keywords,
                d.abilities.len(),
            );
            base + self.team_bonus(d) + self.copy_bonus(d)
        } else if d.is(CardType::Planeswalker) {
            3.5 + 0.5 * d.loyalty.unwrap_or(0) as f32
        } else {
            1.0 + 0.6 * mana_value(d) as f32
        }
    }

    /// How much this player wants a card in hand right now.
    pub fn wanted(&self, o: ObjectId) -> f32 {
        let Some(c) = self.view.card(o) else { return 0.0 };
        if c.zone == Zone::Battlefield {
            return self.permanent(c);
        }
        let mine = |c: &&CardView| c.now.is(CardType::Land);
        let on_table = self
            .view
            .battlefield
            .iter()
            .filter(|c| c.now.controller == self.you)
            .filter(mine)
            .count();
        let in_hand = self.view.hand.iter().filter(mine).count();
        let others = in_hand - usize::from(c.zone == Zone::Hand && c.now.is(CardType::Land)).min(in_hand);
        if c.now.is(CardType::Land) {
            let some = match on_table + others {
                0..=2 => 9.0,
                3 => 5.0,
                4..=5 => 2.0,
                _ => 0.5,
            };
            return some + 0.3 * mana::land(self, c, &mana::need(self), mana::short(self));
        }
        let d = self.db.card(c.card);
        // Cards that stay out of reach for long are worth less.
        let late = mana_value(d).saturating_sub((on_table + in_hand).max(2) as u32 + 1);
        self.card(d) - late as f32
    }

    /// What it costs to give up so many cards of the hand, the least wanted first.
    fn least(&self, n: usize) -> f32 {
        let hand = self
            .view
            .hand
            .iter()
            .filter(|c| self.source.is_none_or(|s| s.id != c.id));
        let mut worth: Vec<f32> = hand.map(|c| (0.6 * self.wanted(c.id)).clamp(0.3, CARD)).collect();
        worth.sort_by(f32::total_cmp);
        worth.iter().take(n).sum()
    }

    fn copy_bonus(&self, d: &CardDef) -> f32 {
        let copied = d.abilities.iter().filter_map(|a| match &**a {
            Ability::EntersAsCopy(c) if c.from == Zone::Battlefield => Some(&c.of),
            _ => None,
        });
        let values = copied.flat_map(|f| self.view.battlefield.iter().filter(move |c| self.matches(c, f)));
        values.map(|c| self.permanent(c)).fold(0.0, f32::max)
    }

    /// Extra value of static abilities that improve creatures already there.
    fn team_bonus(&self, d: &CardDef) -> f32 {
        let e = self.with_source(None);
        let mut v = 0.0;
        for a in &d.abilities {
            let Ability::Static(s) = &**a else { continue };
            let each = e.gives(&s.gives);
            for c in self
                .view
                .battlefield
                .iter()
                .filter(|c| c.now.is_creature() && e.matches(c, &s.affects))
            {
                v += each * self.sign(c.now.controller);
            }
        }
        v
    }

    /// What lasting modifications are worth to the controller of a creature.
    fn gives(&self, gives: &[Modification]) -> f32 {
        gives
            .iter()
            .map(|m| match m {
                Modification::AddPt(p, t) => self.number(p) as f32 + 0.5 * self.number(t) as f32,
                Modification::AddKeyword(Keyword::Defender) => -1.5,
                Modification::AddKeyword(_) | Modification::AddAbility(_) => 0.8,
                Modification::AddStickerAbilities(_) => 0.4,
                Modification::AddWord { .. } | Modification::ChangeWord(_) | Modification::TextBox(_) => 0.0,
                Modification::RemoveKeyword(_) | Modification::LoseNamed(_) | Modification::CantHave(_) => -0.8,
                Modification::LoseAllAbilities | Modification::LoseNonManaAbilities => -1.0,
                Modification::LoseThisAbility | Modification::LoseAbility(_) | Modification::Enchants(_) => 0.0,
                Modification::Rule(Restriction::CantAttack) => -2.0,
                Modification::Rule(Restriction::CantBlock | Restriction::MustAttack | Restriction::MustBlock) => -1.0,
                Modification::Rule(
                    Restriction::IgnoresDefender
                    | Restriction::AsThoughUnblocked
                    | Restriction::AttacksWithHaste
                    | Restriction::AbilitiesWithHaste,
                ) => 1.0,
                Modification::Combat(CombatRule::Goaded | CombatRule::MustAttack(_)) => -1.0,
                Modification::Combat(CombatRule::MinBlockers(_) | CombatRule::MaxBlockers(_)) => 0.8,
                Modification::Combat(
                    CombatRule::MustBeBlocked(_)
                    | CombatRule::MustBeBlockedBy(_)
                    | CombatRule::Lures(_)
                    | CombatRule::BlocksWalkers,
                ) => 0.0,
                Modification::Combat(CombatRule::ReachAgainst(_)) => 0.2,
                Modification::Combat(CombatRule::Walks(_)) => 0.8,
                Modification::Combat(_) => -0.5,
                Modification::Rule(Restriction::DoesntUntap | Restriction::CantBecomeUntapped) => -2.0,
                Modification::Rule(Restriction::CantBeBlocked) => 1.5,
                Modification::Rule(Restriction::NoCombatDamage) => -2.0,
                Modification::CantBeTargetOf(_) => 0.6,
                Modification::CantBeAttached(_) | Modification::AttachedOnlyTo(_) => 0.0,
                Modification::MaxCounters { .. } => 0.0,
                _ => 0.0,
            })
            .sum()
    }

    /// What an Aura or Equipment does for the creature that wears it.
    pub fn host_bonus(&self, d: &CardDef) -> f32 {
        let statics = d.abilities.iter().filter_map(|a| match &**a {
            Ability::Static(s) if s.affects == Filter::Host => Some(self.gives(&s.gives)),
            _ => None,
        });
        statics.sum()
    }

    /// What this Aura or Equipment is worth on these permanents.
    fn wearing(&self, d: &CardDef, on: &Sel) -> f32 {
        let small = d.abilities.iter().find_map(|a| match &**a {
            Ability::Static(s) if s.affects == Filter::Host => s.gives.iter().find_map(|g| match g {
                Modification::SetPt(Some(p), Some(t)) => Some((self.number(p) + self.number(t)) as f32),
                _ => None,
            }),
            _ => None,
        });
        let each = self.cards(on).into_iter().map(|c| {
            let worth = match small {
                Some(size) => 0.6 * (size - (c.now.power.unwrap_or(0) + c.now.toughness.unwrap_or(0)) as f32),
                None => self.host_bonus(d) * self.as_host(c),
            };
            self.sign(c.now.controller) * worth
        });
        each.sum()
    }

    pub fn takes_control(&self, d: &CardDef) -> bool {
        d.abilities
            .iter()
            .any(|a| matches!(&**a, Ability::Static(s) if s.gives.contains(&Modification::GainControl)))
    }

    /// How well a creature would use extra power, from 0 to 1.
    fn as_host(&self, c: &CardView) -> f32 {
        if !c.now.is_creature() || c.now.has(&Keyword::Defender) || c.now.restricted(Restriction::CantAttack) {
            return 0.2;
        }
        let evasive = [Keyword::Flying, Keyword::Trample, Keyword::Menace, Keyword::FirstStrike]
            .iter()
            .any(|k| c.now.has(k));
        let mut q = 0.5 + 0.05 * self.permanent(c).min(6.0);
        if evasive {
            q += 0.2;
        }
        if c.sick && !c.now.has(&Keyword::Haste) {
            q -= 0.2;
        }
        q
    }

    /// Something on the stack, for the player who controls it.
    pub fn stack_item(&self, i: &StackView) -> f32 {
        let mut e = Eval::new(self.view, self.db, i.controller).with_source(self.view.card(i.source));
        (e.x, e.cast) = (i.x, i.cast.clone());
        if let Some(d) = i.card.map(|c| self.db.card(c)).filter(|d| d.is_permanent()) {
            return e.card(d);
        }
        let parts = i.parts.iter().map(|p| {
            e.set_targets(&p.specs, p.targets.clone());
            e.effects(&p.effects)
        });
        parts.sum()
    }

    /// What something on the stack does to permanents, as far as tricks can help.
    pub fn threat(&self, i: &StackView) -> Threat {
        let mut e = Eval::new(self.view, self.db, i.controller).with_source(self.view.card(i.source));
        (e.x, e.cast) = (i.x, i.cast.clone());
        let mut out = Threat {
            aims: i.targets.iter().filter_map(|t| t.object()).collect(),
            ..Threat::default()
        };
        for p in &i.parts {
            e.set_targets(&p.specs, p.targets.clone());
            e.harms(&p.effects, &p.divided, &mut out.harms);
        }
        out
    }

    fn harms(&self, list: &[Effect], divided: &[Vec<(Target, u32)>], out: &mut Vec<(ObjectId, Harm)>) {
        let [e, rest @ ..] = list else { return };
        let all = |s: &Sel, h: Harm| self.cards(s).into_iter().map(move |c| (c.id, h)).collect::<Vec<_>>();
        match e {
            Effect::Pick(how) if how.all => {
                let mut open = self.cards(&how.from);
                open.retain(|c| self.matches(c, &how.what));
                let all = open.iter().map(|c| Target::Object(c.id)).collect();
                return self.picked(all, vec![]).harms(rest, divided, out);
            }
            Effect::Damage { amount, to, from, .. } => {
                let from = from
                    .as_ref()
                    .and_then(|f| self.cards(f).first().copied())
                    .or(self.source);
                let deadly = from.is_some_and(|c| c.now.has(&Keyword::Deathtouch));
                for o in self.select(to).into_iter().filter_map(|t| t.object()) {
                    out.push(match self.number_for(amount, Target::Object(o)) {
                        n if n > 0 && deadly => (o, Harm::Destroy),
                        n => (o, Harm::Damage(n)),
                    });
                }
            }
            Effect::DamageDivided(n) => {
                let shares = divided.get(*n).into_iter().flatten();
                out.extend(shares.filter_map(|(t, n)| Some((t.object()?, Harm::Damage(*n as i32)))));
            }
            Effect::Fight(a, b) => {
                for (a, b) in [(a, b), (b, a)] {
                    let power = self.cards(a).first().map_or(0, |c| c.now.pow().max(0));
                    out.extend(all(b, Harm::Damage(power)));
                }
            }
            Effect::Destroy(s) => out.extend(all(s, Harm::Destroy)),
            Effect::Exile(s)
            | Effect::ReturnToHand(s)
            | Effect::PutIntoGraveyard(s)
            | Effect::ShuffleIntoLibrary(s) => out.extend(all(s, Harm::Gone)),
            Effect::PutOnLibrary { what, .. } => out.extend(all(what, Harm::Gone)),
            Effect::Modify { what, gives, .. } => {
                for g in gives {
                    match g {
                        Modification::AddPt(_, n) => out.extend(all(what, Harm::Shrink(-self.number(n)))),
                        Modification::GainControl => out.extend(all(what, Harm::Gone)),
                        _ => {}
                    }
                }
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => self.harms(if self.condition(condition) { then } else { otherwise }, divided, out),
            _ => {}
        }
        self.harms(rest, divided, out);
    }

    /// What it is worth that this creature gets a boost before the threat comes true.
    fn rescue(&self, t: &Threat, c: &CardView, b: &Boost) -> f32 {
        let harms = || t.harms.iter().filter(|h| h.0 == c.id).map(|h| h.1);
        if c.now.controller != self.you || harms().next().is_none() {
            return 0.0;
        }
        let stays = |b: &Boost| {
            let (mut hurt, mut less) = (c.damage as i32, 0);
            let mut destroyed = false;
            for h in harms() {
                match h {
                    Harm::Damage(n) => hurt += n,
                    Harm::Shrink(n) => less += n,
                    Harm::Destroy => destroyed = true,
                    Harm::Gone => return false,
                }
            }
            let left = c.now.tough() + b.toughness - less;
            let shield = b.regenerates || self.shielded.contains(&c.id);
            let tough = c.now.has(&Keyword::Indestructible)
                || b.keywords.contains(&Keyword::Indestructible)
                || shield && !c.now.restricted(Restriction::CantBeRegenerated);
            !c.now.is_creature() && !destroyed || left > 0 && (tough || !destroyed && left > hurt)
        };
        let hides = b.hides && t.aims.contains(&c.id);
        if !stays(&Boost::default()) && (hides || stays(b)) {
            self.permanent(c)
        } else {
            0.0
        }
    }

    pub fn set_targets(&mut self, specs: &[TargetSpec], targets: Vec<Vec<Target>>) {
        self.targets = targets;
        self.divided = specs
            .iter()
            .map(|s| s.divide.as_ref().map_or(0, |v| self.number(v)))
            .collect();
    }

    /// Shares damage among targets: kill what can be killed, cheapest first,
    /// and send the rest at a player if there is one.
    pub fn split(&self, targets: &[Target], total: i32) -> Vec<i32> {
        let mut out = vec![1; targets.len()];
        let mut left = total - targets.len() as i32;
        let need = |t: &Target| {
            let c = t.object().and_then(|o| self.view.card(o));
            c.filter(|c| c.now.controller != self.you)
                .map(|c| (c.now.tough() - c.damage as i32 - 1).max(0))
        };
        let mut order: Vec<usize> = (0..targets.len()).collect();
        order.sort_by_key(|i| need(&targets[*i]).unwrap_or(i32::MAX));
        for i in order {
            if let Some(n) = need(&targets[i]).filter(|n| *n <= left) {
                out[i] += n;
                left -= n;
            }
        }
        let foe = targets.iter().position(|t| t.player().is_some_and(|p| p != self.you));
        if let Some(x) = out.get_mut(foe.unwrap_or(0)) {
            *x += left.max(0);
        }
        out
    }

    // ---- Selectors, numbers and conditions ----

    fn select(&self, s: &Sel) -> Vec<Target> {
        let players = |v: Vec<PlayerId>| v.into_iter().map(Target::Player).collect();
        match s {
            Sel::This => self.source.iter().map(|c| Target::Object(c.id)).collect(),
            Sel::Target(n) => self.targets.get(*n).cloned().unwrap_or_default(),
            Sel::Last | Sel::Picked => self.last.clone(),
            Sel::Rest => self.rest.clone(),
            Sel::That | Sel::Those => self.that.into_iter().filter(|t| t.object().is_some()).collect(),
            Sel::ThatPlayer | Sel::ThosePlayers => self.that.into_iter().filter(|t| t.player().is_some()).collect(),
            Sel::Moved | Sel::MovedTo(_) => self.moved.clone(),
            Sel::AttachedTo(_) | Sel::Became(_) => vec![],
            Sel::Newest(s) => self.select(s).into_iter().last().into_iter().collect(),
            Sel::Affected | Sel::Damaged | Sel::Drawn => self.done.iter().map(|(t, _)| *t).collect(),
            Sel::Paid
            | Sel::Convoked
            | Sel::Dug
            | Sel::Giver
            | Sel::Aimed
            | Sel::ObjectsOf(_)
            | Sel::LastOf(_)
            | Sel::LastNoted
            | Sel::AllNoted
            | Sel::SplicedOnto(_)
            | Sel::TopCards { .. }
            | Sel::TopOfGraveyard { .. }
            | Sel::BottomCards { .. }
            | Sel::OnStack(_) => vec![],
            Sel::DamageSources => self.select(&Sel::Each(Filter::Any)),
            Sel::These(all) => all.clone(),
            Sel::Searched | Sel::Agreed => vec![],
            Sel::Promised => vec![],
            Sel::Voters(w) => {
                let all = self
                    .votes
                    .iter()
                    .filter(|(_, v)| matches!(v, Choice::Word(x) if x == w));
                all.map(|(p, _)| Target::Player(*p)).collect()
            }
            Sel::VotersOfNumber(v) => {
                let n = self.number(v);
                let all = self.numbers_voted().filter(|(_, x)| *x == n);
                all.map(|(p, _)| Target::Player(p)).collect()
            }
            Sel::Voted | Sel::MostVoted => {
                let count = |v: &Choice| self.votes.iter().filter(|(_, w)| w == v).count();
                let top = self.votes.iter().map(|(_, v)| count(v)).max().unwrap_or(0);
                let there = |t: &Target| self.votes_for(*t) > 0 && (*s == Sel::Voted || self.votes_for(*t) == top);
                let objects = self.view.battlefield.iter().map(|c| Target::Object(c.id));
                let players = self.view.players.iter().map(|p| Target::Player(p.id));
                objects.chain(players).filter(there).collect()
            }
            Sel::VotedAsYou | Sel::VotedDifferently => vec![],
            Sel::Whom => self.whom.into_iter().collect(),
            Sel::PlayersWho(all, is) => {
                let mut all = self.select(all);
                all.retain(|t| self.about(*t).condition(is));
                all
            }
            Sel::NotedPlayers(_) => vec![],
            Sel::AttackedPlayers => {
                let mut all: Vec<Target> = self.view.combat.iter().map(|a| a.defender).collect();
                all.retain(|t| matches!(t, Target::Player(_)));
                all.sort();
                all.dedup();
                all
            }
            Sel::TargetsOf(s) => {
                let of = self.select(s);
                let items = self.view.stack.iter().filter(|i| of.contains(&Target::Object(i.id)));
                items.flat_map(|i| i.targets.iter().copied()).collect()
            }
            Sel::Now(s) => self.select(s),
            Sel::Defending(s) => {
                let of = self.select(s);
                let all = self
                    .view
                    .combat
                    .iter()
                    .filter(|a| of.contains(&Target::Object(a.attacker)));
                let whose = |t: Target| match t {
                    Target::Object(id) => self.view.card(id).map(|c| Target::Player(c.now.controller)),
                    player => Some(player),
                };
                all.filter_map(|a| whose(a.defender)).collect()
            }
            Sel::HurtBy(_) => vec![],
            Sel::AttackedBy(s) => {
                let of = self.select(s);
                let all = self.view.combat.iter();
                all.filter(|a| of.contains(&Target::Object(a.attacker)))
                    .map(|a| a.defender)
                    .collect()
            }
            Sel::Except(all, but) => {
                let but = self.select(but);
                let mut all = self.select(all);
                all.retain(|t| !but.contains(t));
                all
            }
            Sel::Together(all) => all.iter().flat_map(|s| self.select(s)).collect(),
            Sel::Among { those, what } => {
                let cards = self.cards(those).into_iter().filter(|c| self.matches(c, what));
                cards.map(|c| Target::Object(c.id)).collect()
            }
            Sel::ChosenPlayer => match self.source.and_then(|s| s.chosen.as_ref()) {
                Some(c) => players(c.players.clone()),
                None => players(self.opponents().take(1).map(|p| p.id).collect()),
            },
            Sel::YourCommanders => vec![],
            Sel::EnchantedPlayer => {
                let on = self.source.and_then(|c| c.on_player);
                on.map(Target::Player).into_iter().collect()
            }
            Sel::Host => self
                .source
                .and_then(|c| c.attached_to)
                .map(Target::Object)
                .into_iter()
                .collect(),
            Sel::Each(f) => self
                .view
                .battlefield
                .iter()
                .filter(|c| self.matches(c, f))
                .map(|c| Target::Object(c.id))
                .collect(),
            Sel::CardsIn { zone, who, filter } => {
                let mut out = vec![];
                for p in self.players(who) {
                    let cards = match zone {
                        Zone::Graveyard => &self.view.players[p.0 as usize].graveyard,
                        Zone::Hand if p == self.view.viewer => &self.view.hand,
                        _ => continue,
                    };
                    out.extend(
                        cards
                            .iter()
                            .filter(|c| self.matches(c, filter))
                            .map(|c| Target::Object(c.id)),
                    );
                }
                out
            }
            Sel::You => players(vec![self.you]),
            Sel::EachOpponent => players(self.opponents().map(|p| p.id).collect()),
            Sel::EachPlayer | Sel::StartingWith(_) => {
                players(self.view.players.iter().filter(|p| !p.lost).map(|p| p.id).collect())
            }
            Sel::LeftOf(who) | Sel::RightOf(who) => {
                let n = self.view.players.len();
                let step = if matches!(s, Sel::LeftOf(_)) { 1 } else { n - 1 };
                let next = |p: PlayerId| PlayerId(((p.0 as usize + step) % n) as u8);
                players(self.players(who).into_iter().map(next).collect())
            }
            Sel::ControllerOf(s) => {
                let mut all = self.cards(s).iter().map(|c| c.now.controller).collect::<Vec<_>>();
                all.extend(self.select(s).into_iter().filter_map(|t| t.player()));
                players(all)
            }
            Sel::PartnerOf(s) => {
                let partner = |c: &&CardView| {
                    c.paired_with
                        .and_then(|o| self.view.card(o))
                        .map(|c| Target::Object(c.id))
                };
                self.cards(s).iter().filter_map(partner).collect()
            }
            Sel::OwnerOf(s) => players(self.cards(s).iter().map(|c| c.owner).collect()),
        }
    }
    fn cards(&self, s: &Sel) -> Vec<&'a CardView> {
        let ids = self.select(s).into_iter().filter_map(|t| t.object());
        ids.filter_map(|o| self.view.card(o).or(self.source.filter(|s| s.id == o)))
            .collect()
    }
    pub fn players(&self, s: &Sel) -> Vec<PlayerId> {
        self.select(s).into_iter().filter_map(|t| t.player()).collect()
    }

    fn about(&self, whom: Target) -> Self {
        let whom = Some(whom);
        Eval { whom, ..self.clone() }
    }

    /// A number that can depend on whom it is for.
    fn number_for(&self, v: &Value, whom: Target) -> i32 {
        match v {
            Value::N(n) => *n,
            _ => self.about(whom).number(v),
        }
    }

    pub fn number(&self, v: &Value) -> i32 {
        let sum = |s: &Sel, f: &dyn Fn(&CardView) -> i32| self.cards(s).into_iter().map(f).sum();
        let of = |s: &Sel, f: &dyn Fn(&PlayerSummary) -> i32| {
            self.players(s)
                .into_iter()
                .map(|p| f(&self.view.players[p.0 as usize]))
                .sum()
        };
        match v {
            Value::N(n) => *n,
            Value::X => self.x as i32,
            Value::ThatMuch => 1,
            Value::Count(f) => self.view.battlefield.iter().filter(|c| self.matches(c, f)).count() as i32,
            Value::CountSel(s) => self.select(s).len() as i32,
            Value::DoneTo(s) => {
                let these = self.select(s);
                let of = self.done.iter().filter(|(t, _)| these.contains(t));
                of.map(|(_, n)| *n).sum()
            }
            Value::ExcessOn(s) => {
                let over = |(t, n): &(Target, i32)| {
                    let c = t.object().and_then(|id| self.view.card(id))?;
                    Some((n - (c.now.tough() - c.damage as i32).max(0)).max(0))
                };
                let these = self.select(s);
                let of = self.done.iter().filter(|(t, _)| these.contains(t));
                of.filter_map(over).sum()
            }
            Value::PowerOf(s) => sum(s, &|c| c.now.pow()),
            Value::StationPowerOf(s) => sum(s, &|c| c.now.pow()),
            Value::ToxicOf(s) => sum(s, &|c| c.now.toxic() as i32),
            Value::TypesNotedFor(s) => sum(s, &|_| 2),
            Value::KeywordOf { of, .. } => sum(of, &|_| 1),
            Value::ToughnessOf(s) => sum(s, &|c| c.now.tough()),
            Value::BasePowerOf(s) => sum(s, &|c| c.now.base_power.unwrap_or(0)),
            Value::BaseToughnessOf(s) => sum(s, &|c| c.now.base_toughness.unwrap_or(0)),
            Value::TimesMutated(s) => sum(s, &|c| c.under.len() as i32),
            Value::ManaValueOf(s) => sum(s, &|c| c.now.mana_value as i32),
            Value::ManaSymbols { of, .. } => sum(of, &|c| (c.now.mana_value as i32 + 1) / 2),
            Value::GenericOf(s) => sum(s, &|c| c.now.mana_value as i32 / 2),
            Value::LifeOf(s) => of(s, &|p| p.life),
            Value::HandSizeOf(s) => of(s, &|p| p.hand_size as i32),
            Value::PoisonOf(s) => of(s, &|p| p.poison as i32),
            Value::Greatest { of, what } | Value::Least { of, what } => {
                let number = |c: &&CardView| match what {
                    Quality::Power => c.now.pow(),
                    Quality::Toughness => c.now.tough(),
                    _ => c.now.mana_value as i32,
                };
                let cards = self.cards(of);
                let all = cards.iter().map(number);
                let least = matches!(v, Value::Least { .. });
                if least { all.min() } else { all.max() }.unwrap_or(0)
            }
            Value::Devotion(_) => (self.view.battlefield.iter())
                .filter(|c| c.now.controller == self.you && !c.now.is(CardType::Land))
                .count() as i32,
            // Close enough: some of them are alike.
            Value::Kinds { of, .. } => self.cards(of).len().min(3) as i32,
            Value::Alike { of, .. } => self.cards(of).len().min(2) as i32,
            Value::CountersOn { on, kind } => sum(on, &|c| match kind {
                Some(kind) => c.counters.get(kind).copied().unwrap_or(0) as i32,
                None => c.counters.values().sum::<u32>() as i32,
            }),
            Value::Stickers(v) => sum(&v.on, &|c| c.stickers.len() as i32),
            Value::Happened(_)
            | Value::TotalOf(_)
            | Value::HappenedTo { .. }
            | Value::ObjectsOf(_)
            | Value::PlayersOf(_) => 1,
            Value::TimesPaid(name) => self.cast.times_paid(name) as i32,
            Value::TimesPaidFor { .. } => 0,
            Value::HandAtTurnStart(who) => of(who, &|p| p.hand_size as i32),
            Value::LifeAtTurnStart(who) => of(who, &|p| p.life),
            Value::ManaSpent => match self.cast.spent.total() {
                0 => self.source.map_or(0, |c| c.now.mana_value as i32),
                n => n as i32,
            },
            Value::ChosenNumber => self.source.and_then(|s| s.chosen.as_ref()?.number).unwrap_or(1) as i32,
            // About what a die shows, before it is rolled.
            Value::Rolled | Value::HighestRoll | Value::LowestRoll | Value::OtherRoll => self.rolled,
            Value::DifferentRolls | Value::AlikeRolls | Value::RollsOf(_) => 1,
            Value::EvenRolls | Value::OddRolls => 1,
            // As it is on average for five dice with six sides.
            Value::AlikeStored(_) => 2,
            Value::CountersRemoved | Value::RemovedFor(_) | Value::SacrificedFor(_) | Value::ModesChosen(_) => 1,
            Value::LifePaidFor(_) | Value::MostOf(_) | Value::WouldBeExcess { .. } => 2,
            Value::LifeBefore(who) => of(who, &|p| p.life),
            Value::VotedNumber(who) => {
                let who = self.players(who);
                self.numbers_voted()
                    .filter(|(p, _)| who.contains(p))
                    .map(|(_, n)| n)
                    .sum()
            }
            Value::PlayerCounters { of: who, kind } => of(who, &|p| match kind {
                Some(kind) => p.counters.get(kind).copied().unwrap_or(0) as i32,
                None => p.counters.values().sum::<u32>() as i32,
            }),
            Value::Tally { who, of: what } => of(who, &|p| {
                let n = match what {
                    Tally::Speed => p.status.speed,
                    Tally::Turns => self.view.turn.div_ceil(self.view.players.len() as u32),
                    Tally::SpellsCast => 1,
                    Tally::ExtraTurns => 0,
                    Tally::RingTemptations => p.status.temptations,
                    Tally::Dungeons | Tally::DungeonNames => p.status.completed.len() as u32,
                    Tally::CommanderCasts => p.commanders.iter().map(|c| c.casts).sum(),
                };
                n as i32
            }),
            Value::SnowSpent => self.cast.snow_spent as i32,
            Value::PaidWithLife => self.cast.paid_with_life as i32,
            // Before it is cast, any mana will do.
            Value::SpentOf { .. } => match self.cast.spent.total() {
                0 => 1,
                _ => 0,
            },
            Value::StartingLife => 20,
            Value::IdentityColors => 2,
            Value::PlayersLost => 0,
            Value::CastThisGame(_)
            | Value::CycledThisGame(_)
            | Value::TimesResolved
            | Value::DraftNumber(_)
            | Value::DraftRemoved { .. } => 1,
            Value::UnlockedDoors(f) => {
                let there = self.view.battlefield.iter().filter(|c| self.matches(c, f));
                there.flat_map(|c| &c.doors).filter(|d| d.unlocked).count() as i32
            }
            Value::Party(_) => 2,
            // What pack tactics asks for.
            Value::AttackPower => 6,
            Value::XOf(_) => 2,
            Value::CommandZoneCasts(_) => 1,
            Value::Votes(w) => {
                let word = |v: &Choice| matches!(v, Choice::Word(x) if x == w);
                self.votes.iter().filter(|(_, v)| word(v)).count() as i32
            }
            Value::VotesFor(s) => self.select(s).into_iter().map(|t| self.votes_for(t) as i32).sum(),
            Value::HighestVote => self.numbers_voted().map(|(_, n)| n).max().unwrap_or(0),
            Value::LowestVote => self.numbers_voted().map(|(_, n)| n).min().unwrap_or(0),
            Value::CountedAsCast(_) => 3,
            Value::ManaSpentOn(s) => sum(s, &|c| c.now.mana_value as i32),
            Value::ColorsSpentOn(s) => sum(s, &|c| c.now.colors.len() as i32),
            Value::ColorsSpent => match self.cast.spent.total() {
                0 => self.source.map_or(0, |c| c.now.colors.len() as i32),
                _ => self.cast.spent.0.iter().take(5).filter(|n| **n > 0).count() as i32,
            },
            Value::If {
                condition,
                then,
                otherwise,
            } => self.number(if self.condition(condition) { then } else { otherwise }),
            Value::Share { of, parts, rounded_up } => {
                let (n, parts) = (self.number(of), self.number(parts).max(1));
                (n + if *rounded_up { parts - 1 } else { 0 }).div_euclid(parts)
            }
            // Somebody pays something, mostly.
            Value::UnspentMana(who) => {
                let who = self.players(who);
                let there = self.view.players.iter().filter(|p| who.contains(&p.id));
                there.map(|p| p.mana.total() as i32).sum()
            }
            Value::PowerOfTwo(n) => 1 << self.number(n).clamp(0, 30),
            Value::UnspentManaOf { who, kinds } => {
                let who = self.players(who);
                let there = self.view.players.iter().filter(|p| who.contains(&p.id));
                let of = there.flat_map(|p| kinds.iter().map(|k| p.mana.0[*k as usize] as i32));
                of.sum()
            }
            Value::AddedUp(who) => self.players(who).len() as i32,
            Value::Highest { value, .. } | Value::Lowest { value, .. } => self.number(value),
            Value::Half { of, rounded_up } => (self.number(of) + *rounded_up as i32).div_euclid(2),
            Value::Plus(v) => v.iter().map(|v| self.number(v)).sum(),
            Value::Times(v) => v.iter().map(|v| self.number(v)).product(),
        }
    }

    pub fn condition(&self, c: &Condition) -> bool {
        match c {
            Condition::AtLeast(a, b) => self.number(a) >= self.number(b),
            Condition::Prime(n) => is_prime(self.number(n)),
            Condition::Kicked => self.cast.kicked(),
            Condition::Done => true,
            Condition::Paid(name) => self.cast.times_paid(name) > 0,
            Condition::CastAs(name) => self.cast.way == *name,
            Condition::WasCast => self.cast.from.is_some(),
            Condition::CastOffTime => self.cast.off_time,
            Condition::CastFrom(zone) => self.cast.from == Some(*zone),
            Condition::YourTurn => self.view.active == self.you,
            Condition::ExtraTurn => false,
            Condition::StartingPlayer | Condition::FirstUpkeep(_) | Condition::PoolUsed => false,
            Condition::TurnOf(s) => self.select(s).contains(&Target::Player(self.view.active)),
            Condition::During(steps) => steps.contains(&self.view.step),
            Condition::SharesProducedColor(_) => false,
            Condition::AreAmong(some, all) => {
                let (some, all) = (self.select(some), self.select(all));
                !some.is_empty() && some.iter().all(|t| all.contains(t))
            }
            Condition::Matches(s, f) => {
                let c = self.cards(s);
                !c.is_empty() && c.iter().all(|c| self.matches(c, f))
            }
            Condition::HasTitle { who, title, .. } => {
                let has = |p: PlayerId| self.view.players[p.0 as usize].status.titles.contains(title);
                self.players(who).into_iter().any(has)
            }
            Condition::Time(t) => self.view.time == Some(*t),
            Condition::LastTurn { .. } => true,
            Condition::ThisCombat(c) | Condition::ThisStep(c) | Condition::LastCombat { is: c, .. } => {
                self.condition(c)
            }
            Condition::AsCast(n) => self.cast.as_cast.get(*n) == Some(&true),
            Condition::StruckBy { .. } => true,
            Condition::CompletedDungeon(name) => {
                let mut done = self.view.players[self.you.0 as usize].status.completed.iter();
                done.any(|c| self.db.card(*c).name == *name)
            }
            Condition::Chose(word) => {
                let chosen = self.source.and_then(|s| s.chosen.as_ref());
                chosen.is_some_and(|c| c.words.contains(word))
            }
            // Which of the players it would be true for is not worked out.
            Condition::AnyPlayer(..) | Condition::CameSinceUpkeep(_) => true,
            Condition::WouldDestroy { .. } => false,
            Condition::Not(c) => !self.condition(c),
            Condition::All(v) => v.iter().all(|c| self.condition(c)),
            Condition::AnyOf(v) => v.iter().any(|c| self.condition(c)),
        }
    }

    // ---- Effects ----

    /// What running these effects now is worth to `you`. What they do to creatures for this
    /// turn is worked out together.
    pub fn effects(&self, list: &[Effect]) -> f32 {
        let notes = Notes::default();
        let e = Eval {
            notes: Some(notes.clone()),
            ..self.clone()
        };
        e.run(list) + self.boosted(&notes.take())
    }

    /// Runs these as a part of the effects around them.
    fn run(&self, list: &[Effect]) -> f32 {
        match list {
            [] => 0.0,
            [Effect::Pick(how), rest @ ..] => self.pick(how, rest),
            [e] => self.effect(e),
            [e, rest @ ..] => {
                let after = self.after(e);
                self.effect(e) + after.as_ref().unwrap_or(self).run(rest)
            }
        }
    }

    /// Writes down what happens to this creature this turn.
    fn note_boost(&self, c: &CardView, b: Boost) {
        if let Some(notes) = &self.notes {
            let mut notes = notes.borrow_mut();
            match notes.iter_mut().find(|n| n.0 == c.id) {
                Some(n) => n.1.and(&b),
                None => notes.push((c.id, b)),
            }
        }
    }

    /// How the next effects see what this one did, as far as they can ask.
    fn after(&self, e: &Effect) -> Option<Self> {
        let moved = |moved: Vec<Target>| Eval { moved, ..self.clone() };
        let done = |to: Vec<Target>, n: &Value| Eval {
            done: to.into_iter().map(|t| (t, self.number_for(n, t).max(0))).collect(),
            ..self.clone()
        };
        let each = |who: &Sel, n: &Value, most: &dyn Fn(PlayerId) -> i32| {
            let all = self.players(who).into_iter();
            all.map(|p| most(p).min(self.number_for(n, Target::Player(p)))).sum()
        };
        // There are more of them than can be seen.
        let unknown = |n: i32| vec![Target::Object(ObjectId(0)); n.clamp(0, 100) as usize];
        Some(match e {
            Effect::Destroy(s) => {
                let gone = self.cards(s).into_iter();
                let gone = gone.filter(|c| !c.now.has(&Keyword::Indestructible));
                moved(gone.map(|c| Target::Object(c.id)).collect())
            }
            Effect::Exile(s)
            | Effect::ReturnToHand(s)
            | Effect::PutIntoGraveyard(s)
            | Effect::PutIntoCommandZone(s)
            | Effect::SacrificeObjects(s)
            | Effect::ControllerSacrifices(s)
            | Effect::DiscardCards(s) => moved(self.select(s)),
            Effect::Sacrifice { who, count, .. } => {
                let n = self.number(count);
                let of = |p| (self.view.battlefield.iter()).filter(move |c| c.now.controller == p);
                let each = self.players(who).into_iter();
                moved(
                    each.flat_map(|p| of(p).take(n.max(0) as usize))
                        .map(|c| Target::Object(c.id))
                        .collect(),
                )
            }
            Effect::Discard { who, count, .. } => {
                let hand = |p: PlayerId| self.view.players[p.0 as usize].hand_size as i32;
                moved(unknown(each(who, count, &hand)))
            }
            Effect::Mill { who, count } => {
                let library = |p: PlayerId| self.view.players[p.0 as usize].library_size as i32;
                moved(unknown(each(who, count, &library)))
            }
            Effect::Damage { amount, to, .. } => done(self.select(to), amount),
            Effect::Draw { who, count: n }
            | Effect::LoseLife { who, amount: n }
            | Effect::GainLife { who, amount: n } => done(self.select(who), n),
            _ => return None,
        })
    }

    /// The same effects once these were picked.
    pub fn picked(&self, last: Vec<Target>, rest: Vec<Target>) -> Self {
        Eval {
            last,
            rest,
            ..self.clone()
        }
    }

    /// Choosing some cards or permanents, and what happens to them.
    fn pick(&self, how: &PickSome, then: &[Effect]) -> f32 {
        let n = match how.any_number || how.all {
            true => usize::MAX,
            false => self.number(&how.count).max(0) as usize,
        };
        let mut open = self.cards(&how.from);
        open.retain(|c| self.matches(c, &how.what));
        // Permanents are known to be there or not.
        if how.all && (!open.is_empty() || matches!(how.from, Sel::Each(_) | Sel::Except(..))) {
            let all = open.iter().map(|c| Target::Object(c.id)).collect();
            return self.picked(all, vec![]).run(then);
        }
        if open.is_empty() {
            // Cards that nobody knows yet.
            let good = |s: &Sel| matches!(s, Sel::Last | Sel::Picked | Sel::Rest);
            let worth = |e: &Effect| match e {
                Effect::ReturnToHand(s) if good(s) => 1.2 * CARD,
                Effect::PutOntoBattlefield { what, .. } | Effect::DiscardCards(what) if good(what) => 2.5,
                Effect::PutIntoGraveyard(s) if good(s) => 0.2,
                Effect::PutOnLibrary { what, .. } if good(what) => 0.0,
                e => self.effect(e),
            };
            return then.iter().map(worth).sum::<f32>() * n.clamp(1, 3) as f32;
        }
        let one = |c: &&CardView| self.picked(vec![Target::Object(c.id)], vec![]).effects(then);
        let mut each: Vec<f32> = open.iter().map(one).collect();
        each.sort_by(f32::total_cmp);
        if self.players(&how.who).contains(&self.you) {
            each.reverse();
        }
        let wanted = |v: &&f32| !(how.up_to || how.any_number) || **v > 0.0;
        each.iter().take(n).filter(wanted).sum()
    }

    fn life(&self, p: PlayerId, change: i32) -> f32 {
        let life = self.view.players[p.0 as usize].life;
        self.sign(p) * (life_value(life + change) - life_value(life))
    }

    /// The change in value if these permanents are lost to a share of their value.
    fn lose(&self, cards: &[&CardView], share: f32) -> f32 {
        let doomed = self.doomed();
        cards
            .iter()
            .filter(|c| c.zone == Zone::Battlefield)
            .map(|c| {
                if self.fights(c.id) {
                    let gone = Some(share);
                    self.note_boost(
                        c,
                        Boost {
                            gone,
                            ..Boost::default()
                        },
                    );
                    return 0.0;
                }
                let share = if doomed.contains(&c.id) { 0.1 } else { share };
                -self.sign(c.now.controller) * share * self.permanent(c)
            })
            .sum()
    }

    fn effect(&self, e: &Effect) -> f32 {
        let count = |v: &Value| self.number(v).max(0) as f32;
        match e {
            Effect::Damage {
                amount,
                to,
                from: Some(from),
                each: true,
                ..
            } => {
                let one = |c: &&CardView| self.number_for(amount, Target::Object(c.id)).max(0);
                let n = self.cards(from).iter().map(one).sum();
                self.select(to).into_iter().map(|t| self.hit(t, n)).sum()
            }
            Effect::Damage { amount, to, .. } => {
                let to = self.select(to).into_iter();
                to.map(|t| self.hit(t, self.number_for(amount, t).max(0))).sum()
            }
            Effect::DamageDivided(n) => {
                let to = self.targets.get(*n).cloned().unwrap_or_default();
                let shares = self.split(&to, self.divided.get(*n).copied().unwrap_or(0));
                to.iter().zip(shares).map(|(t, n)| self.hit(*t, n)).sum()
            }
            Effect::DamageShared { amount, among, .. } => {
                let to = self.select(among);
                let shares = self.split(&to, self.number(amount).max(0));
                to.iter().zip(shares).map(|(t, n)| self.hit(*t, n)).sum()
            }
            Effect::Destroy(s) => {
                let mut cards = self.cards(s);
                cards.retain(|c| !c.now.has(&Keyword::Indestructible));
                self.lose(&cards, 1.0)
            }
            Effect::PhaseOut(p) => {
                let gone = |c: &&CardView| self.sign(c.now.controller) * self.permanent(c);
                let share = if p.until_this_leaves { 0.9 } else { 0.3 };
                -share * self.cards(&p.what).iter().map(gone).sum::<f32>()
            }
            Effect::Exile(s) | Effect::ExileUntilLeaves(s) | Effect::ExileUntil { what: s, .. } => {
                let cards = self.cards(s);
                let graves = cards.iter().filter(|c| c.zone == Zone::Graveyard);
                self.lose(&cards, 1.05) - graves.map(|c| 0.3 * self.sign(c.owner)).sum::<f32>()
            }
            Effect::ReturnToHand(s) => {
                let cards = self.cards(s);
                let graves = cards.iter().filter(|c| c.zone == Zone::Graveyard);
                let back = graves.map(|c| self.sign(c.owner) * 0.7 * self.card(self.db.card(c.card)));
                self.lose(&cards, 0.5) + back.sum::<f32>()
            }
            Effect::PutIntoGraveyard(what) => self.lose(&self.cards(what), 1.0),
            Effect::PutIntoCommandZone(what) => self.lose(&self.cards(what), 0.5),
            Effect::Ante { .. } | Effect::ChangeOwner { .. } | Effect::PlaySubgame => 0.0,
            Effect::FlipCard { .. } => 0.0,
            Effect::PutOnLibrary { what, .. } => self.lose(&self.cards(what), 0.8),
            Effect::DigUntil { count: n, .. } => CARD * count(n),
            Effect::ShuffleIntoLibrary(what) => self.lose(&self.cards(what), 0.9),
            Effect::PutOntoBattlefield { what, .. } => self
                .cards(what)
                .iter()
                .filter(|c| c.zone != Zone::Battlefield)
                .map(|c| self.card(self.db.card(c.card)))
                .sum(),
            Effect::Tap(s) => {
                let cards = self.cards(s);
                cards
                    .iter()
                    .filter(|c| !c.tapped)
                    .map(|c| -self.sign(c.now.controller) * 0.3 * self.permanent(c))
                    .sum()
            }
            Effect::Untap(s) => {
                let cards = self.cards(s);
                for c in cards.iter().filter(|c| c.tapped) {
                    let untaps = true;
                    self.note_boost(
                        c,
                        Boost {
                            untaps,
                            ..Boost::default()
                        },
                    );
                }
                cards
                    .iter()
                    .filter(|c| c.tapped)
                    .map(|c| self.sign(c.now.controller) * 0.2 * self.permanent(c))
                    .sum()
            }
            Effect::StaysTapped(s) | Effect::StaysTappedFor { what: s, .. } | Effect::Exert(s) => {
                let cards = self.cards(s);
                cards
                    .iter()
                    .map(|c| -self.sign(c.now.controller) * 0.3 * self.permanent(c))
                    .sum()
            }
            Effect::KeepTapped { who, what, .. } => {
                let cards = self.cards(&Sel::Each(what.clone()));
                let whose = self.players(who);
                let theirs = cards.iter().filter(|c| whose.contains(&c.now.controller));
                theirs
                    .map(|c| -self.sign(c.now.controller) * 0.3 * self.permanent(c))
                    .sum()
            }
            Effect::Draw { who, count: n } => {
                let each = |p: PlayerId| {
                    let n = self.number_for(n, Target::Player(p)).max(0) as f32;
                    let library = self.view.players[p.0 as usize].library_size as f32;
                    self.sign(p) * if n >= library { -WIN } else { n * CARD }
                };
                self.players(who).into_iter().map(each).sum()
            }
            Effect::Discard { who, count: n, .. } => {
                let each = |p: PlayerId| {
                    let n = self.number_for(n, Target::Player(p)).max(0);
                    let hand = self.view.players[p.0 as usize].hand_size as f32;
                    -self.sign(p)
                        * match p == self.view.viewer {
                            true => self.least(n as usize),
                            false => (n as f32).min(hand) * 1.6,
                        }
                };
                self.players(who).into_iter().map(each).sum()
            }
            Effect::Mill { who, count: n } => self
                .players(who)
                .into_iter()
                .map(|p| -0.05 * self.sign(p) * self.number_for(n, Target::Player(p)) as f32)
                .sum(),
            Effect::GainLife { who, amount } => {
                let n = |p| self.number_for(amount, Target::Player(p)).max(0);
                self.players(who).into_iter().map(|p| self.life(p, n(p))).sum()
            }
            Effect::LoseLife { who, amount } => {
                let n = |p| self.number_for(amount, Target::Player(p)).max(0);
                self.players(who).into_iter().map(|p| self.life(p, -n(p))).sum()
            }
            Effect::AddMana { .. } => 0.0,
            Effect::RemoveCounters {
                from, kind, count: n, ..
            } => {
                let gone = |c: &&CardView| self.fewer_counters(c, kind.as_ref(), count(n));
                self.cards(from).iter().map(gone).sum()
            }
            Effect::RemoveAllCounters { from, kind } => {
                let gone = |c: &&CardView| self.fewer_counters(c, kind.as_ref(), f32::MAX);
                self.cards(from).iter().map(gone).sum()
            }
            Effect::ForEachKind { effects, .. } => self.effects(effects),
            Effect::PutCountersOf { of, on } => {
                let each: f32 = self.cards(of).iter().map(|c| self.all_counters(c)).sum();
                self.cards(on).iter().map(|c| self.sign(c.now.controller) * each).sum()
            }
            Effect::DistributeCounters { among, kind, count: n } => {
                let to = self.cards(among);
                let side = to.iter().map(|c| self.sign(c.now.controller)).fold(0.0, f32::max);
                count(n) * counter_worth(kind) * side
            }
            Effect::CountersDivided { targets, kind } => {
                let to = self.targets.get(*targets).cloned().unwrap_or_default();
                let all = self.divided.get(*targets).copied().unwrap_or(0) as f32;
                let side = |t: &Target| match t {
                    Target::Object(id) => self.view.card(*id).map_or(0.0, |c| self.sign(c.now.controller)),
                    Target::Player(_) => 0.0,
                };
                all * counter_worth(kind) * to.iter().map(side).sum::<f32>() / to.len().max(1) as f32
            }
            Effect::Counter(s) | Effect::CounterInto { what: s, .. } => self.counter(s, 1.0),
            Effect::CounterUnlessPays { what, .. } => self.counter(what, 0.5),
            Effect::CreateToken {
                token,
                count: n,
                who,
                except,
                attached,
                ..
            } => {
                let each = self.db.find(token).map_or(0.0, |t| {
                    let mut token = CardDef::clone(self.db.card(t));
                    // An X/X token.
                    if let [Modification::SetPt(Some(p), Some(t))] = &except[..] {
                        (token.power, token.toughness) = (Some(self.number(p)), Some(self.number(t)));
                    }
                    match attached {
                        Some(to) => self.wearing(&token, to),
                        None => self.card(&token),
                    }
                });
                let n = |p| self.number_for(n, Target::Player(p)).max(0) as f32;
                let all = self.players(who).into_iter().map(|p| self.sign(p) * n(p));
                all.sum::<f32>() * each
            }
            Effect::CreateTogether(all) => self.run(all),
            Effect::GiveControl { what, to, until } => {
                let share = if *until == Duration::EndOfTurn { 0.2 } else { 1.0 };
                let who = to.as_ref().map(|s| self.players(s));
                let each = self.cards(what).into_iter().map(|c| {
                    let new = who.as_ref().map_or(Some(c.owner), |all| all.first().copied());
                    let change = new.map_or(0.0, |p| self.sign(p) - self.sign(c.now.controller));
                    share * change * self.permanent(c)
                });
                each.sum()
            }
            Effect::CreateCopy { of, count: n, who, .. } => {
                let each: f32 = self.cards(of).iter().map(|c| self.permanent(c)).sum();
                let n = |p| self.number_for(n, Target::Player(p)).max(0) as f32;
                let all = self.players(who).into_iter().map(|p| self.sign(p) * n(p));
                all.sum::<f32>() * each
            }
            Effect::Later { effects, .. } => 0.7 * self.effects(effects),
            Effect::Does { .. } => 0.0,
            Effect::Action(a) => self.run(a.effects()),
            Effect::Repeat { times, effects } => count(times) * self.effects(effects),
            Effect::LoseMana(_) | Effect::Again | Effect::Note(_) | Effect::AddUp(_) => 0.0,
            Effect::ForEach {
                of, effects, as_them, ..
            } => {
                let about = |t: Target| Eval {
                    that: Some(t),
                    ..self.clone()
                };
                let each = self.select(of).into_iter();
                let worth = |t: Target| match t {
                    // What is good for somebody else is bad for you.
                    Target::Player(you) if *as_them && you != self.you => -Eval { you, ..about(t) }.effects(effects),
                    t => about(t).run(effects),
                };
                each.map(worth).sum()
            }
            Effect::PutCounters { on, kind, count: n } => {
                let each = counter_worth(kind);
                let cards = self.cards(on);
                cards
                    .iter()
                    .map(|c| {
                        let n = self.number_for(n, Target::Object(c.id)).max(0);
                        if kind == counters::MINUS_ONE && c.now.tough() - c.damage as i32 <= n {
                            self.lose(&[c], 1.0)
                        } else {
                            let more = match &**kind {
                                counters::PLUS_ONE => n,
                                counters::MINUS_ONE => -n,
                                _ => 0,
                            };
                            if more != 0 && c.now.is_creature() {
                                let (power, toughness) = (more, more);
                                self.note_boost(
                                    c,
                                    Boost {
                                        power,
                                        toughness,
                                        ..Boost::default()
                                    },
                                );
                            }
                            self.sign(c.now.controller) * each * n as f32
                        }
                    })
                    .sum()
            }
            Effect::MoveCounters { from, to, kind, .. } => {
                let kind = kind.as_deref().unwrap_or(counters::PLUS_ONE);
                let side = |s: &Sel| self.cards(s).first().map_or(0.0, |c| self.sign(c.now.controller));
                (side(to) - side(from)) * counter_worth(kind)
            }
            Effect::DoubleCounters { on, .. } => self
                .cards(on)
                .iter()
                .map(|c| self.sign(c.now.controller) * self.counters(c))
                .sum(),
            Effect::Proliferate => {
                let all = self.view.battlefield.iter().map(|c| Target::Object(c.id));
                let players = self.view.players.iter().map(|p| Target::Player(p.id));
                all.chain(players).map(|t| self.more_counters(t).max(0.0)).sum()
            }
            Effect::GetCounters { who, kind, count: n } => {
                let each = |p: PlayerId| {
                    self.sign(p) * player_counter_worth(kind) * self.number_for(n, Target::Player(p)) as f32
                };
                self.players(who).into_iter().map(each).sum()
            }
            Effect::LoseCounters { who, kind, .. } => {
                let there = |p: PlayerId| self.view.players[p.0 as usize].counters.keys().cloned().collect();
                let kinds = |p| kind.as_ref().map_or_else(|| there(p), |k| vec![k.clone()]);
                let worth = |p| kinds(p).iter().map(|k| player_counter_worth(k)).sum::<f32>();
                let each = |p: PlayerId| -self.sign(p) * worth(p);
                self.players(who).into_iter().map(each).sum()
            }
            Effect::FlipCoins { coins, .. } => {
                count(&coins.count) * 0.5 * (self.effects(&coins.win) + self.effects(&coins.lose))
            }
            Effect::RollDice { dice, .. } => {
                let sides = self.number(&dice.sides).clamp(1, 100);
                let plus = self.number(&dice.plus);
                let one = |natural: i32| -> f32 {
                    let n = (natural + plus).max(0);
                    let e = Eval {
                        rolled: n,
                        ..self.clone()
                    };
                    let hit = |r: &&RollResult| r.from as i32 <= n && r.to.is_none_or(|to| n <= to as i32);
                    dice.results.iter().filter(hit).map(|r| e.effects(&r.effects)).sum()
                };
                count(&dice.count) * (1..=sides).map(one).sum::<f32>() / sides as f32
            }
            Effect::ExtraDie(_) | Effect::RerollStored(_) => 0.3,
            Effect::SetCopiable(_) => 0.0,
            Effect::Modify { what, gives, until } => {
                self.cards(what).into_iter().map(|c| self.modify(c, gives, until)).sum()
            }
            Effect::DoubleX(s) => 2.0 * self.select(s).len().max(1) as f32,
            Effect::Reselect { .. } => 0.2,
            Effect::NoteCopy(_) => 0.0,
            Effect::MultiplyPt {
                what,
                power,
                toughness,
                times,
                until,
            } => {
                let more = self.number(times) - 1;
                let part = |on: bool, n: i32| Value::N(if on { n * more } else { 0 });
                let gives = |c: &CardView| {
                    vec![Modification::AddPt(
                        part(*power, c.now.pow()),
                        part(*toughness, c.now.tough()),
                    )]
                };
                self.cards(what)
                    .into_iter()
                    .map(|c| self.modify(c, &gives(c), until))
                    .sum()
            }
            Effect::Sacrifice { any_number: true, .. } => 0.0,
            Effect::Sacrifice {
                who, what, count: n, ..
            } => {
                let mut v = 0.0;
                for p in self.players(who) {
                    let mut e = self.clone();
                    e.you = p;
                    let mut worth: Vec<f32> = self
                        .view
                        .battlefield
                        .iter()
                        .filter(|c| c.now.controller == p && e.matches(c, what))
                        .map(|c| self.permanent(c))
                        .collect();
                    worth.sort_by(f32::total_cmp);
                    v -= self.sign(p) * worth.iter().take(count(n) as usize).sum::<f32>();
                }
                v
            }
            Effect::SacrificeObjects(s) | Effect::ControllerSacrifices(s) => self.lose(&self.cards(s), 1.0),
            // Another land for the hand is little once there are enough.
            Effect::Search {
                who,
                what,
                count: n,
                to,
                ..
            } if *to == Zone::Hand && self.players(who) == [self.you] && !mana::wants_land(self, what) => {
                0.6 * count(n)
            }
            // The best card of the library.
            Effect::Search {
                who,
                what,
                count: n,
                to: Zone::Hand,
                ..
            } if self.players(who) == [self.you] && !mana::is_land(what) => 1.6 * CARD * count(n),
            Effect::Search { who, count: n, .. } => {
                let each = self.players(who).into_iter().map(|p| self.sign(p));
                2.5 * count(n) * each.sum::<f32>() + if mana::at_once(self, e) { NOW } else { 0.0 }
            }
            Effect::Enter { tapped: true, .. } => -if mana::short(self) { NOW } else { 0.1 },
            Effect::Scry(n) => 0.4 * count(n),
            Effect::TheyScry { who, count: n, .. } => {
                let players = self.select(who).into_iter().filter_map(Target::player);
                players.map(|p| if p == self.you { 0.4 } else { -0.4 }).sum::<f32>() * count(n)
            }
            Effect::Surveil(n) => 0.5 * count(n),
            // Good on what attacks us, unless it blocked it anyway.
            Effect::BecomeBlocked(s) => {
                let hit = self
                    .cards(s)
                    .into_iter()
                    .filter(|c| self.view.combat.iter().any(|a| a.attacker == c.id && !a.blocked));
                hit.map(|c| c.now.pow().max(0) as f32 * if c.now.controller == self.you { -0.6 } else { 0.6 })
                    .sum()
            }
            Effect::Fight(a, b) => {
                let (a, b) = (self.cards(a), self.cards(b));
                let (Some(a), Some(b)) = (a.first(), b.first()) else {
                    return 0.0;
                };
                self.damage(b, a.now.pow().max(0)) + self.damage(a, b.now.pow().max(0))
            }
            Effect::FightEach { each, different } => {
                let (a, b) = (self.cards(each), self.cards(different));
                a.iter()
                    .zip(&b)
                    .map(|(a, b)| self.damage(b, a.now.pow().max(0)) + self.damage(a, b.now.pow().max(0)))
                    .sum()
            }
            Effect::Encode { .. } | Effect::Pair { .. } => 1.0,
            Effect::Unattach(s) => {
                let host = |c: &CardView| c.attached_to.and_then(|o| self.view.card(o));
                let loses = |c: &&CardView| host(c).map_or(0.0, |h| self.sign(h.now.controller));
                -self.cards(s).iter().map(loses).sum::<f32>()
            }
            Effect::Attach { what, to } => {
                let (what, to) = (self.cards(what), self.cards(to));
                let (Some(a), Some(host)) = (what.first(), to.first()) else {
                    return 0.0;
                };
                let bonus = self.host_bonus(self.db.card(a.card));
                let old = a
                    .attached_to
                    .and_then(|o| self.view.card(o))
                    .map_or(0.0, |c| self.sign(c.now.controller) * self.as_host(c));
                bonus * (self.sign(host.now.controller) * self.as_host(host) - old)
            }
            Effect::May {
                who,
                effects,
                otherwise,
                ..
            } => {
                let each = self.players(who).into_iter().map(|p| {
                    let (yes, no) = (self.effects(effects), self.effects(otherwise));
                    if p == self.you {
                        yes.max(no)
                    } else {
                        yes.min(no)
                    }
                });
                each.sum()
            }
            Effect::Pay {
                who,
                cost,
                then,
                otherwise,
                ..
            } => {
                let each = self.players(who).into_iter().map(|p| {
                    let mut e = self.clone();
                    e.you = p;
                    let price = self.sign(p) * e.costs(cost);
                    let (yes, no) = (self.effects(then) + price, self.effects(otherwise));
                    if p == self.you {
                        yes.max(no)
                    } else {
                        yes.min(no)
                    }
                });
                each.sum()
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => self.run(if self.condition(condition) { then } else { otherwise }),
            Effect::LoseGame(s) => self.players(s).into_iter().map(|p| -WIN * self.sign(p)).sum(),
            Effect::WinGame => WIN,
            Effect::DrawGame => 0.0,
            Effect::Regenerate(s) => {
                let mut all = self.cards(s);
                all.retain(|c| !c.now.restricted(Restriction::CantBeRegenerated));
                for c in all {
                    self.note_boost(
                        c,
                        Boost {
                            regenerates: true,
                            ..Boost::default()
                        },
                    );
                }
                0.0
            }
            Effect::Cast { what, free, .. } | Effect::MayPlay { what, free, .. } => match what {
                Sel::TopCards { count: n, .. } => count(n) * if *free { 1.5 * CARD } else { 0.8 * CARD },
                _ => 1.5,
            },
            Effect::CopyCards { .. } | Effect::CopyNamed(_) => 0.0,
            Effect::Prepare(_) => 2.0,
            Effect::ChangeDoor { how, .. } => match how {
                DoorChange::Lock => 0.0,
                DoorChange::Unlock | DoorChange::Either => 2.5,
            },
            Effect::Unprepare(_) => 0.5,
            Effect::CopySpell { who, count: n, .. } => {
                let each = self.players(who).into_iter().map(|p| self.sign(p));
                2.5 * count(n) * each.sum::<f32>()
            }
            Effect::NewTargets(_) | Effect::ChangeTargets { .. } => 0.5,
            Effect::ExchangeControl(_) => 1.0,
            Effect::ChangeText { .. } | Effect::ExchangeText { .. } | Effect::ExchangePower { .. } => 0.5,
            Effect::ExileAfter(_) | Effect::ResumeSpell(_) => 0.0,
            // Most of them never come back in time.
            Effect::ExileSpell { what, .. } => 0.8 * self.effect(&Effect::Counter(what.clone())),
            // Its targets are not known yet, so nothing can be worked out.
            Effect::WhenYouDo(_) => 1.5,
            Effect::Poison { who, count: n } => {
                let bad = |p: PlayerId| {
                    let left = 10.0 - self.view.players[p.0 as usize].poison as f32;
                    -self.sign(p) * if count(n) >= left { WIN } else { count(n) * 10.0 / left }
                };
                self.players(who).into_iter().map(bad).sum()
            }
            Effect::PreventAllCombatDamage => {
                let harmless = |c: &CardView| {
                    let harmless = true;
                    self.note_boost(
                        c,
                        Boost {
                            harmless,
                            ..Boost::default()
                        },
                    );
                };
                let all = self.view.battlefield.iter().filter(|c| c.now.is_creature());
                all.for_each(harmless);
                0.0
            }
            Effect::ChangeDamage {
                how,
                next: false,
                amount: None,
                ..
            } if self.spares_us(how) => {
                let theirs = self
                    .view
                    .battlefield
                    .iter()
                    .filter(|c| c.now.is_creature() && c.now.controller != self.you);
                for c in theirs {
                    let harmless = true;
                    self.note_boost(
                        c,
                        Boost {
                            harmless,
                            ..Boost::default()
                        },
                    );
                }
                0.0
            }
            Effect::PreventDamage { .. } | Effect::PreventDivided(_) | Effect::ChangeDamage { .. } => 0.3,
            Effect::ExtraTurn(s) => self.players(s).into_iter().map(|p| 6.0 * self.sign(p)).sum(),
            Effect::ExtraTurnWith { who, begins } => {
                // "At the beginning of that turn's end step, you lose the game."
                let loses = |e: &Effect| matches!(e, Effect::Later { effects, .. } if effects.iter().any(|e| matches!(e, Effect::LoseGame(_))));
                let worth = if begins.iter().any(loses) { -WIN / 4.0 } else { 5.0 };
                self.players(who).into_iter().map(|p| worth * self.sign(p)).sum()
            }
            Effect::BlocksNow { .. } => 0.2,
            Effect::JoinAttack { .. } => 1.0,
            Effect::RemoveFromCombat(s) | Effect::StopBlocking(s) => {
                let out = |c: &CardView| match (self.matches(c, &Filter::Attacking), self.sign(c.now.controller) > 0.0)
                {
                    (true, false) => 0.5 * c.now.power.unwrap_or(0) as f32,
                    (true, true) => -0.3,
                    _ => 0.0,
                };
                self.cards(s).into_iter().map(out).sum()
            }
            Effect::ControlPlayer { who, .. } => self.players(who).into_iter().map(|p| -7.0 * self.sign(p)).sum(),
            Effect::SkipTurn(s) => self.players(s).into_iter().map(|p| -6.0 * self.sign(p)).sum(),
            Effect::ReverseTurnOrder => 0.0,
            Effect::AsYouUntap(effects) => 0.5 * self.effects(effects),
            Effect::SkipStep { who, .. } => self.players(who).into_iter().map(|p| -1.5 * self.sign(p)).sum(),
            Effect::End(Ending::PaidEffect) => 0.0,
            // It keeps the others from doing more, and us as well.
            Effect::End(_) => match self.view.active == self.you {
                true => -1.0,
                false => 1.5,
            },
            Effect::RulesFor { who, rules, .. } => {
                let worth: f32 = rules.iter().map(player_rule).sum();
                self.players(who).into_iter().map(|p| worth * self.sign(p)).sum()
            }
            Effect::SetLife { who, to } => {
                let to = self.number(to);
                let change = |p: PlayerId| self.life(p, to - self.view.players[p.0 as usize].life);
                self.players(who).into_iter().map(change).sum()
            }
            Effect::ExchangeLife(a, b) => {
                let one = |s: &Sel| self.players(s).first().copied();
                let (Some(a), Some(b)) = (one(a), one(b)) else {
                    return 0.0;
                };
                let life = |p: PlayerId| self.view.players[p.0 as usize].life;
                self.life(a, life(b) - life(a)) + self.life(b, life(a) - life(b))
            }
            Effect::ExchangeLifeWith { who, what, toughness } => {
                let life = |p: PlayerId| self.view.players[p.0 as usize].life;
                let (Some(p), Some(o)) = (self.players(who).first().copied(), self.cards(what).first().copied()) else {
                    return 0.0;
                };
                let now = if *toughness { o.now.tough() } else { o.now.pow() };
                let more = (life(p) - now) as f32;
                self.life(p, now - life(p)) + 0.5 * more * self.sign(o.now.controller)
            }
            // An upkeep is worth something only with cards that care about it.
            Effect::ExtraSteps { .. } => 0.2,
            Effect::ExtraCombat { .. } => 3.0,
            Effect::ExtraPhases(phases) => {
                let mine = self.view.battlefield.iter().filter(|c| c.now.controller == self.you);
                let power: i32 = mine
                    .map(|c| if c.now.is_creature() { c.now.pow().max(0) } else { 0 })
                    .sum();
                phases.iter().filter(|p| **p == Phase::Combat).count() as f32 * 0.5 * power as f32
            }
            Effect::GainTitle { who, title } => {
                let worth = match title {
                    Title::Monarch => 6.0,
                    Title::Initiative => 5.0,
                    Title::CitysBlessing | Title::EnduringStory => 2.0,
                };
                let has = |p: PlayerId| self.view.players[p.0 as usize].status.titles.contains(title);
                let players = self.players(who).into_iter().filter(|p| !has(*p));
                players.map(|p| worth * self.sign(p)).sum()
            }
            Effect::Venture { who, .. } => self.players(who).into_iter().map(|p| 2.5 * self.sign(p)).sum(),
            Effect::TheRingTempts(s) => self.players(s).into_iter().map(|p| 2.0 * self.sign(p)).sum(),
            Effect::SpeedUp(s) => self.players(s).into_iter().map(|p| self.sign(p)).sum(),
            Effect::SlowDown(s) => self.players(s).into_iter().map(|p| -self.sign(p)).sum(),
            Effect::OpenAttraction { who, count } => {
                let each = 1.5 * self.number(count) as f32;
                self.players(who).into_iter().map(|p| self.sign(p) * each).sum()
            }
            Effect::NoteObjects(_) | Effect::ExiledWith { .. } => 0.0,
            Effect::PutSticker(e) => 0.8 * self.number(&e.up_to) as f32,
            Effect::SetTime(_) => 0.0,
            Effect::Emblem { who, .. } => self.players(who).into_iter().map(|p| 4.0 * self.sign(p)).sum(),
            Effect::Pick(how) => self.pick(how, &[]),
            Effect::LookAt(_) | Effect::Reveal(_) => 0.2,
            Effect::ChoosePile { .. } | Effect::Piles(_) => 0.0,
            Effect::DiscardCards(s) => {
                let cards = self.cards(s).into_iter().filter(|c| c.zone == Zone::Hand);
                cards
                    .map(|c| -self.sign(c.owner) * self.card(self.db.card(c.card)))
                    .sum()
            }
            // Anything this bot has not heard of is probably meant to help.
            _ => 1.0,
        }
    }

    /// The value of costs other than mana, usually negative.
    /// One more counter of each kind on this permanent.
    fn counters(&self, c: &CardView) -> f32 {
        c.counters.keys().map(|k| counter_worth(k)).sum()
    }

    /// What all of its counters are worth to its controller.
    fn all_counters(&self, c: &CardView) -> f32 {
        c.counters.iter().map(|(k, n)| counter_worth(k) * *n as f32).sum()
    }

    /// What it is worth to take so many counters away.
    fn fewer_counters(&self, c: &CardView, kind: Option<&String>, most: f32) -> f32 {
        let all = c.counters.iter().filter(|(k, _)| kind.is_none_or(|kind| kind == *k));
        let gone = all.map(|(k, n)| counter_worth(k) * (*n as f32).min(most));
        -self.sign(c.now.controller) * gone.sum::<f32>()
    }

    /// What it is worth to pick these counters of `from`, to move or remove them.
    pub fn pick_counters(&self, from: ObjectId, to: Option<ObjectId>, c: &Choice) -> f32 {
        let side = |id: ObjectId| self.view.card(id).map_or(0.0, |c| self.sign(c.now.controller));
        let gain = to.map_or(0.0, side) - side(from);
        match c {
            Choice::Word(k) => gain * counter_worth(k),
            Choice::Number(n) => {
                let kinds = self.view.card(from).into_iter().flat_map(|c| c.counters.keys());
                gain * *n as f32 * kinds.map(|k| counter_worth(k)).next().unwrap_or(0.0)
            }
            _ => 0.0,
        }
    }

    /// What proliferating something is worth.
    pub fn more_counters(&self, t: Target) -> f32 {
        match t {
            Target::Object(id) => {
                let c = self.view.battlefield.iter().find(|c| c.id == id);
                c.map_or(0.0, |c| self.sign(c.now.controller) * self.counters(c))
            }
            Target::Player(p) => {
                let kinds = self.view.players[p.0 as usize].counters.keys();
                self.sign(p) * kinds.map(|k| player_counter_worth(k)).sum::<f32>()
            }
        }
    }

    pub fn costs(&self, c: &Costs) -> f32 {
        self.extra_costs(&c.0) - 0.4 * c.mana().mana_value() as f32
    }

    pub fn extra_costs(&self, costs: &[Cost]) -> f32 {
        let count = |v: &Value| self.number(v).max(0) as f32;
        let one = |c: &Cost| match c {
            Cost::Mana(_) | Cost::Tap | Cost::Untap | Cost::Reveal { .. } | Cost::RevealThis => 0.0,
            Cost::RevealHand => -0.3,
            Cost::UntapOthers { .. } | Cost::Behold { exile: false, .. } => 0.0,
            Cost::Behold { count: n, .. } => -CARD * count(n),
            Cost::ThisToBottom => -0.1,
            Cost::Put { from, count: n, .. } => match from {
                Zone::Hand => -0.6 * CARD * count(n),
                Zone::Battlefield => -CARD * count(n),
                _ => -0.1 * count(n),
            },
            Cost::Named(_)
            | Cost::Waterbend(_)
            | Cost::NonzeroX
            | Cost::XAtMost(_)
            | Cost::ManaXTimes(_)
            | Cost::Generic(_)
            | Cost::XOf(_)
            | Cost::OnlyChosenColor
            | Cost::LessForIt(_)
            | Cost::DifferentNames
            | Cost::SameOwner
            | Cost::LessItsCost
            | Cost::PlusItsCost
            | Cost::XIsOneOf { .. }
            | Cost::Sharing(_)
            | Cost::ToDo { .. }
            | Cost::ItsMana { .. } => 0.0,
            Cost::PromiseOpponent => 0.0,
            Cost::Do(effects) => self.effects(effects),
            Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis => match self.source {
                Some(c) if c.zone == Zone::Battlefield => -self.permanent(c),
                _ => 0.0,
            },
            Cost::Sacrifice { what, count, .. } => self.effect(&Effect::Sacrifice {
                who: Sel::You,
                what: what.clone(),
                count: count.clone(),
                any_number: false,
                among: None,
            }),
            Cost::DiscardThis => -CARD,
            Cost::Discard { count: n, .. } if self.you == self.view.viewer => -self.least(count(n) as usize),
            Cost::Discard { count: n, .. } => -1.6 * count(n),
            Cost::DiscardHand => -1.6 * self.view.players[self.you.0 as usize].hand_size as f32,
            Cost::Exile {
                mana_value: Some(_), ..
            }
            | Cost::Exile { until: Some(_), .. } => -0.4,
            Cost::Exile { from, count: n, .. } => match from {
                Zone::Hand => -CARD * count(n),
                _ => -0.1 * count(n),
            },
            Cost::Unattach { count: n, .. } => -0.5 * count(n),
            Cost::Return { count: n, .. } => -count(n),
            Cost::TapOthers { power: Some(n), .. } => -0.3 * count(n),
            Cost::TapOthers { count: n, .. } => -0.4 * count(n),
            Cost::Mill(n) | Cost::ExileTop(n) => -0.05 * count(n),
            Cost::PayLife(n) => self.life(self.you, -self.number(n)),
            Cost::RemoveCounters { count: n, .. } => -0.5 * count(n),
            Cost::AddCounters { count: n, .. } => -0.5 * count(n),
            Cost::ExertThis => -1.0,
            Cost::PayCounters { kind, count: n } => -player_counter_worth(kind).abs() * count(n),
            Cost::Loyalty(n) => 0.4 * *n as f32,
            Cost::LoyaltyMinusX => -0.4 * self.x as f32,
            Cost::OneOf(all) => all.iter().map(|c| self.costs(c)).fold(f32::MIN, f32::max),
        };
        costs.iter().map(one).sum()
    }

    fn counter(&self, s: &Sel, share: f32) -> f32 {
        let hit = self.select(s).into_iter().filter_map(|t| t.object());
        hit.filter_map(|o| self.view.stack.iter().find(|i| i.id == o))
            .map(|i| -self.sign(i.controller) * share * self.stack_item(i))
            .sum()
    }

    fn hit(&self, t: Target, n: i32) -> f32 {
        match t {
            Target::Player(p) => {
                let left = self.view.players[p.0 as usize].life - n;
                let share = if self.patient && p != self.you {
                    in_time(left)
                } else {
                    1.0
                };
                share * self.life(p, -n)
            }
            Target::Object(o) => self.view.card(o).map_or(0.0, |c| self.damage(c, n)),
        }
    }

    fn damage(&self, c: &CardView, n: i32) -> f32 {
        let side = -self.sign(c.now.controller);
        if c.now.is(CardType::Battle) {
            // Who controls a Siege gets its other side for it.
            let defense = c.counters.get(counters::DEFENSE).copied().unwrap_or(1).max(1);
            return -side * 3.0 * (n as f32 / defense as f32).min(1.0);
        }
        if c.now.is(CardType::Planeswalker) {
            let loyalty = c.counters.get(counters::LOYALTY).copied().unwrap_or(1).max(1);
            return side * self.permanent(c) * (n as f32 / loyalty as f32).min(1.0);
        }
        if !c.now.is_creature() || c.now.has(&Keyword::Indestructible) {
            return 0.0;
        }
        if n > 0 && n >= c.now.tough() - c.damage as i32 {
            return self.lose(&[c], 1.0);
        }
        // It may be enough together with what it fights.
        if n > 0 && self.fights(c.id) {
            self.note_boost(
                c,
                Boost {
                    toughness: -n,
                    ..Boost::default()
                },
            );
        }
        0.0
    }

    /// Whether this is in a fight that concerns `you`, and everybody knows who blocks whom.
    fn fights(&self, id: ObjectId) -> bool {
        if self.threat.is_some() || self.notes.is_none() {
            return false;
        }
        let lanes = self.lanes(true, &[]).map_or(vec![], |l| l.0);
        lanes
            .iter()
            .any(|(a, with)| a.id == id || with.iter().any(|b| b.id == id))
    }

    /// The combat that is going on, once blockers are known. Without the attacks
    /// that are of no concern to `you`, if `own`. What is gone in `boosts` isn't there.
    fn lanes(&self, own: bool, boosts: &[(ObjectId, Boost)]) -> Option<(Lanes, Lives)> {
        if !matches!(self.view.step, Step::DeclareBlockers | Step::FirstStrikeDamage) {
            return None;
        }
        let fighter = |o: ObjectId| {
            let b = boosts.iter().find(|b| b.0 == o).map(|b| &b.1);
            let c = self.view.card(o).filter(|_| b.is_none_or(|b| b.gone.is_none()));
            c.map(|c| Fighter::new(self, c, b))
        };
        let attacked = |a: &AttackView| match a.defender {
            Target::Player(p) => Some(p),
            Target::Object(o) => self.view.card(o).map(|c| c.protector.unwrap_or(c.now.controller)),
        };
        let mine = self.view.active == self.you;
        let concerns = |a: &&AttackView| !own || mine || attacked(a) == Some(self.you);
        let defender = self.view.combat.iter().filter(concerns).find_map(attacked)?;
        let life = |p: PlayerId| self.view.players[p.0 as usize].life;
        let lanes = self.view.combat.iter().filter(concerns).filter_map(|a| {
            let blockers: Vec<Fighter> = a.blockers.iter().filter_map(|b| fighter(*b)).collect();
            // Blocked, but every blocker is gone: nothing happens.
            (!a.blocked || !blockers.is_empty())
                .then(|| fighter(a.attacker).map(|f| (f, blockers)))
                .flatten()
        });
        Some((
            lanes.collect(),
            Lives {
                attacker: life(self.view.active),
                defender: life(defender),
            },
        ))
    }

    /// Creatures that die in the current combat anyway.
    fn doomed(&self) -> Vec<ObjectId> {
        self.lanes(false, &[])
            .map_or(vec![], |(l, lives)| outcome(&l, lives).dead)
    }

    /// What is worth now that all of this happens to creatures, until the end of this turn.
    fn boosted(&self, all: &[(ObjectId, Boost)]) -> f32 {
        let of = |id: &ObjectId| self.view.battlefield.iter().find(|c| c.id == *id);
        let all_cards = || all.iter().filter_map(|(id, b)| Some((of(id)?, b)));
        if all.is_empty() {
            return 0.0;
        }
        if let Some(t) = &self.threat {
            return all_cards().map(|(c, b)| self.rescue(t, c, b)).sum();
        }
        if !matches!(self.view.step, Step::DeclareBlockers | Step::FirstStrikeDamage) {
            return self.before_combat(all);
        }
        // Nothing, in a fight of two others.
        let Some((now, lives)) = self.lanes(true, &[]) else {
            return 0.0;
        };
        let Some((with, _)) = self.lanes(true, all) else {
            return 0.0;
        };
        let (now, with) = (outcome(&now, lives), outcome(&with, lives));
        let mine = self.view.active == self.you;
        let gone = || all_cards().filter_map(|(c, b)| Some((c, b.gone?)));
        let lost: f32 = gone()
            .map(|(c, share)| self.sign(c.now.controller) * share * self.permanent(c))
            .sum();
        let gain = if mine { 1.0 } else { -1.0 } * (with.score - now.score);
        let same = with.dead == now.dead && gone().next().is_none();
        match same {
            true if mine && self.patient => in_time(with.left) * gain,
            // Nobody has to be spared the first few blows.
            true if !mine => in_time(now.left) * gain,
            _ => gain - lost,
        }
    }

    /// What this changes about the attack of this turn.
    fn before_combat(&self, all: &[(ObjectId, Boost)]) -> f32 {
        if !self.can_still_attack() {
            return 0.0;
        }
        let Some(without) = self.attack.as_ref().filter(|_| self.creatures_around() <= 40) else {
            return all.iter().map(|(id, b)| self.likely(*id, b)).sum();
        };
        let mut then = self.view.clone();
        then.battlefield.retain_mut(|c| match all.iter().find(|b| b.0 == c.id) {
            Some((_, b)) => {
                b.show(c, self.you);
                b.gone.is_none()
            }
            None => true,
        });
        let mut now = Eval::new(&then, self.db, self.you);
        now.shielded.clone_from(&self.shielded);
        now.borrowed.clone_from(&self.borrowed);
        let joins = all.iter().filter(|b| b.1.joins).map(|b| b.0);
        now.borrowed.extend(joins);
        let without = without.get_or_init(|| prospects(self, self, None));
        prospects(self, &now, Some(without)).gain - without.gain
    }

    fn creatures_around(&self) -> usize {
        self.view.battlefield.iter().filter(|c| c.now.is_creature()).count()
    }

    /// The same by a rule of thumb: a boost is for a likely attacker.
    fn likely(&self, id: ObjectId, b: &Boost) -> f32 {
        let c = self.view.battlefield.iter().find(|c| c.id == id);
        let attacks = |c: &&CardView| !c.tapped && !(c.sick && !c.now.has(&Keyword::Haste));
        match c.filter(attacks) {
            Some(c) if c.now.controller == self.you => 0.4 * (b.power as f32 + b.keywords.len() as f32),
            Some(c) if b.joins => 0.4 * self.permanent(c),
            _ => 0.0,
        }
    }

    /// Adds the creatures of `you` that these effects give a shield, and those
    /// that they only borrow.
    pub fn note(&self, effects: &[Effect], shielded: &mut Vec<ObjectId>, borrowed: &mut Vec<ObjectId>) {
        for e in effects {
            let (what, to) = match e {
                Effect::Regenerate(s) => (s, &mut *shielded),
                Effect::Modify {
                    what,
                    gives,
                    until: Duration::EndOfTurn,
                } if gives.contains(&Modification::GainControl) => (what, &mut *borrowed),
                _ => continue,
            };
            to.extend(self.cards(what).iter().map(|c| c.id));
        }
    }

    /// Whether this prevents all damage that is dealt to `you` and what you control.
    fn spares_us(&self, how: &DamageChange) -> bool {
        let to = match &how.to {
            DamageOn::These(r) => r.players == Some(Sel::You) && r.permanents.is_some(),
            _ => false,
        };
        to && how.from == Filter::Any && how.prevent == Some(Value::ThatMuch)
    }

    fn can_still_attack(&self) -> bool {
        self.view.active == self.you && self.view.step == Step::PrecombatMain
    }

    /// What it is worth to make a creature of a vehicle or a land now: only an
    /// attack this turn counts.
    fn animated(&self, c: &CardView, gives: &[Modification]) -> f32 {
        let set = gives.iter().find_map(|m| match m {
            Modification::SetPt(Some(p), _) => Some(self.number(p)),
            _ => None,
        });
        if c.sick || c.tapped || !self.can_still_attack() {
            return 0.0;
        }
        0.5 * set.unwrap_or(c.now.pow()).max(0) as f32
    }

    fn modify(&self, c: &CardView, gives: &[Modification], until: &Duration) -> f32 {
        let side = self.sign(c.now.controller);
        if !c.now.is_creature() && gives.contains(&Modification::AddType(CardType::Creature)) {
            return side * self.animated(c, gives);
        }
        let mut b = Boost::default();
        let mut steal = false;
        for m in gives {
            match m {
                Modification::AddPt(p, t) => {
                    b.power += self.number(p);
                    b.toughness += self.number(t);
                }
                Modification::AddKeyword(k) => {
                    b.hides |= match k {
                        Keyword::Hexproof | Keyword::Shroud => true,
                        Keyword::Protection(q) | Keyword::HexproofFrom(q) => matches!(&**q, Filter::Chosen(_)),
                        _ => false,
                    };
                    b.keywords.push(k.clone());
                }
                Modification::CantBeTargetOf(_) => b.hides = true,
                Modification::GainControl => steal = true,
                Modification::AddAbility(a) => b.returns |= comes_back(a),
                Modification::Rule(r) => b.rules.push(*r),
                _ => {}
            }
        }
        if steal && *until != Duration::EndOfTurn {
            return if side < 0.0 { 2.0 * self.permanent(c) } else { 0.0 };
        }
        b.joins = steal && side < 0.0;
        if c.now.is_creature() && b.toughness < 0 && c.now.tough() - c.damage as i32 + b.toughness <= 0 {
            return self.lose(&[c], 1.0);
        }
        if *until != Duration::EndOfTurn {
            return side * self.gives(gives);
        }
        self.note_boost(c, b);
        0.0
    }
}

/// Whether this ability returns a creature that dies.
fn comes_back(a: &Ability) -> bool {
    let back = |e: &Effect| matches!(e, Effect::PutOntoBattlefield { what, .. } | Effect::ReturnToHand(what) if matches!(what, Sel::This | Sel::That));
    matches!(a, Ability::Triggered(t) if matches!(t.when, Trigger::Dies(Filter::This)) && t.body.effects.iter().any(back))
}

pub fn mana_value(d: &CardDef) -> u32 {
    d.cost.as_ref().map_or(0, |c| c.mana_value())
}

fn colors(d: &CardDef) -> Vec<Color> {
    match &d.colors {
        Some(c) => c.clone(),
        None => d.cost.iter().flat_map(|c| c.colors()).collect(),
    }
}

/// How many of its abilities only come from keywords.
fn keyword_abilities(k: &[Keyword]) -> usize {
    let of = |k: &Keyword| match k {
        Keyword::Prowess | Keyword::Ward(_) | Keyword::Equip(_) | Keyword::Cycling(_) => 1,
        Keyword::Named(k) => k.abilities().len(),
        _ => 0,
    };
    k.iter().map(of).sum()
}
