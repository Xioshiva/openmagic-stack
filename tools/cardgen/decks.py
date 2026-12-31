"""What a card wants the starting deck to be like: companion."""
import re

import words
from words import Unsupported, any_of, exact_noun

ODD = {"odd": "mana_value"}
for word, f in (("odd", ODD), ("even", {"not": ODD})):
    for text in (f"with (?:an )?{word} mana values?",):
        words.SUFFIXES.append((re.compile(text + r"(?=$|[ ,.])"), lambda m, c, f=f: f))


def only(t):
    return {"every": any_of([exact_noun(x, "library") for x in re.split(r" and (?=[a-z]+ cards$)", t)])}


def each(kind, f):
    return {"every": any_of([{"not": exact_noun(kind, "library")}, f])}


RULES = [
    (r"your starting deck contains only (.+)", lambda m: only(m[1])),
    (r"no card in your starting deck has more than one of the same mana symbol in its mana cost",
     lambda m: {"every": {"not": "repeats_mana_symbol"}}),
    (r"each (.+? card) in your starting deck is an? (.+ card)", lambda m: each(m[1], exact_noun(m[2], "library"))),
    (r"each (.+? card) in your starting deck has an activated ability", lambda m: each(m[1], "has_activated")),
    (r"each (.+? card) in your starting deck has a different name", lambda m: {"different_names": exact_noun(m[1], "library")}),
    (r"each (.+? card) in your starting deck shares a card type", lambda m: {"shared_type": exact_noun(m[1], "library")}),
    (r"each (.+? card) in your starting deck has (mana value \d+ or (?:less|greater))",
     lambda m: each(m[1], exact_noun("card with " + m[2], "library"))),
    (r"your starting deck contains at least twenty cards more than the minimum deck size", lambda m: {"larger": 20}),
]


def companion(t):
    for pattern, f in RULES:
        m = re.fullmatch(pattern, t.lower().rstrip("."))
        if m:
            return f(m)
    raise Unsupported("companion: " + t)
