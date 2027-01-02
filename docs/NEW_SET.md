# Adding a new Magic set

This is a guide for an AI agent, or a person, who has never seen this project. It leads from "a set came out" to a
finished pull request. One command does what it can by itself and says what comes next:

```sh
python3 tools/cards.py set blb        # the code of the set on scryfall.com, more than one if it has Commander decks
```

Run it again after each step, until it says that everything is done. It needs Python 3.9, Rust and the network. Most
cards are converted by themselves, and the rest of the work is checking them. Previews are fine too: the command only
looks at the cards that are public so far, and a later run adds the new ones and corrects texts that have changed.

`python3 tools/cards.py` lists its other commands.

## How cards work here

A card is a piece of JSON that says what it does, in the words of [CARD_FORMAT.md](CARD_FORMAT.md). The engine knows no
card by name. `tools/cardgen` reads the printed text of each card and writes that JSON into
`crates/cards/data/magic/cards.jsonl`. A card gets in only if **every** sentence was understood, so nothing is ever left
out quietly. Nobody edits `cards.jsonl` by hand: the next conversion would undo it.

**Never put printed text, rules text, art or logos into the repository**, also not in comments, tests or the pull request.
They belong to Wizards of the Coast. Names, and definitions and descriptions in our own words, are fine.

## Lines by hand

What the converter did not understand is written by hand, one line of a card at a time.

1. `cards.py lines "CARD"` prints every line with its key, and what was not understood.
2. Look for a card that does something similar. `cards.py like 'REGEX'` searches all definitions, for example
   `like '"discards_one"'`, and `cards.py def "CARD"` prints one. With more than 32,000 cards there nearly always is one.
3. Write the line into `tools/cardgen/hand_CODE.py`, a new file for the set:

   ```python
   """Name of the Set, lines that are written by hand. See by_hand.py."""
   from hand_cards import *  # noqa: F403

   CARDS = {
       "Name of the Card": {"f57919": [when({"enters": "this"}, {"draw": {"count": 2}})]},
   }
   ```

   The key is the one that `lines` printed. For a permanent, the value is a list of abilities. For an instant or sorcery
   it is the effect, `body(...)`. The short words `when`, `body`, `CREATURE`, `YOURS` and so on are at the top of
   `hand_cards.py`, which has thousands of examples. Effects may also be left in words, which are converted as usual.
4. Run `cards.py set CODE` again.

If many cards of the set share a wording, teach the converter instead: `tools/cardgen/README.md` says which file reads
what. Then look at `cards.py changed HEAD` after `cards.py all`: no old card may have changed without a reason.

## Playing the cards

Reading a definition is not enough. Of 240 definitions that looked right, 34 were wrong as soon as they were played. So
each card with an ability of its own gets a *scene*: a small game in a text file. `crates/cards/tests/scenes/README.md`
explains the few words that there are.

1. The command writes a first scene for each card that has none, and says where. Change them: every sentence of the card
   has to happen once, also what must **not** work (`not a CARD`), the answer "No", and the turn after it if something
   lasts. Cheap cards that are needed for it can simply be put into a hand or onto the battlefield.
2. `cards.py play FILE` plays them and prints every question, choice and event. It takes a few seconds.
3. `cards.py words "CARD"` prints the card with its official rulings. Go through it one sentence at a time and compare it
   with what happened. The rulings say what people get wrong.
4. If something is wrong, correct the line by hand (a line can be written by hand even if it was understood),
   run `cards.py again "CARD"`, and play again.
5. `cards.py keep FILE` adds the scenes to the repository, with the states that they lead to. Read them in `git diff`.

Look twice at "it", "that card" and "this way" after something else was moved, at "may" and "if you do", at "instead", at
who chooses, and at how long something lasts.

## When the engine lacks something

Most sets bring one or two new mechanics. Many only need words that are there already. A keyword that stands for an ability
is one entry in `crates/core/src/keywords.json`, with a description in our own words.

If nothing in CARD_FORMAT.md can say it, the engine needs a new general word, never code for one card:

1. Add it to the enum in `crates/core/src/card.rs` (`Effect`, `Filter`, `Condition`, `Value`, `Trigger`, ...).
   `cards.py enum Effect` prints what is there.
2. Run `cargo check --workspace`. The compiler names every place that has to know about it: what it does, what it looks at
   (`layers.rs`), how bots value it (`crates/bots/src/value.rs`).
3. Write a test in `crates/core/tests/rules` that names the rule, such as `rule 702.179b`. The rules are at
   [magic.wizards.com/en/rules](https://magic.wizards.com/en/rules): use the edition that came with the set.
4. Add a sentence to CARD_FORMAT.md and words for the description to `tools/cardgen/describe.py`.
5. A new question for players also needs a line in `docs/SESSION.md`, and the bots have to answer it.

[ARCHITECTURE.md](ARCHITECTURE.md) has the map of the engine. Nothing in the core may wait, read files or use chance
outside `Game`, or games could not be saved and played again.

## The pull request

`cards.py test CODE` runs what the cards touch: the scenes, the pack, and 100 random games with the new cards. Before the
pull request, run `cargo fmt` and `cargo clippy --workspace --all-targets -- -D warnings` too if you changed Rust code.

Say in the pull request how many cards there are, which were written by hand, what is new in the engine, and **every card
that you are not sure about**. An honest doubt is worth more than a card that looks finished.

On the day of the release, run `cards.py set CODE` and `cards.py lists CODE` once more: until then the new cards are not
allowed in any format. After bans, and when sets leave a format, `tools/formats/update.py` needs the data of all cards.
