"""The rules engine for Python. One file, nothing to install: copy it into your project.

    from rules_engine import Engine

    engine = Engine("target/release/librules.so")
    game = engine.start([{"deck": "red-green"}, {"deck": "red-green", "bot": "rules"}])
    state = game.look(0)
    while state["decision"]:
        print(state["decision"]["question"])
        state = game.choose(0, 0)          # the first option
    print(state["view"]["result"])

`Engine` takes the C library (`cargo build --release -p rules-ffi`) or the program
(`cargo build --release -p rules-cli`), which it then runs beside it. `docs/HOST.md`
lists everything that can be asked, and `docs/SESSION.md` what an answer holds.
"""

import ctypes
import json
import os
import subprocess
import threading


class EngineError(Exception):
    """A request that was refused. `code` says why in one word."""

    def __init__(self, answer):
        super().__init__(answer["message"])
        self.code = answer["code"]


class Engine:
    """Runs as many games as you like."""

    def __init__(self, path):
        """`path` is the C library or the program `rules-cli`."""
        name = os.path.basename(path)
        is_library = name.endswith((".so", ".dylib", ".dll"))
        self._link = _Library(path) if is_library else _Program(path)

    def ask(self, type, **fields):
        """Sends any request and returns the answer. None leaves a field out."""
        request = {"type": type, **{k: v for k, v in fields.items() if v is not None}}
        answer = json.loads(self._link.ask(json.dumps(request)))
        if answer["type"] == "error":
            raise EngineError(answer)
        return answer

    def start(self, seats, format=None, seed=None, first_player=None, best_of=None, play_bots=True):
        """Starts a game, or a match with `best_of=3`. A seat is a dict with `deck`, and if
        you like `name` and `bot`."""
        fields = {"format": format, "seed": seed, "first_player": first_player, "best_of": best_of}
        return Game(self, self.ask("start", seats=seats, play_bots=play_bots, **fields))

    def load(self, record, play_bots=True):
        """Goes on with a game from `Game.record`."""
        return Game(self, self.ask("load", record=record, play_bots=play_bots))

    def close(self):
        """Ends the engine with all its games."""
        self._link.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


class Game:
    """One game or match. The answers are updates for the seat that asks."""

    def __init__(self, engine, started):
        self._engine = engine
        self.number = started["game"]
        # What each seat has seen, to answer the right question and get only new events.
        self._seen = {}

    def ask(self, seat, type, **fields):
        """Sends a request of a seat, such as "automatic"."""
        answer = self._engine.ask(type, game=self.number, seat=seat, **fields)
        if answer["type"] == "update":
            self._seen[seat] = (answer["revision"], answer["seen"])
        return answer

    def _latest(self, seat):
        revision, seen = self._seen.get(seat) or (self.look(seat) and self._seen[seat])
        return {"revision": revision, "seen": seen}

    def look(self, seat):
        """The game as this seat sees it, with the events since the last time."""
        return self.ask(seat, "look", seen=self._seen.get(seat, (0, 0))[1])

    def choose(self, seat, option):
        """Picks an option by its number."""
        return self.ask(seat, "choose", option=option, **self._latest(seat))

    def take_back(self, seat):
        return self.ask(seat, "take_back", **self._latest(seat))

    def concede(self, seat):
        return self.ask(seat, "concede", seen=self._seen.get(seat, (0, 0))[1])

    def sideboard(self, seat, main=None, sideboard=None):
        """Between two games of a match: the deck for the next one, or the same as before."""
        return self.ask(seat, "sideboard", main=main, sideboard=sideboard, seen=self._seen.get(seat, (0, 0))[1])

    def play_bots(self, limit=None):
        """Only needed after `start(..., play_bots=False)`. Returns whose turn it is to decide."""
        return self._engine.ask("play_bots", game=self.number, limit=limit)["waiting_for"]

    def ask_bot(self, bot=None):
        """Which option a bot would pick now."""
        return self._engine.ask("ask_bot", game=self.number, bot=bot)["option"]

    def record(self):
        """The whole game, to save it. It gives away hidden cards."""
        return self._engine.ask("record", game=self.number)["record"]

    def close(self):
        self._engine.ask("close", game=self.number)


class _Library:
    def __init__(self, path):
        lib = ctypes.CDLL(os.path.abspath(path))
        lib.rules_new.restype = ctypes.c_void_p
        lib.rules_handle.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
        lib.rules_handle.restype = ctypes.c_void_p
        lib.rules_free_text.argtypes = [ctypes.c_void_p]
        lib.rules_free.argtypes = [ctypes.c_void_p]
        self._lib = lib
        self._host = lib.rules_new()

    def ask(self, request):
        answer = self._lib.rules_handle(self._host, request.encode())
        try:
            return ctypes.string_at(answer)
        finally:
            self._lib.rules_free_text(answer)

    def close(self):
        host, self._host = self._host, None
        self._lib.rules_free(host)


class _Program:
    def __init__(self, path):
        pipe = subprocess.PIPE
        self._program = subprocess.Popen([path, "serve"], stdin=pipe, stdout=pipe)
        self._lock = threading.Lock()

    def ask(self, request):
        with self._lock:
            self._program.stdin.write(request.encode() + b"\n")
            self._program.stdin.flush()
            return self._program.stdout.readline()

    def close(self):
        self._program.stdin.close()
        self._program.wait()
        self._program.stdout.close()
