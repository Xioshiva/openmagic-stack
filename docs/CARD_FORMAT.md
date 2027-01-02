# Card format

A set is a JSON file in `crates/cards/data/` with a list of cards. New files are
picked up without code changes. The exact model is `crates/core/src/card.rs`;
names there are written in `snake_case` here. Unknown fields are errors.

Large sets are better written with one card per line and loaded with
`rules_cards::CardPack`: it reads a definition only when a game or a deck needs
it, so 35,000 cards load in about a tenth of a second.

```json
{
  "name": "Grave Chorus",
  "cost": "{2}{B}",
  "types": ["creature"],
  "subtypes": ["Spirit"],
  "power": 1, "toughness": 3,
  "abilities": [
    {"triggered": {
      "when": {"dies": {"all": ["other", {"type": "creature"}]}},
      "do": {"effects": [{"lose_life": {"who": "each_opponent", "amount": 1}}]}
    }}
  ],
  "text": "Each opponent loses 1 life whenever another creature dies."
}
```

## Fields

| Field | Meaning |
|---|---|
| `id` | Only when the name is not unique, as for tokens of different sizes. Decks and effects then use the `id` |
| `name`, `cost`, `types`, `supertypes`, `subtypes` | `cost` like `{X}{2}{U}{W/B}`, also `{2/W}`, `{C/W}`, `{W/P}`, `{W/U/P}` and `{S}`; leave it out for lands and tokens |
| `power`, `toughness`, `loyalty`, `defense` | |
| `colors` | Only when different from the cost, as for tokens: `["W"]` |
| `keywords` | `"flying"`, `"first_strike"`, `"double_strike"`, `{"ward": COST}`, `{"equip": COST}`, `{"protection": {"color": "R"}}`, `{"hexproof_from": {"color": "B"}}`, `{"cycling": COST}`, `{"morph": COST}`, `megamorph`, `disguise`, `foretell`, `plot`, `"convoke"`, `"improvise"`, `"delve"`, `{"crew": 3}`, `{"saddle": 2}`, and everything in [KEYWORDS.md](KEYWORDS.md), such as `"storm"` and `{"echo": "{1}{R}"}`. See [Keywords](#keywords) |
| `spell` | What an instant or sorcery does: a *body* |
| `additional_costs` | A list of costs that always have to be paid |
| `optional_costs`, `kicker` | See [Optional costs](#optional-costs) |
| `ways`, `flashback` | See [Other ways to cast](#other-ways-to-cast) |
| `cast_if` | A condition: "Cast this spell only during combat". It counts for every way to cast it |
| `as_cast` | Conditions that the spell remembers from the moment it was cast. See [Other times](#other-times) |
| `counted_as_cast` | The same for numbers: a list of values, and `{"counted_as_cast": 0}` is the first of them as the spell was cast |
| `layout`, `faces` | See [Cards with several faces](#cards-with-several-faces) |
| `enchant`, `enchant_player` | For Auras: a filter, or `"any"` or `"opponent"` for Auras that enchant players. See [Auras on players](#auras-on-players) |
| `enchant_card` | For Auras that enchant a card in a graveyard: a filter. `"host"` is that card |
| `color_as_commander` | `true` if its owner chooses a colour for it before the game when it is their commander |
| `circled_colors` | As the deck is made, its owner chooses so many colours for cards with this name, see `noted_colors` |
| `only_for_ante` | `true` if it is removed from decks that don't play for ante. See [Playing for ante](#playing-for-ante) |
| `companion` | What the starting deck has to be like. See [Companions](#companions) |
| `beginning` | What a conspiracy changes about how the game starts. See [Conspiracies](#conspiracies) |
| `abilities` | See below |
| `token` | `true` for tokens; effects name them in `create_token` |
| `melds`, `mana_value` | See [Cards that meld](#cards-that-meld) |
| `text` | A description in your own words |

## Keywords

Most keywords are only short for something that the format can say anyway: abilities, optional costs or other ways to
cast. They are written down in [`crates/core/src/keywords.json`](../crates/core/src/keywords.json), and
[KEYWORDS.md](KEYWORDS.md) lists them. To add one, write an entry like this and run `card-list`:

```json
{
  "name": "bushido",
  "takes": ["number"],
  "text": "Whenever this blocks or becomes blocked, it gets so much power and toughness until end of turn.",
  "is": {
    "abilities": [
      {"triggered": {"when": {"blocks": "this"}, "do": {"effects": [
        {"modify": {"what": "this", "gives": [{"add_pt": ["$number", "$number"]}]}}
      ]}}}
    ]
  }
}
```

`takes` names what stands behind the keyword on a card: `number`, `cost` and `filter`. In `is` they are `"$number"`,
`"$cost"` and `"$filter"`. `is` has `abilities`, `optional_costs`, `ways` and `special`, and each instance of a keyword works on its own.
`special` is what can be done with the card in the hand instead of casting it, as with suspend: `{"action": "suspend",
"cost": "$cost", "then": [EFFECTS]}`. `"when"` is `"could_be_cast"` if it is left out, `"your_turn"` or `"sorcery"`.
Others can ask for a keyword by its name, whatever stands behind it: `{"has_keyword": "bushido"}`.

## Bodies

`{"targets": [...], "effects": [...]}`, or
`{"modes": [{"text", "targets", "effects", "cost"}, ...], "choose": 1}`.

- `choose` is how many modes to pick, and any value: `{"if": {"is": "kicked", "then": 2, "else": 1}}`.
  `at_least` is the fewest, so "one or both" is `"choose": 2, "at_least": 1`, and `"or_none": true` is "you may choose
  two": that many or none. `"repeat": true` allows
  the same mode again. A mode can have a `cost` of its own, and `"escalate": COST` is paid for each mode after the first.
  "Up to five {P} worth of modes" is `"choose": 5` with `"worth": 2` in the modes that take more than one.
- "Choose one that hasn't been chosen" is `"unchosen": "ever"`, or `"this_turn"`, next to `modes`.
- `"random": true`, next to `modes`: chance chooses them.
- `"opponent_chooses": true`: an opponent chooses the modes, and is `"that_player"` afterwards.
- A body can have both: `targets` and `effects` outside the modes come first.
- `"target_is_chosen": true`, for a triggered ability: the player who is its target is `"chosen_player"` for the other
  abilities of the permanent, from the moment when it is put on the stack.

A target is `{"what": KIND, "min": 1, "max": 1, "another": false}`, where `min` and `max` are
values, such as `"x"`; `max` can also count something about a target that is chosen before it. `KIND` is `"any_target"`, `{"permanent": FILTER}`, `{"player": "opponent"}`,
`{"spell": FILTER}`, `{"ability": FILTER}` (an ability on the stack; the filter is about its source, except for who controls it, what it
targets and `"activated_ability"` or `"triggered_ability"`), `{"card_in": {"zone": "graveyard", "filter": FILTER}}`, or several of them: `{"any_of": [KIND, KIND]}`.
Effects refer to targets by position: `{"target": 0}`.

More about a target:

- `"chosen_by": SELECTOR`: another player chooses it, "target creature of an opponent's choice". Of several players, you say
  who chooses, and that one is `"chosen_player"` from then on: `{"controlled_by": "chosen_player"}`
- `{"player_who": {"one_of": SELECTOR}}` is a `KIND` for "target opponent who has more cards in hand than you". With
  `"at_first": true` it only matters as the target is chosen ("as you activate this ability")
- `"as_many_as_possible": true`, next to a `limit`: "for each opponent, destroy target artifact that player controls"
- `"apart": true`: "each mode must target a different player". No mode shares such a target with another one
- `"at_first": FILTER`: what it has to be like only as it is chosen: "you may cast this as though it had flash if it targets
  a permanent you control". For an Aura spell it is the card field `"enchant_at_first": FILTER`
- `"random": true`: it is chosen at random, and nobody is asked
- `"resolves_without": true`: "this ability still resolves if its target becomes illegal"
- `min` and `max` can depend on an optional cost: `{"if": {"is": {"paid": "gift"}, "then": 1, "else": 0}}`

To divide damage while casting, add `"divide": 3`, or any other value, to the target and use the effect
`{"damage_divided": 0}`, or `{"prevent_divided": 0}` for "prevent the next 3 damage ..., divided as you choose".
With `"divide_less": true` it can be less: "distribute up to that many counters".

## Costs

A `COST` is a mana cost as text, one part, or a list of parts: `"{1}{G}"`, `{"pay_life": 2}`,
`[{"mana": "{1}"}, "tap", {"sacrifice": {"what": {"type": "creature"}}}]`.

| Part | Meaning |
|---|---|
| `{"mana": "{1}{G}"}`, `"tap"`, `"untap"` | |
| `"sacrifice_this"`, `"discard_this"`, `"exile_this"`, `"return_this"` | The effects find `"this"` where it went |
| `{"sacrifice": {"what": FILTER, "count": 1}}`, `return`, `tap_others` | Permanents of the player who pays. `tap_others` and `sacrifice` with `"power": 3` instead of a count: creatures with that much power together |
| `{"untap_others": {"what": FILTER, "count": 1}}` | Tapped permanents, also those of other players unless the filter says `{"controller": "you"}` |
| `{"unattach": {"what": "this", "count": 1}}` | They stay on the battlefield, attached to nothing |
| `{"discard": {"what": FILTER, "count": 1, "random": false}}`, `"discard_hand"`, `reveal`, `"reveal_hand"` | Other cards from the hand, or all of them |
| `"different_names"`, `{"sharing": "creature_type"}`, `"same_owner"` | Not a cost: what is picked for the part before it has different names, each two of them share this, or all of them have the same owner |
| `"less_its_cost"` | Not a cost: the total cost is less by the mana cost of what is picked for the part before it, as for offering. `"plus_its_cost"`: it is that much more, "exile a creature card from your graveyard and pay its mana cost" |
| `{"x_is_one_of": {"among": "each_opponent", "value": {"count_sel": {"cards_in": {"who": "whom", "zone": "hand"}}}}}` | Not a cost: X is this value for one of these, which is `"whom"` in it |
| `{"behold": {"what": FILTER, "count": 1, "exile": false}}` | Reveal such cards from the hand or choose such permanents of yours. With `"from": "exile"` the cards are there and not in the hand |
| `{"exile": {"what": FILTER, "from": "graveyard", "count": 1}}` | Other cards of the player. With `"top": true` those nearest to the top, and with `"until": CONDITION` in place of `count` any number for which this is true, where `"last"` are these cards: "with four or more card types among them". `"or_from": "battlefield"` takes them from there as well |
| `{"put": {"what": FILTER, "count": 1, "from": "graveyard", "to": "library", "bottom": true}}` | From one zone into another. With `"anyones": true` also cards that other players own |
| `"reveal_this"`, `"exert_this"` | Show this card, as for forecast. Exerted, it doesn't untap during your next untap step |
| `"this_to_bottom"` | This card goes to the bottom of its owner's library |
| `{"mill": 2}`, `{"exile_top": 1}`, `{"pay_life": 2}` | |
| `{"remove_counters": {"kind": "charge", "count": 1, "from": FILTER}}`, `add_counters` | On this permanent, or removed from any that match `from`. Without `kind` the player picks the counters. Afterwards `"counters_removed"` is how many there were. `add_counters` with `"anyones": true` can use permanents of others |
| `{"loyalty": -2}`, `"loyalty_minus_x"` | |
| `"nonzero_x"`, `{"x_at_most": VALUE}` | "X can't be 0" and "X can't be greater than ...", next to the parts with X |
| `{"x_of": ["B"]}`, `"only_chosen_color"` | "Spend only black mana on X", and only mana of the chosen colour on all of it |
| `{"mana_x_times": "{1}{W}"}` | This mana X times: "you may pay {1}{W} any number of times" |
| `{"its_mana": {}}` | The mana cost of the card itself, for keywords that are given to cards. `{"less": "{2}"}` takes some away, `{"of": SELECTOR}` is the mana cost of something else, `{"as_generic": true}` is generic mana as much as its mana value |
| `{"one_of": [COST, COST]}` | The player chooses |
| `{"waterbend": "{5}"}` | Mana, for which the player may tap artifacts and creatures: each pays for {1}. `{"does": {"who": "you", "word": "waterbends"}}` triggers on it |
| `{"less_for_it": VALUE}` | So much generic mana less for what is given up in the part before it, such as `{"power_of": "paid"}`. In a `disguise` cost it is simply less: "reduced by {1} for each instant card in your graveyard" |
| `{"generic": VALUE}` | So much generic mana, only for what is paid while something resolves: "pay {X}, where X is its power" |
| `{"do": [EFFECTS]}` | Not a cost: this happens right after the others are paid, before anyone can respond |
| `"promise_opponent"` | An opponent whom the player chooses, who is `"promised"` afterwards |

Numbers in costs are values, so `"x"` works everywhere. Effects can use what was given up with the
selector `"paid"`: `{"power_of": "paid"}`.

### Optional costs

`"optional_costs": [{"name": "buyback", "cost": COST, "repeat": false}]`. The names are up to you;
`buyback` is the only one that does something by itself. Conditions and values ask for them:
`{"paid": "entwine"}`, `{"times_paid": "multikicker"}`, or `{"times_paid_for": {"cost": "kicker", "of": SELECTOR}}` for other spells. `"kicker": COST` and the condition
`"kicked"` are short forms.

With `"any_number": true` the player says at once how often it is paid. A spell can cost less for it: "you may sacrifice
any number of creatures. This spell costs {2} less for each" is `{"name": "fuel", "cost": [{"sacrifice": {"what":
{"type": "creature"}}}], "any_number": true}` with the ability
`{"change_cost": {"spells": "this", "by": {"times": [-2, {"times_paid": "fuel"}]}}}`.

"Gift a card" is `{"name": "gift", "cost": ["promise_opponent"]}`. A spell gives it before anything else:
`{"if": {"is": {"paid": "gift"}, "then": [{"draw": {"who": "promised"}}, {"does": {"who": "you", "word": "gives a gift"}}]}}`.
A permanent does it with an ability that triggers as it enters.

### Other ways to cast

`"ways": [{"name": "evoke", "cost": COST, ...}]`, where everything but the name is optional:

| Field | Meaning |
|---|---|
| `cost` | Instead of the mana cost. Without it, the mana cost stays |
| `plus` | Paid on top of that, such as a discarded land for retrace |
| `from` | Where the card is: `"graveyard"`, `"exile"`, or `"hand"` for only there. Without it, wherever the card can be cast normally |
| `if` | Only then |
| `spell` | A body that replaces the usual one, as for overload |
| `flash` | At any time an instant could be cast |
| `exile_after` | The card is exiled when it leaves the stack |
| `side` | Casts one of the other faces |
| `then` | What the resolving spell does right after the permanent entered. For dash that gives it haste and returns it at the next end step |

The condition `{"cast_as": "evoke"}` asks for it, for the spell and for the permanent it becomes.
`"flashback": COST` is a short form. Escape, for example, is
`{"name": "escape", "from": "graveyard", "cost": [{"mana": "{2}{R}"}, {"exile": {"count": 3}}]}`.

### Paying during an effect

`{"pay": {"who": "you", "cost": COST, "times": 1, "then": [EFFECTS], "else": [EFFECTS]}}` covers
"you may pay ... if you do" and "... unless you pay". With `"who": "each_opponent"` everybody
decides, and `"that_player"` in the effects is who was asked. `{"counter_unless_pays": {"what":
SELECTOR, "cost": COST}}` does the same for a spell or ability. In `then`, `"paid"` is what was
given up, and so is `"last"`; if nothing was, `"last"` stays what it was before. An `{X}` in the cost is the X of the
spell or ability if that had one to pay, and otherwise whoever pays chooses it: `"x"` in `then` is that number.

## Mana

`{"add_mana": {"mana": ["{G}", "{U}"], "times": 1, "rule": RULE}}` adds one of the listed amounts, `times` times
over. With `"mixed": true` each time can be another one: "X mana in any combination of {U} and/or {R}". Instead of
`mana` or besides it, `of` finds out the colours: `"chosen"`, `"commander"`, `{"colors_of": SELECTOR}`,
`{"lands": FILTER}` (colours that matching lands could make) or `{"lands_any_type": FILTER}`.
`{"each_color_of": SELECTOR}` is one mana of each colour that they have, all of it together, `{"symbols_of": SELECTOR}`
one mana for each coloured symbol in their mana costs (a hybrid symbol gives one of its colours), and `"devotion"` as
much mana of one colour as your devotion to it.

An activated ability pays for things by itself if adding mana is its first effect, its costs are among tapping,
giving up or exiling itself (also from the hand), life, its own counters and one other object (`sacrifice`,
`tap_others`, `discard`, `exile` or `return` with a count of 1), and one of these limits it. What it does afterwards
can be anything: `[{"add_mana": {"mana": ["{U}"]}}, {"damage": {"amount": 1, "to": "you"}}]`. Other mana abilities,
such as those that cost mana, work too, but players have to activate them before they cast something.

`RULE` says what is special about the mana. Every field is optional:

| Field | Meaning |
|---|---|
| `only` | It can only be spent on `{"spell": FILTER}`, `{"ability": FILTER}` (of matching objects), `{"ability_called": "equip"}`, `"costs_with_x"`, `"costs_with_colorless"` (costs that contain {C}), `"foretell"`, `"anything_else"` or `{"any_of": [...]}` of those |
| `not_generic` | `true`: it can't pay for generic mana |
| `gives` | Modifications for the spell that it is spent on, which the permanent keeps: `[{"rule": "cant_be_countered"}]`, `[{"add_keyword": "haste"}]` |
| `to` | Only spells that match get `gives` and set off `when_spent` |
| `when_spent` | A body: "when you spend this mana to cast a creature spell, scry 1". `"that"` is the spell. It triggers once for each such mana |
| `to_abilities` | `when_spent` is for abilities of matching objects as well, and `"that"` is the ability then |
| `until` | How long the permanent keeps it; forever if left out |
| `keeps` | `true`: it does not go away until the end of the turn |
| `in_combat` | `true`: it stays until the end of combat |

"Whenever mana produced by this is spent to cast a creature spell" is the ability `{"when_mana_spent": {"on": FILTER, "do": BODY}}`:
it triggers once for each spell, however much of the mana it was, and only if the permanent is still there. `"that"` is the spell.

"You may spend mana as though it were mana of any colour" is the ability `{"any_mana": {"any": "color"}}`, or `"type"`
for any type. `{"only": ["W", ["R"]]}` is "you may spend white mana as though it were red mana", and `"others_as_colorless": true` next to it "you may spend other mana only as though it were colorless mana". `on` limits it like `only` above, and `"everyone": true` is for all players. `may_play` has a field `any_mana` for the cards that it is about.
The values `"mana_spent"`, `"colors_spent"` and `"snow_spent"` ask what a spell was paid with, and
`"paid_with_life"` for how many symbols like {B/P} life was paid. `{"spent_of": {"what": "W"}}` is how much of it was of this kind: a colour, `"C"`, `"snow"`, `"treasure"`, `"creature"`, `"artifact"`, `"snow_of_its_colors"`, `"desert"` or `"cave"`. With
`on`, it is about other spells: `{"spent_of": {"what": "creature", "on": "that"}}`. Nothing was spent on a copy. `"word": true`
says that the text calls the colour by its name ("three white mana") and not by its symbol, for effects that change words.
`{"only_mana_from": {"from": "basic_land", "as": "flashback"}}` (or `"from": "nothing"`, "you can't spend mana to cast this") is an ability of a spell: it can only be paid with such mana,
or only if it is cast in that way.

`{"unspent_mana": SELECTOR}` is how much mana these players have now, `{"unspent_mana_of": {"who": "you", "kinds": ["G"]}}`
how much of these types, and the effect `{"lose_mana": SELECTOR}` takes it away; `{"added_up": SELECTOR}` is how much that was. For what happens to it as steps end, see [Rules for players](#rules-for-players).

`{"use_mana_of": {"who": SELECTOR, "what": {"type": "land"}}}` makes these players activate a mana ability of each such permanent
under their control, and `{"take_mana": SELECTOR}` is `lose_mana`, after which you add as much. `{"add_mana": {"of": {"cost_of": SELECTOR}}}` adds
mana equal to a mana cost (rules 106.8 to 106.11). The effect `"note_mana"` remembers which mana was spent on this spell or ability, and
`{"add_mana": {"of": "noted"}}` adds the same again. What the mana may be spent on can be one card: `{"only": {"spell": {"was": "last_noted"}}}` is the
spell that the card became which `note_objects` remembered last, and `all_of` in `only` is for more than one condition.

## Cards with several faces

The card is the front. `faces` holds the others, each a definition with a name of its own, and
`layout` says how they belong together:

| Layout | |
|---|---|
| `transform` | The back only shows on the battlefield, through `{"transform": SELECTOR}` or `"transformed": true` in `put_onto_battlefield` |
| `modal` | Either side can be played. On the battlefield it can turn over if the other side is a permanent |
| `split`, `fuse`, `aftermath` | The card only has a name; both halves are in `faces` |
| `room` | A Room: like `split`, with both doors in `faces` and the same types on both; see [Rooms](#rooms) |
| `adventure`, `omen` | The other part is in `faces` |
| `prototype` | The smaller version is in `faces`, with all characteristics |
| `flip` | The face replaces the card for good through `{"transform": SELECTOR}` |
| `prepare` | The spell of a preparation card is in `faces`; see [Copies](#copies) |

A deck or a search uses the name of the front. In the messages of the engine, a card number with
`2^28` added stands for the first of the other faces, twice that for the second (`CardId::side`).

### Cards that meld

What two cards become is a definition of its own, with `"token": true` because nobody can have it in a deck,
`"layout": "melded"`, `"melds": ["Left Half", "Right Half"]` and the `mana_value` of both together. The effect
`{"meld": {"what": SELECTOR, "into": "Whole Thing"}}` puts the two onto the battlefield as that one permanent, if they are
these cards (with `"tapped": true` and `"attacking": true` if needed); others stay in exile. "Exile them, then meld them":

```json
{"pick": {"from": {"each": {"all": [{"named": "Left Half"}, {"owner": "you"}, {"controller": "you"}]}}}},
{"exile": {"together": ["this", "last"]}},
{"meld": {"what": "last", "into": "Whole Thing"}}
```

### Mutate

The keyword `{"mutate": COST}` does everything by itself: the player says if the spell goes on top or under, and the
permanent is what is on top, with the abilities of all of them. "Whenever this mutates" is
`{"does": {"what": "this", "word": "mutates"}}`, and the value `{"times_mutated": SELECTOR}` counts how often it did.
When a permanent of several cards leaves, its cards go to the same place, and what follows it finds all of them.

### Battles

A battle has `defense`, enters with that many defense counters, and is attacked and dealt damage like a planeswalker. With
the subtype Siege the rest is built in: an opponent protects it, everyone else can attack it, and once it is defeated
its controller exiles it and may cast its other side for nothing. What belongs to battles:

- `{"protected_by": SELECTOR}` is a filter for what one of these players protects, and `{"attacking_a": FILTER}` is one
  for creatures that attack such a planeswalker or battle.
- The trigger `{"attacks_a": {"what": FILTER, "permanent": FILTER}}`.
- Damage `"to": "opponent_or_battle"` in triggers. `"player_or_battle"` is for all players.
- `"transformed": true` in `cast`. The filters `"double_faced"` and `"transformed"` are for any card with two faces.

### Rooms

On the battlefield a Room only has the name, the cost and the abilities of the doors that are unlocked (709.5). Casting
a half unlocks its door, and the other one can be unlocked for its mana cost at sorcery speed. All of that needs nothing
in the definition. What belongs to it:

- The trigger `{"unlocks": {"what": "this_door"}}` ("when you unlock this door") and `"whole_room"` ("whenever you fully
  unlock a Room").
- `{"change_door": {"what": SELECTOR, "how": "unlock"}}`, with `"lock"` or `"either"`. The controller of the effect
  chooses a door unless `"door": "left"` or `"right"` says which one.
- The value `{"unlocked_doors": FILTER}` and the filter `"has_locked_door"`. "Different names among unlocked doors" are
  just the names of these permanents.
- Mana with the rule `{"only": "unlock"}`; `"turn_face_up"` is the same for turning permanents face up.

## Abilities

- `{"activated": {"cost": ["tap", {"mana": "{1}"}], "do": BODY, "sorcery_speed": false, "once_per_turn": false}}`.
  Loyalty abilities use the cost `{"loyalty": -2}`. More limits: `"if": CONDITION`, `"times_per_turn": 2`, `"only_once": true`.
  With `"from": "graveyard"` or `"hand"` it works there. `"cycling": true` marks landcycling and the like.
  `"by": "each_player"` is "any player may activate this ability": whoever does is "you" in it. `"instant_speed": true`
  is for a mana ability that can't be used while something is being paid for.
- `{"triggered": {"when": TRIGGER, "if": CONDITION, "do": BODY}}`. "Whenever this blocks" is
  `{"blocks": FILTER}` and happens once. When "that creature" is the one on the other side, use
  `blocks_one` and `blocked_by`, which happen for each creature.
  See [Triggers](#triggers) for the rest.
- `{"static": {"affects": FILTER, "gives": [MODIFICATION], "if": CONDITION}}`
- `{"enters_with": {"tapped": true, "counters": [["+1/+1", 2]]}}`: how this enters; `"prepared": true` is another field. "Creatures your opponents control
  enter tapped" is a modification with the same name, `{"static": {"affects": FILTER, "gives": [{"enters_with": ...}]}}`.
  `"untapped": true` in it means "enter untapped", whatever else says that they enter tapped. As an effect
  (`{"modify": {"what": {"each": FILTER}, "gives": [{"enters_with": ...}], "until": "your_next_turn"}}`) it is about whatever
  enters while it lasts; its numbers are counted once, as the effect begins. `"under": SELECTOR` lets you choose one of these
  players who controls it ("enters under the control of an opponent of your choice"), and `gives` are modifications that it
  has for as long as it stays. `"counters_of": SELECTOR` is the same number and kinds of counters as on these, `"kinds_on": SELECTOR` is a counter of each kind that is on one of these
- `{"as_attached": [EFFECTS]}`: "as this Equipment becomes attached to a creature, choose a color"
- `{"cast_while_searching": {}}`: while you search your library, you may cast this from there
- `{"keeps_counters": {}}`: its counters stay on it as it moves to any zone other than a hand or a library
- `{"change_action": {"action": "explore", "what": FILTER, "first": [EFFECTS], "more": 1}}`: "if a creature you control would
  explore, instead it explores, then it explores again". `first` is what you do before that
- `{"enters_as_copy": FILTER}`: may enter as a copy of a matching permanent. In full:
  `{"enters_as_copy": {"of": FILTER, "from": "graveyard", "except": [MODIFICATION], "with": [{"tapped": true}], "if": CONDITION}}`.
  A card can have several with different `if`: the first one whose condition is true counts.
  `with` is how it enters then, written as in `enters_with`, on top of what the original says; copies of it don't get that.
  With `until` it is a copy only for that long, and without the exceptions if the original matches `unless`.
  In it, `"this"` is what enters and `"that"` is the original. With `"always": true` nobody is asked whether it does,
  and an original named with `is` that has left the battlefield is copied as it last was.
  `"if_it": [[FILTER, [MODIFICATION]]]` are more exceptions for an original like that ("and, if it's a creature, ..."), and
  `"when_you_do": BODY` is an ability that triggers as it enters as a copy
- `{"as_attacks": [EFFECTS]}`: "you may exert this as it attacks". The effect `{"as_you_untap": [EFFECTS]}` happens
  as you untap your permanents in your next untap step
- `{"as_turned_face_up": [EFFECTS]}`: see [Face-down cards](#face-down-cards). `{"as_transforms": [EFFECTS]}` is the same for
  what transforms into this face
- `{"change_damage": {"from": FILTER, "to": "opponent", "times": 2}}`: see [What happens instead](#what-happens-instead)
- `{"exile_instead_of_dying": FILTER}`: matching permanents that would die are exiled
- `{"instead_of_dying": {"what": FILTER, "do": [EFFECTS]}}`: the same, and this happens as well. `"that"` is the exiled card
- `{"instead_of_graveyard": {"what": "this", "to": "library", "dying": true, "at": "top"}}`: "if this would die, put it on
  top of its owner's library instead". Without `dying` it is about every zone it would come from, without `at` ("top" or
  "bottom") it is shuffled into the library. `"may": true` ("you may put it ...") is only for `"this"` on the battlefield:
  its controller is asked before anything moves
- `{"instead_of_graveyard": {"what": FILTER, "to": "exile"}}`: from anywhere, also spells and cards that are
  discarded or milled. `"to": "library"` shuffles them in. With `"what": "this"` it works wherever the card is.
  With `"discarded": true` only as it is discarded, as for madness, and with `"by": "opponent"` only if a spell or ability of
  theirs causes that. `"to": "battlefield"` puts it there, with `"counters": {"+1/+1": 2}` if there are any. `"then": [EFFECTS]` is
  what else happens; `"that"` is the card where it is then
- `{"after_entering": {"what": FILTER, "by": "opponent", "if": CONDITION, "do": [EFFECTS]}}`: as soon as a player has put such a permanent
  onto the battlefield, before anything else. The condition is checked before that. `"that"` is the permanent and `"that_player"` who put it there
- `{"as_resolves": [EFFECTS]}`: what a spell does right after its own effects, which may put it somewhere else than into
  the graveyard. An effect can give it to a spell: "exile it instead of putting it into a graveyard as it resolves"
- `{"instead_of_destroying": {"what": FILTER, "healed": true, "do": [EFFECTS]}}`: this happens instead of destroying a
  matching permanent, which is `"that"`. With `healed` all damage is removed from it. If several things could save it,
  its controller chooses one. `{"instead_of_untapping": {"what": FILTER, "do": [EFFECTS]}}` is the same for untapping during
  the untap step
- `{"untaps_each_turn": FILTER}`: they also untap during each other player's untap step
- `{"change_cost": {"spells": FILTER, "by": VALUE, "who": "you", "if": CONDITION}}`: see [What costs more or less](#what-costs-more-or-less)
- `{"play_from": {"zone": "library", "what": FILTER}}`: you may play cards from there. Of a library that
  is the top card
- `{"see_top_card": {"everyone": false}}`, `{"cast_as_instant": FILTER}`
- `{"attack_cost": {"cost": "{2}"}}`: what others pay for each creature that attacks you, see
  [What attacking and blocking costs](#what-attacking-and-blocking-costs)
- `{"change_tokens": {"times": 2}}`, `change_counters`, `change_life_gain`, `change_life_loss`, `change_mana`,
  `triggers_again` and `stops_triggers`: also in [What happens instead](#what-happens-instead)

- `{"as_enters": [EFFECTS]}`: see [Choices](#choices)
- `{"opening_hand": {"do": [EFFECTS], "if": CONDITION}}`: while this card is in your opening hand, you may do this before the
  first turn (rule 103.6). "You may begin the game with this on the battlefield" is `{"put_onto_battlefield": {"what": "this"}}`
  in it. The condition `"starting_player"` asks whether you take the first turn. With `"any_mulligan": true` it is an option
  any time you could mulligan instead (Serum Powder, rule 103.5b)

`"called": "exhaust"` gives an activated ability a name that other cards can ask for. Equip, loyalty abilities and the
[keywords](KEYWORDS.md) have theirs already.
A triggered ability can have a name, too: the one of a creature with backup is `"called": "backup"`, which is what
`{"ability_called": "backup"}` looks for.

### What happens instead

Replacement and prevention effects (rules 614 and 615) of permanents. When several fit, the player who is affected
chooses their order, and each one is used once. `FILTER` can ask for spells, too: a source can be anything.

`{"change_damage": {"from": FILTER, "to": WHOM, ...}}` is "if a source would deal damage to ...". `WHOM` is
`"anything"` (if left out), `"you"`, `"player"`, `"opponent"`, `"creature"`, `"player_or_planeswalker"` or
`{"players": SELECTOR, "permanents": FILTER}`. In the numbers, `"that_much"` is the damage that would be dealt:

| Field | Meaning |
|---|---|
| `"combat": true` or `false` | Only combat damage, or only other damage |
| `"at_least": 4`, `"at_most": 2`, `"if": CONDITION` | Only then |
| `"times": 2`, `"plus": 1`, `"becomes": VALUE` | More, less, or another amount |
| `"across": true` | Only if the source belongs to somebody else than who is dealt the damage, or than whoever controls that permanent |
| `"heals": true` | All damage that it was dealt before is healed first |
| `"prevent": "that_much"` | How much of it is prevented. With `"per_source": true` that is for everything that one source deals at the same time together |
| `"aimed": true` | Only damage that a spell or ability deals while it targets who or what is dealt it |
| `"onto": SELECTOR` | It is dealt to this instead (614.9), if that is still there. `"that"` is the source and `"that_player"` its controller |
| `"then": [EFFECTS]` | Happens after it. `"that"` is the source, `"that_player"` its controller, `"damaged"` who or what it was for, and `"that_much"` what was prevented, or what there was before the change |
| `"anyway": true` | "Prevent that damage and mill that many cards": in `then`, `"that_much"` is also what could not be prevented (615.12) |

As an effect it is `{"change_damage": {"how": {...}, "until": "end_of_turn"}}`. With `"next": true` it is only about "the
next time", and with `"amount": 3` about "the next 3 damage", which can be spread over several times. What it is about is
settled as it begins. For the short "prevent the next 3 damage to target creature" there is
`{"prevent_damage": {"to": SELECTOR, "amount": 3}}`.

The others count something. They have `"times": 2` (0 for none), `"plus": 1` or `-1`, `"half": true`, `"if": CONDITION`,
`"by": "you"` (only what this player puts there) and `"not_costs": true` (only what an effect says):

- `{"change_counters": {"on": FILTER, "kind": "+1/+1", "plus": 1}}`, `{"change_player_counters": {"who": "you", "times": 2}}`.
  With `"by_ability": "modular"` only if an ability with this name puts them there.
  With `"times": 0` there is no such thing any more: "counters can't be put on it", "players can't get counters". A cost
  that would put some there can't be paid then. `"becomes": 1` is for any number of counters, `"no_more_this_turn": true` gives
  the player the rule `{"cant_get_more": "poison"}` afterwards
- `{"change_life_gain": {"who": "you", "times": 2}}` (`"by_own": true`: only what this player's own spells and abilities gain), or with `"instead": [EFFECTS]` something else, and
  `{"change_life_loss": {"who": "opponent", "times": 2}}`
- `{"change_tokens": {"who": "you", "what": FILTER, "times": 2, "plus": 1}}`. `"also": ["Food"]` are created in addition, one
  of each or with `"as_many": true` as many as there would be, and `"into": ["Clue", "Food"]` stands for each of them.
  `"yours": true` creates them under your control instead. `"may_be": {"copies_of": SELECTOR}` or `{"one_of": ["Food"]}`: the
  player may create as many of these instead. `"except": [MODIFICATION]` is what is different about the tokens of both

`{"change_mana": {"what": FILTER, "times": 2}}` is about permanents that are tapped for mana (106.12b). `"into_chosen": true` stands for the chosen colour, and `"into": ["C"]` gives
these types instead, with `"only_one"` just one mana, and `"at_least": 2` asks for so much. `"of": ["W"]`: only mana of these
types changes. `"any_way": true` is also about mana that spells and other abilities add. The trigger for "whenever you tap a
land for mana" is `{"taps_for_mana": {"who": "you", "what": FILTER}}`: what it adds comes at once, as with any
triggered mana ability. `{"add_mana": {"of": "produced"}}` is one mana of a type that was produced. With `"in_any_way": true`
the land needs not be tapped, and the condition `{"shares_produced_color": SELECTOR}` asks whether these have a colour that was
produced.

`{"triggers_again": {"of": FILTER, "by": TRIGGER}}`: abilities of these permanents trigger an additional time, if `by` is what
makes them trigger. `"spells": FILTER` adds such abilities of spells ("when you cast this spell"), `"emblems": true` those
of your emblems, and `"rooms": true` room abilities of dungeons that you own. `{"stops_triggers": {"by": TRIGGER, "of": FILTER}}`: they don't trigger at all. With `"ward": true` only ward
abilities don't.

### What costs more or less

`{"change_cost": {...}}` is an ability, or a rule for players if it lasts for a while:
`{"rules_for": {"rules": [{"change_cost": {...}}]}}`. An activated ability can have a list of them in `costs` for "this
ability costs {1} less to activate". It says what it is about, and how much.

| Field | |
|---|---|
| `spells` | Matching spells. `"this"` stands on the card itself and works while it is cast |
| `abilities` | Activated abilities of matching permanents |
| `called` | Only abilities with this name, such as `"equip"`, or spells that are cast in this way, such as `"flashback"` |
| `from` | Only spells cast from these zones, or abilities of cards there: `["graveyard"]` |
| `except_mana` | `true`: no mana abilities |
| `who` | Who casts or activates it: `"you"` if left out, `"opponent"` or `"any"`. It is `"that_player"` in conditions and values, and the spell or the permanent is `"that"` |
| `if` | A condition |
| `targets` | Only if one of the targets matches this filter |
| `targets_player` | Only if one of the targets is such a player, `"you"`, `"opponent"` or `"any"`. Together with `targets`: one of both kinds |
| `targets_these` | Only if one of these is a target: "that target enchanted player" |
| `targets_at_least` | So many of the targets have to be like that: "if it targets two creatures you control" |
| `by` | Generic mana, less if it is negative. `{"target": 0}` in it is the target |
| `more`, `less` | Mana: `"{1}{R}"`. With `times` it counts that often |
| `plus` | Something else to pay on top, any `COST`: "cost an additional 3 life". `times` counts for it as well |
| `instead` | Mana that is paid instead of the usual mana, before everything else. For abilities also instead of the other costs: "you may pay {0} rather than pay the equip cost". A cycled card is still discarded |
| `only_colored` | `less` never takes away generic mana |
| `less_cost_of` | Less by the mana costs of these objects |
| `each_target` | `true`: once for each target beyond the first |
| `for_targets` | a filter: once for each target that matches (`"any"` counts players as well), `"by": -1` with `{"type": "creature"}` is "costs {1} less for each creature it targets" |
| `each_symbol` | `"B"`: `more`, `less` and `plus` once for each black mana symbol in the mana cost or the activation cost |
| `keeps` | It can't take away more than what leaves this much mana |
| `at_least` | In the end it costs at least this much mana |
| `next` | `true`: a rule for players ends after the next such spell or ability |
| `of_extra` | Only if this optional cost is paid, such as `"buyback"`, and no more is taken away than its generic mana: "buyback costs cost {2} less" |

- "This spell costs {3} less to cast if it targets a tapped creature":
  `{"spells": "this", "by": -3, "targets": {"all": ["tapped", {"type": "creature"}]}}`
- "Equip abilities you activate cost {1} less": `{"abilities": "any", "called": "equip", "by": -1}`
- "Each spell a player casts costs {1} more for each other spell that player has cast this turn":
  `{"spells": "any", "who": "any", "by": {"tally": {"who": "that_player", "of": "spells_cast"}}}`

Targets are chosen before a cost is paid, so the engine only offers those for which the player can still pay.

### What attacking and blocking costs

A toll is `{"cost": COST, "times": VALUE}`, paid for each creature (rules 508.1h and 509.1d), and `"that"` in it is the creature.
The cost can be anything: mana, life, a sacrifice.

- The ability `{"attack_cost": {"cost": "{2}", "by": FILTER, "player": true, "planeswalkers": false, "battles": false}}` protects
  you, and with the last three fields also or only your planeswalkers and battles. `by` says which creatures it is about.
  As a rule for players it protects them for a while
- `{"block_cost": {"cost": "{1}"}}` is a rule for players who block
- `{"combat": {"attack_cost": {"cost": "{3}"}}}` and `{"combat": {"block_cost": {"cost": "{1}", "what": FILTER}}}` are modifications
  of a creature: "can't attack unless you pay". `what` is what it blocks

## Choices

`{"choose": {"what": WHAT, "who": "you", "count": 1, "random": false}}` asks for one of these:

| `what` | Asked for later with |
|---|---|
| `"color"`, `{"colors": ["W", "U"]}` | `{"chosen": "color"}` |
| `"creature_type"`, `{"creature_types": ["Elf", "Orc"]}`, `{"creature_type_but": ["Wall"]}`, `"new_creature_type"` (one that this hasn't chosen yet), `{"new_creature_type_of": SELECTOR}` (the same, and one that these have) | `{"chosen": "creature_type"}` |
| `"basic_land_type"`, `"nonbasic_land_type"`, `"land_type"` | `{"chosen": "land_type"}` |
| `{"card_type": ["artifact", "land"]}` | `{"chosen": "card_type"}` |
| `{"name": FILTER}`: a card with such types | `{"chosen": "name"}` |
| `{"name_of": SELECTOR}`: the name of one of these | the same |
| `{"player": SELECTOR}` | `{"chosen": "player"}` (controlled by that player), the selector `"chosen_player"` |
| `{"number": [VALUE, VALUE]}` | `{"chosen": "number"}` (mana value), the value `"chosen_number"` |
| `{"word": ["Dawn", "Dusk"]}` | the condition `{"chose": "Dawn"}` |
| `{"word": ["odd", "even"]}` | the filter `{"odd_as_chosen": "mana_value"}` |
| `{"counter_kind": SELECTOR}`: a kind of counter that is on one of these permanents or players | the kind `"chosen"` in `put_counters`, `move_counters` and `counters_on` |
| `{"new_counter_kind": {"of": ["flying", "reach"], "without": SELECTOR}}`: one that these don't have yet | the same |

`{"shared_card_type": SELECTOR}` is a card type that at least two of these have, and `{"unmarked_number": [VALUE, VALUE]}` a
number that this permanent isn't marked with yet: "that hasn't been chosen".

`"or_more": true` lets the player choose `count` of them or more: "the color or colors of your choice". "For each player,
choose friend or foe" is `{"choose": {"what": {"player": "each_player"}, "count": 0, "or_more": true}}`: those are the
friends, and `{"players_who": ["each_player", {"are_among": ["whom", "chosen_player"]}]}` asks for them.

`"secret": true`: nobody else gets to know it until `{"reveal_choice": "this"}`.

`"adds": true` keeps what this chose before: "with a name chosen for this" is about all of its names.

With several players as `who`, everybody chooses, and `{"chosen": ...}` matches what any of them said. In a `for_each` it is
only what that player said.

`{"chosen": ...}` is a filter. As a modification it is `{"chosen": "add_color"}`, `set_color`, `add_creature_type`,
`set_creature_type`, `add_land_type`, `set_land_type` or `set_name`. `{"chosen": "color_words"}` puts the chosen colour in place of every colour word in
the text of these permanents and spells. The rest of the spell or ability knows the choice, and if it
comes from a permanent, that permanent remembers it for its other abilities.

The effects of the ability `as_enters` happen before the permanent is on the battlefield. In them, `"this"` is the
permanent that will be there, and `{"enter": {"tapped": true, "counters": [["+1/+1", 2]], "instead": "graveyard"}}`
says how it enters. `"attached_to": SELECTOR` is for an Aura or Equipment:

- "As this enters, choose a creature type": `{"as_enters": [{"choose": {"what": "creature_type"}}]}`
- "As this enters, it becomes your choice of a 3/3 creature or a 2/2 creature with flying" is a choice of a word, and then
  `{"if": {"is": {"chose": "3/3"}, "then": [{"set_copiable": [{"set_pt": [3, 3]}]}]}}` for each of them. Copies of it copy
  that (707.2)
- "You may pay 2 life. If you don't, it enters tapped":
  `{"as_enters": [{"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": true}}]}}]}`
- "Enters with your choice of a +1/+1 counter or haste": a `may` with `enter` in it and
  `{"modify": {"what": "this", "gives": [{"add_keyword": "haste"}], "until": "forever"}}` in its `otherwise`

## Choosing cards and permanents

`{"pick": {"from": SELECTOR, "what": FILTER, "count": 1}}`: you choose without targeting. What you choose is `"last"`
afterwards and the others are `"rest"`. `"picked"` is the same as `"last"`, but stays the same when later effects create
or move something. More fields:

- `"up_to": true` allows fewer, also none, and `"any_number": true` as many as you like
- `"all": true` takes every one that matches; use it when `"rest"` is needed as well. With `search` that is "for all cards
  with that name": what everybody sees is taken, and in a hand or library they can leave out what they like
- `"who": SELECTOR`: who chooses. If they are several, each of them does, as `"that_player"`
- `"reveal": true` shows the chosen cards to everyone, `"random": true` leaves the choice to chance
- `"more": true`: `"last"` keeps what it was, as in "a creature card and a land card"
- `"limit": {"total": {"of": "mana_value", "at_most": 4}}`, `{"different": "name"}` or `{"same": "creature_type"}` ("that
  share a creature type")
- `"limit": {"each_of": [FILTER, FILTER]}`: "an artifact, a creature, and a land". One that matches several of these can stand
  for all of them, and nobody can leave something out that they have. With `"up_to": true` they can, and `count` is the most
- `"most": true`, next to a `limit`: as many as possible, "each player sacrifices an artifact, a creature, and a land"
- `"chosen_by": SELECTOR`: this player chooses instead of `who`: "for each player, you choose a creature that player controls"
- `"apart": true`: nothing that somebody else has chosen for this before
- `"search": true` when `from` is a library, alone or with other zones: it counts as searching it, and nobody has to find
  a card with a quality. The effect doesn't shuffle, so `{"shuffle": SELECTOR}` has to come later
- `"library_optional": true` for "search your graveyard and/or library". Afterwards `"searched"` is who searched a library

The effect `{"search": {"what": FILTER, "to": "hand"}}` is short for the ordinary search with its shuffling.

`{"together": [SELECTOR, SELECTOR]}` is all of them: "a card from your hand or graveyard".

Whoever chooses from hidden cards sees all of them, also those that don't match. Other effects for that:

- `{"look_at": SELECTOR}` shows cards to you and `{"reveal": SELECTOR}` to everyone. They are `"last"` then. Whoever looks
  says that they have seen them, unless the next effect asks about these cards anyway
- `{"discard_cards": SELECTOR}`: their owners discard these cards
- `{"choose_pile": {"who": "you"}}`: of the two piles `"last"` and `"rest"`, the chosen one becomes `"last"`. With
  `"face_down": "rest"` whoever chooses doesn't see the second pile, with `"both"` neither
- `{"shuffle": SELECTOR}`: these players shuffle their libraries
- `{"put_into_command_zone": SELECTOR}`: "return it to the command zone"
- `{"put_into_graveyard": SELECTOR}`, `{"put_on_library": {"what": SELECTOR, "bottom": true, "random": true}}`. With
  `"shuffled": true` the library is shuffled first ("then shuffle and put that card on top"), and `"under": 2` puts it
  third from the top
- `{"reorder_graveyard": SELECTOR}`: these players put the cards in their graveyard in any order

Examples:

- "Look at the top three cards of your library. You may reveal a creature card from among them and put it into your
  hand. Put the rest on the bottom of your library in any order":
  `{"pick": {"from": {"top_cards": {"count": 3}}, "what": {"type": "creature"}, "up_to": true, "reveal": true}}`,
  `{"return_to_hand": "last"}`, `{"put_on_library": {"what": "rest", "bottom": true}}`
- "Target opponent reveals their hand. You choose a nonland card from it. That player discards that card":
  `{"reveal": {"cards_in": {"zone": "hand", "who": {"target": 0}}}}`,
  `{"pick": {"from": "last", "what": {"not": {"type": "land"}}}}`, `{"discard_cards": "last"}`
- "Return a land you control to its owner's hand":
  `{"pick": {"from": {"each": {"all": [{"type": "land"}, {"controller": "you"}]}}}}`, `{"return_to_hand": "last"}`

## Coins, dice and counters on players

- `{"flip_coins": {"count": 1, "win": [EFFECTS], "lose": [EFFECTS]}}`: `win` and `lose` happen for each flip. With
  `"until_lose": true` it goes on until a flip is lost. Afterwards `"rolled"` is how many were won. `"uncalled": true` is
  for coins that only come up heads (`win`) or tails (`lose`), which nobody wins. `"each": SELECTOR` in place of `count` flips
  one coin for each of these; then `"picked"` are those whose coin won, and `"rest"` the others
- `{"roll_dice": {"sides": 20, "count": 1, "plus": 0, "results": [{"from": 1, "to": 9, "do": [...]}, {"from": 20, "do": [...]}]}}`:
  a row without `to` has no upper limit. `"rolled"` is the result in a row, and the total afterwards; `"highest_roll"` and
  `"lowest_roll"` are single dice. With `"choose": true` the player keeps one of the results, and `"other_roll"` is what the
  others add up to. `"keep": 1` ignores all but the highest. `"store": true` stores the results on this permanent, for
  `{"alike_stored": SELECTOR}` and the effect `{"reroll_stored": SELECTOR}`. `"planar": true` is the planar die
- Of the last roll, `"alike_rolls"` is how many dice show the same at most (two for doubles), `"different_rolls"` how many
  different results there were, `{"rolls_of": 6}` how many of one result, and `"even_rolls"` and `"odd_rolls"` those
- A roll can be a cost: `{"do": [{"roll_dice": {"sides": 8}}]}`. The ability knows `"rolled"` then
- `{"change_rolls": {"cost": COST, "how": "by_one", "once_each_turn": true}}` is an ability: "after you roll a die, you may pay
  1 life. If you do, increase or decrease the result by 1." `"reroll"` rolls any of the dice again, and `"exchange"` exchanges
  a result with the base power or toughness of this. `"sides": 6` limits it to such dice. Triggers see only the last result
- `{"extra_die": PLAYERS}`: the next time they roll dice this turn, they roll one more, and you say which one they ignore
- The triggers `{"flips_coin": {"who": "you", "won": true}}` and `{"rolls_dice": {"at_least": 5, "highest": false, "natural": 20}}`
  ("one or more dice" with `one_or_more`), and `{"roll_extra": "dice"}`, `"coins"` or `"planar_dice"`: one more, ignoring the
  worst. `{"rules_for": {"rules": ["wins_first_flips"]}}` wins the first flips of each turn
- `{"get_counters": {"who": "you", "kind": "energy", "count": 2}}`, `lose_counters` (all without `count`, of every kind without `kind`), the cost
  `{"pay_counters": {"kind": "energy", "count": 2}}`, the value `{"player_counters": {"of": "you", "kind": "experience"}}`, the
  trigger `{"player_gets_counters": {"kind": "energy", "by": "you"}}`, and `change_player_counters`
- "You may pay any amount of {E}": a `pay` with `"count": "x"`. From then on `"x"` is how much was paid, 0 without a payment
- `"proliferate"` and its trigger `{"proliferates": "you"}`

## Counters on permanents

- `{"put_counters": {"on": SELECTOR, "kind": "+1/+1", "count": 1}}`, `{"double_counters": {"on": SELECTOR, "kind": "+1/+1"}}`
- "Distribute three +1/+1 counters among ...": a target with `"divide": 3` and `{"counters_divided": {"targets": 0, "kind": "+1/+1"}}`
- Without targets, and chosen as it happens: `{"distribute_counters": {"among": SELECTOR, "kind": "+1/+1", "count": 3}}`
- `{"remove_counters": {"from": SELECTOR, "kind": "charge", "count": 1}}`: without `kind` the player picks them, and with
  `"up_to": true` there can be fewer. `{"remove_all_counters": {"from": SELECTOR, "kind": "charge"}}`
- `{"move_counters": {"from": SELECTOR, "to": SELECTOR, "kind": "+1/+1", "count": 1, "up_to": false}}`: `kind` and `up_to`
  as above, and all of them without `count`
- `"counters_removed"` is the number that the last of these effects or the cost took away
- `{"put_counters_of": {"of": SELECTOR, "on": SELECTOR}}`: as many of each kind as `of` has, or had when it left
- `{"for_each_kind": {"on": SELECTOR, "do": [EFFECTS]}}` does it once for each kind of counter on these permanents and players,
  with `"chosen"` as the kind: "for each kind of counter on target permanent, put another counter of that kind on it". With
  `"those": true` it is once for each kind that the trigger was about
- The trigger `{"gets_counters": {"what": FILTER, "kind": "+1/+1", "by": "you", "reaches": 3}}`: `by` is who puts them,
  `reaches` is for "when the third ... counter is put on it". `"that_much"` is how many

## Tapped, exiled, protected by counters

- Counters with rules of their own: `stun`, `shield`, `finality`, and keywords such as `flying`.
- `{"stays_tapped": SELECTOR}`: it doesn't untap during its controller's next untap step. `{"stays_tapped_for": {"what": SELECTOR, "times": 2}}` holds it for that many of them.
- Counters of one kind can hold: `{"rule": "keeps_stun_counters"}`: they can't be removed from it.
- `{"rule": "keeps_damage"}`: damage on it isn't removed as turns end. `{"rule": "cant_be_turned_face_up"}` is for face-down
  permanents. `{"rule": "cant_transform"}` is for those with two faces.
- `{"keep_tapped": {"who": "you", "what": {"type": "land"}}}`: whatever they control then, also what came later. With
  `"everyones": true` also what others control: "creatures don't untap during target player's next untap step". `{"exert": SELECTOR}`: not
  during your next untap step, whoever controls it then. `{"rule": "doesnt_untap"}` is for every untap step, `{"rule": "cant_become_untapped"}` for everything that would untap it,
  `{"rule": "may_stay_tapped"}` asks each time.
- `{"rule": "loyalty_twice"}`: its loyalty abilities can be used twice each turn. `boast_twice` is the same for boast.
  `{"more_loyalty": 1}`, a modification of its own, adds one more time to whatever is allowed otherwise.
- `{"rule": "cant_be_sacrificed"}`, `cant_be_regenerated`, `cant_be_countered`, `cant_get_counters`, `cant_transform`,
  `cant_become_suspected`: whoever would do it.
  With `{"rule": "keeps_controller"}` nobody else can gain control of it.
- `{"modify": {"what": SELECTOR, "gives": [{"rule": "exiled_instead_of_dying"}]}}`: "if it would die this turn, exile it
  instead". `exiled_instead_of_leaving` is for "if it would leave the battlefield". `"damaged"` selects what the latest
  damage of the same spell or ability was dealt to, and in a trigger from damage who or what was dealt that damage.
- `{"rule": "cant_activate"}`: its activated abilities can't be activated; `cant_activate_but_mana` leaves mana abilities, and
  `cant_activate_with_tap` is only for those with {T} in their cost.
- `{"exile_spell": {"what": SELECTOR, "counters": [["delay", "x"]]}}` exiles a spell and remembers what was chosen for it, and
  `{"resume_spell": SELECTOR}` puts that card onto the stack again as a copy of that spell
- `{"exile_after": SELECTOR}`: if this spell would be put into a graveyard, exile it instead. `may_play` has a field of
  the same name. `{"bottom_after": SELECTOR}` puts it on the bottom of its owner's library instead.
- `{"put_onto_battlefield": {"what": SELECTOR, "counters": [["finality", 1]]}}`: it enters with these counters.
  `create_token` has the same field.
- `{"put_onto_battlefield": {"what": SELECTOR, "gives": [{"add_subtype": "Zombie"}]}}`: "it's a Zombie in addition to its
  other types", from the moment it enters and for as long as it stays.

## Exiled until something leaves

- `{"exile_until_leaves": SELECTOR}`: until this leaves the battlefield. The cards go back to where they were, right
  after it left
- `{"exile_until": {"what": SELECTOR, "until": TRIGGER}}`: until that happens, whatever becomes of this: "until an opponent
  becomes the monarch". `{"leaves": {"is": SELECTOR}}` is until that permanent leaves: nothing is exiled if it isn't there any more
- `"was_exiled_with_this"` is a filter for what such a card became: "whenever you cast a spell exiled with this".
- `"exiled_with_this"` is a filter for the cards that abilities or costs of this exiled. "You may play cards exiled with
  this" is `{"play_from": {"zone": "exile", "what": "exiled_with_this"}}`. `{"exiled_by": "you"}` matches what an ability
  exiled while you controlled its source, also if that is gone

## Rules for players

What players can and can't do. As an ability: `{"rules_for": {"who": SELECTOR, "rules": [RULE], "if": CONDITION}}`; `who`
is `"you"` if left out, and `"that_player"` in the condition is the player in question. As an effect it has `until`
instead of `if`, and lasts until the end of the turn if that is left out.

| `RULE` | Meaning |
|---|---|
| `"hexproof"`, `"shroud"`, `{"protection": FILTER}`, `{"hexproof_from": FILTER}` | As for permanents |
| `{"ignores_shroud": FILTER}` | Can target these permanents as though they didn't have shroud |
| `{"ignores_hexproof": FILTER}`, `"ignores_hexproof_of_opponents"` | Can target these permanents, or opponents, as though they didn't have hexproof |
| `"no_max_hand_size"`, `{"max_hand_size": VALUE}`, `{"change_hand_size": VALUE}` | |
| `{"extra_lands": 1}`, `"any_number_of_lands"`, `"cant_play_lands"` | On each of their turns |
| `{"cant_play": FILTER}` | Lands like this |
| `{"spared_by_triggers": FILTER}` | Their own triggered abilities can't cause them to sacrifice or exile these permanents of theirs |
| `"discards_on_library"` | If an effect causes them to discard a card, they may put it on top of their library |
| `{"discards_on_library_for": WHO}` | The same only for spells and abilities of such a player |
| `"others_graveyards"` | They may play lands and cast spells from other graveyards as though those cards were in theirs: only what could be cast from there anyway, such as with flashback |
| `{"cant_be_made_to": ["sacrifice", "discard"]}` | Spells and abilities of opponents can't cause them to do it, also not as a choice or a cost |
| `{"cant_cast": {"what": FILTER, "from": ["graveyard"], "limit": 1}}` | Every part can be left out. With `limit`, not more than that many each turn. `"that_player"` in the filter is who would cast it. `"from_now": true`, for an effect: what they have cast before it doesn't count ("you can cast only one more spell this turn") |
| `{"cant_pay_with": {"life": true, "sacrifices": FILTER, "but_mana": true}}` | They can't pay life or sacrifice these to cast spells or to activate abilities, with `but_mana` other than mana abilities |
| `{"spells_gain": {"what": FILTER, "gives": [MODIFICATION], "next": true}}` | Spells like that have it as they are cast. With `next` only the next one |
| `{"cast_as_sorcery": FILTER}` | Only when they could cast a sorcery |
| `{"cant_activate": {"what": FILTER, "mana": false, "cards": false}}` | Abilities of these permanents; mana abilities only with `"mana": true`, only some with `"called": "loyalty"` or all others with `"except_called": "loyalty"`, and cards that are not on the battlefield (as for "sources with the chosen name") only with `"cards": true` |
| `"attacks_chosen_by_you"`, `"blocks_chosen_by_you"` | You choose which of their creatures attack (they still say whom, and creatures that they would have to pay for stay at home), and which of them block and how |
| `"blocks_chosen_by_attacker"` | The same by the attacking player |
| `{"cant_enter": {"what": FILTER, "from": ["graveyard", "library"]}}` | Cards of theirs can't enter the battlefield from there, or without `from` from anywhere. They stay where they are |
| `"hand_revealed"` | They play with their hand revealed |
| `{"may_do": {"cost": COST, "do": [EFFECTS]}}` | "Any time you could cast an instant, you may pay this. If you do, ...": a special action, which nobody can respond to. `"you"` in the effects is whoever does it |
| `{"change_mana": {...}}` | The same fields as the ability `change_mana`, for what they tap for mana |
| `{"activates_as_instant": {"called": "equip", "of": FILTER}}` | Such abilities, whenever they could cast an instant. `"loyalty"` is a name, too |
| `{"spells_cant_be_countered": FILTER}` | |
| `{"cant_be_countered": {"what": KIND, "by": {"only": "spells", "from": FILTER}}}` | The same for abilities as well: `KIND` is what a target can be, such as `{"ability": "any"}`. With `by` only by such spells and abilities, as for `cant_be_target_of` |
| `"plays_instead_of_countering"` | Spells that their spells and abilities would counter are exiled instead, and they may play these cards without paying their mana costs |
| `"copies_spells_once_more"` | Whenever they copy a spell they get one more, and may choose new targets for that one |
| `{"pays_life_for": {"color": "B", "spells": FILTER}}` | "For each {B} in a cost, you may pay 2 life rather than pay that mana". With `spells` only for one such symbol in the cost of each of these |
| `{"cant_be_attacked": {"by": FILTER, "planeswalkers": false, "battles": false}}` | "You or planeswalkers you control", "you or permanents you control" with both |
| `{"plots_from_library": {"plot": [{"its_mana": {}}]}}` | The top card of their library has this plot ability, and they may plot nonland cards from there |
| `{"special_action": {"name": "foretell", "less": 1, "any_turn": true}}` | Special actions (`foretell`, `plot`, `unlock`) cost them so much less generic mana, or more if it is negative; `morph` is for turning creatures face up. With `any_turn` they can foretell in the turns of others, too |
| `{"attack_cost": {...}}`, `{"block_cost": {...}}` | See [What attacking and blocking costs](#what-attacking-and-blocking-costs) |
| `{"max_attackers": 1}`, `{"attacks_with_at_most": 1}`, `{"blocks_with_at_most": 1}`, `{"blocks_in_all": 2}` | How many creatures can attack them, how many they can attack or block with, and "no more than two creatures can block each combat" |
| `{"must_attack_with_one": true}` | At least one of their creatures has to attack each combat if able. `{"near": "you"}` instead of `true`: you or a planeswalker you control, `{"player": "you"}`: only you |
| `"cant_gain_life"`, `"cant_lose_life"`, `"survive_damage"` | The last one: damage leaves them with 1 life or more |
| `"pays_life_from_library"` | Whenever they would pay life, they exile as many cards from the top of their library instead, if it has so many |
| `{"cant_gain_title": "monarch"}` | They can't become the monarch |
| `{"damage_leaves": 7}` | The same for who has so much life: damage leaves them with that |
| `"damage_costs_no_life"` | Damage is dealt to them, but it doesn't cause them to lose life |
| `"damage_as_infect"`, `"damage_as_wither"` | Damage is dealt to them as though its source had infect, or to their creatures as though it had wither |
| `{"instead_of_no_life": [EFFECTS]}` | "If your life total would be reduced to 0 or less, ... instead", for `"that_player"` |
| `{"instead_of_losing": {"do": [EFFECTS]}}` | "If you would lose the game, ... instead", for `"that_player"`; not if they give up or if somebody wins. With `"once": true` only the next time |
| `"no_loss_from_life"`, `"cant_lose"`, `"cant_win"` | The first one: 0 or less life is no reason to lose |
| `"cant_get_counters"`, `{"draw_limit": 1}`, `"cant_search"` | |
| `"cant_make_themselves_search"` | Spells and abilities that they control can't cause them to search their library |
| `"faces_choices_again"` | They face every villainous choice once more |
| `{"searches_top": 4}` | Searches only that many cards of a library |
| `{"instead_of_draw": {"do": [EFFECTS]}}` | "If you would draw a card, ... instead", see below |
| `"draws_from_bottom"` | They draw cards from the bottom of their library |
| `"controlled_while_searching"`, `"exiles_what_they_find"` | You make their decisions while they search their own library; what they find there is exiled, and you may play it with mana of any color |
| `{"untaps_at_most": {"what": FILTER, "count": 1}}` | Of the permanents like this that they control, no more than so many untap in their untap step. They choose which, and several limits all hold |
| `{"before_untapping": [EFFECTS]}` | Happens in their untap step before they untap anything, for `"that_player"` |
| `{"skip_step": "untap"}`, `"skips_extra_turns"` | `"begin_combat"` stands for the whole combat phase |
| `{"may_skip_step": {"step": "draw", "do": [EFFECTS]}}`, `{"may_skip_turn": {"do": [EFFECTS]}}` | They are asked as it would begin; this happens if they skip it |
| `{"change_mill": {"times": 2, "plus": 0}}`, `"proliferates_twice"` | |
| `{"change_scry": {"times": 1, "plus": 1, "surveil": false}}`, `"draws_instead_of_scrying"` | The same for the number of cards they scry, or surveil. The other one: they draw as many instead |
| `{"more_devotion": 1}` | Their devotion to each colour and each combination of colours is so much greater |
| `"gains_life_from_radiation"` | They gain the life that they would lose from rad counters |
| `{"shuffled_instead_of_entering": {"what": FILTER, "from": ["exile"]}}` | Such cards that would enter from there, or that were cast from there, are shuffled into their owners' libraries instead |
| `{"exiled_unless_cast": FILTER}` | Such permanents that would enter under their control without being cast are exiled instead |
| `{"keeps_mana": ["G"]}` | Unspent mana of these types stays |
| `{"mana_becomes": "C"}`, `"mana_burns"` | What happens to unspent mana that they would lose: it becomes mana of this type, or they lose that much life |
| `{"extra_vote": {"optional": true}}`, `"votes_chosen_by_you"` | See [Votes](#votes) |
| `{"change_cost": {...}}` | See [What costs more or less](#what-costs-more-or-less) |
| `{"sees_top_card": {"everyone": false}}`, `{"cant_target": FILTER}` | They may look at the top card of their library at any time, or everyone may, or with `"by_you": true` whoever this comes from; what they can't target |
| `{"must_target": FILTER}` | As they cast spells and activate abilities, they have to choose at least one of these permanents as a target if they can |
| `{"may_play": {...}}` | Cards from unusual places, or for another cost, see below |
| `{"exiled_instead_of_graveyard": FILTER}` | "If a card would be put into your graveyard from anywhere, exile it instead": what matches, such as `{"not": "token"}` |
| `{"hits_as_unblocked": FILTER}` | Such creatures of theirs have to assign their combat damage as though nothing blocked them. With the restriction `as_though_unblocked` of a creature its controller may choose |
| `"assigns_attackers_damage"` | They divide the combat damage of creatures that attack them among the blockers, instead of the attacking player |
| `"blocks_in_piles"` | Instead of declaring blockers they put creatures into piles, one for each attacker, and chance says which pile blocks which attacker |
| `{"reveals": FILTER}` | They play with matching cards in their hand revealed |
| `{"taps_others": {"what": FILTER, "only": {"spell": "any"}}}` | They may use the mana abilities with {T} of matching permanents that others control, and the mana can only be spent on this |
| `{"may_add_cost": {"what": FILTER, "cost": {"name": NAME, "cost": "{1}", "any_number": true}}}` | As they cast matching spells, they may pay this as well. `{"times_paid": NAME}` in what the same permanent makes them enter with is how often that was |
| `{"venture_limit": 1}` | They can't venture into the dungeon more often each turn |
| `{"no_legend_rule": FILTER}`, `{"cant_prevent_damage": FILTER}`, `{"cant_prevent_combat_damage": FILTER}` | The others are about damage from matching sources, whoever it is dealt to |

`instead_of_draw` is about one card each time, for `"that_player"`, who chooses if several of these fit. No effects at all
mean that the draw is skipped. A draw in `do` can be changed by others again, but not by this one. Its other fields:

| Field | Meaning |
|---|---|
| `"optional": true` | "You may instead" |
| `"except_first_in_draw_step": true` | "Except the first one you draw in each of your draw steps" |
| `"first": true` | "The first time you would draw a card each turn" |
| `"once": true` | "The next time you would draw a card this turn": for the effect `rules_for` |
| `"at_least": 2` | "If you would draw two or more cards": all of them at once, and `"that_much"` is how many |

`{"as_drawn": {"first": true, "what": FILTER, "do": [EFFECTS]}}` is an ability for "reveal the first card you draw each
turn as you draw it". The card is `"that"`. For the card itself it is put into `{"in": {"zone": "hand", ...}}`.

`{"may_play": {"from": "library", "what": FILTER}}` lets them play matching cards from the top of their library, their
`"graveyard"` or `"exile"`. Without `from` it is about what they can play anyway: `{"may_play": {"free": true}}` is "you may
cast spells without paying their mana costs", and `{"may_play": {"flash": true}}` "you may cast spells as though they had
flash". `{"not": {"type": "land"}}` in `what` leaves out lands. The other fields:

| Field | Meaning |
|---|---|
| `"free": true`, `"cost": COST` | Instead of the mana cost. `"this"` in the cost is the spell |
| `"plus": COST` | In addition to its other costs |
| `"once": true` | One card each turn. With `"in_all": true` that is one for all such rules of the same source together |
| `"flash": true`, `"any_mana": "color"` | |
| `"exile_after": true` | The spell is exiled instead of going to a graveyard |
| `"gives": [MODIFICATION]` | What the spell and the permanent get, also a land that is played. The spell has it before it is paid: "that spell has affinity for artifacts" |
| `"anyones": true` | Also cards that others own |
| `"by": "name"` | For `cast_as` |
| `"way": "sneak"` | Only by this way of the card: "using their sneak abilities" |
| `"then": [EFFECTS]` | "When you do, ...", if it is used up with that, see `once` |

As an effect, "until end of turn, you may cast spells from your graveyard" is the same rule. For some cards that were
picked before there is the effect [`may_play`](#building-blocks).

- `{"set_life": {"who": SELECTOR, "to": VALUE}}`, `{"exchange_life": [SELECTOR, SELECTOR]}`, and
  `{"exchange_life_with": {"who": SELECTOR, "what": SELECTOR, "toughness": false}}` with the power or toughness of a creature.
  `{"done_to": "you"}` is the life that was lost, and 0 for who gained some
- `"reverse_turn_order"`: the turns go round the other way from now on
- `{"skip_turn": SELECTOR}`, `{"skip_step": {"who": SELECTOR, "step": "draw"}}`: the next one
- `{"control_player": {"who": SELECTOR, "during": "next_turn", "extra_turn": true}}`: you make all of their decisions during
  that turn, or with `"next_combat"` during that combat phase. With `extra_turn` they get another turn after it, and with `"by": SELECTOR`
  another player makes the decisions. With
  `"resolving"` it is while this spell resolves, or the one that `"spell": SELECTOR` names
- `{"extra_phases": ["combat", "main"]}`: after this phase, in this order. `"beginning"` is untap, upkeep and draw
- `{"extra_turn": SELECTOR}`. In `{"extra_turn_with": {"who": SELECTOR, "begins": [EFFECTS]}}` and `{"extra_combat": {"begins":
  [EFFECTS]}}` these effects happen as that turn or combat phase begins: "during that turn, damage can't be prevented". The
  condition `"extra_turn"` is true in every extra turn. With `"after_first": true` the combat phase comes after the first one
  of this turn, if that is not over, and with `"after_second_main": true` after the second main phase, with another main phase behind it. `"only": FILTER` is "only land creatures can attack during that combat phase"

## Playing for ante

Only in games with `"ante": true` in their configuration. Everybody puts a random card of their deck into the zone `ante`
first, and whoever wins owns all of them.

- `{"ante": {"who": SELECTOR, "what": SELECTOR}}` puts those of these cards there that they own. `"done"` says whether there were any
- `{"change_owner": {"what": SELECTOR, "to": SELECTOR}}` changes who owns a card, for good

## Games within the game, and cards that are thrown

`"play_subgame"` has everybody play a game with their library as their deck (rule 730). Whoever didn't win it is `"last"`
afterwards.

`{"flip_card": {"at": SELECTOR, "what": FILTER}}` flips this card onto the table. What it lands on is `"last"`, as far as
`what` fits. Chance decides, see `thrown.rs`.

## Emblems, and abilities outside the battlefield

- `{"emblem": {"who": "you", "abilities": [ABILITY], "text": "..."}}`: the abilities work from the command zone as they
  would on the battlefield. `text` is what players read. With `"until": "end_of_turn"`, or another time, it is not an emblem
  but an effect that ends: "until end of turn, if you would draw a card, draw two cards instead"
- `{"static": {"in": ["graveyard"], "affects": FILTER, "gives": [{"add_keyword": {"flashback": [{"its_mana": {}}]}}]}}`
  gives something to cards outside the battlefield. `"lingers": true` keeps any such effect until the end of the turn in which the source left the battlefield. With `"stack"` it is for spells, also as they are cast. The filter
  `{"cast_from": ["exile"]}` asks where a spell comes from, and `{"first_each_turn": FILTER}` whether it is the first like
  that in this turn, `{"cast_as_number": 2}` whether it is the second spell of the turn, whoever cast it. `modify` can do the same with cards and spells for a while
- `{"in": {"zone": "graveyard", "ability": ABILITY}}`: the ability works while the card is there, and only there. Triggers
  and activated abilities have a field `from` instead. With `"from": "stack"` an activated ability is one of the spell

## The monarch, dungeons, the Ring and other things that rules keep track of

The abilities that come with these are part of the engine, which shows them in the command zone.

| Effect | Trigger | Condition or value |
|---|---|---|
| `{"gain_title": {"who": "you", "title": "monarch"}}`, also `"initiative"`, `"citys_blessing"` and `"enduring_story"` | `{"gains_title": {"who": "you", "title": "monarch"}}` | `{"has_title": {"who": "you", "title": "monarch"}}`, with `"as_turn_began": true` whether they had it then |
| `{"venture": {}}`, or `{"venture": {"into": "Undercity"}}` | `{"ventures": "you"}`, `{"completes_dungeon": "you"}` | `{"completed_dungeon": "NAME"}`, `{"tally": {"of": "dungeons"}}` (how many were completed), `dungeon_names` (with different names) |
| `{"the_ring_tempts": "you"}` | `{"ring_tempts": "you"}`; `"that"` is the Ring-bearer | the filter `"ring_bearer"`, `{"tally": {"of": "ring_temptations"}}` |
| `{"speed_up": "you"}`, `{"slow_down": "you"}` (not below 1) | | `{"tally": {"of": "speed"}}`; "max speed" is `{"at_least": [{"tally": {"of": "speed"}}, 4]}` |
| | | `{"tally": {"of": "commander_casts"}}`: how often they cast a commander from the command zone. `extra_turns`: how many they had this game |
| `{"set_time": "night"}` | `"time_changes"` (from day to night or back) | `{"time": "day"}` |

- "Your Ring-bearer" is `{"all": ["ring_bearer", {"controller": "you"}]}`
- The keywords `ascend`, `storied`, `daybound`, `nightbound` and `start_your_engines` do everything by themselves on permanents. An
  instant or sorcery with ascend starts with
  `{"if": {"is": {"at_least": [{"count": {"controller": "you"}}, 10]}, "then": [{"gain_title": {"title": "citys_blessing"}}]}}`
- Rad counters are `{"get_counters": {"kind": "rad"}}`
- `{"among": {"those": SELECTOR, "what": FILTER}}` selects some of them: "for each nonland card milled this way" is
  `{"count_sel": {"among": {"those": "last", "what": {"not": {"type": "land"}}}}}`
- `{"controller_sacrifices": SELECTOR}`: "that creature's controller sacrifices it"

A dungeon is a card that waits outside of the game. Those of real Magic are in `tools/cardgen/dungeons.py`. Rooms are numbered from 0, which is the top one, and `next` says
where they lead. What a room does is an ordinary body with targets and effects. Dungeons with a subtype can only be
entered by `into`:

```json
{"name": "Old Cellar", "types": ["dungeon"], "rooms": [
  {"name": "Door", "next": [1, 2], "do": {"effects": [{"gain_life": {"amount": 1}}]}, "text": "You gain 1 life."},
  {"name": "Pantry", "next": [3], "do": {"effects": [{"scry": 1}]}, "text": "Scry 1."},
  {"name": "Well", "next": [3], "do": {"effects": [{"mill": {"count": 2}}]}, "text": "Mill two cards."},
  {"name": "Vault", "do": {"effects": [{"draw": {"count": 2}}]}, "text": "Draw two cards."}
]}
```

## Copies

`{"create_copy": {"of": SELECTOR, "count": 1, "except": [...]}}` makes tokens (with `attached` and `counters` as in `create_token`), and
`{"become_copy": {"what": "this", "of": SELECTOR, "until": "end_of_turn", "except": [...]}}` changes a permanent;
without `until` it stays that way. `except` is a list of modifications that later copies have too:
`[{"set_name": "Husk"}, {"set_pt": [4, 4]}, {"add_keyword": "haste"}, "no_mana_cost"]`. `"this_ability"` in it is
the ability that says so.

**Spells and abilities**: `{"copy_spell": {"what": {"target": 0}, "count": 1, "new_targets": true, "except": [...]}}` puts
copies on the stack, and `last` are the copies then. With `"aimed_at": SELECTOR` there is one copy for each of
these that the spell could target, and that is its only target. `{"new_targets": SELECTOR}` lets you choose new targets,
and `{"change_targets": {"of": SELECTOR, "to": SELECTOR, "only": KIND}}` changes all of them, or none if that is
impossible, and with `"one": true` only one of them: to these, or to
something of this kind. With `"random": true` each of them becomes any legal one of these at random, which can be the same
again. A copy of a permanent spell becomes a token.

**Phasing**: `{"phase_out": {"what": SELECTOR}}`. More fields: `until_this_leaves` (it stays away until the source
leaves), `tapped` (it phases in tapped), and `back` (a filter: phased-out permanents like this phase in at the same time).
With `"until": TRIGGER` it stays away until that happens. What phased out is `last`, and `{"modify": {"what": "last", "gives": [{"rule": "cant_phase_in"}], "until": ...}}` keeps it
away. The rule for players `cant_phase_in` keeps everything away, and the restriction `cant_phase_out` keeps a permanent
here. (Another restriction of this kind is `cant_be_sacrificed`, which counts for costs as well.) The keyword is `"phasing"`; the triggers are `{"does": {"what": FILTER, "word": "phases out"}}` and `"phases in"`.

**Exchanges**: `{"exchange_control": [SELECTOR, SELECTOR]}`, of permanents or spells, or `[{"target": 0}]` with both as its
targets. What changed hands is `last`; that is nothing if the exchange is impossible.

**Words of a text** (rule 612): `{"change_text": {"what": SELECTOR, "words": ["color", "land_type"], "until": ...}}` lets the
controller choose a word of one of these kinds (`color`, `land_type` for the five basic ones, `creature_type`) and another
word of the same kind, which takes its place everywhere in the text and the type line of spells and permanents. With
`"to": "Vampire"` the new word is given, and `"not": ["Wall"]` can't be chosen. Names and mana symbols are no such words, and
neither are abilities that something else gave. Tokens that the changed text creates get other colours, types and names.
Without `until` it lasts. `{"exchange_text": {"what": [SELECTOR, SELECTOR], "until": ...}}` exchanges the text boxes of two
creatures; `this` may still be entering. `{"exchange_power": {"what": [SELECTOR, SELECTOR], "until": ...}}` exchanges their
power, until the end of the turn if nothing is said.

**Cards**: `{"copy_named": "Shock"}` makes a copy of the card with this name in exile, to cast it. `{"copy_cards": {"what": SELECTOR, "count": 1}}` makes copies next to the cards, which can be cast while
something resolves (`cast`, with `last`) and are gone afterwards. With `"into": "exile"` the copies are made there, also of
a card that is gone. The value `"times_resolved"` counts how often this player has resolved a spell with this name.
`{"encode": {"what": SELECTOR, "on": SELECTOR}}` ties an exiled card to a creature, which is then its `"host"`
(the keyword `"cipher"` does all of it).

**Preparation cards**: `{"prepare": SELECTOR}` and `{"unprepare": SELECTOR}`. While a permanent is prepared, its controller
may cast a copy of the spell in `faces` in the way `"prepared"`. The filter `{"marked": "prepared"}` asks for it.

## Companions

`"companion": RULE` says what every card of the starting deck, with the commander, has to be like: `{"every": FILTER}`,
`{"different_names": FILTER}` and `{"shared_type": FILTER}` (about the cards that match), or `{"larger": 20}` (cards more than
the format asks for, `min_deck` in the configuration of the game). A player with such a card in the sideboard is asked before
the first hands are drawn. Three filters are made for this: `"has_activated"` (an activated ability), `"has_other_ability"` (one that is no mana
ability) and `"repeats_mana_symbol"`.

## Conspiracies

A card with the type `conspiracy` belongs into the sideboard. Before the first hands are drawn, its owner is asked whether to
start with it in the command zone, where it stays. All of its abilities work there, `as_enters` happens as it is put
there, and an activated ability needs `"from": "command"`. With the keywords `"hidden_agenda"` and `"double_agenda"` it
starts face down and has one or two chosen names, `{"chosen": "name"}`, which others see once it is turned face up.

`beginning` holds what it changes about the start of the game; every field can be left out:

| Field | Meaning |
|---|---|
| `"deck": RULE` | It can only be used with such a deck, as for [companions](#companions) |
| `"smaller_deck": 5` | The deck needs so many cards less. Formats look at this |
| `"hand": 5` | The size of the starting hand |
| `"more_hands": 1` | Draw another hand as well, and keep only one of them before mulligans |
| `"starts": true` | Take the first turn |
| `"endless": ["Forest"]` | There are always more of these cards outside the game |

Cards that do something in the draft itself ask for what was noted or removed then. A deck lists it in `drafted`:
`[{"with": "Lurking Automaton", "number": 7}]`, with the fields `number`, `words`, `players`, `removed` and `exiled`. The
filter `{"drafted": {"with": NAME, "by": "name"}}` (or `creature_type`, `color`, `exiled`) is about what was noted with
cards of this name, and `{"draft_number": NAME}`, `{"draft_removed": {"with": NAME, "what": FILTER}}`,
`{"noted_players": NAME}` and, for mana, `{"noted_colors": NAME}` are the values and selectors.

`{"now": SELECTOR}` in an ability that an effect gives is what the selector means as the effect begins, from then on: with
`{"damage": {"amount": 1, "to": {"now": {"controller_of": "that"}}}}` in it, "it gains 'At the beginning of that player's upkeep, this deals
1 damage to that player.'" stays about the same player.

Two conditions are made for conspiracies: `"pool_used"` (no card but basic lands was left outside the game when it started) and
`{"first_upkeep": SELECTOR}` (these players together had one upkeep so far). "At the beginning of the first upkeep" has the
latter as its `while`, with `"each_player"`.

## Attractions

A card with the subtype `"Attraction"` has `lights`, the numbers that are lit up on each version of it: `[[2, 6], [3, 6]]`. It
belongs into the Attraction deck of a player (`attractions` of a seat), as `"Name"` for any version or as `"Name (2, 6)"` for
one of them. Instead of into a hand, a library or a graveyard it goes to the command zone.

- `{"open_attraction": {"count": 1, "who": "you"}}`
- `{"roll_dice": {"sides": 6, "visit": true}}` rolls to visit your Attractions. That happens by itself in the first main phase
- "Visit" is `{"triggered": {"when": {"does": {"who": "you", "word": "visits an Attraction", "what": "this"}}, "do": ...}}`. The
  other words are `"opens an Attraction"` and `"claims a prize"`; the last one is up to the card, as an effect of the same form
- `{"rolls_dice": {"at_least": 6, "at_most": 6, "to_visit": true}}` triggers when a 6 decides what is visited

## Stickers

A sheet of stickers is a card of its own that is never in a deck (`"token": true`), only among the `stickers` of a seat:

```json
{"name": "Loud Purple Goose", "token": true, "stickers": {
  "names": ["Loud", "Purple", "Goose"], "art": 3,
  "abilities": [{"cost": 3, "gives": [{"add_keyword": "flying"}], "text": "Flying."}],
  "sizes": [{"cost": 2, "power": 1, "toughness": 4}]}}
```

`cost` is in tickets, which are counters on a player: `{"get_counters": {"kind": "ticket", "count": 2}}`. An ability sticker
only has `add_ability` and `add_keyword`. The engine asks where a word goes in the name.

- `{"put_sticker": {"on": SELECTOR, "kinds": ["name"], "up_to": 1, "free_up_to": "x"}}`: the player may put one of their stickers
  on something of these that they own. The kinds are `name`, `ability`, `power_and_toughness` and `art`; without `kinds` it is
  any of them. With `free_up_to` it costs no tickets, but the cost has to be at most that. `"last"` is where it went
- The filter `{"stickered": "name"}`, or `{"stickered": null}` for any kind
- `{"stickers": {"on": SELECTOR, "kind": "name", "count": "stickers"}}` is a number: how many stickers there are, or with another
  `count` the `"power"`, `"toughness"`, `"vowels"` or `{"letter": "e"}` on them. `"newest": true` is only about the last one,
  `at_least` and `at_most` about the letters in a word, and `"begins_as_chosen": true` about the letter from `choose`
- `{"does": {"who": "you", "word": "puts a sticker", "what": FILTER}}`, or `"puts a name sticker"` and so on
- The modifications `{"add_sticker_abilities": SELECTOR}` (all that ability stickers on these say) and
  `{"add_word": {"word": "Loud", "after": 0}}`
- The keyword `{"sticker_kicker": "{1}"}` does everything by itself, and counts as a kicker

## Face-down cards

The keywords `morph`, `megamorph` and `disguise` do everything by themselves: casting the card face down for {3}
and turning it up. Effects: `{"manifest": {"what": SELECTOR, "who": SELECTOR, "cloak": false, "tapped": false}}` for cards from anywhere,
`"manifest_dread"`, `{"turn_face_up": SELECTOR}`, `{"turn_face_down": SELECTOR}` and
`{"exile_face_down": {"what": SELECTOR, "seen_by": "you", "by_controller": true}}`. Without `seen_by` nobody may look
at them, with `by_controller` whoever controls the permanent that exiled them may. `{"shuffle_pile": "last"}` mixes such cards so
that nobody knows which is which. A player who picks a card that they may not look at gets one of those at random (406.4). The trigger `{"turned_face_up": "this"}`, the ability
`{"as_turned_face_up": [EFFECTS]}` (before anyone can respond) and the filter `"face_down"` belong to them. The filter
`{"card_type": "creature"}` is about the card itself, whatever it looks like: "if it's a creature card". Players do
`"manifests dread"` (to the card that went to the graveyard) and `"turns a permanent face up"`, see `does`.

`{"turn_face_down_as": {"what": SELECTOR, "looks": [MODIFICATIONS]}}` says what it is then: "it's a 2/2 Horror creature".
`{"put_onto_battlefield": {"what": SELECTOR, "face_down": [MODIFICATIONS]}}` puts any card there as a 2/2 creature, or as
what the modifications make of that: `[{"add_type": "artifact"}, {"set_creature_types": ["Cyberman"]}]`.
`"masked": true` in `cast` has a creature card cast as a 2/2 creature that is turned face up just before it is tapped, or
deals or is dealt damage. Only creatures that `masked` mana could have paid for are offered.

Soulbond is a keyword as well. `{"pair": {"what": "this", "with": SELECTOR}}` pairs two creatures of yours for as long as
both remain that, the filter `"paired"` finds them, and `{"partner_of": "this"}` is the other one.

The rule `{"may_look_at": FILTER}` lets players look at face-down cards: `{"rules_for": {"rules": [{"may_look_at":
"exiled_with_this"}]}}`. Who could look at a card in exile once may go on doing so (406.3), and nobody can play a face-down
card that they can't see, whatever `may_play` says. `turn_face_up` works for cards in exile, too.

`{"hideaway": 4}` is a keyword. The ability that plays the card later says so itself:
`{"cast": {"what": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}, "play": true}}`.

## Auras on players

`"enchant_player": "any"` stands where other Auras have `enchant`. `"enchanted_player"` is the selector for that player:
"creatures enchanted player controls" are `{"controlled_by": "enchanted_player"}`, and "whenever enchanted player casts a
spell" is `{"casts_spell": {"who": "any"}}` with `"while": {"are_among": ["that_player", "enchanted_player"]}`.
`{"unattach": SELECTOR}`, `{"attach": {"what": "this", "to": SELECTOR}}` and `attached_to` in `put_onto_battlefield` take players too.

## Levels

A Class, a creature with level up, a Spacecraft and a Case have no part of their own. Their abilities ask for a mark or for
counters, as in `{"static": {"affects": "this", "gives": [...], "if": {"matches": ["this", {"marked": "level 2"}]}}}`:

- Class: an activated ability gives the mark `level 2` for ever, and only one with `level 2` can get `level 3`. "When this
  becomes level 3" is `{"becomes": {"what": "this", "word": "level 3"}}`
- Level up: the keyword `{"level_up": COST}`, and level counters
- Spacecraft and Planets: the keyword `"station"`, and charge counters
- Case: at the end step it gets the mark `solved`, if its condition is true
- "∞" abilities: the mark `harnessed`, from the keyword action `harness`

Craft has no part of its own either. It is an activated ability with `"sorcery_speed": true` and `"called": "craft"`, whose
cost exiles the permanent and the materials, and which puts it back with its other side up:
`{"activated": {"cost": [{"mana": "{5}"}, "exile_this", {"exile": {"what": FILTER, "from": "battlefield", "or_from": "graveyard",
"count": 2}}], "sorcery_speed": true, "called": "craft", "do": {"effects": [{"put_onto_battlefield": {"what": "this",
"transformed": true}}]}}}`. "One or more" is `"until": {"at_least": [{"count_sel": "last"}, 1]}` in place of `count`, and the other
side finds its materials with `exiled_with_this`. `craft(…)` in `tools/cardgen/hand_more.py` writes all this.

`{"unmark": {"what": SELECTOR, "word": "suspected"}}` takes a mark away, with everything that came with it.

## Sagas

A Saga has the subtype and one trigger for each chapter: `{"triggered": {"when": {"chapter": [1, 2]}, "do": BODY}}`.
Its lore counters and its end come by themselves.

### Keyword actions

"Populate", "bolster 2" or "this connives" are data as well, in
[`crates/core/src/actions.json`](../crates/core/src/actions.json). A card says `{"action": "populate"}`,
`{"action": {"bolster": 2}}` or `{"action": {"connive": {"what": {"target": 0}, "number": 2}}}`, and [KEYWORDS.md](KEYWORDS.md)
lists them. An entry has `name`, `takes`, `text` and `do`, which is a list of effects:

- `takes` names what it needs: `number`, `what` (an object), `who` (a player) or others, with what counts if a card does not
  say it, or `null` if it has to. With only one, a card gives it directly.
- `number`, `what` and `who` are settled before the first effect happens.
- `{"does": {"word": "explores"}}` in it makes `{"does": {"what": FILTER, "word": "explores"}}` trigger. With
  `"to": SELECTOR` it says what it was done to, which is `"aimed"` for the ability that triggers. With `who` it is
  about a player: "whenever you investigate" is `{"does": {"who": "you", "word": "investigates"}}`.

## Targets that belong together

An entry in `targets` can have a `limit` like a `pick`: `{"what": KIND, "max": 2, "limit": {"different": "controller"}}`
for "two target creatures controlled by different players". A later entry can be about an earlier one: "target player"
and `{"permanent": {"controlled_by": {"target": 0}}}` for "target creature that player controls". Only what can still be
completed is offered, and both are checked again on resolution.

## Triggers

What a triggered ability waits for: `{"enters": FILTER}`, `dies`, `leaves`, `attacks`, `becomes_tapped`,
`{"casts_spell": {"who": "you", "what": FILTER, "targets": FILTER}}`, `{"copies_spell": {"who": "you", "what": FILTER}}`, `{"deals_damage": {"source": FILTER, "to": "player"}}`,
`{"gains_life": "you"}`, `{"sacrifices": {"what": FILTER}}`, `{"attack_with": {"what": FILTER, "at_least": 2}}`,
`{"moves": {"what": FILTER, "from": "graveyard"}}`, `{"cycles": {"what": "this"}}`, `{"searches_library": "opponent"}`,
`{"activates": {"who": "you", "of": FILTER, "called": "exhaust", "targets": FILTER, "not_mana": true, "with_tap": false}}` (where every
part can be left out; `"that"` is the ability on the stack) and more; see `enum Trigger`. With `"x_in_cost": true` only abilities
with {X} in their cost count, with `"only_mana": true` only mana abilities (the amount is the mana), and with `"from": "graveyard"` only those that are used there (without it only those of permanents).

`{"causes_trigger": {"by": TRIGGER}}`: "whenever a creature entering causes a triggered ability of that creature to trigger".
`"that"` is this ability on the stack. With `"of_any": true` it is about abilities of anything.

`{"becomes_target": {"what": FILTER, "by": "opponent"}}` is about permanents: "whenever a creature you control becomes the
target of a spell or ability an opponent controls". `"of": FILTER` says of which spells or abilities, and `"player": "you"`
adds players, and `"spells": true` such spells: "a creature or creature spell you control". `"that"` is the spell or ability, `"that_player"` who controls it, and `"aimed"` the permanent.
`{"put_on_stack": "single_target"}` is a spell or ability that is put onto the stack, in whatever way, and has one target.
`{"chooses_targets": {"who": "any"}}` with `"one_or_more": true` is "whenever a player chooses one or more targets", also by
changing them; `"except_by": FILTER` leaves out what the abilities of such a permanent change.

`{"moves": {"what": "this", "to": "graveyard"}}` with `"from": "graveyard"` in the ability is "when this is put into a
graveyard from anywhere": it works there, wherever the card came from.

What a spell or ability does, and not a cost, is `{"caused": {"by": "opponent", "of": FILTER, "event": TRIGGER}}`: "when a
spell or ability an opponent controls causes you to discard this". `{"countered": FILTER}`, `{"destroyed": FILTER}`,
`{"mills": {"who": "any", "what": FILTER}}`, `{"shuffles": "opponent"}` and `{"loses_game": "any"}` go well with it.

- `{"attacks_alone": FILTER}` (the only attacker), `{"becomes_blocked": FILTER}`, `{"blocked_by_many": {"who": FILTER, "at_least": 2}}`, `{"becomes_untapped": FILTER}`, `{"is_dealt_damage": FILTER}`, each about
  a permanent, which is `"that"`
- `{"loses_life": "opponent"}`, and `{"commits_crime": "you"}`: they target an opponent, something that an opponent controls or a
  card in an opponent's graveyard (rule 701.65)
- `combat_only` and `noncombat_only` in triggers about damage: only such damage
- `{"while_here": TRIGGER}` only counts what happens while the source is there: "exiled with this on the battlefield"
- `{"state": CONDITION}`: "when you control no Islands" (rule 603.8). It triggers as soon as that is true, and again only
  after it has left the stack
- `{"becomes_attached": {"what": FILTER, "to": FILTER}}` and `{"becomes_unattached": {"what": "this"}}`: `"that"` is the
  permanent on the other side. What enters attached to something became attached to it
- `{"is_dealt": {"what": "this", "by": FILTER, "combat_only": true, "at_least": 3}}`. With `"source": true` it is
  "whenever a source deals damage to this": once for each source, which is `"that"`. With `"aimed": true` it is only
  about damage from spells and abilities that target it. Also `at_least` and `at_most` in
  `deals_damage`: so much at once. In `deals_damage`, `"that"` is the permanent that was dealt damage; for a player, and with
  `"to": "anything"`, it is the source
- `{"scries": "you"}` and `{"surveils": "you"}`: `"that_much"` is how many cards were really looked at. After the
  effect `surveil`, `"last"` are the cards that it put into the graveyard
- `{"damage_prevented": {"to": "you"}}`: "whenever damage that would be dealt to you is prevented", by whatever. All damage
  that is prevented at the same time is `"that_much"`
- `{"draws_card": {"who": "opponent", "first_of_draw_step": false}}`: "except the first one they draw in each of their draw steps"
- `{"attack_with": {"at_least": 2, "exactly": true}}`, and `"total_power": 12`
- `{"attacks_a": {"what": "this", "permanent": {"type": "planeswalker"}}}`: "attacks a planeswalker"
- `{"player_loses_counters": {"who": "you", "kind": "energy"}}`: they pay or lose some; `"that_much"` is how many
- `{"tapped_not_to_attack": FILTER}`: `becomes_tapped`, but not because it is declared as an attacker
- `{"regenerates": {"what": FILTER, "this_way": true}}`: with `this_way` only through the spell or ability that waits for it
- `{"loses_control": {"what": FILTER}}`: "when you lose control of this", also as it leaves the battlefield. `"that"` is what it was.
  With `"to": "opponent"` only if such a player has it now. With `"who": "opponent", "to": "you"` it is "when you gain control of
  this from another player", and triggers for the player who has it now
- `{"plays_land": {"from": "exile"}}`; `from` in `moves` can be a list of zones

With `one_or_more`, or if several creatures attack together, `"those"` are all of them: "whenever you attack with two or more
creatures, those creatures get +1/+1".

More fields of a triggered ability:

| Field | |
|---|---|
| `if` | "If" right after the event: checked as it triggers and again as it resolves |
| `while` | Checked only as it triggers: "whenever this attacks while you control a Dragon" |
| `one_or_more` | Once for everything that happens at the same time. `"that_much"` is how many there were, or the damage |
| `players_too` | "To one or more players": only once, however many players there are, and `"those_players"` are all of them. Without `one_or_more` once for each source |
| `each_counter` | Once for each counter that is put on something or taken away, and not once for all of them |
| `nth` | Only for the n-th such event of the turn, by the same player or about the same object: "your second spell each turn" |
| `once_per_turn`, `"times_per_turn": 2`, `only_once` | "This ability triggers only once each turn", or only twice, or only once at all |
| `from` | Where the card is: `"graveyard"`, `"exile"`, or `"stack"` for "when you cast this spell" |
| `amount` | A value that is counted as it triggers and is `"that_much"` as it resolves, as storm needs it |

Marks and names tell abilities about each other. `{"becomes": {"what": FILTER, "word": "monstrous"}}` triggers when
something gets that mark. `{"any_of": [TRIGGER, TRIGGER]}` is one ability with several events. `{"does": {"what": FILTER, "word": "exploits"}}` triggers when the effect
`{"does": {"word": "exploits"}}` says so. With `who`, it is about what that player does, or a permanent that they control: `{"does": {"who": "you", "word": "wins a clash"}}`. `{"does": {"what": FILTER, "word": "crews", "to": "this"}}` says what it was done to, and that is `"aimed"`. The engine itself says `"is sacrificed for emerge"` and `"is tapped for"` (to pay a cost) about a
permanent, with the spell or the source of the ability in `to`, and `"pays its echo cost"`, `"pays its cumulative upkeep"` (with how much black and red mana was spent as `"that_much"`), `"doesn't pay its cumulative upkeep"`. `"expends 4"` is the fourth mana that a player spends in a turn. `{"loses_counters": {"what": FILTER, "kind": "time", "last": true}}` is for
"when the last is removed".

### What happened this turn

The same patterns ask about the past. `{"happened": TRIGGER}` is how often it happened this turn, `{"total_of": TRIGGER}`
adds up the amounts, and the filter `{"this_turn": TRIGGER}` matches what `"that"` was in such an event. With `moves` it matches the card in its new
zone: "that was put there from the battlefield this turn" is `{"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}`.
`{"objects_of": TRIGGER}` and `{"players_of": TRIGGER}` are how many different ones there were, and `{"most_of": TRIGGER}` is the
greatest amount that one such event was about:

- "if a creature died this turn": `{"at_least": [{"happened": {"dies": {"type": "creature"}}}, 1]}`
- "the life you gained this turn": `{"total_of": {"gains_life": "you"}}`
- "a creature dealt damage by this creature this turn":
  `{"this_turn": {"deals_damage": {"source": "this", "to": "creature"}}}`
- "for each creature that attacked this turn": `{"objects_of": {"attacks": {"type": "creature"}}}`
- "if you created a token this turn": `{"creates": {}}`, "if a creature was dealt excess damage this turn":
  `{"is_dealt_excess": {"what": {"type": "creature"}}}`. As triggers, `"that"` is the token, and `"that_much"` the excess damage
- a creature spell of yours that an opponent's spell or ability countered this turn:
  `{"caused": {"by": "opponent", "event": {"countered": FILTER}}}`. What did it is remembered with the event

### Other times

These conditions ask the same questions about another time:

- `{"last_turn": {"is": CONDITION}}`: "this turn" in it means the turn before this one, and with `"of": SELECTOR` the last
  turn of one of these players. "If no spells were cast last turn" is
  `{"last_turn": {"is": {"not": {"at_least": [{"happened": {"casts_spell": {"who": "any"}}}, 1]}}}}`. With `"since": "its_start"`
  it is also true for what happened after that turn began, up to now ("since your last upkeep"), and with `"its_end"` only for what came after it
- `{"came_since_upkeep": SELECTOR}`: it came under its controller's control since the beginning of their last upkeep
- How things were as this turn began: the filter `"began_untapped"`, and the values `{"hand_at_turn_start": SELECTOR}` and
  `{"life_at_turn_start": SELECTOR}`. `{"life_before": SELECTOR}` is their life as the spell or ability began to resolve
- `{"last_combat": {"is": CONDITION, "of": SELECTOR}}`: the same about the combat phase before this one, in a turn of one of these
- `{"this_combat": CONDITION}` and `{"this_step": CONDITION}`: only what happened since the last combat, or the last step, began
- `{"as_cast": 0}`: whether the first condition in the card's `as_cast` was true when it was cast: "if you controlled a
  Dragon as you cast this spell". Never for a copy
- `{"cast_this_game": "Rat"}` is how many spells with this name you have cast this game, `{"cast_this_game": null}` all of
  them, `{"cycled_this_game": "Rat"}` how many of these cards you have cycled, `"players_lost"` how many players have lost the game,
  and `{"tally": {"of": "turns"}}` how many turns you have begun. The condition `{"struck_by": {"who": SELECTOR, "by": "Rat"}}` is
  true if a creature with this name has dealt combat damage to them this game

## What an effect did

These selectors and values are for the effects after it, in the same spell or ability:

- `"moved"`: what the latest effect destroyed, exiled, sacrificed, discarded, milled, returned or countered, as it was before, tokens
  too, and without what couldn't be countered. "For each creature destroyed this way" is `{"count_sel": {"among": {"those": "moved", "what": {"type": "creature"}}}}`,
  and `{"controller_of": "that"}` in a `for_each` over it is who controlled it. `{"moved_to": "graveyard"}` leaves out what went
  elsewhere, such as a creature that was exiled instead of dying
- `"drawn"`: the cards that the latest effect let somebody draw: "draw a card and reveal it"
- `"last"` are the cards in their new zone, so use it to do something with them: "return the exiled cards"
- `"affected"`: the players and permanents that the latest effect dealt damage to, or that lost or gained life or drew.
  `{"done_to": SELECTOR}` is how much: "you gain life equal to the life lost this way" is `{"done_to": "affected"}`.
  After `put_counters` it is how many counters each one got
  `{"excess_on": SELECTOR}` is the excess damage (rule 120.10)
- `"agreed"`: the players who said yes to the latest `may` or `pay`

```json
{"effects": [
  {"lose_life": {"who": "each_opponent", "amount": 3}},
  {"gain_life": {"amount": {"done_to": "affected"}}}
]}
```

Tokens that one `for_each` makes are created at the same time, and what each player discards or sacrifices leaves at the
same time, after everybody has chosen (rule 101.4).

## Not the same for each player

In the amount of an effect for several players, `"whom"` is the one it is about: "each player loses 1 life for each creature
they control" is `{"lose_life": {"who": "each_player", "amount": {"count": {"all": [{"type": "creature"}, {"controlled_by": "whom"}]}}}}`.

- `{"players_who": ["each_opponent", CONDITION]}` are those for whom it is true, with `"whom"` in the condition:
  "each opponent who has three or more poison counters"
- `{"half": {"of": VALUE, "rounded_up": true}}`: "half their life, rounded up". `{"power_of_two": VALUE}` is 2 to the power of it
- `{"happened_to": {"what": TRIGGER, "who": "whom"}}` counts what happened this turn to these players: "each opponent who was
  dealt damage this turn". With `"total": true` it adds up the amounts, and with `"different": true` every object counts only once
- `{"pick": {"who": "each_player", "from": {"cards_in": {"zone": "hand", "who": "that_player"}}, "up_to": true}}`: everybody
  chooses, and the next effect moves all of the cards at once ("each player may put a land card from their hand ...")

Nobody can say yes to a `may` that starts with discarding or sacrificing more than there is (rule 608.2d). With
`"villainous": true` they can: `{"may": {"who": SELECTOR, "do": [EFFECTS], "otherwise": [EFFECTS], "villainous": true}}` is
"faces a villainous choice", where also the impossible can be chosen (rule 701.55).

The filter of a `sacrifice` is read as the player who sacrifices, for "with the greatest power among creatures they
control". `"among": SELECTOR` next to it is read as you: "a creature that dealt combat damage to you this turn".

More for "each player ...":

- `{"lowest": {"among": "each_player", "value": VALUE}}` and `highest`, also among objects, each of which is `"whom"`: with `"that_player"` in the value, "the number of lands
  controlled by the player who controls the fewest"
- `{"share": {"of": VALUE, "parts": 3, "rounded_up": true}}` is a third of a number. "X damage divided evenly, rounded down, among
  any number of targets" has `{"count_sel": {"target": 0}}` as its `parts`
- `{"add_up": VALUE}` adds to a sum for `"that_player"`, and `{"added_up": SELECTOR}` is the sum for these players. "Each player
  may pay any amount of mana. Then each player searches for up to X cards, where X is the total amount paid this way" is a
  `pay` with `"then": [{"add_up": "x"}]` and `{"added_up": "each_player"}` after it
- `{"note_objects": SELECTOR}` remembers these permanents for as long as the source is there, for the filter `"noted"`: "that
  hasn't been phased out with this". `"last_noted"` is what it remembered last, `"all_noted"` everything.
  `{"note_copy": SELECTOR}` remembers what something looks like (its copiable values), and the modification
  `"become_noted"` makes something a copy of that
- `{"exiled_with": {"what": SELECTOR, "with": SELECTOR}}`: from now on these cards count as exiled with another object, such as a
  token that got the other half of the ability
- `{"piles": [SELECTOR, SELECTOR]}` makes them `"last"` and `"rest"`, for `choose_pile`
- `{"note": "one"}` makes `{"chose": "one"}` true until the next note: "repeat this process until no one does"
- In a cost, `{"do": [{"note": "modified"}]}` tells the spell which of two ways it was paid, and the question shows the word
- `{"starting_with": SELECTOR}` is everybody in turn order from this player on, also in a `for_each`, and `{"left_of": SELECTOR}` and
  `{"right_of": SELECTOR}` are the next and the last player in turn order
- `{"set_life": {"who": "each_player", "to": VALUE}}` can be another number for each `"whom"`
- `{"they_scry": {"who": SELECTOR, "count": 1}}`, with `"surveil": true` for that

Everybody finishes a step before anybody begins the next one, so "each player sacrifices all permanents they control, then
draws that many cards" are two effects, and not a `for_each`.

### Votes

`{"vote": {"for": {"words": ["death", "taxes"]}}}`: you vote first and then the others in turn order (rule 701.38). With
`{"objects": SELECTOR}`, `"players"` or `"other_players"` they vote for permanents, cards or players, and with
`{"numbers": [VALUE, VALUE]}` for a number from the first to the second. `"secret": true` keeps the votes
hidden until all of them are there, and with `"optional": true` they can vote for nothing. For the effects after it:

| | |
|---|---|
| `{"votes": "death"}`, `{"votes_for": SELECTOR}` | Values: how many there were for a word, or for these players or objects |
| `"voted"`, `"most_voted"` | What got votes, or the most of them or tied |
| `{"voters": "death"}`, `{"voters_of_number": VALUE}` | Who voted for it, once for each vote |
| `"highest_vote"`, `"lowest_vote"`, `{"voted_number": SELECTOR}` | The highest and the lowest number with a vote, and the one that these players chose |
| `"voted_as_you"`, `"voted_differently"` | The opponents who voted for something that you voted for, or did not vote for |

The trigger `"players_finish_voting"` knows the same. With `"choosers": "each_opponent"` it is no vote: "each opponent chooses
money, friends, or secrets", each of them once.

## Building blocks

- **Filters** test one object: `"any"`, `"this"`, `"other"`, `"host"`, `{"type": "creature"}`,
  `{"subtype": "Elf"}`, `{"color": "G"}`, `{"controller": "you"}`, `"tapped"`, `{"power_at_least": VALUE}`,
  `{"has_keyword": "echo"}`, `{"cast_as": "warp"}`, `{"paid": "kicker"}`, `{"may_be_cast": "foretell"}` (a foretold card), `"commander"`, `"blocked"`, `"unblocked"`, `{"blocks": SELECTOR}`,
  `{"blocked_by": SELECTOR}`, `{"attacking_player": "you"}`, `{"attacking_near": "you"}` (also what you control), `"goaded"`, `{"shares": {"what": "creature_type", "with": SELECTOR}}` (or `color`, `card_type`, `planeswalker_type`, `name`, `mana_value` ..., and with `"another": true` it is one of them itself),
  for spells and abilities on the stack `"single_target"`, `{"targets": KIND}` (at least one), `{"targets_only": KIND}` (nothing else), `"with_targets"` (any), for anything else `{"could_be_target_of": SELECTOR}` (one of these could have it as its only target), `"activated_ability"` and `"triggered_ability"`, `{"ability_called": "loyalty"}`,
  `"more_toughness_than_power"`, `"more_than_base_power"`, `{"base_power": 1}`, `{"base_toughness": 1}`, `{"odd": "mana_value"}` (or `power`, `toughness`; `not` is even),
  `"has_counters"`, `{"is": SELECTOR}`, `"no_abilities"`, `"x_in_cost"`, `"has_adventure"`, `"on_battlefield"`, `"summoning_sick"`, `"newly_controlled"` (not controlled continuously since its controller's most recent turn began, with haste or without), `{"in_zone": "graveyard"}`, `{"owner": "you"}`, `{"controlled_by": SELECTOR}` and `{"owned_by": SELECTOR}` ("target creature that player controls"), `{"has_attached": {"subtype": "Equipment"}}`, `{"attached_to": SELECTOR}`, `"attached_to_own"` (to a permanent of its own controller), `{"could_enchant": SELECTOR}` (an Aura, in any zone, that could enchant this), `{"enchantable_by": SELECTOR}` (what this Aura could enchant), `{"has_enchant": {"type": "creature"}}` (an Aura with "enchant creature"),
  `"created_with_this"` (a token that this created), `{"could_produce": "C"}` (a land that could make such mana),
  `{"under": {"what": FILTER, "at_least": 3}}` (a card in a graveyard with three or more such cards above it, or with `"directly": true` right below one),
  `{"mana_costs": ["{0}", "{1}"]}` (one of these mana costs), `"has_mana_ability"`, `"has_tap_ability"` (an activated ability with {T} in its cost), `{"where": CONDITION}` (anything else about it, which is `"whom"` in the condition: "with power equal to its toughness"),
  `"outside_identity"` (a colour that is not in the colour identity of your commanders), combined with `{"all": [...]}`, `{"any_of": [...]}`, `{"not": ...}`.
- **More filters**: `"has_dealt_damage"` and `"has_dealt_combat_damage"` (since it came to where it is), `"had_to_attack"` (something required that as it was declared),
  `"modal"` (a spell that modes were chosen for), `{"supertype": "basic"}`, `{"has_counter": "+1/+1"}` (at least one of this kind), `{"power_at_most": VALUE}`,
  `toughness_at_least` and `toughness_at_most`, `mana_value_at_least` and `mana_value_at_most`, `{"activated_at_least": 2}` (so many activated abilities:
  "another activated ability" is 2).
- **More selectors**: `{"became": SELECTOR}` (what these became as they left, such as the cards of Auras that were attached to
  something), `{"attached_to": SELECTOR}` (Auras and Equipment attached to these, or that were as it left) and
  `{"newest": SELECTOR}` (the one of these that came to its zone last, or the player who was chosen last).
- **Selectors** choose what an effect applies to: `"this"`, `{"target": 0}`, `"that"` (what the trigger
  is about), `"that_player"`, `"last"` (result of the previous effect), `"host"`, `{"each": FILTER}`,
  `"you"`, `"each_opponent"`, `"each_player"`, `{"controller_of": SELECTOR}`, `{"owner_of": SELECTOR}` (each player once), `{"targets_of": SELECTOR}` (what a spell targets),
  `{"cards_in": {"zone": "graveyard", "who": "you", "filter": FILTER}}`, `{"top_cards": {"count": 2}}`, `{"bottom_cards": {"count": 1}}`, `{"top_of_graveyard": {"count": 1, "what": FILTER}}` (the matching cards that were put there last), `{"on_stack": KIND}` (everything on the stack that a target of this kind could be, except what resolves right now: `{"counter": {"on_stack": {"spell": "any"}}}`), `"damage_sources"` (everything that can be chosen as a source of damage: permanents, spells, what the abilities on the stack are from even if it is gone, and what is face up in the command zone),
  `{"objects_of": TRIGGER}` (everything that such an event was about this turn) and `{"last_of": TRIGGER}` (the last one: `{"last_of": {"draws": "you"}}`),
  `{"spliced_onto": SELECTOR}` (cards that were spliced onto these spells).
  The filter `{"was": SELECTOR}` also finds the spell or permanent that one of these became.
  `{"zone": "stack"}` are spells, copies too.
  On the battlefield, `cards_in` are the permanents that `who` controls. `"your_commanders"` are those that you own, wherever they
  are, and `"convoked"` the creatures that were tapped for the spell. `{"except": [SELECTOR, SELECTOR]}` takes some
  away, `"attacked_players"` are those that were attacked this combat, and `{"defending": SELECTOR}` those that these attack. `{"attacked_by": SELECTOR}` is
  what they attack: "the player or planeswalker it's attacking". `{"hurt_by": SELECTOR}` are the players and planeswalkers that
  these have dealt damage to this game.
- **Values**: a number, `"x"`, `"that_much"`, `{"count": FILTER}`, `{"power_of": SELECTOR}`, `{"base_power_of": SELECTOR}`, `{"toxic_of": SELECTOR}` (the total toxic value), `{"times": [2, "x"]}`,
  `{"greatest": {"of": SELECTOR, "what": "power"}}` (or `"damage_dealt"`, this turn), `{"kinds": {"of": SELECTOR, "what": "card_type"}}` (how many different
  ones: `color`, `name`, `basic_land_type`, `permanent_type`, `controller`, `power`, `mana_value`, `mana_cost` (the same symbols; what has none doesn't count), or kinds of `counter`s),
  `{"alike": {"of": SELECTOR, "what": "name"}}` (the most that have one in common: "three with the same name"),
  `{"counters_on": {"on": SELECTOR, "kind": "+1/+1"}}` (without `kind` all counters), `{"removed_for": "that"}` (how many counters were removed to activate that ability),
  `{"devotion": ["B"]}`, `{"mana_symbols": {"of": SELECTOR, "colors": ["R"]}}` (so many symbols in their mana costs, and with `"phyrexian": true` only those that life can pay for), `"identity_colors"` (how many colours your commanders' identity has), `{"command_zone_casts": SELECTOR}` (how often these commanders were cast from there), `{"party": "you"}`, `"starting_life"`, `"attack_power"` (the total power of the creatures that were
  declared as attackers this combat, as they were then),
  `"mana_spent"`, `"colors_spent"`, `{"mana_spent_on": SELECTOR}`, `{"colors_spent_on": SELECTOR}`, `{"keyword_of": {"of": SELECTOR, "named": "rampage"}}` (the number of such a keyword), `{"types_noted_for": SELECTOR}` (how many creature types were noted for them), `{"station_power_of": SELECTOR}` (as it counts for stationing), `{"x_of": SELECTOR}` (the X that was chosen for this spell), `{"if": {"is": CONDITION, "then": 2, "else": 1}}` ...
  In a static ability, `"that"` in a value is what gets it: "+1/+1 for each other creature that shares a type with it".
- **Values of what a selector finds**, added up if it finds several: `{"toughness_of": SELECTOR}`, `{"base_toughness_of": SELECTOR}`, `{"mana_value_of": SELECTOR}`,
  `{"generic_of": SELECTOR}` (the generic mana in their mana costs), and for players `{"life_of": SELECTOR}`, `{"hand_size_of": SELECTOR}` and
  `{"poison_of": SELECTOR}`.
- **More values**, about spells, permanents and abilities on the stack: `{"life_paid_for": SELECTOR}`, `{"sacrificed_for": SELECTOR}` (how many
  permanents), `{"modes_chosen": SELECTOR}`. `{"would_be_excess": {"amount": VALUE, "on": SELECTOR}}` is how much of such damage
  from this would be more than what is lethal.
- **"If you do"**: the condition `"done"` asks whether the effect just before changed anything: something moved, was tapped,
  turned over, attached and so on. For counters taken away use the value `"counters_removed"`. Drawing says nothing here,
  so "if you drew a card this way" is `{"at_least": [{"count_sel": "drawn"}, 1]}`.
- **Conditions**: `"your_turn"`, `{"at_least": [VALUE, VALUE]}`, `{"prime": VALUE}` (a prime number), `{"matches": [SELECTOR, FILTER]}`, `"was_cast"`, `"cast_off_time"` (when a sorcery couldn't have been cast),
  `{"cast_from": "graveyard"}`, `{"turn_of": SELECTOR}`, `{"during": ["upkeep"]}`,
  `{"are_among": [SELECTOR, SELECTOR]}` (each of the first ones is one of the others: "that player is the chosen player"),
  `{"any_player": ["each_opponent", CONDITION]}` (true for one of them, who is `"that_player"` in it), combined with `all`, `any_of` and `not`.
- **Modifications**: `{"add_pt": [1, 1]}`, `{"set_pt": [0, 1]}`, `{"add_keyword": "flying"}`,
  `"switch_pt"` (power and toughness change places), `{"full_text_of": SELECTOR}` (name, mana cost, colours, types, abilities and size of this card),
  `"lose_all_abilities"`, `"lose_non_mana_abilities"`, `{"remove_keyword": "flying"}`, `{"lose_named": "ward"}` (whatever its cost), `{"cant_have": "flying"}` (nothing
  can give it that either), `"gain_control"`, `{"rule": "cant_block"}`, `{"block_more": 1}`, `{"blocked_only_by": FILTER}`, `{"blocks_only": FILTER}` ...
  Types: `{"add_type": "artifact"}`, `{"remove_type": "creature"}`, `{"set_types": ["land"]}`, `{"add_subtype": "Zombie"}`,
  `{"set_creature_types": ["Frog"]}`, `{"set_creature_types_of": SELECTOR}`, `"every_creature_type"`, `{"add_supertype": "legendary"}`, `remove_supertype`.
  `{"set_land_types": ["Mountain"]}` also takes the other abilities away (rule 305.7); "in addition to its other
  types" is `add_subtype`.
  `"every_creature_name"` is all names of nonlegendary creature cards on top of its own.
  `{"set_subtypes": ["Treasure"]}` replaces only the subtypes of the same kind ("it's a Treasure artifact"); an empty list takes all subtypes away ("a non-Aura enchantment").
- **Abilities of others**: the modification `{"add_abilities_of": {"of": SELECTOR, "only": "activated"}}` gives it the abilities
  that these have (`"triggered"`, `"loyalty"`, `"activated_not_loyalty"` and `"activated_not_mana"` are the others), as its own: `"this"` is the one that has
  them now. `{"add_keywords_of": {"of": SELECTOR, "named": "protection"}}` does it for a keyword with what stands behind it.
  With `"any_mana": "color"` mana of any color pays for these abilities, and with `"mana_as": ["U", ["W", "B"]]` only mana of this type,
  as though it were of these. An activated ability can have the same fields. `"once_per_turn": true` allows each of them once
  each turn. `{"mana_costs_life": 1}` makes its mana abilities cost life.
- **What protection leaves attached**: `{"protection": {"all": [{"color": "W"}, {"keeps": "this"}]}}` is "protection from white. This
  effect doesn't remove this Aura", and `{"keeps": {"subtype": "Aura"}}` is for all Auras. Everywhere else `keeps` is true for anything.
- **Doubling**: the effect `{"multiply_pt": {"what": SELECTOR, "power": true, "toughness": true, "times": 2}}` gives each of them as
  much as it has now.
- **In combat**, modifications of creatures: `{"combat": "goaded"}`, `{"combat": {"must_attack": {"player": SELECTOR}}}`,
  `cant_attack` (`{"near": SELECTOR}` means their planeswalkers too), `{"attacks_only_if": CONDITION}` (the attacked player
  is `"that_player"` in it), `{"attacks_only_with": {}}` ("can't attack alone"), `"attacks_only_alone"`, `{"attacks_if": FILTER}` (if able when such a creature attacks), `{"must_block": SELECTOR}`,
  `cant_block`, `blocks_only_if`, `blocks_only_with`, `{"must_be_blocked": FILTER}` (by one such creature), `{"must_be_blocked_by": 2}` (by so many), `{"lures": FILTER}` (by all of them),
  `min_blockers` and `max_blockers`. `{"crew_power": 2}` and `{"saddle_power": 2}` count when it crews or saddles,
  `{"crew_times": 3}` and `{"station_times": 3}` count its power so many times when it crews or stations,
  and the rules `crews_by_toughness`, `saddles_by_toughness` and `stations_by_toughness` use its toughness. `damage_by_toughness` and
  `no_combat_damage` are rules for the damage it deals, as are `damage_by_absolute_power` (2 for -2), `may_hit_creature` (if it
  is unblocked, a creature of the defending player instead) and `divides_damage` (among that player and any number of their
  creatures). `attacks_untapped` is vigilance without the keyword. The filter `"could_attack"` is for what could have been
  declared as an attacker this turn
- **Blocking it, and blocking with it**: `{"combat": "blocked_by_all"}` ("can't be blocked unless all creatures defending player controls
  block it") and the rule `blocks_tapped`. `tramples_over_planeswalkers` is for the damage it deals.
- **Damage to it**: `lethal_by_power` (lethal damage is determined by its power), `survives_shared_damage` (only what one source alone dealt can destroy it), `damage_for_sure` (can't be
  prevented or dealt to something else instead), and for a source, also on the stack, `colorless_damage`
- **Attacking in spite of defender**: `{"rule": "ignores_defender"}`, or only against some players `{"attacks_despite_defender": ...}`, with the same words
  as `cant_attack`.
- **Evading blockers**: `{"rule": "cant_be_blocked"}`.
- **Attacking a player now**: `{"reselect": {"what": SELECTOR, "to": PLAYER}}`, without a choice.
- **Attacking somebody else**: the effect `{"reselect": {"what": SELECTOR, "players": true}}` lets you choose anew what these
  attackers attack; with `players` only which player.
- **X of something on the stack**: `{"double_x": SELECTOR}`.
- **As though it had haste**, but without having it: `{"rule": "attacks_with_haste"}`, `{"rule": "abilities_with_haste"}` for its
  abilities with {T}, and `{"combat": {"haste_against": {"near": SELECTOR}}}` for attacking only these players
- **What can't target it**: `{"cant_be_target_of": {"only": "spells", "from": {"color": "U"}, "by": "opponent"}}`, where every
  part can be left out. `only` is `"spells"`, `"abilities"` or `"spells_and_activated"`, and `{"aimed_only_at": {"subtype": "Wall"}}` is for
  "spells that can target only Walls". Players have the same rule `cant_be_target_of`, and `{"cant_target": FILTER}`: what they can't target
- **Abilities that define** power, toughness, colour or creature types work in every zone. They affect `"this"`, have no
  condition and give only `{"define_pt": [VALUE, VALUE]}`, `{"set_colors": [...]}`, `{"add_subtype": "Elf"}` or
  `"every_creature_type"`.
  `{"define_pt": [VALUE, null]}` keeps the printed toughness; print 0 for a `*`.
- **Marks** are words for things like "saddled", "monstrous" and "suspected": the modification
  `{"mark": "monstrous"}` gives one, usually with `"until": "forever"`, and the filter `{"marked": "monstrous"}` asks for it.
  `{"late_mark": "strongest"}` is the same for static abilities that depend on power and toughness.
  `saddle` marks as `saddled`.
- **Who controls it**: `{"controlled_by": SELECTOR}` as a modification, "the monarch controls enchanted creature".
- **Planeswalkers**: the rules `lives_without_loyalty` (it stays there without loyalty counters) and `keeps_one_loyalty` (if damage
  would take all of them away, one stays). `{"starting_loyalty": VALUE}` stands in the `except` of a copy.
- **Counters** named like `+1/+1` or like a keyword (`flying`, `trample` ...) have their effect by themselves.
- **How long** a `modify` lasts, in `until`: `"end_of_turn"` (if left out), `"your_next_turn"` and
  `"your_next_upkeep"` (until it begins), `"end_of_your_next_turn"`, `"your_next_end_step"` (until it begins), `"forever"`, `{"while_this": FILTER}` ("for as long as you control this" is
  `{"while_this": {"controller": "you"}}`), `{"while_it": FILTER}` ("for as long as it has a flood counter on it") and
  `{"while": CONDITION}`, `"end_of_combat"`, `"end_of_combat_on_your_next_turn"`, `{"end_of_next_turn_of": SELECTOR}`, `{"end_of_turn_or": TRIGGER}` (whichever comes first), `{"until": TRIGGER}` ("until a player casts a creature spell"), `"end_of_your_next_upkeep"`, `{"next_turn_of": SELECTOR}` (only during the next turn of that player and not before, also as the `until` of `later`), `{"turn_of": SELECTOR}` (until the next turn of that player begins), `{"untap_step_of": SELECTOR}`, `"end_of_next_turn"` (this turn and the next one), and `{"until_paid": "{W}"}`, which its controller can pay whenever they have priority
  and nobody can respond to. Once it is over, it does not come back.
- **An Aura for a while**: what an ability says about itself is `"lose_this_ability"` ("this loses this ability"), and
  `{"enchants": FILTER}` gives "enchant ..." to what becomes an Aura. Together with `set_types`, `add_subtype` and an `attach` effect
  that makes a creature enchant another one. A selector in the filter means what it is at that moment: `{"enchants": {"is": "last"}}`
  is "enchant creature put onto the battlefield with this Aura" of Auras that first enchant a card in a graveyard (`enchant_card`).
  It can also stand in the `gives` of a card that is put onto the battlefield, which then enters as such an Aura.
- **Fights**: `{"fight": [SELECTOR, SELECTOR]}`, and `{"fight_each": {"each": SELECTOR, "different": SELECTOR}}`: each of these
  fights a different one of those, all at the same time.
- **Several that deal damage**: "Each creature you control deals damage equal to its power to that creature" is
  `{"damage": {"amount": {"power_of": "whom"}, "from": SELECTOR, "each": true, "to": SELECTOR}}`. `"whom"` is the one that
  deals it. All of it is dealt at once.
- **Damage that is divided as it resolves**: `{"damage_shared": {"amount": 5, "among": SELECTOR, "by": SELECTOR}}`.
- **More damage than needed**: `{"damage": {"amount": 5, "to": SELECTOR, "excess": SELECTOR}}` deals the excess damage to somebody
  else instead: "excess damage is dealt to that creature's controller instead" is `{"controller_of": "that"}`.
- **Out of combat**: `{"remove_from_combat": SELECTOR}`.
- **Other blocks**: `{"stop_blocking": SELECTOR}` takes blockers away, and what nothing else blocked in this combat becomes
  unblocked. With `{"blocks_now": {"what": SELECTOR, "whom": SELECTOR}}` the first one blocks the second, if it could.
  `{"swap_blocks": SELECTOR}` is for two attackers, which swap what blocks them, or for two blockers, which swap what they
  block, if all of these blocks are possible. `{"no_longer_goaded": SELECTOR}` ends what goaded them.
- **Landwalk**: `{"combat": {"walks_in_vain": {"subtype": "Forest"}}}` is for what can be blocked as though it didn't have
  forestwalk, `null` instead of the filter for any landwalk, and `{"combat": "blocks_walkers"}` for who can block like that.
  `{"combat": {"reach_against": FILTER}}` lets it block these as though it had reach.
- **Single rules**: `{"rule": "cant_be_copied"}` (a spell), `{"rule": "always_regenerates"}` ("if it would be destroyed, regenerate
  it"), `{"rule": "cant_crew"}`, and the modification `{"cant_be_attached": FILTER}` ("can't be equipped").
  `{"attached_only_to": FILTER}` is for an Equipment that fits only some creatures (rule 301.5c),
  and `{"max_counters": {"kind": "dream", "count": 7}}` for what can't have more of them.
- **Devour**: how many creatures it devoured is its `"chosen_number"`.
- **Beginning again**: `{"restart": {"leaving": SELECTOR, "then": [EFFECTS]}}`. These cards stay in exile, and `then` happens just before
  the first turn, when they are `"those"`.
- **Ending things**: the effect `{"end": "turn"}` exiles everything on the stack and goes on with the cleanup step, and
  `{"end": "combat"}` ends the combat phase if there is one. What stands behind it still happens.
- **Effects**: `damage`, `destroy`, `exile`, `draw`, `create_token`, `put_counters`, `modify`, `search`,
  `scry`, `create_copy`, `may`, `if` and more; see `enum Effect`.
  `{"sacrifice_objects": SELECTOR}` sacrifices just these, if you control them, and `{"controller_sacrifices": SELECTOR}` lets whoever controls them do it.
  `{"shuffle_into_library": SELECTOR}` is for the libraries of their owners, which are shuffled even if there is nothing to shuffle into them: the
  players of a `cards_in` are these owners. `"prevent_all_combat_damage"` lasts for the turn, and
  `"for_sure": true` in `damage` is "the damage can't be prevented".
- **The end of the game**: `"win_game"` (you), `{"lose_game": SELECTOR}` and `"draw_game"`.
- **Delayed triggers**: `{"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [EFFECTS]}}`
  happens once and remembers this effect's targets and `"last"`. With `"until": "end_of_turn"` it waits only so long, and with
  `"every": true` too it triggers each time: "whenever you cast a spell this turn". `if`, `one_or_more` and `targets` work
  as in other triggered abilities, and the trigger can ask for `{"is": {"target": 0}}`: "when that creature dies this turn".
  `"unless": {"who": SELECTOR, "cost": COST}` lets that player pay before it happens, as a special action: "unless they pay {2} before that step".
- **Again**: `{"repeat": {"times": 3, "do": [EFFECTS]}}`. In the effects, `"again"` does it all one more time: "if you
  win, repeat this process".

- **One after the other**: `{"for_each": {"of": SELECTOR, "do": [EFFECTS]}}`. In the effects, `"that"` or `"that_player"` is
  the one whose turn it is. Players do it in turn order. With `"as_them": true` each of these players
  is "you" in the effects: "its controller manifests dread". With `"in_chosen_order": true` the players who control the
  objects choose which one is next, as for explore and connive. With `"in_your_order": true` you choose it among those of
  the same player, and among players and permanents: "choose any number of targets. For each of them, ...". What an effect in `do` finds (`"last"`,
  `"picked"`) is only known there; a mark (see above) keeps it for the effects after the `for_each`.
- **Digging**: `{"dig_until": {"until": FILTER, "exile": true}}` turns cards over until enough match, or with
  `"by_mana_value": true` until their total mana value is `count`. `"at_most": 5` stops it after so many cards. Then `"last"` is
  what was found, `"dug"` are all the cards and `"rest"` the others. `{"put_on_library": {"what": "dug",
  "bottom": true, "random": true}}` puts them back, without `random` in the order that their owner likes, or with
  `"ordered": true` in the order that you like, and with `"by": SELECTOR` in the order that this player likes. `"under": 2` is "third from the top", for any value, and
  `{"put_into_graveyard": SELECTOR}` puts cards into the graveyard.
- **Under whose control**: `{"put_onto_battlefield": {"what": SELECTOR, "under": SELECTOR}}`; `"yours": true` is short for you,
  and without either it is the owner. If there is no such player, nothing happens.
- **Entering attached**: `{"put_onto_battlefield": {"what": SELECTOR, "attached_to": SELECTOR}}`. An Aura that can't
  enchant that stays where it is. If there are several hosts, each Aura goes to the one that its controller likes. For tokens it is `{"create_token": {"token": "Monster Role", "attached": SELECTOR}}`: an Aura is
  not created then, and an Equipment comes without being attached.
- **Different tokens at the same time**: `{"create_together": [{"create_token": {...}}, {"create_token": {...}}]}`. A `for_each`
  with nothing but this or one `create_token` in it creates everything at once, too.
- **Giving things away**: `{"give_control": {"what": SELECTOR, "to": SELECTOR}}` lasts forever unless there is an `until`. Without
  `to` each owner gets their own back. `"last"` are those that somebody else controlled before.
- **Entering while attacking**: `attacking` in `put_onto_battlefield`, `create_token`, `create_copy` and `enter` is `true` (whom you
  like), `{"player": SELECTOR}`, `{"near": SELECTOR}` (that player or a planeswalker of theirs), or `{"like": SELECTOR}`
  (whatever that creature attacks or attacked). `{"blocking": SELECTOR}` makes it block that attacker instead, for whoever that
  creature attacks, and `{"permanent": SELECTOR}` is this planeswalker or battle. `{"join_attack": {"what": SELECTOR, "attacking": true}}` is for what
  is on the battlefield already; with `"who": "you"` you say whom it attacks, and not the active player. The effect `{"become_blocked": SELECTOR}` makes attackers blocked by nothing.
- **Bands**: `"banding"` and `{"bands_with_other": FILTER}` are keywords. `form_bands` is asked after attackers were chosen if
  some of them can be a band. `{"banded_with": SELECTOR}` is a filter for the others in the same band.
- **Playing cards**: `{"cast": {"what": SELECTOR, "free": true, "count": 1}}` offers cards right now, for free unless it says
  `"free": false`, and `spell` in it limits what the spell may be. With `"play": true` a land can be played, too, and with `"rest": true` the cards that nobody cast are
  `"rest"` then. `"total_mana_value": 10` limits all of them together, `"bottom_after": true` puts
  the spells on the bottom of their owners' libraries, and `gives` is what the spells and lands get ("each land played this way enters
  tapped"). With `"must": true` ("casts it if able") they can't refuse, except to pay mana for additional costs of what is free. With `"any_mana": "type"` mana of any type can be spent on it;
  `{"may_play": {"what": "last", "until": "end_of_your_next_turn"}}` allows it for a while. More fields: `who`, `spell` (a filter:
  "you may cast red spells from among them"), `cost`
  (instead of the mana cost), `plus` (in addition to it), `by` (a name for `cast_as`), `later` (not this turn), `at_sorcery_speed`, `only_cast` (no lands), `any_mana` (`"color"` or `"type"`),
  `count` ("you may play one of those cards": not more than so many of them), `if` (only while that is true: "during any turn
  you attacked with a token"). `"until": "until_another"` lasts until the same source does this to another card: "until you
  exile another card with this enchantment".
- **Steps once more**: `{"extra_steps": {"step": "upkeep", "count": 2}}` after the current step, or with
  `"after_phase": true` after the phase. `extra_phases` does it for phases.
- **Copies on the stack**: see [Copies](#copies). `counter` works for abilities too, and `last` is the permanent
  whose ability it was.
- **"When you do"**: `{"when_you_do": BODY}` puts an ability with its own targets on the stack afterwards.
  Its targets are numbered from 0 again. Usually it stands at the end of a `may`.

`"host"` is the permanent that an Aura or Equipment is attached to. `"giver"` is the other direction: in an
ability that a static ability gives, it is the permanent that gives it. `Equipped creature has "{T}, Sacrifice this
Equipment: This Equipment deals 2 damage to any target"` has the cost `["tap", {"sacrifice": {"what": "giver"}}]` and
the effect `{"damage": {"amount": 2, "to": {"target": 0}, "from": "giver"}}`. `"this"` is the creature there. The same goes for a given `enters_with`: `"this"` is what enters,
and `"giver"` is the permanent that says so ("counters equal to this creature's power").

## Words that only the engine writes

Some words of the enums are never part of a definition. They stand in saved games and in what a player sees of a permanent, after
the engine has worked something out: `walks` (landwalk as a rule of combat), `until_unattached` (the end of an effect of
something attached), `paid_effect` (what lasts until somebody pays), `controlled_by_player` and `enters_room` (the chosen player and room
by number), `watched` (mana that an ability waits for), `lose_ability` (from `lose_this_ability`), `change_word`, `text_box` and `full_text` (texts that were
changed or exchanged). `old_word` and `new_word` are topics of a question, and `normal` is the layout of a card that doesn't name one.

## Scripts

If the format cannot express a card, use `{"script": "name"}` as an effect and register a
Rust function with `CardDb::register_script`. It reads the game and returns ordinary effects.
