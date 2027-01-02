//! Answers that a player leaves to the program: passing when there is nothing
//! to do, paying for things, and what they always say to some triggers.
//!
//! Every interface needs this, so here it is once. The caller keeps the
//! [`Prefs`] of each player and decides when to use them. A question that the
//! player can see already should not be answered under their hands: only ask
//! [`Session::automatic`] about questions that are new.

use crate::*;

/// What may be answered for a player. Nothing, if it is left as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Prefs {
    pub stops: Stops,
    pub stop_at: StopAt,
    /// Their own turn only goes past its last main phase when they say so, even
    /// if nothing is left to do. Skipping is saying so.
    pub end_turn: bool,
    /// Everything is asked, except how to pay if `auto_pay` says so.
    pub full_control: bool,
    pub auto_pay: AutoPay,
    pub skip: Option<Skip>,
    /// Triggers that wait at the same time go on the stack in the order in
    /// which they are offered.
    pub order_triggers: bool,
    /// What they always say to triggers.
    pub triggers: Vec<Habit>,
}

/// When a player with priority is asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stops {
    /// When something can be done, and at the moments when that is usual: in
    /// their own main phases, at the end of the turns of others, whenever
    /// somebody else does something, and in every turn from the beginning of
    /// combat to its end. If nobody attacks, only the beginning counts.
    Useful,
    /// Whenever they can do anything other than tap for mana.
    Possible,
    #[default]
    Always,
}

/// Steps in which they are always asked when the stack is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StopAt {
    /// In the player's own turns.
    pub mine: Vec<Step>,
    pub theirs: Vec<Step>,
}

/// `false`, `true`, or `"always"`, even if it costs life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AutoPay {
    If(bool),
    Word(Always),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Always {
    Always,
}
impl Default for AutoPay {
    fn default() -> Self {
        AutoPay::If(false)
    }
}

/// Where a player wants to go on to: they pass and attack with nothing until
/// then, but are asked when somebody does something that they could answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skip {
    pub turn: u32,
    /// Without it, to the next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
    /// Also past what others do, and past marked stops.
    #[serde(default)]
    pub whatever_happens: bool,
}

/// "Always yes" or "always no" to a trigger that asks whether to do something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Habit {
    /// The name of the card with the trigger.
    pub card: String,
    /// Only this question, as [`Game::question`] puts it, for cards with
    /// several triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    pub yes: bool,
}

/// Where the game is on the way to [`Skip`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Before,
    There,
    Past,
}

impl Skip {
    fn way(&self, game: &Game) -> Way {
        match self.step {
            // A turn in the future makes no sense, and would never end.
            _ if self.turn != game.turn() => Way::Past,
            None => Way::Before,
            Some(step) if game.step() < step => Way::Before,
            Some(step) if game.step() == step => Way::There,
            Some(_) => Way::Past,
        }
    }
}

impl Prefs {
    /// Call this with what the player chose themselves, before the game goes
    /// on. Whoever does something wants to see what comes of it, so that ends
    /// the skipping, and arriving does.
    pub fn chose(&mut self, game: &Game, option: usize) {
        let game = game.innermost();
        let acts = game.decision().is_some_and(|d| match (&d.kind, d.options.get(option)) {
            (DecisionKind::Priority, Some(c)) => *c != Choice::Pass,
            (_, c) => matches!(c, Some(Choice::Attack { .. } | Choice::Block { .. })),
        });
        if acts || self.skip.as_ref().is_some_and(|s| s.way(game) != Way::Before) {
            self.skip = None;
        }
    }

    fn says(&self, game: &Game, d: &Decision) -> Option<bool> {
        let (DecisionKind::May {
            source,
            triggered: true,
            ..
        }
        | DecisionKind::MayPay {
            source,
            triggered: true,
            ..
        }) = &d.kind
        else {
            return None;
        };
        let card = game.name(*source);
        let mut all = self.triggers.iter().filter(|h| h.card == card);
        let fits = |h: &&Habit| h.question.as_ref().is_none_or(|q| *q == game.question(d));
        all.find(fits).map(|h| h.yes)
    }
}

/// Whether this player has mana that is gone when the step ends.
fn loses_mana(game: &Game, player: PlayerId) -> bool {
    let has_some = game.players().iter().any(|p| p.id == player && p.mana.total() > 0);
    has_some && game.view(player).players[player.0 as usize].mana_leaves.total() > 0
}

/// The option to take for `seat`, whose decision it is, or `None` to ask them.
/// `tapped`: they tapped something for mana in this step, before there was
/// anything to pay. [`Session::automatic`] knows that by itself.
pub fn automatic(game: &Game, seat: PlayerId, prefs: &Prefs, tapped: bool) -> Option<usize> {
    // In a game within the game, that one's turns and steps count.
    let game = game.innermost();
    let d = game.decision().filter(|d| d.player == seat)?;
    let find = |c: Choice| d.options.iter().position(|o| *o == c);
    if let DecisionKind::PayMana { life, .. } = d.kind {
        return match prefs.auto_pay {
            AutoPay::Word(Always::Always) => find(Choice::AutoPay),
            AutoPay::If(true) if life == 0 => find(Choice::AutoPay),
            AutoPay::If(_) => None,
        };
    }
    if prefs.full_control {
        return None;
    }
    if let Some(yes) = prefs.says(game, d) {
        return find(if yes { Choice::Yes } else { Choice::No });
    }
    let whose = d.whose();
    let way = prefs.skip.as_ref().map_or(Way::Past, |s| s.way(game));
    let skipping = way == Way::Before;
    let past_all = skipping && prefs.skip.as_ref().is_some_and(|s| s.whatever_happens);
    let own = game.active_player() == whose;
    let marked = match own {
        true => &prefs.stop_at.mine,
        false => &prefs.stop_at.theirs,
    };
    let stop = !past_all && marked.contains(&game.step());
    match d.kind {
        DecisionKind::Priority => {}
        DecisionKind::OrderTriggers if prefs.order_triggers => return Some(0),
        DecisionKind::DeclareAttackers if skipping && !stop => return find(Choice::Done),
        // They are shown cards, which they would miss.
        DecisionKind::Look { .. } => return None,
        _ => return (d.options == [Choice::Done]).then_some(0),
    }

    let pass = find(Choice::Pass);
    let idle = |o: &Choice| matches!(o, Choice::Pass | Choice::TapForMana { .. });
    let can_act = !d.options.iter().all(idle);
    let top = game.stack().last();
    let theirs = top.is_some_and(|t| t.controller != whose);
    // No step ends before everybody has passed on an empty stack, so this
    // misses none.
    if stop && top.is_none() {
        return None;
    }
    let fleeting = loses_mana(game, whose);
    // Mana that is lost at the end of the step should not go without a word.
    let loses = top.is_none() && can_act && fleeting;
    if skipping {
        let asks = !past_all && (theirs && can_act || loses);
        return pass.filter(|_| !asks);
    }
    let ends = prefs.end_turn && own && top.is_none() && game.step() == Step::PostcombatMain;
    if prefs.stops == Stops::Always || way == Way::There || loses || tapped && fleeting || ends {
        return None;
    }
    if !can_act {
        return pass;
    }
    if prefs.stops == Stops::Possible {
        return None;
    }
    if top.is_some() {
        return pass.filter(|_| !theirs);
    }
    let useful = match game.step() {
        Step::PrecombatMain | Step::PostcombatMain => own,
        Step::End => !own,
        // The last moment to keep a creature from attacking.
        Step::BeginCombat => true,
        Step::DeclareAttackers
        | Step::DeclareBlockers
        | Step::FirstStrikeDamage
        | Step::CombatDamage
        | Step::EndCombat => game.combat().is_some_and(|c| c.attacked),
        Step::Untap | Step::Upkeep | Step::Draw | Step::Cleanup => false,
    };
    pass.filter(|_| !useful)
}

impl Session {
    /// The option to take for `seat` according to `prefs`, or `None` if it is
    /// not their decision or they have to be asked. Choose it with
    /// [`Session::choose`], and ask again for what comes next.
    pub fn automatic(&self, seat: PlayerId, prefs: &Prefs) -> Option<usize> {
        let tapped = self.tapped.get(seat.0 as usize).is_some_and(|t| *t == self.now());
        automatic(&self.game, seat, prefs, tapped)
    }

    fn now(&self) -> Option<(u32, Step)> {
        let game = self.game.innermost();
        Some((game.turn(), game.step()))
    }

    /// Remembers that they tapped something before there was anything to pay.
    pub(crate) fn note_taps(&mut self, seat: PlayerId, option: usize) {
        let taps = self.game.decision().is_some_and(|d| {
            d.kind == DecisionKind::Priority && matches!(d.options.get(option), Some(Choice::TapForMana { .. }))
        });
        let now = self.now();
        if let Some(t) = self.tapped.get_mut(seat.0 as usize).filter(|_| taps) {
            *t = now;
        }
    }
}
