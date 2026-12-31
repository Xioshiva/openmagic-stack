"""What stands after "if", "as long as" and "only if"."""
import re

from phrases import KIND, N, EVERY_COLOR, count, fail, group, happened, known, total, value
from words import (COLORS, KW_OR_NAME, PERMANENT_TYPES, Unsupported, all_of, any_of, counter_kind, exact_noun, noun_phrase, number, type_filter,
                   with_keyword, word_filter)

RULES = []


def rule(pattern):
    rx = re.compile(pattern)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


def at_least(a, b):
    return {"at_least": [a, b]}


def none(x):
    return {"not": x}


def both(*x):
    return x[0] if len(x) == 1 else {"all": list(x)}


def plus(v, n):
    return v + n if isinstance(v, int) else {"plus": [v, n]}


def compare(v, op, n):
    if op == ">=":
        return at_least(v, n)
    if op == "<=":
        return none(at_least(v, plus(n, 1)))
    return both(at_least(v, n), none(at_least(v, plus(n, 1))))


def condition(t, c):
    t = t.strip().lower()
    why = None
    saved = (list(c.targets), c.it, c.they, c.moved)
    for rx, f in RULES:
        m = rx.fullmatch(t)
        if not m:
            continue
        try:
            return f(m, c)
        except Unsupported as e:
            why = why or e
            c.targets[:] = saved[0]
            c.it, c.they, c.moved = saved[1:]
    # "A and B", "A or B": both sides have to be understood.
    for word, how in ((" or ", "any_of"), (" and ", "all")):
        for m in re.finditer(word, t):
            try:
                a, b = condition(t[:m.start()], c), condition(t[m.end():], c)
                return {how: [a, b]}
            except Unsupported:
                continue
    raise why or Unsupported("condition: " + t)


# ---- Numbers of things ----

QUANTITY = (r"(?P<q>an?|another|no|at least " + N + r"|exactly " + N + r"|" + N + r" or (?:more|fewer|less)|fewer than " + N + r"|" + N + r") ")


def quantity(q):
    """ "three or more" -> (">=", 3) """
    w = q.split()
    if q in ("a", "an", "another"):
        return ">=", 1
    if q == "no":
        return "<=", 0
    if w[0] == "at":
        return ">=", number(w[2])
    if w[0] == "exactly":
        return "==", number(w[1])
    if w[0] == "fewer":
        return "<=", number(w[2]) - 1
    if len(w) == 1:
        return "==", number(q)
    return ">=" if w[2] == "more" else "<=", number(w[0])


PLAYER = r"(?P<who>you|your team|an opponent|any opponent|a player|any player|no opponent|no player|each opponent|each player|that player|they|defending player|that opponent|the active player)"


def players(who, c, f):
    """`f` of a player selector for "you", "an opponent" ..."""
    if who in ("you", "your team"):
        return f("you")
    group = "each_player" if who.endswith(" player") and who.split()[0] in ("a", "any", "no", "each") else "each_opponent"
    if who.split()[0] in ("an", "a", "any"):
        return {"any_player": [group, f("that_player")]}
    if who.split()[0] == "no":
        return none({"any_player": [group, f("that_player")]})
    if who.split()[0] == "each":
        return none({"any_player": [group, none(f("that_player"))]})
    if c.they is None or who == "the active player":
        fail("player", who)
    return f(c.they)


def has(who, f):
    """How many matching permanents a player controls."""
    if who == "you":
        return {"count": all_of([f, {"controller": "you"}])}
    return {"count_sel": {"cards_in": {"zone": "battlefield", "who": who, "filter": f}}}


def things(t, c):
    """ "an artifact and an enchantment", "a Plains or an Island" -> [(op, n, filter)], how """
    for how, word in (("any_of", r" or (?=(?:an?|another|" + N + r" or more) )"), ("all", r" and (?=(?:an?|another|" + N + r" or more) )")):
        parts = re.split(word, t)
        if len(parts) > 1:
            return [things(x, c)[0][0] for x in parts], how
    m = re.fullmatch(QUANTITY + r"(.+)", t) or fail("condition", t)
    what = m[2]
    f = exact_noun(("another " if m["q"] == "another" else "") + what, c=c)
    return [(*quantity(m["q"]), f)], "all"


@rule(PLAYER + r" (?P<verb>controls?|(?:do|does)n't control) (?P<what>.+)")
def c_controls(m, c):
    what = m["what"]
    q = re.fullmatch(r"(" + N + r") or more (creatures|permanents|lands) with different (powers|toughnesses|names|mana values)", what)
    if q:
        kind = {"powers": "power", "toughnesses": "toughness", "names": "name", "mana values": "mana_value"}[q[3]]
        f = exact_noun(q[2])
        return players(m["who"], c, lambda s: at_least({"kinds": {"of": {"cards_in": {"zone": "battlefield", "who": s, "filter": f}} if s != "you"
                       else {"each": all_of([f, {"controller": "you"}])}, "what": kind}}, number(q[1])))
    q = re.fullmatch(r"creatures with total power (" + N + r") or greater", what)
    if q:
        return players(m["who"], c, lambda s: at_least({"power_of": {"cards_in": {"zone": "battlefield", "who": s, "filter": {"type": "creature"}}}},
                                                       number(q[1])))
    q = re.fullmatch(r"(?:(?:(" + N + r") or )?(more|fewer)|at least (" + N + r") more) (.+?) than (you|each opponent|any opponent|each other player|an opponent|that player)", what)
    if q:
        f, by = exact_noun(q[4], c=c), number(q[1] or q[3] or "one")
        if q[2] == "fewer":
            if q[5] != "you":
                fail("condition", m[0])
            return players(m["who"], c, lambda s: at_least(has("you", f), plus(has(s, f), by)))
        return players(m["who"], c, lambda s: more(lambda p: has(p, f), s, q[5], c, by))
    if m["verb"].endswith("t control"):
        what = re.sub(r"^any ", "no ", what)
        ts, how = things(what, c)
        if len(ts) != 1:
            fail("condition", m[0])
        op, n, f = ts[0]
        return players(m["who"], c, lambda s: none(compare(has(s, f), op, n)) if what[:3] != "no " else compare(has(s, f), op, n))
    ts, how = things(what, c)

    def f(s):
        cs = [compare(has(s, x), op, n) for op, n, x in ts]
        # "A Plains or an Island" is one kind of thing.
        if how == "any_of" and all((op, n) == (">=", 1) for op, n, _ in ts):
            return at_least(has(s, any_of([x for _, _, x in ts])), 1)
        return cs[0] if len(cs) == 1 else {how: cs}
    return players(m["who"], c, f)


def more(v, a, other, c, by=1):
    """Whether the number `v` of player `a` is higher than that of `other`."""
    if other in ("you", "that player"):
        b = "you" if other == "you" else c.they or fail("player", other)
        if a == b:
            # "No opponent has more life than that player", who is attacked.
            b = {"defending": "this"} if c.event_word == "attacks" else fail("player", other)
        return at_least(v(a), plus(v(b), by))
    if a != "you":
        fail("condition", "more than " + other)
    if other == "an opponent":
        return {"any_player": ["each_opponent", at_least(v("you"), plus(v("that_player"), by))]}
    return none({"any_player": ["each_opponent", none(at_least(v("you"), plus(v("that_player"), by)))]})


@rule(r"your opponents control " + QUANTITY + r"(.+)")
def c_opponents_control(m, c):
    f = all_of([exact_noun(m[2], c=c), {"controller": "opponent"}])
    return compare({"count": f}, *quantity(m["q"]))


@rule(PLAYER + r" (?:has|have|had) " + QUANTITY + r"(?P<what>life|cards? in (?:your |their )?hand|poison counters?|cards? in (?:your|their) library|"
      r"opponents|(?:.+ )?cards? in (?:your|their) graveyard)")
def c_has(m, c):
    what, (op, n) = m["what"], quantity(m["q"])
    if what == "opponents":
        return compare({"count_sel": "each_opponent"}, op, n) if m["who"] == "you" else fail("condition", m[0])
    return players(m["who"], c, lambda s: compare(amount(what, s, c), op, n))


def amount(what, s, c):
    if what == "life":
        return {"life_of": s}
    if "hand" in what:
        return {"hand_size_of": s}
    if "poison" in what:
        return {"poison_of": s}
    zone = "library" if "library" in what else "graveyard"
    f = exact_noun(re.sub(r" in (?:your|their) \w+$", "", what), "graveyard", c=c)
    return {"count_sel": {"cards_in": {"zone": zone, "who": s, "filter": f}}}


@rule(r"(?:(your|a) library has " + QUANTITY + r"cards? in it|there are no cards in your library)")
def c_library(m, c):
    many = lambda s: {"count_sel": {"cards_in": {"zone": "library", "who": s}}}
    return players("you" if m[1] != "a" else "a player", c, lambda s: compare(many(s), *quantity(m["q"] or "no")))


@rule(PLAYER + r" (?:has|have) (?:(" + N + r") or )?more (life|cards in hand|cards in (?:your|their) graveyard) than (you|each opponent|any opponent|each other player|an opponent|that player)")
def c_has_more(m, c):
    return players(m["who"], c, lambda s: more(lambda p: amount(m[3], p, c), s, m[4], c, number(m[2]) if m[2] else 1))


@rule(r"your life total is (" + N + r") or (less|more|greater)")
def c_life(m, c):
    return compare({"life_of": "you"}, "<=" if m[1 + 1] == "less" else ">=", number(m[1]))


@rule(r"there(?: is|'s| are) " + QUANTITY + r"(.+?) on the battlefield|" + QUANTITY.replace("<q>", "<p>") + r"(.+?) (?:is|are) on the battlefield")
def c_on_battlefield(m, c):
    q, what = (m["q"], m[2]) if m["q"] else (m["p"], m[4])
    return compare({"count": exact_noun(("another " if q == "another" else "") + what, c=c)}, *quantity(q))


@rule(QUANTITY + r"(.+?) are attacking")
def c_attacking(m, c):
    return compare({"count": all_of([exact_noun(m[2], c=c), "attacking"])}, *quantity(m["q"]))


@rule(r"(?:there(?: is|'s| are) )?" + QUANTITY + r"(.*?cards?)(?: is| are)? (?:total )?in (your|a|all|that player's|an opponent's) graveyards?")
def c_in_graveyard(m, c):
    f = exact_noun(m[2], "graveyard", c=c)
    if m[3] in ("a", "an opponent's") and quantity(m["q"]) != (">=", 1):
        fail("condition", m[0])
    who = {"your": "you", "a": "each_player", "all": "each_player", "an opponent's": "each_opponent"}.get(m[3], c.they) or fail("player", m[0])
    return compare({"count_sel": {"cards_in": {"zone": "graveyard", "who": who, "filter": f}}}, *quantity(m["q"]))


@rule(r"there are (" + N + r") or more (card types|colors|basic land types|mana values|different mana values|different powers) among (.+)")
def c_kinds(m, c):
    what = m[2].replace("different ", "")[:-1].replace(" ", "_")
    return at_least({"kinds": {"of": group(m[3], c), "what": what}}, number(m[1]))


@rule(r"your devotion to (.+?) is (less than|greater than or equal to|greater than) (" + N + ")")
def c_devotion(m, c):
    v, n = value("your devotion to " + m[1], c), number(m[3])
    return none(at_least(v, n)) if m[2] == "less than" else at_least(v, n + (m[2] == "greater than"))


@rule(r"(.+?) (?:have|has) total (power|toughness) (" + N + ") or greater")
def c_total(m, c):
    return at_least({m[2] + "_of": group(m[1], c)}, number(m[3]))


@rule(r"the top card of your library is an? (.+)")
def c_top(m, c):
    return {"matches": [{"top_cards": {}}, exact_noun(m[1], "library", c=c)]}


@rule(r"x is (" + N + r") or (more|less|greater)")
def c_x(m, c):
    x = value("x", c)
    return at_least(x, number(m[1])) if m[2] != "less" else none(at_least(x, number(m[1]) + 1))


# ---- Turns ----

@rule(r"it(?:'s| is) (not |)(your|their|that player's|an opponent's) turn|it isn't (your|their|that player's) turn")
def c_turn(m, c):
    whose = m[2] or m[3]
    if whose == "your":
        r = "your_turn"
    elif whose == "an opponent's":
        r = {"not": "your_turn"}
    else:
        r = {"turn_of": c.they or fail("player", m[0])}
    if m[1] or m[3]:
        return r["not"] if isinstance(r, dict) and "not" in r else none(r)
    return r


MAIN = {"during": ["precombat_main", "postcombat_main"]}


@rule(r"it(?:'s| is) your main phase|you cast (?:~|it|this spell) during your main phase")
def c_main_phase(m, c):
    if "cast" in m[0] and not c.spell:
        fail("condition", m[0])
    return {"all": ["your_turn", MAIN]}


# ---- How it was cast ----

def itself(c, t):
    """The words are about this very card."""
    if "~" in t or "this spell" in t or c.it in (None, "this"):
        return
    # Nothing that a spell targets is ever asked about its kicker.
    if "kicked" not in t or c.about_spell or c.it == "that":
        fail("unclear", t)


@rule(r"(it|~|this spell|he|she) was(n't)? kicked")
def c_kicked(m, c):
    itself(c, m[0])
    return none("kicked") if m[2] else "kicked"


@rule(r"(?:it|~|this spell) was kicked (?:with its (\{.+\}) kicker|twice)")
def c_kicked_with(m, c):
    itself(c, m[0])
    return {"paid": "kicker " + m[1].upper()} if m[1] else at_least({"times_paid": "kicker"}, 2)


@rule(r"(?:it|~|this spell) was(n't)? (bargained)")
def c_optional(m, c):
    itself(c, m[0])
    return none({"paid": "bargain"}) if m[1] else {"paid": "bargain"}


@rule(r"(?:its|~'s|this spell's) (prowl|surge|spectacle|evoke|dash|blitz|escape|overload|awaken|madness|squad|additional) cost was(n't)? paid")
def c_cost_paid(m, c):
    itself(c, m[0])
    r = {"paid": m[1]} if m[1] in ("squad", "additional") else {"cast_as": m[1]}
    return none(r) if m[2] else r


@rule(r"(?:it|~|this spell) was foretold")
def c_foretold(m, c):
    itself(c, m[0])
    return {"cast_as": "foretell"}


@rule(r"(?:it|~) escaped")
def c_escaped(m, c):
    itself(c, m[0])
    return {"cast_as": "escape"}


@rule(r"you cast (?:it|~|this spell)|(?:it|~) was cast")
def c_cast(m, c):
    itself(c, m[0])
    return "was_cast"


@rule(r"you didn't cast it from your hand|(?:~|it) wasn't cast from your hand")
def c_not_from_hand(m, c):
    itself(c, m[0])
    return none({"cast_from": "hand"})


@rule(r"(?:it|~) wasn't cast")
def c_not_cast(m, c):
    itself(c, m[0])
    return none("was_cast")


@rule(r"(?:you cast (?:it|~|this spell)|(?:it|~|this spell) was cast) from (your hand|a graveyard|your graveyard|exile|anywhere other than your hand|your library)")
def c_cast_from(m, c):
    itself(c, m[0])
    if m[1].startswith("anywhere"):
        return {"all": ["was_cast", none({"cast_from": "hand"})]}
    return {"cast_from": m[1].split()[-1]}


@rule(r"(?:at least )?(" + N + r")(?: or more)? mana was spent to cast (?:it|~|this spell)|no mana was spent to cast (?:it|~)")
def c_mana_spent(m, c):
    itself(c, m[0])
    if not m[1]:
        return none(at_least("mana_spent", 1))
    if "least" not in m[0] and "more" not in m[0]:
        fail("condition", m[0])
    return at_least("mana_spent", number(m[1]))


# ---- Objects ----

THING = (r"(?P<it>~|it|he|she|that (?:creature|permanent|card|land|spell|artifact|enchantment|token)|enchanted (?:creature|permanent|land|artifact)|equipped creature|"
         r"the sacrificed (?:creature|permanent|artifact)|the discarded card|the exiled card)")


def about(m, c):
    s = known({"he": "it", "she": "it"}.get(m["it"], m["it"]), c)
    if s in ("this", "host") and s != c.it:
        c.it, c.moved = s, None
    return s


def quality(p, c):
    """ "tapped", "a Human", "red or green" -> filter """
    if p in ("tapped", "untapped", "attacking", "blocking", "legendary", "colorless", "multicolored", "monocolored", "equipped", "enchanted",
             "modified", "historic", "nonbasic", "a token") or p in COLORS:
        return word_filter(p.replace("a token", "token"))
    m = re.fullmatch(r"(\w+) or (\w+)", p)
    if m and word_filter(m[1]) and word_filter(m[2]):
        return any_of([word_filter(m[1]), word_filter(m[2])])
    if re.match(r"an? ", p):
        parts = re.split(r" or an? ", re.sub(r"^an? ", "", p))
        return any_of([exact_noun(x, "graveyard" if "card" in x else "battlefield", c=c) for x in parts])
    fail("condition", p)


@rule(THING + r"(?: is|'s|'re| was|( isn't| wasn't)) (not )?(.+)")
def c_is(m, c):
    if m[4] in ("on the battlefield", "cast"):
        fail("condition", m[0])
    if c.pool and "card" in m[4] and m["it"] in ("it", "that card") and c.it in ("last", None) and not c.targets \
            and c.pool["zone"] == "library" and "each_" not in str(c.pool["who"]) and not c.pool["rest"] and c.last is not c.pool["mark"]:
        # Still about the card that was turned over, whatever happened since.
        c.it, c.moved = "picked", None
    f = quality(m[4], c)
    r = {"matches": [about(m, c), f]}
    return none(r) if m[2] or m[3] else r


@rule(r"~ is attached to an? (.+)")
def c_attached(m, c):
    return {"matches": ["host", exact_noun(m[1], c=c)]}


@rule(THING + r" (?:has|had) (?P<kind>no|an?|" + N + r" or more|fewer than " + N + r") (?:" + KIND + r" )?counters? on (?:it|him|her|~|them)")
def c_counters(m, c):
    s = about(m, c)
    if m[3] is None:
        if m["kind"] in ("a", "one or more", "no"):
            r = {"matches": [s, "has_counters"]}
            return none(r) if m["kind"] == "no" else r
        fail("condition", m[0])
    return compare({"counters_on": {"on": s, "kind": counter_kind(m[3], m[0])}}, *quantity(m["kind"]))


@rule(THING + r" (?:has|had) counters on it")
def c_any_counters(m, c):
    return {"matches": [about(m, c), "has_counters"]}


@rule(r"there (?:is|are) (an?|no|" + N + r" or more|exactly " + N + r") " + KIND + r" counters? on (~|it)")
def c_there_counters(m, c):
    return compare({"counters_on": {"on": known(m[3], c), "kind": counter_kind(m[2], m[0])}}, *quantity(m[1]))


@rule(THING + r" (?:has|had) (" + KW_OR_NAME + ")")
def c_keyword(m, c):
    return {"matches": [about(m, c), with_keyword(m[2])]}


@rule(THING + r"(?:'s (?P<a>power|toughness|mana value) (?:is|was)| (?:has|had) (?P<b>power|toughness|mana value)) (" + N + r") or (greater|less|more)")
def c_stat(m, c):
    stat = (m["a"] or m["b"]).replace(" ", "_")
    return compare({stat + "_of": about(m, c)}, "<=" if m[5] == "less" else ">=", number(m[4]))


@rule(r"its (power|toughness|mana value) (?:is|was) (" + N + r") or (greater|less|more)")
def c_its_stat(m, c):
    return compare({m[1].replace(" ", "_") + "_of": known("it", c)}, "<=" if m[3] == "less" else ">=", number(m[2]))


SIZE = (r"(?P<s1>power|toughness|mana value)(?: or (?P<s2>toughness))?")
THAN = {"less than": ("<=", -1), "greater than": (">=", 1), "less than or equal to": ("<=", 0), "greater than or equal to": (">=", 0),
        "equal to": ("==", 0)}


def sizes(m, s, c, op, v):
    ws = [w.replace(" ", "_") for w in (m["s1"], m["s2"]) if w]
    r = [compare({w + "_of": s}, op, v(w)) for w in ws]
    return r[0] if len(r) == 1 else {"any_of": r}


@rule(r"(?:its|(?P<it>" + THING[7:-1] + r")'s) " + SIZE + r" (?:is|was) (less than(?: or equal to)?|greater than(?: or equal to)?|equal to) (?P<v>.+)")
def c_size(m, c):
    s = known(m["it"] or "it", c)
    op, n = THAN[m[4]]
    v = value(m["v"], c)
    return sizes(m, s, c, op, lambda w: plus(v, n) if n else v)


@rule(THING + r" (?:has|had) (greater|less|lesser) " + SIZE + r" than (?P<v>.+)")
def c_bigger(m, c):
    s = about(m, c)
    n = 1 if m[2] == "greater" else -1
    return sizes(m, s, c, ">=" if n > 0 else "<=", lambda w: {"plus": [{w + "_of": known(m["v"], c)}, n]})


@rule(THING + r" (?:entered|(attacked|blocked)(?: or (blocked))?) this turn")
def c_it_did(m, c):
    s = about(m, c)
    if s == "this":
        fail("condition", m[0])
    what = [{"this_turn": {w: "any"}} for w in (["enters"] if not m[2] else [x[:-2] + "s" for x in m.groups()[1:] if x])]
    return {"matches": [s, any_of(what)]}


@rule(THING + r" (doesn't|didn't) have (" + KW_OR_NAME + ")")
def c_lacks(m, c):
    return none({"matches": [about(m, c), with_keyword(m[3])]})


@rule(THING + r" (?:has|had) exactly (" + N + ") " + KIND + r" counters? on it")
def c_exactly(m, c):
    return compare({"counters_on": {"on": about(m, c), "kind": counter_kind(m[3], m[0])}}, "==", number(m[2]))


@rule(r"that player is you")
def c_you(m, c):
    return none(at_least({"count_sel": {"except": [c.they or fail("player", m[0]), "you"]}}, 1))


@rule(r"(?:you control (it|that creature|that permanent)|(it|that creature|that permanent) entered under your control)")
def c_you_control_it(m, c):
    return {"matches": [known(m[1] or m[2], c), {"controller": "you"}]}


# ---- What happened this turn ----

TURN = r"(?: the battlefield)?"


def often(t, q):
    return compare(happened(t), *quantity(q))


@rule(QUANTITY + r"(.+?) (died|entered|entered the battlefield|left the battlefield|attacked|(?:was|were) put into (?:a graveyard|graveyards) from the battlefield)"
      r"( under your control)? this turn")
def c_happened(m, c):
    if "spell" in m[2]:
        fail("condition", m[0])
    f = exact_noun(("another " if m["q"] == "another" else "") + m[2].replace("you controlled", "you control"), c=c)
    if m[4]:
        f = all_of([f, {"controller": "you"}])
    name = {"died": "dies", "attacked": "attacks", "left the battlefield": "leaves"}.get(m[3], "enters" if "entered" in m[3] else "dies")
    if "other" in str(f) and name in ("dies", "leaves") and c.it != "this":
        fail("condition", m[0])
    return often({name: f}, m["q"])


@rule(r"you had " + QUANTITY + r"(.+?) enter(?: the battlefield)? under your control this turn")
def c_had_enter(m, c):
    f = exact_noun(("another " if m["q"] == "another" else "") + m[2], c=c)
    return often({"enters": all_of([f, {"controller": "you"}])}, m["q"])


@rule(r"(?:you attacked|you(?:'ve| have) attacked)(?: with " + QUANTITY + r"(.+?))? this turn|you (didn't attack|haven't attacked)(?: with a creature)? this turn")
def c_attacked(m, c):
    if m["q"]:
        return often({"attacks": all_of([exact_noun(m[2], c=c), {"controller": "you"}])}, m["q"])
    r = at_least(happened({"attack_with": {}}), 1)
    return none(r) if m[3] else r


@rule(r"(you|an opponent|a player)(?:'ve|'s| have| has)? (?:cast|(haven't cast|didn't cast|hasn't cast)) (?:both )?" + QUANTITY + r"(.*?spells?) this turn")
def c_cast_this_turn(m, c):
    who = {"you": "you", "an opponent": "opponent", "a player": "any"}[m[1]]
    q = quantity(m["q"])
    if who != "you" and q != (">=", 1):
        fail("condition", m[0])
    other = m["q"] == "another"
    if other and not c.spell or " and " in m[4]:
        fail("condition", m[0])
    f = all_of([exact_noun(m[4], "stack", c=c)] + (["other"] if other else []))
    w = {"who": who} if who != "you" else {}
    if f != "any":
        w["what"] = f
    r = compare(happened({"casts_spell": w}), *q)
    return none(r) if m[2] else r


@rule(r"you(?:'ve| have)? (gained|lost|gained or lost) (?:(" + N + r") or more )?life this turn")
def c_life_changed(m, c):
    names = [{"gained": "gains_life", "lost": "loses_life"}[w] for w in m[1].split(" or ")]
    if m[2] and len(names) > 1:
        fail("condition", m[0])
    cs = [at_least(total({n: "you"}), number(m[2] or "one")) for n in names]
    return cs[0] if len(cs) == 1 else {"any_of": cs}


@rule(r"an opponent (?:has )?lost life this turn")
def c_opponent_lost(m, c):
    return at_least(happened({"loses_life": "opponent"}), 1)


@rule(r"(an opponent|you|a player) (?:was|were|has been|have been) dealt (combat )?damage this turn")
def c_was_hit(m, c):
    w = {"source": "any", "to": {"an opponent": "opponent", "you": "you", "a player": "player"}[m[1]]}
    if m[2]:
        w["combat_only"] = True
    return at_least(happened({"deals_damage": w}), 1)


@rule(r"you(?:'ve| have)? (drew|drawn|discarded) " + QUANTITY + r"cards? this turn")
def c_drew(m, c):
    return often({"discards" if m[1] == "discarded" else "draws": "you"}, m["q"])


@rule(r"you(?:'ve| have)? sacrificed " + QUANTITY + r"(.+?) this turn")
def c_sacrificed(m, c):
    f = exact_noun(m[2], c=c)
    return often({"sacrifices": {"what": f} if f != "any" else {}}, m["q"])


@rule(r"an opponent searched their library this turn")
def c_they_searched(m, c):
    return at_least(happened({"searches_library": "opponent"}), 1)


@rule(r"you(?:'ve| have)? (committed a crime|surveilled|scried|descended|played a land) this turn")
def c_did(m, c):
    t = {"committed a crime": {"commits_crime": "you"}, "surveilled": {"surveils": "you"}, "scried": {"scries": "you"}, "played a land": {"plays_land": {}},
         "descended": {"moves": {"what": {"all": [PERMANENT_TYPES, {"not": "token"}, {"owner": "you"}]}, "to": "graveyard"}}}[m[1]]
    return at_least(happened(t), 1)


@rule(QUANTITY + r"(.*?cards?) (left your graveyard|(?:was|were) put into your graveyard(?: from anywhere)?) this turn")
def c_graveyard_moved(m, c):
    f = all_of([exact_noun(m[2], "graveyard", c=c), {"not": "token"}, {"owner": "you"}])
    return often({"moves": {"what": f, **({"from": "graveyard"} if "left" in m[3] else {"to": "graveyard"})}}, m["q"])


@rule(QUANTITY + r"(.+?) (?:is|are) (attacking (?:you|one of your opponents|an opponent|that player)(?: or (?:a )?planeswalkers? (?:you|they) controls?)?)")
def c_attacking(m, c):
    f = exact_noun(("another " if m["q"] == "another" else "") + m[2] + " " + m[3], c=c)
    return compare({"count": f}, *quantity(m["q"]))


DID = {"attacked": {"attacks": "this"}, "blocked": {"blocks": "this"}, "attack": {"attacks": "this"}, "block": {"blocks": "this"},
       "entered": {"enters": "this"}, "entered the battlefield": {"enters": "this"}, "enter the battlefield": {"enters": "this"},
       "was dealt damage": {"is_dealt_damage": "this"}, "dealt damage to an opponent": {"deals_damage": {"source": "this", "to": "opponent"}},
       "dealt combat damage to a player": {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
       "deal damage to an opponent": {"deals_damage": {"source": "this", "to": "opponent"}}}


@rule(r"(?:~|it) (didn't )?(.+?)(?: or (attacked|blocked|block))? this turn")
def c_this_did(m, c):
    if m[0].startswith("it") and c.it != "this" or m[2] not in DID or m[2] == "attack" and not m[1]:
        fail("condition", m[0])
    cs = [at_least(happened(DID[w]), 1) for w in (m[2], m[3]) if w]
    r = cs[0] if len(cs) == 1 else {"any_of": cs}
    return none(r) if m[1] else r


@rule(r"it entered this turn")
def c_it_entered(m, c):
    return {"matches": [known("it", c), {"this_turn": {"enters": "any"}}]}
