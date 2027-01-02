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


NAMED = {k["name"]: k.get("is") for k in json.loads((pathlib.Path(__file__).parents[2] / "crates/core/src/keywords.json").read_text())}
LIMITS = [("only once each turn", "once_per_turn"), ("only once.", "only_once"), ("only as a sorcery", "sorcery"),
          ("exhaust ability only once", "only_once"), ("only during your upkeep", "upkeep")]


def problems(card, d, tokens):
    faces = card.get("card_faces") or [card]
    t = " \n ".join(f.get("oracle_text", "") for f in faces).replace("\u2212", "-")
    reminders = re.findall(r"\([^()]*\)", t)
    t = re.sub(r"\([^()]*\)", "", t)
    for word in [x for f in faces for x in (f["name"], f["name"].split(",")[0])]:
        t = t.replace(word, "~")
    low = t.lower()
    # A payment that brings something else is one choice with two outcomes.
    low = re.sub(r"\bif you (?:do|don't|can't)\b|\bif able\b", "", low)
    text = json.dumps({k: v for k, v in d.items() if k not in ("name", "text", "id")})
    # Tokens carry part of the text.
    made = json.dumps([{k: v for k, v in tokens[x].items() if k != "text"} for x in re.findall(r'"token": "([^"]+)"', text) if x in tokens])
    # What its keywords stand for.
    kw = [NAMED[k] for k in [next(iter(k)) if isinstance(k, dict) else k for x in [d, *d.get("faces", [])] for k in x.get("keywords", [])] if k in NAMED]
    both = text + made + json.dumps(kw)
    # Reminder text says when an ability can be used.
    for r in reminders:
        for words, mark in LIMITS:
            if words in r and not re.search(r"Equip|Plot|Fortify|Reconfigure", r) and mark not in both:
                yield f"reminder {words}"
    objs = [x for x in walk([json.loads(text), json.loads(made)]) if isinstance(x, dict)]

    n = len(re.findall(r"\btarget\b(?! of)", low)) + len(re.findall(r"among [^.]*targets", low))
    have = sum(len(x["targets"]) for x in objs if isinstance(x.get("targets"), list))
    if "whenever ~ enters or attacks" not in low and n != have and " or " not in low.split("target")[0]:
        yield f"targets {n} vs {have}"
    asked = len(re.findall(r"\bmay\b(?! play| choose| cast| be cast| look at the top|[^.]* rather than pay)", low))
    # Keywords that ask without the word.
    more = len(re.findall(r"\bunless\b|\bup to\b|\bany number\b|\bpiles\b|\band/or\b|with that name|with the chosen name|\b(?:fabricate|graft|modular|cumulative upkeep|ward|extort|exploit|tribute|echo|soulshift|recover|backup|when you cycle this card and when)\b", low))
    have = sum(any(k in x for k in ("may", "enters_as_copy", "pay", "optional", "free", "up_to", "any_number")) for x in objs)
    if not asked <= have <= asked + more and " or " not in low:
        yield "may"
    nums = {int(x) for x in re.findall(r"\d+", t)} | {v for k, v in NUM.items() if re.search(rf"\b{k}\b", low)}
    # Half-open limits may be written as one more or one less.
    miss = {x for x in nums if not {x, x + 1, x - 1} & ints([json.loads(text), json.loads(made)])}
    if miss - {0, 1}:
        yield f"numbers {sorted(miss)}"
    for rx, marks in [
        (r"\b(another|other)\b", ('"other"', '"another": true', "each_opponent", "This", "add_", '"or_to"', '"exile": {', '"rest"', '"dug"', '"except"')), (r"opponent", ("opponent", '"who"', "defending", '"not": "your_turn"')),
        (r"until your next turn", ("your_next_turn",)), (r"nontoken", ('{"not": "token"}',)), (r"\bnonland", ('{"not": {"type": "land"}}',)),
        (r"\btapped\b", ("tapped",)), (r"\buntap", ('"untap"', '{"not": "tapped"}', "doesnt_untap", "tap_others", '"tap"', "becomes_untapped")), (r"\bif\b", ("searched", "searches_top", '"if"', '"otherwise"', "exile_instead", '"rule": {', "exiled_instead", "counter_into", "exile_after",
                        "instead_of_graveyard", '"ways_to_cast"', '"change_', "exile_if_buried")),
        (r"\bas long as\b", ('"if"', '"while', '"forever"')), (r"\bunless\b", ("unless", '"not"', '"pay"')), (r"\bonly\b", ("only", "sorcery_speed", "once_per_turn", '"if"', "per_turn")),
        (r"\bonce each turn", ("once_per_turn",)), (r"\bfor each\b|(?<!any )number of", ("attack_cost", "count", "_of", "times", "divide", "cards_in", "happened", "kinds", '"number', "colors_spent", "different", '"for_each"', "create_copy", "any_number", "may_play")), (r"\battacking\b", ("attacking", "must_attack")),
        (r"\blegendary\b", ("legendary",)), (r"\bcombat damage\b", ("combat",)), (r"\bgraveyard", ("graveyard", "dies", "surveil", "mill", "manifest_dread", '"exile": {"count"', '"exile": {"what"', '"craft"')),
        (r"\brandom\b", ("random",)), (r"\bnon-?[a-z]+", ('"not"',)), (r"\bwithout\b", ('"not"', '"free"')), (r"\bdouble|twice\b", ("double", "times")),
        (r"\binstead\b", ('"else"', "instead", "more_", "change_", "times", "counter_into", "exile_after")), (r"\bsorcery\b", ("sorcery",)), (r"\bupkeep\b", ("upkeep",)), (r"\bdraw\b", ("draw",)),
        (r"\beach player\b", ("each_player", '"any"', "controller_sacrifices")), (r"\bcontroller\b", ("controller", "unless_pays", "doesnt_untap", '"host"', "attack_cost")),
        (r"\bexcept\b", ("blocked_only_by", '"except"')), (r"\bequal\b", ("_of", "count", "that_much", "cards_in", "different", "times", "greatest", "devotion", "happened", "spent", "drawn", "died", "done_to")), (r"\bbasic\b", ("basic",)),
        (r"\bthen shuffle\b", ("search", '"shuffle')), (r"\ball\b", ('"each"', "each_", '"any"', "lose_all", "prevent_all", "cards_in", '"affects"', '"all": true', '"rest"', '"dug"', '"last"', "hand_size_of", "controller_sacrifices")),
        (r"\bmust|attacks? each\b", ("must_attack",)), (r"\bblocked\b", ("block",)), (r"\bcan't\b", ("cant", "blocked_only", "attack_cost", "players_who", '"except"')),
        (r"\bnext end step\b", ("later",)), (r"\bflash\b", ("flash",)), (r"\bcolorless\b", ("colorless", "[]")),
    ]:
        if re.search(rx, low) and not any(m in both for m in marks):
            yield "word " + rx


def words(card):
    return " // ".join(f.get("oracle_text", "") for f in card.get("card_faces") or [card]).replace("\n", " / ")


def main():
    cards = {}
    for c in json.load(open(sys.argv[1])):
        cards[c["name"]] = c
        if c.get("card_faces"):
            cards.setdefault(c["card_faces"][0]["name"], c)
    folder = pathlib.Path(sys.argv[2])
    read = lambda f: [json.loads(x) for x in (folder / f).read_text().splitlines()]
    tokens = {t.get("id", t["name"]): t for t in read("tokens.jsonl")}
    kinds = collections.defaultdict(list)
    for d in read("cards.jsonl"):
        for p in problems(cards[d["name"]], d, tokens):
            kinds[re.sub(r"\d+", "N", p) if p.startswith("numbers") else p].append((d["name"], p))
    for k, v in sorted(kinds.items(), key=lambda x: -len(x[1])):
        print(f"\n{len(v)}  {k}")
        for name, p in v[:int(sys.argv[3]) if len(sys.argv) > 3 else 4]:
            print("   ", name, "|", words(cards[name])[:230], "|", p)


if __name__ == "__main__":
    main()
