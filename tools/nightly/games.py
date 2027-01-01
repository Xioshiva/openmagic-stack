#!/usr/bin/env python3
"""Plays thousands of random games with real cards and looks for crashes, freezes
and very slow games. See README.md.

    python3 games.py                          a full night
    python3 games.py --games 100              a short try
    python3 games.py replay commander 12345   one game again, with every choice
"""
import argparse
import datetime
import functools
import itertools
import json
import os
import random
import re
import resource
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "target" / "nightly"
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]

# What is played, and how many of ten games are of that kind.
KINDS = {
    "commander": (4, "Commander games for two to six players, with all checks"),
    "guesses": (1, "Commander games that also check guesses about hidden cards"),
    "decks": (2, "two-player games with random decks"),
    "bots": (3, "games of the rules bot, for two to six players"),
}
# The turn from which on a game of the bots that doesn't end is a stalemate.
STALEMATE = 500
# Five games in a row are of the same kind, because the number of players comes
# from the seed as well.
ORDER = [kind for kind, (share, _) in KINDS.items() for _ in range(share)]
TESTS = {
    "commander": ("magic_commander", "commander_games_with_real_cards"),
    "guesses": ("magic_commander", "guesses_with_real_cards"),
    "decks": ("magic", "random_games_with_random_cards"),
}


def build():
    """Builds fast programs that still have all of Rust's own checks."""
    env = {
        **os.environ,
        "CARGO_TARGET_DIR": str(TARGET),
        "CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS": "true",
        "CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS": "true",
    }
    tests = ["-p", "rules-cards", "--features", "magic", "--test", "magic", "--test", "magic_commander"]
    programs = {}
    for command in (["test", "--no-run", *tests], ["build", "-p", "rules-cli"]):
        run = subprocess.run(
            ["cargo", *command, "--release", "--message-format", "json-render-diagnostics"],
            cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        if run.returncode:
            sys.exit("THE ENGINE DOESN'T BUILD\n" + run.stderr[-3000:])
        for name, path in re.findall(r'"target":\{[^{}]*?"name":"([^"]+)".*?"executable":"([^"]+)"', run.stdout):
            programs[name] = path
    return programs


@functools.lru_cache
def pool():
    """The names of all lands, and of everything else that a deck can have."""
    lands, others = [], []
    for line in (ROOT / "crates" / "cards" / "data" / "magic" / "cards.jsonl").read_text().splitlines():
        card = json.loads(line)
        types = card.get("types", [])
        if "land" in types:
            lands.append(card["name"])
        elif "conspiracy" not in types and "Attraction" not in card.get("subtypes", []) and "only_for_ante" not in card:
            others.append(card["name"])
    return lands, others


def deck(rng, lands, others):
    """A deck of random cards, for the bots. It has lands of all colours."""
    cards = [f"4 {b}" for b in BASICS] + [f"1 {n}" for n in rng.sample(lands, 4) + rng.sample(others, 36)]
    return "\n".join(cards)


def command(programs, kind, seed, folder):
    """The program that plays this game, and its environment."""
    if kind != "bots":
        program, test = TESTS[kind]
        env = {"MAGIC_SEED": str(seed), "MAGIC_GAMES": "1", "MAGIC_TRACE": "1"}
        return [programs[program], test, "--exact", "--nocapture"], env
    rng = random.Random(seed)
    cards, files = pool(), []
    for i in range(2):
        files.append(f"{folder}/{seed}-{i}.txt")
        Path(files[i]).write_text(deck(rng, *cards))
    players = str(2 + seed % 5)
    line = [programs["rules-cli"], "--deck", files[0], "--against", files[1], "--players", players, "--seed", str(seed)]
    return line, {}


class Game:
    """One game that was played, and what came of it."""

    def __init__(self, kind, seed, seconds, state, output):
        self.kind, self.seed, self.seconds, self.state = kind, seed, seconds, state
        lines = output.splitlines()
        panic = next((i for i, l in enumerate(lines) if " panicked at " in l), None)
        end = len(lines) if panic is None else panic
        if state == "freeze":
            self.place, self.message = "no end", ""
        elif panic is not None:
            self.place = "at " + lines[panic].split(" panicked at ")[1].rstrip(":")
            # Until Rust's hint about backtraces, or what the test says about it.
            said = itertools.takewhile(lambda l: l and not l.startswith(("note: ", "problem ")), lines[panic + 1 :])
            self.message = " / ".join(l.strip() for l in itertools.islice(said, 3))
        else:
            # A full stack or too little memory ends the program without a panic.
            self.place, self.message = state, " / ".join(lines[-3:])
        steps = [l for l in lines[:end] if l.strip() and "running 1 test" not in l]
        self.last = steps[-3:]
        # The choice that took longest. The bots' games don't say when they made one.
        times = [(float(m[1]), l) for l in steps if (m := re.match(r"\[(\d+\.\d+)\] ", l))]
        if state == "freeze" and times:
            times.append((seconds, ""))
        self.longest = max(((b - a, l) for (a, l), (b, _) in zip(times, times[1:])), default=(0, ""))


def play(programs, kind, seed, limit, folder):
    line, env = command(programs, kind, seed, folder)
    out = Path(folder) / f"{seed}.out"
    start = time.monotonic()
    with open(out, "wb") as file:
        game = subprocess.Popen(
            line, cwd=ROOT / "crates" / "cards", env={**os.environ, **env, "RUST_BACKTRACE": "0"},
            stdin=subprocess.DEVNULL, stdout=file, stderr=subprocess.STDOUT,
        )
        try:
            code = game.wait(limit)
            state = "ok" if code == 0 else f"ended with code {code}"
        except subprocess.TimeoutExpired:
            game.kill()
            game.wait()
            state = "freeze"
    seconds = time.monotonic() - start
    text = out.read_text(errors="replace")
    if state == "ok" and "Stopped after 200000 decisions" in text[-200:]:
        state = "freeze"
    # It goes on as it should, but nobody can lose, with a Platinum Angel each.
    turns = re.findall(r"^--- Turn (\d+)", text, re.M)
    if state == "freeze" and turns and int(turns[-1]) >= STALEMATE:
        state = "stalemate"
    for left in Path(folder).glob(f"{seed}*"):
        left.unlink()
    return Game(kind, seed, seconds, state, text)


def cut(text, length=300):
    return text if len(text) <= length else text[:length] + " ..."


def report(games, asked, minutes, limit, wait, slow):
    commit = subprocess.run(
        ["git", "log", "-1", "--format=%h (%s)"], cwd=ROOT, stdout=subprocess.PIPE, text=True
    ).stdout.strip()
    bad = [g for g in games if g.state not in ("ok", "stalemate")]
    endless = [g for g in games if g.state == "stalemate"]
    slow_ones = [g for g in games if g.state == "ok" and (g.longest[0] > wait or g.seconds > slow)]
    slow_ones.sort(key=lambda g: (-g.longest[0], -g.seconds))
    freezes = sum(g.state == "freeze" for g in bad)
    lines = [
        f"Engine {commit}",
        f"{len(games)} games in {max(1, round(minutes))} minutes: {len(bad) - freezes} crashed, {freezes} froze, "
        f"{len(slow_ones)} very slow",
    ]
    if len(games) < asked:
        lines.append(f"The time was up before the other {asked - len(games)} of {asked} games.")
    for kind, (_, what) in KINDS.items():
        times = sorted(g.seconds for g in games if g.kind == kind)
        if times:
            usual, most = statistics.median(times), times[-1]
            one = max(g.longest[0] for g in games if g.kind == kind)
            one = f", one choice at most {one:.1f} s" if one else ""
            lines.append(f"- {len(times)} {what}: usually {usual:.1f} s, at most {most:.1f} s{one}")

    def again(g):
        return f"    again: python3 tools/nightly/games.py replay {g.kind} {g.seed}"

    if endless:
        lines.append(f"- Stopped after turn {STALEMATE}, because nobody seems to be able to win: {len(endless)} of these")
        lines += [again(g) for g in endless[:3]]
    places = {}
    for g in bad:
        places.setdefault((g.state, g.kind) if g.state == "freeze" else g.place, []).append(g)
    for place, same in sorted(places.items(), key=lambda p: -len(p[1])):
        freeze = same[0].state == "freeze"
        what = f"FREEZE, no end after {limit} s or 200000 choices" if freeze else f"CRASH, {place}"
        lines.append(f"\n{what}: {len(same)} of the games")
        for message in list(dict.fromkeys(g.message for g in same))[:3]:
            lines += [f"  {cut(message)}"] if message else []
        lines += [again(g) for g in same[:3]]
        if freeze and same[0].longest[0] > limit / 4:
            lines.append(f"  stuck for {same[0].longest[0]:.1f} s after: {cut(same[0].longest[1])}")
        else:
            lines += ["  last choices:"] + [f"    {cut(l)}" for l in same[0].last]
    if slow_ones:
        lines.append(f"\nVERY SLOW, one choice over {wait} s or the game over {slow} s: {len(slow_ones)} of the games")
    for g in slow_ones[:5]:
        lines.append(f"  {g.seconds:.1f} s in all" + (f", {g.longest[0]:.1f} s for: {cut(g.longest[1])}" if g.longest[1] else ""))
        lines.append(again(g))
    return "\n".join(lines), bool(bad or slow_ones)


def main():
    today = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d")
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("replay", nargs="*", help="replay KIND SEED")
    parser.add_argument("--games", type=int, default=3000)
    parser.add_argument("--seed", type=int, default=int(today) * 100_000, help="of the first game, else from the date")
    parser.add_argument("--minutes", type=float, default=90, help="start no more games after this time")
    parser.add_argument("--freeze", type=int, default=120, help="seconds after which a game is stopped")
    parser.add_argument("--wait", type=float, default=3, help="seconds for one choice that make a game very slow")
    parser.add_argument("--slow", type=int, default=90, help="seconds for the whole game that do so")
    parser.add_argument("--save", help="also write the report to this file")
    o = parser.parse_args()
    programs = build()
    # A game that takes all the memory has to fail alone.
    resource.setrlimit(resource.RLIMIT_AS, (4 << 30, resource.getrlimit(resource.RLIMIT_AS)[1]))
    with tempfile.TemporaryDirectory() as folder:
        if o.replay:
            if len(o.replay) != 3 or o.replay[1] not in KINDS:
                parser.error(f"replay needs one of {', '.join(KINDS)} and a seed")
            line, env = command(programs, o.replay[1], int(o.replay[2]), folder)
            return subprocess.run(line, cwd=ROOT / "crates" / "cards", env={**os.environ, **env}).returncode
        start, games, lock = time.monotonic(), [], threading.Lock()

        def one(n):
            if time.monotonic() - start < o.minutes * 60:
                game = play(programs, ORDER[n // 5 % len(ORDER)], o.seed + n, o.freeze, folder)
                with lock:
                    games.append(game)

        with ThreadPoolExecutor(os.cpu_count()) as pool:
            list(pool.map(one, range(o.games)))
    text, problems = report(games, o.games, (time.monotonic() - start) / 60, o.freeze, o.wait, o.slow)
    print(text)
    if o.save:
        Path(o.save).parent.mkdir(parents=True, exist_ok=True)
        Path(o.save).write_text(text + "\n")
    return int(problems)


if __name__ == "__main__":
    sys.exit(main())
