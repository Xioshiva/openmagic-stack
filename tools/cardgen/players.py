"""What players can and can't do, their hand size and life totals, emblems, and
more or fewer turns, phases and steps."""
import copy
import re

import describe
import effects as fx
import phrases
import protect
import words
from conditions import rule as when
from effects import rule
from phrases import N, all_of, exact_noun, fail, objects, value
from statics import rule as static
from theirs import own
from words import KIND, KW, KEYWORDS, Unsupported, number

GROUPS = {"you": "you", "your": "you", "players": "each_player", "each player": "each_player", "your opponents": "each_opponent",
          "opponents": "each_opponent", "each opponent": "each_opponent"}
SUBJECT = r"(you|players|each player|your opponents|opponents|each opponent|target players?|target opponent|that player|they|the chosen player|enchanted player|defending player)"
OWNER = r"(your|players'|each player's|your opponents'|each opponent's|target player's|target opponent's|that player's|the chosen player's|enchanted player's|their)"
COMBAT = {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]}
NOT_THE_HAND = ["graveyard", "library", "exile", "command"]
STEPS = {"untap": "untap", "upkeep": "upkeep", "draw": "draw", "combat": "begin_combat", "end": "end"}


def who_is(t, c):
    t = re.sub(r"'s$|(?<=s)'$", "", t.lower())
    t = {"their": "they"}.get(t, t)
    if t in GROUPS:
        if GROUPS[t] != "you":
            c.they, c.group = None, True
        return GROUPS[t]
    if t == "target players":
        fail("player", t)
    return phrases.player(t, c)


CLAUSES = []


def clause(pattern):
    """A rule for players: a function that returns (who, rules, condition)."""
    rx = re.compile(pattern, re.I)

    def deco(f):
        CLAUSES.append((rx, f))
        return f
    return deco


def read(t, c):
    """ "You can't lose the game and your opponents can't win the game" as a list
    of (who, rules, condition)."""
    why = None
    t = re.sub(r"\byou gain (?=hexproof|shroud|protection)", "you have ", t, flags=re.I)
    if re.search(r"play lands or cast spells from", t, re.I):
        fail("rule for a player", t)
    for rx, f in CLAUSES:
        m = rx.fullmatch(t)
        if m:
            saved = c.save()
            try:
                return [f(m, c)]
            except Unsupported as e:
                why = why or e
                c.load(saved)
    subject = re.match(SUBJECT + " ", t, re.I)
    for m in re.finditer(r",? and | or |, ", t):
        a, b = t[:m.start()], t[m.end():]
        if a.count('"') % 2:
            continue
        saved = c.save()
        try:
            left = read(a, c)
            if subject and not re.match(SUBJECT + r"|damage|creatures|spells|the ", b, re.I):
                # "... can't cast spells or activate abilities": the verb goes on.
                verb = re.match(SUBJECT + r" (can't|may|have|has|don't)\b", a, re.I)
                if not re.match(r"can|may|have|has|don't|doesn't|skip", b, re.I) and verb:
                    b = verb[2] + " " + b
                elif m[0] == " or ":
                    fail("rule for a player", t)
                b = ("that player" if re.match("target", subject[1], re.I) else subject[1]) + " " + b
            return left + read(b, c)
        except Unsupported as e:
            why = why or e
            c.load(saved)
    raise why or Unsupported("rule for a player: " + t)


def rules_for(found, cond=None, until=None):
    out = []
    for who, rules, own in found:
        if own is not None and until is not None:
            fail("rule for a player", str(own))
        e = {}
        if who != "you":
            e["who"] = who
        e["rules"] = rules
        both = [x for x in (cond, own) if x is not None]
        if both:
            e["if"] = both[0] if len(both) == 1 else {"all": both}
        if until is not None and until != "end_of_turn":
            e["until"] = until
        if out and {**out[-1], "rules": 0} == {**e, "rules": 0}:
            out[-1]["rules"] = out[-1]["rules"] + rules
        else:
            out.append(e)
    return [{"rules_for": e} for e in out]


# ---- Hand size, lands ----

@clause(SUBJECT + r" (?:have|has) no maximum hand size")
def p_no_hand_size(m, c):
    return who_is(m[1], c), ["no_max_hand_size"], None


@clause(OWNER + r" maximum hand size is (?:(reduced|increased) by (.+)|(?:equal to )?(.+))")
def p_hand_size(m, c):
    who = who_is(m[1], c)
    if m[2]:
        v = value(m[3], c)
        if m[2].lower() == "reduced":
            v = -v if isinstance(v, int) else {"times": [-1, v]}
        return who, [{"change_hand_size": v}], None
    return who, [{"max_hand_size": value(m[4], c)}], None


@clause(SUBJECT + r" may play (?:an additional land|(?:up to )?(" + N + r") additional lands|(any number of lands))(?: on each of (?:your|their) turns)?")
def p_lands(m, c):
    return who_is(m[1], c), ["any_number_of_lands" if m[3] else {"extra_lands": number(m[2]) if m[2] else 1}], None


@clause(SUBJECT + r" can't play lands")
def p_no_lands(m, c):
    return who_is(m[1], c), ["cant_play_lands"], None


# ---- Casting and activating ----

TIME = r"(?P<time> during (?:your|their own|each of your|combat)(?: turns?)?| on (?:your|their own) turns?)?"


def at_time(t):
    """The condition for "during your turn"."""
    t = (t or "").strip().lower()
    if not t:
        return None
    if t == "during combat":
        return COMBAT
    if t.endswith("your turn"):
        return "your_turn"
    fail("rule for a player", t)


FROM = r"(?: from (?P<from>graveyards or libraries|graveyards or exile|graveyards and libraries|graveyards|libraries|exile|their graveyards|anywhere other than (?:their|your) hands?|your hand))?"


def places(t):
    if t is None:
        return None
    t = t.lower()
    if t.startswith("anywhere"):
        return NOT_THE_HAND
    if t == "your hand":
        return ["hand"]
    return [z for z, w in (("graveyard", "graveyard"), ("library", "librar"), ("exile", "exile")) if w in t]


def spell(t, c):
    """ "noncreature spells with mana value 4 or greater" """
    return exact_noun(re.sub(r"\bspell\b", "spells", t.strip()), "stack", c=c)


@clause(SUBJECT + r" can't cast (?P<what>(?:(?!more than|additional)[^,]*? )?spells(?: with [^,]+?| that [^,]+?| of [^,]+?)?)" + FROM + TIME)
def p_cant_cast(m, c):
    e, f = {}, spell(m["what"], c)
    if f != "any":
        e["what"] = f
    if m["from"]:
        e["from"] = places(m["from"])
    return who_is(m[1], c), [{"cant_cast": e}], at_time(m["time"])


@clause(r"(?P<what>.+?) cards in (?P<from>(?:graveyards|libraries|exile)(?: (?:and|or) (?:graveyards|libraries|exile))?) can't enter the battlefield")
def p_cant_enter(m, c):
    return "each_player", [{"cant_enter": {"what": exact_noun(m["what"] + " cards", "cards", c=c), "from": places(m["from"])}}], None
@clause(r"spells and abilities your opponents control can't cause you to (discard cards)?(?: or )?(sacrifice permanents)?")
def p_spared(m, c):
    return "you", [{"cant_be_made_to": ["discard"] * bool(m[1]) + ["sacrifice"] * bool(m[2])}], None


@clause(r"lands (with .+?) can't be played")
def p_not_played(m, c):
    return "each_player", [{"cant_play": exact_noun("lands " + m[1], "hand", c=c)}], None


@clause(r"(?P<what>.*?spells(?: with .+)?) can't be cast")
def p_not_cast(m, c):
    return "each_player", [{"cant_cast": {"what": spell(m["what"], c)}}], None


@clause(SUBJECT + r" (?:can't cast more than|can cast no more than) (" + N + r") (?P<what>.*?spells?) each turn")
def p_limit(m, c):
    e, f = {}, spell(m["what"], c)
    if f != "any":
        e["what"] = f
    return who_is(m[1], c), [{"cant_cast": {**e, "limit": number(m[2])}}], None


@clause(SUBJECT + r" can(?:'t)? cast (?P<what>.*?spells) (?:only any time they could cast a sorcery|only as though they were sorceries)")
def p_sorcery_speed(m, c):
    if "can't" in m[0].lower():
        fail("rule for a player", m[0])
    return who_is(m[1], c), [{"cast_as_sorcery": spell(m["what"], c)}], None


@clause(SUBJECT + r" can cast (?P<what>.*?spells) only during (your turn|their own turns?)")
def p_own_turn(m, c):
    who, f = who_is(m[1], c), spell(m["what"], c)
    mine = m[3].lower() == "your turn"
    if mine != (who == "you"):
        fail("rule for a player", m[0])
    return who, [{"cant_cast": {} if f == "any" else {"what": f}}], {"not": "your_turn" if mine else {"turn_of": "that_player"}}


@clause(SUBJECT + r" can't activate abilities of (?P<what>[^.]+?)(?P<mana> unless they're mana abilities| that aren't mana abilities)?" + TIME)
def p_cant_activate(m, c):
    if re.search(r"\bcards?\b", m["what"]):
        fail("rule for a player", m[0])
    e = {"what": exact_noun(m["what"].lower(), c=c)}
    if not m["mana"]:
        e["mana"] = True
    return who_is(m[1], c), [{"cant_activate": e}], at_time(m["time"])


@clause(SUBJECT + r" can't activate abilities(?P<mana> unless they're mana abilities| that aren't mana abilities)?" + TIME)
def p_no_abilities(m, c):
    e = {"cards": True}
    if not m["mana"]:
        e["mana"] = True
    return who_is(m[1], c), [{"cant_activate": e}], at_time(m["time"])


@clause(r"(?P<what>(?!~).*?spells?(?: .+?)??)(?P<you> you control| you cast)?(?P<more> (?:with|that) .+?)? can't be countered")
def p_safe_spells(m, c):
    return "you" if m["you"] else "each_player", [{"spells_cant_be_countered": spell(m["what"] + (m["more"] or ""), c)}], None


# ---- What can't happen to them ----

@clause(SUBJECT + r" (?:have|has|gains?) (?P<what>hexproof|shroud|hexproof and shroud|(?:protection|hexproof) from .+)")
def p_keyword(m, c):
    who, what = who_is(m[1], c), m["what"].lower()
    if " from " in what:
        return who, protect.read(what, c), None
    return who, what.split(" and "), None


@clause(r"(?P<what>[^\"]*?creatures(?: [^\"]+?)?) can't attack you(?P<more> or planeswalkers you control)?")
def p_no_attack(m, c):
    e, f = {}, exact_noun(m["what"].lower(), c=c)
    if f != {"type": "creature"}:
        e["by"] = f
    if m["more"]:
        e["planeswalkers"] = True
    return "you", [{"cant_be_attacked": e}], None


PLAIN = {"can't gain life": "cant_gain_life", "can't lose life": "cant_lose_life", "can't lose the game": "cant_lose", "can't win the game": "cant_win",
         "don't lose the game for having 0 or less life": "no_loss_from_life", "can't search libraries": "cant_search",
         "can't get counters": "cant_get_counters"}


@clause(SUBJECT + r" (" + "|".join(PLAIN) + ")")
def p_plain(m, c):
    return who_is(m[1], c), [PLAIN[m[2].lower()]], None


@clause(r"your life total can't change")
def p_fixed_life(m, c):
    return "you", ["cant_gain_life", "cant_lose_life"], None


@clause(r"damage that would reduce your life total to less than 1 reduces it to 1 instead")
def p_survive(m, c):
    return "you", ["survive_damage"], None


@clause(SUBJECT + r" can't draw more than (" + N + r") cards? each turn")
def p_draws(m, c):
    return who_is(m[1], c), [{"draw_limit": number(m[2])}], None


@clause(r"damage can't be prevented")
def p_damage(m, c):
    return "you", [{"cant_prevent_damage": "any"}], None


@clause(r"combat damage(?: that would be dealt by (.+?))? can't be prevented")
def p_combat_damage(m, c):
    return "you", [{"cant_prevent_combat_damage": exact_noun(m[1].lower(), c=c) if m[1] else "any"}], None


@clause(r"damage that would be dealt by (~|.+?) can't be prevented")
def p_damage_by(m, c):
    return "you", [{"cant_prevent_damage": "this" if m[1] == "~" else exact_noun(m[1].lower(), c=c)}], None


@clause(r"the \"legend rule\" doesn't apply to (.+? you control)")
def p_legends(m, c):
    return "you", [{"no_legend_rule": exact_noun(m[1].lower(), c=c)}], None


@clause(r"the \"legend rule\" doesn't apply")
def p_no_legends(m, c):
    return "each_player", [{"no_legend_rule": "any"}], None


@clause(SUBJECT + r" (?:don't|doesn't) lose unspent (?:(white|blue|black|red|green|colorless) )?mana as steps and phases end")
def p_mana(m, c):
    kinds = [words.COLORS.get(m[2].lower(), "C")] if m[2] else list("WUBRGC")
    return who_is(m[1], c), [{"keeps_mana": kinds}], None


@clause(SUBJECT + r" can't untap more than (" + N + r") (.+) during (?:your|their) untap steps?")
def p_untap_most(m, c):
    return who_is(m[1], c), [{"untaps_at_most": {"what": words.exact_noun(m[3], c=c), "count": number(m[2])}}], None


@clause(r"(?:" + SUBJECT + r" )?skips? (?:your|their|that player's) (untap|upkeep|draw|combat) (?:steps?|phases?)(?: this turn)?")
def p_skip(m, c):
    return who_is(m[1] or "you", c), [{"skip_step": STEPS[m[2].lower()]}], None


# ---- As abilities and as effects ----

# Other lines that begin with "creatures" or "you" have rules of their own.
HINT = (r"(?=.*(?:can't (?:enter the battlefield|cast|be cast|activate|play|gain life|lose life|lose the game|win|search|get counters|draw|attack you|be prevented|change|cause|untap more than)\b|"
        r"maximum hand size|may play (?:an|any|up|one|two|three)|\"legend rule\"|lose the game for|unspent|skips? (?:your|their)|reduces it to 1|"
        r"spells?\b.* can't be countered|cast .*spells only|(?:you|players?|opponents?) (?:have|has) (?:hexproof|shroud|protection)))")


@static(HINT + r".+")
def s_rules(m, c, p):
    if re.search(r"\btarget\b|this turn|until|that player", m[0], re.I):
        fail("line", m[0])
    return rules_for(read(m[0], c))


@static(r"if an opponent would search a library, that player searches the top (" + N + r") cards of that library instead")
def s_searches_top(m, c, p):
    return [{"rules_for": {"who": "each_opponent", "rules": [{"searches_top": value(m[1], c)}]}}]


@static(r"you(?:,| and) (.+? you control|~) have (hexproof|shroud|(?:protection|hexproof) from .+)")
def s_you_and(m, c, p):
    groups = [("this" if x == "~" else exact_noun(x, c=c)) for x in re.split(r",? and |, ", m[1].lower())]
    gives = fx.gives("have " + m[2], c, p)
    return rules_for(read("you have " + m[2], c)) + [{"static": {"affects": f, "gives": gives}} for f in groups]


@rule(r"you and (.+? you control) gain (hexproof|shroud|(?:protection|hexproof) from .+?) until end of turn")
def r_you_and(m, c, p):
    f = {"each": exact_noun(m[1].lower(), c=c)}
    c.it = None
    return rules_for(read("you have " + m[2], c), until="end_of_turn") + [{"modify": {"what": f, "gives": fx.gives("have " + m[2], c, p)}}]


LASTS = {"this turn": "end_of_turn", "until end of turn": "end_of_turn", "until your next turn": "your_next_turn", "for the rest of the game": "forever"}


@rule(HINT.replace("have|has", "have|has|gains?") + r"(.+?) (" + "|".join(LASTS) + r")")
def r_rules(m, c, p):
    t = m[1]
    # "You can't lose the game this turn and your opponents can't win the game this turn."
    t = re.sub(" " + m[2] + r"(?=,? and )", "", t, flags=re.I)
    if re.search(r"\b(this turn|until|next)\b", t, re.I):
        fail("rule for a player", m[0])
    it = c.it
    out = rules_for(read(t, c), until=LASTS[m[2].lower()])
    c.it = it
    return out


def unpreventable(t, c, p, before):
    """ "~ deals 5 damage to target creature. The damage can't be prevented." """
    if not re.fullmatch(r"(?:the|this) damage can't be prevented", t, re.I):
        return None
    i = len(before) - 1
    if not c.spell or i < 0 or not isinstance(before[i], dict) or not set(before[i]) & {"damage", "damage_divided"}:
        fail("damage", t)
    while i > 0 and isinstance(before[i - 1], dict) and "damage" in before[i - 1]:
        i -= 1
    if any("from" in e["damage"] for e in before[i:] if "damage" in e):
        fail("damage", t)
    before.insert(i, {"rules_for": {"rules": [{"cant_prevent_damage": "this"}]}})
    return []


fx.SENTENCES.append(unpreventable)


# ---- Turns, phases and steps ----

PHASES = r"(?:an additional (combat|main|beginning) phase|(" + N + r") additional combat phases)( followed by an additional main phase)?"


@rule(r"(?:after this (main |combat )?phase, there (?:is|are) " + PHASES + r"|there (?:is|are) " + PHASES.replace("(", "(", 1) + r" after this (main |combat )?phase( followed by an additional main phase)?)")
def r_phases(m, c, p):
    kind, many = m[2] or m[5], m[3] or m[6]
    out = [kind.lower()] if kind else ["combat"] * number(many)
    if m[4] or m[7] or m[9]:
        out.append("main")
    phase = m[1] or m[8]
    if phase and phase.lower() == "main ":
        # Elsewhere there is no such phase, and nothing comes after it.
        return [{"if": {"is": {"during": ["precombat_main", "postcombat_main"]}, "then": [{"extra_phases": out}]}}]
    return [{"extra_phases": out}]


@rule(r"(?:" + SUBJECT + r" gets? |there is )(an|that many) additional (upkeep|end) steps? after this (step|phase)")
def r_steps(m, c, p):
    if m[1]:
        who_is(m[1], c)  # Always the player whose turn it is.
    e = {"step": STEPS[m[3].lower()]}
    if m[2] != "an":
        e["count"] = value(m[2], c)
    return [{"extra_steps": {**e, **({"after_phase": True} if m[4] == "phase" else {})}}]


@rule(r"(?:" + SUBJECT + r" )?skips? (?:your|their) next (?:(turn|(" + N + r") turns)|(untap|upkeep|draw|combat) (?:step|phase))")
def r_skip(m, c, p):
    who = who_is(m[1] or "you", c)
    if m[2]:
        return [{"skip_turn": who}] * (number(m[3]) if m[3] else 1)
    return [{"skip_step": {"who": who, "step": STEPS[m[4].lower()]}}]


# ---- Controlling another player ----

@rule(r"you (?:gain )?control (?:of )?(target player|target opponent|that player) during (?:that player's|their) next (turn|combat phase)")
def r_control(m, c, p):
    return [{"control_player": {"who": phrases.player(m[1], c), "during": "next_turn" if m[2].lower() == "turn" else "next_combat"}}]


def then_a_turn(t, c, p, before):
    if not re.fullmatch(r"after that turn, that player takes an extra turn", t, re.I):
        return None
    if not before or "control_player" not in before[-1]:
        fail("extra turn", t)
    before[-1]["control_player"]["extra_turn"] = True
    return []


fx.SENTENCES.append(then_a_turn)

SEARCHERS = {
    "you control your opponents while they're searching their libraries": "controlled_while_searching",
    "while an opponent is searching their library, they exile each card they find. you may play those cards for as long as they remain exiled, "
    "and you may spend mana as though it were mana of any color to cast them": "exiles_what_they_find",
}


def searchers(t):
    rule = SEARCHERS.get(t.lower())
    return rule and rules_for([("each_opponent", [rule], None)])


# ---- Life totals ----

@rule(OWNER + r" life total becomes (.+)")
def r_set_life(m, c, p):
    who = who_is(m[1], c)
    if who in ("each_player", "each_opponent"):
        with own(c, who):
            e = {"to": value(m[2], c)}
    else:
        e = {"to": value(m[2], c)}
    return [{"set_life": {**({} if who == "you" else {"who": who}), **e}}]


@rule(r"(?:you )?exchange life totals with (target player|target opponent|that player)|you and (target player|target opponent|that player) exchange life totals")
def r_exchange_life(m, c, p):
    return [{"exchange_life": ["you", phrases.player(m[1] or m[2], c)]}]


@rule(r"(?:have )?two target players exchange life totals")
def r_two_exchange_life(m, c, p):
    one, two = phrases.player("target player", c), phrases.player("target player", c)
    c.targets[-1]["another"] = True
    return [{"exchange_life": [one, two]}]


@rule(r"exchange (your|target opponent's) life total with ~'s (power|toughness)")
def r_exchange_life_with(m, c, p):
    who = who_is(m[1], c)
    return [{"exchange_life_with": {**({} if who == "you" else {"who": who}), "what": "this", **({"toughness": True} if m[2] == "toughness" else {})}}]


# ---- Emblems ----

@rule(r"(?:" + SUBJECT + r" )?gets? an emblem with (\".+\")")
def r_emblem(m, c, p):
    who = who_is(m[1] or "you", c)
    out = []
    parts = re.findall(r"\"([^\"]+)\"", m[2])
    if re.sub(r"\"[^\"]+\"", "", m[2]).strip(" ,") not in ("", "and"):
        fail("emblem", m[0])
    for t in parts:
        keywords, abilities, extra = p(re.sub(r"\bthis emblem\b", "~", t.replace("'{", '"{').replace("}: ", "}: "), flags=re.I))
        if keywords or extra or not abilities:
            fail("emblem", m[0])
        out += abilities
    e = {"who": who} if who != "you" else {}
    return [{"emblem": {**e, "abilities": out, "text": describe.smooth(" ".join(describe.sentence(describe.ability(a)) for a in out))}}]


# ---- Exile until something leaves, and cards that are kept in exile ----

@rule(r"exile (.+) until ~ leaves the battlefield")
def r_until_leaves(m, c, p):
    if re.search(r"\buntil\b|graveyard|library|hand\b", m[1], re.I):
        fail("exile", m[0])
    s = objects(m[1], c)
    c.moved, c.last = (s if s != "last" else c.moved), "moved"
    if isinstance(s, dict) and "each" in s:
        c.moved, c.it = None, "last"
    return [{"exile_until_leaves": s}]


KEPT = r"(?:exiled with (?:~|it)|~ exiled)"


def kept(t, c):
    """ "cards exiled with ~" as a number. """
    m = re.fullmatch(r"(.*?cards?) (?:exiled with ~|~ exiled)", t)
    if not m or (c.it not in (None, "this") and "~" not in t):
        return None
    return {"count_sel": in_exile(m[1], c)}


def in_exile(what, c):
    f = exact_noun(what, "graveyard", c=c)
    return {"cards_in": {"zone": "exile", "who": "each_player", "filter": all_of(["exiled_with_this", f])}}


phrases.NUMBERS.append(kept)


@static(r"(during your turn, )?you may (?P<how>play|cast) (?P<what>lands and cast spells from among )?(?P<cards>(?:spells from among )?cards)(?P<own> you own)? exiled with ~")
def s_play_kept(m, c, p):
    if m[1]:
        fail("line", m[0])  # `play_from` has no condition.
    f = ["exiled_with_this"]
    if m["how"].lower() == "cast":
        f.append({"not": {"type": "land"}})
    if m["own"]:
        f.append({"owner": "you"})
    return [{"play_from": {"zone": "exile", "what": all_of(f)}}]


KEPT_CARDS = r"(?:all |each )?(?P<what>[a-z ]*?cards?)(?P<own> you own)? exiled with (?:~|(?P<it>it))"


@rule(r"(?P<verb>return|put) " + KEPT_CARDS + r" (?:to|into|onto) (?P<to>(?:its|their) owners?'?s? (?:hands?|graveyards?)|your hand|the battlefield)"
      r"(?P<tapped> tapped)?(?: under (?:(?P<yours>your)|(?:its|their) owners?'?s?) control)?")
def r_return_kept(m, c, p):
    if re.match(r"(?:return|put) (?!all|each)", m[0], re.I) or m["it"] and c.it != "this" or m["what"].startswith("other "):
        fail("exiled cards", m[0])
    s = in_exile(m["what"].lower(), c)
    if m["own"]:
        s["cards_in"]["who"] = "you"
    elif m["to"].lower() == "your hand":
        fail("exiled cards", m[0])
    c.moved, c.it, c.last = None, "last", "moved"
    to = m["to"].lower()
    if "hand" in to:
        return [{"return_to_hand": s}]
    if "graveyard" in to:
        return [{"put_into_graveyard": s}]
    e = {"what": s}
    if m["tapped"]:
        e["tapped"] = True
    if m["yours"]:
        e["yours"] = True
    return [{"put_onto_battlefield": e}]


# ---- Abilities in other zones ----

def elsewhere(conv, t):
    """ "As long as ~ is in your graveyard and you control an Island, creatures you control have flying." """
    m = re.fullmatch(r"as long as ~ is in your graveyard(?: and ([^,]+))?, (.+)", t, re.I)
    if not m:
        return None
    inner = conv.static((f"As long as {m[1]}, " if m[1] else "") + m[2])
    return [{"in": {"zone": "graveyard", "ability": a}} for a in inner]
