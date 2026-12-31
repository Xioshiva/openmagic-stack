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

Built in: `sixty_card` (at least 60 cards, sideboard up to 15, up to four copies)
and `open` (any known cards, for tests).

`Deck` also reads and writes text lists:

```
24 Forest
4 Timber Bear

Sideboard
2 Ember Bolt
```
