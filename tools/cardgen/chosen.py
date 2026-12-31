"""What is chosen for a card: a colour, a type, a name, a player, a word. And
effects that last for as long as something is true."""
import json
import re

import costs
import effects as fx
import itself
import protect
import statics
import words
from conditions import condition
from phrases import N, fail, objects, value
from words import COLORS, TYPES, Unsupported, exact_noun

TOPIC = {"color": "color", "creature type": "creature_type", "basic land type": "land_type", "land type": "land_type",
         "card type": "card_type", "name": "name", "player": "player", "number": "number"}


def types(t):
    """ "artifact, creature, or land" """
    out = [w for w in re.split(r", or |, | or ", t) if w]
    return out if len(out) > 1 and all(w in TYPES for w in out) else None


def what(t):
    """What "a creature type" and the like offer, what it is about, and how
    many are chosen. None if it is something else."""
    t = t.lower()
    m = re.fullmatch(r"(a|two|three) (?:different )?colors?", t)
    if m:
        return "color", "color", words.number(m[1])
    m = re.fullmatch(r"a color other than (\w+)", t)
    if m and m[1] in COLORS:
        return {"colors": [c for w, c in COLORS.items() if w != m[1]]}, "color", 1
    if t == "a creature type":
        return "creature_type", "creature_type", 1
    m = re.fullmatch(r"a creature type other than (\w+)", t)
    if m and m[1] in words.SUBTYPES:
        return {"creature_type_but": [words.SUBTYPES[m[1]]]}, "creature_type", 1
    if t == "odd or even":
        return {"word": ["odd", "even"]}, "word", 1
    if t == "a permanent type":
        return {"card_type": sorted(set(TYPES) - {"instant", "sorcery", "kindred"})}, "card_type", 1
    if t == "a basic land type":
        return "basic_land_type", "land_type", 1
    if t == "a land type":
        return "land_type", "land_type", 1
    if t == "a card type":
        return {"card_type": sorted(TYPES)}, "card_type", 1
    if types(t):
        return {"card_type": types(t)}, "card_type", 1
    m = re.fullmatch(r"a card type other than (\w+)(?: or (\w+))?", t)
    if m and all(w in TYPES for w in m.groups() if w):
        return {"card_type": sorted(set(TYPES) - set(m.groups()))}, "card_type", 1
    m = re.fullmatch(r"an? ((?:(?! and ).)*?) ?card name( other than a basic land card name)?", t)
    if m:
        f = exact_noun(m[1] + " card", "hand") if m[1] else "any"
        if m[2]:
            f = words.all_of([f, {"not": {"all": [{"supertype": "basic"}, {"type": "land"}]}}])
        return {"name": f}, "name", 1
    if t in ("a player", "an opponent"):
        return {"player": "each_player" if "player" in t else "each_opponent"}, "player", 1
    m = re.fullmatch(r"a number between (" + N + ") and (" + N + ")", t)
    if m:
        return {"number": [words.number(m[1]), words.number(m[2])]}, "number", 1
    return None


def topics(text):
    """What the text of a card chooses."""
    out = set()
    for m in re.finditer(r"\bchooses? ([a-z ,]+?)(?=[.,]| and |$)|\b(?:becomes?|from|of) the ([a-z ]+?)(?: or colors)? of (?:your|its controller's) choice", text.lower()):
        if m[2]:
            out.add(TOPIC.get(m[2]))
            continue
        for part in (m[1], text.lower()[m.start(1):].split(".")[0]):
            try:
                w = what(part.strip())
            except Unsupported:
                w = None
            if w:
                out.add(w[1])
    for m in re.finditer(r"\bchoose (?:an? [a-z ]+? and )(an? [a-z ]+)", text.lower()):
        try:
            w = what(m[1])
        except Unsupported:
            w = None
        if w:
            out.add(w[1])
    if "choose the name of" in text.lower():
        out.add("name")
    if re.search(r"\bchooses? a number between \d", text.lower()):
        out.add("number")
    return out - {None}


def choices(t):
    """The effects for "a color and an opponent"."""
    out = []
    for part in [t] if what(t) else t.split(" and "):
        w = what(part)
        if not w:
            return None
        e = {"what": w[0]}
        if w[2] != 1:
            e["count"] = w[2]
        out.append({"choose": e})
    return out


# ---- As it enters ----

def as_enters(d, effects):
    itself.add(d, {"as_enters": effects})


@itself.rule(r"(?:(~ enters(?: the battlefield)? tapped)\. )?as (?:~|it) enters, (?:secretly )?choose (.+)")
def i_choose(conv, m, d, c):
    e = choices(m[2])
    if not e or "secretly" in m[0]:
        fail("choice", m[0])
    if m[1]:
        itself.enters(d, tapped=True)
    as_enters(d, e)


@itself.rule(r"as ~ enters, you may (pay .+?|reveal .+?)\. if you don't, (?:~|it) enters tapped")
def i_or_tapped(conv, m, d, c):
    parts = costs.parse(m[1], c)
    as_enters(d, [{"pay": {"cost": costs.short(parts), "else": [{"enter": {"tapped": True}}]}}])


def enters_with_choice(options):
    """One of several counters or keywords."""
    e = [{"choose": {"what": {"word": options}}}]
    for o in options:
        if o == "haste":
            fail("enters", o)
        e.append({"if": {"is": {"chose": o}, "then": [{"enter": {"counters": [[words.counter_kind(o, o), 1]]}}]}})
    return e


@itself.rule(r"~ enters with your choice of an? " + words.KIND + r" counter(?:, an? " + words.KIND + r" counter,)? or an? " + words.KIND + r" counter on it")
def i_counter_choice(conv, m, d, c):
    as_enters(d, enters_with_choice([k for k in m.groups() if k]))


@itself.rule(r"~ enters with your choice of a \+1/\+1 counter on it or haste")
def i_riot(conv, m, d, c):
    as_enters(d, RIOT)


RIOT = [{"may": {"do": [{"enter": {"counters": [["+1/+1", 1]]}}],
                 "otherwise": [{"modify": {"what": "this", "gives": [{"add_keyword": "haste"}], "until": "forever"}}]}}]


@fx.rule(r"(.+?) (?:(gets? [^ ]+) and )?gains? your choice of (.+) until end of turn")
def r_one_of(m, c, p):
    """ "Target creature gains your choice of flying or haste until end of turn." """
    words_ = [w for w in re.split(r", or |, | or ", m[3].lower()) if w]
    if len(words_) < 2 or not all(w in words.KEYWORDS for w in words_):
        fail("choice", m[0])
    out = [{"choose": {"what": {"word": words_}}}]
    if m[2]:
        out += fx.one(m[1] + " " + m[2] + " until end of turn", c, p)
        s = out[-1]["modify"]["what"]
    else:
        s = objects(m[1], c)
    return out + [{"if": {"is": {"chose": w}, "then": [{"modify": {"what": s, "gives": [{"add_keyword": words.KEYWORDS[w]}]}}]}} for w in words_]


# ---- Instructions ----

@fx.rule(r"(?:you )?choose (.+)")
def r_choose(m, c, p):
    e = choices(m[1])
    if not e:
        fail("effect", m[0])
    if "player" in m[1].lower() or "opponent" in m[1].lower():
        c.they = "chosen_player"
        c.group = False
    return e


def chosen_mods(kind, more):
    """ "the chosen color", "the creature type of your choice" """
    topic = TOPIC.get(kind) or words.the_type()
    if topic not in ("color", "creature_type", "land_type"):
        fail("chosen", kind)
    return [{"chosen": ("add_" if more else "set_") + topic}]


ITS_OTHER = r"( in addition to (?:its|their) other (?:colors|types|creature types|land types))?"


@fx.rule(r"(.+?) becomes? the (color|creature type|basic land type) of your choice" + ITS_OTHER + r"( until end of turn)?")
def r_becomes_choice(m, c, p):
    kind = m[2].lower()
    if "spell" in m[1].lower() and kind == "color" and not m[3]:
        # "Target spell or permanent becomes the color of your choice."
        e = fx.sentence(f"{m[1]} becomes red{m[4] or ''}", c, p, [])
        old = json.dumps({"set_colors": ["R"]})
        if json.dumps(e).count(old) != 1:
            fail("becomes", m[0])
        return choices("a color") + json.loads(json.dumps(e).replace(old, json.dumps({"chosen": "set_color"})))
    s = fx.on_battlefield(fx.objects(m[1], c), c, m[0])
    e = {"what": s, "gives": chosen_mods(kind, m[3])}
    if not m[4]:
        e["until"] = "forever"
    return choices("a " + kind) + [{"modify": e}]


@fx.rule(r"(.+?) becomes? the color or colors of your choice( until end of turn)?")
def r_becomes_colors(m, c, p):
    out = r_becomes_choice(re.fullmatch(r"(.+?) becomes? the (color) of your choice()( until end of turn)?", m[0].replace("color or colors", "color"), re.I), c, p)
    out[0]["choose"]["or_more"] = True
    return out


@fx.rule(r"(.+?) becomes? (?:the chosen|that) (color|type|creature type)" + ITS_OTHER + r"( until end of turn)?")
def r_becomes_chosen(m, c, p):
    s = fx.on_battlefield(fx.objects(m[1], c), c, m[0])
    e = {"what": s, "gives": chosen_mods(m[2].lower(), m[3])}
    if not m[4]:
        e["until"] = "forever"
    return [{"modify": e}]


@statics.rule(r"(.+?) (?:is|are) the chosen (color|type|creature type|land type)" + ITS_OTHER)
def s_is_chosen(m, c, p):
    who = m[1].lower()
    f = "this" if who == "~" else "host" if who.startswith("enchanted ") else exact_noun(re.sub(r"^(?:all|each) ", "", who), c=c)
    return [{"static": {"affects": f, "gives": chosen_mods(m[2].lower(), m[3])}}]


OF_CHOICE = re.compile(r"\b(?:from|(?P<of>of)) the (color|card type) of (your|its controller's) choice\b", re.I)
OR_CHOICE = re.compile(r"\bprotection from (artifacts|colorless) or from the color of your choice\b", re.I)


def sentence(t, c, p, before):
    """ "It gains protection from the color of your choice until end of turn." """
    m = OR_CHOICE.search(t)
    if m:
        e = fx.sentence(OR_CHOICE.sub("protection from the chosen color", t), c, p, [])
        old, new = '{"protection": {"chosen": "color"}}', json.dumps({"protection": protect.quality(m[1].lower())})
        if json.dumps(e).count(old) != 1:
            fail("choice", t)
        return [{"may": {"do": json.loads(json.dumps(e).replace(old, new)), "otherwise": choices("a color") + e}}]
    m = OF_CHOICE.search(t)
    if m and len(OF_CHOICE.findall(t)) == 1:
        kind = m[2].lower()
        e = fx.sentence(OF_CHOICE.sub(f"{'of' if m['of'] else 'from'} the chosen {kind}", t), c, p, [])
        choose = choices("a " + kind)
        if m[3].lower() != "your":
            if len(e) != 1 or set(e[0]) != {"modify"}:
                fail("choice", t)
            choose[0]["choose"]["who"] = {"controller_of": e[0]["modify"]["what"]}
        return choose + e
    return lasting(t, c, p)


@fx.rule(r"choose any target")
def r_any_target(m, c, p):
    c.target("any_target")
    return []


@fx.rule(r"you choose (an? (?:non\w+ )?card) from that player's (graveyard) or (hand) and exile it")
def r_either_zone(m, c, p):
    who = c.they or fail("player", m[0])
    zones = {"together": [{"cards_in": {"zone": z, "who": who}} for z in (m[2].lower(), m[3].lower())]}
    c.moved, c.it, c.last = None, "last", "moved"
    f = exact_noun(re.sub(r"^an? ", "", m[1].lower()), "hand")
    return [{"pick": {"from": zones, **({} if f == "any" else {"what": f})}}, {"exile": "last"}]


# ---- For as long as ----

def while_(t, c):
    """How long something lasts: "you control ~" """
    low = t.lower()
    if re.fullmatch(r"you control ~|~ remains under your control", low):
        return {"while_this": {"controller": "you"}}
    if re.fullmatch(r"~ remains tapped", low):
        return {"while_this": "tapped"}
    if re.fullmatch(r"~ (?:remains|is) on the battlefield", low):
        return {"while_this": "any"}
    if re.fullmatch(r"you control ~ and (?:~|it) remains tapped", low):
        return {"while_this": {"all": [{"controller": "you"}, "tapped"]}}
    m = re.fullmatch(r"(?:it|that \w+|they|those \w+|each of them) (?:has|have) an? " + words.KIND + r" counter on (?:it|them)", low)
    if m:
        return {"while_it": {"has_counter": words.counter_kind(m[1], m[0])}}
    m = re.fullmatch(r"(?:it|that \w+) (?:is|remains) (enchanted|tapped|equipped)|(?:it's) (enchanted|tapped|equipped)", low)
    if m:
        return {"while_it": exact_noun((m[1] or m[2]) + " permanent")}
    if re.search(r"\b(it|its|they|their|that)\b", low):
        fail("how long", t)
    return {"while": condition(t, c)}


def lasting(t, c, p):
    m = re.fullmatch(r"for as long as ([^\",]+), (.+)|([^\"]+) for as long as ([^\"]+?)", t, re.I)
    if not m:
        return None
    how, main = (m[1], m[2]) if m[1] else (m[4], m[3])
    if re.search(r"\b(?:play|cast|look at|exiled?)\b", main, re.I) or "remain" in how and "exiled" in how:
        return None
    may = re.match(r"you may (?=gain control)", main, re.I)
    saved = c.save()
    q = re.fullmatch(r"(.+?) (?:doesn't|don't) untap during (?:its controller's|their controllers'|your) untap steps?", main, re.I)
    if q:
        e = [{"modify": {"what": fx.on_battlefield(fx.objects(q[1], c), c, t), "gives": [{"rule": "doesnt_untap"}]}}]
    else:
        e = fx.sentence(re.sub(r" until end of turn", "", main) + " until end of turn", c, p, [])
    until = while_(how, c)
    done = 0
    for x in fx.walk(e):
        if "modify" in x:
            if "until" in x["modify"]:
                fail("how long", t)
            x["modify"]["until"] = until
            done += 1
    if done != len([x for x in e if x != "nothing"]) or not done:
        c.load(saved)
        fail("how long", t)
    return e


fx.SENTENCES.append(sentence)


# ---- Words that stand for abilities ----

def anchors(conv, t, d, kind):
    """ "As ~ enters, choose Khans or Dragons." and an ability for each."""
    m = re.fullmatch(r"as ~ enters, choose ([\w' -]+) or ([\w' -]+)\.((?:\n\u2022 [^\u2014\n]+ \u2014 [^\n]+)+)", t, re.I)
    if not m:
        return False
    as_enters(d, [{"choose": {"what": {"word": [m[1], m[2]]}}}])
    seen = set()
    for x in m[3].strip().split("\n"):
        word, _, text = x[2:].partition(" \u2014 ")
        if word not in (m[1], m[2]):
            fail("choice", t)
        seen.add(word)
        new = {**d, "abilities": [], "keywords": []}
        conv.line(text, new, kind)
        if new["keywords"] or {k: v for k, v in new.items() if k not in ("abilities", "keywords")} != {
                k: v for k, v in d.items() if k not in ("abilities", "keywords")}:
            fail("choice", t)
        for a in new["abilities"]:
            itself.add(d, only_if(a, {"chose": word}, t))
    if len(seen) != 2:
        fail("choice", t)
    return True


def only_if(a, cond, whole):
    name, e = next(iter(a.items()))
    if name not in ("static", "triggered", "activated", "change_cost", "triggers_again", "rules_for"):
        fail("choice", whole)
    e = {**e, "if": {"all": [cond, e["if"]]} if "if" in e else cond}
    order = [k for k in e if k != "do"] + ["do"] * ("do" in e)
    return {name: {k: e[k] for k in order}}
