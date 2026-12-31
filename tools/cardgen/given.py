"""Keywords and abilities that something gives to cards in the hand and the
graveyard and to spells: "each instant card in your graveyard has flashback",
"creature spells you cast have convoke"."""
import re

import effects as fx
from phrases import MANA, fail
from statics import rule as static
from tokens import granted
from words import all_of, any_of, exact_noun

ITS = r"(?:its|that card's|the card's|that spell's)"
OWN = re.compile(r"\b(?P<k>[A-Za-z][a-z-]+)(?P<until> until end of turn)?\. (?:the|its) (?P=k) costs? is equal to " + ITS +
                 r" mana cost(?: plus (?P<plus>[^.\"]+)| reduced by (?P<less>" + MANA + r"))?(?=[.\"])", re.I)
VALUE = re.compile(r"(?<=has )([A-Za-z][a-z-]+) \{X\}, where X is " + ITS + r" mana value", re.I)


def with_costs(t):
    """Puts the cost next to its keyword: "flashback\u2014its mana cost"."""
    def one(m):
        more = f", {m['plus']}" if m["plus"] else f" reduced by {m['less']}" if m["less"] else ""
        return f"{m['k']}\u2014its mana cost{more}{m['until'] or ''}"
    return VALUE.sub("\\1\u2014generic mana equal to its mana value", OWN.sub(one, t))


def gives(body, c, p):
    """What stands after "has": keywords that work in any zone, and abilities."""
    elsewhere, c.elsewhere = c.elsewhere, True
    keep, c.it = c.it, "that"
    try:
        kws, abilities = granted(body, c, p)
    finally:
        c.elsewhere, c.it = elsewhere, keep
    return [{"add_keyword": k} for k in kws] + [{"add_ability": a} for a in abilities]


def several(t, zone, c):
    """ "artifact cards and red creature cards" """
    return any_of([exact_noun(x, zone, c=c) for x in re.split(r"(?<=cards),? and ", t.lower())])


def lord(zones, f, g, cond=None):
    e = {"in": zones, "affects": f, "gives": g}
    if cond is not None:
        e["if"] = cond
    return [{"static": e}]


HAS = r"(?:has|have|gains?) (?P<body>.+)"


@static(r"(?:each |all )?(?P<what>[^\".]*?\bcards?) in your (?P<zone>hand|graveyard)(?P<more> (?:that|with)[^\"]*?)? " + HAS)
def s_cards(m, c, p):
    f = several(m["what"] + (m["more"] or ""), m["zone"].lower(), c)
    return lord([m["zone"].lower()], all_of([f, {"owner": "you"}]), gives(m["body"], c, p))


@static(r"cards in graveyards lose all abilities")
def s_nothing_there(m, c, p):
    return [{"static": {"in": ["graveyard"], "affects": "any", "gives": ["lose_all_abilities"]}}]


AWAY = ["hand", "library", "graveyard", "exile", "stack", "command"]


@static(r"(?:each |all )?(?P<what>[^\".]*?\bcards?) you own that (?:isn't|aren't) on the battlefield " + HAS)
def s_not_there(m, c, p):
    return lord(AWAY, all_of([exact_noun(m["what"].lower(), "hand", c=c), {"owner": "you"}]), gives(m["body"], c, p))


FROM = r"(?: from (?P<from>your hand|your graveyard|exile|anywhere other than your hand))?"
PLACES = {"your hand": ["hand"], "your graveyard": ["graveyard"], "exile": ["exile"],
          "anywhere other than your hand": [z for z in AWAY if z not in ("hand", "stack")]}


def spells(m, c):
    f = [exact_noun(m["what"].lower() + (m["more"] or "").lower(), "stack", c=c)]
    if m["from"]:
        f.append({"cast_from": PLACES[m["from"].lower()]})
    return all_of(f)


CAST = r"(?P<what>[^\".]*?\bspells?) you (?:cast|control)" + FROM + r"(?P<more> (?:that|with)[^\"]*?)?"


@static(r"(?:each |all )?" + CAST + " " + HAS)
def s_spells(m, c, p):
    body = re.sub(r" as you cast (?:them|it)$", "", m["body"])
    return lord(["stack"], all_of([spells(m, c), {"controller": "you"}]), gives(body, c, p))


@static(r"the first " + CAST + r"(?: each turn| during each of (?P<mine>your) turns) " + HAS)
def s_first(m, c, p):
    f = spells(m, c)
    first = {"first_each_turn": f}
    return lord(["stack"], all_of(([] if f == "any" else [f]) + [first, {"controller": "you"}]), gives(m["body"], c, p),
                "your_turn" if m["mine"] else None)


def next_spell(what, frm, g, c):
    f = exact_noun(what.lower(), "stack", c=c)
    if frm:
        f = all_of([f, {"cast_from": PLACES[frm.lower()]}])
    return {"rules_for": {"rules": [{"spells_gain": {"what": f, "gives": g, "next": True}}], "until": "end_of_turn"}}


@fx.rule(r"the next (?P<a>[^\".]*?\bspell)(?: and the next (?P<b>[^\".]*?\bspell))? you cast" + FROM + r" this turn(?: each)? " + HAS)
def r_next(m, c, p):
    g = gives(m["body"], c, p)
    return [next_spell(x, m["from"], g, c) for x in (m["a"], m["b"]) if x]


@fx.rule(r"as you cast (?P<what>[^\".]*?\bspells)" + FROM + r" this turn, they gain (?P<body>.+)")
def r_as_you_cast(m, c, p):
    f = exact_noun(m["what"].lower(), "stack", c=c)
    if m["from"]:
        f = all_of([f, {"cast_from": PLACES[m["from"].lower()]}])
    return [{"rules_for": {"rules": [{"spells_gain": {"what": f, "gives": gives(m["body"], c, p)}}], "until": "end_of_turn"}}]


@fx.rule(r"(?:each |all )?(?P<what>[^\".]*?\bcards?) in your (?P<zone>hand|graveyard)(?P<more> (?:that|with)[^\"]*?)? gains? (?P<body>.+?) until end of turn")
def r_cards(m, c, p):
    if "target" in m["what"].lower():
        fail("given keyword", m[0])
    zone = m["zone"].lower()
    f = several(m["what"] + (m["more"] or ""), zone, c)
    there = {"zone": zone, "who": "you"}
    if f != "any":
        there["filter"] = f
    return [{"modify": {"what": {"cards_in": there}, "gives": gives(m["body"], c, p)}}]


@fx.rule(r"(?P<what>(?:up to one )?target .*?\bcard in your graveyard.*?) gains (?P<body>.+?) until end of turn")
def r_target_card(m, c, p):
    s = fx.objects(m["what"], c)
    return [{"modify": {"what": s, "gives": gives(m["body"], c, p)}}]


@fx.rule(r"(?P<what>that spell|it|target .*?\bspell(?: you control)?) gains (?P<body>.+?)(?P<until> until end of turn)?")
def r_spell(m, c, p):
    s = fx.objects(m["what"], c)
    if not (s == "that" and c.about_spell or isinstance(s, dict) and "target" in s and "spell" in str(c.targets[s["target"]]["what"])):
        fail("modification", m[0])
    e = {"what": s, "gives": gives(m["body"], c, p)}
    if not m["until"]:
        e["until"] = "forever"
    return [{"modify": e}]


def permission(t):
    """ "You may cast this card from your graveyard", as an ability that is given."""
    m = re.fullmatch(r"you may (?:cast|play) (?:~|this card) from (your graveyard|exile)\.?", t, re.I)
    return m and {"play_from": {"zone": PLACES[m[1].lower()][0], "what": "this"}}
