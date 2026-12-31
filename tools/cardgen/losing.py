"""Abilities and types that something loses or cannot have: "loses flying",
"loses all abilities", "can't have or gain hexproof"."""
import re

import protect
from words import BY_NAME, KEYWORDS, Unsupported

# The words after "loses", up to the next thing that is said about it.
LOSES = re.compile(r"(?:,? ?\band )?loses? (.+?)(?=(?:,? and|,) (?:has|have|gains?|gets?|becomes?|can't|is|are|doesn't|don't)\b|[.]?$)", re.I)
CANT_HAVE = re.compile(r"can't (?:have or gain|have|gain) (.+)", re.I)


def items(t):
    return [x for x in re.split(r",? and (?:all )?|,? or |, ", t.lower().strip()) if x]


def name_of(k):
    if k in KEYWORDS:
        return KEYWORDS[k]
    if k in BY_NAME or k in ("protection", "ward"):
        return BY_NAME.get(k, k)
    raise Unsupported("loses: " + k)


def lost(t):
    """What goes away: "hexproof and indestructible", "all other abilities"."""
    t = t.lower().strip()
    if " or " in t:
        raise Unsupported("loses: " + t)
    out = []
    for x in items(re.sub(r"^all ", "", t) if re.match(r"all .+ (?:and|,) ", t) else t):
        x = re.sub(r"^all (?=land types|creature types|\"bands with other\" |abilities|other abilities)", "", x)
        if x in ("abilities", "other abilities"):
            out.append("lose_all_abilities")
        elif x == "creature types":
            out.append({"set_creature_types": []})
        elif x == "land types":
            out.append({"set_land_types": []})
        elif x == '"bands with other" abilities':
            out.append({"lose_named": "bands_with_other"})
        elif protect.FROM.fullmatch(x):
            out += [{"remove_keyword": k} for k in protect.read(x)]
        elif x in KEYWORDS:
            out.append({"remove_keyword": KEYWORDS[x]})
        else:
            out.append({"lose_named": name_of(x)})
    return out


def cant_have(t):
    return [{"cant_have": name_of(x)} for x in items(t)]
