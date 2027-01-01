"""What stands after "if", "as long as" and "only if"."""
import json
import re

from phrases import KIND, N, EVERY_COLOR, count, fail, group, happened, known, player, total, value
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
    return v if n == 0 else v + n if isinstance(v, int) else {"plus": [v, n]}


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
            found = f(m, c)
            kinds = re.findall(r'"kind": "([^"]+)"', json.dumps(found))
            if len(kinds) == 1:
                c.lately = kinds[0]
            return found
        except Unsupported as e:
            why = why or e
            c.targets[:] = saved[0]
            c.it, c.they, c.moved = saved[1:]
    # "A and B", "A or B": both sides have to be understood.
    for word, how in ((" or if ", "any_of"), (" and if ", "all"), (" or ", "any_of"), (" and ", "all")):
        for m in re.finditer(word, t):
            try:
                a, b = condition(t[:m.start()], c), condition(t[m.end():], c)
                return {how: [a, b]}
            except Unsupported:
                continue
    raise why or Unsupported("condition: " + t)


# ---- Numbers of things ----

QUANTITY = (r"(?P<q>an?|another|no|at least " + N + r"|exactly " + N + r"|" + N + r" or (?:more|fewer|less)|(?:fewer|more) than " + N + r"|" + N + r") ")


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
    if w[0] == "more":
        return ">=", number(w[2]) + 1
    if len(w) == 1:
        return "==", number(q)
    return ">=" if w[2] == "more" else "<=", number(w[0])


PLAYER = r"(?P<who>you|target opponent|target player|your team|an opponent|any opponent|a player|any player|no opponent|no player|each opponent|each player|that player|they|defending player|that opponent|the active player|enchanted player)"


def players(who, c, f):
    """`f` of a player selector for "you", "an opponent" ..."""
    if who in ("you", "your team"):
        return f("you")
    if who.startswith("target "):
        return f(player(who, c))
    group = "each_player" if who.endswith(" player") and who.split()[0] in ("a", "any", "no", "each") else "each_opponent"
    if who.split()[0] in ("an", "a", "any"):
        return {"any_player": [group, f("that_player")]}
    if who.split()[0] == "no":
        return none({"any_player": [group, f("that_player")]})
    if who.split()[0] == "each":
        return none({"any_player": [group, none(f("that_player"))]})
    if who == "enchanted player":
        return f(player(who, c))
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
            if m["who"] == "you" and q[5] in ("an opponent", "each opponent"):
                r = at_least(has("that_player", f), plus(has("you", f), by))
                return {"any_player": ["each_opponent", r]} if q[5][:2] == "an" else none({"any_player": ["each_opponent", none(r)]})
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
    if other in ("you", "that player") and a != "you":
        b = "you" if other == "you" else c.they or fail("player", other)
        if a == b:
            # "No opponent has more life than that player", who is attacked.
            b = {"defending": "this"} if c.event_word == "attacks" else fail("player", other)
        return at_least(v(a), plus(v(b), by))
    if other == "each other player" and a != "you" and by == 1:
        # Nobody else has as many.
        return none(at_least({"count_sel": {"players_who": ["each_player", at_least(v("whom"), v(a))]}}, 2))
    if a != "you":
        fail("condition", "more than " + other)
    if other == "that player":
        # Only the one who is meant, not everybody else.
        return at_least(v(a), plus(v(c.they or fail("player", other)), by))
    if other == "an opponent":
        return {"any_player": ["each_opponent", at_least(v("you"), plus(v("that_player"), by))]}
    return none({"any_player": ["each_opponent", none(at_least(v("you"), plus(v("that_player"), by)))]})


@rule(r"your opponents control " + QUANTITY + r"(.+)")
def c_opponents_control(m, c):
    f = all_of([exact_noun(m[2], c=c), {"controller": "opponent"}])
    return compare({"count": f}, *quantity(m["q"]))


@rule(PLAYER + r" (?:has|have|had) " + QUANTITY + r"(?P<what>life|cards? in (?:your |their )?hand|poison counters?|cards? in (?:your|their) library|"
      r"opponents|(?:.+ )?cards? in (?:your|their) graveyard|.+ cards? in hand)")
def c_has(m, c):
    what, (op, n) = m["what"], quantity(m["q"])
    if what == "opponents":
        return compare({"count_sel": "each_opponent"}, op, n) if m["who"] == "you" else fail("condition", m[0])
    return players(m["who"], c, lambda s: compare(amount(what, s, c), op, n))


def amount(what, s, c):
    if what == "life":
        return {"life_of": s}
    if re.fullmatch(r"cards? in (?:your |their )?hand", what):
        return {"hand_size_of": s}
    if "hand" in what:
        return {"count_sel": {"cards_in": {"zone": "hand", "who": s, "filter": exact_noun(re.sub(r" in hand$", "", what), "graveyard", c=c)}}}
    if "poison" in what:
        return {"poison_of": s}
    zone = "library" if "library" in what else "graveyard"
    f = exact_noun(re.sub(r" in (?:your|their) \w+$", "", what), "graveyard", c=c)
    return {"count_sel": {"cards_in": {"zone": zone, "who": s, "filter": f}}}


@rule(PLAYER + r" (?:has|have) exactly (" + N + ") or (" + N + ") cards in hand")
def c_exactly_or(m, c):
    return players(m["who"], c, lambda s: {"any_of": [compare({"hand_size_of": s}, "==", number(n)) for n in (m[2], m[3])]})


@rule(r"(?:(your|a) library has " + QUANTITY + r"cards? in it|there are no cards in your library)")
def c_library(m, c):
    many = lambda s: {"count_sel": {"cards_in": {"zone": "library", "who": s}}}
    return players("you" if m[1] != "a" else "a player", c, lambda s: compare(many(s), *quantity(m["q"] or "no")))


@rule(PLAYER + r" (?:has|have) (?:at least )?(?:(" + N + r") )?fewer (life|cards in hand|(?:[a-z]+ )?cards in (?:your|their) graveyard) than you")
def c_has_fewer(m, c):
    return players(m["who"], c, lambda s: at_least(amount(m[3], "you", c), plus(amount(m[3], s, c), number(m[2]) if m[2] else 1)))


@rule(r"all (.+?) (?:on the battlefield )?are (?!tapped|untapped)(.+)")
def c_all_are(m, c):
    """ "All lands on the battlefield are Islands." """
    c.it, c.moved = {"each": exact_noun(m[1], c=c)}, None
    return none(at_least({"count": all_of([exact_noun(m[1], c=c), {"not": exact_noun(m[2], c=c)}])}, 1))


@rule(PLAYER + r" (?:has|have) (?:(?:at least )?(" + N + r")(?: or)? )?more (life|cards in hand|cards in (?:your|their) graveyard) than (you|each opponent|any opponent|each other player|an opponent|that player)")
def c_has_more(m, c):
    return players(m["who"], c, lambda s: more(lambda p: amount(m[3], p, c), s, m[4], c, number(m[2]) if m[2] else 1))


@rule(r"your life total is (" + N + r") or (less|more|greater)")
def c_life(m, c):
    return compare({"life_of": "you"}, "<=" if m[1 + 1] == "less" else ">=", number(m[1]))


@rule(r"your life total is (less than(?: or equal to)?|greater than(?: or equal to)?|equal to) (.+)")
def c_life_total(m, c):
    op, n = THAN[m[1]]
    return compare({"life_of": "you"}, op, plus(value(m[2], c), n))


@rule(r"you have at least (" + N + r") life more than your starting life total")
def c_more_than_at_first(m, c):
    return at_least({"life_of": "you"}, {"plus": ["starting_life", number(m[1])]})


@rule(PLAYER + r" (?:has|have) less life than (you|that player|an opponent|each opponent)")
def c_less_life(m, c):
    if m[2].endswith(" opponent"):
        # Somebody has more, or everybody has.
        if m["who"] != "you":
            fail("condition", m[0])
        more_of = at_least({"life_of": "that_player"}, plus({"life_of": "you"}, 1))
        return {"any_player": ["each_opponent", more_of]} if m[2][:2] == "an" else none({"any_player": ["each_opponent", none(more_of)]})
    other = "you" if m[2] == "you" else c.they or fail("player", m[0])
    return players(m["who"], c, lambda s: at_least({"life_of": other}, plus({"life_of": s}, 1)))


@rule(PLAYER + r" (?:is|are) poisoned")
def c_poisoned(m, c):
    return players(m["who"], c, lambda s: at_least({"poison_of": s}, 1))


@rule(r"(?:an opponent's|(a)|(your)) (graveyard|library) has " + QUANTITY + r"cards? in it")
def c_zone_has(m, c):
    in_it = lambda s: compare({"count_sel": {"cards_in": {"zone": m[3], "who": s}}}, *quantity(m["q"]))
    return in_it("you") if m[2] else {"any_player": ["each_player" if m[1] else "each_opponent", in_it("that_player")]}


@rule(r"there(?: is|'s| are) " + QUANTITY + r"(.+?) on the battlefield|" + QUANTITY.replace("<q>", "<p>") + r"(.+?) (?:is|are) on the battlefield")
def c_on_battlefield(m, c):
    q, what = (m["q"], m[2]) if m["q"] else (m["p"], m[4])
    return compare({"count": exact_noun(("another " if q == "another" else "") + what, c=c)}, *quantity(q))


@rule(QUANTITY + r"(.+?) (?:is|are) attacking")
def c_attacking(m, c):
    return compare({"count": all_of([exact_noun(m[2], c=c), "attacking"])}, *quantity(m["q"]))


@rule(r"(?:there(?: is|'s| are) )?" + QUANTITY + r"(.*?cards?(?: with [a-z ]+?)?)(?: is| are)? (?:total )?in (your|a|all|that player's|an opponent's) graveyards?")
def c_in_graveyard(m, c):
    f = exact_noun(m[2], "graveyard", c=c)
    if m[3] in ("a", "an opponent's") and quantity(m["q"]) != (">=", 1):
        fail("condition", m[0])
    who = {"your": "you", "a": "each_player", "all": "each_player", "an opponent's": "each_opponent"}.get(m[3], c.they) or fail("player", m[0])
    return compare({"count_sel": {"cards_in": {"zone": "graveyard", "who": who, "filter": f}}}, *quantity(m["q"]))


@rule(r"you have a full party")
def c_party(m, c):
    return at_least({"party": "you"}, 4)


@rule(r"there are (five) (colors|basic land types) among (.+)|there are (" + N + r") or more (card types|colors|basic land types|mana values|different mana values|different powers) among (.+)")
def c_kinds(m, c):
    n, kind, of = m[1] or m[4], m[2] or m[5], m[3] or m[6]
    what = kind.replace("different ", "")[:-1].replace(" ", "_")
    return at_least({"kinds": {"of": group(of, c), "what": what}}, number(n))


@rule(r"your devotion to (.+?) is (" + N + r") or greater")
def c_devoted(m, c):
    return at_least(value("your devotion to " + m[1], c), number(m[2]))


@rule(r"your devotion to (.+?) is (less than|greater than or equal to|greater than) (" + N + ")")
def c_devotion(m, c):
    v, n = value("your devotion to " + m[1], c), number(m[3])
    return none(at_least(v, n)) if m[2] == "less than" else at_least(v, n + (m[2] == "greater than"))


@rule(r"(.+?) (?:have|has) total (power|toughness) (" + N + ") or greater")
def c_total(m, c):
    return at_least({m[2] + "_of": group(m[1], c)}, number(m[3]))


@rule(r"the top card of your library is (?:an? (.+)|(\w+))")
def c_top(m, c):
    if m[2] and m[2] not in COLORS:
        fail("condition", m[0])
    return {"matches": [{"top_cards": {}}, {"color": COLORS[m[2]]} if m[2] else exact_noun(m[1], "library", c=c)]}


@rule(r"(?:there are|you control) (.+?) with total (power|toughness|mana value) (" + N + r") or greater")
def c_together(m, c):
    f = exact_noun(m[1], c=c)
    if m[0].startswith("you"):
        f = all_of([f, {"controller": "you"}])
    return at_least({m[2].replace(" ", "_") + "_of": {"each": f}}, number(m[3]))


@rule(r"(you|that player|defending player) controls? the (.+?) with the (?:greatest|highest) (power|toughness|mana value)(?: or tied for the (?:greatest|highest) (?:power|toughness|mana value))?")
def c_controls_greatest(m, c):
    f, what = exact_noun(m[2], c=c), m[3].replace(" ", "_")
    most = lambda s: {"greatest": {"of": s, "what": what}}

    def has_it(s):
        theirs = all_of([f, {"controller": "you"} if s == "you" else {"controlled_by": s}])
        return both(at_least({"count": theirs}, 1), at_least(most({"each": theirs}), most({"each": f})))
    return players(m[1], c, has_it)


@rule(r"it has the greatest (power|toughness) or is tied for greatest (?:power|toughness) among creatures on the battlefield")
def c_is_greatest(m, c):
    return at_least({m[1] + "_of": known("it", c)}, {"greatest": {"of": {"each": {"type": "creature"}}, "what": m[1]}})


@rule(r"it's attacking the player with the most life or tied for most life")
def c_attacks_leader(m, c):
    if c.it != "this":
        fail("condition", m[0])
    # Not if it attacks a planeswalker of that player.
    most = {"players_who": ["each_player", at_least({"life_of": "whom"}, {"greatest": {"of": "each_player", "what": "life"}})]}
    return {"matches": ["this", {"attacking_player": most}]}


@rule(r"you're the defending player")
def c_defending(m, c):
    if c.event != "that" or not (c.event_word == "attacks" or '"attacks"' in json.dumps(c.when)):
        fail("condition", m[0])
    return {"matches": ["that", {"attacking_near": "you"}]}


@rule(PLAYER + r" owns? " + QUANTITY + r"(.*?cards?) in exile( that has an adventure)?")
def c_owns_exiled(m, c):
    f = exact_noun(m[3], "exile", c=c)
    if m[4]:
        fail("condition", m[0])
    return players(m["who"], c, lambda s: compare({"count_sel": {"cards_in": {"zone": "exile", "who": s, "filter": f}}}, *quantity(m["q"])))


@rule(r"((?:the|your) .+) is (" + N + r") or (greater|less|more|fewer)")
def c_number_is(m, c):
    return compare(value(m[1], c), ">=" if m[3] in ("greater", "more") else "<=", number(m[2]))


@rule(r"x is (" + N + ")")
def c_x_is(m, c):
    return compare(value("x", c), "==", number(m[1]))


@rule(r"x is (less than(?: or equal to)?|greater than(?: or equal to)?) (.+)")
def c_x_than(m, c):
    op, n = THAN[m[1]]
    return compare(value("x", c), op, plus(value(m[2], c), n))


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
COMBAT = {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]}


@rule(r"it(?:'s| is) (?:(your )combat phase|combat)")
def c_combat_phase(m, c):
    return {"all": ["your_turn", COMBAT]} if m[1] else COMBAT


@rule(r"it(?:'s| is) the first (combat phase|end step) of (the|your) turn")
def c_first_phase(m, c):
    so_far = happened({"step_begins": {"step": "begin_combat" if "combat" in m[1] else "end", "whose": "any"}})
    r = compare(so_far, "<=", 1)
    return both("your_turn", r) if m[2] == "your" else r


@rule(r"it(?:'s| is) your (first|first or second|first, second, or third) turns? of the game")
def c_early_turn(m, c):
    n = {"first": 1, "first or second": 2}.get(m[1], 3)
    return {"all": ["your_turn", compare({"tally": {"of": "turns"}}, "<=", n)]}


@rule(r"it(?:'s| is) your main phase|it isn't (your) main phase|you cast (?:~|it|this spell) during your main phase")
def c_main_phase(m, c):
    r = {"all": ["your_turn", MAIN]}
    if "cast" in m[0]:
        return as_cast(r, c)  # a copy was never cast
    return none(r) if m[1] else r


def as_cast(cond, c):
    """What the spell has to remember from the moment when it was cast."""
    if c.notes is None or c.it not in (None, "this") and not c.spell:
        fail("as cast", str(cond))
    if cond not in c.notes:
        c.notes.append(cond)
    return {"as_cast": c.notes.index(cond)}


@rule(r"(?:you revealed (an? .+? card) or )?(?:you )?controlled (.+?) as you cast ~")
def c_as_cast(m, c):
    r = as_cast(condition("you control " + m[2], c), c)
    # The card was shown as an additional cost.
    return {"any_of": [{"paid": "additional"}, r]} if m[1] else r


@rule(r"it was the (first|second|third) spell you cast this turn")
def c_was_nth(m, c):
    if c.it != "this" or c.about_spell:
        fail("condition", m[0])
    n = {"first": 0, "second": 1, "third": 2}[m[1]]
    return as_cast(compare(happened({"casts_spell": {}}), "==", n), c)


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
    if m[1] == "it" and isinstance(c.it, dict) and "target" in c.it and "spell" in c.targets[c.it["target"]]["what"]:
        r = {"matches": [c.it, {"paid": "kicker"}]}  # "Counter target spell if it was kicked."
        return none(r) if m[2] else r
    itself(c, m[0])
    return none("kicked") if m[2] else "kicked"


@rule(r"(?:it|~|this spell) was kicked (?:with its (\{.+\}) kicker|twice)")
def c_kicked_with(m, c):
    itself(c, m[0])
    return {"paid": "kicker " + m[1].upper()} if m[1] else at_least({"times_paid": "kicker"}, 2)


@rule(r"(?:it|~|this spell) was cast using teamwork")
def c_teamwork(m, c):
    itself(c, m[0])
    return {"paid": "teamwork"}


@rule(r"the gift was(n't)? promised")
def c_gift(m, c):
    return none({"paid": "gift"}) if m[1] else {"paid": "gift"}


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
    # A copy of an escaped spell was not cast (rule 702.138b).
    return {"all": [{"cast_as": "escape"}, "was_cast"]}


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


# ---- Objects ----

THING = (r"(?P<it>~|it|he|she|that (?:creature|permanent|card|land|spell|artifact|enchantment|token)|enchanted (?:creature|permanent|land|artifact)|equipped creature|"
         r"the sacrificed (?:creature|permanent|artifact)|the discarded card|the exiled card|the (?:creature|card|spell|permanent|token)|that target)")


def about(m, c):
    if c.last == "tokens" and m["it"] == "it" and re.match(r"it was an? \w+ card$", m[0]):
        fail("unclear", m[0])
    s = known({"he": "it", "she": "it", "that target": "it", "the spell": "that spell"}.get(m["it"], m["it"]), c)
    if s in ("this", "host") and s != c.it:
        c.it, c.moved = s, None
    return s


def quality(p, c):
    """ "tapped", "a Human", "red or green" -> filter """
    if p in ("tapped", "untapped", "attacking", "blocking", "legendary", "colorless", "multicolored", "monocolored", "equipped", "enchanted",
             "modified", "historic", "nonbasic", "a token", "goaded", "snow") or p in COLORS:
        return word_filter(p.replace("a token", "token"))
    if p in ("saddled", "monstrous", "renowned", "suspected", "prepared"):
        return {"marked": p}
    if p in ("face down", "face up"):
        return "face_down" if "down" in p else none("face_down")
    if p == "on the battlefield":
        return "on_battlefield"
    if p in ("all colors", "all five colors"):
        return {"all": [{"color": x} for x in COLORS.values()]}
    if p == "attacking alone":
        return "attacking"
    if p == "exiled with ~":
        return "exiled_with_this"
    m = re.fullmatch(r"(\w+) (?:or|and/or) (\w+)", p)
    if m and word_filter(m[1]) and word_filter(m[2]):
        return any_of([word_filter(m[1]), word_filter(m[2])])
    if re.match(r"an? ", p):
        parts = re.split(r" or an? ", re.sub(r"^an? ", "", p))
        return any_of([exact_noun(x, "graveyard" if "card" in x else "battlefield", c=c) for x in parts])
    fail("condition", p)


@rule(THING + r"(?: is|'s|'re| was|( isn't| wasn't)) (not )?(.+)")
def c_is(m, c):
    if m[4] == "cast" or m[4] == "on the battlefield" and m["it"] != "~":
        fail("condition", m[0])
    if c.pool and "card" in m[4] and m["it"] in ("it", "that card") and c.it in ("last", None) and not c.targets \
            and c.pool["zone"] == "library" and "each_" not in str(c.pool["who"]) and not c.pool["rest"] and c.last is not c.pool["mark"]:
        # Still about the card that was turned over, whatever happened since.
        c.it, c.moved = "picked", None
    f = quality(m[4], c)
    s = about(m, c)
    if m[4].endswith(" card") and (s == "that" and c.event_word == "face-down dies"
                                   or isinstance(s, dict) and "target" in s and '"face_down"' in json.dumps(c.targets[s["target"]])):
        # The card, not the face-down permanent.
        kinds = f.get("any_of", [f]) if isinstance(f, dict) else [f]
        if not all(isinstance(k, dict) and [*k] == ["type"] for k in kinds):
            fail("condition", m[0])
        f = any_of([{"card_type": k["type"]} for k in kinds])
    r = {"matches": [s, f]}
    if m[4] == "attacking alone":
        r = both(r, compare({"count": "attacking"}, "==", 1))
    return none(r) if m[2] or m[3] else r


@rule(r"they(?:'re| were| are) (not )?(.+)")
def c_they_are(m, c):
    """About a card with several persons in its name."""
    if c.it != "this":
        fail("condition", m[0])
    r = {"matches": ["this", quality(m[2], c)]}
    return none(r) if m[1] else r


@rule(r"you controlled (it|that (?:creature|permanent|artifact|enchantment|land|spell))")
def c_you_controlled(m, c):
    s = known(m[1], c)
    if s == "last" and c.targets:
        fail("unclear", m[0])
    return {"matches": [s, {"controller": "you"}]}


@rule(r"another player controls (enchanted (?:creature|permanent)|it|that (?:creature|permanent))")
def c_another_controls(m, c):
    return {"matches": [known(m[1], c), {"controller": "opponent"}]}


@rule(r"tribute wasn't paid")
def c_tribute(m, c):
    return none({"matches": ["this", {"marked": "tribute"}]})


@rule(r"(?:there (?:is|are) )?(" + N + r" or more |an? )?(.*?cards?) (?:(?:is|are) )?exiled with (?:~|it)|there are cards exiled with ~")
def c_exiled_with(m, c):
    if m[0].endswith("it") and c.it != "this":
        fail("unclear", m[0])
    f = all_of([exact_noun(m[2] or "card", "exile", c=c), "exiled_with_this"])
    return compare({"count_sel": {"cards_in": {"zone": "exile", "who": "each_player", "filter": f}}}, *quantity((m[1] or "one or more").strip()))


@rule(r"(an?) (card exiled with (?:~|it)|creature card in your graveyard|creature you control|exiled creature card with an? \w+ counter on it) (?:has|is) (.+)")
def c_one_of_them(m, c):
    if m[2].endswith("exiled with it") and c.it != "this":
        fail("unclear", m[0])
    kw = re.fullmatch(KW_OR_NAME, m[3])
    f = with_keyword(m[3]) if kw else quality(m[3], c)
    q = re.fullmatch(r"exiled creature card with an? (\w+) counter on it", m[2])
    if q:
        f = all_of([{"type": "creature"}, {"has_counter": counter_kind(q[1], m[0])}, f])
        s = {"cards_in": {"zone": "exile", "who": "each_player", "filter": f}}
    elif "exiled" in m[2]:
        s = {"cards_in": {"zone": "exile", "who": "each_player", "filter": all_of([f, "exiled_with_this"])}}
    elif "graveyard" in m[2]:
        s = {"cards_in": {"zone": "graveyard", "who": "you", "filter": all_of([{"type": "creature"}, f])}}
    else:
        s = {"each": all_of([{"type": "creature"}, {"controller": "you"}, f])}
    return at_least({"count_sel": s}, 1)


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


@rule(THING + r" (?:has|had) (?:" + KIND + r" )?counters on it")
def c_any_counters(m, c):
    if m[2]:
        return at_least({"counters_on": {"on": about(m, c), "kind": counter_kind(m[2], m[0])}}, 1)
    return {"matches": [about(m, c), "has_counters"]}


@rule(r"an? (.+?) has an? " + KIND + r" counter on it")
def c_someone_has(m, c):
    return at_least({"count": all_of([exact_noun(m[1], c=c), {"has_counter": counter_kind(m[2], m[0])}])}, 1)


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


@rule(r"its (power|toughness|mana value) is (odd|even)")
def c_odd(m, c):
    v = {m[1].replace(" ", "_") + "_of": known("it", c)}
    odd = at_least({"half": {"of": v, "rounded_up": True}}, plus({"half": {"of": v}}, 1))
    return odd if m[2] == "odd" else none(odd)


SIZE = (r"(?P<s1>power|toughness|mana value)(?: or (?P<s2>toughness))?")
THAN = {"less than": ("<=", -1), "equal to or less than": ("<=", 0), "equal to or greater than": (">=", 0), "greater than": (">=", 1), "less than or equal to": ("<=", 0), "greater than or equal to": (">=", 0),
        "equal to": ("==", 0)}


def sizes(m, s, c, op, v):
    ws = [w.replace(" ", "_") for w in (m["s1"], m["s2"]) if w]
    r = [compare({w + "_of": s}, op, v(w)) for w in ws]
    return r[0] if len(r) == 1 else {"any_of": r}


@rule(r"(?:its|(?P<it>" + THING[7:-1] + r")'s) " + SIZE + r" (?:is|was) (less than(?: or equal to)?|greater than(?: or equal to)?|equal to(?: or (?:less|greater) than)?) (?P<v>.+)")
def c_size(m, c):
    s = known(m["it"] or "it", c)
    if m["it"]:
        c.it = s  # "... is greater than its power, it ..."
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


@rule(THING + r" (?:has|had) (?:exactly (" + N + ")|(" + N + ") or fewer) " + KIND + r" counters? on it")
def c_exactly(m, c):
    return compare({"counters_on": {"on": about(m, c), "kind": counter_kind(m[4], m[0])}}, "==" if m[2] else "<=", number(m[2] or m[3]))


@rule(r"that player is you")
def c_you(m, c):
    return none(at_least({"count_sel": {"except": [c.they or fail("player", m[0]), "you"]}}, 1))


@rule(r"(?:you control (it|that creature|that permanent)|(it|that creature|that permanent) entered under your control)")
def c_you_control_it(m, c):
    return {"matches": [known(m[1] or m[2], c), {"controller": "you"}]}
