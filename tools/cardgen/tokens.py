"""Tokens and granted abilities."""
import re

from phrases import MANA, check_mana, fail
import words
from words import COLORS, KEYWORDS, SUBTYPES, Unsupported, type_filter, word_filter

ORDINARY_TOKENS = {
    "treasure": {"name": "Treasure", "types": ["artifact"], "subtypes": ["Treasure"], "colors": [], "abilities": [
        {"activated": {"cost": ["tap", "sacrifice_this"],
                       "do": {"effects": [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}]}}}]},
    "food": {"name": "Food", "types": ["artifact"], "subtypes": ["Food"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}, "tap", "sacrifice_this"],
                       "do": {"effects": [{"gain_life": {"amount": 3}}]}}}]},
    "clue": {"name": "Clue", "types": ["artifact"], "subtypes": ["Clue"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}, "sacrifice_this"], "do": {"effects": [{"draw": {}}]}}}]},
    "gold": {"name": "Gold", "types": ["artifact"], "subtypes": ["Gold"], "colors": [], "abilities": [
        {"activated": {"cost": ["sacrifice_this"],
                       "do": {"effects": [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}]}}}]},
    "blood": {"name": "Blood", "types": ["artifact"], "subtypes": ["Blood"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{1}"}, "tap", {"discard": {}}, "sacrifice_this"],
                       "do": {"effects": [{"draw": {}}]}}}]},
    "junk": {"name": "Junk", "types": ["artifact"], "subtypes": ["Junk"], "colors": [], "abilities": [
        {"activated": {"cost": ["tap", "sacrifice_this"], "sorcery_speed": True,
                       "do": {"effects": [{"exile": {"top_cards": {}}}, {"may_play": {"what": "last"}}]}}}]},
    "lander": {"name": "Lander", "types": ["artifact"], "subtypes": ["Lander"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}, "tap", "sacrifice_this"], "do": {"effects": [
            {"search": {"what": {"all": [{"type": "land"}, {"supertype": "basic"}]}, "to": "battlefield", "tapped": True}}]}}}]},
    "mutagen": {"name": "Mutagen", "types": ["artifact"], "subtypes": ["Mutagen"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{1}"}, "tap", "sacrifice_this"], "sorcery_speed": True, "do": {
            "effects": [{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}], "targets": [{"what": {"permanent": {"type": "creature"}}}]}}}]},
    "incubator": {"name": "Incubator", "types": ["artifact"], "subtypes": ["Incubator"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}], "do": {"effects": [{"transform": "this"}]}}}], "layout": "transform", "faces": [
            {"name": "Phyrexian", "types": ["artifact", "creature"], "subtypes": ["Phyrexian"], "colors": [], "power": 0, "toughness": 0,
             "token": True}]},
    "powerstone": {"name": "Powerstone", "types": ["artifact"], "subtypes": ["Powerstone"], "colors": [], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"], "rule": {"only": {"any_of": [
            {"spell": {"type": "artifact"}}, {"ability": "any"}, "anything_else"]}}}}]}}}]},
    "map": None,
}


class Tokens:
    """Every token definition that some card needs."""

    def __init__(self):
        self.defs = {}
        self.melded = {}  # what cards can meld into, see merging.py

    def add(self, d):
        d = {k: v for k, v in d.items() if v is not None}
        d["token"] = True
        key = d["name"]
        if key.lower() not in ORDINARY_TOKENS:
            pt = f" {d['power']}/{d['toughness']}" if "power" in d else ""
            col = " " + ("".join(d["colors"]) or "C")
            kw = "".join(" " + (k if isinstance(k, str) else "-".join(map(str, *k.items()))) for k in d.get("keywords", []))
            extra = "" if d["types"] == ["creature"] else " " + " ".join(d["types"])
            subs = "" if d["name"] == " ".join(d.get("subtypes", [])) else " " + " ".join(d.get("subtypes", []))
            sup = "".join(" " + s for s in d.get("supertypes", []))
            key = d["name"] + pt + col + sup + extra + subs + kw
            if d.get("abilities"):
                n = 1
                while f"{key} #{n}" in self.defs and self.defs[f"{key} #{n}"]["abilities"] != d["abilities"]:
                    n += 1
                key = f"{key} #{n}"
        d = {"id": key, **d}
        self.defs[key] = d
        return key


# ---- Tokens ----

def token(t, c, parse_ability):
    """ "1/1 white Soldier creature token with flying" -> token id. """
    t = re.sub(r"\btokens\b", "token", t.strip())
    low = t.lower()
    m = re.fullmatch(r"(treasure|food|clue|gold|blood|map|powerstone|junk|lander|mutagen|incubator) token", low)
    if m:
        d = ORDINARY_TOKENS[m[1]]
        return c.tokens.add(dict(d)) if d else fail("token", t)
    legend = None
    m = re.fullmatch(r"([A-Z][^,]+), a legendary (.+)", t)
    if m:
        legend, t = m[1], m[2]
    m = re.fullmatch(r"(legendary )?(\d+)/(\d+) ((?:(?:white|blue|black|red|green|colorless)(?:, and |, | and )?)+) "
                     r"([A-Z][A-Za-z' -]*?) ((?:enchantment |artifact |land )*)creature token(?: named ([^\"]+?))?(?: with (.+))?", t)
    if not m:
        fail("token", t)
    if legend or m[1]:
        fail("token", t)
    subs = []
    for w in m[5].split():
        if w.lower() not in SUBTYPES:
            fail("token", t)
        subs.append(SUBTYPES[w.lower()])
    d = {"name": m[7] or " ".join(subs), "types": m[6].split() + ["creature"], "subtypes": subs,
         "colors": [COLORS[w] for w in re.findall(r"[a-z]+", m[4]) if w in COLORS],
         "power": int(m[2]), "toughness": int(m[3])}
    if m[8]:
        kws, abilities = granted(m[8], c, parse_ability)
        if kws:
            d["keywords"] = kws
        if abilities:
            d["abilities"] = abilities
    return c.tokens.add(d)


def split_list(t):
    return [x for x in re.split(r", and |, | and ", t) if x]


def granted(t, c, parse_ability):
    """ 'flying, vigilance, and "{T}: Draw a card."' -> keywords, abilities """
    abilities = []

    elsewhere = c is not None and c.elsewhere

    def quoted(m):
        if elsewhere:
            from given import permission
            may = permission(m[1])
            if may:
                abilities.append(may)
                return "@"
        kws, abil, extra = parse_ability(m[1])
        if extra:
            fail("granted ability", t)
        abilities.extend(abil)
        kwq.extend(kws)
        return "@"
    kwq = []
    t = re.sub(r'"([^"]+)"', quoted, t.strip().rstrip("."))
    kws = []
    if elsewhere and re.match(r"[a-z-]+\u2014", t, re.I):
        return [keyword(t.lower(), True)], []  # Its cost has commas.
    for k in split_list(t.lower()):
        if k == "@":
            continue
        try:
            kws.append(keyword(k, elsewhere))
        except Unsupported:
            # "Persist" stands for an ability.
            if not short_for_abilities(k):
                raise
            more, abil, extra = parse_ability(k)
            if extra:
                raise
            kws += more
            abilities += abil
    return kws + kwq, abilities


# They change the rest of a card, which something that is given an ability does not have.
WHOLE_CARD = re.compile(r"backup|awaken|overload|cleave|kicker|multikicker")


def short_for_abilities(k):
    from keywords import EXPANDED
    return not WHOLE_CARD.match(k) and any(rx.fullmatch(k) for rx, _ in EXPANDED)


def keyword(k, elsewhere=False):
    """`elsewhere` if it is for a card in the hand or graveyard or for a spell."""
    import keywords
    if k in KEYWORDS:
        return KEYWORDS[k]
    named = keywords.named(k)
    if named is not None:
        if not elsewhere and not keywords.only_abilities(named):
            fail("keyword that is given", k)
        return named
    m = re.fullmatch(r"protection from (white|blue|black|red|green)", k) or re.fullmatch(
        r"from (white|blue|black|red|green)", k)
    if m:
        return {"protection": {"color": COLORS[m[1]]}}
    m = re.fullmatch(r"protection from (creatures|artifacts|enchantments|multicolored|monocolored|colorless|everything|[a-z]+)", k)
    if m:
        f = "any" if m[1] == "everything" else word_filter(m[1]) or type_filter(m[1])
        if f:
            return {"protection": f}
    if k == "protection from the chosen color":
        return {"protection": words.chosen("color")}
    m = re.fullmatch(r"(ward|equip|cycling) (" + MANA + ")", k)
    if m:
        return {m[1]: check_mana(m[2].upper())}
    m = re.fullmatch(r"(foretell|plot)" + keywords.COST, k)
    if m and elsewhere:
        return {m[1]: keywords.cost_of(m, 2)}
    if k in ("landwalk of the chosen type", "landwalk of the chosen land type"):
        return {"landwalk": words.chosen("land_type")}
    if k == "vanishing":
        return {"vanishing": 0}
    m = re.fullmatch(r"toxic (\d+)", k)
    if m:
        return {"toxic": int(m[1])}
    fail("keyword", k)
