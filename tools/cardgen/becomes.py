""" "Becomes a 3/3 blue Frog creature with flying": what a permanent is from now on."""
import re

from phrases import N, fail, value
from tokens import granted
import words
from words import COLORS, SUBTYPES, SUPER, TYPES

COLOR = r"(?:white|blue|black|red|green)"
BASIC = {"plains": "Plains", "island": "Island", "swamp": "Swamp", "mountain": "Mountain", "forest": "Forest"}


def lands(t):
    """ "a Swamp", "Mountains", "the basic land types" -> land types, or None. """
    words = re.split(r", and |, | and ", re.sub(r"^an? ", "", t.strip().lower()))
    out = [BASIC.get(w) or BASIC.get(w[:-1]) for w in words]
    return out if all(out) else None


def described(t, c, parse, keeps=False):
    """Modifications for what stands after "is" or "becomes". `keeps` says that
    it stays what it was as well."""
    whole, t = t, re.sub(r"^(?:an?|the) ", "", t.strip())
    m = re.fullmatch(r"(.+?) in addition to (?:its|their) other (colors and types|types and colors|types|creature types|land types|colors)", t)
    more_colors = False
    if m:
        t, keeps, more_colors = m[1], True, "color" in m[2]
        t = re.sub(r"^(?:an?|the) ", "", t)
    m = re.fullmatch(r"(.+?)(?: that's|\. It's) still an? (land|planeswalker|enchantment|artifact)", t)
    if m:
        t, keeps = m[1], True
    if lands(t):
        return [{"add_subtype": x} for x in lands(t)] if keeps else [{"set_land_types": lands(t)}]
    if t == "every land type":
        every = sorted(words.KINDS["land"])
        return [{"add_subtype": x} for x in every] if keeps else [{"set_land_types": every}]
    if t in ("every basic land type", "all basic land types"):
        return [{"add_subtype": x} for x in BASIC.values()] if keeps else [{"set_land_types": list(BASIC.values())}]
    if t in ("every creature type", "all creature types"):
        return ["every_creature_type"]
    if t == "all colors":
        return [{"set_colors": list("WUBRG")}]
    if t == "colorless":
        return [{"set_colors": []}]
    out, pt, gifts = [], None, None
    m = re.search(r" with base power and toughness (\S+)/(\S+)(?=$|,| and | with )", t)
    if m:
        pt, t = (m[1], m[2]), t[:m.start()] + t[m.end():]
    m = re.search(r" named ([A-Z][^\"]*?)(?=$| with )", t)
    if m:
        fail("becomes", whole)
    m = re.match(r"(\d+|X)/(\d+|X) ", t)
    if m:
        pt, t = (m[1], m[2]), t[m.end():]
    m = re.fullmatch(r"(.+?)(?: with|,? and has|,? and gains) (.+)", t)
    if m:
        t, gifts = m[1], m[2]
    colors, subs, types, supers = [], [], [], []
    for w in re.sub(r",? and |, ", " ", t).split():
        low = w.lower()
        if low in COLORS:
            colors.append(COLORS[low])
        elif low == "colorless":
            colors.append(None)
        elif low in TYPES or low.rstrip("s") in TYPES and w[0].islower():
            types.append(low if low in TYPES else low[:-1])
        elif low in SUPER:
            supers.append(low)
        elif low in SUBTYPES and w[0].isupper():
            subs.append(SUBTYPES[low])
        elif low in ("permanent", "permanents"):
            pass
        else:
            fail("becomes", whole)
    # "An artifact creature" stays what it was (rule 205.1b).
    keeps_types = keeps or types == ["artifact", "creature"]
    if types and keeps_types:
        out += [{"add_type": x} for x in types]
    elif types:
        out.append({"set_types": types})
    out += [{"add_supertype": x} for x in supers]
    if any(x in BASIC.values() for x in subs):
        fail("becomes", whole)
    if subs:
        if keeps:
            out += [{"add_subtype": x} for x in subs]
        elif "creature" in types or not types:
            out.append({"set_creature_types": subs})
        else:
            fail("becomes", whole)
    if colors:
        if more_colors:
            out += [{"add_color": x} for x in colors if x]
        else:
            out.append({"set_colors": [x for x in colors if x]})
    if gifts:
        q = re.fullmatch(r"(.+?), where X is (.+)", gifts)
        if q:
            fail("becomes", whole)
        kws, abilities = granted(gifts, c, parse)
        out += [{"add_keyword": k} for k in kws] + [{"add_ability": a} for a in abilities]
    if pt:
        out.append({"set_pt": [value(x, c) for x in pt]})
    if not out:
        fail("becomes", whole)
    return out


def still(gives):
    """ "It's still a land": adds to all its types instead of replacing them
    (rule 205.1b). """
    adds = {"set_types": "add_type", "set_creature_types": "add_subtype"}
    out = []
    for g in gives:
        k = next(iter(g)) if isinstance(g, dict) else None
        out += [{adds[k]: x} for x in g[k]] if k in adds else [g]
    return out
