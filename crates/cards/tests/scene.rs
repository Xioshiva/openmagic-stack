//! Only the scenes, so that `tools/cards.py play` doesn't wait for all other tests
//! to be built. `cargo test` runs them as part of the test `rules`.

#[path = "rules/scenes.rs"]
mod scenes;
