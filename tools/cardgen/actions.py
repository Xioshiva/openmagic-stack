"""More instructions: keyword actions, changes that last, copies, mana and searches."""
import re

import costs
from becomes import described
from conditions import condition
from effects import PL, joined, then_, one, only_if, rule, shuffling
from phrases import MANA, N, all_hit, check_mana, count, fail, objects, player, recipient, target_phrase, times, value
from theirs import own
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
    # "That player" can be somebody who is mentioned here.
    with own(c, rs[0]):
        v = value(m[3], c)
    return [{"damage": {"amount": v, "to": r}} for r in all_hit(rs)]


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


@rule(r"(.+?) (?:is|are|becomes?) no longer suspected")
def a_not_suspected(m, c, p):
    return [{"unmark": {"what": objects({"it's": "it", "they're": "they"}.get(m[1].lower(), m[1]), c), "word": "suspected"}}]


@rule(r"suspect (it|~|that creature|enchanted creature|target .+?|up to one (?:other )?target .+)")
def a_suspect(m, c, p):
    s = objects(m[1], c)
    return [modify(s, [{"mark": "suspected"}, {"add_keyword": "menace"},
                       {"add_ability": {"static": {"affects": "this", "gives": [{"rule": "cant_block"}]}}}], FOREVER)]


@rule(r"manifest dread")
def a_dread(m, c, p):
    c.moved, c.it, c.last = None, "last", "moved"
    return ["manifest_dread"]


@rule(r"(manifest|cloak) the top (?:(" + N + r"|x) )?cards? of your library")
def a_manifest(m, c, p):
    v = value(m[2] or "one", c)
    e = {"what": {"top_cards": {"count": v} if v != 1 else {}}}
    if m[1].lower() == "cloak":
        e["cloak"] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"manifest": e}]


@rule(r"turn (~|it|that creature|target .+?|an? .+?) (face up|face down)")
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
    token("Clue token", c, p)
    return [{"action": {"investigate": {"number": n}}}]


# ---- What something becomes ----

DUR = r"(?: (?P<until>until end of turn|until your next turn|until your next upkeep|until the end of your next turn))?"
UNTIL = {"until end of turn": None, "until your next upkeep": "your_next_upkeep", "until your next turn": "your_next_turn", "until the end of your next turn": "end_of_your_next_turn", None: FOREVER}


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


COPIED = r"(?P<who>~|it|that creature|target [^\"]+?|up to one (?:other )?target [^\"]+?|each [^\"]+?|(?:other )?[a-z]+s you control(?: other than ~)?)"


def original(t, c):
    """What is copied. "That creature" is one as it was on the battlefield, "that card" one as it is now."""
    low = re.sub(r"^the exiled (?=creature|permanent)", "that ", t.lower())
    if c.event == "that" and c.moved == "that" and re.fullmatch(r"that (?:creature|permanent|artifact|land|enchantment)", low):
        return "that"
    if c.moved is not None and c.moved == c.it and re.fullmatch(r"it|that (?:creature|permanent|artifact|land|enchantment)", low):
        if isinstance(c.it, dict) and "target" in c.it and "permanent" in c.targets[c.it["target"]]["what"]:
            return c.it
        if low != "it":
            fail("unclear", t)
    if low == "that creature" and c.last == "exiled" and c.gone == "paid":
        return "paid"
    return objects(low, c)


@rule(r"(?:have )?" + COPIED + r"(?: each)? becomes? (?:a copy|copies) of (?P<of>(?:(?!, except)[^\"])+?)" + DUR
      + r"(?:, except (?P<except>.+))?")
def a_copy(m, c, p):
    from itself import except_
    who, of = m["who"], re.sub(r"^a second target", "another target", m["of"].lower())
    if "target" in who.lower():
        s, o = objects(who, c), None
        o = objects(of, c)
    else:
        same = c.it, c.moved
        if who == "~" and of.endswith(" exiled with it"):
            c.it, c.moved = "this", None
        o = original(of, c)
        q = re.fullmatch(r"(?:each )?other (.+)", who, re.I)
        if q:
            # Other than the one that they become a copy of.
            s = {"except": [{"each": exact_noun(re.sub(r"s you control$", " you control", q[1]) if not who.lower().startswith("each") else q[1], c=c)}, o]}
        elif re.match(r"~$|each ", who, re.I):
            s = objects(who, c)
        elif who.lower() in ("it", "that creature"):
            c.it, c.moved = same
            s = objects(who, c)
        else:
            s = {"each": exact_noun(who, c=c)}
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


@rule(r"(.+) until your next (turn|upkeep)")
def a_next_turn(m, c, p):
    out = one(m[1] + " until end of turn", c, p)
    for e in out:
        if set(e) != {"modify"} or "until" in e["modify"]:
            fail("until your next turn", m[0])
        e["modify"]["until"] = "your_next_" + m[2].lower()
    return out


# ---- Later ----

@rule(r"at the beginning of your next (upkeep|end step|draw step|main phase|first main phase|precombat main phase|postcombat main phase), (.+)")
def a_later(m, c, p):
    return next_step(m[1], m[2], c, p)


def next_step(name, t, c, p):
    n = len(c.targets)
    e = then_(t, c, p)
    if len(c.targets) != n:
        fail("later", t)
    low = name.lower()
    step = {"upkeep": "upkeep", "end step": "end", "draw step": "draw", "postcombat main phase": "postcombat_main"}.get(low, "precombat_main")
    when = {"step_begins": {"step": step}}
    if low == "main phase":
        when = {"any_of": [when, {"step_begins": {"step": "postcombat_main"}}]}
    return [{"later": {"when": when, "do": e}}]


@rule(r"(.+?) at the beginning of your next (upkeep|end step)")
def a_your_next(m, c, p):
    return next_step(m[2], m[1], c, p)


@rule(r"(.+?) at (?:the beginning of (?:the )?next end step|end of combat)")
def a_end_of_combat(m, c, p):
    if "combat" not in m[0][len(m[1]):]:
        fail("later", m[0])
    n = len(c.targets)
    keep = c.it
    e = one(m[1], c, p)
    if len(c.targets) != n and (n or len(c.targets) != 1):
        fail("later", m[0])
    c.it = keep
    return [{"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": e}}]


# ---- Mana ----

COLORLESS = {"{W}", "{U}", "{B}", "{R}", "{G}"}


@rule(r"add (" + N + r"|x|that much) mana of any one color")
def a_mana(m, c, p):
    return [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "times": value(m[1], c)}}]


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
    if c.shuffles is not True:
        fail("effect", m[0])
    return shuffling(c)


# ---- Spells ----

@rule(r"you may choose new targets for (target .+?|that spell|the spell|it)")
def a_new_targets(m, c, p):
    if m[1].lower() == "the spell":
        return [{"new_targets": "that" if c.about_spell else fail("effect", m[0])}]
    return [{"new_targets": objects(m[1], c)}]


@rule(r"copy (target (?:activated or triggered ability|triggered ability|instant spell, sorcery spell, activated ability, or triggered ability).*?|that (?:spell or )?ability)(?: (twice|x times))?")
def a_copy_ability(m, c, p):
    again = {} if not m[2] else {"count": 2 if m[2].lower() == "twice" else value("x", c)}
    if m[1].lower().startswith("that"):
        if not c.about_spell or c.it != "that":
            fail("unclear", m[0])
        return [{"copy_spell": {"what": "that", "new_targets": False, **again}}]
    return [{"copy_spell": {"what": objects(m[1], c), "new_targets": False, **again}}]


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


@rule(r"choose ((?:up to (?:one|two|three|x|\d+) |one or two |any number of |two |three |another |up to one other )?(?:other )?target .+)")
def a_choose(m, c, p):
    """The target is chosen as the spell is cast; the text after it says what happens."""
    s = target_phrase(m[1], c) or fail("effect", m[0])
    kind = str(c.targets[-1]["what"])
    c.it, c.moved = (None, None) if "player" in kind else (s, None)
    if "player_who" in kind:
        c.they, c.group = s, False
    return ["nothing"]


@rule(r"(.+?) (if|unless) ([^,\"]+)")
def a_if(m, c, p):
    """ "You lose 4 life unless you attacked this turn." """
    if re.search(r"\bpays?\b|\bable$", m[3]):
        fail("effect", m[0])
    return only_if(m[1], m[3], c, p, m[2].lower() == "unless")
