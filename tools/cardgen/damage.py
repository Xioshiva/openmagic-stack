"""Damage that is prevented, doubled or dealt to something else: "prevent all combat
damage that would be dealt to target creature this turn", "if a source you
control would deal damage to an opponent, it deals double that damage instead".

One sentence becomes one or two changes, see `change_damage` in CARD_FORMAT.md.
What happens because of it ("you gain life equal to the damage prevented this
way") is `then` in the change."""
import json
import re

import conditions
import effects as fx
import phrases
import statics
from phrases import HOST, N, Unsupported, fail, known, objects, recipient, value
from words import all_of, any_of, exact_noun, number, type_filter

K = r"(?:(?P<kind>combat|noncombat) )?"
TO, BY = r"(?: to (?P<to>(?:[^,]+, )+or [^,]+|.+?))?", r"(?: by (?P<by>.+?))?"
OUTCOME = r", (?P<do>.+)"
FORMS = [(re.compile(p, re.I), what) for p, what in (
    (r"prevent all " + K + r"damage that would be dealt to and dealt by (?P<both>.+)", "stop"),
    (r"prevent all " + K + r"damage(?: that would be dealt" + TO + BY + ")?", "stop"),
    (r"prevent all " + K + r"damage that would be dealt by (?P<by>.+?) to (?P<to>.+)", "stop"),
    (r"prevent all " + K + r"damage (?:that )?(?P<by>.+?) would deal" + TO, "stop"),
    (r"prevent the next (?P<n>" + N + r"|x) " + K + r"damage that would be dealt" + TO + BY, "stop"),
    (r"prevent the next (?P<n>" + N + r"|x) " + K + r"damage that (?P<by>.+?) would deal" + TO, "stop"),
    (r"(?P<next>the next time) (?P<by>.+?) would deal " + K + r"damage" + TO + OUTCOME, "do"),
    (r"(?P<next>the next time) " + K + r"damage would be dealt" + TO + BY + OUTCOME, "do"),
    (r"(?:if|each time) (?P<by>.+?) would deal (?:(?P<size>" + N + r") or (?P<more>more|less) )?" + K + r"damage" + TO + OUTCOME, "do"),
    (r"if (?P<by>.+?) would deal an amount of " + K + r"damage less than (?P<under>.+?)" + TO + OUTCOME, "do"),
    (r"if " + K + r"damage would be dealt" + TO + BY + OUTCOME, "do"),
    (r"if (?P<to>.+?) would be dealt " + K + r"damage" + OUTCOME, "do"),
    (r"all " + K + r"damage that would be dealt" + TO + BY + r" is dealt to (?P<onto>.+?) instead", "onto"),
    (r"the next (?P<n>" + N + r"|x) " + K + r"damage that would be dealt" + TO + BY + r" is dealt to (?P<onto>.+?) instead", "onto"),
    (r"the next (?P<n>" + N + r"|x) " + K + r"damage that (?P<by>.+?) would deal" + TO + r" is dealt to (?P<onto>.+?) instead", "onto"),
    (r"double all " + K + r"damage (?:that )?(?P<by>.+?) would deal" + TO, "double"),
)]
FIRST = re.compile(r"(?:prevent (?:all|the next)|the next (?:time|" + N + r"|x)|if .+ would (?:be )?deal|each time .+ would deal|if .*damage would be dealt|all .*damage that would|double all) ?.*", re.I)
PREVENTED = "prevented"  # what `amount` is where "the damage prevented this way" is known


# ---- From what, to what ----

def split(t, read):
    """Reads "X or Y" as a whole, or both parts of it."""
    why = None
    try:
        return [read(t)]
    except Unsupported as e:
        why = e
    for m in reversed(list(re.finditer(r",? (?:and/or|and|or) |, ", t))):
        try:
            return split(t[:m.start()], read) + split(t[m.end():], read)
        except Unsupported:
            continue
    raise why


def one_source(t, c):
    if t in ("a source", "any source", "sources"):
        return "any"
    if t in HOST:
        return "host"
    if t == "~":
        return "this"
    if re.search(r"\b(?:instant|sorcery)$", t):
        fail("damage", t)  # half of "instant or sorcery spells"
    if re.match(r"(?:one or two |up to \w+ |x |another )?(?:target|the target)\b|(?:that|those|the|each of) |(?:it|them)$", t):
        s = objects(t, c)
        return s if s in ("this", "host") else {"is": s}
    return kind_of_source(re.sub(r"^(?:an?|any|each|all) (?=.)", "", t), c)


def kind_of_source(t, c):
    m = re.fullmatch(r"(?P<what>.*?)\bsources?(?P<more> .+)?", t)
    if not m:
        spell = re.search(r"\bspells?\b", t)
        f = exact_noun(t, "stack", c) if spell else exact_noun(t, c=c)
        return all_of([f, {"in_zone": "stack"}]) if spell else f
    # Spells and permanents alike.
    what, more = m["what"].strip(), m["more"] or ""
    q = re.fullmatch(r"(another |other )?instant or sorcery", what)
    if q:
        f = any_of([type_filter("instant"), type_filter("sorcery")])
        return all_of([f, exact_noun((q[1] or "") + "permanent" + more, c=c)])
    q = re.fullmatch(r"(\w+) or (\w+)", what)
    if q:
        parts = [exact_noun(x + " permanent", c=c) for x in q.groups()]
        return all_of([any_of(parts), exact_noun("permanent" + more, c=c)])
    return exact_noun(f"{what} permanent{more}".strip(), c=c)


def source(t, c):
    """What deals the damage, as a filter."""
    t = t.lower().strip()
    m = re.fullmatch(r"an? (?P<what>.*?)source of your choice(?P<more> .+)?", t) or re.fullmatch(
        r"an? (?P<what>(?:.* )?(?:creature|artifact|permanent)) of your choice(?P<more> .+)?", t)
    if m:
        if c.picks is None or c.picks:
            fail("choice", t)
        spells = "source of" in t
        what = m["what"] + ("source" if spells else "") + (m["more"] or "")
        e = {"from": "damage_sources" if spells else {"each": "any"}}
        f = kind_of_source(what, c)
        if f != "any":
            e["what"] = f
        c.picks.append({"pick": e})
        # It still has to be one of that kind as it deals the damage (rule 609.7b).
        return all_of([{"is": "picked"}, f]) if f != "any" else {"is": "picked"}
    return any_of(split(t, lambda x: one_source(x, c)))


PLAYERS = {"you": "you", "yourself": "you", "a player": "each_player", "players": "each_player", "any player": "each_player", "a permanent or player": "all",
           "an opponent": "each_opponent", "opponents": "each_opponent", "your opponents": "each_opponent", "one of your opponents": "each_opponent",
           "one or more players": "each_player", "any permanent or player": "all", "opponent": "each_opponent"}
KINDS = {"you": "you", "each_opponent": "opponent", "each_player": "player"}


def one_target(t, c):
    """What the damage is for: players, permanents or both, and what "it" is then."""
    if t in PLAYERS:
        s = PLAYERS[t]
        return ("all", "all", "damaged") if s == "all" else (s, None, None)
    if t in ("that player", "defending player", "the chosen player", "enchanted player", "target player", "target opponent"):
        from phrases import player
        return player(t, c), None, None
    if t in ("that permanent or player", "that player or permanent"):
        # "Choose any target. ... ~ deals that much damage to that permanent or player."
        i = [i for i, x in enumerate(c.targets) if x["what"] == "any_target"]
        return {"target": i[0]} if len(i) == 1 else fail("damage", t), None, None
    if t in HOST:
        return None, "host", "host"
    if t == "~":
        return None, "this", "this"
    if re.search(r"\btarget\b", t) or re.match(r"(?:that|those|the|each of) |(?:it|them|him|her)$", t):
        s = objects(re.sub(r"^(?:him|her)$", "it", t), c)
        if s in ("this", "host"):
            return None, s, s
        there = isinstance(s, dict) and "target" in s and json.dumps(c.targets[s["target"]])
        return s if there and ("any_target" in there or "player" in there) else None, {"is": s}, s
    f = exact_noun(re.sub(r"^(?:an?|any|each|all|one or more) (?=.)", "", t), c=c)
    return None, f, "damaged"


def target(t, c):
    """The field `to`, and what "it" is afterwards."""
    if t is None:
        return None, None
    parts = split(t.lower().strip(), lambda x: one_target(x, c))
    players, permanents, its = zip(*parts)
    if "all" in players:
        return None, "damaged"
    players = [x for x in players if x is not None]
    permanents = [x for x in permanents if x is not None]
    it = its[0] if len(its) == 1 else None
    if not permanents and len(players) == 1 and isinstance(players[0], str) and players[0] in KINDS:
        return KINDS[players[0]], it
    if not players and permanents == [{"type": "creature"}]:
        return "creature", it
    e = {}
    if players:
        e["players"] = players[0] if len(players) == 1 else {"together": players}
    if permanents:
        e["permanents"] = any_of(permanents)
    return e, it


# ---- What happens to it ----

HOW = r"(?:it|that source|that spell|that creature)"
WHOM = (r"(?: (?:to|dealt to) (?:that|you|it|the|enchanted|equipped|~)(?:[ \w']+?)??)?")
MORE = [(re.compile(p, re.I), f) for p, f in (
    (r"prevent that damage", lambda m, c: {"prevent": "that_much"}),
    (r"prevent (" + N + r"|x) of that damage", lambda m, c: {"prevent": value(m[1], c)}),
    (r"prevent all but (" + N + r"|x) of that damage", lambda m, c: {"prevent": {"plus": ["that_much", minus(value(m[1], c))]}}),
    (r"prevent (" + N + r") damage that spell would deal to that permanent or player", lambda m, c: {"prevent": number(m[1])}),
    (r"prevent half that damage, rounded (up|down)", lambda m, c: {"prevent": half(m[1])}),
    (r"(?:instead )?" + HOW + r" deals (double|twice|triple) that (?:much )?damage" + WHOM + r"(?: instead)?",
     lambda m, c: {"times": 3 if m[1].lower() == "triple" else 2}),
    (r"(?:instead )?" + HOW + r" deals that much damage (plus|minus) (" + N + r"|x)" + WHOM + r"(?: instead)?",
     lambda m, c: {"plus": value(m[2], c) if m[1].lower() == "plus" else minus(value(m[2], c))}),
    (r"(?:instead )?" + HOW + r" deals that much damage plus an amount of damage equal to (.+?)(?: instead)?", lambda m, c: {"plus": value(m[1], c)}),
    (HOW + r" deals (" + N + r"|x) damage" + WHOM + r" instead", lambda m, c: {"becomes": value(m[1], c)}),
    (HOW + r" deals damage equal to (.+?) instead", lambda m, c: {"becomes": value(m[1], c)}),
    (HOW + r" deals half that damage, rounded (up|down)(?:," + WHOM + ")? instead", lambda m, c: {"becomes": half(m[1])}),
    (r"(?:that damage is dealt to (?P<a>.+?)|" + HOW + r" deals that damage to (?P<b>.+?)) instead", lambda m, c: {"onto": onto(m["a"] or m["b"], c)}),
)]


def minus(v):
    return -v if isinstance(v, int) else {"times": [-1, v]}


def half(way):
    return {"half": {"of": "that_much", **({"rounded_up": True} if way.lower() == "up" else {})}}


def onto(t, c, it=None):
    """Who or what gets the damage instead."""
    if it is not None:
        # "All damage that would be dealt to it is dealt to its controller."
        if t.lower() == "its controller" and it != "damaged":
            return {"controller_of": it}
        t = re.sub(r"^(?:it|that creature)$", "~", t) if t.lower() == "it" else t
    t = re.sub(r"^(?:that source's controller|its controller|the source's controller|that spell's controller)$", "that player", t.lower().strip())
    if t == "that player":
        return "that_player"
    if t == "itself":
        return "that"
    if t in ("you", "~", *HOST) or t.startswith(("any target", "target ", "another target ", "that creature", "the chosen ")):
        if t == "you":
            return "you"
        return known(t, c) if t in ("~", *HOST) else objects(t, c)
    fail("damage", t)


def outcome(t, c, p, e, it):
    """What stands after the comma. Changes `e`."""
    t = re.sub(r"^(.+?) instead, where X is (.+)$", r"\1, where X is \2 @instead", t)
    x = re.fullmatch(r"(.+?), where X is (.+?)( @instead)?", t, re.I)
    old = c.x
    if x:
        t, c.x = x[1] + (" instead" if x[3] else ""), value(x[2], c)
    try:
        for rx, f in MORE:
            m = rx.fullmatch(t)
            if m:
                e.update(f(m, c))
                return
        m = re.fullmatch(r"instead that source deals that much damage to you and (.+)", t, re.I)
        if m:
            e["then"] = after([m[1]], c, p, it)
            return
        m = re.fullmatch(r"prevent that damage(?:, then |, | and )(.+)", t, re.I)
        if m:
            e["prevent"] = "that_much"
            e["then"] = after([m[1]], c, p, it)
            if "that_much" in json.dumps(e["then"]) and not re.search(WAY, m[1], re.I):
                e["anyway"] = True  # also if it can't be prevented
            return
        m = re.fullmatch(r"(?:instead (.+)|(.+?) instead)", t, re.I)
        if m and not re.search(r"\bdamage\b|\bprevent\b", t, re.I):
            # Not a prevention, but no damage either. "That player" would have been dealt it.
            e["becomes"] = 0
            e["then"] = after([m[1] or m[2]], c, p, it, "that_player" if THEIR.search(t) else "damaged")
            return
        fail("damage", t)
    finally:
        c.x = old


THEIR = re.compile(r"\b(?:that|the) source's controller\b", re.I)
WAY = r"(?:prevented )?this way"


def after(texts, c, p, it, they="that_player"):
    """The effects that come from it. In them, `that` dealt the damage."""
    names = ("it", "they", "amount", "moved", "last", "pair", "event", "about_spell")
    keep = {k: getattr(c, k) for k in names}
    c.it, c.they, c.amount, c.moved, c.last, c.pair, c.event, c.about_spell = it, they, PREVENTED, None, None, None, None, False
    out = []
    try:
        for t in texts:
            out += fx.sentence(THEIR.sub("that player", t), c, p, out)
    finally:
        for k, v in keep.items():
            setattr(c, k, v)
    return out


@phrases.NUMBERS.append
def n_prevented(t, c):
    if c.amount == PREVENTED and re.fullmatch(r"(?:the )?(?:amount of )?(?:1 )?damage prevented this way", t):
        return "that_much"
    return None


# ---- Whole sentences ----

TIMES = [(r"^until your next turn, ", "your_next_turn"), (r" until your next turn$", "your_next_turn"), (r"^until end of turn, ", None),
         (r" this turn(?= |$|,)", None), (r" until end of turn$", None), (r" this combat(?= |$|,)", "end_of_combat")]


def timed(t):
    """The sentence without "this turn", and how long that is, if it says so."""
    for pattern, until in TIMES:
        new, n = re.subn(pattern, "", t, count=1, flags=re.I)
        if n:
            return new, {"until": until} if until else {}
    return t, None


def changes(t, c, p):
    """The changes that a sentence describes: the change, "it" afterwards, and
    what else the effect needs. None if it is about something else."""
    if not FIRST.fullmatch(t) or not re.search(r"\bdamage\b", t):
        return None
    why = None
    for rx, way in FORMS:
        m = rx.fullmatch(t)
        if not m:
            continue
        saved = c.save()
        n = len(c.picks) if c.picks is not None else 0
        try:
            return change(m, way, c, p)
        except Unsupported as e:
            why = why or e
            c.load(saved)
            if c.picks is not None:
                del c.picks[n:]
    if why is None:
        return None  # "If {W} was spent to cast this spell, prevent ..."
    raise why


def change(m, way, c, p):
    g = m.groupdict()
    e, more = {}, {}
    if g.get("kind"):
        e["combat"] = g["kind"].lower() == "combat"
    if g.get("both"):
        to, it = target(g["both"], c)
        f = source(g["both"] if it not in ("this", "host") else {"this": "~", "host": "enchanted creature"}[it], c) if not isinstance(it, dict) else {"is": it}
        return [({**({"to": to} if to is not None else {}), **e, "prevent": "that_much"}, it), ({"from": f, **e, "prevent": "that_much"}, it)], more
    cond = None
    to = g.get("to")
    q = to and re.fullmatch(r"(.+?) while (.+)", to, re.I)
    if q:
        to, cond = q[1], q[2]
    if g.get("by"):
        q = re.fullmatch(r"(.+?) while (.+)", g["by"], re.I)
        f = source(q[1] if q else g["by"], c)
        cond = q[2] if q else cond
        if f != "any":
            e["from"] = f
    if way == "do" and not g.get("next") and to and "one or more" in to and " and" in to:
        fail("damage", to)  # so much of all of it, divided
    t, it = target(to, c)
    if t is not None:
        e["to"] = t
    if cond:
        keep, c.it = c.it, it
        e["if"] = conditions.condition(cond, c)
        c.it = keep
    if g.get("size"):
        e["at_least" if g["more"].lower() == "more" else "at_most"] = number(g["size"])
    if g.get("under"):
        e["at_most"] = {"plus": [value(g["under"], c), -1]}
    if g.get("n"):
        more["amount"] = value(g["n"], c)
    if g.get("next"):
        more["next"] = True
    if way == "stop":
        e["prevent"] = "that_much"
    elif way == "double":
        e["times"] = 2
    elif way == "onto":
        e["onto"] = onto(g["onto"], c, it or "damaged")
    else:
        outcome(g["do"], c, p, e, it)
    if it is not None and it != "damaged":
        c.it, c.moved = it, None
    return [(e, it)], more


FOLLOWS = [(re.compile(p, re.I), kind) for p, kind in (
    (r"if damage is " + WAY + r", (.+)", "if"),
    (r"when damage is " + WAY + r", (.+)", "when"),
    (r"(?:if|whenever) damage from an? (?P<from>.+?)(?P<source> source)? is " + WAY + r"(?: this turn)?, (.+)", "from"),
    (r"(.+?\bdamage prevented this way\b.*)", "all"),
)]


def follow(t, c, p, it):
    """ "You gain life equal to the damage prevented this way." """
    for rx, kind in FOLLOWS:
        m = rx.fullmatch(t)
        if not m:
            continue
        text = m[m.lastindex]
        if kind == "when":
            keep = c.it, c.they, c.amount, c.last, c.event, c.about_spell
            c.it, c.they, c.amount, c.last, c.event, c.about_spell = it, "that_player", PREVENTED, None, None, False
            try:
                # Not if it couldn't be prevented.
                then = [fx.reflexive(THEIR.sub("that player", text), c, p)]
                return [{"if": {"is": conditions.at_least("that_much", 1), "then": then}}]
            finally:
                c.it, c.they, c.amount, c.last, c.event, c.about_spell = keep
        if kind == "from":
            f = kind_of_source(m["from"].lower() + " source", c) if m["source"] else exact_noun(m["from"].lower(), c=c)
            out = after([text], c, p, "that")
            fits = {"matches": ["that", f]}
            if t.lower().startswith("whenever"):
                out, fits = [{"when_you_do": {"effects": out}}], {"all": [conditions.at_least("that_much", 1), fits]}
            return [{"if": {"is": fits, "then": out}}]
        out = after([text], c, p, it)
        if kind == "if" and '"that_much"' not in json.dumps(out):
            out = [{"if": {"is": conditions.at_least("that_much", 1), "then": out}}]
        return out
    return None


def plain(e):
    """The next damage to one thing has its own short form."""
    e = e["change_damage"]
    to = e["how"].get("to")
    if set(e) != {"how", "amount"} or e["how"] != {"to": to, "prevent": "that_much"}:
        return None
    if isinstance(to, dict):
        s, f = to.get("players"), to.get("permanents")
        if f is None or f == {"is": s}:
            to = s
        elif s is None and (f in ("this", "host") or isinstance(f, dict) and list(f) == ["is"]):
            to = f if isinstance(f, str) else f["is"]
        else:
            return None
    return {"prevent_damage": {"to": to, "amount": e["amount"]}} if to not in ("creature", "player", "opponent", "anything", None) else None


def sentence(t, c, p, before):
    """The same as an effect that lasts for a while."""
    last = before[-1] if before and isinstance(before[-1], dict) else {}
    if "prevent_damage" in last and c.prevented and re.search(r"\bthis way\b", t):
        last = before[-1] = c.prevented[1]
    last = last.get("change_damage")
    if last and re.search(r"\bthis way\b", t):
        it = c.prevented[0]
        out = follow(t, c, p, it)
        if out is not None:
            if len(before) > 1 and "change_damage" in str(before[-2]):
                fail("damage", t)
            last["how"].setdefault("then", []).extend(out)
            return []
    short, until = timed(t)
    if re.match(r"if [^,]+, (?:the next time|prevent) ", short, re.I) and not re.match(r"if [^,]*\bwould\b", short, re.I):
        return None  # "If you win the flip, the next time ..."
    if not FIRST.fullmatch(short) or not re.search(r"\bdamage\b", short):
        return None
    m = re.fullmatch(r"prevent the next (" + N + r"|x) damage that would be dealt to (each (?!of\b).+)", short, re.I)
    if m and until == {}:
        return [{"prevent_damage": {"to": r, "amount": value(m[1], c)}} for r in recipient(m[2], c)]
    if until is None or re.search(r" if [^,]+$", short) and not short.lower().startswith("if "):
        return None
    m = re.fullmatch(r"prevent the next (" + N + r"|x) damage that would be dealt to any number of targets, divided as you choose", short, re.I)
    if m and until == {}:
        v = value(m[1], c)
        s = c.target("any_target", 0, v if isinstance(v, int) else 99, divide=v)
        return [{"prevent_divided": s["target"]}]
    if re.fullmatch(r"prevent all combat damage(?: that would be dealt)?", short, re.I) and not until:
        return ["prevent_all_combat_damage"]
    got = changes(short, c, p)
    if got is None:
        return None
    found, more = got
    out = [{"change_damage": {"how": how, **until, **more}} for how, _ in found]
    c.prevented = found[0][1], out[0]
    small = plain(out[0])
    if "amount" in more and re.search(r"\band each \b|\beach of\b", short):
        # So much for each of them.
        return [small] if small else fail("damage", t)
    return [small] if small else out


fx.SENTENCES.insert(0, sentence)


@fx.rule(r"((?:until (?:your next turn|end of turn), )?(?:prevent (?:all|the next)|the next|if|all|double all) .*\bdamage\b.+)")
def r_change(m, c, p):
    return sentence(m[1], c, p, []) or fail("damage", m[0])


@statics.rule(r"((?:prevent all|if|double all|all (?:\w+ )?damage) .*\bdamage\b.*|all damage that .+)")
def s_change(m, c, p):
    first, *rest = fx.sentences(m[1])
    got = changes(first, c, p)
    if got is None:
        fail("line", m[0])
    found, more = got
    if more or rest and len(found) > 1:
        fail("line", m[0])
    how, it = found[0]
    if rest:
        out = []
        for t in rest:
            x = follow(t, c, p, it)
            out += after([t], c, p, it) if x is None else x
        how.setdefault("then", []).extend(out)
    if c.targets:
        fail("line", m[0])
    return [{"change_damage": how} for how, _ in found]
