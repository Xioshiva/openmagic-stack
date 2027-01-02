# Booster draft

`crates/draft` (`rules-draft`) lets two to eight players draft: everybody opens a pack, takes a card and passes the rest on. After
three packs everybody builds a deck of at least 40 cards, with as many basic lands as they like. Bots can sit in any seat.

It needs no game and starts none. What comes out is a deck for each seat, which fits the format `limited`.

```rust
let set: CardSet = serde_json::from_str(text)?;
let seats = vec![DraftSeat::person("Ann"), DraftSeat::bot("Bot", "rules")];
let mut draft = Draft::open(db, seats, &[&set, &set, &set], seed)?;    // one set for each round
draft.pick(PlayerId(0), 3)?;                                           // bots take theirs at once
```

The same seed opens the same packs. If your packs come from somewhere else, use `Draft::new`: for each round one for each seat,
all with the same number of cards.

`cargo run --release -p rules-draft --example draft` is a whole draft in the terminal.

Programs in other languages start a draft with `start_draft`, see [HOST.md](HOST.md#booster-drafts). For browsers and Node, the
package in `crates/wasm` has a class of its own ([how to build it](SESSION.md#in-javascript)):

```js
const set = JSON.parse(text)            // a file of `crates/cards/data/magic/sets`, or a set of your own
useCards(cards)                         // before, if the set isn't made of the starter cards
const draft = new DraftSession(JSON.stringify({
  sets: [set, set, set],                // one for each round
  seed: Date.now(),
  seats: [{ name: 'Ann' }, { name: 'Bot', bot: JSON.parse(draftBots())[0] }],
}))
let state = JSON.parse(draft.handle(0, '{"type": "look"}'))
state = JSON.parse(draft.handle(0, JSON.stringify({ type: 'pick', revision: state.revision, card: 0 })))
```

`draft.record()` saves it and `DraftSession.fromRecord(text)` goes on with it. Once all have a deck, `draft.deck(seat)` is the one
of a seat, for a `GameSession` with the format `limited`. The package has no sets in it.

## Messages

Like [a session](SESSION.md), a draft takes a request in JSON from a seat and answers with JSON: `draft.handle_json(seat, request)`.
It trusts you about the seat, and what it answers only holds what this seat may know. [messages.d.ts](messages.d.ts) has all of it
as types.

| Request | What it does |
|---|---|
| `{"type": "look"}` | Nothing. The answer is the state of the draft |
| `{"type": "pick", "revision": 4, "card": 0}` | Takes the card at this place of `pack`. `revision` is that of the update with the pack |
| `{"type": "deck", "main": [["Serra Angel", 1], ["Plains", 17]]}` | Plays with this main deck. All other cards are the sideboard. It can be sent again |
| `{"type": "ask_bot", "bot": "rules"}` | Nothing. The answer is `draft_advice` with the `card` that this bot would take, or with a whole `deck` once all cards are taken |

The answer to the others is the new state:

```json
{"type": "draft", "seat": 0, "revision": 4, "stage": "picking",
 "round": 1, "rounds": 3, "pick": 5, "passes_to": 1,
 "seats": [{"name": "Ann", "bot": null, "cards": 4, "packs": 1, "ready": false}, ...],
 "pack": [{"name": "Serra Angel", "sheet": "uncommon"}, ...],
 "pool": [...], "deck": null, "free_cards": ["Plains", "Island", "Swamp", "Mountain", "Forest"]}
```

- `stage` is `picking`, then `building`, and `done` when everybody has a deck.
- Nobody has to wait for the slowest player: who has picked passes the pack on, and it waits in front of the next one. While no
  pack is in front of a seat, its `pack` is `null`. `packs` says how many wait for each seat.
- `pick` is the number of the next card that this seat takes, and `null` when it has all its cards of this round. The next round
  begins when everybody has theirs.
- `revision` counts what this seat has done, so it doesn't change when others pick. Look again from time to time while you wait.
- `sheet` is mostly the rarity.
- Errors look as in a session: `stale`, `illegal`, `not_your_decision` while there is no pack, `unknown_seat`, `bad_request`.

To play, start a game or a match in the format `limited` with `draft.deck(seat)` for each player. Between the games of a match,
players can exchange any cards with their sideboard and add basic lands.

## Saving

`draft.record()` is the whole draft: the packs and everything that was done, in order. `Draft::from_record` goes on with it. It
holds everybody's cards, so a server keeps it to itself until the games are over.

## Sets

A set is data. The engine brings some with real cards, in `rules_cards::MAGIC_SETS` (with the feature `magic`):

| Code | Set | Packs |
|---|---|---|
| `fdn` | Foundations | 14 cards: 7 common, 3 uncommon, 1 rare or mythic rare, 2 of any rarity, 1 land |
| `blb` | Bloomburrow | The same, with basic lands |
| `m10` | Magic 2010 | 15 cards: 10 common, 3 uncommon, 1 rare or mythic rare, 1 basic land |

They hold names, rarities and ratings for the bots, and no texts or pictures. `tools/draft_sets.py` writes them, nobody edits them by hand. To add one,
add an entry with what is in its packs to that file and run it. Look up what was in the packs: many sets have something special,
such as a place for double-faced cards. Then `python3 tools/draft_sets.py --measure CODE` rates the cards, see [Bots](#bots).

Your own set or cube is the same kind of file:

```json
{"code": "cube", "name": "My cube", "single": true,
 "sheets": {"cards": ["Lightning Bolt", "Counterspell", "..."]},
 "pack": [{"cards": 15, "from": {"cards": 1}}]}
```

- `sheets` are groups of cards, with any names.
- `pack` lists the places in a pack. `{"cards": 3, "from": {"uncommon": 1}}` are three uncommons. `{"from": {"rare": 6, "mythic": 1}}`
  is one card, and in one of seven packs it is a mythic rare.
- With `single`, each card of the lists is there once in the whole draft. Otherwise every pack is made on its own.
- No pack has two cards with the same name.
- Cards that no deck of the format `limited` can have are refused: tokens, Attractions, sheets of stickers and cards for ante.
  Conspiracies are fine. Bots leave them in the sideboard.
- `ratings`, if it is there, says how good cards are for the bots: `{"Serra Angel": 8.5}`.

Foil cards and other versions of a card are not told apart, because they play the same.

## Bots

| Bot | How it drafts |
|---|---|
| `rules` | Takes the card that makes the best deck of two colours better. At first all colours count, later mostly those of its best cards |
| `random` | Takes any card, to compare others with |

Both build a deck with 23 cards besides lands, or 22 when the next one is worse than a land. They don't look at what others seem to take, and never play a third colour.

Their code knows no card by name. A `Judge` rates a card in one of two ways:

- The set has `ratings`. The tool measures them: bots draft at random, play about 12,800 games against each other, and then it
  looks which cards were in the decks that won. So they say what is good for these bots, and people may see it differently. About
  1 is a usual card, and a deck is better off without a card below -2.5. When the playing bot gets better, measure again.
- There is none, as with a set of your own. Then the `Judge` puts the card on an ordinary board, made of creatures from the same
  draft, and asks the [playing bot](BOTS.md) what it does there.

Measured on 2 January 2027, with four bots of each kind in every draft:

| Set | `rules` against `random` | `rules` with measured ratings against `rules` without them |
|---|---|---|
| Foundations | 85% of 640 games | 63% of 1,024 games |
| Bloomburrow | 93% | 69% |
| Magic 2010 | 91% | 63% |

`cargo run --release -p rules-draft --example measure -- SET.json` does the second comparison for any set.

For a bot of your own, implement `Drafter`. Give its seat no `bot`, and answer for it with `pick` and `set_deck`.
