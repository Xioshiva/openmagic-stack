//! What players show each other once a game is over: the cards that they would have
//! drawn next, and their hand. Nothing of it changes the game or its record.

use crate::*;

/// What one seat did after the game.
#[derive(Clone, Debug, Default)]
pub(crate) struct After {
    /// How many cards of the library were turned up.
    turned: usize,
    shown: bool,
}

/// What a seat may know about the cards that another one, or itself, never played.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AfterView {
    /// The cards in hand. Missing if they belong to somebody else who has not shown them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<Vec<CardId>>,
    /// The cards that they have turned up since the game is over, in the order in which
    /// they would have drawn them. Missing in the same way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<CardId>>,
    /// How many are left in the library after those.
    pub left: usize,
    /// Whether everybody may see these cards.
    pub shown: bool,
}

impl Session {
    /// Turns up the next card of this seat's library, as if they drew it. Only works once
    /// the game is over, and only they see it until [`Session::show_hand`].
    pub fn next_card(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.must_be_over()?;
        let after = &mut self.after[seat.0 as usize];
        if after.turned >= self.game.unplayed(seat).library.len() {
            return Err(Refusal::illegal("there is no card left in this library".into()));
        }
        after.turned += 1;
        Ok(())
    }

    /// Lets everybody see the hand of this seat, and the cards that it turns up. Only works
    /// once the game is over.
    pub fn show_hand(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.must_be_over()?;
        self.after[seat.0 as usize].shown = true;
        Ok(())
    }

    fn must_be_over(&self) -> Result<(), Refusal> {
        match self.result() {
            Some(_) => Ok(()),
            None => Err(Refusal::illegal("this is only possible after the game".into())),
        }
    }

    /// By seat. Empty until the game is over.
    pub(crate) fn after(&self, viewer: PlayerId) -> Vec<AfterView> {
        if self.result().is_none() {
            return vec![];
        }
        let seats = self.after.iter().enumerate();
        seats
            .map(|(i, a)| {
                let p = PlayerId(i as u8);
                let mut cards = self.game.unplayed(p);
                let left = cards.library.len() - a.turned;
                cards.library.truncate(a.turned);
                let known = (p == viewer || a.shown).then_some(cards);
                let (hand, next) = known.map(|c| (c.hand, c.library)).unzip();
                AfterView {
                    hand,
                    next,
                    left,
                    shown: a.shown,
                }
            })
            .collect()
    }
}
