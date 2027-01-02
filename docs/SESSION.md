# Sessions

**Not writing in Rust or JavaScript?** [HOST.md](HOST.md) shows how to send these messages from any language.
[messages.d.ts](messages.d.ts) lists everything that is in them.

`crates/session` runs one game for several seats, or a [match](#matches) of several games. Use it
when you build an interface or a server; use `rules-core` directly when you only need the rules.

It adds to the core: decks checked against a format, JSON messages, texts for
every option and event, protection against late or doubled answers, and records
for saves and replays.

```rust
let mut s = Session::start(db, &DeckRules::sixty_card(), seats, seed)?;
let reply: String = s.handle_json(PlayerId(0), r#"{"type": "look"}"#);
```

`start_with` also takes who goes first, such as the loser of the game before. It is random otherwise.

The session trusts you about the seat. A server must decide which seat a
connection belongs to; the messages themselves do not say it. It never pushes
anything, so after an action, call `update` for the other seats and send it to them.

## Requests

| JSON | Meaning |
|---|---|
| `{"type": "look", "seen": 0}` | Send me the game |
| `{"type": "choose", "revision": 12, "option": 3, "seen": 40}` | I pick this option |
| `{"type": "take_back", "revision": 12}` | Undo the spell or ability I am announcing, or my latest early tap for mana |
| `{"type": "foresee_fight", "revision": 12, "plan": []}` | How would this fight end? Changes nothing, see [below](#how-a-fight-would-end) |
| `{"type": "concede"}` | I give up, at any time. With more than two players the others go on |
| `{"type": "sideboard"}`, `{"type": "concede_match"}` | Only in [matches](#matches) |
| `{"type": "next_card"}`, `{"type": "show_hand"}` | Only [after the game](#after-the-game) |

`revision` is the one from the update you are answering. `seen` is the number of
events you already have, and 0 if left out.

## Answers

An update, for requests that worked:

```json
{
  "type": "update",
  "seat": 0,
  "revision": 13,
  "names": ["Ann", "Ben"],
  "events": [{"text": "Player 1 draws a card", "event": {"type": "drew", "player": 0, "card": 121}}],
  "seen": 41,
  "view": {"turn": 1, "step": "precombat_main", "hand": [], "waiting_for": 0, "result": null},
  "decision": {
    "kind": "priority",
    "question": "What do you do?",
    "options": [{"index": 0, "text": "Pass", "choice": "pass"}]
  },
  "can_take_back": false
}
```

(`view` is shortened here. It is the `PlayerView` of the core.)

- `decision` is `null` unless this seat has to decide. `view.waiting_for` says who does. `question` says in plain English what is asked.
  With `acts_for` this seat decides for that player, whom it controls for now: the options are about that player's cards, and
  their hand is in `view.looking_at`. `view.players[].controlled_by` tells everybody.
- `events` are what happened since `seen`, for logs, animations and sound. Ids of
  cards in other players' hands and libraries are `null`.
- `can_take_back` tells whether `take_back` works now: while a spell or ability is being announced or paid for, and with
  priority after `tap_for_mana`. Lands that were tapped early can be taken back one after the other, the last one first,
  until the player does anything else. What such an ability did besides, such as damage from the land, is undone too. It
  is not possible once it has triggered something, was random or showed somebody a card, and then not for the earlier
  taps either.
- `view.players[].mana` is their unspent mana and `mana_leaves` the part of it that is lost if the step or phase ends
  now. Mana that something keeps, or turns into other mana instead, is not in it.
- `view.result` is set when the game is over.
- `card` is the number of the definition: its place in `cardNames()`, plus 268435456 (2^28) for its second
  face, such as the back. So `card % 268435456` is the card itself. If that is 268435392 or more, it is no card but comes from
  the rules, such as a face-down card, an emblem or the monarch. No list has those; their name, types and text are in
  the view. `isBuiltIn(card)` tells in the browser, `CardId::is_built_in` in Rust.
- Cards, `view.stack` and `view.announcing` have a `text` that says what they do. `known_as` of a face-down
  card says what it really is, for players who may know. For an ability, `own_text` is only the part about that ability. If
  something else gave it to the card, such as an Aura, a spell or an emblem, it is what that says about it, and for a keyword
  it is what the keyword means. It is missing if it is not clear which part that is, or if what gave it is face down.
- `modes` are the chosen modes, counted from 0 as the card lists them: of a spell or ability on the stack, where they are left
  out if it has none, and of the one that is being announced.
- When several triggers wait (`order_triggers`), the text of each option holds the same part, and what the trigger is
  about: "Trigger of Dawn Herald #12 about River Otter #31: Gain 1 life whenever another creature enters." `may` and
  `may_pay` have `"triggered": true` if a triggered ability asks.
- `view.sideboard` has the player's own cards outside the game, and `view.players[].sideboard_size` tells everybody how
  many each player has, if any.
- `view.players[].command` holds the cards in the command zone, `commanders` how often each commander
  was cast and what combat damage it dealt to each player. `companion` is the card that they can still put into their hand.
- `view.attacked` is `true` from the moment that something attacks to the end of that combat, also when all attackers in
  `view.combat` are gone, and missing otherwise.
- `view.within` is missing except during a game within the game (Shahrazad): it says how deep that is, and the view, the
  question and the options are about that game then. `concede` only gives up that one. The events `subgame_began` and
  `subgame_ended` are its start and end.
- `view.players[].ante` holds the cards that are at stake, if the game is played for ante (`"ante": true` in the
  configuration).
- `view.may_play` lists cards that may be played from exile and other unusual places, and whether that is free.

## After the game

Once `view.result` is set, players can see what would have come next. `next_card` turns up the next card of the
seat's own library, as if it drew it, as often as there are cards. Only that seat sees them, until it sends
`show_hand`: from then on everybody sees its hand and all cards that it turns up. Before the end both are `illegal`.
They change neither the game nor its record, and somebody who left the game early can use them too. Updates then have
one more field, with an entry for each seat:

```json
"after": [
  {"hand": [12, 40], "next": [7], "left": 51, "shown": false},
  {"left": 49, "shown": false}
]
```

`hand` and `next` are numbers of cards like `card`. They are missing for seats that have not shown them. `left` is how
many cards are still in the library after those, and `shown` whether everybody sees them. A bot can be asked at once:
send `show_hand` for its seat.

## Matches

A `Match` runs games between two players until one of them has won most of them, with sideboarding between
the games. It takes the same requests as a `Session` and gives the same answers. With `best_of` 1 it is a
single game, for any number of players, and nothing about it is different. So a program only needs `Match`.

```rust
let format = Arc::new(DeckRules::sixty_card());
let mut m = Match::start(db, format, seats, seed, 3, None)?;   // best of three
let reply: String = m.handle_json(PlayerId(0), r#"{"type": "look"}"#);
```

`best_of` is 1, 3, 5 and so on. Draws count for nobody, so there can be more games than that. Commander
and its variants have no sideboards and are played one game at a time.

**Who begins** is a question at the start of each game, before anybody sees cards: a decision of the kind
`first_turn` with the options `{"player": 0}` and `{"player": 1}`. Chance decides who is asked in the
first game, later it is the loser of the game before, and after a draw whoever was asked before. If the setup
says who takes the first turn, nobody is asked in the first game.

Updates have one more field in matches of several games:

```json
"match": {
  "best_of": 3,
  "game": 1,
  "wins": [0, 1],
  "results": [{"won": 1}],
  "result": null,
  "next": {
    "ready": [false, true],
    "chooser": 0,
    "deck": {"main": [["Forest", 56], ["Timber Bear", 4]], "sideboard": [["Trampling Boar", 4]]},
    "original": {"main": [["Forest", 56], ["Timber Bear", 4]], "sideboard": [["Trampling Boar", 4]]},
    "free_cards": []
  }
}
```

- `game` is the number of the game that the rest of the update is about, `wins` are the games that each seat has
  won, and `results` is how each game ended: `{"won": seat}` or `"draw"`. `result` is set when the match is over.
- `next` is only there between two games. The view still shows the end of the last one then, and `decision` is `null`.
  `ready` says who has chosen their deck, and `chooser` who will be asked who begins. `deck` is the deck that this
  seat has now, and `original` the one it came with. Both are written as in a setup, so an empty part is left out.
  Nobody sees what the other player does.
- `revision` and `seen` go on counting over the whole match. `events` are only those of the current game.

Between two games every player sends one of these, in any order:

| JSON | Meaning |
|---|---|
| `{"type": "sideboard"}` | I keep my deck as it is now |
| `{"type": "sideboard", "main": [["Forest", 56], ...], "sideboard": [["Timber Bear", 2], ...]}` | I play with this one |

Main deck and sideboard together have to be the same cards as in `original`, apart from `free_cards`, of which
everybody can have as many as they like (basic lands in Limited). The format checks the deck again: the main deck can
get larger, but not too small. What is wrong comes back as the error `illegal`, with a message for the player.
It can be sent again until the other player is ready. Then the next game begins at once.
Until then `next_card` and `show_hand` still work for the last one.

`{"type": "concede_match"}` gives up the whole match at any time, and `concede` only the game.

Bots answer `first_turn` like any other question. They need no answer of their own for sideboarding: send
`{"type": "sideboard"}` for them, or in Rust call `sideboard(seat, None)`.

## Somebody who only watches

Seat 255 (`SPECTATOR`) belongs to nobody. `look` works for it, and the update only has what everybody can see: no hands, no
decision, and revealed cards in `looking_at`. Everything else is refused with `unknown_seat`.

## Answers without asking

Nobody wants to pass in every step. `Session::automatic(seat, prefs)` in Rust says which option a player's settings stand
for, or nothing if they have to be asked. As a message it changes nothing either:

```json
{"type": "automatic", "prefs": {"stops": "useful", "auto_pay": true}}
```

The answer is `{"type": "automatic", "revision": 12, "option": 0}`, with `null` if the player has to say it. Then send `choose`, and
ask again for what comes next. Only ask about questions that are new: one that the player can see already should not be
answered under their hands.

| In `prefs` | Meaning | If left out |
|---|---|---|
| `stops` | When they are asked with priority. `always`. `possible`: whenever they can do something other than tap for mana. `useful`: then too, but only in their own main phases, at the end of the turns of others, when a spell or ability of somebody else is on top of the stack, and in combat, whoever's turn it is: from its beginning on, before and after attackers and blockers are declared and after damage, in every step to its end. If nobody attacks, only the beginning of combat counts. Both also ask when mana would be lost at the end of the step that they could still use, or have just tapped for | `always` |
| `stop_at` | `{"mine": ["upkeep"], "theirs": ["end"]}`: steps where they are always asked on an empty stack, in their own turns and in those of others | none |
| `end_turn` | Their own turn only goes past its second main phase when they say so, even if nothing is left to do. A `skip` goes past it | `false` |
| `full_control` | Ask everything, except how to pay mana if `auto_pay` is on | `false` |
| `auto_pay` | Pay mana costs: `true` unless it costs life, `"always"` even then | `false` |
| `skip` | `{"turn": 7, "step": "end"}`: go on to this step of this turn, or to the next turn without `step`, passing and attacking with nothing. They are still asked when somebody does something that they could answer, when mana would be lost, and at a step from `stop_at`. With `"whatever_happens": true` only blocks and other decisions are asked | nothing |
| `order_triggers` | Put triggers that wait together on the stack in the order in which they are offered | `false` |
| `triggers` | What they always say to triggers that ask `may` or `may_pay`: `[{"card": "Dawn Herald", "yes": true}]`, with `question` only for the one with this question | none |

A `skip` ends when the player does something themselves or arrives. In Rust, `Prefs::chose` takes care of that.
In a game within the game, all this is about that game's turns and steps, which are those in the view.

## What will be tapped

Before a player casts something, an interface can show what automatic payment would use for it:

```json
{"type": "payment", "revision": 12, "option": 3}
```

The answer is `{"type": "payment", "revision": 12, "payment": {"objects": [41, 42], "cost": "{1}{R}", "life": 0}}`. Nothing changes.
`objects` are the lands and other permanents that are tapped, sacrificed or used in another way, and cards that are exiled for
delve, in this order. It is empty if nothing has to be used, because the spell is free or there is enough mana already.

- `option` is an option to cast, activate or turn something face up, or to pay for an effect. Without it, the
  answer is about the spell or ability that is being announced, also while the question is how to pay for it.
- `payment` is `null` if there is nothing to pay for, or if luck or another player has a say in it.
- What the player has not been asked yet is taken as cheap as possible: X as small as it can be, no kicker, the first target. So ask
  again after each of their answers. With the last one it is exactly what `auto_pay` uses.

In Rust it is `Session::payment`, or `Game::payment_ahead` without a session.

An error, when nothing changed: `{"type": "error", "code": "stale", "message": "..."}`

| Code | Meaning |
|---|---|
| `bad_request` | Not a valid message |
| `unknown_seat` | There is no such seat |
| `not_your_decision` | Somebody else has to decide |
| `stale` | The game went on. Look again |
| `illegal` | Not possible now |
| `game_over` | The game is over |

## How a fight would end

`{"type": "foresee_fight", "revision": 12}` asks how the fight ends, as it stands, if everybody passes from now on. Whoever
is asked for attackers or blockers can add what they have in mind, without having chosen anything yet:

```json
{"type": "foresee_fight", "revision": 12, "plan": [{"creature": 31, "against": {"player": 1}}]}
```

`against` is a player or a permanent for an attacker, and the attacker, as `{"object": 31}`, for a blocker. The answer is:

```json
{"type": "fight_foreseen", "revision": 12, "gone": [44], "may_go": [], "at_risk": [31],
 "players": [{"player": 1, "damage": 3, "life": 17, "poison": 0, "lost": false}], "unsure": false}
```

- `gone`: permanents that leave the battlefield by the time combat damage was dealt, mostly creatures that die.
- `may_go`: creatures of which only some die, as their opponent divides the damage.
- `at_risk`: attackers that one creature of the other side could block and kill. Only before blocks are declared, when the
  rest of the answer is for a fight without blocks.
- `players`: everybody who is different after it: the combat damage they are dealt, and then their life and poison counters.
  `lost` means that they lose the game.
- `unsure`: a trigger would ask somebody something, or depends on luck or on a card that this seat can't see. Then no
  triggered ability is in the answer, nor what was on the stack.

The engine plays the fight on a copy, so first strike, trample, lifelink, prevention and triggers are in it. Everything
that the seat can't see is guessed anew on that copy, so the answer tells nothing about hidden cards: no tricks in hands, and
not what a face-down creature is. The error `illegal` says that there is no fight, or that the plan is not allowed, for example
because something else has to attack. In Rust: `Session::foresee_fight` and `Game::foresee_fight`.

## Saves and replays

`Session::record` returns the setup and every action, and `Session::from_record`
plays it again. To save, store the record. To step through a replay, cut
`actions` to the length you want and set `summary` to `null`.

For a match it is `Match::record` and `Match::from_record`, at any time, also between two games. That one opens
single games too. It asks for the format with the id in the record, because sideboarding needs its rules.

A record holds the seed and all decks, so do not show it to players during a
game or match. It needs the same engine version. If one of its cards has changed since, the game is played again all the same and
compared with the `summary`. It is refused if anything there is different, or if there is no `summary` to compare with.

## In JavaScript

`crates/wasm/build.sh web` writes a package to `crates/wasm/pkg`. What it needs is explained at its top. The package
is about 9.7 MB, of which 2.7 MB go over the network if the server compresses it.

```js
import init, { GameSession, parseDeck } from './pkg/rules_wasm.js'
await init()

const deck = JSON.parse(parseDeck('24 Forest\n36 Mountain'))
const game = new GameSession(JSON.stringify({
  format: 'sixty_card',                 // the default; or another one of `formats()`
  seed: Date.now(),
  first_player: 1,                      // who takes the first turn, by seat; random without it
  best_of: 3,                           // a match; a single game without it
  seats: [{ name: 'Ann', deck }, { name: 'Bot', deck, bot: 'rules' }],
}))

game.runBots(1000)                      // until a person has to decide
let state = JSON.parse(game.handle(0, '{"type": "look"}'))
state = JSON.parse(game.handle(0, JSON.stringify({
  type: 'choose', revision: state.revision, option: 0, seen: state.seen,
})))
```

In a match, `runBots` lets the bots keep their decks between the games, and `waitingFor` is the first seat that is
still sideboarding.

Also there: `game.record()`, `GameSession.fromRecord(text)`, `game.waitingFor()`,
`useCards(text)` (your own card definitions instead of the starter set: a JSON list, or
a text with one card per line for large sets), `cards()`, `cardNames()`, `card(name)`,
`useFormats(list, pools)` (more formats), `formats()`, `checkDeck(formatId, deckJson)`,
`version()` (see [the changes](../CHANGELOG.md)), `withLeaders(formatId, deckJson)`, `readyDecks(text, formatId)`, `importDeck(text)`,
`searchCards(searchJson)`, `prepareSearch(cards)` (see
[FORMATS.md](FORMATS.md) for all of them), `DraftSession` and `draftBots()` (see [DRAFT.md](DRAFT.md)), `termsIn(text)`, `isBuiltIn(card)` and `bots()`. Everything is JSON text, and
problems with a setup are thrown as an `Error`.

`termsIn(text)` explains the words on a card for people who are new to the game: give it the `text` of the
card and the names of its keywords, and it returns `[{"name", "text"}]` in the order in which they stand
there. In Rust these are `rules_core::terms_in` and `glossary`. The explanations are our own words, in
`keywords.json`, `actions.json` and `words.json` of `crates/core/src`.
