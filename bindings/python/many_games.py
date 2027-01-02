"""Many short games, as a start for a bot that learns: python3 many_games.py PATH [GAMES]

Both seats pick at random here. Put your own choice in `pick`."""

import random
import sys
import time

from rules_engine import Engine


def pick(view, decision):
    """Gets what this player may see and the decision, returns the number of an option."""
    return random.randrange(len(decision["options"]))


def play(engine, seed):
    """Plays a game to its end and returns the result and how many choices it took."""
    game = engine.start([{"deck": "red-green"}, {"deck": "white-black-blue"}], seed=seed)
    choices = 0
    state = game.look(0)
    while (seat := state["view"]["waiting_for"]) is not None:
        if state["seat"] != seat:
            state = game.look(seat)
        state = game.choose(seat, pick(state["view"], state["decision"]))
        choices += 1
    game.close()
    return state["view"]["result"], choices


if __name__ == "__main__":
    path, *more = sys.argv[1:] or sys.exit(__doc__)
    games = int(more[0]) if more else 20
    random.seed(1)
    with Engine(path) as engine:
        start, choices = time.time(), 0
        for seed in range(games):
            result, n = play(engine, seed)
            choices += n
            print(f"Game {seed}: {result} after {n} choices")
        seconds = time.time() - start
        print(f"{games / seconds:.1f} games and {choices / seconds:.0f} choices a second")
