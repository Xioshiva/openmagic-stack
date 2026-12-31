"""Small groups of wordings that have no other place."""
import re

import conditions
import costs
import effects as fx
import itself
import phrases
import statics
import triggers
import words
from phrases import N, fail, known, objects
from triggers import event
from words import any_of, exact_noun

# ---- Plainer words for the same ----

PLAIN = [
    (r"(arget \w+) deals damage to itself equal to its power", r"\1 deals damage equal to its power to itself"),
    (r"(?<=\bto )the creature's controller", "that creature's controller"),
    (r"(that's|that are) an? ([A-Z]\w+) or an? (?=[A-Z])", r"\1 a \2 or "),
    (r"[Ww]hen you pay this cost one or more times, ", "When you do, "),
    (r"(?<=a source deals damage to ~, )that source's controller", "that player"),
    (r"(?<=other target )artifacts, creatures, and/or enchantments", "artifacts, creatures, or enchantments"),
    (r"exile up to that many target instant and/or sorcery cards", "exile up to that many target instant or sorcery cards"),
    (r"If you cast a spell this way, mana of any type can be spent to cast it", "Mana of any type can be spent to cast those spells"),
]


def plainer(t):
    for old, new in PLAIN:
        t = re.sub(old, new, t)
    return t


words.SUFFIXES.append((re.compile(r"(?:that's|that are) an? ([a-z-]+) or ([a-z-]+)(?=$|[ ,.])"),
                       lambda m, c: any_of([words.known_type(m[1]), words.known_type(m[2])])))


# ---- Events ----

TOGETHER = {"one_or_more": True}


@triggers.rule(r"(you|a player|an opponent) attacks? (a player|you|one of your opponents)")
def e_attacks_somebody(m):
    """Once for each player who is attacked."""
    by = {"you": {"controller": "you"}, "a player": "any", "an opponent": {"controller": "opponent"}}[m[1]]
    whom = {"a player": "any", "you": "you", "one of your opponents": "opponent"}[m[2]]
    if m[1] != "a player" and m[1] == m[2]:
        fail("trigger", m[0])
    about = {"it": None, "they": "that_player" if whom != "you" else None, "amount": True}
    return event({"attacks_player": {"what": by, "whom": whom}}, about, **TOGETHER)


@triggers.rule(r"(a player|an opponent) attacks")
def e_somebody_attacks(m):
    who = {"a player": "any", "an opponent": "opponent"}[m[1]]
    return event({"attack_with": {"who": who}}, {"it": None, "they": "that_player", "amount": True})


@triggers.rule(r"a source (an opponent controls )?deals (combat |noncombat )?damage to ~")
def e_source_hits(m):
    """Each source counts for itself, and "that source" is what hit."""
    w = {"what": "this", "source": True}
    if m[1]:
        w["by"] = {"controller": "opponent"}
    if m[2]:
        w[m[2].strip() + "_only"] = True
    return event({"is_dealt": w}, {"it": "that", "they": {"controller_of": "that"}, "amount": True})


# ---- Numbers ----

@phrases.NUMBERS.append
def its_colors(t, c):
    if t == "of its colors" and c.it is not None:
        return {"kinds": {"of": c.it, "what": "color"}}
    return None


@phrases.NUMBERS.append
def in_two_zones(t, c):
    """ "the total number of instant and sorcery cards you own in exile and in your graveyard" """
    m = re.fullmatch(r"(?:the )?(?:total )?(?:number of )?(.+? cards?) you own in exile and in your graveyard", t)
    if not m:
        return None
    f = exact_noun(m[1].replace(" and ", " or "), "graveyard", c=c)
    return {"plus": [{"count_sel": {"cards_in": {"zone": z, "who": "you", "filter": f}}} for z in ("exile", "graveyard")]}


@phrases.NUMBERS.append
def paid_times(t, c):
    """ "Pay {1}{W} any number of times": X is how often."""
    return "x" if c.times and t == "that many" else None


# ---- What somebody does ----

@fx.rule(r"(~|it|that card|target .+?)'s owner shuffles it into their library")
def r_owner_shuffles(m, c, p):
    s = objects(m[1], c)
    c.moved, c.it = None, None
    return [{"shuffle_into_library": s}]


@fx.rule(r"its owner shuffles it into their library")
def r_its_owner_shuffles(m, c, p):
    s = known("it", c)
    c.moved, c.it = None, None
    return [{"shuffle_into_library": s}]


@fx.rule(r"(target .+?|~|it|that creature) deals damage equal to twice its power to (.+)")
def r_twice_its_power(m, c, p):
    a = objects(m[1], c)
    b = phrases.recipient(m[2], c)
    c.it = None
    return [{"damage": {"amount": {"times": [2, {"power_of": a}]}, "to": r, "from": a}} for r in phrases.all_hit(b)]


@phrases.GROUPS.append
def and_its_kin(t, c):
    """ "enchanted creature and other creatures that share a creature type with it" """
    m = re.fullmatch(r"(it|enchanted creature|equipped creature|that creature) and other (.+? that share a (?:creature type|color) with it)(?: each)?", t)
    if not m:
        return None
    s = known(m[1], c)
    c.it, c.moved = s, None
    others = {"except": [{"each": exact_noun(m[2], c=c)}, s]}
    c.it = None
    return {"together": [s, others]}


# ---- Costs ----

@costs.part(r"pay ((?:\{[^{}]+\})+) any number of times")
def p_any_number_of_times(m, c):
    c.times = True
    return [{"mana_x_times": costs.check_mana(m[1].upper())}, "nonzero_x"]


@costs.part(r"pay its mana cost")
def p_own_mana_cost(m, c):
    """The cost of the permanent that has the ability."""
    return {"its_mana": {}} if c.it == "this" else fail("cost", m[0])


# ---- Lines ----

@statics.rule(r"activated abilities of sources with the chosen name can't be activated( unless they're mana abilities)?")
def s_named_sources(m, c, p):
    w = {"what": words.chosen("name"), "cards": True}
    if not m[1]:
        w["mana"] = True
    return [{"rules_for": {"who": "each_player", "rules": [{"cant_activate": w}]}}]


@statics.rule(r"if a spell or ability an opponent controls causes you to discard ~, put it onto the battlefield"
              r"(?: with (" + N + r") (\S+) counters? on it)? instead of putting it into your graveyard")
def s_better_not_discarded(m, c, p):
    e = {"what": "this", "to": "battlefield", "discarded": True, "by": "opponent"}
    if m[1]:
        e["counters"] = {words.counter_kind(m[2], m[0]): words.number(m[1])}
    return [{"instead_of_graveyard": e}]


HERE = r"~ is in the command zone or on the battlefield"


@itself.rule(r"((?:when|whenever|at) .+?), if " + HERE + r", (.+)")
def i_eminent_trigger(conv, m, d, c):
    """Eminence: the ability works in both zones (rule 207.2c is only the word)."""
    # It is asked again as the ability resolves (rule 603.4).
    here = {"at_least": [{"count": {"is": "this"}}, 1]}
    there = {"at_least": [{"count_sel": {"cards_in": {"zone": "command", "who": "you", "filter": {"is": "this"}}}}, 1]}
    for a in conv.triggered(f"{m[1]}, {m[2]}."):
        t = a["triggered"]
        if "from" in t or "if" in t:
            fail("trigger", m[0])
        d["abilities"] += [{"triggered": {**t, "if": here}}, {"triggered": {**t, "from": "command", "if": there}}]


@itself.rule(r"as long as " + HERE + r", (.+)")
def i_eminent_static(conv, m, d, c):
    for a in conv.static(m[1]):
        d["abilities"] += [a, {"in": {"zone": "command", "ability": a}}]
