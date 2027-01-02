# The engine from any language

The engine is written in Rust, but your program doesn't have to be. There are three ways to use it. All of them
speak the same messages: you send a request as JSON and get one answer as JSON.

| Way | Good for | How |
|---|---|---|
| A program beside yours | every language, the easiest start | `rules-cli serve` reads a request per line and writes an answer per line |
| A C library | games, and everything that has to be fast | four functions, [rules.h](../crates/ffi/include/rules.h) |
| WebAssembly | browsers and Node | `crates/wasm`, see [SESSION.md](SESSION.md#in-javascript) |

## Try it

From the first version on, the [releases](https://github.com/Xioshiva/openmagic-stack/releases) have the program and the library
ready-made for Windows, macOS and Linux. To build the program yourself:

```sh
cargo build --release -p rules-cli
target/release/rules-cli serve
```

Type a request in one line, and the answer follows:

```json
{"type": "start", "seats": [{"deck": "red-green"}, {"deck": "white-black-blue", "bot": "rules"}]}
{"type": "look", "game": 1, "seat": 0}
```

The program ends when its input is closed.

## Ready to copy

Each of these is one file without dependencies, with an example that plays against the bot:

- Python: [rules_engine.py](../bindings/python/rules_engine.py), [play.py](../bindings/python/play.py), and
  [many_games.py](../bindings/python/many_games.py) as a start for a bot that learns
- C#, also for Unity and Godot: [RulesEngine.cs](../bindings/csharp/RulesEngine.cs), [Play.cs](../bindings/csharp/Play.cs)
- C and C++: [play.c](../bindings/c/play.c)
- JavaScript with Node: [play.mjs](../bindings/node/play.mjs)

`bindings/test.sh` runs them all.

The library is built with `cargo build --release -p rules-ffi` and is then in `target/release`: `librules.so` on Linux,
`librules.dylib` on a Mac, `rules.dll` on Windows, and `librules.a` or `rules.lib` to link it into your program.

## A game

1. `start` a game with a deck for every seat. A seat with a `bot` plays by itself. The answer has the number of the `game`.
2. `look` with the `game` and a `seat`, counted from 0. The answer is an *update* with everything that this seat may see.
   If `decision` isn't `null`, this player has to decide something, and `decision.options` is every possible answer.
3. `choose` one by its `index`, with the `revision` of the update. The answer is the next update.
4. Go on until `view.result` is set.

Every request with a `seat` is for a game and is described in [SESSION.md](SESSION.md): `look`, `choose`, `take_back`,
`concede`, `automatic`, and for [matches](SESSION.md#matches) `sideboard` and `concede_match`. What is in an update is
written down as types in [messages.d.ts](messages.d.ts). The engine trusts you about the seat, so a server has to check which seat a player has. It never
sends anything by itself: after a `choose`, `look` for everybody else who is shown the game.

## All requests

| Request | Answer |
|---|---|
| `{"type": "hello"}` | `hello` with the version of the `engine` and of the `messages` ([what they mean](../CHANGELOG.md)), and the number of `cards` |
| `{"type": "start", "seats": [...]}` | `started` with the `game` and who it is `waiting_for` |
| `{"type": "load", "record": {...}}` | The same, with a saved game |
| `{"type": "record", "game": 1}` | `record` with the game so far as a `record`, to save it. It gives away hidden cards |
| `{"type": "play_bots", "game": 1, "limit": 1}` | `played` with the number of `decisions` and who it is `waiting_for`. Only needed after a start with `"play_bots": false` |
| `{"type": "ask_bot", "game": 1, "bot": "rules"}` | `advice` with the `option` that this bot would pick for whoever has to decide, `null` when the game is over |
| `{"type": "close", "game": 1}` | `closed`. The game is forgotten |
| `{"type": "card", "name": "Ember Bolt"}` | `card` with its definition as a `card` |
| `{"type": "search", "search": {"types": ["creature"], "limit": 20}}` | `found` with the `found` cards, see [FORMATS.md](FORMATS.md#finding-cards) |
| `{"type": "terms", "text": "Flying"}` | `terms`: words on cards, explained for new players |
| `{"type": "formats"}` | `formats` with the rules for decks of each format |
| `{"type": "decks", "format": "pauper"}` | `decks` that come with the engine, each with `name` and `list`. All of them without `format` |
| `{"type": "read_deck", "deck": "4 Ember Bolt"}` | `deck`: a list in one of the usual ways to write them, read into a `deck`, with its `notes` and `unknown` cards |
| `{"type": "check_deck", "format": "modern", "deck": ...}` | `checked` with the `problems`, none if it is legal |
| `{"type": "bots"}` | `bots`: their names, the best one first, and as `draft_bots` those that can draft |

A request can have an `id` of any kind. The answer then has the same one.

`start` also takes:

| Field | Meaning | If left out |
|---|---|---|
| `format` | One of `formats`. Decks that don't fit are refused | `open`, which allows everything |
| `seed` | A number. The same seed and the same choices give the same game. As a text, `"seed": "123"`, if your language can't write large numbers exactly | random |
| `first_player` | The seat that takes the first turn | random, or asked in a match |
| `best_of` | `3` for a match that somebody wins with two games, and so on | `1` |
| `play_bots` | `false` to call `play_bots` yourself, for showing each step of a bot | `true` |

In `seats`, each has a `deck` and may have a `name` and a `bot`. A deck is the name of one that comes with the engine, a
list as a text, or an object: `{"main": [["Forest", 24]], "sideboard": [], "commanders": []}`.

## Booster drafts

A draft works like a game. Requests with a `draft` and a `seat` are for that player: `look`, `pick`, `deck` and `ask_bot`, see
[DRAFT.md](DRAFT.md#messages). These are for the whole draft:

| Request | Answer |
|---|---|
| `{"type": "sets"}` | `sets` that come with the engine, each with `code` and `name`, and as `credit` who has to be named where you show a bot's advice, or nothing |
| `{"type": "start_draft", "sets": ["fdn", "fdn", "fdn"], "seats": [{"name": "Ann"}, {"bot": "rules"}]}` | `draft_started` with the number of the `draft`. There is one set for each round, as a code or as [a set of your own](DRAFT.md#sets), and two to eight seats. It also takes a `seed` |
| `{"type": "load_draft", "record": {...}}` | The same, with a saved draft |
| `{"type": "draft_record", "draft": 1}` | `draft_record` with the draft so far as a `record`, to save it. It gives away everybody's cards |
| `{"type": "draft_decks", "draft": 1}` | `draft_decks` with the `decks` of all seats, `null` for those that have none yet |
| `{"type": "close_draft", "draft": 1}` | `draft_closed`. The draft is forgotten |

To play, `start` games with the format `limited` and two or more of these decks, as they are.

## Errors

`{"type": "error", "code": "unknown_card", "message": "..."}`, and nothing has changed. The `message` is in English and
for people, the `code` is for programs. Besides those of [SESSION.md](SESSION.md#answers-without-asking):

| Code | Meaning |
|---|---|
| `bad_request` | Not a valid message. The `message` says what is missing or unknown |
| `unknown_game`, `unknown_card`, `unknown_format`, `unknown_draft`, `unknown_set` | There is no such thing |
| `bad_setup` | The game or draft can't begin like this, for example because of a deck |
| `crash` | A mistake in the engine. This game or draft is over, but its `record` still works: please [report it](../CONTRIBUTING.md). The other games go on |

## How fast is it

In Rust, the engine makes about 25,000 random choices a second on one processor core in a game of two players. Through
JSON it is about 2,000 a second from Python, because an update holds the whole game as the player sees it, and Python
needs more than half of the time to read it. So use the library for bots that learn, one host per thread, and a fast
JSON reader.
