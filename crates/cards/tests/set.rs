use rules_cards::*;

#[test]
fn every_card_is_valid_and_described() {
    let db = starter_db();
    for (_, c) in db.iter() {
        assert!(!c.text.is_empty(), "{} has no text", c.name);
    }
}

#[test]
fn card_list_is_up_to_date() {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/CARDS.md")).unwrap();
    assert!(
        file == card_list(&starter_db()),
        "run `cargo run -p rules-cards --bin card-list`"
    );
}
