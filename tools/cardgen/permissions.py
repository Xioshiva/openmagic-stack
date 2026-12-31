"""Rules that let players play cards from unusual places, or for something else
than the mana cost: "You may cast creature spells from the top of your library"."""
import re

import costs
import words
from conditions import condition
from phrases import fail
from effects import rule
from players import LASTS, clause, read, rules_for
from statics import rule as static
from words import all_of, any_of, exact_noun

WHO = {"you": "you", "any player": "each_player", "players": "each_player", "each player": "each_player"}
WHEN = [(r"once each turn", {"once": True}, None), (r"once during each of your turns", {"once": True}, "your_turn"),
        (r"during (?:each of )?your turns?", {}, "your_turn")]
SPEND = r"spend mana as though it were mana of any (color|type) to (?:cast|play) (?:it|them|that spell|those spells|spells this way)"
THIS_WAY = r"(?:if you cast a spell this way|if a spell is cast this way), "
A_SPELL = r"(?:it|that \w+(?: \w+)?|the creature)"


def played(verb, t, more, c):
    """ "Lands and cast creature spells": the filter."""
    t = t.lower().strip()
    if t in ("cards", "a card"):
        return all_of([*([] if verb == "play" else [{"not": {"type": "land"}}]), *more]) if more or verb == "cast" else "any"
    out = []
    for part in re.split(r",? (?:and|or) cast ", t):
        part = re.sub(r"^an? ", "", part)
        if verb == "play" and re.search(r"\blands?$", part):
            out.append(all_of([exact_noun(part, "graveyard", c=c), *more]))
            continue
        if part in ("cards", "card") and verb == "cast":
            part = "spells"
        if not re.search(r"\bspells?\b", part):
            fail("line", t)
        out.append(all_of([{"not": {"type": "land"}}, exact_noun(part, "stack", c=c), *more]))
        verb = "cast"
    if "a land and cast" in t:
        fail("line", t)
    return any_of(out)


def place(t, c):
    """Where the cards are: fields of the rule, and filters."""
    t = t.lower().strip()
    if t in ("the top of your library", "your graveyard", "your hand"):
        return {"from": t.split()[-1]}, []
    t = re.sub(r"^among ", "", t)
    m = re.fullmatch(r"(?:the )?cards (you own )?exiled with ~", t)
    if m:
        return {"from": "exile"}, ["exiled_with_this"] + ([{"owner": "you"}] if m[1] else [])
    m = re.fullmatch(r"cards (?:(you own) in exile|in exile (you own|your opponents own))(?: (?:with|that have) (.+?) counters? on (?:it|them))?", t)
    if m:
        own = m[1] or m[2]
        e, f = ({"from": "exile"}, [{"owner": "you"}]) if own == "you own" else ({"from": "exile", "anyones": True}, [{"owner": "opponent"}])
        return e, f + ([{"has_counter": words.counter_kind(m[3], t)}] if m[3] else [])
    m = re.fullmatch(r"(?:the )?cards(?: (?P<that>that .+?))? in (?P<whose>your graveyard|graveyards)(?: (?P<more>.+))?", t)
    if m:
        e = {"from": "graveyard"}
        if m["whose"] == "graveyards":
            e["anyones"] = True
        f = [exact_noun("cards " + x, "graveyard", c=c) for x in (m["that"], m["more"]) if x]
        return e, f
    fail("line", t)


PLACE = (r"(?P<place>the top of your library|your graveyard|your hand|(?:among )?(?:the )?cards (?:you own )?exiled with ~|"
         r"among cards you own in exile(?: with .+)?|(?:among )?cards in exile your opponents own(?: with .+?)?|among cards (?:that .+? )?in (?:your graveyard|graveyards).*)")
PAID = r"by (?P<paid>.+?) (?P<how>in addition to (?:paying )?(?:its|their) other costs?|rather than paying (?:its|their|the) mana costs?)"


def instead(t, c):
    """What is paid. Paying life for the mana value is about the spell."""
    m = re.fullmatch(r"(?:pay|paying) life equal to (?:its|their|the spell's|that spell's) mana values?", t, re.I)
    if m:
        return [{"pay_life": {"mana_value_of": "this"}}]
    # "by removing a counter": as a cost is written.
    t = re.sub(r"^(\w+?)(?:ing) ", lambda m: {"sacrific": "sacrifice", "remov": "remove", "exil": "exile"}.get(m[1].lower(), m[1]) + " ", t)
    if re.search(r"\b(it|its|that spell)\b", t):
        m = re.fullmatch(r"discard a card that shares a color with that spell", t, re.I)
        if m:
            return [{"discard": {"what": {"shares": {"what": "color", "with": "this"}}}}]
        fail("cost", t)
    return costs.parse(t, c)


def permission(t, c):
    """(who, the rule, condition) for one sentence, or None."""
    e, conds = {}, []
    while True:
        for pattern, fields, cond in WHEN:
            m = re.match(pattern + ", ", t, re.I)
            if m:
                e.update(fields)
                conds += [cond] if cond else []
                break
        else:
            m = re.match(r"as long as (.+?), (?=(?:you|any player|players|each player) may |rather )", t, re.I)
            if not m:
                break
            conds.append(condition(m[1], c))
        t = t[m.end():]
    cond = conds[0] if len(conds) == 1 else {"all": conds} if conds else None
    # "You may pay {0} rather than pay the mana cost for spells you cast."
    m = (re.fullmatch(r"(?P<who>you) may (?P<cost>.+?) rather than pay the mana cost for (?P<what>.+?spells?) (?:that )?you cast(?: from (?P<hand>your hand|exile))?(?P<more> .+)?", t, re.I)
         or re.fullmatch(r"rather than pay the mana cost for (?P<what>a spell), (?P<who>its controller) may (?P<cost>.+)", t, re.I)
         or re.fullmatch(r"(?P<who>you) may (?P<cost>.+?) rather than pay the mana cost for (?P<what>spells)(?: you cast)?(?P<more> .+)?", t, re.I))
    if m:
        g = m.groupdict()
        paid = instead(g["cost"], c)
        what = exact_noun(re.sub(r"^an? ", "", (g["what"] + (g.get("more") or "")).lower()), "stack", c=c)
        if g.get("hand") == "exile":
            what = all_of([what, {"in_zone": "exile"}])  # Only cards that may be cast from there anyway.
        elif g.get("hand"):
            e["from"], what = "hand", all_of([x for x in ({"not": {"type": "land"}}, what) if x != "any"])
        if what != "any":
            e["what"] = what
        if paid == [{"mana": "{0}"}] or paid == ["{0}"]:
            e["free"] = True
        else:
            e["cost"] = costs.short(paid)
        return "each_player" if g["who"].lower() == "its controller" else "you", e, cond
    m = re.match(r"(you|any player|players|each player) may (play|cast) ", t, re.I)
    if not m:
        return None
    who, verb = WHO[m[1].lower()], m[2].lower()
    t = t[m.end():]
    q = re.search(r",? and (?:you|they) may " + SPEND + "$", t, re.I)
    if q:
        e["any_mana"], t = q[1].lower(), t[:q.start()]
    q = re.search(r"(?:,? and (?:(?:you|they) may cast them )?)?as though (?:they|it) had flash$", t, re.I)
    if q:
        e["flash"], t = True, t[:q.start()].rstrip()
    q = re.search(r" without paying (?:its|their) mana costs?$", t, re.I)
    if q:
        e["free"], t = True, t[:q.start()]
    q = re.search(" " + PAID + "$", t, re.I)
    if q:
        e["cost" if q["how"].startswith("rather") else "plus"] = costs.short(instead(q["paid"], c))
        t = t[:q.start()]
    t = re.sub(r"^(a card|cards)( you own)? exiled with ~", r"\1 from among cards\2 exiled with ~", t, flags=re.I)
    m = re.fullmatch(r"(?P<what>.+?) from " + PLACE + r"(?P<more> (?:with|that|if) .+)?", t, re.I)
    if m:
        where, f = place(m["place"], c)
        e.update(where)
        more = (m["more"] or "").lower()
        more = re.sub(r"^ if it shares ", " that shares ", more)
        if more.startswith(" if"):
            fail("line", t)
        if more and " cast " in m["what"]:
            fail("line", t)
        what = played(verb, m["what"] + more if more else m["what"], f, c)
        if f and m["what"].lower() in ("cards", "a card"):
            what = all_of(f + ([] if verb == "play" else [{"not": {"type": "land"}}]))
    elif ("free" in e or "cost" in e or "flash" in e) and verb == "cast":
        what = exact_noun(re.sub(r"^an? ", "", t.lower()), "stack", c=c)
        what = all_of([x for x in [what] if x != "any"] + [{"not": {"type": "land"}}]) if what != "any" else "any"
    else:
        return None
    if what != "any":
        e["what"] = what
    return who, e, cond


def this_way(t, e, c):
    """What the sentences after it say about spells that are cast like that."""
    m = re.fullmatch(r"if a spell cast this way would be put into (?:your|a|its owner's) graveyard, exile it instead", t, re.I)
    if m:
        return {"exile_after": True}
    m = re.fullmatch(r"mana of any type can be spent to cast (?:those spells|them|it)", t, re.I)
    if m:
        return {"any_mana": "type"}
    m = re.fullmatch(THIS_WAY + r"(.+)", t, re.I)
    if not m:
        return None
    t = m[1]
    m = re.fullmatch(r"you may " + SPEND, t, re.I)
    if m:
        return {"any_mana": m[1].lower()}
    if re.fullmatch(r"you may cast it as though it had flash", t, re.I):
        return {"flash": True}
    m = re.fullmatch(r"(?:you )?(?:pay|paying) (.+?) rather than pay(?:ing)? its mana cost", t, re.I)
    if m:
        return {"cost": costs.short(instead("pay " + m[1], c))}
    m = re.fullmatch(A_SPELL + r" enters with an? (.+?) counter on it", t, re.I)
    if m:
        return {"gives": [{"enters_with": {"counters": [[words.counter_kind(m[1], t), 1]]}}]}
    return None


@static(r"(?=.*\bmay (?:play|cast) |.*rather than pay the mana cost)(?:.+)")
def s_permission(m, c, p):
    text = re.sub(r"mana value x or less(.*), where x is ([^.]+)", r"mana value less than or equal to \2\1", m[0], flags=re.I)
    sentences = re.split(r"(?<=[^.\"])\. ", text.rstrip("."))
    found = permission(sentences[0], c)
    if found is None:
        fail("line", m[0])
    who, e, cond = found
    for t in sentences[1:]:
        more = this_way(t, e, c)
        if more is None or set(more) & set(e):
            fail("line", m[0])
        e.update(more)
    return rules_for([(who, [{"may_play": tidy(e)}], cond)])


def tidy(e):
    order = ["from", "what", "anyones", "free", "cost", "plus", "once", "flash", "any_mana", "exile_after", "gives"]
    return {k: e[k] for k in order if k in e}


# ---- For a while: "you may cast spells from your graveyard this turn" ----

@clause(r"you may (?:play|cast) (?P<one>an? )?.+")
def p_permission(m, c):
    found = permission(m[0], c)
    if found is None:
        fail("rule for a player", m[0])
    who, e, cond = found
    if m["one"]:
        e["once"] = True
    return who, [{"may_play": tidy(e)}], cond


@clause(r"you may look at the top card of your library any time")
def p_look(m, c):
    return "you", [{"sees_top_card": {}}], None


@rule(r"(?P<until>until end of turn|this turn), (?P<what>you may look at the top card of your library any time,? and you may (?:play|cast) .+)")
def r_look_and_play(m, c, p):
    return rules_for(read(m["what"], c), until="end_of_turn")


@rule(r"(?P<what>you may (?:play|cast) .+?) (?P<until>until end of turn|this turn)|(?P<first>until end of turn|this turn), (?P<then>you may (?:play|cast) .+)")
def r_for_a_while(m, c, p):
    found = permission(m["what"] or m["then"], c)
    if found is None:
        fail("rule for a player", m[0])
    return rules_for(read(m["what"] or m["then"], c), until="end_of_turn")


@rule(r"you may cast (?P<what>.+?) (?P<until>" + "|".join(LASTS) + r") (?P<how>as though (?:it|they) had flash)")
def r_flash(m, c, p):
    return rules_for(read(f"you may cast {m['what']} {m['how']}", c), until=LASTS[m["until"].lower()])
