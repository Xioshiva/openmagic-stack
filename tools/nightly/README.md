# Nightly game check

Plays thousands of random games with real cards and looks for crashes, freezes and very slow games.
It needs Python 3.9 or later, Rust, and Linux or macOS.

```sh
python3 tools/nightly/games.py                            # 3000 games, about an hour on four cores
python3 tools/nightly/games.py --games 100                # a short try
python3 tools/nightly/games.py replay commander 778006    # one game again, with every choice
```

It prints a short report and ends with 1 if there was a problem. Every problem comes with the command
that plays the same game again. **That works only with the same commit**, because the cards of a deck are
picked from all cards that there are.

| Kind | Games | What is checked |
|---|---|---|
| `commander` | 4 of 10 | random choices, two to six players, the checks of `crates/cards/tests/magic_commander.rs` after every choice |
| `guesses` | 1 of 10 | the same, and guesses about hidden cards |
| `decks` | 2 of 10 | random choices, two players, decks of random cards (`crates/cards/tests/magic.rs`) |
| `bots` | 3 of 10 | the `rules` bot for two to six players, played by `rules-cli` |

- Every game runs in a program of its own, so a full stack, too little memory (4 GB) or an endless loop ends
  only that game. Crashes at the same place are counted together.
- The programs are optimized, but built with Rust's debug assertions and overflow checks.
- The seeds come from the date (UTC), so every night plays new games. `--seed` sets the first one.
- A game is stopped after 120 seconds (`--freeze`). One choice over 3 seconds (`--wait`) or a whole game
  over 90 seconds (`--slow`) counts as very slow.
- A game of the bots that is stopped after turn 500 is no problem, but the report names it: with a Platinum
  Angel each, nobody can lose.
- After 90 minutes no more games are started (`--minutes`).
