# Architecture

| Crate | Job | Depends on |
|---|---|---|
| `crates/core` (`rules-core`) | The rules, and nothing else | serde |
| `crates/cards` (`rules-cards`) | Card data: the `CardSource` trait, a JSON loader, the starter set | core |
| `crates/bots` (`rules-bots`) | The `Agent` trait and computer players, see [BOTS.md](BOTS.md) | core |
| `crates/formats` (`rules-formats`) | Decks, deck lists and the `Format` trait | core |
| `crates/session` (`rules-session`) | One game or a match for several seats: JSON messages, sideboarding, records | core, formats |
| `crates/draft` (`rules-draft`) | Booster drafts up to the finished decks, and bots that draft, see [DRAFT.md](DRAFT.md) | core, bots, formats, session |
| `crates/storage` (`rules-storage`) | Keeps saves, replays and decks: the `Storage` trait, memory, files | serde |
| `crates/wasm` (`rules-wasm`) | JavaScript bindings for the session | core, cards, bots, formats, session, draft |
| `crates/host` (`rules-host`) | Everything behind one function that takes JSON, see [HOST.md](HOST.md) | core, cards, bots, formats, session, draft |
| `crates/ffi` (`rules-ffi`) | The host as a C library. The only crate with `unsafe` code | host |
| `crates/cli` (`rules-cli`) | Command line program | core, cards, bots, formats, session, host |

[examples](../examples) and [bindings](../bindings) hold short programs in Rust and other languages.

Outside the engine, `tools/cardgen` writes the real cards, and `tools/cards.py` leads through [a new set](NEW_SET.md). `tools/nightly` plays thousands of random games and reports crashes, freezes and slow games. Interfaces and other players have repositories of their own: a
[browser interface](https://github.com/Xioshiva/openmagic-stack-web), a [3D table](https://github.com/Xioshiva/openmagic-stack-3d-table) in Godot, and an
[AI agent](https://github.com/Xioshiva/openmagic-stack-agent) that plays in a seat.

## What you can replace

| Part | How |
|---|---|
| Graphics, sound | Draw `PlayerView`; animate and play sounds from the `Event` list |
| Players (people, bots, language models, remote) | Answer `Decision`s, for example through the `Agent` trait or [a program](BOTS.md) |
| Networking | Carry the JSON messages of [a session](SESSION.md) |
| Draft sets, drafting bots | Write a [`CardSet`](DRAFT.md) as data, implement `Drafter` |
| Deck formats | Write [`DeckRules`](FORMATS.md) as data, as those for real cards, or implement `Format` |
| Card data | Implement `CardSource`, or fill a `CardDb` yourself |
| Storage | Implement `Storage`; `crates/storage/tests` shows what it has to do |
| Unusual cards | `CardDb::register_script` |

## Inside the core

**Agenda.** The engine is a loop over a stack of tasks (`Task` in `game.rs`):
begin a step, give priority, continue casting, run effects. When a task needs a
choice it puts itself back on the agenda, stores a `Decision` and the loop stops.
`Game::choose` hands it the answer. There are no callbacks and nothing lives on the Rust
call stack, so a game can be cloned or saved at any decision.

**One option at a time.** Declaring attackers, choosing targets, paying mana and
scrying are all series of "pick one entry" decisions. The engine only lists options
that can still lead to a legal result, so no path gets stuck and any answer is legal.

**Identity.** Every zone change makes a new `ObjectId` (rule 400.7). What an
object was when it left is kept as last known information until the next turn.

**Characteristics.** Printed values never change. `chars.rs` computes the current
ones through the layers (rule 613) whenever something changed. Read them with
`Game::characteristics`. That is most of the work in a large game, so `layers.rs`
keeps notes: `Basis` holds everything that characteristics are made from, and `Scene` what
else effects often ask for, such as life and whose turn it is. Nothing is worked out again
while those stay the same. What a filter, value or condition looks at is said by the functions
`filter_reads`, `value_reads`, `condition_reads` and so on; the compiler asks for every new one.
If it looks at something that neither has, it is `about::OUTSIDE`, and then everything is worked out
each time. Debug builds always work it out and stop if the notes were wrong.

**One road to priority.** `Game::settle` performs state-based actions and stacks
triggers until nothing is left (rule 117.5). Every grant of priority uses it.

**Zone changes** go through `Game::move_objects`, which moves a batch at once,
applies replacements and collects triggers, looking back in time for leaving
objects (rule 603.10). Damage goes through `Game::deal_damage` the same way.

| File | Contents |
|---|---|
| `card.rs` | The card definition model |
| `game.rs` | State, agenda, turn, priority, zone changes |
| `cast.rs` | Casting, activating, modes, targets, resolving |
| `ways.rs` | What can be cast from where, by which face and for which cost |
| `costs.rs`, `pay.rs` | Paying costs, also while something resolves |
| `effects.rs` | Selectors, values and effects |
| `chars.rs` | Characteristics of objects, filters and values |
| `layers.rs` | The layer system: what continuous effects make of permanents |
| `combat.rs`, `damage.rs` | Combat and damage |
| `commander.rs`, `identity.rs` | Commanders, colour identity |
| `copies.rs` | Copies of permanents and of what is on the stack, new targets |
| `face_down.rs` | Morph, manifest and other face-down cards, and who may look at them |
| `special.rs` | Special actions: turning a card face up, foretell, plot |
| `triggers.rs`, `sba.rs` | Triggered abilities, state-based actions |
| `mana.rs` | Costs, pools and the payment solver |
| `payment.rs`, `combine.rs`, `convert.rs` | What a player can pay with, what of it goes together, and mana abilities that cost mana |
| `decision.rs`, `event.rs`, `view.rs` | What the outside sees |
| `subgame.rs`, `ante.rs`, `thrown.rs` | A game within the game, cards at stake, cards that are flipped onto the table |
| `question.rs` | Each decision as a question in plain English |

## Setting up a position

`Game::from_position` starts from given hands, battlefields, graveyards, libraries and commanders. It is
meant for tests, puzzles and tutorials; `crates/core/tests/effects.rs` shows how to use it.

## Saves and replays

`Game` serialises with serde. After loading, call `Game::attach_db`; it refuses
other definitions of the cards in the game. Other cards may change. A replay is the arguments of `Game::new` or `Game::with_commanders`
plus `Game::history()`.

Programs normally use the smaller `Record` of [a session](SESSION.md), which also
remembers conceding and actions that were taken back.
