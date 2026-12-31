"""Cards that somebody looks at or shows: kinship, "if a creature card is
revealed this way", "the revealed card"."""
import re

import conditions
import effects as fx
import phrases
from words import exact_noun


def one_seen(c):
    """Whether the latest instruction showed you one card."""
    for e in reversed(c.acts):
        k, v = next(iter(e.items())) if isinstance(e, dict) else (e, None)
        if k in ("look_at", "reveal"):
            return isinstance(v, dict) and v.get("top_cards", {}).get("count", 1) == 1 and "top_cards" in v and "each_" not in str(v)
        if k != "if":
            return False
    return False


@fx.SENTENCES.append
def may_show(t, c, p, before):
    """ "Look at the top card of your library. You may reveal it. If you do, ..." """
    m = re.fullmatch(r"you may reveal (?:it|that card)(?: if (it's .+))?", t, re.I)
    if not m or not c.pool or c.pool["rest"] or not one_seen(c) or c.last != "pool" and c.last is not c.pool["mark"]:
        return None
    e = {"may": {"do": [{"reveal": "last"}]}}
    return [{"if": {"is": conditions.condition(m[1], c), "then": [e]}}] if m[1] else [e]


def shown(before):
    """The instructions of the latest "you may reveal"."""
    e = before[-1] if before else None
    while isinstance(e, dict) and "if" in e and not e["if"].get("else"):
        e = e["if"]["then"][-1]
    do = e["may"]["do"] if isinstance(e, dict) and "may" in e and not e["may"].get("otherwise") else None
    return do if do and do[0] == {"reveal": "last"} else None


@fx.SENTENCES.append
def if_shown(t, c, p, before):
    """ "If an instant or sorcery card is revealed this way, transform ~." """
    m = re.fullmatch(r"if an? (.+? card(?: with [^,]+)?) is revealed this way, (.+)", t, re.I)
    do = shown(before) if m else None
    if do is None:
        return None
    f = exact_noun(m[1].lower(), "graveyard", c=c)
    do.append({"if": {"is": {"matches": ["last", f]}, "then": fx.sentence(m[2], c, p, [])}})
    return []


# ---- Numbers ----

@phrases.NUMBERS.append
def tapped(t, c):
    """ "Tap any number of untapped creatures you control. You gain 4 life for each creature tapped this way." """
    m = re.fullmatch(r"(?:the )?(?:number of )?(.+?) tapped this way", t)
    if not m or re.search(r"\b(?:other|each)\b", m[1]):
        return None
    f = exact_noun(m[1], c=c)
    if not c.acts:
        return {"count_sel": "paid"} if c.tapped and c.cost in (None, "tapped") else None
    done = once(e for e in inside(c.acts) if isinstance(e, dict) and set(e) & {"tap", "pick"})
    if len(done) == 2 and "pick" in done[0] and done[1] == {"tap": "picked"} and f != "any":
        return {"count_sel": "picked"}
    return None


def once(effects):
    """Without those that are noted twice."""
    out = []
    for e in effects:
        if e not in out:
            out.append(e)
    return out


def inside(effects):
    """These instructions and those that they contain, in order."""
    for e in effects:
        yield e
        v = next(iter(e.values())) if isinstance(e, dict) else None
        for part in ("do", "then") if isinstance(v, dict) else ():
            yield from inside(v.get(part, []))


def revealed(c):
    """ "The revealed card": the only one that an instruction or a cost showed."""
    if not c.acts:
        return "paid" if c.cost == "revealed" else None
    seen = once(e["reveal"] for e in inside(c.acts) if isinstance(e, dict) and "reveal" in e)
    if len(seen) != 1 or not isinstance(seen[0], dict) or "each_" in str(seen[0]) or seen[0].get("top_cards", {"count": 2}).get("count", 1) != 1:
        return None
    import thisway
    moves = [k for e in c.acts for k, _ in thisway.inner(e) if k not in thisway.QUIET | {"reveal"}]
    return None if moves else "last"
