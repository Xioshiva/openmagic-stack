"""Cards that may be played from unusual places, now or for a while."""
import re

import effects as fx
from chosen import while_
from phrases import fail, known, player

TIME = r"(?:until end of turn|this turn|until the end of your next turn|until your next turn|for as long as [^,]+?)"
CARDS = r"it|them|that card|those cards|the exiled cards?|(?:the )?cards exiled this way|those exiled cards|the milled card|the discarded card"
PAY = (r"(?:(?:you|they|that player) may spend mana as though it were mana of any (color|type)|(mana of any type) can be spent) "
       r"to (?:cast|play) (?:it|them|that spell|those spells|that card)")
MAY = re.compile(r"(?:(" + TIME + r"), )?(you|its owner|that player|they|its controller) may (play|cast) (" + CARDS + r")(?: from exile)?"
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
