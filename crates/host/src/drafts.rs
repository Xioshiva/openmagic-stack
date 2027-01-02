//! Booster drafts, see `docs/DRAFT.md`.

use super::*;
use rules_draft::{CardSet, Draft, DraftRecord, DraftSeat};

/// A draft with its bots.
pub(crate) struct Drafting {
    draft: Draft,
    /// The engine failed in the middle of something. The record still works.
    pub broken: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StartDraft {
    /// One for each round: the code of a set that comes with the engine, or a set of your own.
    sets: Vec<SetIn>,
    #[serde(default)]
    seed: Option<Seed>,
    seats: Vec<DraftSeatIn>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SetIn {
    Code(String),
    /// As it is, so that the message says what is wrong in it.
    Own(Value),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DraftSeatIn {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    bot: Option<String>,
}

impl Host {
    pub(crate) fn sets() -> Answer {
        let sets = MAGIC_SETS.iter().map(|(code, _)| {
            let CardSet { code, name, credit, .. } = set(code)?;
            Ok(json!({"code": code, "name": name, "credit": credit}))
        });
        Ok(json!({"type": "sets", "sets": sets.collect::<Result<Vec<_>, Refused>>()?}))
    }

    pub(crate) fn start_draft(&mut self, new: StartDraft) -> Answer {
        let seed = seed(new.seed)?;
        let sets = new.sets.into_iter().map(|s| match s {
            SetIn::Code(code) => set(&code),
            SetIn::Own(own) => read(own),
        });
        let sets = sets.collect::<Result<Vec<CardSet>, _>>()?;
        let seats = new.seats.into_iter().enumerate().map(|(i, s)| DraftSeat {
            name: s.name.unwrap_or_else(|| format!("Player {}", i + 1)),
            bot: s.bot,
        });
        let sets: Vec<&CardSet> = sets.iter().collect();
        let draft = Draft::open(self.db.clone(), seats.collect(), &sets, seed)?;
        self.keep_draft(draft)
    }

    pub(crate) fn load_draft(&mut self, record: DraftRecord) -> Answer {
        let draft = Draft::from_record(self.db.clone(), record)?;
        self.keep_draft(draft)
    }

    fn keep_draft(&mut self, draft: Draft) -> Answer {
        self.latest += 1;
        self.drafts.insert(self.latest, Drafting { draft, broken: false });
        Ok(json!({"type": "draft_started", "draft": self.latest}))
    }

    pub(crate) fn draft_record(&mut self, n: u32) -> Answer {
        let record = self.drafting(n)?.draft.record();
        Ok(json!({"type": "draft_record", "draft": n, "record": record}))
    }

    pub(crate) fn draft_decks(&mut self, n: u32) -> Answer {
        let draft = &self.drafting(n)?.draft;
        let seats = (0..draft.record().seats.len()).map(|i| draft.deck(PlayerId(i as u8)));
        Ok(json!({"type": "draft_decks", "draft": n, "decks": seats.collect::<Vec<_>>()}))
    }

    pub(crate) fn close_draft(&mut self, n: u32) -> Answer {
        self.drafting(n)?;
        self.drafts.remove(&n);
        Ok(json!({"type": "draft_closed", "draft": n}))
    }

    /// Answers a request from the player in this seat.
    pub(crate) fn draft_for_seat(&mut self, n: u32, seat: PlayerId, request: &str) -> Result<String, Refused> {
        let drafting = self.drafting(n)?;
        if drafting.broken {
            let message = "this draft broke off because of a mistake in the engine, only its record is left";
            return Err(crashed(message.into()));
        }
        Ok(drafting.draft.handle_json(seat, request))
    }

    fn drafting(&mut self, n: u32) -> Result<&mut Drafting, Refused> {
        let found = self.drafts.get_mut(&n);
        found.ok_or_else(|| Refused::new("unknown_draft", format!("there is no draft {n}")))
    }
}

/// A set that comes with the engine.
fn set(code: &str) -> Result<CardSet, Refused> {
    let found = MAGIC_SETS.iter().find(|(c, _)| *c == code);
    let (_, text) = found.ok_or_else(|| {
        let all: Vec<&str> = MAGIC_SETS.iter().map(|(c, _)| *c).collect();
        Refused::new(
            "unknown_set",
            format!("there is no set {code:?}, only {}", all.join(", ")),
        )
    })?;
    Ok(serde_json::from_str(text).expect("the sets are valid"))
}
