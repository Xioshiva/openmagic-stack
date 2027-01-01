"""Tokens and granted abilities."""
import re

import protect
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
    "shard": {"name": "Shard", "types": ["enchantment"], "subtypes": ["Shard"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}, "sacrifice_this"], "do": {"effects": [{"scry": 1}, {"draw": {}}]}}}]},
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
    "map": {"name": "Map", "types": ["artifact"], "subtypes": ["Map"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{1}"}, "tap", "sacrifice_this"], "sorcery_speed": True, "do": {
            "effects": [{"action": {"explore": {"target": 0}}}],
            "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, {"controller": "you"}]}}}]}}}]},
    "vibranium": {"name": "Vibranium", "types": ["artifact"], "colors": [], "keywords": ["indestructible"], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"], "rule": {"only": {"any_of": [
            {"spell": {"type": "artifact"}}, {"ability": "any"}, "anything_else"]}}}}]}}}]},
    "heartwood": {"name": "Heartwood", "types": ["artifact"], "colors": ["R", "G"], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{R}", "{G}"]}}]}}}]},
    # The card has the same name.
    "mutavault": {"id": "Mutavault token", "name": "Mutavault", "types": ["land"], "colors": [], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}},
        {"activated": {"cost": [{"mana": "{1}"}], "do": {"effects": [
            {"modify": {"what": "this", "gives": [{"add_type": "creature"}, "every_creature_type", {"set_pt": [2, 2]}]}}]}}}]},
    "walker": {"name": "Walker", "types": ["creature"], "subtypes": ["Zombie"], "colors": ["B"], "power": 2, "toughness": 2},
}


def role(name, *abilities):
    """A Role token (rule 111.10)."""
    return {"id": name + " Role", "name": name, "types": ["enchantment"], "subtypes": ["Aura", "Role"], "colors": [],
            "enchant": {"type": "creature"}, "abilities": list(abilities)}


def wearer(*gives):
    return {"static": {"affects": "host", "gives": list(gives)}}


def on_attack(**do):
    return {"add_ability": {"triggered": {"when": {"attacks": "this"}, "do": do}}}


ORDINARY_TOKENS |= {r["id"].lower(): r for r in (
    role("Cursed", wearer({"set_pt": [1, 1]})),
    role("Monster", wearer({"add_pt": [1, 1]}, {"add_keyword": "trample"})),
    role("Royal", wearer({"add_pt": [1, 1]}, {"add_keyword": {"ward": "{1}"}})),
    role("Sorcerer", wearer({"add_pt": [1, 1]}, on_attack(effects=[{"scry": 1}]))),
    role("Virtuous", wearer({"add_pt": [{"count": {"all": [{"type": "enchantment"}, {"controller": "you"}]}}] * 2})),
    role("Wicked", wearer({"add_pt": [1, 1]}), {"triggered": {"when": {"dies": "this"}, "do": {"effects": [
        {"lose_life": {"who": "each_opponent", "amount": 1}}]}}}),
    role("Young Hero", wearer(on_attack(effects=[{"if": {"is": {"not": {"at_least": [{"toughness_of": "this"}, 4]}}, "then": [
        {"put_counters": {"on": "this", "kind": "+1/+1"}}]}}]))))}


class Tokens:
    """Every token definition that some card needs."""

    def __init__(self):
        self.defs = {}
        self.melded = {}  # what cards can meld into, see merging.py

    def add(self, d):
        d = {k: v for k, v in d.items() if v is not None}
        d["token"] = True
        key = d.pop("id", None) or d["name"]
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
    from making import make
    e = make(t, c, parse_ability)
    return e["token"] if len(e) == 1 else fail("token", t)


def split_list(t):
    return [x for x in re.split(r", and |, | and ", t) if x]


def with_from(parts):
    """ "Protection from black", "from red" belong together. """
    out = []
    for k in parts:
        if k.startswith("from ") and out and " from " in out[-1]:
            out[-1] += " and " + k
        else:
            out.append(k)
    return out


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
        # What it gives has quotes of its own.
        kws, abil, extra = parse_ability(re.sub(r"(?<= )'(?=[A-Z{~])(.+?)'(?=[ ,.]|$)", r'"\1"', m[1]))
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
    for k in with_from(split_list(t.lower())):
        if k == "@":
            continue
        try:
            kws += protect.read(k, c) or [keyword(k, elsewhere)]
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


def keyword(k, elsewhere=False, c=None):
    """`elsewhere` if it is for a card in the hand or graveyard or for a spell."""
    import keywords
    if k in KEYWORDS:
        return KEYWORDS[k]
    named = keywords.named(k)
    if named is not None:
        if not elsewhere and not keywords.only_abilities(named):
            fail("keyword that is given", k)
        return named
    from_ = protect.read(k, c)
    if from_ and len(from_) == 1:
        return from_[0]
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
