"""Play against the bot in the terminal: python3 play.py PATH [DECK] [DECK OF THE BOT]

PATH is the C library or the program `rules-cli`. See rules_engine.py."""

import sys

from rules_engine import Engine

path, *decks = sys.argv[1:] or sys.exit(__doc__)
mine, other = (decks + ["red-green", "white-black-blue"][len(decks):])[:2]

with Engine(path) as engine:
    game = engine.start([{"name": "You", "deck": mine}, {"name": "Bot", "deck": other, "bot": "rules"}])
    state = game.look(0)
    while True:
        for event in state["events"]:
            if event["text"]:
                print(event["text"])
        decision = state["decision"]
        if not decision:
            break
        options = decision["options"]
        print("\n" + decision["question"])
        for option in options:
            print(f"  {option['index']}: {option['text']}")
        answer = input("> ").strip() or "0"
        if answer.isdigit() and int(answer) < len(options):
            state = game.choose(0, int(answer))
        else:
            print("Type the number of an option.")
            state["events"] = []
    print("Result:", state["view"]["result"])
