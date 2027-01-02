//! How good a card is in a draft: as somebody has measured it, or worked out from what it
//! does. Nothing here knows a card by name.

use crate::build::basic_land;
use rules_bots::RuleBot;
use rules_core::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

/// A card as somebody who drafts sees it.
#[derive(Clone, Debug)]
pub struct Rated {
    /// About 1 for a usual card, and 10 for the best ones.
    pub rating: f32,
    pub kind: Kind,
    pub mana_value: u32,
    /// The coloured symbols of its cost. Those that life can pay for are left out.
    pub pips: Vec<Pip>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Creature,
    Spell,
    BasicLand,
    /// A land, and the colours that it has to do with.
    Land(Vec<Color>),
    /// A conspiracy, which does what it does from the sideboard.
    Conspiracy,
}

impl Rated {
    /// Whether a deck of these colours can cast it.
    pub fn fits(&self, colors: &[Color]) -> bool {
        match &self.kind {
            Kind::BasicLand | Kind::Conspiracy => false,
            Kind::Land(gives) => gives.len() > 1 && gives.iter().all(|c| colors.contains(c)),
            _ => self.pips.iter().all(|p| p.any_of(colors)),
        }
    }
}

/// For cards that do nothing on that board, such as an answer to something else.
const USUAL: f32 = 4.0;

/// The rating for what casting a card does, in the points that bots count in. The numbers fit
/// the measured ratings of Foundations and Bloomburrow best, and then Magic 2010 as well.
/// How much mana a card costs made no difference beyond that.
fn rating(points: f32, kind: &Kind) -> f32 {
    let creature = if *kind == Kind::Creature { 1.0 } else { 0.0 };
    0.75 * points - 4.2 + creature
}

/// Rates cards on an ordinary board, made of creatures of the same draft. It remembers what
/// it has worked out, so the bots of a draft share one.
pub struct Judge {
    db: Arc<CardDb>,
    /// The creatures on both sides.
    board: [Vec<String>; 2],
    /// What somebody has measured already.
    measured: BTreeMap<String, f32>,
    known: Mutex<HashMap<String, Arc<Rated>>>,
}

/// The sizes of the creatures on the board, the own ones first.
const SIZES: [&[(i32, i32)]; 2] = [&[(2, 2), (3, 3)], &[(2, 2), (3, 3), (4, 4)]];

impl Judge {
    /// For a draft with these cards.
    pub fn new<'a>(db: Arc<CardDb>, cards: impl IntoIterator<Item = &'a str>) -> Self {
        let mut plain: BTreeMap<&str, (i32, i32, usize)> = BTreeMap::new();
        for name in cards {
            let Some(def) = db.find(name).and_then(|id| db.read(id).ok()) else {
                continue;
            };
            if let (true, Some(p), Some(t)) = (def.is(CardType::Creature), def.power, def.toughness) {
                plain.insert(name, (p, t, def.keywords.len() + def.abilities.len()));
            }
        }
        let like = |(p, t): &(i32, i32)| {
            let far = |c: &(i32, i32, usize)| ((c.0 - p).unsigned_abs() + (c.1 - t).unsigned_abs()) as usize + c.2;
            let best = plain.iter().min_by_key(|(name, c)| (far(c), **name))?;
            Some(best.0.to_string())
        };
        let board = SIZES.map(|side| side.iter().filter_map(like).collect());
        Judge {
            db,
            board,
            measured: BTreeMap::new(),
            known: Mutex::default(),
        }
    }

    /// Takes these ratings as they are, such as those of a [`CardSet`](crate::CardSet), and
    /// works out only the others.
    pub fn knowing(mut self, ratings: &BTreeMap<String, f32>) -> Self {
        self.measured.extend(ratings.iter().map(|(name, r)| (name.clone(), *r)));
        self.known = Mutex::default();
        self
    }

    pub fn db(&self) -> &Arc<CardDb> {
        &self.db
    }

    /// About 1 for a usual card. Below -4 a deck is better off without it.
    pub fn rating(&self, name: &str) -> f32 {
        self.rate(name).rating
    }

    pub(crate) fn rate(&self, name: &str) -> Arc<Rated> {
        let known = |j: &Judge| j.known.lock().ok()?.get(name).cloned();
        if let Some(r) = known(self) {
            return r;
        }
        let new = Arc::new(self.work_out(name));
        if let Ok(mut all) = self.known.lock() {
            all.insert(name.into(), new.clone());
        }
        new
    }

    fn work_out(&self, name: &str) -> Rated {
        let def = self.db.find(name).and_then(|id| self.db.read(id).ok().cloned());
        let def = def.unwrap_or_default();
        let cost = def.cost.clone().unwrap_or_default();
        let colored = |p: &Pip| p.any_of(&Color::ALL) && !p.takes_life() && !matches!(p, Pip::TwoOr(_));
        let pips: Vec<Pip> = cost.pips.iter().copied().filter(colored).collect();
        let kind = match &def {
            d if d.is(CardType::Land) && d.supertypes.contains(&Supertype::Basic) => Kind::BasicLand,
            d if d.is(CardType::Land) => Kind::Land(d.color_identity().into_iter().collect()),
            d if d.is(CardType::Conspiracy) => Kind::Conspiracy,
            d if d.is(CardType::Creature) => Kind::Creature,
            _ => Kind::Spell,
        };
        let mana_value = cost.mana_value();
        let rating = match kind {
            Kind::BasicLand | Kind::Land(_) | Kind::Conspiracy => 0.0,
            _ => {
                let points = || self.points(name, &pips, mana_value).unwrap_or(USUAL);
                let worked_out = || rating(points(), &kind);
                self.measured.get(name).copied().unwrap_or_else(worked_out)
            }
        };
        Rated {
            rating,
            kind,
            mana_value,
            pips,
        }
    }

    /// What casting it does in the middle of a game, with a little more mana than it costs.
    fn points(&self, name: &str, pips: &[Pip], mana_value: u32) -> Option<f32> {
        let color = |p: &Pip| Color::ALL.into_iter().find(|c| p.any_of(&[*c]));
        let needed = pips.iter().filter_map(color).map(basic_land);
        let needed: Vec<&str> = needed.collect();
        let more = needed.last().copied().unwrap_or("Plains");
        let lands = needed.iter().copied().chain(std::iter::repeat(more));
        let lands = lands.take((mana_value as usize + 1).max(5)).map(String::from);
        let side = |creatures: &[String], hand: Vec<String>, lands: Vec<String>| SeatSetup {
            hand,
            battlefield: lands.into_iter().chain(creatures.iter().cloned()).collect(),
            library: vec![more.to_string(); 20],
            graveyard: creatures.first().cloned().into_iter().collect(),
            ..SeatSetup::default()
        };
        let more = more.to_string();
        let seats = [
            side(
                &self.board[0],
                vec![name.to_string(), more.clone(), more.clone()],
                lands.collect(),
            ),
            side(&self.board[1], vec![more.clone(); 3], vec![more.clone(); 5]),
        ];
        let game = Game::from_position(self.db.clone(), GameConfig::default(), &seats, 1).ok()?;
        let view = game.view(PlayerId(0));
        let mut bot = RuleBot::new(self.db.clone());
        let all = bot.worth(&view);
        let points = all.iter().map(|w| w.points).fold(f32::MIN, f32::max);
        (points > f32::MIN).then_some(points.clamp(-5.0, 20.0))
    }
}
