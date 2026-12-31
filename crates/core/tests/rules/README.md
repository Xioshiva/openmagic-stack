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

`leaving.rs`, `copies.rs`, `together.rs` and `combinations.rs` mix two or more rules: players who
leave in the middle of a choice, copies of copies, things that leave together, and Commander with combat and
replacement effects.

Scenarios R4 and R5 (two effects that change damage) are in `../effects.rs`. Random games with
everything mixed are in `../engine.rs` and `../commander.rs`. What the engine cannot express
yet is listed in `docs/RULES_COVERAGE.md`.
