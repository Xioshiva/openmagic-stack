# Changes

There are three numbers to look at:

- **The version of the engine**, such as 0.1.0. Before 1.0, a new second number can break programs in Rust.
- **The version of the messages**, a single number, for programs that talk JSON. It goes up only when a program that was
  written for the old messages could stop working. New fields, requests and kinds of decisions, options or events don't change
  it, so ignore what you don't know. `{"type": "hello"}` ([HOST.md](docs/HOST.md)), `version()` in JavaScript and
  `rules_session::MESSAGES` in Rust tell it.
- **Saved games** open in the same version of the engine. They are played again from the start, and if a card that has changed
  since makes a difference, they are refused and never played differently.

## Not released yet

Messages: version 1.

The first version. It is early: with this many cards, some are still wrong, and a report with a saved game helps the most
([how](CONTRIBUTING.md)).

- All cards that are, were or will soon be allowed in Vintage, 32,627 of them, with the formats, ban lists and ready-made
  decks that go with them.
- Games for two to six players, Commander, Brawl, Oathbreaker, and matches with sideboards.
- The engine from any language: `rules-cli serve`, a C library, and files for Python, C#, C and JavaScript.
- A list of everything that the messages contain, `docs/messages.d.ts`.
- The program and the library ready-made for Windows, macOS and Linux, and a package for browsers and Node, on the
  [releases](https://github.com/Xioshiva/openmagic-stack/releases).
- Booster draft: packs, picks and decks for up to eight seats, with bots that draft, for Foundations, Bloomburrow and Magic
  2010, and a tool for more sets. In Rust it is `crates/draft`, in other languages `start_draft`, and in JavaScript
  `DraftSession`. [How it works](docs/DRAFT.md).
- Two computer players to play against or to measure your own: one with sensible rules of thumb, and one that picks at random.

Not in it: joke cards that no format allows, cards that exist only in digital games, teams and tournaments.
[Rules coverage](docs/RULES_COVERAGE.md) has the rules that are missing or simplified.

For those who used the engine before the first version, this changed last:

- The bot `rules` is better with combat tricks, spells for the whole team and cards that draw: it attacks and blocks with its
  tricks in mind. Some of its choices take longer, up to a few tenths of a second on a large board.
- Questions say more: what a yes or no, a payment, a mode and a pick do ("Rhystic Study: draw a card?"), what kicker and
  other costs on top are, how many cards to discard, and which kinds can still be picked. Options of abilities have their
  whole cost ("{1}, {T}, sacrifice a creature"). Programs that remember an answer by the text of its question ask once more.
- Whoever chooses a source of damage, as for Circle of Protection: Red, can choose an emblem, too, and what an ability on
  the stack is from, even if it is gone. Such an option is an `object` that the view doesn't have.
- The order of triggers is only asked if it can make a difference, not for several that do exactly the same.
- The events `countered` and `did_not_resolve` have `source`, the permanent or card whose ability it was.
- `own_text` tells what an ability does also if something else gave it to the card, for the halves of Rooms, for emblems and for
  keywords such as equip. Entries of the stack have `modes`, the numbers of the chosen modes.
- The view says with `attacked` whether anything attacked in this combat. The automatic choice asks at every priority in
  combat.
- New requests that change nothing in the game: `payment` tells what automatic payment would tap, `foresee_fight` how a
  fight would end, and after the game `next_card` and `show_hand` show cards that were never played (`after` in updates).
- Saved games also open if some of their cards have changed, as long as that made no difference. To be sure of it, the `summary`
  of a record has a `sign`, a number for which cards are where.
- A new kind of decision, `instead_of_graveyard`: two or more effects put the same thing somewhere other than a graveyard, and
  its controller or owner chooses one, with `replacement` or `word`. Before, the engine took the first one. Bots answer it.
- Another one, `last_exiled`: the two cards of a melded creature went into exile, and its controller chooses which of them was
  the last. `which_next` can also offer players, for effects that do something for each of several targets.
  `instead_of_graveyard` also asks if a creature would be destroyed while something exiles it.
- Rules that were missing: an instant or sorcery that is legendary needs a legendary creature or planeswalker (205.4e), only
  the newest world stays (704.5k), a library is shuffled even if there is nothing to shuffle into it (701.24d), and a stolen
  spell or what it became goes back if the thief leaves the game (800.4a).
- For card files: `in_your_order` in `for_each`, and the trigger `blocked_by_many`. The event `blocker_added` is new.
- Bots count what ward costs before they aim at something. They use lands that search for others, count all the mana of lands
  that give more than one, and think for less time when there are many equal creatures.
- Bots block with as many creatures as it takes to survive an attack. Before, they gave up if it took more than two.
- Draft bots take cards by new ratings, which start from the public data of [17Lands](https://www.17lands.com/public_datasets)
  for Foundations and Bloomburrow. `ask_bot` in a draft goes by what wins for people. Sets and saved drafts can have `people`, sets
  also `credit`, and the answer `sets` has it too: show it if you show advice. Bots no longer take basic lands before other cards.
- Bots choose what to pay if a card leaves the choice, such as a creature or more mana. Before, they always took the first one.
- An endless loop is a draw also if it costs the life of somebody who can't lose.
- In Rust, `Game::hurry` makes playing out a copy faster.
- `rules-cli replay` tells what happened in a saved game.
- One command that leads through adding a new set, `tools/cards.py`.
- The package for browsers is 2.6 MB to download instead of 4.6 MB. It no longer holds the names of the functions inside.
- About three times as fast as at the start of 2027.
- The license is the MPL 2.0 from January 2, 2027 on. It was the GPL-3.0-or-later.
