//! What automatic payment would use for a spell, asked before it is cast.

use crate::*;

impl Session {
    /// What the engine would use to pay the mana if `seat` took this option of its decision, or
    /// without one, if it went on with what it is announcing. See [`Game::payment_ahead`].
    pub fn payment(&self, seat: PlayerId, option: Option<usize>) -> Option<AutoPayment> {
        let game = self.game.innermost();
        game.decision().filter(|d| d.player == seat)?;
        game.payment_ahead(option)
    }
}

impl Match {
    /// What the engine would use to pay for this option, see [`Session::payment`].
    pub fn payment(&self, seat: PlayerId, option: Option<usize>) -> Option<AutoPayment> {
        self.session().payment(seat, option)
    }
}
