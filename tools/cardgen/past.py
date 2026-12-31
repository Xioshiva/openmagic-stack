"""Numbers about what happened this turn: "for each creature that died under your
control this turn", "the number of cards that player has drawn this turn"."""
import re

import phrases
import theirs
from phrases import KIND, fail, happened, known, total
from words import SUFFIXES, all_of, counter_kind, exact_noun

COUNTS = []
YOURS, BURIED = {"controller": "you"}, {"owner": "you"}


def counted(pattern):
    def add(f):
        COUNTS.append((re.compile(pattern), f))
        return f
    return add


@phrases.NUMBERS.append
def count(t, c):
    if not re.search(r"\bthis turn\b", t) or re.match(r"(?:the|twice|half|up|where|that) |[a-z\d]+ plus |x\b", t):
        return None
    for pattern, f in COUNTS:
        m = pattern.fullmatch(t)
        r = f(m, c) if m else None
        if r is not None:
            return r
    return None


@counted(r"(.+?) (?:that |you had )(entered|enter|left)(?: the battlefield)? under your control this turn")
def n_came(m, c):
    f = all_of([exact_noun(m[1], c=c), YOURS])
    return happened({"leaves" if m[2] == "left" else "enters": f})


@counted(r"(.+?) (?:that (?:was|were) )?put into (?:(your graveyard)|a graveyard|graveyards) from the battlefield this turn")
def n_died(m, c):
    return happened({"dies": all_of([exact_noun(m[1], c=c)] + ([BURIED] if m[2] else []))})


@counted(r"(.+?) you controlled that (died|left the battlefield|dealt combat damage to a player) this turn")
def n_yours_died(m, c):
    f = all_of([exact_noun(m[1], c=c), YOURS])
    if "dealt" in m[2]:
        return {"objects_of": {"deals_damage": {"source": f, "to": "player", "combat_only": True}}}
    return happened({"dies" if m[2] == "died" else "leaves": f})


HAPPENED = {"lost life": {"loses_life": "any"}, "gained life": {"gains_life": "any"},
            "was dealt damage": {"deals_damage": {"source": "any", "to": "player"}},
            "was dealt combat damage": {"deals_damage": {"source": "any", "to": "player", "combat_only": True}}}


@counted(r"(opponents?|players?|(?:of )?your opponents) who (lost life|gained life|(?:was|were) dealt (?:combat )?damage) this turn")
def n_players(m, c):
    (name, w), = HAPPENED[m[2].replace("were", "was")].items()
    who = "any" if m[1].startswith("player") else "opponent"
    if name == "deals_damage":
        return {"players_of": {name: {**w, "to": "player" if who == "any" else who}}}
    return {"players_of": {name: who}}


@counted(r"(?:1 )?damage dealt to you this turn")
def n_damage(m, c):
    return total({"deals_damage": {"source": "any", "to": "you"}})


THEY = r"(?:they've|they|that player's|that player has|that player)"


@counted(r"cards? (?:" + THEY + r"|(target opponent|target player)) (drawn|drew|discarded) this turn")
def n_their_cards(m, c):
    w = {"discards" if m[2] == "discarded" else "draws": "any"}
    if m[1]:
        return {"happened_to": {"what": w, "who": phrases.player(m[1], c)}}
    return theirs.done_to(w, c)


@counted(r"(.*?spells?) " + THEY + r" cast this turn")
def n_their_spells(m, c):
    f = exact_noun(m[1], "stack", c=c)
    return theirs.done_to({"casts_spell": {"who": "any", **({"what": f} if f != "any" else {})}}, c)


@counted(r"(.*?spells?) you've cast (?:this turn from anywhere other than your hand|from anywhere other than your hand this turn)")
def n_from_elsewhere(m, c):
    f = all_of([exact_noun(m[1], "stack", c=c), {"not": {"cast_from": ["hand"]}}])
    return happened({"casts_spell": {"what": f}})


@counted(r"spells? you've cast this turn other than the first")
def n_after_the_first(m, c):
    return {"plus": [happened({"casts_spell": {}}), -1]}


@counted(KIND + r" counters? you've put on (.+?) this turn")
def n_counters(m, c):
    return total({"gets_counters": {"what": exact_noun(m[2].replace("under your control", "you control"), c=c), "kind": counter_kind(m[1], m[0]), "by": "you"}})


@counted(r"(.+?) you(?:'ve| have)? sacrificed this turn")
def n_sacrificed(m, c):
    f = exact_noun(m[1], c=c)
    return happened({"sacrifices": {"what": f} if f != "any" else {}})


@counted(r"(.*?tokens?) you(?:'ve| have)? created this turn")
def n_created(m, c):
    f = exact_noun(m[1], c=c)
    return happened({"creates": {"what": f} if f != "token" else {}})


@counted(r"times? (it|~) has (attacked) this turn")
def n_attacked(m, c):
    s = known(m[1], c)
    return happened({"attacks": "this" if s == "this" else {"is": s}})


# ---- What the ability triggered on: "for each 1 life you lost" ----

@phrases.NUMBERS.append
def one_each(t, c):
    m = re.fullmatch(r"1 (?:(life) (?:you|they|that player) (gained|lost)|damage (?:dealt to (?:them|you|that player|it|~)|it was dealt))", t)
    if not m or c.amount is not True:
        return None
    about = str(c.when)
    word = {"gained": "'gains_life'", "lost": "'loses_life'", None: "damage'"}[m[2]]
    return "that_much" if word in about else None


# ---- Copies: "for each other instant and sorcery spell you've cast before it this turn" ----

@counted(r"(?:other )?(.*?spells?) (?:(you've cast)|cast) before (?:it|that spell) this turn|other (.*?spells?) (you've cast) this turn")
def n_before(m, c):
    """Counted as the ability triggers; what is cast later does not matter."""
    if not isinstance(c.when, dict) or "casts_spell" not in c.when or c.locked is not None:
        return None
    f = exact_noun(m[1] or m[3], "stack", c=c)
    if m[3]:
        # Without "before it", also those in response, so it is counted later.
        me = "other" if c.when["casts_spell"].get("what") == "this" else {"not": {"is": "that"}}
        return happened({"casts_spell": {"what": all_of([f, me])}})
    w = {"what": f} if f != "any" else {}
    if not m[2]:
        w["who"] = "any"
    c.locked = {"plus": [happened({"casts_spell": w}), -1]}
    return "that_much"


@counted(r"other spells? cast this turn")
def n_others(m, c):
    """For a permanent that enters: it may have been cast itself."""
    if c.spell or c.about_spell or c.it != "this":
        return None
    return {"plus": [happened({"casts_spell": {"who": "any"}}), {"if": {"is": "was_cast", "then": -1, "else": 0}}]}


# ---- Creatures that crewed, saddled or convoked ----

DOES = {"crewed": "crews", "saddled": "saddles"}
SUFFIXES.append((re.compile(r"that (crewed|saddled) (?:it|~) this turn(?=$|[ ,.])"),
                 lambda m, c: {"this_turn": {"does": {"what": "any", "word": DOES[m[1]], "to": the_ride(c)}}}))


CONVOKED = {"is": "convoked"}
SUFFIXES.append((re.compile(r"that convoked (?:it|~)(?=$|[ ,.])"), lambda m, c: CONVOKED))


def those_that_convoked(x):
    """All of them, also the ones that are gone by now."""
    all_of_them = {"all": [{"type": "creature"}, CONVOKED]}
    if x == {"each": all_of_them}:
        return "convoked"
    if x == {"count": all_of_them}:
        return {"count_sel": "convoked"}
    if isinstance(x, dict):
        return {k: those_that_convoked(v) for k, v in x.items()}
    return [those_that_convoked(v) for v in x] if isinstance(x, list) else x


def the_ride(c):
    if c is None or c.it != "this":
        fail("noun", "crewed it")
    return "this"
