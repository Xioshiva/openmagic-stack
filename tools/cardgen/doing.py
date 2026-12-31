"""Keyword actions that the engine has as data (`actions.json`): explore,
amass, clash, discover... And delayed triggers: "when that creature dies this
turn", "whenever you cast a spell this turn"."""
import copy
import json
import re

import chosen
import costs
import effects as fx
import itself
import phrases
import triggers
from conditions import at_least, compare, condition
from conditions import rule as when
from costs import part
from effects import PL, rule
from phrases import N, fail, known, objects, player, value
from picking import an_opponent
from tokens import token
from triggers import P, WHO, event
from triggers import rule as trigger
from words import Unsupported, exact_noun

NUMBER = r"(\d+|x)"
WHAT = r"(~|it|that \w+|the creature|target .+?|up to one (?:other )?target .+?|each .+?|enchanted creature|equipped creature)"
YOUR_CREATURE = {"all": [{"type": "creature"}, {"controller": "you"}]}
YOUR_LAND = {"all": [{"type": "land"}, {"controller": "you"}]}


def act(name, only=None, **more):
    return {"action": {name: more if only is None else only} if more or only is not None else name}


def on(name, s, **more):
    """An action of something, which is the creature itself if nothing is said."""
    if s != "this":
        more["what"] = s
    return act(name, more["what"]) if list(more) == ["what"] and name in ("explore", "exert", "harness") else act(name, **more)


# ---- What happens ----

@rule(WHAT + r" explores?(?: again)?")
def d_explore(m, c, p):
    s = objects(m[1], c)
    c.it, c.moved = s, None
    return [on("explore", s)]


@rule(WHAT + r" connives?(?: (?:" + NUMBER + "))?")
def d_connive(m, c, p):
    s = objects(m[1], c)
    n = value(m[2] or "one", c)
    c.it, c.moved = s, None
    return [on("connive", s, **({"number": n} if n != 1 else {}))]


@rule(WHAT + r" endures? " + NUMBER)
def d_endure(m, c, p):
    s = objects(m[1], c)
    c.it, c.moved = s, None
    return [on("endure", s, number=value(m[2], c), token=token("0/0 white Spirit creature token", c, p))]


@rule(r"(?:you )?amass (\w+) " + NUMBER)
def d_amass(m, c, p):
    word = exact_noun(m[1]).get("subtype") or fail("effect", m[0])
    n = value(m[2], c)
    c.it, c.moved, c.last = "picked", None, "amassed"
    return [act("amass", number=n, word=word, token=token(f"0/0 black {word} Army creature token", c, p))]


@rule(r"(?:you )?bolster " + NUMBER)
def d_bolster(m, c, p):
    n = value(m[1], c)
    c.it, c.moved, c.last = "picked", None, "chosen"
    return [act("bolster", n)]


@rule(r"(?:you )?populate")
def d_populate(m, c, p):
    c.it, c.moved, c.last = "last", None, "tokens"
    return [act("populate")]


@rule(r"(?:you )?discover " + NUMBER)
def d_discover(m, c, p):
    n = value(m[1], c)
    c.it = c.moved = c.last = None
    return [act("discover", n)]


@rule(r"(?:you )?discover again for the same value")
def d_discover_again(m, c, p):
    n = value("that much", c)
    return [act("discover", n)]


@rule(r"(?:you )?earthbend " + NUMBER)
def d_earthbend(m, c, p):
    n = value(m[1], c)
    s = c.target({"permanent": YOUR_LAND})
    c.it, c.moved, c.last = s, None, None
    return [act("earthbend", what=s, number=n)]


@rule(r"(?:you )?airbend (.+)")
def d_airbend(m, c, p):
    s = objects(m[1], c)
    c.it = c.moved = c.last = None
    return [act("airbend", s)]


@rule(r"(?:" + PL + r" )?blights? " + NUMBER)
def d_blight(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    c.it = c.moved = c.last = None
    more = {"who": who} if who != "you" else {}
    return [act("blight", number=value(m[2], c), **more)]


@rule(r"(?:you )?learn")
def d_learn(m, c, p):
    c.it = c.moved = c.last = None
    return [act("learn")]


@rule(r"(?:you )?recruit")
def d_recruit(m, c, p):
    c.it = c.moved = c.last = None
    return [act("recruit", token("1/1 white Human Soldier creature token", c, p))]


@rule(r"harness ~")
def d_harness(m, c, p):
    return [act("harness")]


JACE = {"name": "Jace", "types": ["planeswalker"], "subtypes": ["Jace"], "colors": ["U"], "loyalty": 0, "abilities": [
    {"activated": {"cost": [{"loyalty": -1}], "do": {"effects": [{"surveil": 1}]}}},
    {"activated": {"cost": [{"loyalty": -3}], "do": {"effects": [{"draw": {}}]}}}]}


@rule(r"empower (?:jace|~) " + NUMBER)
def d_empower(m, c, p):
    n = value(m[1], c)
    c.it = c.moved = c.last = None
    return [act("empower_jace", number=n, token=c.tokens.add(dict(JACE)))]


# ---- Again ----

TIMES = {"once": 1, "twice": 2, "three times": 3, "x times": "x"}


@rule(r"(?:you )?(.+?) (twice|three times|x times)")
def d_times(m, c, p):
    n = len(c.targets)
    e = fx.one(m[1], c, p)
    if len(c.targets) != n:
        fail("repeat", m[0])
    if c.it == "last":
        c.it = c.moved = None  # That is only what came last, not all of them.
    return [{"repeat": {"times": value("x", c) if m[2][0].lower() == "x" else TIMES[m[2].lower()], "do": e}}]


@rule(r"repeat this process(?: (?:(once)|(" + N + r"|x) more times))?")
def d_again(m, c, p):
    c.it = c.moved = None
    if m[1] or m[2]:
        return [{"once_more": 1 if m[1] else value(m[2], c)}]
    return ["again"]


@fx.SENTENCES.append
def as_often(t, c, p, before):
    if re.fullmatch(r"you may repeat this process any number of times", t, re.I):
        return [{"may": {"do": ["again"]}}]


@fx.FINISH.append
def process(effects):
    """Puts everything that is repeated into one instruction."""
    out = []
    for e in effects:
        t = json.dumps(e)
        if isinstance(e, dict) and "once_more" in e:
            n = e["once_more"]
            out = [{"repeat": {"times": n + 1 if isinstance(n, int) else {"plus": [n, 1]}, "do": out}}]
        elif "once_more" in t:
            if '{"once_more": 1}' not in t or '"last"' in t:
                fail("repeat", t)
            out.append(again(e, copy.deepcopy(out)))
        elif '"again"' in t and '"repeat"' not in t:
            out = [{"repeat": {"do": out + [e]}}]
        else:
            out.append(e)
    return out


def again(x, effects):
    if isinstance(x, dict):
        return {k: again(v, effects) for k, v in x.items()}
    if isinstance(x, list):
        return [z for y in x for z in (effects if y == {"once_more": 1} else [again(y, effects)])]
    return x


# ---- Clash ----

WON = {"chose": "won the clash"}
LOST = {"choose": {"what": {"word": ["lost the clash"]}}}


def clash(who, c):
    s, first = an_opponent(c) if who == "an opponent" else (player(who, c), [])
    c.they, c.clashed = s, WON
    return first + [act("clash", s)]


@rule(r"clash with (an opponent|defending player|that player|target opponent)")
def d_clash(m, c, p):
    keep = c.it, c.moved, c.last
    out = clash(m[1].lower(), c)
    c.it, c.moved, c.last = keep
    return out


@when(r"you (?:win|won)")
def c_won(m, c):
    if c.clashed:
        return c.clashed
    if c.event_word == "clashes":
        return at_least("that_much", 1)
    fail("condition", m[0])


@fx.OPTIONAL.append
def may_clash(do, c):
    """Without a clash nobody has won one."""
    if do and "clash" in str(do[-1]) and "action" in do[-1]:
        return [{"may": {"do": do, "otherwise": [LOST]}}]


# ---- Costs ----

part(r"blight " + NUMBER)(lambda m, c: [
    {"add_counters": costs.counted({"kind": "-1/-1", "on": {"type": "creature"}}, value(m[1], c))}, {"named": "blights"}])
part(r"exert ~")(lambda m, c: "exert_this")
part(r"collect evidence " + NUMBER)(lambda m, c: [{"exile": {"mana_value": value(m[1], c)}}, {"named": "collects evidence"}])
part(r"forage")(lambda m, c: [{"one_of": [[{"exile": {"count": 3}}], [{"sacrifice": {"what": {"subtype": "Food"}}}]]}, {"named": "forages"}])


@when(r"evidence was(n't| not)? collected")
def c_evidence(m, c):
    return {"not": {"paid": "additional"}} if m[1] else {"paid": "additional"}


# ---- When it happens ----

THING = {"explores": "explores", "connives": "connives", "explores a land card": "explores a land card",
         "explores a nonland card": "explores a nonland card", "enlists a creature": "enlists"}


@trigger(r"(~|an? .+?|equipped creature) (" + "|".join(sorted(THING, key=len, reverse=True)) + ")")
def e_thing(m):
    f = triggers.subject(m[1])
    return event({"does": {"what": f, "word": THING[m[2]]}}, triggers.about(f))


DEED = {"discover": "discovers", "amass": "amasses", "blight": "blights", "earthbend": "earthbends", "airbend": "airbends", "waterbend": "waterbends", "firebend": "firebends",
        "manifest dread": "manifests dread", "forage": "forages", "collect evidence": "collects evidence", "win a clash": "wins a clash", "clash": "clashes"}


@trigger(P + " (" + "|".join(k if k.endswith(("evidence", "dread")) or "clash" in k and " " in k else k + "s?" for k in sorted(DEED, key=len, reverse=True)) + ")")
def e_deed(m):
    word = DEED.get(m[2]) or DEED.get(m[2][:-1]) or fail("trigger", m[0])
    a = {"it": "that" if m[2] == "manifest dread" else None, "they": "that_player" if m[1] != "you" else None, "amount": word == "discovers", "event_word": word}
    return event({"does": {"who": WHO[m[1]], "word": word}}, a)


@trigger(r"you clash and win")
def e_win(m):
    return event({"does": {"who": "you", "word": "wins a clash"}}, {"it": None})


@trigger(r"you exert an? (.+)")
def e_exert(m):
    return event({"does": {"what": {"all": [exact_noun(m[1]), {"controller": "you"}]}, "word": "is exerted"}}, {"it": "that"})


# ---- How often it has resolved ----

RESOLVED = {"happened": {"does": {"what": "this", "word": "resolves"}}}


@when(r"(?:this|it)(?: is|'s) the (first|second|third|fourth|fifth) time this ability has resolved this turn")
def c_resolved(m, c):
    return compare(RESOLVED, "==", triggers.ORDINALS[m[1]])


@when(r"this is the first or second time this ability has resolved this turn")
def c_resolved_twice(m, c):
    return compare(RESOLVED, "<=", 2)


@phrases.NUMBERS.append
def n_resolved(t, c):
    if re.fullmatch(r"(?:the number of )?times this ability has resolved this turn", t):
        return RESOLVED


@fx.FINISH.append
def counted(effects):
    """It counts itself first."""
    return [{"does": {"word": "resolves"}}, *effects] if '"resolves"' in json.dumps(effects) else effects


# ---- Exert ----

EXERT = act("exert")


@itself.rule(r"(?:if (.+?), )?you may exert (?:~|it) as it attacks(?:\. when you do, (.+))?")
def i_exert(conv, m, d, c):
    c.it = "this"
    do = [EXERT]
    if m[2]:
        do.append(fx.reflexive(m[2].rstrip("."), c, conv.quoted))
    e = [{"may": {"do": do}}]
    if m[1]:
        if not re.fullmatch(r"~ hasn't been exerted this turn", m[1], re.I):
            fail("exert", m[0])
        e = [{"if": {"is": {"not": {"at_least": [{"happened": {"does": {"what": "this", "word": "is exerted"}}}, 1]}}, "then": e}}]
    itself.add(d, {"as_attacks": e})


# ---- Choices of others ----

@fx.SENTENCES.append
def villainous(t, c, p, before):
    """ "Target opponent faces a villainous choice \u2014 You draw a card, or they lose 3 life." """
    m = re.fullmatch(r"(?:then )?(.+?) faces a villainous choice \u2014 (.+)", t, re.I)
    if not m:
        return None
    who = player(m[1], c)
    each = who if who == "each_opponent" or isinstance(who, dict) and "players_who" in who else None
    if each:
        who = "that_player"  # one after the other
    c.they = who
    why = None
    for q in re.finditer(r", or ", m[2]):
        saved = c.save()
        try:
            a = fx.sentence(m[2][:q.start()], c, p, [])
            c.load(saved)
            c.they = who
            b = fx.sentence(m[2][q.end():], c, p, [])
        except Unsupported as e:
            why = why or e
            c.load(saved)
            continue
        c.it = c.moved = c.last = None
        e = {"may": {"who": who, "do": a, "otherwise": b, "villainous": True}}
        return [{"for_each": {"of": each, "do": [e]}}] if each else [e]
    raise why or Unsupported("choice: " + t)


# ---- Later ----

SOMETHING = r"(~|it|(?:that|the) (?:targeted |chosen )?(?:creature|permanent|token|card|land|artifact|vehicle)|target .+?)"
HOW_LONG = {"this turn": "end_of_turn", "until end of turn": "end_of_turn", "until your next turn": "your_next_turn",
            "for the rest of the game": None, "this combat": "end_of_combat"}


def swap(x, old, new):
    if x == old:
        return new
    if isinstance(x, dict):
        return {k: swap(v, old, new) for k, v in x.items()}
    return [swap(v, old, new) for v in x] if isinstance(x, list) else x


def awaited(word, text, c):
    """What a delayed trigger waits for: [(fields, what the words are about)]."""
    m = re.fullmatch(SOMETHING + r" ((?:dies|deals|is|becomes|attacks|blocks|leaves|enters|explores|connives)\b.*)", text, re.I)
    if not m or m[1] == "~":
        return triggers.events(word, text)
    if re.search(r"target ", m[1], re.I):
        s = phrases.target_phrase(m[1], c) or fail("later", text)
    else:
        s = known(re.sub(r"\b(?:targeted|chosen) ", "", m[1]), c)
    if not (isinstance(s, dict) and "target" in s and c.targets[s["target"]].get("max", 1) == 1 or s in ("this", "that", "last", "picked")):
        fail("later", text)
    out = []
    for fields, about in triggers.events(word, "~ " + m[2]):
        if s != "this":
            fields = {**fields, "when": swap(fields["when"], "this", {"is": s})}
            about = {k: "that" if k == "it" and v == "this" else v for k, v in about.items()}
            # `that` is the player's side of it, or another creature.
            if "deals_damage" in fields["when"] and fields["when"]["deals_damage"]["to"] in ("creature", "anything"):
                about.update(it=None, pair=None)
            if "becomes_target" in fields["when"]:
                about["it"] = None
        out.append((fields, about))
    return out


def then(text, c, p, about):
    """The effects of a delayed trigger. It knows the targets of what set it up,
    or has targets of its own."""
    for own in (False, True):
        n = c.fresh() if own else copy.copy(c)
        n.targets = [] if own else list(c.targets)
        n.acts = list(c.acts)
        n.has_x = False
        n.spell = False
        for k in ("they", "amount", "instants", "about_spell", "pair", "aims", "aimed"):
            setattr(n, k, about.get(k, getattr(c, k) if k == "they" else False if k != "pair" else None))
        n.it = n.event = about.get("it")
        n.moved = None
        try:
            e = fx.sentence(text, n, p, [])
        except Unsupported:
            if own:
                raise
            continue
        if own and n.targets:
            break
        if not own and len(n.targets) == len(c.targets):
            break
    else:
        fail("later", text)
    if n.has_x and c.x is None:
        c.has_x = True
    return e, n.targets if own else None


@fx.SENTENCES.append
def delayed(t, c, p, before):
    m = re.fullmatch(r"(?:(?P<first>until end of turn|until your next turn|for the rest of the game), )?(?P<word>when|whenever) (?P<next>you next )?(?P<event>.+?)"
                     r"(?: (?P<last>this turn|this combat))?, (?P<do>.+)", t, re.I)
    if not m or not (m["first"] or m["last"]) or DID.match(t):
        return None
    how = HOW_LONG[(m["first"] or m["last"]).lower()]
    word = m["word"].lower()
    text = ("you " if m["next"] else "") + m["event"]
    if m["next"] and word != "when":
        fail("later", t)
    out = []
    for fields, about in awaited(word, text, c):
        if set(fields) - {"when", "while"}:
            fail("later", t)
        e, targets = then(m["do"], c, p, about)
        later = {"when": fields["when"]}
        if how:
            later["until"] = how
        if word == "whenever":
            later["every"] = True
        if "while" in fields:
            later["if"] = fields["while"]
        if targets:
            later["targets"] = targets
        out.append({"later": {**later, "do": e}})
    if len(out) != 1 and word == "when":
        fail("later", t)  # It would happen once for each of them.
    c.it = c.moved = c.last = None
    return out


DID = re.compile(r"when (?:you|they) (?:do|don't|can't)\b", re.I)


@fx.SENTENCES.append
def this_way(t, c, p, before):
    """ "When it connives this way, ..." """
    m = re.fullmatch(r"when (?:it|~) (explores|connives) this way, (.+)", t, re.I)
    if not m or not before or m[1].lower()[:-1] not in json.dumps(before[-1]):
        return None
    return [fx.reflexive(m[2], c, p)]
