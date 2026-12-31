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
| `name`, `cost`, `types`, `supertypes`, `subtypes` | `cost` like `{X}{2}{U}{W/B}`; leave it out for lands and tokens |
| `power`, `toughness`, `loyalty` | |
| `colors` | Only when different from the cost, as for tokens: `["W"]` |
| `keywords` | `"flying"`, `{"ward": "{2}"}`, `{"equip": "{1}"}`, `{"protection": {"color": "R"}}`, `{"cycling": "{2}"}` ... |
| `spell` | What an instant or sorcery does: a *body* |
| `additional_costs`, `kicker`, `flashback` | |
| `enchant` | For Auras: a filter |
| `abilities` | See below |
| `token` | `true` for tokens; effects name them in `create_token` |
| `text` | A description in your own words |

## Bodies

`{"targets": [...], "effects": [...]}`, or
`{"modes": [{"text", "targets", "effects"}, ...], "choose": 1}`.

A target is `{"what": KIND, "min": 1, "max": 1, "another": false}`. `KIND` is
`"any_target"`, `{"permanent": FILTER}`, `{"player": "opponent"}`, `{"spell": FILTER}`
or `{"card_in": {"zone": "graveyard", "filter": FILTER}}`. Effects refer to
targets by position: `{"target": 0}`.

To divide damage while casting, add `"divide": 3` to the target and use the effect
`{"damage_divided": 0}`.

## Abilities

- `{"activated": {"cost": ["tap", {"mana": "{1}"}], "do": BODY, "sorcery_speed": false, "once_per_turn": false}}`.
  Loyalty abilities use the cost `{"loyalty": -2}`.
- `{"triggered": {"when": TRIGGER, "if": CONDITION, "do": BODY}}`
- `{"static": {"affects": FILTER, "gives": [MODIFICATION], "if": CONDITION}}`
- `{"enters_with": {"tapped": true, "counters": [["+1/+1", 2]]}}`
- `{"enters_as_copy": FILTER}`: may enter as a copy of a matching permanent
- `{"change_damage": {"from": FILTER, "to": "opponent", "times": 2, "plus": 0}}`
- `{"exile_instead_of_dying": FILTER}`, `{"change_cost": {"spells": FILTER, "by": -1}}`
- `{"attack_cost": {"cost": "{2}", "planeswalkers": false}}`: what others pay per creature that attacks you
- `{"change_tokens": {"times": 2, "plus": 0}}`, `{"change_life_gain": {"who": "you", "times": 2}}`,
  `{"change_counters": {"on": FILTER, "kind": "+1/+1", "plus": 1}}`: more than an effect says

## Building blocks

- **Filters** test one object: `"any"`, `"this"`, `"other"`, `"host"`, `{"type": "creature"}`,
  `{"subtype": "Elf"}`, `{"color": "G"}`, `{"controller": "you"}`, `"tapped"`, `{"power_at_least": 4}`,
  combined with `{"all": [...]}`, `{"any_of": [...]}`, `{"not": ...}`.
- **Selectors** choose what an effect applies to: `"this"`, `{"target": 0}`, `"that"` (what the trigger
  is about), `"that_player"`, `"last"` (result of the previous effect), `"host"`, `{"each": FILTER}`,
  `"you"`, `"each_opponent"`, `"each_player"`, `{"controller_of": SELECTOR}`,
  `{"cards_in": {"zone": "graveyard", "who": "you", "filter": FILTER}}`, `{"top_cards": {"count": 2}}`.
- **Values**: a number, `"x"`, `"that_much"`, `{"count": FILTER}`, `{"power_of": SELECTOR}`, `{"times": [2, "x"]}` ...
- **Modifications**: `{"add_pt": [1, 1]}`, `{"set_pt": [0, 1]}`, `{"add_keyword": "flying"}`,
  `"lose_all_abilities"`, `"gain_control"`, `{"rule": "cant_block"}`, `{"block_more": 1}`, `{"blocked_only_by": FILTER}` ...
- **Effects**: `damage`, `destroy`, `exile`, `draw`, `create_token`, `put_counters`, `modify`, `search`,
  `scry`, `create_copy`, `may`, `if` and more; see `enum Effect`.
- **Delayed triggers**: `{"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [EFFECTS]}}`
  happens once and remembers this effect's targets and `"last"`.

- **Playing cards**: `{"cast": {"what": SELECTOR, "free": true}}` offers cards right now;
  `{"may_play": {"what": "last", "until": "end_of_your_next_turn"}}` allows it for a while.
- **Copies on the stack**: `{"copy_spell": {"what": {"target": 0}, "count": 1, "new_targets": true}}`,
  `{"new_targets": {"target": 0}}`.
- **"When you do"**: `{"when_you_do": BODY}` puts an ability with its own targets on the stack afterwards.
  Its targets are numbered from 0 again. Usually it stands at the end of a `may`.

`"host"` is the permanent that an Aura or Equipment is attached to.

## Scripts

If the format cannot express a card, use `{"script": "name"}` as an effect and register a
Rust function with `CardDb::register_script`. It reads the game and returns ordinary effects.
