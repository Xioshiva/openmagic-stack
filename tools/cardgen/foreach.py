"""Sentences with "for each ..." in front: "for each creature exiled this way,
its controller creates a token", "for each opponent, exile up to one target
creature that player controls"."""
import json
import re

import conditions
import effects as fx
import phrases
import thisway
from phrases import N, count, fail, group, known, times
from picking import pick
from theirs import is_group, people
from words import Unsupported, all_of, exact_noun


@fx.rule(r"for each (.+)")
def r_for_each(m, c, p):
    parts = m[1].split(", ")
    why = None
    for i in range(1, len(parts)):
        saved = c.save()
        try:
            return each(", ".join(parts[:i]), ", ".join(parts[i:]), c, p)
        except Unsupported as e:
            why = why or e
            c.load(saved)
    raise why or Unsupported("effect: " + m[0])


@fx.rule(r"(.+?), then (for each .+)")
def r_then_each(m, c, p):
    return fx.joined(m[1], c, p) + r_for_each(re.fullmatch(r"for each (.+)", m[2]), c, p)


def each(head, body, c, p):
    low = head.lower()
    who = people(low, c)
    if who:
        return for_players(low, who, body, c, p)
    s = things(low, c)
    # "Create a token that's a copy of it": one for each of them.
    m = re.fullmatch(r"(?:you )?(create (?:an?|" + N + r"|x) (?:tapped )?tokens? that(?:'s a copy| are copies) of) (?:it|that \w+(?: \w+)?)(, except .+)?", body, re.I)
    if s and m:
        c.it, c.moved = s, None
        return fx.joined(m[1] + " it" + (m[2] or ""), c, p)
    if not re.search(r"\b(?:it|its|it's|them|their|they|that (?!many|much)\w+|those)\b(?! (?:gets?|gains?) )", re.sub(r"\"[^\"]*\"", "", body)):
        if re.match(r"sacrifice (?!.*\btarget\b).+ unless you ", body, re.I):
            return [{"repeat": {"times": count(low, c), "do": fx.sentence(body, c, p, [])}}]
        if re.match(r"(?:return|sacrifice|exile) an? (?!.*\btarget\b)", body, re.I) and "," not in body:
            return fx.sentence(f"{body} for each {head}", c, p, [])
        n = count(low, c) if not s else {"count": s["each"]} if isinstance(s, dict) and "each" in s else {"count_sel": s}
        return multiplied(fx.joined(body, c, p), n)
    if s is None and re.search(r"\bresults?$", low):
        return multiplied(fx.joined(body, c, p), count(low, c))
    if s is None:
        fail("for each", head)
    # The card that it is now, not what it was.
    current = tried(lambda: thisway.those(low, c, now=True)) if low.endswith("this way") else None
    they = {"controller_of": "that"} if re.match(r"its controller\b", body, re.I) else None
    out = loop(s, {"it": "that", "event": "that", "they": they}, body, c, p)
    if low.endswith("this way"):
        was, now = thisway.uses(out[0]["for_each"]["do"], "that")
        if now:
            out[0]["for_each"]["of"] = current if current and not was else fail("for each", head)
    return out


def tried(f):
    try:
        return f()
    except Unsupported:
        return None


MOVES = {"destroy", "exile", "return_to_hand", "sacrifice", "sacrifice_objects", "controller_sacrifices", "put_on_library", "put_into_graveyard", "discard"}


def things(t, c):
    """Objects that the text goes through, or None if it only counts something."""
    m = re.fullmatch(r"of (them|those .+?|the \w+)", t)
    if m:
        return known(m[1], c)
    if t.endswith("this way"):
        return thisway.those(t, c)
    if re.search(r" (?:you control|on the battlefield)(?: of the chosen type)? that entered this turn$", t):
        return {"each": exact_noun(t, c=c)}
    if re.search(r"\bthis turn\b|\bcounters?\b|\bflips?\b|\bvotes?\b|\bcolors?\b|\btypes?\b(?! \w+ cards?)|^\d|^time|\bresult", t):
        return None
    if re.search(r" (?:in|from) .*graveyards?$", t):
        return group(t, c)
    if re.fullmatch(r"(?:\w+ )?(?:creature|artifact|permanent|enchantment|land|token)s? target (?:player|opponent) controls", t):
        return {"each": exact_noun(t, c=c)}
    if re.search(r"\b(?:cards?|spells?|abilit\w+|players?|opponents?(?! controls?))\b", t):
        return None
    return {"each": exact_noun(t, c=c)}


def multiplied(effects, n):
    """The same once for each: "for each land you control, create a token"."""
    out = []
    for e in effects:
        name, v = next(iter(e.items())) if isinstance(e, dict) else (e, None)
        if name in ("create_token", "create_copy", "draw", "mill", "put_counters"):
            out.append({name: {**v, "count": times(n, v.get("count", 1))}})
        elif name == "discard" and "random" not in v:
            out.append({name: {**v, "count": times(n, v.get("count", 1))}})
        elif name == "damage":
            out.append({name: {**v, "amount": times(n, v["amount"])}})  # All of it at once.
        elif e == {"action": "investigate"}:
            out.append({"action": {"investigate": {"number": n}}})
        elif name == "extra_turn":
            out.append({"repeat": {"times": n, "do": [e]}})
        elif name in ("gain_life", "lose_life"):
            out.append({name: {**v, "amount": times(n, v["amount"])}})
        elif name == "add_mana":
            out.append({name: {**v, "times": times(n, v.get("times", 1))}})
        else:
            fail("for each", str(e))
    return out


def one_by_one(do):
    """Whether it would move, one after the other, what should move at the same time."""
    for d in fx.walk(do):
        for k in MOVES & set(d):
            if k in ("sacrifice", "discard") or thisway.uses(d[k], "that")[1]:
                return True
    return False


def loop(s, now, body, c, p):
    """The effects run once for each of them."""
    before = {k: getattr(c, k) for k in now}
    n = len(c.targets)
    for k, v in now.items():
        setattr(c, k, v)
    c.moved, c.last, c.pool = None, None, None
    try:
        do = fx.sentence(body, c, p, [])
    finally:
        for k, v in before.items():
            setattr(c, k, v)
    if len(c.targets) != n or c.shuffles:
        fail("for each", body)
    if one_by_one(do):
        fail("at the same time", body)
    c.it = c.moved = c.pool = c.last = None
    if len(do) == 1 and isinstance(do[0], dict) and next(iter(do[0])) in ("create_token", "create_copy"):
        c.it, c.last = "last", "tokens"
    return [{"for_each": {"of": s, "do": do}}]


# ---- Players ----

THEIR = r"(?:that (?:player|opponent) controls|they control)"
IN_GRAVE = r"(?:in|from) that (?:player|opponent)'s graveyard"


def for_players(head, who, body, c, p):
    m = re.search(r"\bup to one (other )?target ((?:non-?[a-z]+, )?[^,]+?) (" + THEIR + "|" + IN_GRAVE + ")", body, re.I)
    if m:
        return one_target_each(who, m, body, c, p)
    m = re.search(r"\b()target ((?:non-?[a-z]+, )?[^,]+?) (" + THEIR + ")", body, re.I)
    if m:
        # Not "up to one": everybody who has something has to lose it.
        n = len(c.targets)
        out = one_target_each(who, m, body, c, p)
        del c.targets[n]["min"]
        c.targets[n]["as_many_as_possible"] = True
        return out
    m = re.fullmatch(r"(?:you )?choose (an? [^,]+?) (?:" + THEIR + "|(" + IN_GRAVE + "))", body, re.I)
    if m:
        return one_choice_each(who, m, c)
    if re.fullmatch(r"(?:you )?.*?\b(?:that player|that opponent|they|their|them)\b.*", body, re.I):
        return loop(who, {"they": "that_player", "it": None}, body, c, p)
    return multiplied(fx.joined(body, c, p), {"count_sel": who})


def one_target_each(who, m, body, c, p):
    """ "For each opponent, exile up to one target creature that player controls":
    any number of targets with different controllers."""
    if who not in ("each_opponent", "each_player"):
        fail("for each", body)
    grave = m[3].lower().endswith("graveyard")
    whose = "from " + ("your opponents' graveyards" if who == "each_opponent" else "graveyards") if grave else \
        "your opponents control" if who == "each_opponent" else ""
    rest = body[m.end():]
    q = re.match(r"(?:,? and|, then) (?=that (?:player|opponent) )", rest, re.I)
    if q:
        n = len(c.targets)
        out = one_target_each(who, m, body[:m.end()], c, p)
        return out + loop({"target": n}, {"they": {"controller_of": "that"}, "it": "that"}, rest[q.end():], c, p)
    t = body[:m.start()] + f"up to 77 {m[1] or ''}target {m[2]} {whose}".rstrip() + rest
    if re.search(r"\b(?:that player|that opponent|they)\b", re.sub(r"\"[^\"]*\"", "", t), re.I):
        fail("for each", body)
    n, c.they = len(c.targets), None
    out = fx.sentence(t, c, p, [])
    if len(c.targets) != n + 1 or c.targets[n].get("max") != 77 or c.targets[n].get("limit"):
        fail("for each", body)
    c.targets[n]["max"] = {"count_sel": who}
    c.targets[n]["limit"] = {"different": "owner" if grave else "controller"}
    return out


def one_choice_each(who, m, c):
    """ "For each player, choose a creature that player controls" """
    if who not in ("each_opponent", "each_player") or c.picks is None or c.picks:
        fail("for each", m[0])
    t = re.sub(r"^an? ", "", m[1])
    if " among " in t:
        fail("for each", m[0])
    if m[2]:
        source, f = {"cards_in": {"zone": "graveyard", "who": who}}, exact_noun(t, "graveyard", c=c)
    else:
        source, f = {"each": all_of([exact_noun(t, c=c)] + ([{"controller": "opponent"}] if who == "each_opponent" else []))}, "any"
    c.moved, c.it, c.last = None, "picked", "chosen"
    return [pick(source, f, count={"count_sel": who}, limit={"different": "owner" if m[2] else "controller"})]


@conditions.rule(r"(a player|an opponent|no one|no opponent|no player) (?:does|did)")
def c_anyone(m, c):
    e = c.acts[-1] if c.acts and isinstance(c.acts[-1], dict) else {}
    name = next(iter(e), None)
    if name not in ("may", "pay") or e[name].get("who") not in ("each_opponent", "each_player"):
        fail("condition", m[0])
    r = conditions.at_least({"count_sel": "agreed"}, 1)
    return conditions.none(r) if m[1].startswith("no") else r
