# Contributing

- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` must pass.
- A rules change needs a test that names the rule, such as `rule 510.1c`. Rule
  numbers refer to the Comprehensive Rules of **November 6, 2026**. Wizards
  renumbers rules, so say so if you use a later edition.
- Never copy official rules text, card text, art or logos into this repository.
  Write descriptions in your own words.
- After adding cards, run `cargo run -p rules-cards --bin card-list`. It
  rewrites `docs/CARDS.md`, and a test fails if you forget.
- The core (`crates/core`) knows nothing about specific cards, bots, files or
  networks. If a card needs something new, add a general building block.
- What you contribute comes under the [license](LICENSE) of the project, the MPL 2.0.
