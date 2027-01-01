"""Keywords that are short for ordinary abilities, costs and ways to cast."""
import re

import costs
import effects as fx
from phrases import MANA, Ctx, check_mana
from words import KEYWORDS, NAMED, SUBTYPES, Unsupported, all_of, exact_noun, number

EXPANDED = []
GIVES = "gives a gift"
# "{2}{R}" or "—Pay 2 life"
COST = r"(?: (" + MANA + r")|\u2014(.+))"


def plain_keyword(k):
    if k not in KEYWORDS:
        raise Unsupported("keyword: " + k)
    return KEYWORDS[k]


def cost_text(m, i=1):
    return re.sub(r"\{[^{}]+\}", lambda x: x[0].upper(), m[i] or m[i + 1])


def cost_of(m, i=1):
    """What a keyword costs, written as COST in its pattern."""
    c = Ctx(None)
    return costs.cost(cost_text(m, i), c)


def parts_of(m, i=1):
    return costs.parse(cost_text(m, i))


def expanded(pattern):
    def deco(f):
        EXPANDED.append((re.compile(pattern), f))
        return f
    return deco


def trigger(when, effects, targets=None, cond=None, **more):
    b = {"effects": effects}
    if targets:
        b["targets"] = targets
    t = {"when": when, **more, "do": b}
    if cond is not None:
        t["if"] = cond
    return {"triggered": t}


# A permanent is still on the battlefield.
STILL_THERE = {"matches": [{"each": "this"}, "any"]}


@expanded(r"fabricate (\d+)")
def x_fabricate(self, m, d):
    n = int(m[1])
    tok = fx.token("1/1 colorless Servo artifact creature token", self.ctx(), self.quoted)
    servos = [{"create_token": {"token": tok, "count": n}}]
    d["abilities"].append(trigger({"enters": "this"}, [{"if": {
        "is": STILL_THERE,
        "then": [{"may": {"do": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": n}}], "otherwise": servos}}],
        "else": servos}}]))


@expanded(r"afterlife (\d+)")
def x_afterlife(self, m, d):
    tok = fx.token("1/1 white and black Spirit creature token with flying", self.ctx(), self.quoted)
    d["abilities"].append(trigger({"dies": "this"}, [{"create_token": {"token": tok, "count": int(m[1])}}]))


@expanded(r"(living weapon|for mirrodin!|job select)")
def x_living(self, m, d):
    text = {"l": "0/0 black Phyrexian Germ creature token", "f": "2/2 red Rebel creature token",
            "j": "1/1 colorless Hero creature token"}[m[1][0]]
    tok = fx.token(text, self.ctx(), self.quoted)
    d["abilities"].append(trigger({"enters": "this"}, [{"create_token": {"token": tok}}, {"attach": {"what": "this", "to": "last"}}]))


@expanded(r"([a-z]+|basic land|artifact land)cycling" + COST)
def x_landcycling(self, m, d):
    from_zone(d, "hand", parts_of(m, 2) + ["discard_this"], [{"search": {"what": exact_noun(m[1], "library"), "to": "hand"}}], cycling=True)


@expanded(r"mobilize (\d+)")
def x_mobilize(self, m, d):
    tok = fx.token("1/1 red Warrior creature token", self.ctx(), self.quoted)
    d["abilities"].append(trigger({"attacks": "this"}, [
        {"create_token": {"token": tok, "count": int(m[1]), "tapped": True, "attacking": True}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}}]))


# ---- Keywords that the engine has as data, see keywords.json ----

def land(t):
    """The lands that "forestwalk" and "nonbasic landwalk" are about."""
    m = re.fullmatch(r"(?:(snow|legendary|artifact|nonbasic) )?(land|[a-z]+)walk", t)
    if not m or not (m[2] == "land" and m[1] or m[2] in SUBTYPES):
        return None
    return exact_noun(" ".join(x for x in (m[1], m[2] if m[2] != "land" else "land") if x))


def with_filter(low, text):
    """Those that name some cards."""
    m = re.fullmatch(r"affinity for (.+)", low)
    if m:
        return {"affinity": exact_noun(m[1])}
    m = re.fullmatch(r"devour (?:(.+) )?(\d+)", low)
    if m:
        return {"devour": {"number": int(m[2]), "filter": exact_noun(m[1] or "creature")}}
    m = re.fullmatch(r"emerge from (.+?) (" + MANA + ")", low)
    if m:
        return {"emerge_from": {"cost": cost_text([None, m[2]]), "filter": exact_noun(m[1])}}
    m = re.fullmatch(r"(.+) offering", low)
    if m:
        return {"offering": exact_noun(m[1])}
    m = re.fullmatch(r"champion an? (.+)", low)
    if m:
        return {"champion": exact_noun(m[1])}
    m = re.fullmatch(r"partner with (.+)", text, re.I)
    if m:
        return {"partner_with": {"named": m[1]}}
    m = re.fullmatch(r"a deck can have up to (\w+) cards named ~", low)
    if m:
        return {"number_in_deck": number(m[1])}
    if low.endswith("walk"):
        f = land(low)
        return f and {"landwalk": f}
    return None


def named(text):
    """ "Echo {2}{R}" as the engine writes it, or None."""
    low = text.lower()
    for k, e in NAMED.items():
        if not low.startswith(k):
            continue
        takes = e.get("takes", [])
        if not takes and low == k:
            return e["name"]
        if "filter" in takes or not takes:
            continue
        number_ = r" (?P<n>\d+|x)" if "number" in takes else ""
        m = re.fullmatch(re.escape(k) + number_ + (COST if "cost" in takes else ""), low)
        if not m:
            continue
        have = {}
        if number_:
            have["number"] = "x" if m["n"] == "x" else int(m["n"])
        if "cost" in takes:
            have["cost"] = cost_of(m, 2 if number_ else 1)
        return {e["name"]: have if len(have) == 2 else next(iter(have.values()))}
    return with_filter(low, text)


def only_abilities(k):
    """Whether something on the battlefield can be given this keyword."""
    name = k if isinstance(k, str) else next(iter(k))
    e = next((e for e in NAMED.values() if e["name"] == name), None)
    if e is None:
        return True
    if name in ("phasing", "umbra_armor"):
        return True
    parts = e.get("is", {})
    def works(a):
        kind, v = next(iter(a.items()))
        return kind not in ("change_cost", "as_resolves", "instead_of_graveyard") and (kind == "as_enters" or v.get("from", "battlefield") == "battlefield")
    return set(parts) == {"abilities"} and all(works(a) for a in parts["abilities"])


# ---- Keywords that the engine knows, with any cost ----

def ability(d, *more):
    d["abilities"] += more


@expanded(r"(ward|equip|cycling)" + COST)
def x_with_cost(self, m, d):
    if re.search(r"where x|\bx\b", m[0]):
        raise Unsupported("keyword: " + m[0])
    d["keywords"].append({m[1]: cost_of(m, 2)})


@expanded(r"equip (?!\{)([a-z ,]+?) (" + MANA + ")")
def x_equip_only(self, m, d):
    f = all_of([exact_noun(re.sub(r" creature$", "", m[1]) + " creature" if m[1] not in ("commander", "planeswalker") else m[1]), {"controller": "you"}])
    attach(d, [{"mana": check_mana(m[2].upper())}], f)


def attach(d, cost, f, **more):
    ability(d, {"activated": {"cost": cost, "called": "equip", "sorcery_speed": True, **more, "do": {
        "effects": [{"attach": {"what": "this", "to": {"target": 0}}}], "targets": [{"what": {"permanent": f}}]}}})


# ---- Ways to pay and to cast ----

def option(d, name, cost, repeat=False):
    o = {"name": name, "cost": cost}
    if repeat:
        o["repeat"] = True
    d.setdefault("optional_costs", []).append(o)


def way(d, name, cost, **more):
    w = {"name": name}
    if cost is not None:
        w["cost"] = cost
    d.setdefault("ways", []).append({**w, **more})


@expanded(r"kicker" + COST)
def x_kicker(self, m, d):
    d["kicker"] = cost_of(m)


@expanded(r"kicker \{x\}\. x can't be 0")
def x_kicker_x(self, m, d):
    d["kicker"] = [{"mana": "{X}"}, "nonzero_x"]


@expanded(r"kicker (" + MANA + ") and/or (" + MANA + ")")
def x_two_kickers(self, m, d):
    for c in (m[1].upper(), m[2].upper()):
        option(d, "kicker " + c, check_mana(c))


@expanded(r"escalate" + COST)
def x_escalate(self, m, d):
    self.escalate = cost_of(m)


@expanded(r"multikicker" + COST)
def x_multikicker(self, m, d):
    option(d, "kicker", cost_of(m), True)


@expanded(r"~ escapes with (\w+) \+1/\+1 counters? on it")
def x_escapes_with(self, m, d):
    ability(d, {"enters_with": {"counters": [["+1/+1", number(m[1])]], "if": {"all": [{"cast_as": "escape"}, "was_cast"]}}})


@expanded(r"overload" + COST)
def x_overload(self, m, d):
    self.other_texts.append(("overload", cost_of(m), lambda t: re.sub(r"\btarget\b", "each", t, flags=re.I)))


@expanded(r"cleave" + COST)
def x_cleave(self, m, d):
    self.other_texts.append(("cleave", cost_of(m), lambda t: re.sub(r" ?\[[^\[\]]*\]", "", t).strip()))


@expanded(r"awaken (\d+)" + COST)
def x_awaken(self, m, d):
    self.awaken = (int(m[1]), cost_of(m, 2))


# ---- What the engine knows by name ----

@expanded(r"(morph|megamorph|disguise|foretell|plot)" + COST)
def x_named(self, m, d):
    d["keywords"].append({m[1]: cost_of(m, 2)})


@expanded(r"(crew|saddle) (\d+)")
def x_crew(self, m, d):
    d["keywords"].append({m[1]: int(m[2])})


# ---- Triggers ----


def counters(on, n=1):
    e = {"on": on, "kind": "+1/+1"}
    if n != 1:
        e["count"] = n
    return {"put_counters": e}


@expanded(r"backup (\d+)")
def x_backup(self, m, d):
    effects = [counters({"target": 0}, int(m[1]))]
    ability(d, trigger({"enters": "this"}, effects, targets=[{"what": {"permanent": {"type": "creature"}}}], called="backup"))
    self.backup = (effects, len(d["abilities"]), len(d["keywords"]))


# ---- Abilities that work in the hand or graveyard ----

def from_zone(d, zone, cost, effects, targets=None, **more):
    do = {"effects": effects}
    if targets:
        do["targets"] = targets
    ability(d, {"activated": {"cost": cost, **more, "from": zone, "do": do}})


@expanded(r"craft with (.+?) (" + MANA + ")")
def x_craft(self, m, d):
    f = exact_noun(re.sub(r"^an? ", "", m[1]))
    if re.match(r"one or more|two|three|four|five|six|seven", m[1]):
        raise Unsupported("keyword: " + m[0])
    other = {"one_of": [[{"exile": {"what": f, "from": "battlefield"}}], [{"exile": {"what": f}}]]}
    ability(d, {"activated": {"cost": [{"mana": check_mana(m[2].upper())}, "exile_this", other], "sorcery_speed": True, "called": "craft",
                              "do": {"effects": [{"put_onto_battlefield": {"what": "this", "transformed": True}}]}}})



# ---- Gift (rule 702.174) ----

GIFTS = {"a card": {"draw": {"who": "promised"}}, "an extra turn": {"extra_turn": "promised"},
         "a food": "Food token", "a treasure": "Treasure token", "a tapped fish": "1/1 blue Fish creature token",
         "an octopus": "8/8 blue Octopus creature token"}


@expanded(r"gift (" + "|".join(GIFTS) + ")")
def x_gift(self, m, d):
    """The opponent gets it before anything else happens, or as the permanent enters."""
    option(d, "gift", ["promise_opponent"])
    e = GIFTS[m[1]]
    if isinstance(e, str):
        e = {"create_token": {"token": fx.token(e, self.ctx(), self.quoted), "who": "promised", **({"tapped": True} if "tapped" in m[1] else {})}}
    e = [e, {"does": {"who": "you", "word": GIVES}}]
    if "instant" in d["types"] or "sorcery" in d["types"]:
        self.gift = [{"if": {"is": {"paid": "gift"}, "then": e}}]
    else:
        ability(d, trigger({"enters": "this"}, e, cond={"paid": "gift"}))
