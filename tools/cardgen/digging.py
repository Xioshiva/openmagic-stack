"""Cards that have to be found first: "reveal cards until you reveal a land
card", searches in several zones, and cards that are put back from exile."""
import re

import effects as fx
import words
from effects import PL
from phrases import N, begin, fail, number, objects, player, value
from picking import pick, whose
from words import exact_noun


@fx.rule(r"(?:" + PL + r" )?(reveal|exile)s? cards from the top of (?:your|their) library until (?:you|they|that player|he or she) \2s? (" + N + r"|x|that many) (.*?\bcards?.*)")
def d_until(m, c, p):
    who = player(m[1] or "you", c)
    if m[3].lower() == "that many" and c.last == "moved" and not c.amount:
        # "Exile all creatures you control, then reveal cards until you reveal that many creature cards."
        n = {"count_sel": "last"}
    else:
        n = value(m[3], c)
    # "An artifact or creature card", "a Doctor card or a Vehicle card"
    parts = re.split(r",? or an? |, an? ", m[4].lower())
    e = {"until": words.any_of([exact_noun(x, "graveyard", c=c) for x in parts])}
    if who != "you":
        e = {"who": who, **e}
    if n != 1:
        e["count"] = n
    away = m[2].lower() == "exile"
    if away:
        e["exile"] = True
    begin(c, who, "exile" if away else "library", "moved" if away else "found")
    if who != "you":
        c.they = who
    c.pool = {**c.pool, "rest": True, "dug": n}
    return [{"dig_until": e}]


@fx.rule(r"(?:" + PL + r" )?(?:exiles?|puts?) cards from the top of (?:your|their) library until (?:you|they|that player)(?: have| has)? exiled? cards with total mana value "
         r"(" + N + r"|x) or greater(?: this way)?")
def d_until_total(m, c, p):
    who = player(m[1] or "you", c)
    e = {"until": "any", "count": value(m[2], c), "by_mana_value": True, "exile": True}
    begin(c, who, "exile", "moved")
    if who != "you":
        e, c.they = {"who": who, **e}, who
    return [{"dig_until": e}]


@fx.rule(r"search " + r"(your|its owner's|its controller's|[a-z]+ (?:player|opponent)'s) graveyard, hand,? and library for (?:(up to )?(" + N + r")|(any number of|all)) "
         r"(cards?.+?),? and exile (?:them|it|those cards|that card)")
def d_everywhere(m, c, p):
    who, first = whose(m[1], c)
    zones = [{"cards_in": {"zone": z, "who": who}} for z in ("graveyard", "hand", "library")]
    f = exact_noun(m[5].lower(), "graveyard", c=c)
    n = number(m[3]) if m[3] else 1
    c.they = who if who != "you" else c.they
    c.moved, c.it, c.last = None, "last", "moved"
    # Nobody has to find a card in a hidden zone.
    return first + [pick({"together": zones}, f, count=n, up_to=bool(m[3]), any_number=bool(m[4])), {"exile": "last"}]


@fx.rule(r"put (" + N + r") cards? (?:an opponent owns|your opponents own) from exile into (?:that player's|their owners'|its owner's) graveyards?")
def d_process(m, c, p):
    c.moved, c.it, c.last = None, "last", "moved"
    c.picks.append(pick({"cards_in": {"zone": "exile", "who": "each_opponent"}}, count=number(m[1])))
    return [{"put_into_graveyard": "picked"}]


@fx.rule(r"(?:(target .+?|that creature|that permanent)'s owner|the owner of (target .+?|that .+?)|its owner) puts it on their choice of the top or bottom of their library")
def d_top_or_bottom(m, c, p):
    s = objects(m[1] or m[2] or "it", c)
    if isinstance(s, dict) and "target" in s and (c.targets[s["target"]].get("max", 1) != 1 or "spell" in str(c.targets[s["target"]]["what"])):
        fail("top or bottom", m[0])
    c.moved, c.it = None, None
    return either_end(s, {"owner_of": s})


@fx.rule(r"put (it|that card|that creature|~|target .+?) on your choice of the top or bottom of its owner's library")
def d_your_choice(m, c, p):
    s = objects(m[1], c)
    c.moved, c.it = None, None
    return either_end(s, "you")


def either_end(s, who):
    e = {"do": [{"put_on_library": {"what": s}}], "otherwise": [{"put_on_library": {"what": s, "bottom": True}}]}
    if who != "you":
        e = {"who": who, **e}
    return [{"may": e}]


# ---- "Each player chooses two lands they control, then sacrifices the rest." ----

@fx.SENTENCES.append
def keep_some(t, c, p, before):
    m = re.fullmatch(r"(each player|each opponent|that player|target opponent) chooses (.+?),? (?:then|and) sacrifices (?:the rest|all other (.+?) they control)", t, re.I)
    if not m:
        return None
    who = player(m[1], c)
    c.they = "that_player"
    low = m[2].lower()
    q = re.fullmatch(r"(.+) from among the (.+ they control)", low)
    if q:
        parts = re.split(r", and |, | and ", q[1])
        there = exact_noun(q[2], c=c)
    else:
        w = re.fullmatch(r"(?:(?:up to )?(?:" + N + r")|any number of) (.+? they control)( with total .+)?", low) or fail("the rest", t)
        parts, there = [low], exact_noun(w[1], c=c)
    if m[3] and (q or exact_noun(m[3].lower() + " they control", c=c) != there):
        fail("the rest", t)
    out = []
    for x in parts:
        w = re.fullmatch(r"(?:(up to )?(" + N + r")|(any number of)) (.+?)(?: with total (power|toughness|mana value) (\d+) or less)?", x) or fail("the rest", t)
        f = "any" if not q else exact_noun(w[4], c=c)
        limit = {"total": {"of": w[5].replace(" ", "_"), "at_most": number(w[6])}} if w[5] else None
        if limit and not w[3]:
            fail("the rest", t)
        source = {"each": there} if not out else {"except": [{"each": there}, "picked"]}
        out.append(pick(source, f, count=value(w[2], c) if w[2] else 1, up_to=bool(w[1]), any_number=bool(w[3]), limit=limit, more=bool(out), who=who))
    whole = {"cards_in": {"zone": "battlefield", "who": who, "filter": plain(there)}}
    return out + [{"controller_sacrifices": {"except": [whole, "picked"]}}]


def plain(f):
    """Without "they control"."""
    mine = {"controlled_by": "that_player"}
    if f == mine:
        return "any"
    rest = [x for x in f.get("all", []) if x != mine]
    if len(rest) != len(f.get("all", [])) - 1:
        fail("the rest", str(f))
    return words.all_of(rest)
