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
| `{"type": "ask_bot", "bot": "rules"}` | Nothing. The answer is `draft_advice` with the `card` that this bot would take, or with a whole `deck` once all cards are taken. Who asks is a person, so it goes by [what is good for people](#what-is-good-for-people) |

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
such as a place for double-faced cards. Then rate the cards, see [Bots](#bots): `python3 tools/draft_sets.py --people CODE` if 17Lands
has the set, and after that `--measure CODE`.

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
- `ratings`, if it is there, says how good cards are for the bots: `{"Serra Angel": 8.5}`. `people` says the same for people, and
  `credit` who has to be named for it.

Foil cards and other versions of a card are not told apart, because they play the same.

## Bots

| Bot | How it drafts |
|---|---|
| `rules` | Takes the card that makes the best deck of two colours better. At first all colours count, later mostly those of its best cards |
| `random` | Takes any card, to compare others with |

Both build a deck with 23 cards besides lands, or 22 when the next one is worse than a land. They don't look at what others seem to take, and never play a third colour.

Their code knows no card by name. A `Judge` rates a card. About 1 is a usual card, and a deck is better off without one below -4.
For 2.4 more, a deck wins one more of 100 games with each copy of the card. The judge knows three kinds of ratings:

| Rating | Comes from | Who goes by it |
|---|---|---|
| `people` of the set | How people's drafts and games went | `ask_bot`, because a person asks |
| `ratings` of the set | The same as a start, and then about 24,000 games between bots | Bots |
| None, as with a set of your own | The judge puts the card on an ordinary board, made of creatures from the same draft, and asks the [playing bot](BOTS.md) what it does there | Both |

People and bots need different ratings, because the playing bot can't do everything that people can. It wastes cheap tricks, cards
that draw and mana creatures, and gets more out of large creatures that fly. Bots that draft by `people` win only 36% of their
games in Foundations against bots that draft by `ratings`, and 27% in Bloomburrow. But what people know is a good start: with
it, 2,000 games between bots say as much about the cards as about 5,000 without it.

### What is good for people

`tools/draft_people.py` works it out from the [public data sets](https://www.17lands.com/public_datasets) of
[17Lands](https://www.17lands.com), which records the drafts and games of its users. For Foundations and Bloomburrow it uses 1.5
million games. The data is under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), so name 17Lands where you use these
ratings: each of these sets has a `credit` that you can show. 17Lands has no part in this project. The data itself is not in the
repository. Magic 2010 is older than 17Lands, so it has no such ratings.

Win rates are easy to read wrongly, also [by 17Lands' own advice](https://blog.17lands.com/posts/using-win-rate-data/):

- The win rate of a card in the hand (GIH WR) is high for cards of long games, of strong colours and of good players, and low for
  cheap cards of quick decks. So the tool compares whole decks: how much more does one win for each copy of a card, given its other
  cards, how well its player does otherwise, their rank, and who begins.
- The win rate of a player is also made of the games that are looked at. Only players with at least 50 games count, or the result
  of a game would be known before.
- Hardly anybody plays a bad card, and who does has a reason. Cards that are played little are rated mostly by when good players
  take them, and how often they play them then.
- Players on 17Lands win 55% of their games, so what is good for them may be harder for others.

To test the way, it got only 60% of the drafts. On 540,000 other games the ratings then said about twice as much about who wins as
GIH WR, between 1.7 and 2.2 times.

### What is good for bots

The example `measure` lets bots draft 1,500 times, each with its own opinion of the cards, and play 24,000 games. Then it looks which
cards were in the decks that won. Each card is as good as `people` says until the games say something else. If a set has no
`people`, it starts from what the judge works out by itself. That rule was fitted to the ratings of Foundations and Bloomburrow, and
with it bots win 62% of their games in Magic 2010 against bots with the rule that was there before. When the playing bot gets
better, measure again.

Measured on 2 January 2027, with four bots of each kind in every draft:

| Set | `rules` against `random` | `rules` with measured ratings against `rules` without them | `rules` against `rules` before it started from 17Lands |
|---|---|---|---|
| Foundations | 90% of 640 games | 69% of 1,024 games | 57% of 3,200 games |
| Bloomburrow | 94% | 67% | 58% |
| Magic 2010 | 95% | 65% | 65% |

`cargo run --release -p rules-draft --example measure -- SET.json` does the second comparison for any set.

For a bot of your own, implement `Drafter`. Give its seat no `bot`, and answer for it with `pick` and `set_deck`.
