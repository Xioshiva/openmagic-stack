# Card converter

Turns card data into definitions for the engine, in the format of
[docs/CARD_FORMAT.md](../../docs/CARD_FORMAT.md). It needs Python 3.9 or later and nothing else.

**To add a set or correct a card, use [tools/cards.py](../cards.py)**, which downloads what is needed and runs the programs of this folder
in the right order. [docs/NEW_SET.md](../../docs/NEW_SET.md) explains it. By hand, and for all cards, it goes like this:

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
Attractions need every print: `attraction_versions` of a card is the list of all its `attraction_lights`.

- **A card is written only if every sentence was understood.** Everything else goes to `failed.json`
  with the part that was not understood. Never make a rule here that skips words.
- `check.py` compares the result with the text in other ways: numbers, targets, telling words.
  Look at the lines it prints for cards that you added. Known to be harmless are targets that only
  reminder text mentions, "if ... would" (replacement effects) and "if this card is in your graveyard".
- `missing.py` ranks what is missing by the number of cards it blocks.
- The descriptions in the pack come from the definitions (`describe.py`), never from the printed text.

- **Cards by hand**: what only one card says stands in a file `hand_*.py`, line by line under the name of the card. The key is a
  checksum of the printed line (`by_hand.key`), so nothing is used for other words than it was written for. Short parts can
  be left in words, which are converted as usual.
- Cards with two faces keep the name of each face, as Scryfall gives it. Split cards also have the
  full name, "Fire // Ice".

| File | What it reads |
|---|---|
| `words.py` | noun phrases ("another creature you control") |
| `phrases.py` | numbers, "it", "that creature", "its controller" |
| `conditions.py`, `costs.py`, `triggers.py` | "if ...", costs, "whenever ..." |
| `effects.py`, `actions.py` | instructions, sentence by sentence |
| `becomes.py`, `tokens.py` | "a 3/3 blue Frog creature with flying", tokens |
| `keywords.py` | keyword abilities and keywords that are costs |
| `statics.py` | abilities that work all the time |
| `levels.py` | Classes, "LEVEL 2-6", "7+ \|", "To solve", "∞" |
| `curses.py` | Auras on players: "enchanted player", "whenever a creature attacks enchanted player" |
| `events.py` | "whenever ...", one thing after the other: countered, milled, tapped, attached, attacks with two creatures |
| `pairs.py` | "target creature you control fights target creature you don't control": two different targets in one sentence |
| `friends.py` | "for each player, choose friend or foe" |
| `spread.py` | counters on several things, "the top or bottom", "third from the top", "in any order" |
| `phasing.py` | Phasing in and out |
| `trading.py` | Exchanging control, "change the target" |
| `windows.py` | When something may be cast or activated, and by whom; parties |
| `merging.py` | Mutate, meld, and "from your graveyard using its ... ability" |
| `instead.py` | "exile it instead", "doesn't untap", counters |
| `itself.py` | how the card is cast and how it enters |
| `mana.py` | what mana can be spent on, mana in any combination, and mana of a colour that depends on something |
| `votes.py` | "each player votes for death or taxes", "for each death vote", and what counts votes |
| `everyone.py`, `keeping.py` | "each player ..." when it is not one effect: everybody does each step before the next one, and what everybody keeps ("an artifact, a creature, ... then sacrifices the rest") |
| `whochooses.py` | targets of somebody else's choice, "target player who controls more lands than you" |
| `seats.py` | "starting with you", "the player to your left", unspent mana |
| `opening.py` | "you may begin the game with ~ on the battlefield", "from your opening hand" |
| `kinds.py` | "a kind of counter on it", "for each kind of counter" |
| `past.py` | what happened this turn as a number: "for each creature that died under your control this turn" |
| `settled.py` | targets that are only chosen if a cost was paid: "if it was kicked, it also deals 4 damage to target player" |
| `titles.py` | the monarch, the initiative, dungeons, the Ring, day and night, commanders |
| `sums.py` | "7 minus the number of ...", "the difference", "their total power", counters of any kind |
| `aiming.py` | "becomes the target of a spell or ability", "that spell or ability" |
| `often.py` | wordings of often played cards that fit nowhere else: "untap up to three lands", "you may draw a card unless that player pays {1}", "enter untapped" |
| `chosen.py` | "choose a creature type", "the chosen color", "odd or even", "for as long as ..." |
| `chance.py` | coins and dice, with the tables below "roll a d20" |
| `counters.py` | energy and other counters on players, proliferate, moving and dividing counters |
| `players.py` | what players can and can't do, hand sizes, life totals, emblems, extra and skipped turns and steps, "until ~ leaves the battlefield", cards exiled with ~, abilities that work in the graveyard |
| `picking.py` | looking at and revealing cards, choosing among them and among permanents without a target, piles |
| `searching.py` | searches that say more than "put it into your hand, then shuffle", and the shuffling after them |
| `alike.py` | "with the same name as that card", "that share a creature type", "controlled by different players" |
| `digging.py` | "until you reveal a land card", searches of hand, graveyard and library, "then sacrifices the rest" |
| `thisway.py` | "destroyed this way", "the life lost this way": what the words before did |
| `landed.py` | "if you put it onto the battlefield this way", "if you don't cast it" |
| `samegroup.py` | nothing: it picks a group once when the text comes back to it ("destroy all creatures. They can't be regenerated") |
| `thisturn.py` | "if a creature died this turn", "last turn", "this combat", "the second time this turn" |
| `howcast.py` | "if {W} was spent to cast it", "if it was kicked", "as you cast this spell" |
| `foreach.py` | "for each creature you control, create ...", "for each opponent who doesn't ..." |
| `theirs.py` | "each player who controls a creature", "half their life", "cards in their hand" for each of several players |
| `piles.py` | "all creature cards from your graveyard", "that were put there this turn", "discard any number of cards" |
| `doing.py` | keyword actions as costs, "twice", "repeat this process" |
| `fighting.py` | who has to, can and can't attack and block |
| `damage.py` | damage that is prevented, doubled or dealt to something else |
| `amounts.py`, `again.py` | more tokens, counters and life, and abilities that trigger an additional time |
| `taps.py` | "whenever you tap a land for mana" |
| `protect.py` | "protection from each color", "hexproof from black", what doesn't remove an Aura, and what ignores hexproof |
| `same.py` | "the same is true for first strike, vigilance and lifelink", abilities that something has because another card has them |
| `chain.py` | "gains flying, becomes a Bird and has base power and toughness 4/4": several changes in one sentence |
| `making.py` | tokens with names, abilities in quotes and "it has ..." in the next sentence, Roles, several tokens at once |
| `handing.py` | "target opponent gains control of ~", "each player gains control of all creatures they own" |
| `losing.py`, `strength.py` | "loses flying", "can't have or gain", "double its power" |
| `prices.py` | "costs {1} less", "equip abilities cost ..." |
| `copying.py` | copies of spells, abilities and cards, changed targets, countered abilities, "prepared" |
| `casting.py` | "you may play that card this turn", "you may cast a spell from among them without paying its mana cost" |
| `permissions.py` | "you may cast creature spells from the top of your library", "you may pay {0} rather than pay the mana cost" |
| `hidden.py` | "exile the top card of your library face down", "you may look at that card", "put the exiled card into your hand" |
| `stickers.py` | tickets, "put a name sticker on ...", what counts stickers, and the sheets (`--stickers sheets.json`) |
| `attractions.py` | "open an Attraction", "visit", prizes, and dice until which something lasts |
| `tolls.py` | what it costs to attack and to block, and how many creatures can |
| `turns.py` | extra turns and combat phases, and what is different during them |
| `defending.py` | "defending player" and "attacking player" where no trigger says who that is |
| `battles.py`, `bands.py`, `rooms.py` | Battles, banding and attackers that become blocked, Rooms with their doors |
| `drawing.py` | "if you would draw a card, ... instead", "as you draw it" |
| `given.py`, `later.py` | what something gives to cards in the hand, graveyard or exile; suspend, foretell and plot |
| `decks.py`, `outside.py` | companions, cards from outside the game |
| `either.py`, `shown.py` | "put a counter on it or remove one from it", cards that somebody looks at or shows |
| `payments.py` | costs that are rarer than those in `costs.py` |
| `limits.py` | what can't happen to players and permanents for a while: a player's next turn, counters that can't be put on it, face-down permanents |
| `rare.py`, `odds.py`, `staples.py` | words of a single set, small groups that fit nowhere else, and cards that are played a lot |
| `by_hand.py`, `hand_*.py` | lines that are written by hand; `hand_cards.py` has the short words for them |
| `convert.py` | whole cards and their faces |
| `describe.py`, `output.py` | nothing: they write the description and the pack |
