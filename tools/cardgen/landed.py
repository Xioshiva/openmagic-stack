"""Where a card of this effect went: "if you put an artifact onto the
battlefield this way", "if you don't cast it", "if a Hero enters this way"."""
import json
import re

import conditions
import effects as fx
from conditions import QUANTITY, at_least, compare, none, quantity
from phrases import KIND, N, counter_kind, fail, known, value
from thisway import inner
from words import all_of, exact_noun, number

LAND = "put_onto_battlefield"
# Effects that leave the permanents that arrived as `last`.
QUIET = {"gain_life", "lose_life", "draw", "put_counters", "modify", "add_mana", "look_at"}


def arrived(what, c):
    """Those of the permanents that were just put onto the battlefield."""
    for e in reversed(c.acts):
        for k, each in reversed(list(inner(e))):
            if k == LAND and not each:
                s = {"among": {"those": "last", "what": all_of([exact_noun(what, c=c), "on_battlefield"])}}
                c.it, c.moved, c.last = s, None, "moved"
                return {"count_sel": s}
            if k not in QUIET:
                fail("condition", what)
    fail("condition", what)


@conditions.rule(r"you put " + QUANTITY + r"(?P<what>.+?)(?: cards?)? onto the battlefield this way|" + QUANTITY.replace("<q>", "<p>")
                 + r"(?P<that>.+?)(?: card)? (?:(?:is|are|was|were) put onto the battlefield|enters?(?: the battlefield)?) this way")
def c_arrived(m, c):
    q = m["q"] or m["p"]
    if q == "another" or quantity(q)[0] != ">=":
        fail("condition", m[0])
    return compare(arrived(m["what"] or m["that"], c), *quantity(q))


@conditions.rule(r"you (?:(don't|didn't) )?put " + QUANTITY + r"(?P<what>.*?cards?) into your hand this way")
def c_in_hand(m, c):
    """The picked cards, if it was these that went to the hand."""
    if m["q"] == "another":
        fail("condition", m[0])
    pick = hand = False
    for e in c.acts:
        for d in fx.walk(e):
            pick, hand = pick or "pick" in d or "search" in str(d.get("pick")), hand or d.get("return_to_hand") in ("last", "picked")
    # Without a choice "picked" would still be everything that was looked at.
    if not pick or not hand or any("pick" in json.dumps(d["may"]["do"]) and "search" not in json.dumps(d) for e in c.acts for d in fx.walk(e) if "may" in d):
        fail("condition", m[0])
    f = exact_noun(m["what"], "graveyard", c=c)
    r = compare({"count_sel": "picked" if f == "any" else {"among": {"those": "picked", "what": f}}}, *quantity(m["q"]))
    return none(r) if m[1] else r


NOT = re.compile(r"if you (?:don't|didn't) (put (?:it|that card|the card|the revealed card) (?:onto the battlefield|into your hand)|cast (?:it|that card|the spell))(?: this way)?, (.+)", re.I)


@fx.SENTENCES.append
def left(t, c, p, before):
    """ "If you don't put the card onto the battlefield, put it into your hand": it is still where it was."""
    m = NOT.fullmatch(t)
    if not m or not before:
        return None
    key = "cast" if m[1].lower().startswith("cast") else LAND if "battlefield" in m[1] else "return_to_hand"
    found = [d[key] for e in before for d in fx.walk(e) if key in d]
    if len(found) != 1:
        fail("condition", t)
    s = found[0] if key == "return_to_hand" else found[0]["what"]
    if isinstance(s, dict) and "target" in s:
        zone = c.targets[s["target"]]["what"].get("card", {}).get("zone") or fail("condition", t)
    elif s in ("last", "picked") and c.pool and "each_" not in str(c.pool["who"]):
        s, zone = "picked", c.pool["zone"]
        if zone not in ("library", "graveyard"):
            fail("condition", t)
    else:
        fail("condition", t)
    c.it, c.moved, c.last = s, None, "chosen"
    out = fx.sentence(m[2], c, p, [])
    c.it = c.moved = c.last = None
    return [{"if": {"is": {"matches": [s, {"in_zone": zone}]}, "then": out}}]


ENTERS = re.compile(r"if an? (.+?) enters this way, it enters (tapped|with (?:an additional|(" + N + r") additional) " + KIND + r" counters? on it)", re.I)


@fx.SENTENCES.append
def enters_as(t, c, p, before):
    """ "If a creature enters this way, it enters with an additional +1/+1 counter on it." """
    m = ENTERS.fullmatch(t)
    if not m or not before:
        return None
    e = before[-1].get(LAND) if isinstance(before[-1], dict) else None
    if not e or not isinstance(e["what"], dict) or "target" not in e["what"] or c.targets[e["what"]["target"]].get("max", 1) != 1:
        fail("enters", t)
    # What it is on the battlefield counts, not what the card in the graveyard was.
    how = {"tapped": True} if m[2].lower() == "tapped" else {"counters": [[counter_kind(m[4], t), number(m[3] or "one")]]}
    e.setdefault("gives", []).append({"enters_with": {**how, "if": {"matches": ["this", exact_noun(m[1].lower(), c=c)]}}})
    c.it, c.moved = "last", None
    return []


WITH = re.compile(r"(?:if (?P<cond>.+?), )?(?:it|that creature|that permanent|that card|each of them|they) enters? with (?P<n>an|" + N + r"|x) additional (?P<k>\S+) counters? on (?:it|them)"
                  r"(?: if it's an? (?P<type>[a-z]+))?(?: and an additional (?P<k2>\S+) counter on it if it's an? (?P<type2>[a-z]+))?", re.I)


@lambda f: fx.SENTENCES.insert(0, f)
def enters_with(t, c, p, before):
    """ "Return it to the battlefield. It enters with an additional +1/+1 counter on it if it's a creature." """
    m = WITH.fullmatch(t)
    if not m or not before or not isinstance(before[-1], dict) or "this way" in (m["cond"] or ""):
        return None
    e = before[-1].get(LAND) or (before[-1].get("later", {}).get("do") or [{}])[-1].get(LAND)
    if not e:
        return None
    n = 1 if m["n"].lower() == "an" else value(m["n"], c)
    cond, kind = m["cond"], m["type"]
    if cond == "it enters as a creature":
        cond, kind = None, "creature"
    more = [(m["k"], kind)] + ([(m["k2"], m["type2"])] if m["k2"] else [])
    for k, kind in more:
        one = [counter_kind(k, t), n]
        if kind:
            e.setdefault("gives", []).append({"enters_with": {"counters": [one], "if": {"matches": ["this", exact_noun(kind, c=c)]}}})
            continue
        if cond:
            one[1] = {"if": {"is": conditions.condition(cond, c), "then": n, "else": 0}}
        e.setdefault("counters", []).append(one)
    return []


@conditions.rule(r"you (don't draw|draw|drew|didn't draw) (?:a card|one or more cards) this way")
def c_drew(m, c):
    if not any(k == "draw" for e in c.acts for k, _ in inner(e)):
        fail("condition", m[0])
    r = at_least({"done_to": "affected"}, 1)
    return none(r) if "n't" in m[1] else r


@conditions.rule(r"an? (?:player|opponent) (?:is|was) dealt damage this way")
def c_player_hit(m, c):
    if not any(k == "damage" for e in c.acts for k, _ in inner(e)):
        fail("condition", m[0])
    c.they = {"except": ["damaged", {"each": "any"}]}
    return at_least({"count_sel": c.they}, 1)


@fx.FINISH.append
def came_back(effects):
    """ "Return ~ to the battlefield. It loses all abilities": that is what came
    back and not what died before."""
    out, back = [], False
    for e in effects:
        name, v = next(iter(e.items())) if isinstance(e, dict) else (e, None)
        key = {"modify": "what", "put_counters": "on"}.get(name)
        if back and key and v[key] == "this":
            e = {name: {**v, key: "last"}}
        back = name == "put_onto_battlefield" and v.get("what") == "this" or back and bool(key)
        out.append(e)
    return out
