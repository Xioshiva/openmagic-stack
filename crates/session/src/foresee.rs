//! The request `foresee_fight`: how a fight would end.

use crate::*;

/// Who attacks or blocks whom, as somebody has it in mind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fight {
    pub creature: ObjectId,
    pub against: Target,
}

impl Session {
    /// See [`Game::foresee_fight`]. Only whoever decides about attackers or blockers can have a plan.
    pub fn foresee_fight(&self, seat: PlayerId, plan: &[Fight]) -> Result<Foreseen, Refusal> {
        if !plan.is_empty() {
            self.must_decide(seat)?;
        }
        let plan: Vec<_> = plan.iter().map(|f| (f.creature, f.against)).collect();
        let seen = self.game.foresee_fight(seat, &plan);
        seen.ok_or_else(|| Refusal::illegal("there is no such fight, or nobody can tell how it ends".into()))
    }
}
