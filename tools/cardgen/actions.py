"""More instructions: keyword actions, changes that last, copies, mana and searches."""
import itertools
import re

import costs
from becomes import described
from conditions import condition
from effects import PL, joined, one, rule
from phrases import MANA, N, check_mana, count, fail, objects, player, recipient, target_phrase, times, value
from tokens import token
from words import COLORS, Unsupported, all_of, any_of, exact_noun, number

FOREVER = "forever"
UPKEEP = {"step_begins": {"step": "upkeep"}}


def counters(on, n=1, kind="+1/+1"):
    e = {"on": on, "kind": kind}
    if n != 1:
        e["count"] = n
    return {"put_counters": e}


def modify(what, gives, until=None):
    e = {"what": what, "gives": gives}
    if until:
        e["until"] = until
    return {"modify": e}


# ---- Damage in another order ----

@rule(r"(?:(~)|it) deals damage to (.+?) equal to (.+)")
def a_damage(m, c, p):
    if not m[1] and c.it not in ("this",) and not (c.spell and c.it is None):
        fail("unclear", m[0])
    rs = recipient(m[2], c)
    if rs[0] in ("each_player", "each_opponent") and re.search(r"\b(they|their|that player)\b", m[3]):
        fail("each player's own", m[0])
    # "That player" can be somebody who is mentioned here.
    v = value(m[3], c)
    return [{"damage": {"amount": v, "to": r}} for r in rs]


# ---- Keyword actions ----

@rule(r"support (\d+|x)")
def a_support(m, c, p):
    f = {"type": "creature"}
    if not c.spell:
        f = {"all": [f, "other"]}
    return [counters(c.target({"permanent": f}, 0, value(m[1], c)))]


@rule(r"monstrosity (\d+|x)")
def a_monstrosity(m, c, p):
    mark = {"mark": "monstrous"}
    then = [counters("this", value(m[1], c)), modify("this", [mark], FOREVER)]
    return [{"if": {"is": {"not": {"matches": ["this", {"marked": "monstrous"}]}}, "then": then}}]


@rule(r"suspect (it|~|that creature|target .+?|up to one target .+)")
def a_suspect(m, c, p):
    s = objects(m[1], c)
    return [modify(s, [{"mark": "suspected"}, {"add_keyword": "menace"},
                       {"add_ability": {"static": {"affects": "this", "gives": [{"rule": "cant_block"}]}}}], FOREVER)]


@rule(r"manifest dread")
def a_dread(m, c, p):
    c.moved = c.it = None
    return ["manifest_dread"]


@rule(r"(manifest|cloak) the top (?:(" + N + r"|x) )?cards? of your library")
def a_manifest(m, c, p):
    v = value(m[2] or "one", c)
    e = {"what": {"top_cards": {"count": v} if v != 1 else {}}}
    if m[1].lower() == "cloak":
        e["cloak"] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"manifest": e}]


@rule(r"turn (~|it|that creature|target .+?) (face up|face down)")
def a_turn(m, c, p):
    return [{"turn_" + m[2].lower().replace(" ", "_"): objects(m[1], c)}]


@rule(r"incubate (\d+|x)(?:, then incubate \1)?")
def a_incubate(m, c, p):
    n = value(m[1], c)
    e = {"create_token": {"token": token("Incubator token", c, p)}}
    out = [e, counters("last", n)]
    c.moved, c.it = None, "last"
    return out * 2 if "then" in m[0] else out


@rule(r"investigate (twice|three times|x times|" + N + r" times)(?:, where)?")
def a_investigate(m, c, p):
    n = {"twice": 2}.get(m[1].lower()) or value(m[1].rsplit(" ", 1)[0], c)
    return [{"create_token": {"token": token("Clue token", c, p), "count": n}}]


@rule(r"(~|it|target .+?|that creature) connives(?: (\d+|x))?")
def a_connive(m, c, p):
    s = objects(m[1], c)
    n = value(m[2] or "one", c)
    if n != 1:
        # A counter for each nonland card would have to count what was discarded.
        fail("connive", m[0])
    if s == "last" or s == "that":
        fail("unclear", m[0])
    who = {"controller_of": s} if "target" in str(s) and "you" not in str(c.targets) else "you"
    if who != "you":
        fail("connive", m[0])
    c.moved = None
    return [{"draw": {}}, {"discard": {}},
            {"if": {"is": {"matches": ["last", {"not": {"type": "land"}}]}, "then": [counters(s)]}}]


# ---- What something becomes ----

DUR = r"(?: (?P<until>until end of turn|until your next turn|until the end of your next turn))?"
UNTIL = {"until end of turn": None, "until your next turn": "your_next_turn", "until the end of your next turn": "end_of_your_next_turn", None: FOREVER}


@rule(r"(?P<who>~|it|that \w+|enchanted \w+|equipped \w+|target [^\"]+?|up to (?:one|two|three|x) (?:other )?target [^\"]+?|each [^\"]+?|all [^\"]+?|[^\"]+? you control)"
      r" (?:becomes?|is|are)(?: also)? (?!tapped|untapped|blocked|the target|goaded)(?P<what>[^\"]+?|[^\"]+? with .*\".+\")" + DUR + r"(?P<still>(?:,? and| that's) (?:it's )?still an? \w+)?")
def a_becomes(m, c, p):
    t = m["what"]
    who = re.sub(r" each$", "", m["who"])
    if re.search(r"until|\bcop(?:y|ies) of\b|color of|chosen|your choice", re.sub(r'"[^"]*"', "", t), re.I):
        fail("becomes", m[0])
    if " you control" in who and not re.match(r"target|each|all|up to|that|enchanted", who, re.I):
        s = {"each": exact_noun(who, c=c)}
        c.it, c.moved = s, None
    else:
        s = objects(who, c)
    if m["until"] is None and s in ("host",):
        fail("becomes", m[0])
    gives = described(t, c, p, keeps=bool(m["still"]))
    until = UNTIL[m["until"].lower() if m["until"] else None]
    return [modify(s, gives, until)]


@rule(r"(?P<who>~|it|that creature|target [^\"]+?|up to one (?:other )?target [^\"]+?|each [^\"]+?)(?: each)? becomes? a copy of (?P<of>[^\",]+?)" + DUR
      + r"(?:, except (?P<except>.+))?")
def a_copy(m, c, p):
    from itself import except_
    s = objects(m["who"], c)
    o = objects(m["of"], c)
    if s == o:
        fail("unclear", m[0])
    c.it, c.moved = s, None
    until, text = m["until"], m["except"]
    if text and until is None:
        q = re.fullmatch(r"(.+) (until end of turn)", text)
        if q:
            text, until = q[1], q[2]
    e = {"of": o}
    if s != "this":
        e["what"] = s
    if until:
        e["until"] = UNTIL[until.lower()] or "end_of_turn"
    if text:
        e["except"] = except_(text, c, Reader(p))
    return [{"become_copy": e}]


class Reader:
    """Stands in for the converter where only quoted abilities are read."""

    def __init__(self, quoted):
        self.quoted = quoted


@rule(r"(.+) until your next turn")
def a_next_turn(m, c, p):
    out = one(m[1] + " until end of turn", c, p)
    for e in out:
        if set(e) != {"modify"} or "until" in e["modify"]:
            fail("until your next turn", m[0])
        e["modify"]["until"] = "your_next_turn"
    return out


# ---- Later ----

@rule(r"at the beginning of your next (upkeep|end step|draw step), (.+)")
def a_later(m, c, p):
    n = len(c.targets)
    e = joined(m[2], c, p)
    if len(c.targets) != n:
        fail("later", m[0])
    step = {"upkeep": "upkeep", "end step": "end", "draw step": "draw"}[m[1].lower()]
    return [{"later": {"when": {"step_begins": {"step": step}}, "do": e}}]


@rule(r"(.+?) at (?:the beginning of (?:the )?next end step|end of combat)")
def a_end_of_combat(m, c, p):
    if "combat" not in m[0][len(m[1]):]:
        fail("later", m[0])
    n = len(c.targets)
    keep = c.it
    e = one(m[1], c, p)
    if len(c.targets) != n:
        fail("later", m[0])
    c.it = keep
    return [{"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": e}}]


# ---- Mana ----

COLORLESS = {"{W}", "{U}", "{B}", "{R}", "{G}"}


@rule(r"add (" + N + r"|x|that much) mana (?:of any one color|in any combination of (colors|\{\w\}(?:,? (?:and/or|or|and) \{\w\}|, \{\w\})*))")
def a_mana(m, c, p):
    n = value(m[1], c)
    each = ["{W}", "{U}", "{B}", "{R}", "{G}"]
    if not m[2]:
        return [{"add_mana": {"mana": each, "times": n}}]
    if m[2].lower() != "colors":
        each = re.findall(r"\{\w\}", m[2].upper())
    if not isinstance(n, int) or n > 3:
        fail("mana", m[0])
    return [{"add_mana": {"mana": ["".join(x) for x in itertools.combinations_with_replacement(each, n)]}}]


@rule(r"add one mana of any color for each (.+)")
def a_mana_each(m, c, p):
    fail("mana", m[0])  # Each of them could be of another colour.


@rule(r"add (" + MANA + r") (" + N + r"|x) times")
def a_mana_times(m, c, p):
    return [{"add_mana": {"mana": [check_mana(m[1])], "times": value(m[2], c)}}]


@rule(r"add that much (" + MANA + ")")
def a_mana_that_much(m, c, p):
    return [{"add_mana": {"mana": [check_mana(m[1])], "times": value("that much", c)}}]


# ---- Libraries ----

@rule(r"search your library for (?:(up to )?(" + N + r"|x) )?(.+?),? (?:and )?(?:reveal (?:it|them|that card|those cards),? )?(?:and )?"
      r"put (?:it|them|that card|those cards) (?:(onto the battlefield)( tapped)?|into your (hand|graveyard))")
def a_search(m, c, p):
    """The shuffling follows in a sentence of its own."""
    e = {"what": exact_noun(m[3].strip(), "library", c=c), "to": "battlefield" if m[4] else m[6].lower()}
    v = value(m[2] or "one", c)
    if v != 1:
        e["count"] = v
    if m[5]:
        e["tapped"] = True
    c.it, c.moved, c.last = "last", None, "moved"
    c.shuffles = True
    return [{"search": e}]


@rule(r"shuffle(?: your library)?")
def a_shuffle(m, c, p):
    if not c.shuffles:
        fail("effect", m[0])
    c.shuffles = False
    return ["nothing"]


# ---- Spells ----

@rule(r"you may choose new targets for (target .+?|that spell|it)")
def a_new_targets(m, c, p):
    return [{"new_targets": objects(m[1], c)}]


@rule(r"copy (target (?:activated or triggered ability|triggered ability|instant or sorcery spell, activated ability, or triggered ability).*?|that (?:spell or )?ability)")
def a_copy_ability(m, c, p):
    if m[1].lower() == "target triggered ability":
        fail("target", m[0])
    if m[1].lower().startswith("that"):
        fail("unclear", m[0])
    return [{"copy_spell": {"what": objects(m[1], c), "new_targets": False}}]


# ---- Both of two players ----

@rule(r"you and (that player|target opponent|target player|defending player|its controller|its owner) each (\w+) (.+)")
def a_both(m, c, p):
    verb = m[2].lower()
    if verb not in ("draw", "discard", "mill", "gain", "lose", "create", "sacrifice"):
        fail("effect", m[0])
    who = player(m[1], c)
    mine = one(f"you {verb} {m[3]}", c, p)
    c.they = who
    return mine + one(f"that player {verb}s {m[3]}", c, p)


@rule(r"choose ((?:up to (?:one|two|three|x) |one or two |any number of |two |three |another |up to one other )?(?:other )?target .+)")
def a_choose(m, c, p):
    """The target is chosen as the spell is cast; the text after it says what happens."""
    s = target_phrase(m[1], c) or fail("effect", m[0])
    kind = str(c.targets[-1]["what"])
    c.it, c.moved = (None, None) if "player" in kind else (s, None)
    return ["nothing"]


@rule(r"(.+?) (if|unless) ([^,\"]+)")
def a_if(m, c, p):
    """ "You lose 4 life unless you attacked this turn." """
    if re.search(r"\bpays?\b|\bable$", m[3]):
        fail("effect", m[0])
    cond = condition(m[3], c)
    keep = c.branch
    then = joined(m[1], c, p)
    c.branch = keep
    if '"target"' in str(cond).replace("'", '"') and False:
        fail("unclear", m[0])
    return [{"if": {"is": {"not": cond} if m[2].lower() == "unless" else cond, "then": then}}]
