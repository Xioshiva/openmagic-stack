"""Cards from outside the game (rule 400.11): "you may reveal a sorcery card you
own from outside the game and put it into your hand"."""
import re

import effects as fx
from phrases import N, exact_noun, fail
from words import number

OWN = r"(?:an? )?(?P<what>(?:[^\",]+ )?cards?) you own(?P<named> named .+?)?(?P<zones> (?:from )?outside the game| from outside the game or choose a face-up (?P<exiled>.+? card) you own in exile)"
HAND = r"(?P<hand> and put it into your hand)?"


def there(m, c):
    """The cards to choose from."""
    f = exact_noun(m["what"].lower() + (m["named"] or ""), "outside", c=c)
    cards = {"cards_in": {"zone": "outside", "who": "you", "filter": f}}
    if not m["exiled"]:
        return cards
    mine = {"all": [exact_noun(m["exiled"].lower(), "exile", c=c), {"owner": "you"}, {"not": "face_down"}]}
    return {"together": [cards, {"cards_in": {"zone": "exile", "who": "each_player", "filter": mine}}]}


def pick(source, **more):
    return {"pick": {"from": source, **more}}


@fx.SENTENCES.append
def from_outside(t, c, p, before):
    t = t.strip().rstrip(".")
    if before and '"outside"' in str(before[-1]).replace("'", '"') and "pick" in before[-1] and re.fullmatch(r"put that card into your hand", t, re.I):
        return done(c, [{"return_to_hand": "last"}])
    if "outside the game" not in t.lower():
        return None
    m = re.fullmatch(r"you may reveal " + OWN + HAND, t, re.I)
    if m:
        out = [pick(there(m, c), up_to=True, reveal=True)]
        if m["hand"]:
            return done(c, out + [{"return_to_hand": "last"}])
        c.moved, c.it, c.last, c.pool = None, "last", "chosen", None  # "Put that card into your hand."
        return out
    m = re.fullmatch(r"(you may )?put " + OWN + r" (into your hand|on top of your library)", t, re.I)
    if m and not m["exiled"]:
        to = {"return_to_hand": "last"} if "hand" in t.lower() else {"put_on_library": {"what": "last"}}
        return done(c, [pick(there(m, c), **({"up_to": True} if m[1] else {})), to])
    m = re.fullmatch(r"shuffle (up to )?(" + N + r") cards you own from outside the game into your library", t, re.I)
    if m:
        cards = {"cards_in": {"zone": "outside", "who": "you", "filter": "any"}}
        return done(c, [pick(cards, count=number(m[2].lower()), **({"up_to": True} if m[1] else {})), {"shuffle_into_library": "last"}])
    return None


def done(c, out):
    c.moved = c.it = c.pool = None
    return out
