"""Keywords that are short for ordinary abilities, costs and ways to cast."""
import re

import costs
import effects as fx
from conditions import condition
from phrases import MANA, N, Ctx, check_mana
from words import KEYWORDS, SUBTYPES, Unsupported, all_of, any_of, exact_noun, number

EXPANDED = []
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


def trigger(when, effects, targets=None, cond=None):
    b = {"effects": effects}
    if targets:
        b["targets"] = targets
    t = {"when": when, "do": b}
    if cond is not None:
        t["if"] = cond
    return {"triggered": t}


# A permanent is still on the battlefield.
STILL_THERE = {"matches": [{"each": "this"}, "any"]}


@expanded(r"annihilator (\d+)")
def x_annihilator(self, m, d):
    d["abilities"].append(trigger({"attacks": "this"}, [{"sacrifice": {"who": "that_player", "what": "any", "count": int(m[1])}}]))


@expanded(r"battle cry")
def x_battle_cry(self, m, d):
    f = {"all": [{"type": "creature"}, "attacking", "other"]}
    d["abilities"].append(trigger({"attacks": "this"}, [{"modify": {"what": {"each": f}, "gives": [{"add_pt": [1, 0]}]}}]))


@expanded(r"bushido (\d+)")
def x_bushido(self, m, d):
    e = [{"modify": {"what": "this", "gives": [{"add_pt": [int(m[1])] * 2}]}}]
    d["abilities"] += [trigger({"blocks": "this"}, e), trigger({"becomes_blocked": "this"}, e)]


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


@expanded(r"evolve")
def x_evolve(self, m, d):
    bigger = [{"not": {"at_least": [{k: "this"}, {k: "that"}]}} for k in ("power_of", "toughness_of")]
    cond = {"not": {"all": [{"not": b} for b in bigger]}}
    f = {"all": [{"type": "creature"}, {"controller": "you"}, "other"]}
    d["abilities"].append(trigger({"enters": f}, [{"put_counters": {"on": "this", "kind": "+1/+1"}}], cond=cond))


@expanded(r"modular (\d+)")
def x_modular(self, m, d):
    f = {"all": [{"type": "artifact"}, {"type": "creature"}]}
    n = {"counters_on": {"on": "this", "kind": "+1/+1"}}
    d["abilities"] += [{"enters_with": {"counters": [["+1/+1", int(m[1])]]}},
                       trigger({"dies": "this"}, [{"may": {"do": [{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": n}}]}}],
                               targets=[{"what": {"permanent": f}}])]


@expanded(r"ingest")
def x_ingest(self, m, d):
    d["abilities"].append(trigger({"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
                                  [{"exile": {"top_cards": {"who": "that_player"}}}]))


@expanded(r"(living weapon|for mirrodin!|job select)")
def x_living(self, m, d):
    text = {"l": "0/0 black Phyrexian Germ creature token", "f": "2/2 red Rebel creature token",
            "j": "1/1 colorless Hero creature token"}[m[1][0]]
    tok = fx.token(text, self.ctx(), self.quoted)
    d["abilities"].append(trigger({"enters": "this"}, [{"create_token": {"token": tok}}, {"attach": {"what": "this", "to": "last"}}]))


@expanded(r"outlast (" + MANA + ")")
def x_outlast(self, m, d):
    d["abilities"].append({"activated": {"cost": [{"mana": check_mana(m[1].upper())}, "tap"], "sorcery_speed": True,
                                         "do": {"effects": [{"put_counters": {"on": "this", "kind": "+1/+1"}}]}}})


@expanded(r"([a-z]+|basic land|artifact land)cycling" + COST)
def x_landcycling(self, m, d):
    from_zone(d, "hand", parts_of(m, 2) + ["discard_this"], [{"search": {"what": exact_noun(m[1], "library"), "to": "hand"}}], cycling=True)


@expanded(r"fear")
def x_fear(self, m, d):
    f = {"any_of": [{"type": "artifact"}, {"color": "B"}]}
    d["abilities"].append({"static": {"affects": "this", "gives": [{"blocked_only_by": f}]}})


@expanded(r"mobilize (\d+)")
def x_mobilize(self, m, d):
    tok = fx.token("1/1 red Warrior creature token", self.ctx(), self.quoted)
    d["abilities"].append(trigger({"attacks": "this"}, [
        {"create_token": {"token": tok, "count": int(m[1]), "tapped": True, "attacking": True}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}}]))


@expanded(r"(persist|undying)")
def x_persist(self, m, d):
    d["abilities"].append(comes_back("-1/-1" if m[1] == "persist" else "+1/+1"))


def comes_back(kind):
    return trigger({"dies": "this"}, [{"put_onto_battlefield": {"what": "this", "counters": [[kind, 1]]}}],
                   cond={"not": {"at_least": [{"counters_on": {"on": "this", "kind": kind}}, 1]}})


@expanded(r"(fading|vanishing) (\d+)")
def x_fading(self, m, d):
    kind = "fade" if m[1] == "fading" else "time"
    left = {"at_least": [{"counters_on": {"on": "this", "kind": kind}}, 1]}
    remove = {"remove_counters": {"from": "this", "kind": kind}}
    d["abilities"].append({"enters_with": {"counters": [[kind, int(m[2])]]}})
    if kind == "fade":
        d["abilities"].append(trigger({"step_begins": {"step": "upkeep"}},
                                      [{"if": {"is": left, "then": [remove], "else": [{"sacrifice_objects": "this"}]}}]))
    else:
        d["abilities"].append(trigger({"step_begins": {"step": "upkeep"}}, [
            remove, {"if": {"is": {"not": left}, "then": [{"when_you_do": {"effects": [{"sacrifice_objects": "this"}]}}]}}], cond=left))


@expanded(r"decayed")
def x_decayed(self, m, d):
    d["abilities"] += [{"static": {"affects": "this", "gives": [{"rule": "cant_block"}]}},
                       trigger({"attacks": "this"}, [{"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}},
                                                                "do": [{"sacrifice_objects": "this"}]}}])]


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
    f = all_of([exact_noun(re.sub(r" creature$", "", m[1]) + " creature" if m[1] != "commander" else "commander"), {"controller": "you"}])
    attach(d, [{"mana": check_mana(m[2].upper())}], f)


@expanded(r"fortify" + COST)
def x_fortify(self, m, d):
    attach(d, parts_of(m), {"all": [{"type": "land"}, {"controller": "you"}]})


def attach(d, cost, f):
    ability(d, {"activated": {"cost": cost, "sorcery_speed": True, "do": {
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


@expanded(r"kicker (" + MANA + ") and/or (" + MANA + ")")
def x_two_kickers(self, m, d):
    for c in (m[1].upper(), m[2].upper()):
        option(d, "kicker " + c, check_mana(c))


@expanded(r"multikicker" + COST)
def x_multikicker(self, m, d):
    option(d, "kicker", cost_of(m), True)


@expanded(r"(buyback|entwine)" + COST)
def x_buyback(self, m, d):
    option(d, m[1], cost_of(m, 2))


@expanded(r"flashback" + COST)
def x_flashback(self, m, d):
    d["flashback"] = cost_of(m)


def printed_cost(d):
    if "cost" not in d:
        raise Unsupported("keyword: without a mana cost")
    return {"mana": d["cost"]}


@expanded(r"retrace")
def x_retrace(self, m, d):
    way(d, "retrace", [printed_cost(d), {"discard": {"what": {"type": "land"}}}], **{"from": "graveyard"})


@expanded(r"disturb" + COST)
def x_disturb(self, m, d):
    way(d, "disturb", cost_of(m), **{"from": "graveyard", "side": 1})


@expanded(r"jump-start")
def x_jump_start(self, m, d):
    way(d, "jump-start", [printed_cost(d), {"discard": {}}], **{"from": "graveyard", "exile_after": True})


@expanded(r"escape\u2014(.+)")
def x_escape(self, m, d):
    way(d, "escape", costs.cost(m[1]), **{"from": "graveyard"})


@expanded(r"~ escapes with (\w+) \+1/\+1 counters? on it")
def x_escapes_with(self, m, d):
    ability(d, {"enters_with": {"counters": [["+1/+1", number(m[1])]], "if": {"cast_as": "escape"}}})


@expanded(r"evoke" + COST)
def x_evoke(self, m, d):
    way(d, "evoke", cost_of(m))
    ability(d, trigger({"enters": "this"}, [{"sacrifice_objects": "this"}], cond={"cast_as": "evoke"}))


NEXT_END = {"step_begins": {"step": "end", "whose": "any"}}


def hasty(d, name, last):
    """Haste, and something happens at the next end step."""
    by = {"cast_as": name}
    ability(d, {"static": {"affects": "this", "gives": [{"add_keyword": "haste"}], "if": by}},
            trigger({"enters": "this"}, [{"later": {"when": NEXT_END, "do": [last]}}], cond=by))


@expanded(r"dash" + COST)
def x_dash(self, m, d):
    way(d, "dash", cost_of(m))
    hasty(d, "dash", {"return_to_hand": "this"})


@expanded(r"blitz" + COST)
def x_blitz(self, m, d):
    way(d, "blitz", cost_of(m))
    hasty(d, "blitz", {"sacrifice_objects": "this"})
    ability(d, trigger({"dies": "this"}, [{"draw": {}}], cond={"cast_as": "blitz"}))


def once(t):
    return {"at_least": [{"happened": t}, 1]}


@expanded(r"spectacle" + COST)
def x_spectacle(self, m, d):
    way(d, "spectacle", cost_of(m), **{"if": once({"loses_life": "opponent"})})


@expanded(r"surge" + COST)
def x_surge(self, m, d):
    way(d, "surge", cost_of(m), **{"if": once({"casts_spell": {}})})


@expanded(r"prowl" + COST)
def x_prowl(self, m, d):
    kinds = any_of([{"subtype": s} for s in d.get("subtypes", [])] or [{"subtype": "Rogue"}])
    hit = {"source": {"all": [kinds, {"controller": "you"}]}, "to": "player", "combat_only": True}
    way(d, "prowl", cost_of(m), **{"if": once({"deals_damage": hit})})


@expanded(r"impending (\d+)" + COST)
def x_impending(self, m, d):
    by = {"cast_as": "impending"}
    way(d, "impending", cost_of(m, 2))
    left = {"at_least": [{"counters_on": {"on": "this", "kind": "time"}}, 1]}
    ability(d, {"enters_with": {"counters": [["time", int(m[1])]], "if": by}},
            {"static": {"affects": "this", "gives": [{"remove_type": "creature"}], "if": {"all": [by, left]}}},
            trigger({"step_begins": {"step": "end"}}, [{"remove_counters": {"from": "this", "kind": "time"}}], cond=by))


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


NOT_LEGENDARY = {"remove_supertype": "legendary"}


@expanded(r"(embalm|eternalize)" + COST)
def x_embalm(self, m, d):
    change = ["no_mana_cost", {"set_colors": ["W" if m[1] == "embalm" else "B"]}, {"add_subtype": "Zombie"}]
    if m[1] == "eternalize":
        change.append({"set_pt": [4, 4]})
    from_zone(d, "graveyard", parts_of(m, 2) + ["exile_this"], [{"create_copy": {"of": "this", "except": change}}], sorcery_speed=True)


@expanded(r"unearth" + COST)
def x_unearth(self, m, d):
    there = {"what": "last", "gives": [{"add_keyword": "haste"}, {"rule": "exiled_instead_of_leaving"}], "until": "forever"}
    from_zone(d, "graveyard", parts_of(m), [{"put_onto_battlefield": {"what": "this"}}, {"modify": there},
                                            {"later": {"when": NEXT_END, "do": [{"exile": "last"}]}}], sorcery_speed=True)


# ---- Copies of the spell itself ----

def copies(d, name, count=None):
    e = {"what": "this"}
    if count is not None:
        e["count"] = count
    t = trigger({"casts_spell": {"what": "this"}}, [{"copy_spell": e}], cond={"paid": name})
    t["triggered"] = {"when": t["triggered"]["when"], "from": "stack", "if": {"paid": name}, "do": t["triggered"]["do"]}
    ability(d, t)


@expanded(r"replicate" + COST)
def x_replicate(self, m, d):
    option(d, "replicate", cost_of(m), True)
    copies(d, "replicate", {"times_paid": "replicate"})


@expanded(r"casualty (\d+)")
def x_casualty(self, m, d):
    f = {"all": [{"type": "creature"}, {"power_at_least": int(m[1])}]}
    option(d, "casualty", [{"sacrifice": {"what": f}}])
    copies(d, "casualty")


@expanded(r"conspire")
def x_conspire(self, m, d):
    colors = [c for c in "WUBRG" if c in d.get("cost", "")]
    if not colors:
        raise Unsupported("keyword: conspire")
    f = all_of([{"type": "creature"}, any_of([{"color": c} for c in colors])])
    option(d, "conspire", [{"tap_others": {"what": f, "count": 2}}])
    copies(d, "conspire")


@expanded(r"bargain")
def x_bargain(self, m, d):
    f = {"any_of": [{"type": "artifact"}, {"type": "enchantment"}, "token"]}
    option(d, "bargain", [{"sacrifice": {"what": f}}])


@expanded(r"squad" + COST)
def x_squad(self, m, d):
    option(d, "squad", cost_of(m), True)
    ability(d, trigger({"enters": "this"}, [{"create_copy": {"of": "this", "count": {"times_paid": "squad"}}}], cond={"paid": "squad"}))


@expanded(r"rebound")
def x_rebound(self, m, d):
    self.rebound = True


# ---- Cheaper spells ----

def less(d, n, cond=None):
    e = {"spells": "this", "by": -n if isinstance(n, int) else {"times": [-1, n]}}
    if cond is not None:
        e["if"] = cond
    ability(d, {"change_cost": e})


@expanded(r"affinity for (.+)")
def x_affinity(self, m, d):
    less(d, {"count": all_of([exact_noun(m[1]), {"controller": "you"}])})


@expanded(r"undaunted")
def x_undaunted(self, m, d):
    less(d, {"count_sel": "each_opponent"})


# ---- Triggers ----

COUNTER = {"put_counters": {"on": "this", "kind": "+1/+1"}}
MINE = {"all": [{"type": "creature"}, {"controller": "you"}]}


def counters(on, n=1):
    e = {"on": on, "kind": "+1/+1"}
    if n != 1:
        e["count"] = n
    return {"put_counters": e}


@expanded(r"changeling")
def x_changeling(self, m, d):
    ability(d, {"static": {"affects": "this", "gives": ["every_creature_type"]}})


@expanded(r"exalted")
def x_exalted(self, m, d):
    ability(d, trigger({"attacks_alone": MINE}, [{"modify": {"what": "that", "gives": [{"add_pt": [1, 1]}]}}]))


@expanded(r"bloodthirst (\d+)")
def x_bloodthirst(self, m, d):
    hit = once({"deals_damage": {"source": "any", "to": "opponent"}})
    ability(d, {"enters_with": {"counters": [["+1/+1", int(m[1])]], "if": hit}})


@expanded(r"sunburst")
def x_sunburst(self, m, d):
    ability(d, {"enters_with": {"counters": [["+1/+1" if "creature" in d["types"] else "charge", "colors_spent"]]}})


@expanded(r"mentor")
def x_mentor(self, m, d):
    f = {"all": [{"type": "creature"}, "attacking", {"power_at_most": {"plus": [{"power_of": "this"}, -1]}}]}
    ability(d, trigger({"attacks": "this"}, [counters({"target": 0})], targets=[{"what": {"permanent": f}}]))


@expanded(r"training")
def x_training(self, m, d):
    f = {"all": [{"type": "creature"}, "other", {"power_at_least": {"plus": [{"power_of": "this"}, 1]}}]}
    ability(d, trigger({"attack_with": {"what": f, "this": True}}, [counters("this")]))


@expanded(r"frenzy (\d+)")
def x_frenzy(self, m, d):
    ability(d, trigger({"unblocked": "this"}, [{"modify": {"what": "this", "gives": [{"add_pt": [int(m[1]), 0]}]}}]))


@expanded(r"poisonous (\d+)")
def x_poisonous(self, m, d):
    ability(d, trigger({"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
                       [{"poison": {"who": "that_player", "count": int(m[1])}}]))


@expanded(r"afflict (\d+)")
def x_afflict(self, m, d):
    ability(d, trigger({"becomes_blocked": "this"}, [{"lose_life": {"who": "that_player", "amount": int(m[1])}}]))


@expanded(r"soulshift (\d+)")
def x_soulshift(self, m, d):
    f = {"all": [{"subtype": "Spirit"}, {"mana_value_at_most": int(m[1])}, {"owner": "you"}]}
    ability(d, trigger({"dies": "this"}, [{"may": {"do": [{"return_to_hand": {"target": 0}}]}}],
                       targets=[{"what": {"card_in": {"zone": "graveyard", "filter": f}}}]))


@expanded(r"graft (\d+)")
def x_graft(self, m, d):
    have = {"at_least": [{"counters_on": {"on": "this", "kind": "+1/+1"}}, 1]}
    still = {"matches": [{"each": "this"}, {"has_counter": "+1/+1"}]}
    move = [{"remove_counters": {"from": "this", "kind": "+1/+1"}}, counters("that")]
    ability(d, {"enters_with": {"counters": [["+1/+1", int(m[1])]]}},
            trigger({"enters": {"all": [{"type": "creature"}, "other"]}}, [{"if": {"is": still, "then": [{"may": {"do": move}}]}}], cond=have))


@expanded(r"extort")
def x_extort(self, m, d):
    drain = [{"lose_life": {"who": "each_opponent", "amount": 1}}, {"gain_life": {"amount": {"count_sel": "each_opponent"}}}]
    ability(d, trigger({"casts_spell": {}}, [{"pay": {"cost": "{W/B}", "then": drain}}]))


@expanded(r"exploit")
def x_exploit(self, m, d):
    t = trigger({"enters": "this"}, [{"may": {"do": [{"sacrifice": {"what": {"type": "creature"}}}]}}])
    self.exploit = t["triggered"]["do"]["effects"][0]["may"]["do"]
    ability(d, t)


@expanded(r"ravenous")
def x_ravenous(self, m, d):
    ability(d, {"enters_with": {"counters": [["+1/+1", "x"]]}},
            trigger({"enters": "this"}, [{"draw": {}}], cond={"at_least": ["x", 5]}))


@expanded(r"backup (\d+)")
def x_backup(self, m, d):
    effects = [counters({"target": 0}, int(m[1]))]
    ability(d, trigger({"enters": "this"}, effects, targets=[{"what": {"permanent": {"type": "creature"}}}]))
    self.backup = (effects, len(d["abilities"]), len(d["keywords"]))


@expanded(r"cumulative upkeep" + COST)
def x_cumulative(self, m, d):
    age = {"counters_on": {"on": "this", "kind": "age"}}
    ability(d, trigger({"step_begins": {"step": "upkeep"}}, [
        {"put_counters": {"on": "this", "kind": "age"}},
        {"pay": {"cost": cost_of(m), "times": age, "else": [{"sacrifice_objects": "this"}]}}]))


@expanded(r"recover" + COST)
def x_recover(self, m, d):
    f = {"all": [{"type": "creature"}, {"owner": "you"}]}
    t = trigger({"dies": f}, [{"pay": {"cost": cost_of(m), "then": [{"return_to_hand": "this"}], "else": [{"exile": "this"}]}}])
    ability(d, {"triggered": {"when": {"dies": f}, "from": "graveyard", "do": t["triggered"]["do"]}})


# ---- Abilities that work in the hand or graveyard ----

def from_zone(d, zone, cost, effects, targets=None, **more):
    do = {"effects": effects}
    if targets:
        do["targets"] = targets
    ability(d, {"activated": {"cost": cost, **more, "from": zone, "do": do}})


ONE_CREATURE = [{"what": {"permanent": {"type": "creature"}}}]


@expanded(r"scavenge" + COST)
def x_scavenge(self, m, d):
    from_zone(d, "graveyard", parts_of(m) + ["exile_this"], [counters({"target": 0}, {"power_of": "this"})], ONE_CREATURE, sorcery_speed=True)


@expanded(r"reinforce (\d+|x)" + COST)
def x_reinforce(self, m, d):
    n = "x" if m[1] == "x" else int(m[1])
    from_zone(d, "hand", parts_of(m, 2) + ["discard_this"], [counters({"target": 0}, n)], ONE_CREATURE)


@expanded(r"transmute" + COST)
def x_transmute(self, m, d):
    same = {"mana_value_of": "this"}
    f = {"all": [{"mana_value_at_most": same}, {"mana_value_at_least": same}]}
    from_zone(d, "hand", parts_of(m) + ["discard_this"], [{"search": {"what": f, "to": "hand"}}], sorcery_speed=True)


@expanded(r"craft with (.+?) (" + MANA + ")")
def x_craft(self, m, d):
    f = exact_noun(re.sub(r"^an? ", "", m[1]))
    if re.match(r"one or more|two|three|four|five|six|seven", m[1]):
        raise Unsupported("keyword: " + m[0])
    other = {"one_of": [[{"exile": {"what": f, "from": "battlefield"}}], [{"exile": {"what": f}}]]}
    ability(d, {"activated": {"cost": [{"mana": check_mana(m[2].upper())}, "exile_this", other], "sorcery_speed": True,
                              "do": {"effects": [{"put_onto_battlefield": {"what": "this", "transformed": True}}]}}})


@expanded(r"more than meets the eye" + COST)
def x_more(self, m, d):
    way(d, "more than meets the eye", cost_of(m), side=1)


@expanded(r"learn")
def x_learn(self, m, d):
    raise Unsupported("keyword: learn")
