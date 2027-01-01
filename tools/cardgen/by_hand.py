"""Lines that are written by hand, because only one card has something like it.

`CARDS` in every file `hand_*.py` has for a card face its lines by `key(line)`, a
checksum, so that a definition is never used for other words than it was written
for. `hand_cards.py` also has the short words that all of them use. What
stands there for a line of a permanent is a list of abilities; for a spell it
is the whole body, or a list if the line is something apart from the effect.

`{"card": {"ways": [...]}}` in a list is for the other fields of a card, and
`"card"` next to the effects of a spell, too.

In a list of abilities or effects there can be words instead, which are then
converted like the text of a card. A text for a whole line is read as a line,
and `"token": "2/2 black Zombie creature token"` stands for such a token.
"""
import importlib
import pathlib
import zlib

import effects as fx
import tokens
from phrases import Unsupported

EFFECTS = {"effects", "do", "then", "else", "otherwise", "win", "lose", "begins"}


BOOKS = [importlib.import_module(p.stem) for p in sorted(pathlib.Path(__file__).parent.glob("hand_*.py"))]
CARDS = {}
for book in BOOKS:
    for face, lines in book.CARDS.items():
        CARDS.setdefault(face, {}).update(lines)


def key(line):
    return f"{zlib.crc32(line.encode()) & 0xffffff:06x}"


def find(name, line):
    """What was written for this line, if something was."""
    return CARDS.get(name, {}).get(key(line))


def filled(conv, x, c, at=None):
    """The definition with everything that was left in words."""
    if at == "token" and isinstance(x, dict):
        return conv.tokens.add(filled(conv, x, c))
    if isinstance(x, dict) and "effects" in x:
        c = conv.ctx(it=x.get("it", "this"), they=x.get("they"), spell=c.spell, amount=True)
        c.targets = list(x.get("targets", []))
        out = {k: filled(conv, v, c, k) for k, v in x.items() if k not in ("it", "they", "targets")}
        return {**out, **({"targets": c.targets} if c.targets else {})}
    if isinstance(x, dict):
        return {k: filled(conv, v, c, k) for k, v in x.items()}
    if at == "token" and isinstance(x, str) and " token" in x:
        return tokens.token(x, c, conv.quoted)
    if at == "one_of" and isinstance(x, list) and all(isinstance(y, str) and " token" in y for y in x):
        return [tokens.token(y, c, conv.quoted) for y in x]
    if not isinstance(x, list):
        return x
    out = []
    for y in x:
        if at in EFFECTS and isinstance(y, str) and " " in y:
            out += fx.body(y, c, conv.quoted)
        else:
            out.append(filled(conv, y, c))
    return out


def abilities(conv, items, d, kind):
    """Adds what stands for a line of a permanent, or beside a spell's effect."""
    for x in items:
        if isinstance(x, str):
            conv.line(x, d, kind)
        elif "keywords" in x:
            d["keywords"] += filled(conv, x["keywords"], conv.ctx(it="this"))
        elif "card" in x:
            for k, v in x["card"].items():
                d[k] = d.get(k, []) + v if isinstance(v, list) else v
        else:
            d["abilities"].append(filled(conv, x, conv.ctx(it="this")))


def body(conv, given):
    """The effect of a spell, from one line or from several."""
    given = [{k: v for k, v in g.items() if k != "card"} for g in given]
    x = given[0]
    if len(given) > 1:
        if any("modes" in g for g in given) or sum("targets" in g for g in given) > 1:
            raise Unsupported("by hand: the effect")
        x = {**x, **{k: v for g in given for k, v in g.items()}, "effects": [e for g in given for e in g["effects"]]}
    if "modes" in x:
        return {**x, "modes": [filled(conv, m, conv.ctx(spell=True)) for m in x["modes"]]}
    return filled(conv, x, conv.ctx(spell=True))
