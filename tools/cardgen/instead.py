"""What goes somewhere else instead, what does not untap, and counters."""
import json
import re

import effects as fx
import statics
from conditions import condition
from effects import objects, on_battlefield, one
from phrases import KIND, N, Ctx, count, counter_kind, fail, known, player, times, value
from words import all_of, exact_noun, number

HOW_MANY = r"(" + N + r"|x|that many|another)(?: additional)?"


def subject(t, c):
    """ "Lands you control" and everything that `objects` understands. """
    if re.match(r"(~|it|that|those|they|them|target|up to|each|all|enchanted|equipped|any|one|two|three|the)\b|~", t, re.I):
        return objects(t, c)
    s = {"each": exact_noun(t, c=c)}
    c.it, c.moved = s, None
    return s


# ---- Untapping ----

@fx.rule(r"(.+?) (?:doesn't|don't) untap during (?:its controller's|their controllers?'s?|their|your|that player's) next untap steps?")
def r_stays_tapped(m, c, p):
    # "Lands you control": also those that come later.
    whose = re.fullmatch(r"(?!each |those )(?:all )?(.+?) (you|target player|target opponent|that player) controls?", m[1], re.I)
    if whose:
        return [{"keep_tapped": {"who": player(whose[2].lower(), c), "what": exact_noun(whose[1].lower(), c=c)}}]
    return [{"stays_tapped": on_battlefield(subject(m[1], c), c, m[0])}]


@statics.rule(r"you may choose not to untap ~ during your untap step")
def s_may_stay(m, c, p):
    return [{"static": {"affects": "this", "gives": [{"rule": "may_stay_tapped"}]}}]


@statics.rule(r"you may activate the loyalty abilities of (~|planeswalkers you control) twice each turn rather than only once")
def s_loyalty_twice(m, c, p):
    f = "this" if m[1] == "~" else exact_noun(m[1].lower(), c=c)
    return [{"static": {"affects": f, "gives": [{"rule": "loyalty_twice"}]}}]


@statics.rule(r"untap (~|(?:all|each) .+) during each other player's untap step")
def s_untaps(m, c, p):
    f = "this" if m[1] == "~" else exact_noun(re.sub(r"^(?:all|each) ", "", m[1].lower()), c=c)
    return [{"untaps_each_turn": f}]


@statics.rule(r"~ enters tapped and doesn't untap during your untap step")
def s_enters_and_stays(m, c, p):
    return [{"enters_with": {"tapped": True}}, {"static": {"affects": "this", "gives": [{"rule": "doesnt_untap"}]}}]


@statics.rule(r"(~|enchanted \w+|equipped creature) doesn't untap during (?:its controller's|your) untap step (if|unless) (.+)")
def s_stays_if(m, c, p):
    f = "this" if m[1] == "~" else "host"
    cond = condition(re.sub(r"^it\b", m[1], m[3]) if f == "host" else m[3], c)
    return [{"static": {"affects": f, "gives": [{"rule": "doesnt_untap"}], "if": {"not": cond} if m[2].lower() == "unless" else cond}}]


# ---- How others enter, and what they cannot do ----

@statics.rule(r"(.+?) enters? tapped")
def s_enter_tapped(m, c, p):
    return [others_enter(m[1], {"tapped": True}, c, m[0])]


OTHERS_WITH = r"(.+?) enters? with (" + N + r"|an)( additional)? " + KIND + r" counters? on (?:it|them)(?: for each (.+))?"


@statics.rule(OTHERS_WITH)
def s_enter_with(m, c, p):
    v = 1 if m[2].lower() == "an" else value(m[2], c)
    if m[5]:
        v = times(so_far(m[5], c, m[0]), v)
    return [others_enter(m[1], {"counters": [[counter_kind(m[4], m[0]), v]]}, c, m[0])]


def so_far(t, c, whole):
    """A number that is counted from the point of view of what enters."""
    t = t.lower()
    q = re.fullmatch(r"(mana from .+? spent to cast) (?:it|them)", t)
    if q:
        return count(q[1] + " it", Ctx(None, it="this"))
    # "Each Angel you already control" is another one than the Angel that enters.
    q = re.fullmatch(r"(.+?) you already control", t)
    if q:
        return {"count": all_of([exact_noun(q[1], c=c), "other", {"controller": "you"}])}
    if re.search(r"\b(it|its|they|their|~)\b", t):
        fail("line", whole)
    return count(t, c)


@fx.rule(r"this turn, " + OTHERS_WITH)
def r_enter_with(m, c, p):
    """ "This turn, each creature you control enters with an additional +1/+1 counter on it." """
    s = s_enter_with(m, c, p)[0]["static"]
    return [{"modify": {"what": {"each": s["affects"]}, "gives": s["gives"]}}]


def others_enter(who, how, c, whole):
    who = re.sub(r"^(?:each|all) ", "", who.lower())
    if who == "~" or re.match(r"(?:it|they|that|those|enchanted|equipped|an?|the|if|as|you)\b", who) or "card" in who:
        fail("line", whole)
    return {"static": {"affects": exact_noun(who, c=c), "gives": [{"enters_with": how}]}}


@statics.rule(r"(?:(enchanted \w+)'s activated abilities|activated abilities of (.+?)) can't be activated( unless they're mana abilities)?")
def s_no_abilities(m, c, p):
    f = "host" if m[1] else exact_noun(m[2], c=c)
    return [{"static": {"affects": f, "gives": [{"rule": "cant_activate_but_mana" if m[3] else "cant_activate"}]}}]


# ---- Counters ----

@fx.rule(r"put " + HOW_MANY + " " + KIND + r" counters? on (.+?)( for each .+)?")
def r_counters(m, c, p):
    k = counter_kind(m[2], m[0])
    v = 1 if m[1].lower() == "another" else value(m[1], c)
    if m[4]:
        v = times(count(m[4][10:], c), v)
    e = {"on": on_battlefield(objects(m[3], c), c, m[0]), "kind": k}
    if v != 1:
        e["count"] = v
    return [{"put_counters": e}]


ONE_KIND = r"(?:an?|two|three|four) (?:additional )?(?:[+-]\d/[+-]\d|first strike|double strike|[a-z]+) counters?"


def several(t, c, whole):
    """ "a +1/+1 counter and a flying counter" -> [[kind, count]] """
    out = []
    for x in re.split(r", and |, | and ", t):
        q = re.fullmatch(HOW_MANY + " " + KIND + r" counters?", x, re.I) or fail("counters", whole)
        out.append([counter_kind(q[2], whole), value(q[1], c)])
    return out


@fx.rule(r"put (" + ONE_KIND + "(?:(?:, | and |, and )" + ONE_KIND + r")+) on (.+)")
def r_several(m, c, p):
    s = on_battlefield(objects(m[2], c), c, m[0])
    out = []
    for k, v in several(m[1], c, m[0]):
        out.append({"put_counters": {"on": s, "kind": k, **({"count": v} if v != 1 else {})}})
    return out


@fx.rule(r"((?:return|put|exile) .+? (?:onto|to) the battlefield.*?) with ((?:" + ONE_KIND + r"|(?:x|" + N + r") (?:additional )?\S+ counters?)(?:(?:, | and |, and )" + ONE_KIND
         + r")*) on (?:it|them|him|her)( at the beginning of .+)?")
def r_arrives(m, c, p):
    out = one(m[1] + (m[3] or ""), c, p)
    more = several(m[2], c, m[0])
    put = [e["put_onto_battlefield"] for e in fx.walk(out) if "put_onto_battlefield" in e]
    if len(put) != 1:
        fail("return with counters", m[0])
    put[0]["counters"] = more
    return out


# ---- Exile instead of the graveyard ----

HERE = r"(?:its owner's|their owner's|their|your|a|an opponent's|that player's)"
FATE = r"(?:die|be put into (?:a|its owner's) graveyard|be destroyed)"
GONE = re.compile(r"(?:then )?if (.+?) would " + FATE + r"( this turn)?, (?:exile it instead|instead exile it|exile that card instead)", re.I)
LEAVES = re.compile(r"if (~|it|that \w+) would leave the battlefield, exile it instead of putting it anywhere else", re.I)
BURIED = re.compile(r"if (that spell|that card|the copy|it|(?:a|an instant or sorcery) spell cast this way|a card cast this way|~|a spell cast from \w+ graveyard this way) "
                    r"would be put into " + HERE + r" graveyard(?: this turn)?, (?:exile it instead|exile that card instead|instead exile it)", re.I)
COUNTERED = re.compile(r"if (?:that|the) spell is countered this way, (exile it(?: with (?P<n>\w+) time counters on it)? instead of putting it into its owner's graveyard|"
                       r"put (?:it|that card) (on top of its owner's library|into its owner's hand) instead of into (?:that player's|its owner's) graveyard)", re.I)
BURNED = re.compile(r"(?:a|an|any|that) (creature|permanent|creature or planeswalker) dealt damage (?:this way|by ~)", re.I)


def modify(what, rule, until=None):
    e = {"what": what, "gives": [{"rule": rule}]}
    if until:
        e["until"] = until
    return {"modify": e}


@fx.SENTENCES.append
def sentence(t, c, p, before):
    """Sentences that change where something goes. None if this is not one."""
    m = LEAVES.fullmatch(t)
    if m:
        s = known(m[1], c)
        if s == "last" and c.last != "moved":
            fail("unclear", t)
        return [modify(on_battlefield(s, c, t), "exiled_instead_of_leaving", "forever")]
    m = COUNTERED.fullmatch(t)
    if m:
        c.moved, c.last = c.it, "moved"
        out = countered({None: "exile", "on": "library", "in": "hand"}[m[3] and m[3][:2].lower()], t, before)
        return out + ([{"put_counters": {"on": "last", "kind": "time", "count": number(m["n"])}}] if m["n"] else [])
    m = GONE.fullmatch(t)
    if m and m[2]:
        q = BURNED.fullmatch(m[1])
        if q:
            if '"damage' not in json.dumps(before):
                fail("unclear", t)
            return [modify("damaged", "exiled_instead_of_dying")]
        if re.match(r"(?:a|an|another) ", m[1], re.I):
            f = exact_noun(re.sub(r"^an? ", "", m[1].lower()), c=c)
            return [modify({"each": f}, "exiled_instead_of_dying")]
        if '"damaged"' in json.dumps(before[-1:]) and m[1].lower() == "that creature":
            return [modify("damaged", "exiled_instead_of_dying")]
        # "That creature" is a target or what the trigger is about.
        s = known(re.sub(r"^(?:that creature or planeswalker|that creature or that planeswalker)$", "it", m[1], flags=re.I), c)
        if s in ("last", "host"):
            fail("unclear", t)
        return [modify(on_battlefield(s, c, t), "exiled_instead_of_dying")]
    m = BURIED.fullmatch(t)
    if m:
        return buried(t, m[1].lower(), before)
    return None


def countered(zone, t, before):
    for home, i in fx.places(before):
        e = home[i]
        if "counter" in e:
            home[i] = {"counter_into": {"what": e["counter"], "zone": zone}}
            return []
        if "counter_unless_pays" in e:
            old = e["counter_unless_pays"]
            home[i] = {"pay": {"who": {"controller_of": old["what"]}, "cost": old["cost"],
                               "else": [{"counter_into": {"what": old["what"], "zone": zone}}]}}
            return []
    fail("countered this way", t)


def buried(t, what, before):
    """The spell that was cast by the effects so far."""
    for home, i in fx.places(before):
        e = home[i]
        if "may_play" in e:
            if what == "it":
                break
            e["may_play"]["exile_after"] = True
            return []
        if "cast" in e:
            put = {"exile_after": "last"}
            if what.startswith("an instant or sorcery"):
                put = {"if": {"is": {"matches": ["last", {"any_of": [{"type": "instant"}, {"type": "sorcery"}]}]}, "then": [put]}}
            home.insert(i + 1, put)
            return []
    fail("exile instead", t)


@statics.rule(r"if ~ would leave the battlefield, exile it instead of putting it anywhere else")
def s_leaves(m, c, p):
    return [{"static": {"affects": "this", "gives": [{"rule": "exiled_instead_of_leaving"}]}}]


@statics.rule(r"if ~ would be put into a graveyard from anywhere, (exile it instead|(?:reveal ~ and )?shuffle it into its owner's library instead|instead shuffle it into its owner's library)")
def s_never_buried(m, c, p):
    e = {"what": "this"}
    if "shuffle" in m[1]:
        e["to"] = "library"
    return [{"instead_of_graveyard": e}]


OWNERS = {"a graveyard": [], "an opponent's graveyard": [{"owner": "opponent"}], "your graveyard": [{"owner": "you"}]}


@statics.rule(r"if (a|an) (card or token|(?:.+ )?card)( you didn't control)? would be put into (a graveyard|an opponent's graveyard|your graveyard) from anywhere, "
              r"(?:exile it instead|exile that card instead|instead exile it(?: with an? (.+) counter on it)?)")
def s_all_buried(m, c, p):
    f = list(OWNERS[m[4].lower()])
    if m[3]:
        f.append({"not": {"controller": "you"}})
    what = m[2].lower()
    if what != "card or token":
        f.insert(0, {"not": "token"})
        if what != "card":
            f.insert(0, exact_noun(what, "graveyard", c=c))
    e = {"what": all_of(f) if f else "any"}
    if m[5]:
        e["counters"] = {counter_kind(m[5].lower(), m[0]): 1}
    return [{"instead_of_graveyard": e}]
