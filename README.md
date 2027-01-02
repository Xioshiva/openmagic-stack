# OpenMagic Stack

An open source rules engine for Magic-style card games, written in Rust.

The engine handles the rules: turns, priority, the stack, mana, combat,
triggers, layers. Everything else is yours to replace: graphics, sound, computer
players, networking, card data, deck formats and storage.

> Unofficial fan project, not affiliated with Wizards of the Coast. See [NOTICE.md](NOTICE.md).

**Status:** early. Bots can play full games with two to six players, also Commander, and matches with
sideboarding, with a small set of original cards. [docs/RULES_COVERAGE.md](docs/RULES_COVERAGE.md) says what works and what does not.

## Try it

```sh
cargo run --release -p rules-cli -- play       # play against a bot in the terminal
cargo run --release -p rules-cli               # watch two bots play one game
cargo run --release -p rules-cli -- selfplay   # let bots play many games, with a report
cargo test
```

## Built on it

These have repositories of their own. Each names the commit of the engine that it works with.

- [openmagic-stack-web](https://github.com/Xioshiva/openmagic-stack-web): play in the browser, with cards you can click
- [openmagic-stack-3d-table](https://github.com/Xioshiva/openmagic-stack-3d-table): play on a 3D table with characters around it, made with Godot
- [openmagic-stack-agent](https://github.com/Xioshiva/openmagic-stack-agent): play against Claude or another AI agent

## Use it in your project

```rust
let db = rules_cards::starter_db();
let deck = vec![("Forest".to_string(), 24), ("Timber Bear".to_string(), 36)];
let mut game = Game::new(db, GameConfig::default(), &[deck.clone(), deck], 42)?;

while let Some(decision) = game.decision().cloned() {
    let view = game.view(decision.player);          // only what that player may see
    for (i, option) in decision.options.iter().enumerate() {
        println!("{i}: {}", game.describe(option));
    }
    let events = game.choose(0)?;                   // pick an option by its number
}
```

That loop is the whole interface. The engine stops whenever a player has to
choose, and lists **every legal option**. A person, a bot, a language model or a
network player all answer the same way: with the number of an option.

- The same seed and the same choices always give the same game.
- The core has no I/O, threads or clock, and compiles to WebAssembly.
- Views, decisions and events serialise to JSON.

## Documentation

- [Architecture](docs/ARCHITECTURE.md): how the parts fit and how to replace them
- [Sessions](docs/SESSION.md): JSON messages, saves and JavaScript, for interfaces and servers
- [Deck formats](docs/FORMATS.md)
- [Card format](docs/CARD_FORMAT.md): how to write cards as JSON
- [Card list](docs/CARDS.md): every card of the starter set
- [Real Magic cards](docs/MAGIC_CARDS.md): the ones that the engine can play, and [how they are made](tools/cardgen/README.md)
- [Bots](docs/BOTS.md): how the bots work and how to plug in your own
- [Rules coverage](docs/RULES_COVERAGE.md)
- [Contributing](CONTRIBUTING.md)

## License

[MPL-2.0](LICENSE), with the [notice](NOTICE.md) about Wizards' content. In short: build
what you like on the engine, open or closed, and keep your own program yours. If you
change files of the engine and pass the result on, share those files. Versions up to
January 2, 2027 were under the GPL-3.0-or-later.
