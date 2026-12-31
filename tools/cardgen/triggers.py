"""Events: what stands after "when", "whenever" and "at".

An event is a pair: the fields of the triggered ability ("when" and its
limits), and what "it", "that player" and "that much" mean in the effect."""
import re

import words
from conditions import condition
from phrases import HOST, N, Ctx, fail
from words import KIND, Unsupported, all_of, any_of, counter_kind, exact_noun, number

RULES = []


def rule(pattern):
    rx = re.compile(pattern)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


WHO = {"you": "you", "an opponent": "opponent", "a player": "any", "another player": "opponent", "one of your opponents": "opponent",
       "each opponent": "opponent", "each player": "any", "one or more opponents": None}
P = r"(you|an opponent|a player|another player)"
ORDINALS = {"first": 1, "second": 2, "third": 3, "fourth": 4, "fifth": 5}
ALSO = r"(?:, and whenever |, and when |, and at | and whenever | and when | and at (?=the beginning))"


def event(when, about, **more):
    return {"when": when, **more}, about


def events(word, text):
    """Every event that the words describe."""
    low = text.lower().strip()
    parts = re.split(r"(" + ALSO + ")", low)
    if len(parts) > 1:
        out = events(word, parts[0])
        for sep, p in zip(parts[1::2], parts[2::2]):
            out += events("at" if " at" in sep else "whenever", p)
        return out
    if word == "at":
        return steps(low)
    try:
        return plain(low)
    except Unsupported:
        if word != "when" and not low.startswith("there are ") or not STATE.match(low):
            raise
        return state(low)


# Something that is so, and not something that happens (rule 603.8).
STATE = re.compile(r"(?:you|an opponent|a player) (?:don't control |doesn't control |(?:controls?|ha(?:ve|s)) (?!cast|drawn|gained|lost))|~'s (?:power|toughness) is |there (?:are|is) |no .+ (?:are|is) on the battlefield$"
                   r"|(?:~|enchanted \w+|equipped \w+) (?:has|isn't|is (?!put|dealt|turned|exiled|returned|sacrificed|destroyed|tapped|untapped|milled|discarded|countered))")


def state(low):
    c = Ctx(None, it="this")
    cond = condition(low, c)
    return [({"when": {"state": cond}}, {"it": c.it, "they": c.they})]


LIMITS = [
    # The first one of each turn.
    (r"(.+?) for the first time each turn", lambda m: {"nth": 1}),
    (r"(.+?) for the first time during each of your turns", lambda m: {"nth": 1, "while": "your_turn"}),
    (r"(.+?) during your turn", lambda m: {"while": "your_turn"}),
    (r"(.+?) during (?:an opponent's|another player's|each opponent's) turn", lambda m: {"while": {"not": "your_turn"}}),
    (r"(.+?) during your main phase", lambda m: {"while": condition("it's your main phase", Ctx(None))}),
    (r"(.+?) during combat", lambda m: {"while": {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]}}),
    (r"(.+?) while saddled", lambda m: {"while": {"matches": ["this", {"marked": "saddled"}]}}),
    (r"(.+?) while (?:~|this card) is in your graveyard", lambda m: {"from": "graveyard"}),
    (r"(.+?) while (.+)", lambda m: {"while": condition(m[2], Ctx(None, it="this"))}),
]


def plain(low):
    why = None
    for rx, f in RULES:
        m = rx.fullmatch(low)
        if m:
            try:
                got = f(m)
                return got if isinstance(got, list) else [got]
            except Unsupported as e:
                why = why or e
    for pattern, f in LIMITS:
        m = re.fullmatch(pattern, low)
        if m:
            try:
                more = f(m)
                got = plain(m[1])
            except Unsupported as e:
                why = why or e
                continue
            if "nth" in more and any("nth" in e or next(iter(e["when"])) not in SAME_OBJECT for e, _ in got):
                fail("trigger", low)
            if any(set(more) & set(e) for e, _ in got):
                fail("trigger", low)
            return [({**e, **more}, a) for e, a in got]
    # "~ enters or you cast a spell": two events.
    for m in re.finditer(r" or (?=(?:you|~|an?|another|enchanted|equipped|one|the) )", low):
        try:
            return plain(low[:m.start()]) + plain(low[m.end():])
        except Unsupported:
            continue
    # "~ enters or deals combat damage to a player"
    m = re.fullmatch(r"(~) ((?:enters|attacks|blocks|dies)) or ((?:enters|attacks|blocks|dies|deals|becomes|is|leaves)\b.*)", low)
    if m:
        return plain(f"{m[1]} {m[2]}") + plain(f"{m[1]} {m[3]}")
    raise why or Unsupported("trigger: whenever " + low)


# Events where the n-th one of a turn means the same player, or this very object.
SAME_OBJECT = ("gains_life", "loses_life", "becomes_target", "becomes_tapped", "becomes_untapped", "attacks", "deals_damage", "is_dealt_damage",
               "commits_crime", "draws", "discards", "casts_spell", "attack_with", "gets_counters")


# ---- Steps ----

STEP = {"upkeep": "upkeep", "draw step": "draw", "end step": "end", "combat": "begin_combat", "combat on your turn": "begin_combat",
        "first main phase": "precombat_main", "precombat main phase": "precombat_main", "postcombat main phase": "postcombat_main",
        "second main phase": "postcombat_main"}
AT = {"it": "this", "they": "that_player"}


def step(name, whose="you", **more):
    if name == "second main phase":
        more["nth"] = 1  # Not the third one of a turn (rule 505.1b).
    w = {"step": STEP.get(name, name)}
    if whose != "you":
        w["whose"] = whose
    return event({"step_begins": w}, dict(AT), **more)


MORE_STEPS = []


def steps_rule(f):
    MORE_STEPS.append(f)
    return f


def steps(low):
    for f in MORE_STEPS:
        got = f(low)
        if got:
            return got
    if low in ("end of combat", "the end of combat"):
        return [step("end_combat", "any")]
    if low == "end of combat on your turn":
        return [step("end_combat")]
    m = re.fullmatch(r"the beginning of (your|each player's|each opponent's|each other player's|the|each|enchanted player's) "
                     r"(upkeep|draw step|end step|combat on your turn|combat|first main phase|precombat main phase|postcombat main phase|second main phase)", low)
    if m:
        whose = {"your": "you", "each player's": "any", "each opponent's": "opponent", "each other player's": "opponent", "each": "any",
                 "the": "any"}.get(m[1])
        if m[2] == "combat on your turn":
            whose = "you"
        if whose:
            return [step(m[2], whose)]
    if low == "the beginning of each of your main phases":
        return [step("first main phase"), step("postcombat main phase")]
    if low == "the beginning of combat on your turn":
        return [step("combat")]
    if low == "the beginning of combat on each opponent's turn":
        return [step("combat", "opponent")]
    m = re.fullmatch(r"the beginning of (?:the (upkeep|end step|draw step) of enchanted (?:creature|permanent|land|artifact|enchantment)'s controller|"
                     r"enchanted (?:creature|permanent|land|artifact|enchantment)'s controller's (upkeep|end step|draw step))", low)
    if m:
        what, about = step(m[1] or m[2], "any", **{"while": {"turn_of": {"controller_of": "host"}}})
        return [(what, {**about, "it": "host"})]
    raise Unsupported("trigger: at " + low)


# ---- Whose and what ----

def subject(t):
    if t == "~":
        return "this"
    if t in HOST:
        return "host"
    if t == "your commander":
        return {"all": ["commander", {"owner": "you"}]}
    if t == "~ or equipped creature":
        return any_of(["this", "host"])
    m = re.fullmatch(r"~ or (another .+)", t)
    if m:
        return any_of(["this", exact_noun(m[1])])
    m = re.fullmatch(r"~ or (an? .+)", t)
    if m:
        return any_of(["this", exact_noun(re.sub(r"^an? ", "", m[1]))])
    m = re.fullmatch(r"(?:an? (?=.)|(?=another ))(.+)", t)
    if m and not re.match(r"player|opponent|spell|source|card", m[1]):
        # "Another creature or an artifact you control": the owner belongs to both.
        two = re.fullmatch(r"(another .+?|.+?) or an? (.+)", m[1])
        if two and not re.search(r"control|own", two[1]):
            f = exact_noun(two[2])
            mine = [{"controller": "you"}] if "you control" in two[2] else []
            return any_of([all_of([exact_noun(two[1]), *mine]), f])
        return exact_noun(m[1])
    fail("trigger subject", t)


def about(f, name=None, **more):
    """What the words after the event are about."""
    single = f in ("this", "host")
    it = f if single else "that"
    if f == "host" and name in ("dies", "leaves"):
        it = "that"
    return {"it": it, **more}


VERBS = {"enters": "enters", "dies": "dies", "attacks": "attacks", "blocks": "blocks", "leaves the battlefield": "leaves",
         "becomes blocked": "becomes_blocked", "is put into a graveyard from the battlefield": "dies", "becomes tapped": "becomes_tapped",
         "becomes untapped": "becomes_untapped", "transforms": "transforms", "attacks alone": "attacks_alone",
         "attacks and isn't blocked": "unblocked", "is dealt damage": "is_dealt_damage", "is turned face up": "turned_face_up"}
VERB = "|".join(sorted(VERBS, key=len, reverse=True))
FIXED = {"~ enters or is put into a graveyard from the battlefield": "~ enters or dies", "~ enter": "~ enters", "~ attack": "~ attacks", "~ die": "~ dies"}


@rule(r"(.+?) ((?:" + VERB + r")(?: or (?:" + VERB + r"))?)")
def e_object(m):
    if m[2] == "is turned face up":
        m = [m[0], re.sub(r"\bface-down ", "", m[1]), m[2]]  # It isn't any more.
    f = subject(m[1])
    out = []
    for v in m[2].split(" or "):
        name = VERBS[v] or fail("trigger", v)
        a = about(f, name)
        if name in ("attacks", "attacks_alone", "unblocked", "becomes_blocked"):
            # The player who is attacked, unless "that player" could be somebody else.
            a["they"] = "that_player" if "opponent" not in str(f) else None
        elif name in ("enters", "dies", "leaves", "becomes_tapped", "becomes_untapped", "turned_face_up") and f not in ("this", "host"):
            a["they"] = "that_player"
        if name == "is_dealt_damage":
            a["amount"] = True
        if name == "dies" and "face_down" in str(f):
            a["event_word"] = "face-down dies"
        out.append(event({name: f}, a))
    return out


@rule(r"~ (enters or )?transforms into ~")
def e_transforms(m):
    out = [event({"transforms": "this"}, {"it": "this"})]
    return ([event({"enters": "this"}, {"it": "this"})] if m[1] else []) + out


DOES = {"exploits a creature": "exploits", "mentors a creature": "mentors", "trains": "trains", "evolves": "evolves", "mutates": "mutates"}


@rule(r"(~|an? .+?) (" + "|".join(DOES) + ")")
def e_does(m):
    what = "this" if m[1] == "~" else exact_noun(re.sub(r"^an? ", "", m[1]))
    return event({"does": {"what": what, "word": DOES[m[2]]}}, {"it": "this" if m[1] == "~" else "that"})


@rule(r"(~|an? .+?) becomes (monstrous|renowned|saddled)")
def e_becomes_word(m):
    what = "this" if m[1] == "~" else exact_noun(re.sub(r"^an? ", "", m[1]))
    return event({"becomes": {"what": what, "word": m[2]}}, {"it": "this" if m[1] == "~" else "that"})


@rule(r"(~|~ enter|~ attack|~ die|~ enters or is put into a graveyard from the battlefield)")
def e_fixed(m):
    return plain(FIXED[m[1]]) if m[1] in FIXED else fail("trigger", m[0])


GROUP = {"enter": "enters", "die": "dies", "attack": "attacks", "leave the battlefield": "leaves", "become tapped": "becomes_tapped",
         "become untapped": "becomes_untapped", "are put into a graveyard from the battlefield": "dies"}


@rule(r"one or more (.+?) (" + "|".join(sorted(GROUP, key=len, reverse=True)) + ")")
def e_group(m):
    if m[2] == "attack":
        f = exact_noun(m[1])
        who = {} if "'controller': 'you'" in str(f) else {"who": "any"}
        return event({"attack_with": {**who, "what": f}}, {"it": None, "amount": True})
    return event({GROUP[m[2]]: exact_noun(m[1])}, {"it": None, "amount": True}, one_or_more=True)


@rule(r"you attack(?: with (one or more|" + N + r" or more|an?) (.+?))?")
def e_you_attack(m):
    w = {}
    if m[1]:
        what = exact_noun(m[2])
        if what != {"type": "creature"}:
            w["what"] = what
        n = number(m[1].split()[0])
        if n > 1:
            w["at_least"] = n
        if m[1] in ("a", "an"):
            fail("trigger", m[0])
    return event({"attack_with": w}, {"it": None, "amount": True})


@rule(r"~ and at least (one|two|three) (other .+?) attack")
def e_battalion(m):
    f = exact_noun(m[2])
    return event({"attack_with": {"what": f, "at_least": number(m[1]), "this": True}}, {"it": "this"})


TO = {"you": ("you", False), "you or a planeswalker you control": ("you", True), "a player": ("any", False), "an opponent": ("opponent", False),
      "a player or planeswalker": ("any", True), "one of your opponents": ("opponent", False),
      "one of your opponents or a planeswalker they control": ("opponent", True), "an opponent or a planeswalker they control": ("opponent", True),
      "you or one of your planeswalkers": ("you", True), "you or a planeswalker you control ": ("you", True)}


@rule(r"(one or more )?(.+?) attacks? (you|you or a planeswalker you control|a player|an opponent|a player or planeswalker|one of your opponents|"
      r"one of your opponents or a planeswalker they control)")
def e_attacks_player(m):
    f = exact_noun(m[2]) if m[1] else subject(m[2])
    whom, walkers = TO[m[3]]
    w = {"what": f, "whom": whom}
    if walkers:
        w["planeswalkers"] = True
    if m[1]:
        return event({"attacks_player": w}, {"it": None, "they": "that_player" if whom != "you" else None, "amount": True}, one_or_more=True)
    a = about(f, they="that_player" if whom != "you" else None)
    return event({"attacks_player": w}, {**a, "event_word": "attacks"} if f == "this" else a)


@rule(r"(two|three|four) or more (creatures you control) attack a player")
def e_many_attack_one(m):
    f = exact_noun(m[2])
    near = {"count": all_of([f, {"attacking_player": "that_player"}])}
    return event({"attacks_player": {"what": f, "whom": "any"}}, {"it": None, "they": "that_player"},
                 **{"one_or_more": True, "while": {"at_least": [near, number(m[1])]}})


@rule(r"(you|a player|an opponent) attacks? (you|a player|an opponent|one of your opponents|another one of your opponents)( with one or more .+)?")
def e_player_attacks(m):
    """Once for each player who is attacked, and only for players (rule 508.3e)."""
    who = {"you": {"controller": "you"}, "an opponent": {"controller": "opponent"}, "a player": "any"}[m[1]]
    what = exact_noun(m[3][len(" with one or more "):]) if m[3] else "any"
    if m[2] == "you" or (m[1], m[2]) == ("an opponent", "one of your opponents"):
        fail("trigger", m[0])
    f = all_of([x for x in (who, what) if x != "any"])
    # In both roles there is a player: only "that player" for the attacked one is clear.
    they = "that_player" if m[1] == "you" else None
    return event({"attacks_player": {"what": f, "whom": TO[m[2].replace("another one", "one")][0]}}, {"it": None, "they": they, "amount": False}, one_or_more=True)


@rule(r"(.+?) (blocks|becomes blocked by|blocks or becomes blocked by) (an? .*creature.*|a wall|a .+ or .+)")
def e_blocks(m):
    f = subject(m[1])
    other = exact_noun(re.sub(r"^an? ", "", m[3]))
    # "It" could be either creature unless the text says "that creature".
    a = {"it": "that", "they": None, "pair": f if f in ("this", "host") else "?"}
    out = []
    if m[2].startswith("blocks"):
        out.append(event({"blocks_one": {"who": f, "what": other}}, a))
    if "becomes" in m[2]:
        out.append(event({"blocked_by": {"who": f, "by": other}}, a))
    return out


# ---- Damage ----

HIT = {"a player": "player", "an opponent": "opponent", "a creature": "creature", "you": "you", "a player or planeswalker": "player_or_planeswalker",
       "a player or battle": "player_or_battle", "an opponent or battle": "opponent_or_battle", "one of your opponents": "opponent", "one or more players": "player", "one or more of your opponents": "opponent"}


@rule(r"(one or more )?(.+?) deals? (combat |noncombat )?damage(?: to (.+?))?")
def e_damage(m):
    if m[1] and m[2].startswith("of "):
        fail("trigger", m[0])
    src = m[2]
    if re.fullmatch(r"a source|a source (an opponent controls|you control)", src):
        f = {"controller": "opponent" if "opponent" in src else "you"} if "control" in src else "any"
    elif re.fullmatch(r"an? (.+?) source (an opponent controls|you control)", src):
        q = re.fullmatch(r"an? (.+?) source (an opponent controls|you control)", src)
        f = exact_noun(q[1] + " permanent " + q[2])
        fail("trigger", m[0])  # Spells are sources too, and they have other characteristics by then.
    else:
        f = exact_noun(src) if m[1] else subject(src)
    to = "anything" if m[4] is None else HIT.get(m[4]) or fail("trigger", m[0])
    if m[1] and to in ("anything", "creature"):
        fail("trigger", m[0])
    w = {"source": f, "to": to}
    if m[3]:
        w[m[3].strip() + "_only"] = True
    single = f in ("this", "host")
    # `that` is what was dealt damage if it is an object, and otherwise the source.
    player = to in ("player", "opponent", "you")
    a = {"it": f if single else "that" if player and not m[1] else None, "amount": True,
         "they": "that_player" if player and to != "you" else None}
    if to == "creature":
        a = {"it": "that", "pair": f if single else "?", "amount": True}
    if m[4] and m[4].startswith("one or more "):
        more = {"one_or_more": True} if m[1] else {}
        return event({"deals_damage": w}, {**a, "they": None}, **more, players_too=True)
    return event({"deals_damage": w}, a, **({"one_or_more": True} if m[1] else {}))


@rule(r"you(?:'re| are) dealt (combat |noncombat )?damage")
def e_you_hit(m):
    w = {"source": "any", "to": "you"}
    if m[1]:
        w[m[1].strip() + "_only"] = True
    return event({"deals_damage": w}, {"it": None, "amount": True}, one_or_more=True)  # Not for each source.


@rule(r"(an opponent|a player) is dealt (combat |noncombat )?damage")
def e_player_hit(m):
    w = {"source": "any", "to": {"an opponent": "opponent", "a player": "player"}[m[1]]}
    if m[2]:
        w[m[2].strip() + "_only"] = True
    return event({"deals_damage": w}, {"it": None, "they": "that_player", "amount": True}, one_or_more=True)


# ---- Spells ----

FROM = {"your hand": ["hand"], "your graveyard": ["graveyard"], "a graveyard": ["graveyard"], "exile": ["exile"],
        "anywhere other than your hand": ["library", "graveyard", "exile", "command"]}
THEIR = {"their hand": "your hand", "anywhere other than their hand": "anywhere other than your hand", "their graveyard": "your graveyard"}


@rule(P + r" casts? (or copy |or copies )?(an?|your|their|another) (?:(first|second|third|fourth|fifth) )?(.*?spell(?: .+?)??)( each turn| during each opponent's turn)?")
def e_cast(m):
    who = WHO[m[1]]
    what, targets = m[5], None
    w = {} if who == "you" else {"who": who}
    more = {}
    if bool(m[4]) != bool(m[6]) or m[3] in ("your", "their") and not m[4] or m[3] == "another":
        fail("trigger", m[0])
    if m[4]:
        more["nth"] = ORDINALS[m[4]]
        if "opponent" in m[6]:
            more["while"] = {"not": "your_turn"}
    x = re.search(r" with \{x\} in (?:its|their) mana costs?$", what)
    if x:
        what = what[:x.start()]
    q = re.fullmatch(r"(.+?) that targets (?!only )(?:an? (?=.)|(?=another )|one or more )?(.+)", what)
    if q:
        what = q[1]
        if re.search(r"\bonly\b|player|opponent$|you$", q[2]):
            fail("trigger", m[0])
        # "A creature you control" and "creatures" are the same question here.
        targets = "this" if q[2] == "~" else "host" if q[2] in HOST else exact_noun(q[2])
    q = re.fullmatch(r"(.+?) from (your hand|anywhere other than your hand|your graveyard|exile|a graveyard)", what)
    where = None
    if q and who == "you":
        what, where = q[1], FROM[q[2]]
    q = re.fullmatch(r"(.+?) from (" + "|".join(THEIR) + ")", what)
    if q and who != "you":
        what, where = q[1], FROM[THEIR[q[2]]]
    if re.search(r"\byou\b|\btheir\b|\{|during|\bfrom\b|turn|\bx\b", re.sub(r"you (?:control|own|don't own)", "", what)):
        fail("trigger", m[0])
    f = exact_noun(what, "stack")
    if x:
        f = all_of([f, "x_in_cost"])
    if where:
        f = all_of([f, {"cast_from": where}])
    if f != "any":
        w["what"] = f
    if targets:
        w["targets"] = targets
    if m[2]:
        w["copies"] = True
    pure = f in ({"cast_as": "prepared"}, {"type": "instant"}, {"type": "sorcery"}, {"any_of": [{"type": "instant"}, {"type": "sorcery"}]})
    a = {"it": "that", "they": "that_player" if who != "you" else None, "instants": pure, "about_spell": True}
    if x and who == "you":
        a["its_x"] = True  # "Put X +1/+1 counters on ~."
    if targets:
        a["aims"] = True
    if "targets_only" in str(f):
        a["aims"] = "only"  # "That creature" is what it targets.
    return event({"casts_spell": w}, a, **more)


@rule(P + r" cop(?:y|ies) an? (.*?spell)")
def e_copies_spell(m):
    f = exact_noun(m[2], "stack")
    w = {} if WHO[m[1]] == "you" else {"who": WHO[m[1]]}
    if f != "any":
        w["what"] = f
    return event({"copies_spell": w}, {"it": "that", "they": "that_player" if w.get("who") else None, "about_spell": True})


NAMED = "exhaust|loyalty|boast|power-up|ninjutsu|equip|crew|saddle|outlast|cycling|unearth|embalm|eternalize"
ON_STACK = {"it": "that", "about_spell": True}


def activates(m, called=None, of="any", **more):
    w = {}
    who = WHO[m[1]] if m[1] else "any"
    if who != "you":
        w["who"] = who
    if of != "any":
        w["of"] = of
    if called:
        w["called"] = called.lower().replace("-", "_")
    return event({"activates": {**w, **more}}, {**ON_STACK, "they": "that_player" if who != "you" else None})


def whose_ability(t):
    if t in ("~", "~'s"):
        return "this"
    t = re.sub(r"^an? ", "", t)
    if t in HOST:
        return "host"
    if re.search(r"card|without|\{", t):
        fail("trigger", t)
    return exact_noun(t)


@rule(P + r" activates? (?:an? |~'s )(" + NAMED + r")(?: or (" + NAMED + r"))? ability(?: of (.+))?")
def e_activates_named(m):
    of = "this" if "~'s" in m[0] else whose_ability(m[4]) if m[4] else "any"
    return [activates(m, k, of) for k in (m[2], m[3]) if k]


@rule(P + r" activates? an ability(?: of (?P<of>(?:(?!that isn't).)+?))?(?: that targets (?P<at>.+?))?(?P<not> that isn't a mana ability)?(?: that targets (?P<at2>.+?))?")
def e_activates(m):
    more = {"not_mana": True} if m["not"] else {}
    at = m["at"] or m["at2"]
    if at:
        if re.search(r"player|opponent|only", at):
            fail("trigger", m[0])
        more["targets"] = "this" if at == "~" else "host" if at in HOST else exact_noun(re.sub(r"^an? ", "", at))
    return activates(m, None, whose_ability(m["of"]) if m["of"] else "any", **more)


@rule(r"(?P<x>(?!))?an ability of (.+?) is activated")
def e_activated(m):
    return activates(m, None, whose_ability(m[2]))


@rule(r"you cast ~")
def e_cast_this(m):
    return event({"casts_spell": {"what": "this"}}, {"it": "this", "instants": words.INSTANT}, **{"from": "stack"})


# ---- Players ----

@rule(P + r" (gains? life|loses? life|draws? a card|discards? a card|commits? a crime|scry|scries|surveils?)")
def e_player(m):
    name = {"gain": "gains_life", "lose": "loses_life", "draw": "draws", "disc": "discards", "comm": "commits_crime", "scry": "scries",
            "scri": "scries", "surv": "surveils"}[m[2][:4]]
    a = {"it": None, "they": "that_player" if m[1] != "you" else None, "amount": "life" in m[2]}
    if name == "discards":
        a["it"], a["event_word"] = "that", name
    return event({name: WHO[m[1]]}, a)


@rule(P + r" searches their library")
def e_searches(m):
    return event({"searches_library": WHO[m[1]]}, {"it": None, "they": "that_player"})


@rule(r"you scry or surveil")
def e_scry_or_surveil(m):
    return [event({k: "you"}, {"it": None}) for k in ("scries", "surveils")]


@rule(P + r" draws? (?:your|their) (second|third|fourth|fifth) card each turn")
def e_draw_nth(m):
    return event({"draws": WHO[m[1]]}, {"it": None, "they": "that_player" if m[1] != "you" else None}, nth=ORDINALS[m[2]])


@rule(P + r" discards? (one or more (?:.+ )?cards|an? .+ card|~)")
def e_discard(m):
    who = {} if m[1] == "you" else {"who": WHO[m[1]]}
    they = "that_player" if m[1] != "you" else None
    if m[2] == "~":
        return event({"discards_one": {**who, "what": "this"}}, {"it": "this"}, **{"from": "graveyard"})
    if m[2].startswith("one"):
        what = exact_noun(m[2][12:], "graveyard")
        return event({"discards_one": {**who, "what": what}}, {"it": None, "they": they, "amount": True}, one_or_more=True)
    return event({"discards_one": {**who, "what": exact_noun(re.sub(r"^an? ", "", m[2]), "graveyard")}}, {"it": "that", "they": they})


@rule(P + r" cycles? (?:(or discards? )?(a|another) card|(~)|an? (.+ card))")
def e_cycle(m):
    who = {} if m[1] == "you" else {"who": WHO[m[1]]}
    if m[4]:
        return event({"cycles": {**who, "what": "this"}}, {"it": "this"}, **{"from": "graveyard"})
    what = {"what": "other"} if m[3] == "another" else {"what": exact_noun(m[5], "graveyard")} if m[5] else {}
    if m[2]:  # Cycling a card is discarding it.
        if not what:
            return event({"discards": WHO[m[1]]}, {"it": "that", "event_word": "discards"})
        return event({"discards_one": {**who, **what}}, {"it": "that"})
    return event({"cycles": {**who, **what}}, {"it": "that"})


@rule(P + r" plays? (?:a|another) land")
def e_land(m):
    if "another" in m[0]:
        fail("trigger", m[0])
    return event({"plays_land": {} if m[1] == "you" else {"who": WHO[m[1]]}}, {"it": "that", "they": "that_player" if m[1] != "you" else None})


@rule(P + r" sacrifices? (one or more|an?|another) (.+)")
def e_sacrifice(m):
    f = exact_noun(("another " if m[2] == "another" else "") + m[3])
    w = {} if m[1] == "you" else {"who": WHO[m[1]]}
    if f != "any":
        w["what"] = f
    they = "that_player" if m[1] != "you" else None
    if m[2].startswith("one"):
        return event({"sacrifices": w}, {"it": None, "they": they, "amount": True}, one_or_more=True)
    return event({"sacrifices": w}, {"it": "that", "they": they})


@rule(r"(?:you sacrifice ~|~ is sacrificed)")
def e_sacrifice_this(m):
    return event({"sacrifices": {"who": "any", "what": "this"}}, {"it": "this"})


# ---- Graveyards, counters, targets ----

@rule(r"(one or more|an?|another) (.*?cards?) (?:is|are) put into (your|a|an opponent's) graveyard from (anywhere(?: other than the battlefield)?|your library|their library|a library)")
def e_buried(m):
    side = {"your": [{"owner": "you"}], "a": [], "an opponent's": [{"owner": "opponent"}]}[m[3]]
    f = all_of([exact_noun(("another " if m[1] == "another" else "") + m[2], "graveyard"), {"not": "token"}, *side])
    w = {"what": f, "to": "graveyard"}
    if "other than" in m[4]:
        w["what"] = all_of([f, {"not": {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}}])
    if "library" in m[4]:
        w["from"] = "library"
        if m[4] == "your library" and m[3] != "your" or m[4] == "their library" and m[3] != "an opponent's":
            fail("trigger", m[0])
    if m[1].startswith("one"):
        return event({"moves": w}, {"it": None, "amount": True}, one_or_more=True)
    return event({"moves": w}, {"it": "that", "they": {"owner_of": "that"} if m[3] != "your" else None})


@rule(r"(one or more|an?|another) (.*?cards?) leaves? your graveyard")
def e_unburied(m):
    f = all_of([exact_noun(("another " if m[1] == "another" else "") + m[2], "graveyard"), {"not": "token"}, {"owner": "you"}])
    if m[1].startswith("one"):
        return event({"moves": {"what": f, "from": "graveyard"}}, {"it": None, "amount": True}, one_or_more=True)
    return event({"moves": {"what": f, "from": "graveyard"}}, {"it": None})


@rule(r"(one or more|an?) (?:" + KIND + r" )?counters? (?:is|are) put on (.+)")
def e_counters(m):
    f = subject(m[3])
    w = {"what": f}
    if m[2]:
        w["kind"] = counter_kind(m[2], m[0])
    if not m[1].startswith("one"):
        return event({"gets_counters": w}, about(f), each_counter=True)
    return event({"gets_counters": w}, about(f, amount=True), one_or_more=True)
