#!/usr/bin/env python3
"""Brings the formats of real cards up to date: which cards belong to them, and which are banned or restricted.

    python3 tools/formats/update.py [cards.json [--some]]

Run it after a new set and after each announcement of bans. It writes crates/cards/data/magic/pools.txt and the
lists `banned` and `restricted` in formats.json beside it, and prints what has changed. Everything else in
formats.json is written by hand.

The data are Scryfall's card objects, one of each card. Without a file, they are downloaded
(https://scryfall.com/docs/api/bulk-data). With `--some` the file has only some cards, and the others stay as they are:
that is enough for a new set, but not for bans and for sets that leave a format. Nothing of them is kept but the names, which the engine has anyway.
"""
import json
import pathlib
import sys
import urllib.request

FOLDER = pathlib.Path(__file__).resolve().parents[2] / "crates/cards/data/magic"
# The name of a format or a pool here, and there if it is another one.
THERE = {"standard_brawl": "standardbrawl"}
# Every pool has a letter in pools.txt. `*` is every card of the text.
LETTERS = {"standard": "s", "pioneer": "p", "modern": "m", "pauper": "c", "brawl": "a", "standard_brawl": "b", "every": "*"}


def load(url):
    agent = {"User-Agent": "deck-formats-update/1.0", "Accept": "application/json"}
    with urllib.request.urlopen(urllib.request.Request(url, headers=agent)) as answer:
        return json.load(answer)


def cards():
    if len(sys.argv) > 1:
        return json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
    return load(load("https://api.scryfall.com/bulk-data/oracle-cards")["download_uri"])


def known():
    """The cards of the engine: their names, and whether every format leaves them out because of what they are."""
    for line in (FOLDER / "cards.jsonl").read_text(encoding="utf-8").splitlines():
        card = json.loads(line)
        yield card["name"], "conspiracy" in card["types"] or card.get("only_for_ante", False)


def legalities(names):
    """What each card of the engine may do in which format."""
    out = {}
    for card in cards():
        # The engine calls a card with two faces by its front.
        name = card["name"] if card["name"] in names else card["name"].split(" // ")[0]
        # Joke cards can have the name of a real one.
        if name in names and (name not in out or "legal" in card["legalities"].values()):
            out[name] = card["legalities"]
    return out


def changed(what, before, after):
    for sign, names in (("+", set(after) - set(before)), ("-", set(before) - set(after))):
        for name in sorted(names)[:40]:
            print(f"{what}: {sign} {name}")
        if len(names) > 40:
            print(f"{what}: {sign} and {len(names) - 40} more")


def old_pools():
    try:
        head, *lines = (FOLDER / "pools.txt").read_text(encoding="utf-8").splitlines()
    except FileNotFoundError:
        return {}
    cards = [line.split(" ", 1) for line in lines]
    pools = [one.split("=") for one in head.split()]
    return {pool: [name for has, name in cards if letter in (*has, "*")] for pool, letter in pools}


def main():
    names = dict(known())
    may = legalities(names)
    some = "--some" in sys.argv
    missing = sorted(set(names) - set(may))
    if missing and not some:
        print("Without data, so they count as allowed in the formats with all cards:", "; ".join(missing))

    before = old_pools()
    was_in = {pool: set(names) for pool, names in before.items()}

    def has(name, pool):
        if some and name not in may:
            return name in was_in[pool]
        return may.get(name, {}).get(THERE.get(pool, pool), "not_legal") != "not_legal"

    pools = {pool: [name for name in names if pool == "every" or has(name, pool)] for pool in LETTERS}
    for pool in pools:
        if not pools[pool]:
            sys.exit(f"The data have no card for {pool}, so nothing was written.")
        changed(f"cards of {pool}", before.get(pool, []), pools[pool])
    inside = {pool: set(pools[pool]) for pool in pools if pool != "every"}
    lines = [" ".join(f"{pool}={letter}" for pool, letter in LETTERS.items())]
    for name in sorted(names):
        letters = "".join(LETTERS[pool] for pool in inside if name in inside[pool])
        lines.append(f"{letters or '-'} {name}")
    (FOLDER / "pools.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")

    file = FOLDER / "formats.json"
    formats = json.loads(file.read_text(encoding="utf-8"))
    for f in formats:
        there = THERE.get(f["id"], f["id"])
        whole = f.get("pool", "every") == "every"
        for key, words in (("banned", {"banned", "not_legal"} if whole else {"banned"}), ("restricted", {"restricted"})):
            old = f.get(key, [])

            def listed(name):
                return name in old if some and name not in may else may.get(name, {}).get(there) in words
            new = sorted(name for name, never in names.items() if not never and listed(name))
            changed(f"{f['name']}, {key}", old, new)
            if new or key in f:
                f[key] = new
    file.write_text(json.dumps(formats, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
