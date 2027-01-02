# Bots

| Name | What it does |
|---|---|
| `rules` (`RuleBot`) | Sensible rules of thumb |
| `random` (`RandomBot`) | Any legal option. Finds engine bugs |

```sh
cargo run --release -p rules-cli -- play                      # you against the rules bot
cargo run --release -p rules-cli -- selfplay 400 --b random   # rules against random
cargo run --release -p rules-cli -- selfplay 400 --deck commander-life --against my-list.txt
cargo run --release -p rules-cli -- selfplay 400 --format modern
```

`selfplay` plays every deck pairing with each side going first, on all processor
cores. It reports win rates with their 95% range, how games were lost, and their
length. `--deck` is the deck of the first bot and `--against` that of the second.
With `--format`, a bot without a deck plays all ready-made decks of the format. `--json` prints it for other programs. The same `--seed` gives the same games.

## How the rules bot thinks

It reads the `PlayerView` and the card definitions, which are public. It never sees
hidden cards and never looks at card names, so new cards work without changes here.

- `value.rs` puts a number on creatures, cards and effects, from the card format's building blocks.
- `mana.rs` knows what lands give, also those that give more with others around, and which colours are missing.
- `combat.rs` plays out fights. It assumes that the defender blocks well, and counts
  what the opponent's next attack would cost. With several opponents it attacks the one where it
  gains most, rather somebody with strong creatures, and the next player if all are the same.
- `tricks.rs` knows what the cards in its hand and its abilities could do in the middle of a fight, and tells `combat.rs`.
- `rule_based.rs` turns this into choices: which spells are worth most for the
  mana, when to use them, and what to aim at.

Cards are kept for when they count. Damage is for creatures until the opponent has little
life left. Tricks and regeneration save one of its own creatures that is about to die, decide a
fight, or win the game. A creature that it has for one turn attacks.

It attacks and blocks with its own tricks in mind, also where that would be bad without them. All that a spell
does to creatures for the turn is worked out together, in the fights that it changes. A sorcery that makes
creatures larger, keeps blockers away or borrows a creature is worth as much as it makes the attack of this turn better.
A trick in its own turn must be worth more than the creature that it couldn't cast after combat then.

A card costs something, so a spell has to do more than a trifle. One that is cast from the graveyard costs only its
mana. What it discards to pay for something is what it wants least, such as a land too many.

On an ordinary computer a choice takes less than 0.1 milliseconds on average. Before an attack with ten creatures on
each side and many ways to change it, one choice can take a few tenths of a second.

Ward is a part of the price. Before it aims at something, the bot counts the mana, life or cards that
ward will cost after the spell or ability itself is paid for. What it can't pay for is no target, and
what costs more than it gains isn't either.

A land that is given up to search for another one is used at once if that mana pays for a card in hand, otherwise
at the end of the opponent's turn. Lands that enter tapped, or that cost life to enter untapped, are judged the same way.
A card that is a land on its other side is played as one while there are fewer than three lands.

It always takes the first turn if it may choose, and keeps its deck between the games of a match.

It does not plan ahead beyond the opponent's next attack, guess what the opponent
holds, or play around tricks of others. An effect that `value.rs` does not list counts as slightly good.

## Your own bot in Rust

Implement `Agent`. The whole job is to pick an option by its number.

```rust
struct FirstOption;

impl Agent for FirstOption {
    fn choose(&mut self, view: &PlayerView, decision: &Decision) -> usize {
        0
    }
}
```

`play` runs a game between any agents. A bot that searches ahead can also hold a
`Game`: `Game::guess_hidden` makes a copy with the hidden cards shuffled, which it can
play out without cheating. That copy still has the real cards of the other decks.
`Game::guess_decks` takes a guess of those as well, for a bot that only knows
what it has seen.
`Game::hurry` makes playing out a copy faster: you say at which moments nobody would
do anything, and the copy doesn't look for legal choices there.

## Your own bot in any language

Name a program with `cmd:`. It is started once per game, reads one line of JSON per
decision from standard input, and answers with one line: the number of an option.

```python
import json, sys

for line in sys.stdin:
    message = json.loads(line)
    # message["question"]: what is asked, as text
    # message["options"]: every legal option as text
    # message["events"]: what this player saw happen since the last message, as texts
    # message["view"]: all that this player may see; the options as data
    #                  are in message["view"]["decision"]["options"]
    if not message["options"]:  # the game is over
        print(message["view"]["result"], file=sys.stderr)
        break
    print(0, flush=True)
```

```sh
cargo run --release -p rules-cli -- selfplay 100 --a "cmd:python3 my_bot.py" --b rules
```

A program may also answer with `rules` or `random`. Then that bot takes this decision.

This is also the way in for machine learning. The last message
of a game has no options and holds the result. The program then has five seconds to
save what it learned. `selfplay --json` scores it.

## Language models

[openmagic-stack-agent](https://github.com/Xioshiva/openmagic-stack-agent) lets Claude and other AI agents play, in the terminal program and in the browser.
