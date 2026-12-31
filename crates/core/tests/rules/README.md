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

## Not written yet

The engine cannot express these situations so far.

| # | Situation | Correct result | Rule | Needs |
|---|---|---|---|---|
| C5 | X spell cast without paying its mana cost | X is 0 | 107.3b | Casting for free |
| B6 | Two 3/3 tramplers both blocked by one 4/4 | They assign it at least 4 together | 702.19b | Blocking several attackers |
| B11 | Creature enters attacking | No "whenever attacks" trigger | 508.4 | Entering attacking |
| B12 | Must-attack creature with a cost to attack | Its player may decline to pay | 508.1d | Costs to attack |
| R4 | Two damage doublers, 3 damage | 12 | 614.5, 616.1f | General replacement effects |
| R5 | One effect doubles, one adds 1, 3 damage | 7 or 8, the affected player chooses | 616.1 | General replacement effects |
| R7 | 0 damage and an effect that adds 1 | Still nothing | 120.8, 614.7a | General replacement effects |
| M1 | Commander dies, owner moves it to the command zone | Dies triggers happen | 903.9a | Commander |
| M2 | Commander would return to hand | Owner may use the command zone instead | 903.9b | Commander |
| M3 | Third cast from the command zone | {4} more | 903.8 | Commander |
| M4 | 20 combat and 5 other damage from a commander | No loss by commander damage | 903.10a | Commander |
