//! What the rules themselves bring into a game: the look of a face-down card,
//! emblems and the like. They have card numbers of their own.

use crate::card::CardDef;
use crate::chars::Characteristics;
use crate::types::CardId;
use std::sync::{Arc, OnceLock};

const fn nth(n: u32) -> CardId {
    CardId(CardId::BUILT_IN + n)
}
/// Face-down cards come first, see [`crate::FaceDown::card`].
pub(crate) const EMBLEM: CardId = nth(CardId::FACE_DOWN);

pub(crate) fn card(id: CardId) -> &'static (Arc<CardDef>, Arc<Characteristics>) {
    static CELL: OnceLock<Vec<(Arc<CardDef>, Arc<Characteristics>)>> = OnceLock::new();
    let all = CELL.get_or_init(|| {
        let all: Vec<CardDef> = serde_json::from_str(include_str!("builtin.json")).expect("checked by a test");
        let ready = |d: CardDef| {
            let base = Characteristics::printed(&d);
            (Arc::new(d), Arc::new(base))
        };
        all.into_iter().map(ready).collect()
    });
    &all[(id.front().0 - CardId::BUILT_IN) as usize]
}
