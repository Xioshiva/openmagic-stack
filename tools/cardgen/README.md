# Card converter

Turns card data into definitions for the engine, in the format of
[docs/CARD_FORMAT.md](../../docs/CARD_FORMAT.md). It needs Python 3.9 or later and nothing else.

```sh
python3 convert.py cards.json --out ../../crates/cards/data/magic --failed failed.json
python3 check.py cards.json ../../crates/cards/data/magic
python3 missing.py failed.json > missing.md
cargo run -p rules-cards --features magic --bin card-list
cargo test -p rules-cards --features magic
```

`cards.json` is a JSON list of card objects with Scryfall's field names. It is not
part of this repository, because the card texts belong to Wizards of the Coast.
Download it yourself, and read the [terms](https://scryfall.com/docs/api) first.

- **A card is written only if every sentence was understood.** Everything else goes to `failed.json`
  with the part that was not understood. Never make a rule here that skips words.
- `check.py` compares the result with the text in other ways: numbers, targets, telling words.
  Look at every line it prints. The differences known to be harmless are "if able", reminder
  text of modular, "any number of" and the word "muster".
- `missing.py` ranks what is missing by the number of cards it blocks.
- The descriptions in the pack come from the definitions (`describe.py`), never from the printed text.

Files: `words.py` reads noun phrases ("another creature you control"), `effects.py` reads
instructions, `convert.py` reads whole cards, `output.py` writes the pack.
