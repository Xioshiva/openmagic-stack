//! Rewrites `docs/CARDS.md`.

fn main() -> std::io::Result<()> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/CARDS.md");
    std::fs::write(path, rules_cards::card_list(&rules_cards::starter_db()))
}
