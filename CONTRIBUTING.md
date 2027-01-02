# Contributing

Thank you for helping. You don't have to write code: a clear report of a wrong rule is worth as much.

## Something went wrong in a game

Use the form [A rule or card is wrong](https://github.com/Xioshiva/openmagic-stack/issues/new?template=wrong-rule.yml). The most
useful thing in it is the **saved game**: with it, anybody can play the game again and look at the very moment.

- In the browser game, save the game. In a program of your own, it is the answer to `{"type": "record", "game": 1}`
  ([HOST.md](docs/HOST.md)) or `Session::record` in Rust.
- A saved game holds the names of the players, their decks, and every card that was hidden. Change the names before you
  send it if they are real ones.
- No saved game? Then say who had which cards where, and what each player did. That is enough for most mistakes.

To look at a saved game yourself:

```sh
cargo run --release -p rules-cli -- replay game.json        # the whole log, and how it stands at the end
cargo run --release -p rules-cli -- replay game.json 120    # after the first 120 choices
```

Saved games only open in the version of the engine that they were played with, so please name it.

## Good first changes

- **Correct a card.** [A new set](docs/NEW_SET.md) explains how a card gets its definition, and how to play it in a *scene*: a small
  game, written in a few lines, that every later version has to play the same way.
- **Add the cards of a new set**, with the same guide. `python3 tools/cards.py set CODE` leads through it and says what comes next. An AI
  agent can do it, too: point it at [AGENTS.md](AGENTS.md).
- **Write scenes** for cards that have none. `crates/cards/tests/scenes/README.md` explains the lines.
- **Another language.** Each file in [bindings](bindings) is about a hundred lines. Go, Java, Swift and others are missing.
- **Improve the bots.** [Bots](docs/BOTS.md) says how they think and what they don't see.

For anything large, open an issue first and say what you have in mind. That saves you work that doesn't fit.

## Changing the code

[Architecture](docs/ARCHITECTURE.md) shows how the parts fit. What counts here:

- **The core knows no card by name** (`crates/core`), and no bots, files or networks. If a card needs something new, add a
  general building block that other cards can use.
- **A rules change needs a test that names the rule**, such as `rule 510.1c`. Rule numbers refer to the Comprehensive
  Rules of **November 6, 2026**. Wizards renumbers rules, so say so if you use a later edition.
- **Never copy** official rules text, card text, art or logos into this repository, its issues or its pull requests. Names of cards are
  fine. Write everything else in your own words.
- **Messages only grow.** Programs in many languages read them. Add fields, don't rename or remove any. If there is no other way,
  raise `MESSAGES` in `crates/session/src/lib.rs`. Write every addition into [CHANGELOG.md](CHANGELOG.md).

Before you open a pull request:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 tools/messages.py                  # if you changed a message: writes docs/messages.d.ts
cargo run -p rules-cards --bin card-list   # if you changed the starter set: writes docs/CARDS.md
```

What you contribute comes under the [license](LICENSE) of the project, the MPL 2.0.
