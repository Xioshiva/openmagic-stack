"""Cards that may be played from unusual places, now or for a while."""
import re

import effects as fx
import picking
from chosen import while_
from phrases import fail, known, objects, player
from players import in_exile
from words import NUM, exact_noun

TIME = r"(?:until end of turn|this turn|until the end of your next turn|until your next turn|for as long as [^,]+?)"
CARDS = r"~|it|them|that card|those cards|the exiled cards?|(?:the )?cards exiled this way|those exiled cards|the milled card|the discarded card"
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
    if REMAINS.fullmatch(low):
        return "forever"
    return while_(low[len("for as long as "):], c)


def exiled(t, c):
    """The cards that were just exiled, milled, discarded ..."""
    low = t.lower()
    if "exiled" in low and (c.last != "moved" or c.it == "that"):
        fail("unclear", t)
    s = known("it" if low.endswith("way") or low == "those exiled cards" or low.startswith("the exiled") else low, c)
    if c.moved is not None and s == c.moved:
        s = "last"
    return s


@fx.SENTENCES.append
def allowed(t, c, p, before):
    """ "You may play that card this turn." None if it is something else."""
    m = MAY.fullmatch(re.sub(r"^then,? ", "", t, flags=re.I))
    if not m:
        return None
    who = "you" if m[2].lower() == "you" else player(m[2], c)
    if "from your graveyard" in t.lower():
        if m[4] != "~" and not (m[4].lower() == "it" and c.buried):
            fail("unclear", t)
        what = "this"
    else:
        what = exiled(m[4], c)
    times = [x for x in (m[1], m[5], m[7], m[10]) if x]
    if len(times) > 1:
        fail("may play", t)
    mana = m[8] or m[9] and "type"
    cast = m[3].lower() == "cast"
    if not times:
        if who != "you" or not cast or mana:
            fail("may play", t)
        c.moved, c.it, c.last = None, None, "cast"
        return [{"cast": {"what": what} if m[6] else {"what": what, "free": False}}]
    e = {"what": what}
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


# ---- Now, while the effect goes on ----

HOW_MANY = r"(?:(?P<one>an?|one of)|up to (?P<most>two|three|four|five)|(?P<any>any number of))"
HERE = (r"(?P<where>your hand|your graveyard|among (?:them|those(?: exiled)? cards|the (?:exiled|revealed|milled) cards|(?:the )?cards (?:exiled|revealed|milled) this way|"
        r"(?:the )?cards (?:you own )?exiled with ~))")
QUALITY = r"(?P<%s> (?:with|that shares?) .+?)?"
NOW = re.compile(r"(?:then,? )?you may cast (?:" + HOW_MANY + r" )?(?P<what>(?:[a-z, /-]+ )?spells?)" + QUALITY % "q1" + " from " + HERE + QUALITY % "q2" +
                 r"(?P<free> without paying (?:its|their) mana costs?)?", re.I)
TARGET = re.compile(r"(?:then,? )?you may (?P<how>cast|play) (?P<what>(?:up to one )?target [^.]*?\bcards?\b(?: (?:with|from|in) [^.]+?)?)(?P<free> without paying (?:its|their) mana costs?)?", re.I)
KEPT = re.compile(r"you may (?P<how>play|cast) the exiled card(?P<free> without paying its mana cost)?(?: if (?P<if>.+))?", re.I)


def is_free(m, e):
    if not m["free"]:
        e["free"] = False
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
    if not m or before or c.moved is not None or m["if"]:
        return None
    e = is_free(m, {"what": in_exile("cards", c)})
    if m["how"].lower() == "play":
        e["play"] = True
    return cast(c, e)
