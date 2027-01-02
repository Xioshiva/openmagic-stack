#!/usr/bin/env python3
"""Writes the sets that can be drafted, crates/cards/data/magic/sets/CODE.json. docs/DRAFT.md explains the format.

    python3 tools/draft_sets.py             writes all of them again
    python3 tools/draft_sets.py CODE ...    only these
    python3 tools/draft_sets.py --people CODE     keeps how good each card is for people, from the public data of 17Lands
    python3 tools/draft_sets.py --measure CODE    lets bots play for some minutes, and keeps how good each card was for them
    python3 tools/draft_sets.py --check     fails if a file has something that SETS below doesn't say, without downloading anything

To add a set, add it to SETS with what is in its packs, and run this. Then --people, if 17Lands has the set, and --measure, which
starts from that. The files hold names and rarities of cards, and what we worked out, nothing else. Names and rarities come from Scryfall, like the rest of our lists (tools/cards.py, which also says where the downloads are kept). What is in a
pack comes from Wizards' own pages, which `source` names.
"""
import json
import pathlib
import subprocess
import sys

import cards
import draft_people

SETS_DIR = cards.PACK / "sets"
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
RARITIES = ["common", "uncommon", "rare", "mythic"]
NEWS = "https://magic.wizards.com/en/news/feature/"


def one(**of):
    """A place in the pack, and how often its card comes from which group."""
    return {"from": of}


def some(n, **of):
    return {"cards": n, "from": of}


# A rare has two places on the sheet, a mythic rare has one.
def rare(rares, mythics):
    return one(rare=2 * rares, mythic=mythics)


# Wizards gives these numbers for Foundations, versions with other art counted as the same card. The second of the two cards
# is foil, which makes no difference in a game.
WILDCARDS = some(2, common=185, uncommon=607, rare=179, mythic=29)

# What is in the packs. `also` names groups besides the rarities: a query for Scryfall. Their cards are left out of the rarities.
SETS = {
    "fdn": {
        "source": NEWS + "collecting-foundations",
        "also": {"dual": "e:fdn r:common t:land cn>=259 cn<=271 -!\"Evolving Wilds\"", "guest": "e:spg cn>=74 cn<=83"},
        "pack": [some(6, common=1), one(common=985, guest=15), some(3, uncommon=1), rare(60, 20), WILDCARDS, one(dual=1, basic=1)],
    },
    "blb": {
        "source": NEWS + "collecting-bloomburrow, which doesn't say how often a wildcard has which rarity: these are the numbers of Foundations",
        "also": {"guest": "e:spg cn>=54 cn<=63"},
        "pack": [some(6, common=1), one(common=985, guest=15), some(3, uncommon=1), rare(60, 20), WILDCARDS, one(basic=1)],
    },
    "m10": {
        "source": "the usual pack from 2008 to 2023, without the foil card that one in four had",
        "pack": [some(10, common=1), some(3, uncommon=1), rare(53, 15), one(basic=1)],
    },
}


def known_names():
    """The cards of the engine, as it calls them."""
    with open(cards.PACK / "cards.jsonl", encoding="utf-8") as lines:
        return {json.loads(line)["name"] for line in lines}


def downloaded(code):
    path = cards.DATA / "draft" / f"{code}.json"
    if not path.exists():
        found = [c for c in cards.search(f"e:{code} is:booster", "prints") if "Basic Land" not in c["type_line"]]
        cards.save(path, {"name": found[0]["set_name"], "cards": [{k: c[k] for k in ("name", "rarity")} for c in found]})
    return cards.load(path)


def group(code, name, query):
    path = cards.DATA / "draft" / f"{code}-{name}.json"
    if not path.exists():
        cards.save(path, [c["name"] for c in cards.search(query)])
    return cards.load(path)


def make(code):
    about, data, ours = SETS[code], downloaded(code), known_names()

    def called(name):
        name = name if name in ours else name.split(" // ")[0]
        if name not in ours:
            sys.exit(f"{code}: the engine has no card {name}")
        return name

    sheets = {name: {called(c) for c in group(code, name, query)} for name, query in about.get("also", {}).items()}
    taken = set().union(*sheets.values())
    for rarity in RARITIES:
        sheets[rarity] = {called(c["name"]) for c in data["cards"] if c["rarity"] == rarity} - taken
    sheets["basic"] = BASICS
    return {"code": code, "name": data["name"], "source": about["source"],
            "sheets": {name: list(c) if name == "basic" else sorted(c) for name, c in sheets.items()}, "pack": about["pack"]}


def write(code, **ratings):
    """Writes the file of a set. What `ratings` doesn't have stays as it was."""
    new = make(code)
    path = SETS_DIR / f"{code}.json"
    old = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    there = {name for names in new["sheets"].values() for name in names}
    for kind in ("ratings", "people"):
        new[kind] = {name: r for name, r in sorted(ratings.get(kind, old.get(kind, {})).items()) if name in there}
    new["credit"] = draft_people.CREDIT if new["people"] else ""
    lines = [f'"{name}": {json.dumps(names, ensure_ascii=False)}' for name, names in new["sheets"].items()]
    slots = [json.dumps(slot) for slot in new["pack"]]
    text = ",\n".join([f'"{k}": {json.dumps(new[k], ensure_ascii=False)}' for k in ("code", "name", "source")]
                      + ['"sheets": {\n' + ",\n".join(lines) + "}", '"pack": [\n' + ",\n".join(slots) + "]"]
                      + [f'"{k}": {json.dumps(new[k], ensure_ascii=False)}' for k in ("credit", "people", "ratings") if new[k]])
    SETS_DIR.mkdir(exist_ok=True)
    path.write_text("{" + text + "}\n", encoding="utf-8")
    print(f"{code}: {new['name']},", ", ".join(f"{len(names)} {name}" for name, names in new["sheets"].items()))


def people(code):
    """Works out how good the cards are for people. Takes a minute, and before that long downloads."""
    path = SETS_DIR / f"{code}.json"
    if not path.exists():
        write(code)
    there = [name for names in cards.load(path)["sheets"].values() for name in names]
    lands = {d["name"] for d in map(json.loads, open(cards.PACK / "cards.jsonl", encoding="utf-8")) if "land" in d["types"]}
    write(code, people=draft_people.people(code, [name for name in there if name not in lands]))


def measure(code, drafts):
    """Lets the bots play until it shows which cards are good for them. Takes minutes."""
    example = ["cargo", "run", "--release", "-q", "-p", "rules-draft", "--example", "measure", "--"]
    done = subprocess.run([*example, str(SETS_DIR / f"{code}.json"), *drafts], check=True, stdout=subprocess.PIPE, cwd=cards.ROOT)
    write(code, ratings=json.loads(done.stdout))


def check():
    """What can be seen without the data of the cards: the packs, and that each card is there once."""
    files = {path.stem: json.loads(path.read_text(encoding="utf-8")) for path in SETS_DIR.glob("*.json")}
    wrong = [code for code in files.keys() ^ SETS.keys()]
    for code in files.keys() & SETS.keys():
        names = [name for sheet in files[code]["sheets"].values() for name in sheet]
        same = all(files[code][k] == SETS[code][k] for k in ("source", "pack"))
        rated = files[code].get("ratings", {}).keys() | files[code].get("people", {}).keys()
        credit = draft_people.CREDIT if "people" in files[code] else None
        more = {"ratings", "people", "credit"}
        if not same or len(names) != len(set(names)) or set(files[code]) - more != {"code", "name", "source", "sheets", "pack"} \
                or not rated <= set(names) or files[code].get("credit") != credit:
            wrong.append(code)
    if wrong:
        sys.exit(f"run python3 tools/draft_sets.py again for {', '.join(sorted(wrong))}")


if __name__ == "__main__":
    if sys.argv[1:] == ["--check"]:
        check()
    elif sys.argv[1:2] == ["--measure"]:
        measure(sys.argv[2], sys.argv[3:4])
    elif sys.argv[1:2] == ["--people"]:
        people(sys.argv[2])
    else:
        for code in sys.argv[1:] or SETS:
            write(code)
