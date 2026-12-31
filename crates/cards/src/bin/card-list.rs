//! Rewrites `docs/CARDS.md`, `docs/KEYWORDS.md`, and `docs/MAGIC_CARDS.md` with the feature `magic`.

fn main() -> std::io::Result<()> {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs");
    #[cfg(feature = "magic")]
    {
        let packs = rules_cards::magic_cards();
        let sources: Vec<&dyn rules_cards::CardSource> = packs.iter().map(|p| p as _).collect();
        let db = rules_cards::build_db(&sources).expect("the Magic pack is valid");
        std::fs::write(
            format!("{docs}/MAGIC_CARDS.md"),
            rules_cards::name_list(&db, rules_cards::magic_total()),
        )?;
    }
    std::fs::write(format!("{docs}/KEYWORDS.md"), rules_cards::keyword_list())?;
    std::fs::write(
        format!("{docs}/CARDS.md"),
        rules_cards::card_list(&rules_cards::starter_db()),
    )
}
