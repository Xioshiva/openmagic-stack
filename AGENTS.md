# For AI agents

OpenMagic Stack is a rules engine for Magic-style card games, a library in Rust. `README.md` says what it can do.

| You want to | Read |
|---|---|
| Use the engine in another program, in any language | [docs/HOST.md](docs/HOST.md), [docs/messages.d.ts](docs/messages.d.ts) for what a message contains |
| Use it in Rust | [examples](examples), each is one short file |
| Add the cards of a new Magic set | [docs/NEW_SET.md](docs/NEW_SET.md), it begins with one command |
| Correct a card | [docs/NEW_SET.md](docs/NEW_SET.md), from "Lines by hand" on |
| Look at a saved game, for example from an issue | `cargo run --release -p rules-cli -- replay FILE` |
| Prepare a new version | [docs/RELEASE.md](docs/RELEASE.md). Only the owner publishes it, so don't set a tag and don't start the workflow |
| Work on booster drafts, or add a set to draft | [docs/DRAFT.md](docs/DRAFT.md) |
| Write a bot | [docs/BOTS.md](docs/BOTS.md) |
| Change the rules engine | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), then the file it names |
| Look up a word of the card format | `python3 tools/cards.py like REGEX`, `docs/CARD_FORMAT.md` (long: search in it) |

## Rules

- No printed card text, official rules text, art or logos in the repository, its tests or its pull requests. Names are fine.
- `crates/core` knows no card by name, and has no files, network, clock or threads. All chance comes from the seed of the game.
- A change of the rules needs a test in `crates/core/tests/rules` that names the rule, such as `rule 510.1c`.
- Nobody edits these by hand, tools write them: `crates/cards/data/magic/*.jsonl`, `pools.txt`, `sets/*.json` (`tools/draft_sets.py`), `docs/CARDS.md`,
  `docs/MAGIC_CARDS.md`, `docs/KEYWORDS.md`, `docs/messages.d.ts` (`python3 tools/messages.py`).
- The JSON messages only grow: add fields, never rename or remove any. Additions go into `CHANGELOG.md`.
- A test that fails is not switched off. Say what you could not do or are not sure about.

## Checks

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p rules-core --test rules combat      # only the tests with this word, a build takes some minutes
cargo test --workspace                            # everything, before a pull request
```
