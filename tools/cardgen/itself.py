"""Lines about the card itself: how it enters, and how it can be cast.

A rule gets the converter, the match, the definition `d` and a context, and
adds to the definition."""
import copy
import re

import costs
import keywords
import windows
import words
from becomes import described
from conditions import condition
from phrases import KIND, N, count, counter_kind, fail, times, value
from words import Unsupported, all_of, exact_noun, number

RULES = []


def rule(pattern):
    rx = re.compile(pattern, re.I)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


@rule(r"as long as ~ isn't on the battlefield, it's (.+)")
def i_elsewhere(conv, m, d, c):
    """It works in all of these zones and nowhere else (rule 113.6b)."""
    gives = described(m[1], c, conv.quoted)
    for zone in ("hand", "library", "graveyard", "exile", "stack", "command"):
        d["abilities"].append({"in": {"zone": zone, "ability": {"static": {"in": [zone], "affects": "this", "gives": gives}}}})


def read(conv, t, d):
    """Whether a rule understood the line."""
    why = None
    for rx, f in RULES:
        m = rx.fullmatch(t.strip().rstrip("."))
        if not m:
            continue
        saved = {k: (list(v) if isinstance(v, list) else v) for k, v in d.items()}
        try:
            f(conv, m, d, conv.ctx(it="this"))
            return True
        except Unsupported as e:
            why = why or e
            d.clear()
            d.update(saved)
    if why:
        raise why
    return False


def add(d, *abilities):
    d["abilities"] += abilities


def enters(d, cond=None, **fields):
    if cond is not None:
        fields["if"] = cond
    add(d, {"enters_with": fields})


@rule(r"(?:[\w' ]+ \u2014 )?cast ~ only (.+)")
def i_cast_only(conv, m, d, c):
    limits = windows.windows(m[1], c)
    old = d.get("cast_if")
    d["cast_if"] = all_of(([old] if old else []) + limits)


# ---- Entering ----

@rule(r"~ enters under the control of an opponent of your choice")
def i_under(conv, m, d, c):
    enters(d, under="each_opponent")


@rule(r"~ enters(?: the battlefield)? tapped")
def i_tapped(conv, m, d, c):
    enters(d, tapped=True)


@rule(r"(?:~ enters(?: the battlefield)? tapped (unless|if) (?P<a>.+)|if (?P<b>[^,]+), (?:~|it) enters(?: the battlefield)? tapped)")
def i_tapped_if(conv, m, d, c):
    cond = condition(m["a"] or m["b"], c)
    enters(d, {"not": cond} if m[1] and m[1].lower() == "unless" else cond, tapped=True)


@rule(r"(?:if (?P<if1>[^,]+), )?(?:~|it) enters(?: the battlefield)? (?P<tap>tapped )?(?:and )?with (?P<n>an? additional|" + N + r"|x|twice x|a number of|an additional|" + N +
      r" additional) " + KIND + r" counters? on (?:it|him|her)(?: (?P<how>for each|equal to) (?P<v>.+?))?(?: (?P<w>if|unless) (?P<if2>.+?))?(?:, where X is (?P<x>.+?))?"
      r"(?: and with (?P<kw>[a-z, ]+))?")
def i_counters(conv, m, d, c):
    kind = counter_kind(m[4], m[0])
    if m["x"]:
        c.x = value(m["x"], c)
    if m["how"] and m["how"].lower() == "equal to":
        if m["n"].lower() != "a number of":
            fail("counters", m[0])
        v = value(m["v"], c)
    else:
        v = value(re.sub(r" additional$", "", m["n"].lower()), c)
        if m["how"]:
            v = times(count(m["v"], c), v)
    if c.has_x and not conv.x_cost and not m["x"]:
        fail("X without a cost", m[0])
    cond = condition(m["if1"] or m["if2"], c) if m["if1"] or m["if2"] else None
    fields = {"counters": [[kind, v]]}
    if m["tap"]:
        fields["tapped"] = True
    enters(d, {"not": cond} if m["w"] and m["w"].lower() == "unless" else cond, **fields)
    if m["kw"]:
        if cond != "kicked" and "paid" not in str(cond):
            fail("enters with", m[0])
        gives = [{"add_keyword": keywords.plain_keyword(k)} for k in re.split(r", and |, | and ", m["kw"].lower())]
        add(d, {"static": {"affects": "this", "gives": gives, "if": cond}})


@rule(r"you may have ~ enter( tapped)? as a copy of (?:any|an?) (.+?)(?: on the battlefield| (?:in|from) (a|any|your) graveyard)?(?:, except (.+))?")
def i_copy(conv, m, d, c):
    where = m[3].lower() if m[3] else None
    f = exact_noun(m[2], "graveyard" if where else "battlefield", c=c)
    e = {"of": f}
    extra = [{"tapped": True}] if m[1] else []
    if where:
        e["from"] = "graveyard"
        if where == "your":
            e["of"] = all_of([f, {"owner": "you"}])
    if m[4]:
        rest, more = with_more(m[4], c, conv)
        extra += more
        if rest:
            e["except"] = except_(rest, c, conv)
    if extra:
        e["with"] = extra
    add(d, {"enters_as_copy": f if set(e) == {"of"} else e})


def with_more(t, c, conv):
    """ "It isn't legendary and it enters with a +1/+1 counter on it if it's a creature": what others don't copy."""
    out = []

    def one(m):
        n = value(re.sub(r" ?additional$", "", m["n"].lower()) or "a", c)
        if c.has_x and not conv.x_cost:
            fail("X without a cost", t)
        e = {"counters": [[counter_kind(m["kind"], t), n]]}
        low = (m["if"] or "").lower()
        q = re.fullmatch(r"it's an? (\w+)", low)
        if q:
            e["if"] = {"matches": ["this", words.type_filter(q[1])]}
        elif low == "you control that creature":
            e["if"] = {"matches": ["that", {"controller": "you"}]}
        elif low:
            fail("copy", t)
        out.append(e)
        return ""
    t = re.sub(r"(?:^|,? and |, )it enters with (?P<n>an additional|x additional|an?|" + N + r"(?: additional)?) " + KIND.replace("(", "(?P<kind>", 1)
               + r" counters? on it(?: if (?P<if>it's an? \w+|you control that creature))?(?=$|,)", one, t, flags=re.I)
    return re.sub(r"^,? ?(?:and )?", "", t), out


HALVED = re.compile(r"(their|its) power is half that creature's power and \1 toughness is half that creature's toughness", re.I)


def except_(t, c, conv):
    """ "it's a Zombie in addition to its other types and it has haste" """
    import effects as fx
    if re.search(r"\"[^\"]*\bthe exiled \w+[^\"]*\"", t):
        fail("unclear", t)  # The token did not exile it.
    out = []
    words_ = re.split(r"(\"[^\"]*\")", t)
    for i in range(0, len(words_), 2):
        # Outside of quotes, everything is about "it".
        w = re.sub(r"\b(?:he|she)(?='s| | isn't)", "it", words_[i], flags=re.I)
        w = re.sub(r"\b(?:his|her) (?=name|other)", "its ", w, flags=re.I)
        w = re.sub(r"(^|, and |,? and |, )~ (?=has |is )", r"\1it ", w)
        w = re.sub(r"\bthose creatures aren't\b", "they aren't", w)
        words_[i] = re.sub(r"(?<=\d)(,? and) has ", r"\1 it has ", w)
    t = "".join(words_)
    m = HALVED.fullmatch(t)
    if m:
        # "Except their power is half that creature's power and their toughness is half that creature's toughness"
        from theirs import half
        return [{"set_pt": [half({stat + "_of": "that"}, c.rounding or "down", c) for stat in ("power", "toughness")]}]
    for part in re.split(r",? and (?=its? |it's|they're|they have|the token)|, (?=it|the)", t):
        part = part.strip()
        if re.fullmatch(r"(?:it has|they have) this ability", part, re.I):
            out.append("this_ability")
            continue
        q = re.fullmatch(r"it has (?:(this ability,? and )(.+)|(.+?),? and this ability)", part, re.I)
        if q:
            out.append("this_ability")
            part = "it has " + (q[2] or q[3])
        m = re.fullmatch(r"(?:it isn't|the token isn't|they aren't|the tokens aren't|it's not) legendary", part, re.I)
        if m:
            out.append({"remove_supertype": "legendary"})
            continue
        if re.fullmatch(r"it's legendary in addition to its other types", part, re.I):
            out.append({"add_supertype": "legendary"})
            continue
        m = re.fullmatch(r"(?:it's|they're|it is|the token is|the token's) (?:also )?((?:an? )?\S+/\S+)", part, re.I)
        if m:
            pt = re.sub(r"^an? ", "", m[1]).split("/")
            if not all(x.isdigit() for x in pt):
                fail("copy", t)
            out.append({"set_pt": [int(x) for x in pt]})
            continue
        m = re.fullmatch(r"(?:it's|they're|it is|the token is|the token's) (.+)", part, re.I)
        if m:
            out += described(m[1], c, conv.quoted)
            continue
        m = re.fullmatch(r"(?:it|they|the token|the tokens) ((?:has|have|gains?|gets?) .+)", part, re.I)
        if m:
            c.it = None
            out += fx.gives(m[1], c, conv.quoted)
            continue
        m = re.fullmatch(r"its name is (.+)", part, re.I)
        if m:
            # "Mishra's Warform"
            out.append({"set_name": words.SELF if m[1] == "~" else m[1].replace("~", words.SELF.split(",")[0])})
            continue
        fail("copy", t)
    return out


# ---- Costs of casting it ----

@rule(r"as an additional cost to cast ~, (you may )?(.+)")
def i_additional(conv, m, d, c):
    if m[1]:
        # What later words call it: "if this spell's additional cost was paid", "if you sacrificed a creature this way".
        keywords.option(d, "additional", costs.cost(m[2], c))
    else:
        d.setdefault("additional_costs", []).extend(costs.parse(m[2], c))


def with_target(d, f):
    """With flash, the spell has this target."""
    aura = {"targets": [{"what": {"permanent": d["enchant"]}}]} if "enchant" in d else {}
    spell = copy.deepcopy(d.get("spell") or aura)
    kinds = [t["what"] for t in spell.get("targets", [])]
    if len(kinds) != 1 or list(kinds[0]) != ["permanent"] or "modes" in spell or "ways" in d:
        fail("flash", str(f))
    # Only as it is cast: whoever gets it later doesn't matter.
    spell["targets"][0]["at_first"] = f
    way(d, "flash", None, None, spell=spell, flash=True)
    for k in d["keywords"]:
        if isinstance(k, dict) and "flashback" in k:
            way(d, "flashback", k["flashback"], None, spell=spell, flash=True, exile_after=True, **{"from": "graveyard"})


def way(d, name, cost, cond=None, **more):
    if cond is not None:
        more["if"] = cond
    keywords.way(d, name, cost, **more)


@rule(r"(?:if (.+?), )?you may (.+?) rather than pay ~'s mana cost(?: if (.+))?")
def i_instead(conv, m, d, c):
    cond = condition(m[1] or m[3], c) if m[1] or m[3] else None
    way(d, "other cost", costs.cost(m[2], c), cond)


@rule(r"if (.+?), you may cast ~ without paying its mana cost")
def i_free(conv, m, d, c):
    way(d, "free", "{0}", condition(windows.uncast(m[1]), c))


@rule(r"(?:~ has flash (?:as long as|if) (.+)|you may cast ~ as though it had flash (?:if|as long as) (.+)|as long as (.+), ~ has flash|(?:[A-Z][\w ]+ \u2014 )?if (.+), you may cast ~ as though it had flash)")
def i_flash(conv, m, d, c):
    t = m[1] or m[2] or m[3] or m[4]
    q = re.fullmatch(r"you pay (\{\d+\}) more to cast it", t, re.I)
    if q:
        way(d, "flash", costs.add(d["cost"], q[1]), flash=True)
    elif re.search(r"\btargets?\b|\bpay\b", t):
        # Then only that can be targeted.
        q = re.fullmatch(r"it targets an? (.+)", t, re.I) or fail("flash", m[0])
        conv.flash_at = exact_noun(q[1], c=c)
    else:
        cond = condition(t, c)
        if c.has_x:
            fail("flash", m[0])  # X is not chosen yet.
        way(d, "flash", None, cond, flash=True)


@rule(r"you may cast ~ from (your graveyard|exile)(?: (?:as long as|if) (.+?)| by (.+?) in addition to paying its other costs)?")
def i_from(conv, m, d, c):
    where = {"your graveyard": "graveyard", "exile": "exile"}[m[1].lower()]
    cost = None
    if m[3]:
        words = re.sub(r"^(\w+)ing\b", lambda x: {"pay": "pay", "exil": "exile", "sacrific": "sacrifice", "discard": "discard", "remov": "remove",
                                                "return": "return", "tapp": "tap"}.get(x[1].lower(), "?"), m[3])
        cost = costs.add(d["cost"], costs.parse(words, c))
    way(d, "from " + where, cost, condition(m[2], c) if m[2] else None, **{"from": where})


@rule(r"if (?:~ was cast from (?:a graveyard|your graveyard)|you cast ~ from your graveyard), exile it(?: as it resolves)?")
def i_exile(conv, m, d, c):
    fail("effect", m[0])


@rule(r"you may cast ~ as though it had flash\. if you cast it any time a sorcery couldn't have been cast, the controller of the permanent it becomes sacrifices it "
      r"at the beginning of the next cleanup step")
def i_flash_for_a_while(conv, m, d, c):
    """It is sacrificed later, but not if something else gave it flash."""
    way(d, "flash", None, None, flash=True)
    cleanup = {"step_begins": {"step": "cleanup", "whose": "any"}}
    d["abilities"].append({"as_enters": [{"if": {"is": {"all": ["cast_off_time", {"cast_as": "flash"}]}, "then": [{"later": {"when": cleanup, "do": [{"controller_sacrifices": "this"}]}}]}}]})
