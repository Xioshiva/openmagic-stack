use rules_storage::*;
use std::path::PathBuf;

/// What every storage has to do. Use it as a model for testing your own.
fn behaves(s: &mut dyn Storage) {
    assert!(s.list(DECKS).unwrap().is_empty());
    assert_eq!(s.load(DECKS, "a").unwrap(), None);
    assert!(!s.delete(DECKS, "a").unwrap());

    let odd = [
        "Zoo",
        "../../escape",
        "a",
        "A",
        "con",
        "",
        "naïve/ü 100%",
        ".",
        "x.json",
    ];
    for n in odd {
        s.save(DECKS, n, &format!("text of {n}")).unwrap();
    }
    let mut sorted = odd.to_vec();
    sorted.sort();
    assert_eq!(s.list(DECKS).unwrap(), sorted);
    for n in odd {
        assert_eq!(s.load(DECKS, n).unwrap().unwrap(), format!("text of {n}"));
    }

    s.save(DECKS, "a", "new").unwrap();
    assert_eq!(s.load(DECKS, "a").unwrap().unwrap(), "new");
    assert!(s.list(SAVES).unwrap().is_empty());
    assert!(s.delete(DECKS, "a").unwrap());
    assert_eq!(s.load(DECKS, "a").unwrap(), None);
    assert_eq!(s.load(DECKS, "A").unwrap().unwrap(), "text of A");

    save_json(s, SAVES, "n", &vec![1, 2]).unwrap();
    assert_eq!(load_json::<Vec<i32>>(s, SAVES, "n").unwrap(), Some(vec![1, 2]));
    assert_eq!(load_json::<Vec<i32>>(s, SAVES, "m").unwrap(), None);
    assert!(load_json::<String>(s, SAVES, "n").is_err());
}

#[test]
fn memory() {
    behaves(&mut MemoryStorage::default());
}

#[test]
fn files() {
    let outer = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("storage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outer);
    let root = outer.join("a/b/c");
    behaves(&mut FileStorage::new(&root));
    // A new instance finds what the old one saved, and nothing left the folder.
    assert_eq!(
        FileStorage::new(&root).load(DECKS, "Zoo").unwrap().unwrap(),
        "text of Zoo"
    );
    assert_eq!(std::fs::read_dir(outer.join("a/b")).unwrap().count(), 1);
    std::fs::remove_dir_all(&outer).unwrap();
}
