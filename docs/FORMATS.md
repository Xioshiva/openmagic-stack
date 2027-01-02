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

With `"commander": true` every deck needs a commander, or two that can lead a deck together.
They count for `min_main` and `max_main`, and all cards must fit their colours. `leaders` says
which cards these are:

| `leaders` | Who leads the deck |
|---|---|
| `commander` (if left out) | a legendary creature, or two cards with partner and its variants, a Background or a Doctor |
| `brawl` | planeswalkers as well. Without colours, the deck may have basic lands of one type |
| `oathbreaker` | a planeswalker together with an instant or sorcery, its signature spell. That one can only be cast while its owner controls the planeswalker, and always goes back to the command zone |

Cards that say so can be there in greater numbers than `max_copies`.

`"conspiracies": true` allows conspiracies in the sideboard, where they don't count for its size.

An Attraction deck (`attractions`) needs at least `min_attractions` cards. In formats with
`max_copies`, all of them must have different names.

Whoever plays with stickers brings at least `min_stickers` sheets of them, all different, and at most
`max_stickers`. The game chooses three of them at random if there are more.

Between the games of a [match](SESSION.md#matches), players change their deck with the cards of their
sideboard, and `check_sideboarding` looks at the result: the same cards as before, and still a legal deck. Of
`free_cards` everybody can take as many as they like then, as basic lands in `limited`. Formats with commanders
have no sideboards and no matches.

`restricted` are cards of which a deck can only have one, and `banned_companions` those that may be
in a deck but not beside it. `allowed` is a short list of the only cards that a format has; a long one
is a `pool`, see below. Of the numbers in `config`, `multiplayer_life` counts instead of
`starting_life` with more than two players, and `commander_damage` 0 switches that rule off.

Built in: `sixty_card` (at least 60 cards, sideboard up to 15, up to four copies),
`commander` (100 cards with the commander, one copy of each, 40 life), `limited` (at least 40
cards, with everything else in the sideboard, as after a draft), all three for two to six players,
and `open` (any known cards, for tests).

## The formats of real cards

They are data, in `crates/cards/data/magic`:

| File | In Rust | What is in it |
|---|---|---|
| `formats.json` | `rules_cards::MAGIC_FORMATS` | a list of `DeckRules` with the banned and restricted cards |
| `pools.txt` | `rules_cards::MAGIC_POOLS` | which cards belong to which format |
| `decks.txt` | `rules_cards::MAGIC_DECKS` | ready-made decks, at least three for each format |

```rust
let formats = rules_formats::formats(MAGIC_FORMATS, MAGIC_POOLS)?; // and the built in ones
let decks = formats[0].ready_decks(MAGIC_DECKS, &db);              // (name, text list) of those that fit
```

| Id | Deck | Life | Cards |
|---|---|---|---|
| `commander` | 100 with the commander, one of each | 40 | all, also those of the starter set |
| `standard`, `pioneer`, `modern` | 60 or more, up to four of each, sideboard of 15 | 20 | of the sets in the format |
| `legacy`, `vintage` | the same. In Vintage some cards are restricted instead of banned | 20 | all |
| `pauper` | the same | 20 | that were printed as commons |
| `brawl` | 100 with the commander, one of each | 25, or 30 with more than two players | those on Arena |
| `standard_brawl` | 60 with the commander, one of each | like `brawl` | of the sets in Standard |
| `oathbreaker` | 60 with both leaders, one of each | 20 | all |

All are for two to six players here, also those that tournaments only know for two. Not there:
Alchemy and Historic, which have cards that only exist on Arena, and formats with a deck for the
whole table or for a team, such as Planechase or Two-Headed Giant.

**Bringing them up to date** after a new set or an announcement of bans:

```sh
python3 tools/formats/update.py              # or with a file of Scryfall's card objects
cargo test -p rules-formats
```

It writes `pools.txt` and the lists of banned and restricted cards, and prints every change. The test
tells which ready-made decks are not allowed any more. Cards that the engine refuses in every format
because of what they are, such as conspiracies and cards for ante, are not in the lists. The
sources are Scryfall's legalities. On January 1, 2027, they agreed with the lists on
https://magic.wizards.com/en/banned-restricted-list, apart from bans that only count in Arena's
games with one win, and two cards in Brawl that only Scryfall has as banned.

**A text with pools** begins with a line that gives each pool a letter, and `*` means every card in the
text. The other lines are sorted by name and have the letters of a card, or `-`, and its name:

```
best=b every=*
b Forest
- Island
```

## Who leads the deck

`format.with_leaders(&deck, &db)` gives the deck once with each card that can lead it. What the list
says comes first, and then those whose colours fit the most cards. Interfaces can offer them to a player
whose list doesn't name a commander.

## Text lists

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

## Finding cards

For card lists and deck builders, `CardIndex` finds cards by name, types, text, colours, cost and
format, and gives one page of them at a time:

```rust
let mut index = CardIndex::new(db);                 // an Arc<CardDb>
let goblins = CardSearch { words: "goblin".into(), colors: Some(vec![Color::R]), ..Default::default() };
let found = index.find(&goblins, &formats)?;        // found.total, found.cards[0].name
```

A search is plain data. A card has to fit everything that it says, and what is left out doesn't
matter:

| Field | Which cards it finds |
|---|---|
| `words` | each word is in the name, the types or the text. Cards with all of them in the name come first |
| `name`, `text` | the same, only in the name or only in the text |
| `types` | with all of these on one face: `["legendary", "creature", "goblin"]` |
| `colors` | with these colours, `["R", "G"]`. `[]` are the colourless cards |
| `color_match` | how `colors` is meant: `all` of them and maybe more (if left out), `any` of them, `only` these or fewer, `exactly` these |
| `identity` | that fit a commander with these colours |
| `min_mana_value`, `max_mana_value` | that cost this much |
| `format` | that decks of the format with this id can have |
| `leader` | `true`: that can lead a deck, in this format or else in Commander |
| `skip`, `limit` | the page: how many to leave out at the start, and how many to give at most (50 if left out) |

- Capitals and accents don't matter. `"draw 2"` in quotes stands together.
- The text is the engine's own, not that of the printed card. Outside quotes it understands common
  words of printed cards: `draws two cards` finds `draw 2`.
- The answer has the number of all cards that fit in `total`, and in `cards` for each one on the page
  `name`, `cost`, `types`, `stats` (such as `3/3`), `text`, `colors`, `identity` and `mana_value`. For
  everything else there is `CardDb::read`.
- Tokens are not among them.
- Before the first search, every definition has to be read once, which takes about a second with all
  cards. `index.read(1000)` reads some of them and returns how many are left, so that a program can go on
  in between.

## Ready-made decks

Decks of real cards are in `decks.txt`, see above: a line `== Name` before each list. Those for the
formats with the most cards stand first, so that the decks made for a format come before those that are
only allowed there. Those without a commander have a sideboard of 15 cards, for [matches](SESSION.md#matches).
A test checks that each is legal somewhere. `crates/cards/decks` holds the lists of starter cards, at the moment four
Commander decks. A new `.txt` file there is picked up without code changes: every program
finds it in `rules_cards::DECKS` as name and text, and a test checks that it is legal.

```sh
cargo run -p rules-cli -- formats
cargo run -p rules-cli -- --format modern --deck "Blue: merfolk" --against my-list.txt
cargo run -p rules-cli -- --deck commander-life --against commander-rot --players 4
```

## In JavaScript

The browser loads the same files and passes them on (`docs/SESSION.md` has the rest):

```js
useCards(tokens + cards)
useFormats(formatsJson, poolsText)   // without arguments only the built in ones
JSON.parse(formats())                // everything about each, to show what it asks for
JSON.parse(readyDecks(decksText, 'modern'))       // [{"name", "list"}]
JSON.parse(withLeaders('commander', deckJson))    // [{"deck", "list"}], the likeliest first
JSON.parse(searchCards('{"words": "goblin", "colors": ["R"]}'))   // {"total", "cards": [{"name", ...}]}
prepareSearch(1000)                  // how many cards are left to read for it
```
