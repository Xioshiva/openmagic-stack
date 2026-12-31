"""More numbers: sums and differences, "the difference" after a comparison, what
happened in the trigger, and what players have in hand."""
import json
import re

import conditions
import phrases
import theirs
import thisway
from conditions import compare, quantity
from phrases import KIND, fail, group, known, player, value
from words import Unsupported, all_of, counter_kind, exact_noun

TIMES = {"two": 2, "three": 3, "four": 4, "five": 5, "ten": 10}


def minus(a, b):
    return {"plus": [a, -b if isinstance(b, int) else {"times": [-1, b]}]}


def tried(t, c, word, make):
    """The two sides of a word, whichever of them can be read."""
    for m in re.finditer(word, t):
        saved = c.save()
        try:
            return make(value(t[:m.start()], c), value(t[m.end():], c))
        except Unsupported:
            c.load(saved)
    return None


def apart(a, b):
    """How far apart two numbers are."""
    return {"if": {"is": {"at_least": [a, b]}, "then": minus(a, b), "else": minus(b, a)}}


def difference(cond):
    """ "If you have fewer than seven cards in hand, draw cards equal to the difference." """
    if not isinstance(cond, dict):
        return None
    if "all" in cond:
        found = [d for d in map(difference, cond["all"]) if d]
        return found[0] if len(found) == 1 else None
    if "not" in cond and isinstance(cond["not"], dict) and "at_least" in cond["not"]:
        a, b = cond["not"]["at_least"]
        return minus(b, a)
    if "at_least" in cond:
        a, b = cond["at_least"]
        if isinstance(b, dict) and "plus" in b and b["plus"][1] == 1:
            return minus(a, b["plus"][0])
    return None


@phrases.NUMBERS.append
def arithmetic(t, c):
    m = re.fullmatch(r"(two|three|four|five|ten) times (.+)", t)
    if m:
        v = value(m[2], c)
        return {"times": [TIMES[m[1]], v]}
    m = re.fullmatch(r"the difference between (its|~'s|that creature's) power and toughness", t)
    if m:
        s = known({"its": "it"}.get(m[1], m[1][:-2]), c)
        return apart({"power_of": s}, {"toughness_of": s})
    m = re.fullmatch(r"the difference between (.+)", t)
    if m:
        return tried(m[1], c, " and ", apart)
    if t == "the difference":
        return difference(c.compared)
    if " minus " in t and not re.search(r" minus (?:one|two|three|\d+)$", t):
        # It is 0 if it would be negative, unless it defines power and toughness (rule 107.1b).
        return tried(t, c, " minus ", minus if c.defines else lambda a, b: {"if": {"is": {"at_least": [a, b]}, "then": minus(a, b), "else": 0}})
    if " plus " in t and re.search(r"(?:power|toughness|mana value) plus (?:its|that|the)", t):
        return tried(t, c, " plus ", lambda a, b: {"plus": [a, b]})
    m = re.fullmatch(r"equal to (your starting .+)", t)
    if m or t == "your starting life total":
        return "starting_life"
    return None


@phrases.NUMBERS.append
def quality(t, c):
    """ "that land's power", "their total mana value" """
    m = re.fullmatch(r"((?:that|the) (?:[a-z]+ )?(?:card|spell|creature|permanent|land|artifact|enchantment|planeswalker|token)|the sacrificed [a-z]+)'s "
                     r"(power|toughness|mana value)", t)
    if m:
        what = phrases.gone(m[1], c) or known(m[1], c)
        if m[2] == "mana value" and re.search(" card$", m[1]):
            what = phrases.as_it_was(what, c)
        return {m[2].replace(" ", "_") + "_of": what}
    m = re.fullmatch(r"their total (power|toughness|mana value)|the total (power|toughness|mana value) of (those (?:creatures|permanents|cards|artifacts)|"
                     r"the (?:discarded|exiled|sacrificed|milled|chosen) (?:creatures|permanents|cards|artifacts))", t)
    if m:
        s = known(m[3] or "them", c)
        if s in ("this", "that", "host") or isinstance(s, dict) and "target" in s and c.targets[s["target"]].get("max", 1) == 1:
            fail("value", t)  # That is only one.
        return {(m[1] or m[2]).replace(" ", "_") + "_of": s}
    m = re.fullmatch(r"the total (power|toughness|mana value) of (?:all )?(\w+ (?:\w+ )?\w+ this way)", t)
    if m:
        import thisway
        s = thisway.those(m[2], c)
        return {m[1].replace(" ", "_") + "_of": s or fail("value", t)}
    m = re.fullmatch(r"the (highest|greatest|lowest) life total among (your opponents|all players|players|all opponents)", t)
    if m:
        return {"least" if m[1] == "lowest" else "greatest": {"of": "each_player" if "players" in m[2] else "each_opponent", "what": "life"}}
    m = re.fullmatch(r"the greatest number of (.+?) that have a creature type in common", t)
    if m:
        return {"alike": {"of": group(m[1], c), "what": "creature_type"}}
    m = re.fullmatch(r"the greatest number of (.+?) (?:that )?(a player|an opponent) controls", t)
    if m:
        f = exact_noun(m[1], c=c)
        return {"alike": {"of": {"each": f if m[2] == "a player" else {"all": [f, {"controller": "opponent"}]}}, "what": "controller"}}
    return None


@phrases.NUMBERS.append
def loyalty(t, c):
    return {"counters_on": {"on": "this", "kind": "loyalty"}} if t == "~'s loyalty" else None


DAMAGE = re.compile(r"the (?:amount of )?damage (?:(?:~|it|that creature|those creatures) )?dealt(?: to (?:that player|you|them|it|~|that creature))?")


@phrases.NUMBERS.append
def happened(t, c):
    """What the event was about, and what happened to a player this turn."""
    about = json.dumps(c.when)
    if c.amount is True:
        if DAMAGE.fullmatch(t) and re.search(r'"(?:deals_damage|is_dealt_damage)"', about):
            return "that_much"
        if t in ("the amount of life you gained", "the life you gained") and '"gains_life"' in about:
            return "that_much"
        if t in ("the amount of life you lost", "the life you lost") and '"loses_life"' in about:
            return "that_much"
    m = re.fullmatch(r"the (?:amount of |total )?life (?:they|that player) (lost|gained) this turn", t)
    if m:
        return theirs.done_to({"loses_life" if m[1] == "lost" else "gains_life": "any"}, c, total=True)
    m = re.fullmatch(r"the (?:amount of |total )?damage (?:already )?dealt to (you|your opponents|that player|them) (?:so far )?this turn(?: by (.+))?", t)
    if m:
        what = {"source": exact_noun(m[2], c=c) if m[2] else "any"}
        if m[1] in ("you", "your opponents"):
            return {"total_of": {"deals_damage": {**what, "to": "you" if m[1] == "you" else "opponent"}}}
        return theirs.done_to({"deals_damage": {**what, "to": "player"}}, c, total=True)
    if t in ("that excess damage", "the excess damage") and thisway.latest(c, thisway.DOERS) == "dealt":
        return {"excess_on": "affected"}
    if t in ("that much", "that many") and not c.amount and not c.counted:
        return that_many(c)
    return None


def that_many(c):
    """What a condition or a cost has just been about."""
    said = c.words or ""
    if "excess damage was dealt" in said and thisway.latest(c, thisway.DOERS) == "dealt":
        return {"excess_on": "affected"}
    if said.startswith("the result is") and c.rolled == "one":
        return "rolled"
    if c.energy and c.x is not None:
        return c.x
    if c.counters and not c.acts:
        return "counters_removed"
    return None


HANDS = r"(?P<who>target player|target opponent|its controller|that creature's controller|the chosen player|enchanted player|defending player|that opponent|the player)"


@phrases.NUMBERS.append
def held(t, c):
    """What stands after "the number of"."""
    t = re.sub(r"^the (?:total )?number of ", "", t)
    m = re.fullmatch(r"cards? in " + HANDS + r"'s (hand|library)", t)
    if m:
        who = player(m["who"], c)
        return {"hand_size_of": who} if m[2] == "hand" else {"count_sel": {"cards_in": {"zone": "library", "who": who}}}
    m = re.fullmatch(r"(.*?cards?) in " + HANDS + r"'s graveyard", t)
    if m:
        f = exact_noun(m[1], "graveyard", c=c)
        return {"count_sel": {"cards_in": {"zone": "graveyard", "who": player(m["who"], c), "filter": f}}}
    if t in ("card in your library", "cards in your library"):
        return {"count_sel": {"cards_in": {"zone": "library", "who": "you"}}}
    m = None if re.search("suspended|foretold", t) else re.fullmatch(r"(.*?cards?) (you|they|your opponents) own in exile(?: with an? (.+?) counters? on (?:it|them))?", t)
    if m:
        f = [exact_noun(m[1], "graveyard", c=c)] + ([{"has_counter": counter_kind(m[3], t)}] if m[3] else [])
        who = {"you": "you", "your opponents": "each_opponent"}.get(m[2]) or c.they or fail("count", t)
        return {"count_sel": {"cards_in": {"zone": "exile", "who": who, "filter": all_of(f)}}}
    if t in ("colors in your commander's color identity", "colors in your commanders' color identity"):
        return "identity_colors"
    m = re.fullmatch(r"(?:colors? (~|it|that spell|that creature|that card|that permanent) (?:is|was|has)|(?P<of>~|that spell|that creature)'s colors)", t)
    if m:
        return {"kinds": {"of": known(m[1] or m["of"], c), "what": "color"}}
    return None


@phrases.NUMBERS.append
def counters(t, c):
    """ "counters on it", "charge counters among artifacts you control" """
    t = re.sub(r"^the (?:total )?number of ", "", t)
    m = re.fullmatch(r"counters? on (~|it|them|that \w+|enchanted \w+|equipped creature|that giver)", t)
    if m:
        return {"counters_on": {"on": known(m[1], c)}}
    m = re.fullmatch(r"different kinds of counters (?:among|on) (.+)", t)
    if m:
        return {"kinds": {"of": group(m[1], c) if m[1] not in ("~", "it") else known(m[1], c), "what": "counter"}}
    m = re.fullmatch(r"(?:" + KIND + r" )?counters? (?:among|on) (.+)", t)
    if m and m[2] == "the creature it targets" and c.aims:
        return {"counters_on": {"on": {"target": 0}, **({"kind": counter_kind(m[1], t)} if m[1] else {})}}
    if m and not re.match(r"~|(?:the|it|them|that|enchanted|equipped|target|you|players?|your opponents)\b", m[2]):
        return {"counters_on": {"on": group(m[2], c), **({"kind": counter_kind(m[1], t)} if m[1] else {})}}
    return None


Q = conditions.QUANTITY


@conditions.rule(r"(?:there (?:are|is) )?" + Q + r"(?P<kind>" + KIND[1:-1] + r" )?counters? (?:are |is )?(?P<on>(?:on|among) .+)|"
                 r"(?P<it>~|it|that creature|that permanent) has " + Q.replace("?P<q>", "?P<q2>") + r"counters? on it")
def c_counters(m, c):
    if (m["q"] or m["q2"]) == "another":
        fail("condition", m[0])
    v = phrases.count((m["kind"] or "") + "counters " + (m["on"] or "on " + m["it"]), c)
    return compare(v, *quantity(m["q"] or m["q2"]))
