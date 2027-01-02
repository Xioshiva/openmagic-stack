# Scenes

Small games with real cards, written as text. Each one is played by the test
`scenes` (in `tests/rules/scenes.rs`), and must lead to the states that are
written in it. They are the quickest way to try out a card, and every scene
that showed something worth keeping stays here.

```
== Hofri Ghostforge
A: Hofri Ghostforge; Grizzly Bears
Ah: Murder; Murder
cr Murder : Grizzly Bears
s
| turn 1, PrecombatMain, Player 1
| …
```

To play the scenes that have a word in their title, and read what happens:

```
SCENE=Hofri cargo test -p rules-cards --features magic --test rules scenes -- --nocapture
```

## Trying out a card

The quick way is `python3 tools/cards.py play FILE`, which plays the scenes of a file and shows what happens, and
`keep FILE`, which adds them here. [docs/NEW_SET.md](../../../../docs/NEW_SET.md) explains both. The long way:

Do this with every new or changed card before it goes to main.

1. Write a scene for it into a file of your own, without the lines that begin
   with `|`. Let every sentence of the card happen once, also the ones that
   must do nothing: a wrong target (`not c …`), the other player's turn, the
   choice "No". A card with "the next turn" or "until" needs a `t 3`.
2. Play it. This tells every question, every choice and the state at each `s`:

   ```
   SCENES=/tmp/mine.txt cargo test -p rules-cards --features magic --test rules scenes -- --nocapture
   ```

   The pack in `crates/cards/data/magic` is what is played, so convert the card
   and copy the pack first (`tools/cardgen/README.md`).
3. Compare it with the card's text, one sentence at a time, and only then look
   at the definition.
4. If the scene shows something that could break again, move it into the file
   for its first letter. `SCENES_WRITE=1` in place of `SCENES=…` fills in the
   states of all scenes. **Read them**: the test only keeps what the game does
   now, it can't know whether that is right. The same goes for a scene that
   changed.

What was wrong most often, in about 240 cards that were tried out:

- "it", "that card" and "this way" meant something else, because an effect in
  between had moved other objects. Keep them with `pick` and ask for `picked`.
- The wrong player chose, or an effect looked at the wrong player's cards.
- An effect lasted too long or too short, or counted later changes.
- "May" and "if you do" were missing, or asked when nothing could be done.
- A trigger saw its own cause, or saw it once for each card and not once.

## How a game begins

It is the first main phase of player A. Everybody has eight of each basic land
on the battlefield and a library of 30 Wastes, and begins with these:

| Line | |
|---|---|
| `A: Shivan Dragon; Opal Mox` | On the battlefield of player A (B, C and D for the others). |
| `Ah:` `Ag:` `Al:` `As:` `Ac:` | In the hand, the graveyard, on top of the library (first card on top), in the sideboard, as commanders. |
| `An: 5` | The life of player A. |
| `Aa: …`, `Ak: …` | The Attractions and the sticker sheets of player A. |
| `players 3` | How many players there are, if not two. |
| `bare` | Nobody has lands. |
| `whole` | The rules of Commander, also without commanders. |
| `seed 7` | Other luck. |

## What happens

| Line | |
|---|---|
| `c Shock : Grizzly Bears` | Cast a spell or play a land, pay for it, and give these answers to what is asked. More than one answer: `c Fireball : 3 \| B`. |
| `a Prodigal Sorcerer : B` | Use an ability, in the same way. |
| `c Clone #1`, `a Karn #2` | The second way to cast it, the third ability, if there are more. |
| `a Exalted Angel` | Turn it face up, when it is face down. `c Exalted Angel #1` casts it that way. |
| `cr …`, `ar …` | The same, and then everything on the stack resolves. |
| `x Yes`, `x Grizzly Bears \| Done` | Answers to what is asked now. |
| `r`, `r1` | Everything on the stack resolves, or only its top. |
| `f` | The same as `r`, with the first answer to every question. |
| `p` | Pass priority. |
| `t 3`, `t 3 end` | Go on to the main phase, or another step, of turn 3: `upkeep`, `draw`, `combat`, `attackers`, `blockers`, `postcombat`, `end`. Nobody attacks on the way. |
| `atk Hill Giant; Craw Wurm > B \| Shivan Dragon > C` | Attack with these, if need be these players or permanents. |
| `blk Grizzly Bears > Hill Giant` | Block. |
| `not c Shock`, `not a …`, `not atk …`, `not blk …` | This can't be done now. |
| `leave B` | This player gives up and leaves the game. |
| `s` | Here the state of the game is written down, also mana that is left over. |

An answer is `Yes`, `No`, `Done`, a number, the letter of a player, the name of
a card, any part of what the option says, or `#2` for the third option.
