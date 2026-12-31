#!/usr/bin/env python3
"""Compares converted cards with their text in ways that do not use the converter.

Prints cards where a count or a telling word of the text has no counterpart in
the definition. Known harmless differences are left out.
"""
import collections
import json
import pathlib
import re
import sys

NUM = dict(zip("two three four five six seven eight nine ten eleven twelve thirteen fifteen twenty".split(),
               [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 20]))


def walk(x):
    yield x
    if isinstance(x, dict):
        for v in x.values():
            yield from walk(v)
    elif isinstance(x, list):
        for v in x:
            yield from walk(v)


def ints(d):
    out = set()
    for x in walk(d):
        if isinstance(x, bool):
            continue
        if isinstance(x, int):
            out.add(abs(x))
        elif isinstance(x, str):
            out |= {int(n) for n in re.findall(r"\d+", x)}
    return out


def problems(card, d, tokens):
    t = re.sub(r"\([^()]*\)", "", card["oracle_text"]).replace("\u2212", "-")
    for word in (card["name"], card["name"].split(",")[0]):
        t = t.replace(word, "~")
    low = t.lower()
    text = json.dumps({k: v for k, v in d.items() if k not in ("name", "text", "id")})
    # Tokens carry part of the text.
    made = json.dumps([{k: v for k, v in tokens[x].items() if k != "text"} for x in re.findall(r'"token": "([^"]+)"', text) if x in tokens])
    both = text + made
    objs = [x for x in walk([json.loads(text), json.loads(made)]) if isinstance(x, dict)]

    n = len(re.findall(r"\btarget\b(?! of)", low)) + len(re.findall(r"among [^.]*targets", low))
    have = sum(len(x["targets"]) for x in objs if isinstance(x.get("targets"), list))
    if "whenever ~ enters or attacks" not in low and n != have and " or " not in low.split("target")[0]:
        yield f"targets {n} vs {have}"
    if len(re.findall(r"\byou may\b(?! play| choose new)", low)) != sum("may" in x or "enters_as_copy" in x for x in objs) and " or " not in low:
        yield "may"
    nums = {int(x) for x in re.findall(r"\d+", t)} | {v for k, v in NUM.items() if re.search(rf"\b{k}\b", low)}
    # Half-open limits may be written as one more or one less.
    miss = {x for x in nums if not {x, x + 1, x - 1} & ints([json.loads(text), json.loads(made)])}
    if miss - {0, 1}:
        yield f"numbers {sorted(miss)}"
    for rx, marks in [
        (r"\b(another|other)\b", ('"other"', '"another": true', "each_opponent", "This")), (r"opponent", ("opponent",)),
        (r"until your next turn", ("your_next_turn",)), (r"nontoken", ('{"not": "token"}',)), (r"\bnonland", ('{"not": {"type": "land"}}',)),
        (r"\btapped\b", ("tapped",)), (r"\buntap", ('"untap"', '{"not": "tapped"}', "doesnt_untap")), (r"\bif\b", ('"if"', '"otherwise"', "exile_instead")),
        (r"\bas long as\b", ('"if"',)), (r"\bunless\b", ("unless", '"not"')), (r"\bonly\b", ("only", "sorcery_speed", "once_per_turn")),
        (r"\bonce each turn", ("once_per_turn",)), (r"\bfor each\b|number of", ("count", "_of", "times")), (r"\battacking\b", ("attacking", "must_attack")),
        (r"\blegendary\b", ("legendary",)), (r"\bcombat damage\b", ("combat",)), (r"\bgraveyard", ("graveyard", "dies", "surveil", "mill")),
        (r"\brandom\b", ("random",)), (r"\bnon-?[a-z]+", ('"not"',)), (r"\bwithout\b", ('"not"',)), (r"\bdouble|twice\b", ("double", "times")),
        (r"\binstead\b", ('"else"', "exile_instead")), (r"\bsorcery\b", ("sorcery",)), (r"\bupkeep\b", ("upkeep",)), (r"\bdraw\b", ("draw",)),
        (r"\beach player\b", ("each_player", '"any"')), (r"\bcontroller\b", ("controller", "unless_pays", "doesnt_untap", '"host"')),
        (r"\bexcept\b", ("blocked_only_by",)), (r"\bequal\b", ("_of", "count", "that_much")), (r"\bbasic\b", ("basic",)),
        (r"\bthen shuffle\b", ("search",)), (r"\ball\b", ('"each"', "each_", '"any"', "lose_all", "prevent_all", "cards_in", '"affects"')),
        (r"\bmust|attacks? each\b", ("must_attack",)), (r"\bblocked\b", ("block",)), (r"\bcan't\b", ("cant", "blocked_only")),
        (r"\bnext end step\b", ("later",)), (r"\bflash\b", ("flash",)), (r"\bcolorless\b", ("colorless", "[]")),
    ]:
        if re.search(rx, low) and not any(m in both for m in marks):
            yield "word " + rx


def main():
    cards = {c["name"]: c for c in json.load(open(sys.argv[1]))}
    folder = pathlib.Path(sys.argv[2])
    read = lambda f: [json.loads(x) for x in (folder / f).read_text().splitlines()]
    tokens = {t["id"]: t for t in read("tokens.jsonl")}
    kinds = collections.defaultdict(list)
    for d in read("cards.jsonl"):
        for p in problems(cards[d["name"]], d, tokens):
            kinds[re.sub(r"\d+", "N", p) if p.startswith("numbers") else p].append((d["name"], p))
    for k, v in sorted(kinds.items(), key=lambda x: -len(x[1])):
        print(f"\n{len(v)}  {k}")
        for name, p in v[:int(sys.argv[3]) if len(sys.argv) > 3 else 4]:
            print("   ", name, "|", cards[name]["oracle_text"].replace("\n", " / ")[:230], "|", p)


main()
