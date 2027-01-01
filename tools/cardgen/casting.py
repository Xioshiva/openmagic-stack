"""Cards that may be played from unusual places, now or for a while."""
import re

import effects as fx
import picking
from chosen import while_
from conditions import condition
from phrases import counter_kind, fail, known, objects, player
from players import in_exile
from words import NUM, exact_noun

TIME = r"(?:until you exile another card with ~|until end of turn|this turn|until the end of your next turn|until your next turn|until your next end step|for as long as [^,]+?)"
CARDS = r"(?:lands and cast )?spells from among (?:those cards|them)|(?:one|up to two|up to three) of (?:those cards|them)|a spell from among (?:those cards|them)|~|it|them|that card|those cards|the exiled cards?|(?:the )?cards exiled this way|those exiled cards|the milled card|the discarded card"
PAY = (r"(?:(?:you|they|that player) may spend mana as though it were mana of any (color|type)|(mana of any type) can be spent) "
       r"to (?:cast|play) (?:it|them|that spell|those spells|that card)")
MAY = re.compile(r"(?:(" + TIME + r"), )?(you|its owner|that player|they|its controller) may (play|cast) (" + CARDS + r")(?: from exile| from your graveyard)?"
                 r"(?: (" + TIME + r"))?( without paying (?:its|their) mana costs?)?(?: (" + TIME + r"))?(?:,? and " + PAY + r")?(?: (" + TIME + r"))?",
                 re.I)
REMAINS = re.compile(r"for as long as (?:it|they|that card|those cards) remains? exiled", re.I)


def long(t, c):
    low = t.lower()
    if low in ("until end of turn", "this turn"):
        return None
    if low == "until the end of your next turn":
        return "end_of_your_next_turn"
    if low == "until your next turn":
        return "your_next_turn"
    if low.startswith("until you exile another"):
        return "until_another"
    if low == "until your next end step":
        return "your_next_end_step"
    if REMAINS.fullmatch(low):
        return "forever"
    return while_(low[len("for as long as "):], c)


def exiled(t, c):
    """The cards that were just exiled, milled, discarded ..."""
    low = t.lower()
    if c.it is None and c.last == "moved" and c.pool and c.pool.get("exiled") and c.pool["rest"] is None:
        return "picked"  # "Exile one of them, then put the rest into your graveyard. You may play that card ..."
    if "exiled" in low and (c.last != "moved" or c.it == "that"):
        fail("unclear", t)
    s = known("it" if low.endswith("way") or low == "those exiled cards" or low.startswith("the exiled") else low, c)
    if c.moved is not None and s == c.moved:
        s = "last"
    return s


@fx.rule(r"if any of those cards remain exiled, (put them (?:on|into) .+)")
def r_remaining(m, c, p):
    """Cards that were played are other objects by then."""
    return fx.body(m[1], c, p)


def allowed(t, c, p, before):
    """ "You may play that card this turn." None if it is something else."""
    m = MAY.fullmatch(re.sub(r"^then,? ", "", t, flags=re.I))
    if not m:
        return None
    these, most = m[4], None
    few = re.fullmatch(r"(?:(one)|up to (two|three)|(a) spell from among)(?: of)? (them|those cards)", these, re.I)
    if few and not (m[1] or m[5] or m[7] or m[10]):
        return None  # Now, see below.
    if few:
        these, most = few[4], 1 if few[1] or few[3] else NUM[few[2].lower()]
    if these.lower() == "the exiled card" and (c.last not in ("moved", "exiled") or m[6] and not (m[1] or m[5] or m[7] or m[10])):
        return None  # See `kept_card`.
    who = "you" if m[2].lower() == "you" else player(m[2], c)
    if "from your graveyard" in t.lower():
        if these != "~" and not (these.lower() == "it" and c.buried):
            fail("unclear", t)
        what = "this"
    else:
        what = exiled(re.sub(r"^(?:lands and cast )?spells from among ", "", these, flags=re.I), c)
    times = [x for x in (m[1], m[5], m[7], m[10]) if x]
    if len(times) > 1:
        fail("may play", t)
    mana = m[8] or m[9] and "type"
    cast = m[3].lower() == "cast"
    if " and cast " in these.lower() and (cast or not times):
        fail("may play", t)
    if not times and "from among" in these.lower():
        return None  # Now, see below.
    if not times:
        if fx.is_group(who) or not cast:
            fail("may play", t)
        c.moved, c.it, c.last = None, None, "cast"
        e = {"what": what} if m[6] else {"what": what, "free": False}
        if mana:
            e["any_mana"] = mana.lower()
        return [{"cast": e if who == "you" else {"who": who, **e}}]
    e = {"what": what}
    if most:
        e["count"] = most
    if who != "you":
        e["who"] = who
    until = long(times[0], c)
    if until:
        e["until"] = until
    if m[6]:
        e["free"] = True
    if cast:
        e["only_cast"] = True
    if mana:
        e["any_mana"] = mana.lower()
    return [{"may_play": e}]


fx.SENTENCES.append(allowed)


# ---- Now, while the effect goes on ----

HOW_MANY = r"(?:(?P<one>an?|one of)|up to (?P<most>two|three|four|five)|(?P<any>any number of))"
HERE = (r"(?P<where>your hand|your graveyard|among (?:them|those(?: exiled| nonland)? cards|the (?:exiled|revealed|milled) cards|(?:the )?(?:nonland )?cards (?:exiled|revealed|milled) this way|"
        r"(?:the )?cards (?:you own )?exiled with ~|cards you own in exile with [a-z ]+ counters on them))")
QUALITY = r"(?P<%s> (?:with|that shares?) .+?)?"
MANA = r"(?P<mana>,? and mana of any (?P<kind>type|color) can be spent to cast (?:that spell|it))?"
NOW = re.compile(r"(?:then,? )?you may cast (?:" + HOW_MANY + r" )?(?P<what>(?:[a-z, /-]+ )?spells?)" + QUALITY % "q1" + " from " + HERE + QUALITY % "q2" +
                 r"(?P<free> without paying (?:its|their) mana costs?)?" + MANA, re.I)
TARGET = re.compile(r"(?:then,? )?you may (?P<how>cast|play) (?P<what>(?:up to one )?target [^.]*?\bcards?\b(?: (?:with|from|in) [^.]+?)?)(?P<free> without paying (?:its|their) mana costs?)?" + MANA, re.I)
KEPT = re.compile(r"you may (?P<how>play|cast) the exiled card(?P<free> without paying its mana cost)?" + MANA + r"(?: if (?P<if>.+))?", re.I)


def is_free(m, e):
    if not m["free"]:
        e["free"] = False
    if m["mana"]:
        e["any_mana"] = m["kind"].lower()
    return e


def cast(c, e):
    c.moved, c.it, c.last = None, None, "cast"
    return [{"cast": e}]


@fx.SENTENCES.append
def from_there(t, c, p, before):
    """ "You may cast a spell from your hand without paying its mana cost." """
    m = NOW.fullmatch(t)
    if not m or not (m["one"] or m["what"].lower().endswith("spells")):
        return None
    where = m["where"].lower()
    if where in ("your hand", "your graveyard"):
        what = {"cards_in": {"zone": where.split()[1], "who": "you"}}
    elif where.endswith("exiled with ~"):
        what = in_exile("cards", c)["cards_in"]
        if "you own" in where:
            what["who"] = "you"
        what = {"cards_in": what}
    elif "own in exile" in where:
        kind = counter_kind(re.search(r"with (?:an? )?(.+) counters", where)[1], t)
        what = {"cards_in": {"zone": "exile", "who": "you", "filter": {"has_counter": kind}}}
    elif picking.live(c):
        what = "last"
        c.pool = {**c.pool, "rest": True}
    else:
        what = exiled("them", c)
        if what == "this":
            fail("unclear", t)
    f = exact_noun((m["what"] + (m["q1"] or "") + (m["q2"] or "")).lower(), "stack", c=c)
    e = {"what": what}
    if f != "any":
        e["spell"] = f
    if what == "last" and c.pool:
        e["rest"] = True
    if m["one"]:
        e["count"] = 1
    if m["most"]:
        e["count"] = NUM[m["most"].lower()]
    return cast(c, is_free(m, e))


LATER = re.compile(r"you may cast (?P<what>(?:[a-z, ]+ )?spells" + QUALITY % "q1" + ") from among them this turn(?P<free> without paying their mana costs)?", re.I)


@fx.SENTENCES.append
def from_there_later(t, c, p, before):
    """ "You may cast red spells from among them this turn." """
    m = LATER.fullmatch(t)
    if not m:
        return None
    e = {"what": exiled("them", c), "only_cast": True}
    if e["what"] != "last":
        fail("unclear", t)
    f = exact_noun(m["what"].lower(), "stack", c=c)
    if f != "any":
        e["spell"] = f
    if m["free"]:
        e["free"] = True
    return [{"may_play": e}]


THIS_TURN = re.compile(r"(?:then,? )?you may cast (?P<what>target [^.]*?\bcard(?: with [^.]+?)? (?:from|in) (?:your|a|that player's|an opponent's) graveyard) this turn", re.I)


@fx.SENTENCES.append
def target_for_later(t, c, p, before):
    """ "You may cast target instant card from your graveyard this turn." """
    m = THIS_TURN.fullmatch(t)
    if not m:
        return None
    e = {"what": objects(m["what"].lower(), c), "only_cast": True}
    c.moved, c.it, c.last = None, None, "may_play"
    return [{"may_play": e}]


@fx.SENTENCES.append
def target_card(t, c, p, before):
    """ "You may cast target instant card from your graveyard." """
    m = TARGET.fullmatch(t)
    if not m or m["how"].lower() == "play" and not m["free"]:
        return None
    e = is_free(m, {"what": objects(m["what"].lower(), c)})
    if m["how"].lower() == "play":
        e["play"] = True
    return cast(c, e)


@fx.SENTENCES.append
def kept_card(t, c, p, before):
    """ "You may play the exiled card without paying its mana cost": what a
    permanent exiled earlier."""
    m = KEPT.fullmatch(t)
    if not m:
        return None
    e, cond = is_free(m, {"what": exiled("the exiled card", c) if c.last in ("moved", "exiled") else in_exile("cards", c)}), None
    if m["if"]:
        q = re.fullmatch(r"(?:it's an? (.*spell.*)|that (spell)'s (mana value .+))", m["if"], re.I)
        if q:
            q = re.sub(r" is (?=\d)", " ", q[1] or f"{q[2]} with {q[3]}")
            e["spell"] = exact_noun(q.lower(), "stack", c=c)
        else:
            cond = condition(m["if"], c)
    if m["how"].lower() == "play":
        e["play"] = True
    out = cast(c, e)
    return [{"if": {"is": cond, "then": out}}] if cond else out


@fx.SENTENCES.append
def dearer(t, c, p, before):
    """ "A spell cast this way costs {2} more to cast." """
    m = re.fullmatch(r"(?:a|each) spell cast this way costs (\{\d\}) more to cast", t, re.I)
    if not m:
        return None
    for home, i in fx.places(before):
        if "may_play" in home[i]:
            home[i]["may_play"]["plus"] = m[1]
            return []
    fail("cast this way", t)
