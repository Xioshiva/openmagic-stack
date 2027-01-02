//! Sectors, for the one card that divides the creatures among them (rule
//! 702.158).

use crate::card::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;

const SCULPTOR: &str = "space sculptor";
/// Creatures are marked with these.
const SECTORS: [&str; 3] = ["alpha sector", "beta sector", "gamma sector"];

impl Game {
    fn sculpts(&self, id: ObjectId) -> bool {
        self.look().chars(id).is_some_and(|c| c.has_named(SCULPTOR))
    }

    /// Creatures without a sector get one, first those of players who don't
    /// control what asks for it (rule 704.5u).
    pub(crate) fn without_a_sector(&self) -> Vec<Task> {
        let Some(&source) = self.battlefield.iter().find(|id| self.sculpts(**id)) else {
            return vec![];
        };
        let sorted = |id: &ObjectId| SECTORS.iter().any(|s| self.cache[id].marks.contains(*s));
        let mut players = self.apnap();
        players.sort_by_key(|p| self.controlled_by(*p).any(|id| self.sculpts(id)));
        let task = |p: PlayerId| {
            let open = |id: &ObjectId| self.cache[id].is_creature() && !sorted(id);
            let mine: Vec<Target> = self.controlled_by(p).filter(open).map(Target::Object).collect();
            let mark = |s: &str| Effect::If {
                condition: Condition::Chose(s.into()),
                then: vec![Effect::Modify {
                    what: Sel::That,
                    gives: vec![Modification::Mark(s.into())],
                    until: Duration::Forever,
                }],
                otherwise: vec![],
            };
            let choose = Effect::Choose {
                who: Sel::You,
                what: ChooseWhat::Word(SECTORS.map(String::from).to_vec()),
                count: 1,
                or_more: false,
                random: false,
                adds: false,
                secret: false,
            };
            let each = Effect::ForEach {
                of: Sel::These(mine.clone()),
                in_chosen_order: false,
                in_your_order: false,
                as_them: false,
                effects: [choose].into_iter().chain(SECTORS.map(mark)).collect(),
            };
            (!mine.is_empty()).then(|| Task::Effects {
                ctx: EffectCtx::new(source, p),
                queue: vec![each].into(),
            })
        };
        players.into_iter().filter_map(task).collect()
    }

    /// They keep their sectors until nobody controls something that is about
    /// them (rule 702.158b).
    pub(crate) fn forget_sectors(&mut self) {
        let is = |m: &Modification| matches!(m, Modification::Mark(w) if SECTORS.contains(&w.as_str()));
        if !self.floating.iter().any(|f| f.gives.iter().any(is)) {
            return;
        }
        let there = self.battlefield.iter().any(|id| self.sculpts(*id));
        if !there && !self.stack.iter().any(|i| self.sculpts(i.source)) {
            self.floating.retain(|f| !f.gives.iter().any(is));
            self.dirty = true;
        }
    }
}
