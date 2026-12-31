# Rules coverage

Rule numbers refer to the Comprehensive Rules of November 6, 2026.

## Works

- Setup, London mulligan (103), turn structure with every step (500 to 514), repeated cleanup steps (514.3a), extra turns
- Priority and the stack (117, 405), state-based actions 704.5a to d, f to j, m, n, p, q
- Casting and activating with modes, kicker, X, targets, additional costs and flashback (601, 602), taking back an unfinished action (734.1)
- Mana abilities (605), hybrid costs, cost increases and reductions
- Resolving, illegal targets, last known information (608)
- Combat with planeswalkers, free division among blockers, trample, first and double strike (508 to 510)
- Triggered abilities, APNAP order, intervening "if", looking back in time, delayed triggers (603)
- Dividing damage among targets (601.2d)
- Replacement effects that change damage, and prevention shields, in the order the affected player chooses (614, 615, 616.1)
- Regeneration (701.19), effects that win or lose the game (104)
- Entering as a copy and tokens that are copies (707.2, 707.5)
- Layers 2 and 4 to 7 with timestamps and dependency (613)
- Tokens, counters, Auras, Equipment, planeswalkers and the legend rule
- Keywords: deathtouch, defender, double strike, equip, first strike, flash, flashback, flying, haste, hexproof,
  indestructible, kicker, lifelink, menace, protection, prowess, reach, shroud, trample, vigilance, ward, cycling

## Works in a simplified way

- Attack requirements: "must attack" is enforced per creature; costs to attack do not exist yet (508.1d)
- When a pool holds several kinds of mana, the engine picks which one pays generic costs
- Several players discarding or sacrificing at once do so one after the other in APNAP order (101.4)
- Other replacement effects exist only as entering tapped, with counters or as a copy, and exile instead of dying
- When several sources hit at once, prevention shields stop damage in a fixed order (615.7)
- Tokens stop existing as they leave the battlefield instead of at the next check (704.5d); triggers still see them
- An endless loop without any choice is a draw. Loops that contain choices are not detected (733)

## Not there yet

- Copying spells, permanents that become copies later, text changes (layer 3), face-down cards (708)
- Reflexive triggers (603.12), replacement of draws, life gain, tokens and counters (614)
- Alternative costs other than flashback, Phyrexian mana, snow mana
- Double-faced cards, Sagas, Adventures, battles and other special layouts (709 to 723)
- Phasing, infect, wither, toxic
- Commander (903) and leaving a multiplayer game in the middle of a decision (800.4)
