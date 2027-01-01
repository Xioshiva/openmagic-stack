"""What creatures must or can't do in combat: goad, "attacks if able", "must be
blocked", "can't attack alone"."""
import re

from conditions import condition
from effects import gives, on_battlefield, restrictions
from effects import rule
from phrases import N, fail, objects, player
from statics import rule as static
from words import exact_noun, number

IT = r"~|it|that (?:creature|token)|them|target .+?|another target .+?|up to one (?:other )?target .+?|enchanted creature|equipped creature"
WHOM = r"you|a player other than you|a player|that player|that opponent|target player|target opponent|enchanted player|defending player|the chosen player"
OWN = {"~": "this", "enchanted creature": "host", "equipped creature": "host"}


def combat(name, value=None):
    return {"combat": name if value is None else {name: value}}


NO_COMPANY = {"attack": combat("attacks_only_with", {}), "block": combat("blocks_only_with", {})}
SIMPLE = {
    "must be blocked": [combat("must_be_blocked", "any")],
    "blocks": [{"rule": "must_block"}], "block": [{"rule": "must_block"}],
    "attacks": [{"rule": "must_attack"}], "attack": [{"rule": "must_attack"}],
    "attacks or blocks": [{"rule": "must_attack"}, {"rule": "must_block"}],
    "attack or block": [{"rule": "must_attack"}, {"rule": "must_block"}],
    "can't attack alone": [NO_COMPANY["attack"]], "can't block alone": [NO_COMPANY["block"]],
    "can't attack or block alone": [NO_COMPANY["attack"], NO_COMPANY["block"]],
    "can only attack alone": [combat("attacks_only_alone")],
    "can block any number of creatures": [{"block_more": 99}],
    "can attack as though it didn't have defender": [{"rule": "ignores_defender"}],
    "can attack as though they didn't have defender": [{"rule": "ignores_defender"}],
    "can attack as though it had haste": [{"rule": "attacks_with_haste"}],
    "can attack as though they had haste": [{"rule": "attacks_with_haste"}],
    "can attack your opponents and planeswalkers your opponents control as though those creatures had haste":
        [combat("haste_against", {"near": "each_opponent"})],
    "assigns no combat damage": [{"rule": "no_combat_damage"}],
    "can't be regenerated": [{"rule": "cant_be_regenerated"}],
    "can't be enchanted": [{"cant_be_attached": {"subtype": "Aura"}}],
    "is goaded": [combat("goaded")], "are goaded": [combat("goaded")],
    "can't attack you": [combat("cant_attack", {"player": "you"})],
    "can't attack you or planeswalkers you control": [combat("cant_attack", {"near": "you"})],
    "can't attack you or permanents you control": [combat("cant_attack", {"near": "you"})],
}


def only_if(what, how, text, c):
    """ "can't attack unless defending player controls an Island" """
    text = text.lower()
    whom = {"attack": "defending player", "block": "attacking player"}[what]
    if whom not in text:
        return None
    text = text.replace(whom + "'s", "that player's").replace(whom, "that player")
    keep, c.they = c.they, "that_player"
    cond = condition(text, c)
    c.they = keep
    return combat(what + "s_only_if", {"not": cond} if how == "if" else cond)


def attacked(t, c):
    # "A player other than you" is one of your opponents.
    return {"a player other than you": "each_opponent", "a player": "each_player"}.get(t.lower()) or player(t, c)


def limits(t, c):
    """What follows the creature, without a time. `None` if it is something else."""
    able = re.fullmatch(r"(.+?)(?: each (?:combat|turn))? if able", t)
    if able and able[1] in SIMPLE and not able[1].startswith("can"):
        return SIMPLE[able[1]]
    low = re.sub(r" each combat$", "", t)
    m = re.fullmatch(r"assigns? combat damage equal to (?:its|their) toughness rather than (?:its|their) power", low)
    if m:
        return [{"rule": "damage_by_toughness"}]
    m = re.fullmatch(r"(saddles mounts and )?crews vehicles using its toughness rather than its power", low)
    if m:
        return [{"rule": "crews_by_toughness"}] + ([{"rule": "saddles_by_toughness"}] if m[1] else [])
    m = re.fullmatch(r"can't be the targets? of (.+)", low)
    if m:
        import aiming
        return aiming.bans(m[1], c)
    if low in SIMPLE and (low.startswith(("can", "is ", "are ", "assigns no"))):
        return SIMPLE[low]
    if able:
        m = re.fullmatch(r"must be blocked by (?:an? )?(.+)", able[1])
        if m and not re.match(N + r"\b|exactly", m[1]):
            return [combat("must_be_blocked", exact_noun(m[1], c=c))]
        m = re.fullmatch(r"attacks? (" + WHOM + r")", able[1])
        if m:
            return [combat("must_attack", {"player": attacked(m[1], c)})]
        return None
    m = re.fullmatch(r"can't be blocked by more than (" + N + r") creatures?", low)
    if m:
        return [combat("max_blockers", number(m[1]))]
    m = re.fullmatch(r"can't be blocked except by (" + N + r") or more creatures", low)
    if m:
        return [combat("min_blockers", number(m[1]))]
    m = re.fullmatch(r"can block (?:an|(" + N + r")) additional (?:(" + N + r") )?creatures?", low)
    if m:
        return [{"block_more": number(m[1] or m[2] or "one")}]
    m = re.fullmatch(r"can block only (.+)", low)
    if m:
        return [{"blocks_only": exact_noun(m[1], c=c)}]
    m = re.fullmatch(r"(can't attack|can't block) (unless|if) (.+)", low)
    if m:
        got = only_if(m[1][6:], m[2], m[3], c)
        return [got] if got else None
    m = re.fullmatch(r"can't block (or be blocked by )?(?!(?:it|~|that .+|them|target .+|enchanted .+|equipped .+|unless .+|if .+|and .+)$)(.+)", low)
    if m and not re.match(r"(?:this|alone|creatures? and)\b", m[2]):
        f = exact_noun(m[2], c=c)
        # "Creatures you control" is about whoever says so, not about who blocks.
        seen = "controller" in str(f) or "power" in str(f) and "of" in str(f)
        out = [combat("cant_block", {"each": f}) if seen else {"blocks_only": {"not": f}}]
        if m[1]:
            out.append({"blocked_only_by": {"not": f}})
        return out
    m = re.fullmatch(r"(saddles mounts and )?crews? vehicles as though (?:its|their) power were (" + N + r") greater", low)
    if m:
        return [{"crew_power": number(m[2])}] + ([{"saddle_power": number(m[2])}] if m[1] else [])
    return None


# ---- Lines ----

@static(r"(~|enchanted creature|equipped creature) (can't attack|can't block) (unless|if) (.+)")
def s_only_if(m, c, p):
    got = only_if(m[2].lower()[6:], m[3].lower(), m[4], c) or fail("line", m[0])
    return [{"static": {"affects": OWN[m[1].lower()], "gives": [got]}}]


@static(r"(?:you may have (~|enchanted creature|equipped creature) assign its|(enchanted creature|equipped creature)'s controller may have it assign its) "
        r"combat damage as though it weren't blocked")
def s_through(m, c, p):
    return [{"static": {"affects": OWN[(m[1] or m[2]).lower()], "gives": [{"rule": "as_though_unblocked"}]}}]


@static(r"(?:all (creatures|.+?)|each (creature|.+?)) able to block (~|enchanted creature|equipped creature) (?:do|does) so")
def s_lure(m, c, p):
    f = exact_noun(m[1] or m[2], c=c)
    return [{"static": {"affects": OWN[m[3].lower()], "gives": [combat("lures", "any" if f == {"type": "creature"} else f)]}}]


@static(r"(.+?) can't block (it|~)")
def s_cannot_block_this(m, c, p):
    if m[1].lower() in OWN or re.match(r"(?:you|players?|your)\b", m[1], re.I):
        fail("line", m[0])
    f = exact_noun(re.sub(r"^(?:each|all) ", "", m[1].lower()), c=c)
    return [{"static": {"affects": f, "gives": [combat("cant_block", "this")]}}]


@static(r"([^\"]+?) (can't (?:attack|block|be blocked|attack or block|be the target of spells)|attacks each combat if able) (if|unless) ([^\"]+)")
def s_limit_if(m, c, p):
    if re.search(r"defending player|attacking player|\bpays?\b|attacks?\b|attacking|blocks?\b|\btap\b", m[4]):
        fail("line", m[0])
    f = OWN.get(m[1].lower()) or exact_noun(re.sub(r"^(?:each|all) ", "", m[1].lower()), c=c)
    c.it = f if f in ("this", "host") else None
    cond = condition(m[4], c)
    gives_ = restrictions(m[2], c)
    return [{"static": {"affects": f, "gives": gives_, "if": cond if m[3].lower() == "if" else {"not": cond}}}]


# ---- Effects ----

def modify(s, gives, combat_only=False, until=None):
    until = until or ("end_of_combat" if combat_only else None)
    return [{"modify": {"what": s, "gives": gives, **({"until": until} if until else {})}}]


def who(t, c, whole):
    """The creatures that something is said about."""
    if re.match(IT + r"$|(?:each|all|those|they|the tokens?$|two|any number of|up to)\b", t, re.I):
        return on_battlefield(objects(t, c), c, whole)
    if re.match(r"(?:you|players?|your|opponents?|spells?|cards?|enchanted|equipped|an? |the )\b", t, re.I):
        fail("effect", whole)
    c.moved = None
    c.it = {"each": exact_noun(t, c=c)}
    return c.it


@rule(r"goad (.+)")
def r_goad(m, c, p):
    return modify(on_battlefield(objects(m[1], c), c, m[0]), [combat("goaded")], until="your_next_turn")


@rule(r"(.+?) (?:is|are) goaded (for the rest of the game|for as long as .+)")
def r_goaded(m, c, p):
    if not m[2].endswith("game"):
        fail("effect", m[0])
    return modify(who(m[1], c, m[0]), [combat("goaded")], until="forever")


@rule(r"(.+?) (blocks?|attacks?) this (turn|combat) if able")
def r_must(m, c, p):
    return modify(who(m[1], c, m[0]), limits(m[2].lower() + " if able", c), m[3].lower() == "combat")


@rule(r"(.+?) must be blocked (by .+ )?(?:each combat )?this (turn|combat) if able")
def r_must_be_blocked(m, c, p):
    s = who(m[1], c, m[0])
    got = limits(f"must be blocked {m[2] or ''}if able".lower(), c) or fail("effect", m[0])
    return modify(s, got, m[3].lower() == "combat")


@rule(r"(.+?) (attacks?) (" + WHOM + r")(?: during its controller's next combat phase)? this (turn|combat) if able")
def r_attack_whom(m, c, p):
    s = who(m[1], c, m[0])
    whom = attacked(m[3], c)
    c.it = s
    return modify(s, [combat("must_attack", {"player": whom})], m[4].lower() == "combat")


@rule(r"(.+?) (blocks?|can't block) (" + IT + r") this (turn|combat)( if able)?")
def r_block_whom(m, c, p):
    must = m[2].lower() != "can't block"
    if must != bool(m[5]):
        fail("effect", m[0])
    # "It" is what was named before, not the creature that blocks.
    before = objects(m[3], c) if m[3].lower() in OWN or m[3].lower() in ("it", "that creature", "that token", "them") else None
    s = who(m[1], c, m[0])
    other = before or on_battlefield(objects(m[3], c), c, m[0])
    if s == other:
        fail("unclear", m[0])
    c.it = other
    return modify(s, [combat("must_block" if must else "cant_block", other)], m[4].lower() == "combat")


@rule(r"(?:all (creatures|.+?)|each (creature|.+?)) able to block (" + IT + r")(?: this (turn|combat))? do(?:es)? so(?: this turn)?")
def r_lure(m, c, p):
    f = exact_noun(m[1] or m[2], c=c)
    if not m[4] and not m[0].lower().endswith("turn"):
        fail("effect", m[0])
    s = on_battlefield(objects(m[3], c), c, m[0])
    return modify(s, [combat("lures", "any" if f == {"type": "creature"} else f)], (m[4] or "").lower() == "combat")


@rule(r"(.+?) (can (?:attack|block) .+|can't be blocked .+|can't attack .+|can't block .+)")
def r_can(m, c, p):
    """The time stands in the middle: "can attack this turn as though it didn't have defender"."""
    t, n = re.subn(r" this (?:turn|combat)\b", "", m[2].lower())
    if n != 1:
        fail("effect", m[0])
    s = who(m[1], c, m[0])
    keep, c.it = c.it, None
    got = restrictions(t, c)
    c.it = keep
    return modify(s, got, "this combat" in m[2].lower())


@rule(r"(.+?) until end of combat")
def r_combat_long(m, c, p):
    import effects
    out = effects.one(m[1] + " until end of turn", c, p)
    for e in out:
        if not set(e) <= {"modify", "become_copy"} or "until" in next(iter(e.values())):
            fail("until end of combat", m[0])
        next(iter(e.values()))["until"] = "end_of_combat"
    return out


@rule(r"(.+?) ((?:gets?|gains?) .+?) until end of turn and ((?:must be blocked|attacks?|blocks?|can attack|can't be blocked|can't block|can block)\b.*)")
def r_both(m, c, p):
    s = who(m[1], c, m[0])
    t, n = re.subn(r"(?: each combat)? this turn\b", "", m[3].lower())
    if n != 1:
        fail("effect", m[0])
    keep, c.it = c.it, None if isinstance(c.it, dict) and "each" in c.it else c.it
    got = gives(m[2], c, p)
    c.it = None
    got += restrictions(t, c)
    c.it = keep
    return modify(s, got)
