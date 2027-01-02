"""Preparation cards, and copies of cards that are cast (rules 723, 707.12)."""
import re

import effects as fx
import itself
import phrases
import words
from casting import cast
from conditions import condition
from effects import PL, rule
from phrases import MANA, N, check_mana, count, each, fail, known, objects, player, value
from players import in_exile
from words import NUM, exact_noun

# ---- Prepared ----


@rule(r"(~|it|that creature|target .+?|up to one target .+?|each .+?) becomes? (un)?prepared")
def r_prepared(m, c, p):
    return [{"unprepare" if m[2] else "prepare": objects(m[1], c)}]


@itself.rule(r"~ enters prepared")
def i_prepared(conv, m, d, c):
    itself.enters(d, prepared=True)


# ---- Copies of spells and abilities ----

TIMES = {"twice": 2, "three times": 3, "x times": "x"}
COPIES = r"(?:the|that|those|their) cop(?:y|ies)(?: (?:you|they) control)?"


def aim(t, c=None):
    """What "targets only ..." says: the kind of the only target."""
    t = re.sub(r"^(?:a single|one|an?) ", "", t)
    if t in ("permanent or player", "player or permanent"):
        return {"any_of": [{"permanent": "any"}, {"player": "any"}]}
    if t in ("player", "opponent"):
        return {"player": "any" if t == "player" else "opponent"}
    if t == "you":
        return {"player": "you"}
    if re.match(r"(?:you|a player|a creature) or an? ", t) or t.endswith(" or player"):
        return {"any_of": [aim(x, c) for x in t.split(" or ", 1)]}
    if re.search(r"\b(?:player|opponent|you)$|, | or a ", t):
        fail("target", t)
    return {"permanent": "this" if t == "~" else exact_noun(t, c=c)}


words.SUFFIXES.append((re.compile(r"with a single target(?=$|[ ,.])"), lambda m, c: "single_target"))
words.SUFFIXES.append((re.compile(r"that targets only (~|a (?:single )?[^,.]+)$"), lambda m, c: {"targets_only": aim(m[1], c)}))
words.SUFFIXES.append((re.compile(r"that wasn't cast from its owner's hand$"), lambda m, c: {"not": {"cast_from": ["hand"]}}))
words.SUFFIXES.append((re.compile(r"that wasn't cast(?=$|[ ,.])"),
                       lambda m, c: {"not": {"cast_from": ["hand", "library", "graveyard", "exile", "command"]}}))


@rule(r"(?:" + PL + r" )?cop(?:y|ies) (?P<what>target (?:.+? )?spells?.*?|any number of target .+? spells|that spell|the spell|it|~)(?: (?P<n>twice|three times|x times|an additional time))?"
      r"(?: for each (?P<each>.+?))?(?:, except (?:that )?(?P<except>.+))?")
def r_copy(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    what = m["what"].lower()
    s = objects("that spell" if what == "the spell" else what, c)
    if s == "last" or c.last == "exiled":
        fail("copy", m[0])  # A card, see below.
    if "target" not in what and not (c.instants or c.about_spell or s == "this" or isinstance(s, dict) and "spell" in str(c.targets[s.get("target", 0)]["what"])):
        fail("unclear", m[0])
    e = {"what": s, "new_targets": False}
    if who != "you":
        e["who"] = who
    if m["n"] and m["n"].lower() != "an additional time":
        e["count"] = value("x", c) if m["n"].lower() == "x times" else TIMES[m["n"].lower()]
    if m["each"]:
        q = re.fullmatch(r"(.+?) (?:that )?(?:that|the) spell could target", m["each"].lower())
        if m["n"]:
            fail("copy", m[0])
        if not q:
            e["count"] = count(m["each"], c)
        elif q[1] in ("other permanent or player",):
            e["aimed_at"] = {"except": [{"together": [{"each": "any"}, "each_player"]}, {"targets_of": s}]}
        elif re.match(r"other ", q[1]):
            e["aimed_at"] = {"except": [each(q[1][len("other "):], c), {"targets_of": s}]}
        else:
            fail("copy", m[0])
    if m["except"]:
        e["except"] = copy_except(m["except"], c, p)
    return [{"copy_spell": e}]


def copy_except(t, c, p):
    from actions import Reader
    t = re.sub(r"\bthe copy\b", "it", t, flags=re.I)
    t = re.sub(r"^it isn't legendary if the spell is legendary$", "it isn't legendary", t, flags=re.I)
    it = c.it
    out = itself.except_(t, c, Reader(p))
    c.it = it
    return out


def copied(effects):
    """The latest copies, with the list that they are made in."""
    for home, i in fx.places(effects):
        if "copy_spell" in home[i]:
            return home, i
    return None, None


@fx.SENTENCES.append
def next_spell(t, c, p, before):
    """Other words for "when you next cast ..., copy that spell"."""
    m = re.fullmatch(r"copy the next (.+? spell(?: with [^,]+?)?|spell) you cast this turn when you cast it", t, re.I) \
        or re.fullmatch(r"when you cast your next (.+? spell) this turn, copy that spell", t, re.I)
    if not m:
        return None
    return fx.sentence(f"When you next cast {'an' if m[1][0] in 'aeiou' else 'a'} {m[1]} this turn, copy that spell", c, p, before)


@fx.SENTENCES.append
def and_new_targets(t, c, p, before):
    """ "Copy that spell and you may choose new targets for the copy." """
    m = re.fullmatch(r"(.*\bcop(?:y|ies)\b.+?),? and (?:you |they )?may choose (?:new targets|a new target) for " + COPIES, t, re.I)
    if m:
        out = fx.sentence(m[1], c, p, before)
        made = [e["copy_spell"] for e in fx.walk(out) if "copy_spell" in e] or fail("new targets", t)
        for e in made:
            e.pop("new_targets", None)
        return out
    m = re.fullmatch(r"(?:if you do, )?(you|that player|they|each of those players) may choose (?:new targets|a new target) for " + COPIES, t, re.I)
    if m:
        made = [e["copy_spell"] for e in fx.walk(before) if "copy_spell" in e]
        if not made or any((m[1].lower() == "you") != ("who" not in e) for e in made):
            fail("new targets", t)
        for e in made:
            e.pop("new_targets", None)
        return []
    return None


@fx.SENTENCES.append
def aimed_copy(t, c, p, before):
    """ "The copy targets ~", after "copy that spell". """
    if re.fullmatch(r"each copy targets a different one of those .+", t, re.I):
        home, i = copied(before)
        return [] if home and "aimed_at" in home[i]["copy_spell"] else fail("copy", t)
    m = re.fullmatch(r"the copy targets (.+)", t, re.I)
    if not m:
        return None
    home, i = copied(before)
    if home is None or "aimed_at" in home[i]["copy_spell"]:
        fail("copy", t)
    who = m[1].lower()
    if who == "that token" and "create_token" in str(home[:i]):
        # There can be two of them, and the copy has one target (rule 707.10e).
        home.insert(i, {"pick": {"from": "last", "what": {"could_be_target_of": home[i]["copy_spell"]["what"]}}})
        i, s = i + 1, "picked"
    elif who.startswith("the chosen") and "pick" in str(home[:i]):
        s = "picked"
    else:
        s = "this" if who == "~" else fail("copy", t)
    home[i]["copy_spell"]["aimed_at"] = s
    return []


@fx.SENTENCES.append
def tokens_enter(t, c, p, before):
    """ "The token enters tapped and attacking that player." """
    m = re.fullmatch(r"(?:the|that|those) tokens? enters? tapped( and attacking)?(?: that (?:player|opponent)( or a planeswalker they control)?)?", t, re.I)
    if not m or c.last != "tokens":
        return None
    for e in fx.walk(before[-1:]):
        made = e.get("create_token") or e.get("create_copy")
        if made:
            made["tapped"] = True
            if m[1]:
                near = " that " in t[8:]
                made["attacking"] = {"near" if m[2] else "player": c.they or fail("player", t)} if near else True
            return []
    fail("tokens", t)


@fx.SENTENCES.append
def of_those(t, c, p, before):
    """ "If it was kicked, create five of those tokens instead." """
    m = (re.fullmatch(r"if (?P<if>.+?), (?:instead )?create (?P<n>" + N + r"|x) of those tokens(?: instead)?(?P<way> that are tapped and attacking)?(?:, where x is (?P<x>.+))?", t, re.I)
         or re.fullmatch(r"create (?P<n>" + N + r"|x) of those tokens instead if (?P<if>.+?)(?P<way>)(?P<x>)", t, re.I))
    if not m or not (before and c.last == "tokens"):
        return None
    old = before[-1]
    name = next(iter(old))
    if name not in ("create_token", "create_copy"):
        fail("tokens", t)
    if not re.search(r"\binstead\b", t):
        fail("tokens", t)
    it, moved, last = c.it, c.moved, c.last
    c.it, c.moved = c.earlier[1] if c.earlier else None, None
    if m["x"]:
        c.x = value(m["x"], c)
    n = value(m["n"], c)
    cond = condition(m["if"], c)
    c.it, c.moved, c.last = it, moved, last
    new = {**old[name], "count": n}
    if m["way"]:
        new.update(tapped=True, attacking=True)
    before[-1] = {"if": {"is": cond, "then": [{name: new}], "else": [old]}}
    return []


@fx.SENTENCES.append
def about_the_copy(t, c, p, before):
    """ "The copy gains haste and ..." It may stay a spell without use for that."""
    m = re.fullmatch(r"(?:if (?:the copy|it)(?:'s| is) a permanent spell, )?(?:it|the copy) (gains? .+)", t, re.I)
    if not m or not ("copy" in t.lower() or "permanent spell" in t):
        return None
    home, i = copied(before)
    if home is None or i != len(home) - 1:
        fail("copy", t)
    it, c.it = c.it, "last"
    home.append({"modify": {"what": "last", "gives": fx.gives(m[1], c, p), "until": "forever"}})
    c.it = it
    return []


ABILITY = (r"(activated or triggered |activated |triggered )?ability(?: (you control|you don't control|an opponent controls))?"
           r"(?: from (an? .+? source|an? [^.]+?(?:, or|or)? an? [^.]+?|an artifact, creature, enchantment, or land))?(?: (with (?:a single target|one or more targets)|that targets? .+))?")


def aimed(t, c):
    """ "With a single target", "that targets only ~", "that targets a creature you control" """
    if t == "with a single target":
        return "single_target"
    if t == "with one or more targets":
        return "with_targets"
    m = re.fullmatch(r"that targets?( only)? (.+)", t)
    return {"targets_only" if m[1] else "targets": aim(m[2], c)}


@phrases.KINDS.append
def abilities(what, c):
    """ "Triggered ability you control from an artifact source" """
    m = re.fullmatch(ABILITY, what)
    if not m or not m[1]:
        return None
    return [{"ability": the_ability(m, c)}]


def the_ability(m, c):
    f = [] if not m[1] or " or " in m[1] else [m[1].strip() + "_ability"]
    if m[2]:
        f.append({"controller": "you"} if m[2] == "you control" else {"controller": "opponent"} if "opponent" in m[2] else {"not": {"controller": "you"}})
    if m[3]:
        source = re.sub(r"^an? | source$", "", m[3])
        source = re.sub(r"\bor an? ", "or ", source)
        f.append(exact_noun(source + " permanent" if re.fullmatch(r"colorless|legendary|nonland|noncreature|multicolored|monocolored", source) else source, c=c))
    if m[4]:
        f.append(aimed(m[4], c))
    return words.all_of(f) if f else "any"


@phrases.KINDS.append
def loyalty_ability(what, c):
    m = re.fullmatch(r"loyalty ability of an? (.+)", what)
    return [{"ability": words.all_of([{"ability_called": "loyalty"}, exact_noun(m[1], c=c)])}] if m else None


@phrases.KINDS.append
def either(what, c):
    """ "Spell or ability with a single target", "instant spell, sorcery spell, or triggered ability" """
    if not re.search(r"\bspell\b", what) or not re.search(r"\bability\b", what):
        return None
    m = re.fullmatch(r"(.*?spell) or ability((?: you control| you don't control| an opponent controls)?)((?: with a single target| with one or more targets| that targets .+)?)", what)
    if m:
        f = [aimed(m[3].strip(), c)] if m[3] else []
        spell = words.all_of([exact_noun(m[1] + m[2], "stack", c=c)] + f)
        return [{"spell": spell}, {"ability": the_ability(re.fullmatch(ABILITY, "ability" + m[2] + m[3]), c)}]
    out = []
    for part in re.split(r", or |, | or (?=triggered ability$|colorless spell$|[a-z]+ spell$)", what):
        m = re.fullmatch(ABILITY, part)
        out.append({"ability": the_ability(m, c)} if m and m[1] else {"spell": exact_noun(part, "stack", c=c)})
    return out


@rule(r"counter ((?:up to one )?target [^,]*?\bability\b.*?|target instant spell, .+?|that ability|that spell or ability)(?: unless (?:its controller|that ability's controller) pays (" + MANA + r"))?")
def r_counter_ability(m, c, p):
    s = objects(m[1], c)
    if m[2]:
        cost = check_mana(m[2])
        if "X" in cost:
            fail("counter unless X", m[0])
        return [{"counter_unless_pays": {"what": s, "cost": cost}}]
    return [{"counter": s}]


@fx.SENTENCES.append
def its_source(t, c, p, before):
    """What happens to the permanent whose ability was countered."""
    m = re.fullmatch(r"if a permanent's ability is countered this way, (.+)", t, re.I)
    if not m or not before or "counter" not in before[-1]:
        return None
    c.it, c.moved = "last", None
    return fx.joined(m[1], c, p)


@fx.SENTENCES.append
def the_new_target(t, c, p, before):
    m = re.fullmatch(r"the new target must be (.+)", t, re.I)
    if not m:
        return None
    if not before or "change_targets" not in before[-1]:
        fail("target", t)
    before[-1]["change_targets"]["only"] = aim(m[1].lower(), c)
    return []


# ---- Copies of cards ----

SOME = r"(?P<all>it|them|that card|those cards|those exiled cards|the exiled cards?)"
KEPT = r"each (?P<kept>[^.\"]*?cards?) exiled with ~"
TARGET = r"(?P<target>(?:up to one )?target [^.\"]*?\bcards? (?:in|from) [^.\"]*?graveyard)"


@rule(r"copy (?:" + "|".join((SOME, KEPT, TARGET)) + r")(?: (?P<n>twice|three times|x times))?")
def r_copy_cards(m, c, p):
    """Copies for you to cast: "copy that card three times"."""
    if m["kept"]:
        s = in_exile(m["kept"].lower(), c)
    elif m["target"]:
        s = objects(m["target"], c)
    elif m["all"].lower() == "the exiled card" and c.last not in ("moved", "exiled"):
        s = in_exile("cards", c)  # The one that it keeps: "imprint".
    elif c.last not in ("moved", "exiled") or c.acts and "exile" not in str(c.acts[-1:]):
        fail("copy", m[0])
    else:
        s = known("it" if "exiled" in m["all"].lower() else m["all"], c)
        if c.moved is not None and s == c.moved:
            s = "last"
    e = {"what": s}
    if m["n"]:
        e["count"] = value("x", c) if m["n"].lower() == "x times" else TIMES[m["n"].lower()]
    c.moved, c.it, c.last = None, None, "copied"
    return [{"copy_cards": e}]


CAST = re.compile(r"(?:then,? )?you may cast (?:(?:the|that|those) cop(?:y|ies)|(?:any number|up to (?P<most>" + N + r")) of (?:the|those) copies)"
                  r"(?P<free> without paying (?:its|their) mana costs?)?(?: by paying (?P<cost>(?:\{[^{}]+\})+) rather than paying its mana cost)?"
                  r"(?: if (?P<spell>it's an? .*spell.*))?", re.I)


@fx.SENTENCES.append
def cast_copies(t, c, p, before):
    m = CAST.fullmatch(t)
    if not m:
        return None
    if c.last != "copied":
        fail("copy", t)
    e = {"what": "last"}
    if not m["free"]:
        e["free"] = False
    if m["cost"]:
        e["cost"] = [{"mana": m["cost"]}]
    if m["most"]:
        e["count"] = NUM[m["most"].lower()]
    if m["spell"]:
        e["spell"] = exact_noun(m["spell"][len("it's an "):].strip().lower(), "stack", c=c)
    return cast(c, e)
