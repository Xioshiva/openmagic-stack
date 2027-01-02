"""When and by whom something may be used: "Cast this spell only during combat",
"Any player may activate this ability but only during their turn"."""
import re

from conditions import at_least, condition, none
from phrases import happened
from words import Unsupported

STEPS = ["upkeep", "draw", "precombat_main", "begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage",
         "combat_damage", "end_combat", "postcombat_main", "end", "cleanup"]
COMBAT = STEPS[3:9]
# The first step after a moment, and the moment in combat (rule 506.8).
MOMENTS = {"combat": "begin_combat", "attackers are declared": "declare_attackers", "blockers are declared": "declare_blockers",
           "the combat damage step": "first_strike_damage", "the end of combat step": "end_combat"}
STEP = {"upkeep": ["upkeep"], "upkeep step": ["upkeep"], "draw step": ["draw"], "end step": ["end"], "main phase": ["precombat_main", "postcombat_main"],
        "declare attackers step": ["declare_attackers"], "declare blockers step": ["declare_blockers"], "end of combat step": ["end_combat"]}
OTHERS = {"not": "your_turn"}


def begun(step):
    # Without attackers a combat goes from their step to its end (rule 506.8e).
    steps = {"first_strike_damage": [step, "combat_damage", "end_combat"], "declare_blockers": [step, "end_combat"]}.get(step, [step])
    any_of = [{"step_begins": {"step": s, "whose": "any"}} for s in steps]
    all_of = [at_least(happened(s), 1) for s in any_of]
    return all_of[0] if len(all_of) == 1 else {"any_of": all_of}


def before(moment):
    """Before the first time that it comes this turn (rule 506.8d)."""
    step = MOMENTS[moment]
    return [{"during": STEPS[:STEPS.index(step)]}, none(begun(step))]


def in_combat(moment, after):
    at = STEPS.index(MOMENTS[moment])
    return [{"during": [s for s in COMBAT if (STEPS.index(s) >= at) == after]}]


def whose(word):
    return {"your": ["your_turn"], "their": ["your_turn"], "an opponent's": [OTHERS], None: [], "the": [], "any": []}[word]


MOMENT = "(" + "|".join(MOMENTS) + ")"


def uncast(t):
    """Any other spell is "another" one while the card itself is not cast yet."""
    return re.sub(r"\byou've cast another ", "you've cast a ", t)


def window(t, c):
    """The conditions in "during combat before blockers are declared"."""
    if t.startswith("if "):
        return [condition(uncast(t[3:]), c)]
    t = t.lower()
    if t == "before combat or during combat before blockers are declared":
        return [{"any_of": [{"all": before("combat")}, *in_combat("blockers are declared", False)]}]
    m = re.fullmatch(r"during combat(?: on (your|an opponent's) turn)?(?: (before|after) " + MOMENT + ")?", t)
    if m:
        return whose(m[1]) + (in_combat(m[3], m[2] == "after") if m[2] else [{"during": COMBAT}])
    m = re.fullmatch(r"during (your|an opponent's|their) turn(?:,? before " + MOMENT + r"|,? (after|before) (?:their|the) (upkeep step|end step))?", t)
    if m:
        out = whose(m[1])
        if m[2]:
            out += before(m[2])
        elif m[3]:
            at = STEPS.index(STEP[m[4]][0])
            out.append({"during": STEPS[at + 1:] if m[3] == "after" else STEPS[:at]})
        return out
    m = re.fullmatch(r"during (your|an opponent's|their|the|any) (" + "|".join(STEP) + r")(?: on (your|an opponent's) turn)?", t)
    if m:
        return whose(m[1]) + whose(m[3]) + [{"during": STEP[m[2]]}]
    m = re.fullmatch(r"before " + MOMENT, t)
    if m:
        return before(m[1])
    if t == "not during combat":
        return [{"not": {"during": COMBAT}}]
    if t == "after combat":
        return [{"during": STEPS[9:]}, begun("end_combat")]
    raise Unsupported("activation limit: " + t)


def windows(t, c):
    """All of "during the declare attackers step and only if ...", as conditions."""
    out = []
    for part in re.split(r",? and only |, and | and (?=during|if)", t):
        out += window(part.strip(), c)
    return out


BY = {"any player": "each_player", "your opponents": "each_opponent", "~'s owner": {"owner_of": "this"},
      "the controller of the enchanted creature": {"controller_of": "host"}}


def users(m):
    """ "Any player may activate this ability" and "Only your opponents may ..."."""
    word = (m["who"] or m["any"]).lower()
    if word not in BY:
        raise Unsupported("activation limit: " + word)
    return BY[word]


USERS = re.compile(r"(?:^|\.? )(?:(?P<any>any player)|only (?P<who>[^.]+?)) may activate this ability(?:,? (?:but|and) only (?P<rest>[^.]+))?\.$", re.I)
