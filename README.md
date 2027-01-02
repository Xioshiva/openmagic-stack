# OpenMagic Stack

**The rules of Magic as a library.** Give it two decks, and it plays the game by the rules: turns, priority, the stack,
mana, combat, triggers, layers and everything else. Whenever a player has to decide something, it lists every legal
option, and you answer with the number of one.

Build on it what you like: a client, a bot, a server, a deck tester, a puzzle solver, a training ground for AI.
Graphics, sound, computer players, networking and storage are yours to choose or to leave out.

**[Play a game in your browser](https://xioshiva.github.io/openmagic-stack-web/)** to see it at work: a simple page on top of this
engine, against its computer players, with nothing to install.

- **Every card.** All 32,627 cards that are, were or will soon be allowed in Vintage ([list](docs/MAGIC_CARDS.md)),
  and a [small set of our own](docs/CARDS.md) without real names.
- **Every usual way to play.** Two to six players, Commander, Standard, Modern, Pauper, Limited and
  [more formats](docs/FORMATS.md) with their ban lists, and matches with sideboards.
- **Any language.** A Rust library, a C library, WebAssembly, or a program that talks JSON, with ready-made files for
  [Python, C#, C and JavaScript](docs/HOST.md).
- **Made for bots.** A bot sees only what a player may see. The same seed and the same choices always give the same game.
  A game can be copied at any moment to look ahead, and computer players to measure yours against are included.
- **Open source** under the [MPL 2.0](#license): your own program stays yours, open or closed.

> Unofficial fan project, not affiliated with Wizards of the Coast. It contains no card text, art or logos of theirs.
> See [NOTICE.md](NOTICE.md).

**Status:** early, before the first release. Thousands of tests and random games run against it, but with this many cards some will
still be wrong. [Please tell us](https://github.com/Xioshiva/openmagic-stack/issues/new/choose). [Rules coverage](docs/RULES_COVERAGE.md) says what works and what is
missing.

## Start in a minute

With [Rust](https://rustup.rs) installed:

```sh
git clone https://github.com/Xioshiva/openmagic-stack
cd openmagic-stack
cargo run --release -p rules-cli -- play       # play against a bot in the terminal
cargo run --release -p rules-cli               # watch two bots play one game
cargo run --release --example puzzle           # find the win this turn in a given situation
```

The first build takes two or three minutes. Without Rust, take the program or the library ready-made from the
[releases](https://github.com/Xioshiva/openmagic-stack/releases), from the first version on.

## Use it in your project

**In Rust**, add the parts that you need:

```toml
[dependencies]
rules-core = { git = "https://github.com/Xioshiva/openmagic-stack" }    # the rules
rules-cards = { git = "https://github.com/Xioshiva/openmagic-stack", features = ["magic"] }    # the cards
rules-bots = { git = "https://github.com/Xioshiva/openmagic-stack" }    # computer players, if you want some
```

```rust
let deck = vec![("Forest".to_string(), 24), ("Llanowar Elves".to_string(), 36)];
let mut game = Game::new(rules_cards::full_db(), GameConfig::default(), &[deck.clone(), deck], 42)?;

while let Some(decision) = game.decision().cloned() {
    let view = game.view(decision.player);          // what this player may see
    for (i, option) in decision.options.iter().enumerate() {
        println!("{i}: {}", game.describe(option));
    }
    let events = game.choose(0)?;                   // pick an option by its number
}
```

That loop is the whole interface. A person, a bot, a language model or somebody far away all answer the same way. The
core has no files, threads, network or clock. The [examples](examples) are short programs to start from.

**In any other language**, run `rules-cli serve` beside your program. It reads a request in JSON per line and answers with a line:

```json
{"type": "start", "seats": [{"deck": "red-green"}, {"deck": "white-black-blue", "bot": "rules"}]}
{"type": "look", "game": 1, "seat": 0}
```

[From any language](docs/HOST.md) has the rest, and a C library for when it has to be fast.

**With an AI agent**, point it at [AGENTS.md](AGENTS.md).

## Documentation

| To | Read |
|---|---|
| Use the engine from any language | [From any language](docs/HOST.md) |
| Build an interface or a server | [Sessions](docs/SESSION.md): messages, saves, replays, matches, and JavaScript in the browser |
| Look up what a message contains | [messages.d.ts](docs/messages.d.ts), all of them as types |
| Draft against bots | [Draft](docs/DRAFT.md) |
| Write a bot | [Bots](docs/BOTS.md) |
| Check decks or find cards | [Deck formats](docs/FORMATS.md) |
| Add the cards of a new set | [A new set](docs/NEW_SET.md), [how a card is written](docs/CARD_FORMAT.md) |
| Change the engine | [Architecture](docs/ARCHITECTURE.md), [Contributing](CONTRIBUTING.md) |
| See what changed | [Changes](CHANGELOG.md) |

## Built on it

- [openmagic-stack-web](https://github.com/Xioshiva/openmagic-stack-web): play in the browser, with cards you can click ([try it](https://xioshiva.github.io/openmagic-stack-web/))
- [Tapped Out Isle](https://github.com/Xioshiva/openmagic-stack-3d-table): play in 3D on a floating island with characters around it, made with Godot
- [openmagic-stack-agent](https://github.com/Xioshiva/openmagic-stack-agent): play against Claude or another AI agent

Did you build something? Add it here with a pull request.

## License

[MPL-2.0](LICENSE), with the [notice](NOTICE.md) about Wizards' content. In short: build
what you like on the engine, open or closed, and keep your own program yours. If you
change files of the engine and pass the result on, share those files. Versions up to
January 2, 2027 were under the GPL-3.0-or-later.
