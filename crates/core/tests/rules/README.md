# Rules scenarios

Each test plays one small situation and names the rule it checks. Rule numbers
refer to the Comprehensive Rules of November 6, 2026.

```sh
cargo test -p rules-core --test rules                # everything that should pass
cargo test -p rules-core --test rules -- --ignored   # known engine bugs
```

- `table.rs` sets up a position and has short commands to play it.
- Cards are written inside the test that needs them. They cost nothing unless
  the test is about costs.
- A test marked `#[ignore = "engine: ..."]` is right and the engine is not yet.
  Remove the mark together with the fix. Never change what it expects without
  checking the rule.

Some files mix two or more rules on purpose:

- `leaving.rs`: players who leave in the middle of a choice
- `copies.rs`, `together.rs`: copies of copies, and things that leave together
- `spell_copies.rs`: copies of spells and abilities, of permanent spells, new and changed targets
- `spell_copies_more.rs`: the same with stolen spells, Auras, other costs and split second, and countered abilities
- `card_copies.rs`: copies of cards that are cast, with several faces, costs, bans and other zones
- `as_copies.rs`: permanents that enter as a copy with something extra
- `prepared.rs`: preparation cards and copies of cards that are cast
- `prepared_more.rs`: prepared creatures that change, are copied, leave or are cast for other costs
- `combinations.rs`: Commander with combat and replacement effects
- `faces.rs`: cards with several faces, with copies, commanders and other zones
- `paying.rs`: costs and ways to cast that cannot be carried out, or that change the target
- `memory.rs`: what counts for a turn, when things change controller or abilities
- `becoming.rs`: permanents that become something else, in combat, attached or entering
- `arrivals.rs`: choices as permanents enter, with effects that take abilities away, copies and Auras
- `lasting.rs`: "for as long as", and counters, coins and dice with older rules
- `shapes.rs`: permanents that become copies for a while
- `secrets.rs`: face-down cards with copies, layers, combat, commanders and other zones
- `kept.rs`: cards exiled face down, who may look at them and play them, and hideaway
- `solver.rs`: which spells can be paid for, compared with trying out everything on random boards
- `pools.rs`: mana that asks other lands or that has rules of its own, with copies, ward and kicker
- `guarded.rs`: shield, stun and finality counters, exile instead of the graveyard, staying tapped
- `which_applies.rs`: several effects that want to change the same event, and who chooses between them
- `outside.rs`: cards from outside the game with copies, exile, commanders and players who leave
- `crowns.rs`: the monarch, dungeons, the Ring, rad counters, the city's blessing and speed, when players leave,
  creatures change control and abilities are countered. Also random games with all of it
- `nights.rs`: day and night with copies, lost abilities, face-down cards, extra and skipped turns
- `named_more.rs`: the keywords of `keywords.json` with countered spells, stolen, copied and returned creatures,
  lost abilities, several instances, planeswalkers and creatures that are gone
- `actions_more.rs`: the keyword actions of `actions.json` with older rules: who is gone, stolen or copied
- `early_taps.rs`, `early_taps_more.rs`: tapping for mana early and taking that back, how much of the mana is lost as
  each step ends, and texts that tell two triggers apart
- `whose_words.rs`: what the view says about one ability: its own card's words, or those of whatever gave it, and its modes
- `tapped.rs`: permanents that are tapped for mana: what triggers then, and what changes the mana
- `aiming.rs`: becoming the target of spells or abilities, entering untapped or as something else, and being put into a graveyard from anywhere
- `mixed.rs`: mana in any combination and of several colours, devotion, and counters of any kind
- `changed.rs`: damage, tokens, counters and life that change on the way, prevention, and abilities that trigger once more
- `immune.rs`: hexproof and protection from anything, what ignores them, and abilities that something has because another card has them
- `tokens.rs`: tokens that are created together or attached, Roles, what is exiled instead of dying, and permanents that are given away
- `repeats.rs`: delayed triggers that last, "or" triggers, repeated effects and "do this only once each turn"
- `targets_more.rs`: targets that belong together, with copies, stolen creatures and hexproof
- `results.rs`: what an effect did, for the effects after it ("destroyed this way"), and choices of several players at once
- `each_of_them.rs`: one effect that is not the same for each player, and offers nobody can take
- `asking.rs`: what conditions and numbers ask about: the last turn, this combat, the party, how a spell was paid for,
  what was true as it was cast
- `states.rs`: abilities that trigger when something is true, damage by toughness, base power, and what can't be a target
- `wordings.rs`: what a sentence is about and for how long, found by comparing real cards with their definitions
- `bans.rs`: rules for players, emblems, cards held in exile and extra phases
- `stories.rs`: Sagas (also with read ahead), vehicles and mounts that are copied, stolen or return
- `prices_more.rs`: changed costs with hybrid mana, X, extra costs, free spells, convoke, morph, foretell, modes and
  copies, and mana abilities that change the board
- `later.rs`: spells that are cast in another way or at another time: rebound, madness, suspend, bestow, split second
- `elsewhere.rs`: those spells with countering, copies, taxes, lost permissions, time travel and flashback
- `bestow.rs`: bestowed creatures that lose their creature, are copied or countered, or change types
- `given_more.rs`: keywords given to cards in other zones and to spells, with copies, a lost source and split cards
- `this_way.rs`: what an effect did, asked by later effects, with tokens, replacement effects and several players
- `drawing.rs`: what happens instead of drawing a card, and as one is drawn: dredge, miracle, changed and stolen draws
- `drawing_more.rs`: those together, with triggers, limits, thieves, empty libraries, copies of the same effect and
  players who leave
- `cheaper.rs`, `may_play.rs`: emerge, harmonize, encore and ripple; cards from unusual places or for another cost
- `cheaper_more.rs`, `may_play_more.rs`: those together, with taxes, X, convoke, copies, commanders, morph and several
  such rules for one card
- `kept_more.rs`: cards exiled face down with what they lose, commanders, thieves, tokens and players who leave
- `asking_more.rs`: the questions of `asking.rs` with extra turns, copies, doubled tokens and several players
- `question_words.rs`: what the questions say in plain English, such as what a yes does
- `picking_more.rs`: looking at and picking cards, with searching, drawing, Auras, faces and players who leave
- `rooms.rs`: Rooms with doors that are unlocked and locked, in every zone, and copies of them
- `phasing.rs`: permanents that phase out and in, with what is attached to them, and players who leave
- `merging.rs`: mutate and meld, with tokens, copies, face-down and double-faced parts, commanders and saved games
- `trading.rs`: control that is exchanged, also of spells, and one or all targets that change
- `windows.rs`: "cast this spell only ...", abilities that others may use, mana "only as an instant"
- `rooms_more.rs`: Rooms with older rules: bans, taxes, permissions, thieves, face-down cards, lost abilities, copies and
  what is known about one that is gone
- `merged_more.rs`: mutate and meld with older rules: what stays when something merges, all kinds of hosts, commanders,
  thieves, copies, what leaves and comes back
- `trading_more.rs`: exchanges with effects that end, combat and players who leave; changed targets with divided damage,
  modes, ward, Auras and mutating spells
- `windows_more.rs`: the limits of `windows.rs` with other ways to cast, copies, costs, bans and thieves, and loyalty
  abilities twice each turn
- `phasing_more.rs`: phasing with older rules: combat, copies, damage, effects that end meanwhile, what is attached or
  exiled "until it leaves", face-down, bestowed and prepared permanents, werewolves
- `battles_more.rs`: battles in combat, as creatures and Auras, stolen, returning, phased out, with changed damage and
  counters, and protectors who leave
- `splicing.rs`: splice and cipher with copies, taxes, free spells, modes, fuse, phasing, flashback and stolen creatures
- `rare_more.rs`: umbra armor, firebending, waterbend, expend and "if you do" with indestructible, shields, taxes, X
  and lost abilities
- `at_once.rs`: "whenever one or more": what happens at the same time, and what happens one after the other
- `bands_more.rs`: banding, attackers that become blocked by an effect, creatures that enter blocking
- `endings_more.rs`: ending the turn or the combat phase, detain, provoke, and effects that last until somebody pays
- `on_players.rs`: Auras on players with copies, thieves, phasing, protection, changed targets and players who leave
- `levels_more.rs`: Classes, level up, Spacecraft and Cases with copies, counters, lost abilities and other sizes
- `once_each.rs`: modes that were not chosen yet, abilities that wait for something to be true, one more step
- `happenings.rs`: what a spell or ability causes, attaching, damage at once, the first card of a draw step
- `mastery_more.rs`: controlling another player with ended turns, copies, costs, commanders and choices of several players
- `rescue_more.rs`: what saves a permanent, with board wipes, combat, deathtouch, thieves, and who chooses first
- `helping_more.rs`: assist, epic, paradigm and copies of cards in exile, with copies, countering, taxes and bans
- `companions_more.rs`: companions with wishes, controlled players, taxes and players who leave
- `voting_more.rs`: votes with copies, controlled players, sources that are gone and extra votes for permanents
- `gifts_more.rs`: gifts with copies, other ways to cast, targets that are gone and players who left
- `opening_more.rs`: cards that do something from the opening hand, with mulligans, the legend rule and triggers
- `mana_spent_more.rs`: mana that does something once it is spent, and mana that stays, with more mana than usual,
  countered spells, morph and steps that end early
- `others_choose_more.rs`: what other players choose, with new targets, ward, controlled players and phasing
- `fittings_more.rs`: reconfigure, teamwork and dilemmas with phasing, animated Equipment, copies and other players
- `odd_costs_more.rs`: beholding, processing, unattaching and other rare costs with commanders, copies, stun counters and
  face-down creatures, and spells that ask when they were cast
- `outside_more.rs`: cards from outside the game with several faces, copied wishes, replaced draws and exile
- `soulbond_more.rs`: soulbond with copies, thieves, phasing, face-down creatures and creatures that lose it
- `conspiracies_more.rs`: conspiracies with wishes, split second, controlled players, companions and players who leave
- `chosen_names.rs`: the name of one half of a card, of a face-down spell, and abilities of cards with a chosen name
- `piles.rs`: two piles with nothing in them, with copies, controlled players and everything at once
- `not_made_to.rs`: what an opponent can't make somebody do, and what can't be sacrificed, with keywords and costs
- `tolls_more.rs`: costs to attack and to block with creatures that must, several tolls and creatures that pay for themselves
- `attractions_more.rs`: Attractions with thieves, blinking, phasing, dice and players who leave
- `x_targets.rs`: X that the targets need with other costs, helpers, free spells and copies
- `numbers_and_staples.rs`: extra turns, excess damage, milling, proliferating and copying more with older rules
- `worked_out.rs`: when a number is worked out and from where, and choices that are impossible
- `stickers_more.rs`: stickers with copies, other names and sizes, merged and face-down permanents, commanders and thieves
- `limits_more.rs`: how many can attack and block, with creatures that must, costs and several players
- `luck_more.rs`: coins that are sure, the planar die, modes for different players, loyalty abilities used by two players
- `odd_ones.rs`: forms that only a few cards need, such as skipped turns by choice, what replaces untapping or destroying, and how long effects last
- `rarest.rs`: effects with abilities that end, tokens of one permanent, mana only from some sources, creatures that attack together, secret choices, offering, notes from a draft

Scenarios with real cards are in `../../../cards/tests/rules/`, where `"card: ..."` marks a test
that waits for a better definition of a card. Random Commander games with real cards are in
`../../../cards/tests/magic_commander.rs`.

Scenarios R4 and R5 (two effects that change damage) are in `../effects.rs`. Random games with
everything mixed are in `../engine.rs` and `../commander.rs`. What the engine cannot express
yet is listed in `docs/RULES_COVERAGE.md`.
