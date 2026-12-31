""" "Put a charge counter on it or remove one from it": you choose one of two
things to do. It is the last rule that is tried."""
import re

import effects as fx
from phrases import N, fail, value
from words import Unsupported

VERBS = r"(?:put|unlock|remove|turn|return|create|draw|gain|destroy|exile|tap|untap|scry|surveil|mill|add|attach|sacrifice|discard|target|~|it|that creature|you)"


PT = r"([+-]\d+/[+-]\d+)"


@fx.rule(r"(.+? gets?) " + PT + " or " + PT + r" (until end of turn)")
def r_pump(m, c, p):
    saved = c.save()
    a = fx.one(f"{m[1]} {m[2]} {m[4]}", c, p)
    after = c.save()
    targets = c.targets
    c.load(saved)
    b = fx.one(f"{m[1]} {m[3]} {m[4]}", c, p)
    if c.targets != targets:
        raise Unsupported("choice: " + m[0])
    c.load(after)
    return [{"may": {"do": a, "otherwise": b}}]


@fx.rule(r"(.+?) if (it's an? [^,.]+? card), (then .+)")
def r_if_card(m, c, p):
    return fx.sentence(f"If {m[2]}, {m[1]}, {m[3]}", c, p, [])


@fx.rule(r"put the top (?:(" + N + r"|x) )?cards? of (your|that player's) library onto the battlefield( tapped)?( under your control)?")
def r_top(m, c, p):
    top = {"count": value(m[1], c)} if m[1] else {}
    if m[2] != "your":
        top["who"] = c.they or fail("player", m[0])
    c.moved, c.it, c.last = None, "last", "moved"
    e = {"what": {"top_cards": top}, "tapped": bool(m[3]), "yours": bool(m[4])}
    return [{"put_onto_battlefield": {k: v for k, v in e.items() if v}}]


@fx.rule(r"((?:put|unlock|remove|turn|return|create|draw|gain|destroy|exile|scry|surveil|mill) .+? or " + VERBS + r"\b .+)")
def r_either(m, c, p):
    """Both halves are said with the same things in mind, but the second can
    mean what the first one named: "remove one from it"."""
    why = None
    for q in re.finditer(r" or (?=" + VERBS + r"\b )", m[1]):
        saved = c.save()
        try:
            a = fx.one(m[1][:q.start()], c, p)
            kind = re.search(r"(\S+) counter", m[1][:q.start()])
            it = c.it if isinstance(c.it, dict) and "target" in c.it or c.it == "this" else None
            if it is None:
                targets = c.targets
                c.load(saved)
                c.targets = targets
            b = m[1][q.end():]
            if kind and re.match(r"remove one from ", b):
                b = b.replace("remove one ", f"remove a {kind[1]} counter ")
            b = fx.one(b, c, p)
        except Unsupported as e:
            why = why or e
            c.load(saved)
            continue
        c.it, c.moved, c.last = it, None, None
        return [{"may": {"do": a, "otherwise": b}}]
    raise why or Unsupported("effect: " + m[0])
