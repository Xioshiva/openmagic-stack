# Deck formats

`crates/formats` holds decks and formats. A format decides which decks are
allowed, how many people play and which numbers the game starts with.

Most formats only need `DeckRules`, which is data:

```json
{
  "id": "mini",
  "name": "Mini",
  "min_main": 40,
  "max_sideboard": 10,
  "max_copies": 2,
  "banned": ["Ember Bolt"],
  "config": {"starting_life": 15}
}
```

Left out limits do not apply. `max_copies` counts main deck and sideboard
together and does not apply to basic lands. For anything else, implement the
`Format` trait.

With `"commander": true` every deck needs a legendary creature as its commander, or two
that can lead a deck together: with partner and its variants, a Background or a Doctor.
They count for `min_main` and `max_main`, and all cards must fit their colours.
Cards that say so can be there in greater numbers than `max_copies`.

`"conspiracies": true` allows conspiracies in the sideboard, where they don't count for its size.

An Attraction deck (`attractions`) needs at least `min_attractions` cards. In formats with
`max_copies`, all of them must have different names.

Whoever plays with stickers brings at least `min_stickers` sheets of them, all different, and at most
`max_stickers`. The game chooses three of them at random if there are more.

Built in: `sixty_card` (at least 60 cards, sideboard up to 15, up to four copies),
`commander` (two to six players, 100 cards with the commander, one copy of each, 40
life), `limited` (at least 40 cards, with everything else in the sideboard, as after a
draft) and `open` (any known cards, for tests).

`Deck` also reads and writes text lists:

```
24 Forest
4 Timber Bear

Sideboard
2 Ember Bolt
```

The other sections are `Commander`, `Companion`, `Stickers` (the names of the sheets) and `Attractions`; an Attraction can say which numbers are lit up, as in
`1 Name (2, 6)`.

A commander stands before the other cards:

```
Commander
1 Sister Oriane, Lifekeeper

Deck
50 Forest
...
```

## Lists from elsewhere

`import(text, &db)` reads lists as Moxfield, Archidekt, MTGTop8, MTGGoldfish, Deckstats, TappedOut,
Arena and Magic Online write them: with set codes, collector numbers, foil marks, tags, categories and
headings. In JavaScript it is `importDeck(text)`. It doesn't load anything from the internet.

| Field | What is in it |
|---|---|
| `deck` | the deck, with the names that the cards have here. Equal cards of different sets are one entry |
| `list` | the same deck as a text list, to show it or to send it to a server |
| `name` | what the deck is called, if the list says so (Arena does) |
| `unknown` | cards that are not in the database. They are in the deck, too, so `check` reports them |
| `notes` | for people: what was guessed and what was left out |

- Accents, capitals and the sign between two faces don't matter: `Lim-Dul's Vault` and `Fire/Ice` are found.
- Maybeboards and tokens are left out. A companion goes into the sideboard.
- If nothing but an empty line stands between 40 or more cards and up to 15 others, those are the sideboard.
- If 100 cards have no commander, it takes the one or two cards of the sideboard, or those at the beginning
  or the end of the list, or the only card in the list that has all its colours. A note says so.

## Ready-made decks

`crates/cards/decks` holds text lists that come with the cards, at the moment four
Commander decks. A new `.txt` file there is picked up without code changes: every program
finds it in `rules_cards::DECKS` as name and text, and a test checks that it is legal.

```sh
cargo run -p rules-cli -- --deck commander-life --against commander-rot --players 4
```
