"""Protection and hexproof from something: "protection from black and from
red", "hexproof from each color", "protection from creatures of the chosen
type". And its relative "bands with other legendary creatures"."""
import re

import words
from words import COLORS, KEYWORDS, Unsupported, exact_noun, type_filter, word_filter

FROM = re.compile(r"(protection|hexproof) from (.+)")
FIELD = {"protection": "protection", "hexproof": "hexproof_from"}


def read(t, c=None):
    """The keywords that "protection from black and from red" stands for, or
    None if it is something else."""
    t = t.strip().strip('".')
    m = re.fullmatch(r"bands with other (.+)", t, re.I)
    if m:
        return [{"bands_with_other": others(m[1])}]
    m = FROM.fullmatch(t.lower())
    if not m:
        return None
    parts = re.split(r",? and from |, from |, and |, ", m[2])
    if " from " not in m[2] and len(parts) > 1 and any(p in KEYWORDS for p in parts):
        raise Unsupported("protection: " + t)
    return [{FIELD[m[1]]: quality(p, c)} for p in parts]


def others(t):
    """ "Legendary creatures", "creatures named Wolves of the Hunt" """
    m = re.fullmatch(r"creatures named (.+)", t, re.I)
    if m:
        name = re.sub(r"\w+", lambda w: w[0] if w[0] in ("of", "the") else w[0].capitalize(), m[1])
        return {"all": [{"type": "creature"}, {"named": name}]}
    return exact_noun(t.lower())


def quality(t, c=None):
    if t in ("each color", "any color"):
        return {"not": "colorless"}
    if t == "everything":
        return "any"
    if t in COLORS or t in ("colorless", "multicolored", "monocolored"):
        return word_filter(t)
    if t in ("each of your opponents", "your opponents"):
        return {"controller": "opponent"}
    m = re.fullmatch(r"the chosen (color|player|card type|card name)", t)
    if m:
        return words.chosen({"card type": "card_type", "card name": "name"}.get(m[1], m[1]))
    if t == "each color that's not in your commander's color identity":
        return "outside_identity"
    if t in ("each of its colors", "its colors"):
        return {"shares": {"what": "color", "with": "this"}}
    m = re.fullmatch(r"each of (that \w+'s|the exiled card's) colors|the colors of (.+)|each color among (.+)", t)
    if m and c is not None:
        return {"shares": {"what": "color", "with": of_whom(m, c)}}
    if t == "that player" and c is not None and c.they and not c.group:
        return {"controlled_by": c.they}
    if t == "that color" and "color" in words.TOPICS:
        return words.chosen("color")
    m = re.fullmatch(r"(instant|sorcery) spells", t)
    if m:
        return {"type": m[1]}
    m = re.fullmatch(r"(odd|even) mana values", t)
    if m:
        return {"odd": "mana_value"} if m[1] == "odd" else {"not": {"odd": "mana_value"}}
    if t == "each mana value of the chosen quality":
        return words.odd_or_even("mana value")
    m = re.fullmatch(r"mana value (\d+) or (greater|less)", t)
    if m:
        return {"mana_value_at_least" if m[2] == "greater" else "mana_value_at_most": int(m[1])}
    if t == "spells that are one or more colors":
        return {"all": [{"in_zone": "stack"}, {"not": "colorless"}]}
    if re.fullmatch(r"[a-z]+", t):
        f = word_filter(t) or type_filter(t)
        if f:
            return f
    if re.fullmatch(r"[a-z]+ permanents", t):
        return {"all": ["on_battlefield", exact_noun(t)]}
    if re.search(r"\b(?:it|its|that|they|their|card|cards|spells?)\b", t):
        raise Unsupported("protection: " + t)
    return exact_noun(t, c=c)


def of_whom(m, c):
    import effects as fx
    if m[1]:
        if "exiled" not in m[1] and c.it == "that" and c.beyond:
            return c.beyond
        return "exiled_card" if "exiled" in m[1] else fx.objects(m[1][:-2], c)
    return fx.objects(re.sub(r"^(?=permanents|creatures|artifacts|lands)", "each ", m[2] or m[3]), c)
