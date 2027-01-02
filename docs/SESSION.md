# Sessions

`crates/session` runs one game for several seats. Use it when you build an
interface or a server; use `rules-core` directly when you only need the rules.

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
| `{"type": "concede"}` | I give up, at any time. With more than two players the others go on |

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
- Cards, `view.stack` and `view.announcing` have a `text` that says what they do. `known_as` of a face-down
  card says what it really is, for players who may know. For an ability on the stack, `own_text` is only the part about
  that ability, and it is missing if the ability is not one of the card's own or it is not clear which part that is.
- When several triggers wait (`order_triggers`), the text of each option holds the same part, and what the trigger is
  about: "Trigger of Dawn Herald #12 about River Otter #31: Gain 1 life whenever another creature enters." `may` and
  `may_pay` have `"triggered": true` if a triggered ability asks.
- `view.players[].command` holds the cards in the command zone, `commanders` how often each commander
  was cast and what combat damage it dealt to each player. `companion` is the card that they can still put into their hand.
- `view.within` is missing except during a game within the game (Shahrazad): it says how deep that is, and the view, the
  question and the options are about that game then. `concede` only gives up that one. The events `subgame_began` and
  `subgame_ended` are its start and end.
- `view.players[].ante` holds the cards that are at stake, if the game is played for ante (`"ante": true` in the
  configuration).
- `view.may_play` lists cards that may be played from exile and other unusual places, and whether that is free.

### Somebody who only watches

Seat 255 (`SPECTATOR`) belongs to nobody. `look` works for it, and the update only has what everybody can see: no hands, no
decision, and revealed cards in `looking_at`. Everything else is refused with `unknown_seat`.

### Answers without asking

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
| `stops` | When they are asked with priority. `always`. `possible`: whenever they can do something other than tap for mana. `useful`: then too, but only in their main phases and after blocks, in the turns of others when they attack, after blocks and at the end, and when a spell or ability of somebody else is on top of the stack. Both also ask when mana would be lost at the end of the step that they could still use, or have just tapped for | `always` |
| `stop_at` | `{"mine": ["upkeep"], "theirs": ["end"]}`: steps where they are always asked on an empty stack, in their own turns and in those of others | none |
| `end_turn` | Their own turn only goes past its second main phase when they say so, even if nothing is left to do. A `skip` goes past it | `false` |
| `full_control` | Ask everything, except how to pay mana if `auto_pay` is on | `false` |
| `auto_pay` | Pay mana costs: `true` unless it costs life, `"always"` even then | `false` |
| `skip` | `{"turn": 7, "step": "end"}`: go on to this step of this turn, or to the next turn without `step`, passing and attacking with nothing. They are still asked when somebody does something that they could answer, when mana would be lost, and at a step from `stop_at`. With `"whatever_happens": true` only blocks and other decisions are asked | nothing |
| `order_triggers` | Put triggers that wait together on the stack in the order in which they are offered | `false` |
| `triggers` | What they always say to triggers that ask `may` or `may_pay`: `[{"card": "Dawn Herald", "yes": true}]`, with `question` only for the one with this question | none |

A `skip` ends when the player does something themselves or arrives. In Rust, `Prefs::chose` takes care of that.
In a game within the game, all this is about that game's turns and steps, which are those in the view.

An error, when nothing changed: `{"type": "error", "code": "stale", "message": "..."}`

| Code | Meaning |
|---|---|
| `bad_request` | Not a valid message |
| `unknown_seat` | There is no such seat |
| `not_your_decision` | Somebody else has to decide |
| `stale` | The game went on. Look again |
| `illegal` | Not possible now |
| `game_over` | The game is over |

## Saves and replays

`Session::record` returns the setup and every action, and `Session::from_record`
plays it again. To save, store the record. To step through a replay, cut
`actions` to the length you want and set `summary` to `null`.

A record holds the seed and all decks, so do not show it to players during a
game. It needs the same card data and engine version, and is refused otherwise.

## In JavaScript

`crates/wasm/build.sh web` writes a package to `crates/wasm/pkg`.

```js
import init, { GameSession, parseDeck } from './pkg/rules_wasm.js'
await init()

const deck = JSON.parse(parseDeck('24 Forest\n36 Mountain'))
const game = new GameSession(JSON.stringify({
  format: 'sixty_card',                 // the default; or another one of `formats()`
  seed: Date.now(),
  first_player: 1,                      // who takes the first turn, by seat; random without it
  seats: [{ name: 'Ann', deck }, { name: 'Bot', deck, bot: 'rules' }],
}))

game.runBots(1000)                      // until a person has to decide
let state = JSON.parse(game.handle(0, '{"type": "look"}'))
state = JSON.parse(game.handle(0, JSON.stringify({
  type: 'choose', revision: state.revision, option: 0, seen: state.seen,
})))
```

Also there: `game.record()`, `GameSession.fromRecord(text)`, `game.waitingFor()`,
`useCards(text)` (your own card definitions instead of the starter set: a JSON list, or
a text with one card per line for large sets), `cards()`, `cardNames()`, `card(name)`,
`useFormats(list, pools)` (more formats), `formats()`, `checkDeck(formatId, deckJson)`,
`withLeaders(formatId, deckJson)`, `readyDecks(text, formatId)`, `importDeck(text)`,
`searchCards(searchJson)`, `prepareSearch(cards)` (see
[FORMATS.md](FORMATS.md) for all of them), `termsIn(text)` and `bots()`. Everything is JSON text, and
problems with a setup are thrown as an `Error`.

`termsIn(text)` explains the words on a card for people who are new to the game: give it the `text` of the
card and the names of its keywords, and it returns `[{"name", "text"}]` in the order in which they stand
there. In Rust these are `rules_core::terms_in` and `glossary`. The explanations are our own words, in
`keywords.json`, `actions.json` and `words.json` of `crates/core/src`.
