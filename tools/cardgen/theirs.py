"""Players about whom something is said: "each opponent who controls an
artifact", "for each opponent who lost life this turn". And amounts that are
different for each of them: "each player loses life equal to the number of
cards in their hand", "half their life, rounded up"."""
import contextlib
import json
import re

import conditions
import phrases
from phrases import N, fail
from words import Unsupported, all_of, exact_noun

PEOPLE = {"opponent": "each_opponent", "player": "each_player", "other player": "each_opponent", "of your opponents": "each_opponent"}
MANY = {"players": "player", "opponents": "opponent", "your opponents": "opponent", "of your opponents": "opponent"}
WHO = re.compile(r"(?:each )?(opponent|player|other player|opponents|players|your opponents|of your opponents) (?:who|that) (.+)")


def is_group(who):
    return who in ("each_player", "each_opponent") or isinstance(who, dict) and "players_who" in who or who in ("agreed", "affected")


@contextlib.contextmanager
def own(c, who):
    """In an amount for several players, "their" is about each of them."""
    if not is_group(who):
        yield
        return
    was, c.they = c.they, "whom"
    try:
        yield
    finally:
        c.they = was


PEOPLE_RULES = []


def people(t, c):
    """The players that these words are about, or None."""
    t = re.sub(r"^((?:each )?(?:other )?(?:players?|opponents?)) with ", r"\1 who has ", t.strip().lower())
    for f in PEOPLE_RULES:
        s = f(t, c)
        if s:
            return s
    if t in PEOPLE:
        return PEOPLE[t]
    m = WHO.fullmatch(t)
    if not m:
        return None
    group, rest = PEOPLE[MANY.get(m[1], m[1])], m[2]
    q = re.fullmatch(r"(does|did|doesn't|didn't|does not|did not|can't|cannot|couldn't)(?: do so)?", rest)
    if q:
        return who_did(group, q[1], c)
    from thisway import affected
    s = affected(f"{'opponents' if group == 'each_opponent' else 'players'} who {rest}", c) if rest.endswith("this way") else None
    if s is not None:
        return s
    e = latest(c)
    if e and re.fullmatch(r"(?:drew a card|drew cards) this way", rest) and offered(e, group) and "draw" in e["may"]["do"][0]:
        if e["may"]["who"] != group:
            fail("player", "who " + rest)
        return "affected"  # Not who dredged instead.
    with own(c, group):
        return {"players_who": [group, conditions.condition("that player " + rest, c)]}


def latest(c):
    return c.acts[-1] if c.acts and isinstance(c.acts[-1], dict) else {}


def offered(e, group):
    """Whether this is an offer to all of them, without words about what follows."""
    name = next(iter(e), None)
    if name not in ("may", "pay") or e[name].get("then") or e[name].get("otherwise"):
        return False
    return e[name].get("who") == group or (e[name].get("who"), group) == ("each_player", "each_opponent")


def chose(c, group):
    """Whether each of them chose a card or nothing, and what happened to it was all."""
    if len(c.acts) < 2 or not isinstance(c.acts[-2], dict) or "pick" not in c.acts[-2] or '"picked"' not in json.dumps(latest(c)):
        return False
    e = c.acts[-2]["pick"]
    return e.get("up_to") and "cards_in" in e["from"] and e.get("who") in (group, "each_player")


def who_did(group, how, c):
    """ "Each opponent who does", after "each opponent may ..." """
    e = latest(c)
    name = next(iter(e), None)
    if how in ("can't", "cannot", "couldn't"):
        if name not in ("discard", "sacrifice") or e[name].get("count", 1) != 1 or e[name].get("who") not in (group, "each_player"):
            fail("player", "who " + how)
        did = {"owner_of" if name == "discard" else "controller_of": "moved"}
    elif chose(c, group):
        did = {"owner_of": "picked"}
    elif offered(e, group):
        did = "agreed"
        if e[name]["who"] != group and "n't" not in how and "not" not in how:
            fail("player", "who " + how)
    else:
        fail("player", "who " + how)
    return {"except": [group, did]} if "n't" in how or "not" in how else did


@phrases.NUMBERS.append
def how_many(t, c):
    """ "opponents who control more lands than you" """
    m = WHO.fullmatch(t)
    if not m or t.startswith("each"):
        return None
    s = people(t, c)
    return s and {"count_sel": s}


# ---- What is said about one of them ----

when = conditions.rule
THAT = r"(?:that player|they)"


def done_to(t, c, total=False):
    e = {"what": t, "who": c.they or fail("player", str(t))}
    return {"happened_to": {**e, "total": True} if total else e}


@when(THAT + r" (?:has |have )?(lost|gained) (?:(" + N + r") or more )?life this turn")
def c_life(m, c):
    word = {"lost": "loses_life", "gained": "gains_life"}[m[1]]
    return conditions.at_least(done_to({word: "any"}, c, total=bool(m[2])), phrases.number(m[2]) if m[2] else 1)


@when(THAT + r" (?:has |have )?(?P<verb>drew|drawn|discarded|sacrificed|cast) " + conditions.QUANTITY + r"(?P<what>.+?) this turn")
def c_did_this_turn(m, c):
    verb, what = m["verb"], m["what"]
    if verb == "cast":
        f = exact_noun(what, "stack", c=c)
        e = {"casts_spell": {"who": "any", **({"what": f} if f != "any" else {})}}
    elif verb == "sacrificed":
        e = {"sacrifices": {"who": "any", "what": exact_noun(what, c=c)}}
    elif what in ("card", "cards"):
        e = {"discards" if verb == "discarded" else "draws": "any"}
    else:
        fail("condition", m[0])
    if m["q"] == "another":
        fail("condition", m[0])
    return conditions.compare(done_to(e, c), *conditions.quantity(m["q"]))


@when(THAT + r" had " + conditions.QUANTITY + r"(?P<what>.+?) enter the battlefield under their control this turn")
def c_entered(m, c):
    if m["q"] == "another":
        fail("condition", m[0])
    return conditions.compare(done_to({"enters": exact_noun(m["what"], c=c)}, c), *conditions.quantity(m["q"]))


@when(THAT + r" (?:was|were) dealt (combat )?damage (?:by (?P<by>.+) )?this turn")
def c_hit(m, c):
    by = "this" if m["by"] == "~" else exact_noun(re.sub(r"^(?:an?|one or more) ", "", m["by"]), c=c) if m["by"] else "any"
    e = {"source": by, "to": "player"}
    if m[1]:
        e["combat_only"] = True
    return conditions.at_least(done_to({"deals_damage": e}, c), 1)


@when(THAT + r" controlled " + conditions.QUANTITY + r"(?P<what>.+?) (?P<verb>destroyed|sacrificed|exiled|returned) this way")
def c_controlled(m, c):
    from thisway import those
    if m["q"] == "another":
        fail("condition", m[0])
    s = those(f"{m['what']} they controlled that were {m['verb']} this way", c) or fail("condition", m[0])
    return conditions.compare({"count_sel": s}, *conditions.quantity(m["q"]))


@when(THAT + r" controls? (?:the (most|fewest)|the greatest number of) (.+)")
def c_most(m, c):
    if c.they == "that_player":
        fail("player", m[0])
    f = exact_noun(m[2], c=c)
    a, b = conditions.has("that_player", f), conditions.has(c.they or fail("player", m[0]), f)
    if m[1] == "fewest":
        a, b = b, a
    return conditions.none({"any_player": ["each_player", conditions.at_least(a, conditions.plus(b, 1))]})


@when(THAT + r" (?:has|have) the (most|highest|lowest) life(?: total)?(?P<among> among (?:all )?players)?")
def c_most_life(m, c):
    if c.they == "that_player":
        fail("player", m[0])
    a, b = {"life_of": "that_player"}, {"life_of": c.they or fail("player", m[0])}
    if m[1] == "lowest":
        a, b = b, a
    return conditions.none({"any_player": ["each_player", conditions.at_least(a, conditions.plus(b, 1))]})


# ---- Half ----

HALF = re.compile(r"half (.+?)(?:, rounded (up|down))?")


def half(v, how, c):
    how = how or c.rounding or fail("rounding", str(v))
    return {"half": {"of": v, **({"rounded_up": True} if how == "up" else {})}}


@phrases.NUMBERS.append
def n_half(t, c):
    m = HALF.fullmatch(t)
    if not m:
        return None
    q = re.fullmatch(r"(your|their|that player's) (life|life total|library)|the cards in (your|their|that player's) (hand)", m[1])
    if q:
        who = "you" if (q[1] or q[3]) == "your" else c.they or fail("player", t)
        what = q[2] or q[4]
        v = {"cards_in": {"zone": "library", "who": who}} if what == "library" else {"hand_size_of": who} if what == "hand" else {"life_of": who}
        return half({"count_sel": v} if what == "library" else v, m[2], c)
    return half(phrases.value(m[1], c), m[2], c)
