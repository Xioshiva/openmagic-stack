#!/usr/bin/env python3
"""Turns a file of card data into engine definitions. See README.md.

A card is written only if every sentence was understood completely.
"""
import argparse
import collections
import json
import pathlib
import re
import sys

import effects as fx
import words
from words import (COLORS, KEYWORDS, SUBTYPES, SUPER, TYPES, Unsupported, all_of, any_of, exact_noun, learn_subtypes,
                   noun_phrase, number)

MANA = fx.MANA
ABILITY_WORD = re.compile(r"^(?:[A-Z][A-Za-z'!,-]*(?: [a-zA-Z'!-]+){0,4}) \u2014 (?=[A-Z~{])")
NAMED = ("artifact|aura|battle|card|class|creature|enchantment|equipment|land|permanent|planeswalker|room|saga|siege|spacecraft|"
         "spell|token|vehicle")


def clean(card):
    """Card text with "~" for the card itself and without reminder text."""
    t = card["oracle_text"]
    t = re.sub(r" ?\([^()]*\)", "", t)
    names = [card["name"]]
    if "Legendary" in card["type_line"]:
        short = re.split(r", | the | of | from ", card["name"])[0]
        names.append(short)
        if " " in short and "Creature" in card["type_line"]:
            names.append(short.split()[0])
    for n in names:
        if len(n) > 2 and n.lower() not in ("the",) and n.lower() not in SUBTYPES:
            t = re.sub(r"(?<![\w-])" + re.escape(n) + r"(?![\w-])", "~", t)
        elif n == card["name"]:
            t = re.sub(r"(?<![\w-])" + re.escape(n) + r"(?![\w-])(?= (?:enters|deals|dies|gets|attacks))", "~", t)
    t = re.sub(r"\bthis (?:%s)\b" % NAMED, "~", t, flags=re.I)
    t = t.replace("\u2212", "-").replace("\u2019", "'")
    return [x.strip() for x in t.split("\n") if x.strip()]


def mana_cost(s):
    return fx.check_mana(s)


class Converter:
    def __init__(self):
        self.tokens = fx.Tokens()
        self.printed = None  # power and toughness of the card, if they have a star

    # ---- One line of a permanent, or a quoted ability ----

    def quoted(self, text):
        """For granted abilities: (keywords, abilities, other fields)."""
        text = re.sub(r"\bthis (?:%s)\b" % NAMED, "~", text, flags=re.I)
        d = {"keywords": [], "abilities": []}
        self.line(text, d, "creature")
        extra = {k: v for k, v in d.items() if k not in ("keywords", "abilities")}
        return d["keywords"], d["abilities"], extra

    def ctx(self, **kw):
        return fx.Ctx(self.tokens, **kw)

    def do(self, text, c):
        """An effect text as the engine's body."""
        m = re.fullmatch(r"(.*?)choose (one|two|three|one or both|one or more|any number|up to one|up to two) ?(?:\u2014)?((?:\n\u2022 .+)+)", text, re.I | re.S)
        if m:
            if m[1] or m[2].lower() not in ("one", "two", "three"):
                raise Unsupported("modes: choose " + m[2])
            lines = [x[2:].strip() for x in m[3].strip().split("\n")]
            lines = [re.sub(r"^[A-Z][\w' ]+ \u2014 ", "", x) for x in lines]
            new = lambda: self.ctx(it=c.it, they=c.they, spell=c.spell, amount=c.amount, instants=c.instants,
                                   about_spell=c.about_spell)
            out = {"modes": fx.modes(lines, new, self.quoted)}
            if number(m[2]) != 1:
                out["choose"] = number(m[2])
            return out
        if "\n" in text:
            raise Unsupported("modes: " + text.split("\n")[0])
        e = fx.body(text, c, self.quoted)
        out = {"effects": e}
        if c.targets:
            out["targets"] = c.targets
        return out

    def keyword_line(self, t, d):
        """ "Flying, vigilance". Returns False if this is not a list of keywords."""
        t = t.rstrip(".")
        low = t.lower()
        parts = re.split(r"[,;] ", t)
        if all(self.simple_keyword(x) for x in parts):
            for x in parts:
                k = self.simple_keyword(x)
                d["keywords"] += k if isinstance(k, list) else [k]
            return True
        m = re.fullmatch(r"kicker (" + MANA + ")", low)
        if m:
            d["kicker"] = mana_cost(m[1].upper())
            return True
        m = re.fullmatch(r"flashback (" + MANA + ")", low)
        if m:
            d["flashback"] = mana_cost(m[1].upper())
            return True
        if low == "devoid":
            d["colors"] = []
            return True
        m = re.fullmatch(r"enchant (.+)", low)
        if m:
            if re.search(r"player|opponent$|graveyard|without|card", m[1]):
                raise Unsupported("enchant: " + t)
            d["enchant"] = exact_noun(m[1])
            return True
        for rx, f in EXPANDED:
            m = rx.fullmatch(low)
            if m:
                f(self, m, d)
                return True
        return False

    def simple_keyword(self, x):
        x = x.strip().lower()
        if x in KEYWORDS:
            return KEYWORDS[x]
        m = re.fullmatch(r"protection from (\w+) and from (\w+)", x)
        if m:
            return [fx.keyword("protection from " + m[1]), fx.keyword("protection from " + m[2])]
        try:
            return fx.keyword(x)
        except Unsupported as e:
            if "mana symbol" in str(e):
                raise
            return None

    def line(self, t, d, kind):
        ab = d["abilities"]
        if self.keyword_line(t, d):
            return
        t = ABILITY_WORD.sub("", t)
        if self.special(t, d, kind):
            return
        # Triggered abilities.
        if re.match(r"(when|whenever|at) ", t, re.I) and not t.startswith("At any time"):
            ab += self.triggered(t)
            return
        # Activated abilities.
        m = re.match(r"((?:[^\":]|\{[^}]+\})+): (.+)", t, re.S)
        if m and (re.match(r"\{|[+-]?[\dX]+$|sacrifice|discard|pay|remove|exile|tap|return|put|reveal", m[1], re.I)):
            ab.append(self.activated(m[1], m[2]))
            return
        ab += self.static(t)

    def special(self, t, d, kind):
        ab = d["abilities"]
        low = t.lower().rstrip(".")
        if re.fullmatch(r"~ enters tapped", low):
            ab.append({"enters_with": {"tapped": True}})
            return True
        m = re.fullmatch(r"~ enters tapped (unless|if) (.+)", low)
        if m:
            c = fx.condition(m[2].replace("you control a ", "you control a "), self.ctx())
            if m[2].startswith("you control"):
                c = json.loads(json.dumps(c))
            ab.append({"enters_with": {"tapped": True, "if": {"not": c} if m[1] == "unless" else c}})
            return True
        m = re.fullmatch(r"~ enters (tapped )?with (an? |x |twice x |\w+ |a number of )(\S+) counters? on it(?: (for each|equal to) (.+))?", low)
        if m:
            c = self.ctx()
            if m[3] in fx.RULE_COUNTERS or m[3] in ("additional",):
                raise Unsupported(m[3] + " counter: " + t)
            if m[4] == "equal to":
                v = fx.value(m[5], c)
            else:
                v = fx.value(m[2].strip(), c)
                if m[4]:
                    v = fx.times(fx.count(m[5], c), v)
            if "count" in str(v) and "type" in str(v):
                v = v
            e = {"counters": [[m[3], v]]}
            if m[1]:
                e["tapped"] = True
            ab.append({"enters_with": e})
            return True
        m = re.fullmatch(r"if ~ was kicked, it enters with (\w+) (\S+) counters? on it", low)
        if m and number(m[1]) and m[2] not in fx.RULE_COUNTERS:
            ab.append({"enters_with": {"counters": [[m[2], number(m[1])]], "if": "kicked"}})
            return True
        m = re.fullmatch(r"as an additional cost to cast ~, (.+)", low)
        if m:
            d.setdefault("additional_costs", []).extend(self.costs(m[1]))
            return True
        m = re.fullmatch(r"you may have ~ enter as a copy of (?:any|an?) (.+?) on the battlefield", low)
        if m:
            ab.append({"enters_as_copy": exact_noun(m[1])})
            return True
        return False

    # ---- Costs ----

    def costs(self, t):
        out = []
        t = re.sub(r",? and ", ", ", t.strip())
        for part in t.split(", "):
            p = part.strip()
            low = p.lower()
            m = re.fullmatch(r"(?:pay )?(" + MANA + ")", p, re.I)
            if low == "{t}":
                out.append("tap")
            elif re.fullmatch(MANA, p):
                out.append({"mana": mana_cost(p)})
            elif low == "sacrifice ~":
                out.append("sacrifice_this")
            elif low == "discard ~":
                out.append("discard_this")
            elif low == "exile ~":
                out.append("exile_this")
            elif re.fullmatch(r"sacrifice (an?|another|two|three|four|five) .+", low):
                m = re.fullmatch(r"sacrifice (an?|another|two|three|four|five) (.+)", low)
                e = {"what": exact_noun(("another " if m[1] == "another" else "") + m[2])}
                if m[1] in ("two", "three", "four", "five"):
                    e["count"] = number(m[1])
                out.append({"sacrifice": e})
            elif re.fullmatch(r"discard (a|two|three) cards?", low):
                n = number(low.split()[1])
                out.append({"discard": {"count": n} if n > 1 else {}})
            elif re.fullmatch(r"pay (\d+) life", low):
                out.append({"pay_life": int(low.split()[1])})
            elif re.fullmatch(r"remove (an?|\w+) (\S+) counters? from ~", low):
                m = re.fullmatch(r"remove (an?|\w+) (\S+) counters? from ~", low)
                if number(m[1]) is None:
                    raise Unsupported("cost: " + p)
                out.append({"remove_counters": {"kind": m[2], "count": number(m[1])}})
            elif re.fullmatch(r"[+-]?\d+", low):
                out.append({"loyalty": int(low)})
            else:
                raise Unsupported("cost: " + p)
        return out

    def activated(self, cost, text):
        a = {}
        m = re.fullmatch(r"(.+?) from your (graveyard|hand)", cost, re.I)
        frm = None
        if re.search(r"exile ~ from your graveyard", cost, re.I):
            frm, cost = "graveyard", re.sub(r"(exile ~) from your graveyard", r"\1", cost, flags=re.I)
        elif re.search(r"discard ~", cost, re.I):
            frm = "hand"
        a["cost"] = self.costs(cost)
        while True:
            m = re.search(r"\.? (?:activate only as a sorcery|activate only once each turn|"
                          r"activate only as a sorcery and only once each turn)\.$", text, re.I)
            if not m:
                break
            w = m[0].lower()
            if "sorcery" in w:
                a["sorcery_speed"] = True
            if "once" in w:
                a["once_per_turn"] = True
            text = text[:m.start()].rstrip(".") + "."
        if re.search(r"activate (?:only|this)", text, re.I):
            raise Unsupported("activation limit: " + text[text.lower().index("activate"):])
        if re.search(r"return ~ from your graveyard", text, re.I) and frm is None:
            frm = "graveyard"
        if frm:
            a["from"] = frm
        c = self.ctx(it="this", spell=False)
        if any(isinstance(x, dict) and "sacrifice" in x for x in a["cost"]):
            c.last, c.paid = "sacrificed", True
        a["do"] = self.do(text, c)
        if c.has_x and "X" not in cost:
            raise Unsupported("X without a cost: " + text)
        return {"activated": a}

    # ---- Triggers ----

    def triggered(self, t):
        m = re.match(r"(when|whenever|at) (.+)", t, re.I | re.S)
        rest = m[2]
        if re.search(r"this ability triggers only", rest, re.I):
            raise Unsupported("trigger limit: " + t)
        if re.search(r"~ from your graveyard", rest, re.I):
            raise Unsupported("trigger that works in the graveyard: " + t)
        # The event ends at some comma; take the shortest that is understood.
        why = None
        for q in re.finditer(r", ", rest):
            event, text = rest[:q.start()], rest[q.end():]
            try:
                events = self.events(m[1].lower(), event)
            except Unsupported as e:
                why = why or e
                continue
            out = []
            for when, about in events:
                c = self.ctx(**about)
                a = {"when": when}
                body = text
                i = re.match(r"if (.+?), (.+)", text, re.I | re.S)
                if i:
                    parts = text[3:].split(", ")
                    err = None
                    for n in range(1, len(parts)):
                        try:
                            a["if"] = fx.condition(", ".join(parts[:n]), c)
                            body = ", ".join(parts[n:])
                            break
                        except Unsupported as e:
                            err = err or e
                    if "if" not in a:
                        raise err
                a["do"] = self.do(body, c)
                if c.has_x:
                    raise Unsupported("X in a trigger: " + t)
                out.append({"triggered": a})
            return out
        raise why or Unsupported("trigger: " + t)

    def events(self, word, e):
        """[(trigger, what "it" and "that player" mean)]"""
        low = e.lower()
        this = {"it": "this"}
        if word == "at":
            low = low.replace("the beginning of combat on your turn", "the beginning of your combat on your turn")
            low = low.replace("your second main phase", "your postcombat main phase")
            if low == "end of combat":
                return [({"step_begins": {"step": "end_combat", "whose": "any"}}, {"it": "this"})]
            m = re.fullmatch(r"the beginning of (your|each player's|each opponent's|the|each|enchanted player's) "
                             r"(upkeep|draw step|end step|combat on your turn|combat|first main phase|precombat main phase|postcombat main phase)", low)
            if not m:
                raise Unsupported("trigger: at " + e)
            step = {"upkeep": "upkeep", "draw step": "draw", "end step": "end", "combat": "begin_combat",
                    "combat on your turn": "begin_combat", "first main phase": "precombat_main",
                    "precombat main phase": "precombat_main", "postcombat main phase": "postcombat_main"}[m[2]]
            whose = {"your": "you", "each player's": "any", "each opponent's": "opponent", "each": "any", "the": "any"}.get(m[1])
            if m[2] == "combat on your turn":
                whose = "you"
            if whose is None:
                raise Unsupported("trigger: at " + e)
            w = {"step": step}
            if whose != "you":
                w["whose"] = whose
            return [({"step_begins": w}, {"it": "this", "they": "that_player"})]
        # "~ or another creature you control dies"
        low = low.replace("~ enters or is put into a graveyard from the battlefield", "~ enters or dies")
        low = re.sub(r"^~ enter$", "~ enters", re.sub(r"^~ attack$", "~ attacks", re.sub(r"^~ die$", "~ dies", low)))
        m = re.fullmatch(r"(.+?) (enters or attacks|enters or dies|attacks or blocks|attacks or dies|blocks or becomes blocked|"
                         r"enters or leaves the battlefield|enters|dies|attacks|blocks|"
                         r"leaves the battlefield|becomes blocked|is dealt damage|"
                         r"is put into a graveyard from the battlefield|"
                         r"deals (combat )?damage(?: to (a player|an opponent|a creature|a player or planeswalker))?)", low)
        if m:
            who, verb = m[1], m[2]
            f = self.subject(who)
            single = f in ("this", "host")
            it = f if single else "that"
            out = []
            for v in verb.split(" or ") if "damage" not in verb else [verb]:
                if v.startswith("deals"):
                    to = {None: "anything", "a player": "player", "an opponent": "opponent", "a creature": "creature"}.get(m[4])
                    if to is None:
                        raise Unsupported("trigger: " + e)
                    w = {"source": f, "to": to}
                    if m[3]:
                        w["combat_only"] = True
                    about = {"it": it if single else None, "they": "that_player" if m[4] and m[4] != "a creature" else None, "amount": True}
                    out.append(({"deals_damage": w}, about))
                    continue
                name = {"enters": "enters", "dies": "dies", "attacks": "attacks", "blocks": "blocks", "leaves the battlefield": "leaves",
                        "becomes blocked": "becomes_blocked", "is dealt damage": "is_dealt_damage",
                        "is put into a graveyard from the battlefield": "dies"}[v]
                if name in ("dies", "leaves") and f == "host":
                    it = "that"
                about = {"it": it, "they": "that_player" if name == "attacks" else None, "amount": name == "is_dealt_damage"}
                out.append(({name: f}, about))
            return out
        m = re.fullmatch(r"(.+?) (blocks|becomes blocked by|blocks or becomes blocked by) (an? .*creature.*)", low)
        if m:
            f = self.subject(m[1])
            other = exact_noun(re.sub(r"^an? ", "", m[3]))
            # "It" could be either creature unless the text says "that creature".
            about = {"it": "that", "they": "that_player", "pair": f if f in ("this", "host") else "?"}
            out = []
            if m[2].startswith("blocks"):
                out.append(({"blocks_one": {"who": f, "what": other}}, about))
            if "becomes" in m[2]:
                out.append(({"blocked_by": {"who": f, "by": other}}, about))
            return out
        m = re.fullmatch(r"(you|an opponent|a player) casts? (an? (?:.+ )?spell(?: .+)?)", low)
        if m:
            what = re.sub(r"^an? ", "", m[2])
            if re.search(r"\byou\b|\btheir\b|\{|during|first|second", what) or "your" in what or "turn" in what or "from" in what or "that targets" in what:
                raise Unsupported("trigger: " + e)
            w = {}
            who = {"you": "you", "an opponent": "opponent", "a player": "any"}[m[1]]
            if who != "you":
                w["who"] = who
            f = exact_noun(what, "stack")
            if f != "any":
                w["what"] = f
            pure = f in ({"type": "instant"}, {"type": "sorcery"}, {"any_of": [{"type": "instant"}, {"type": "sorcery"}]})
            return [({"casts_spell": w}, {"it": "that", "they": "that_player", "instants": pure, "about_spell": True})]
        m = re.fullmatch(r"(you|an opponent|a player) (gains? life|loses? life|draws? a card|discards? a card)", low)
        if m:
            who = {"you": "you", "an opponent": "opponent", "a player": "any"}[m[1]]
            name = {"gain": "gains_life", "lose": "loses_life", "draw": "draws", "disc": "discards"}[m[2][:4]]
            return [({name: who}, {"it": None, "they": "that_player", "amount": "life" in m[2]})]
        m = re.fullmatch(r"(.+?) becomes the target of a spell or ability( an opponent controls)?", low)
        if m:
            f = self.subject(m[1])
            return [({"becomes_target": {"what": f, "by": "opponent" if m[2] else "any"}},
                     {"it": f if f in ("this", "host") else None})]
        raise Unsupported("trigger: " + word + " " + e)

    def subject(self, t):
        if t == "~":
            return "this"
        if t in ("enchanted creature", "equipped creature", "enchanted permanent", "enchanted land", "enchanted artifact"):
            return "host"
        m = re.fullmatch(r"~ or (another .+)", t)
        if m:
            return any_of(["this", exact_noun(m[1])])
        m = re.fullmatch(r"(?:an? (?=.)|(?=another ))(.+)", t)
        if m and not re.match(r"player|opponent|spell|source", m[1]):
            return exact_noun(m[1])
        raise Unsupported("trigger subject: " + t)

    # ---- Static abilities ----

    def static(self, t):
        t = t.strip().rstrip(".")
        if re.search(r"until end of turn|this turn", t):
            raise Unsupported("line: " + t)
        cond = None
        whole = t
        m = re.fullmatch(r"(?:as long as|during your turn) ?(.*?), (.+)", t, re.I)
        c = self.ctx(it="this")
        m0 = re.fullmatch(r"during your turn, (.+)", t, re.I)
        if m0:
            cond, t = "your_turn", m0[1]
        elif m:
            cond, t = self.while_(m[1], c), m[2]
        else:
            m = re.fullmatch(r"([^\"]+|.+\") as long as ([^\"]+)", t, re.I)
            if m:
                cond, t = self.while_(m[2], c), m[1]
        low = t.lower()
        m = re.fullmatch(r"(.*?)spells you cast cost \{(\d+)\} (less|more) to cast", low)
        if m and not cond:
            f = exact_noun(m[1] + "spells", "stack")
            return [{"change_cost": {"spells": f, "by": int(m[2]) * (1 if m[3] == "more" else -1)}}]
        m = re.fullmatch(r"~'s power and toughness are each equal to (.+)", low)
        if m and not cond:
            v = fx.value(m[1], c)
            return [{"static": {"affects": "this", "gives": [{"define_pt": [v, v]}]}}]
        m = re.fullmatch(r"~'s (power|toughness) is equal to (.+?)(?: and its toughness is equal to that number plus (\d+))?", low)
        if m and not cond and self.printed:
            v = fx.value(m[2], c)
            other = self.printed[1 if m[1] == "power" else 0]
            if m[3]:
                if m[1] != "power" or other != f"{m[3]}+*":
                    raise Unsupported("star power: " + "/".join(self.printed))
                other = {"plus": [v, int(m[3])]}
            elif not other.isdigit():
                raise Unsupported("star power: " + "/".join(self.printed))
            else:
                other = int(other)
            return [{"static": {"affects": "this", "gives": [{"define_pt": [v, other] if m[1] == "power" else [other, v]}]}}]
        m = re.fullmatch(r"you control enchanted (creature|permanent|artifact|land|planeswalker)", low)
        if m and not cond:
            return [{"static": {"affects": "host", "gives": ["gain_control"]}}]
        m = re.fullmatch(r"if (?:a|another) creature (an opponent controls )?would die, exile it instead", low)
        if m and not cond:
            f = {"all": [{"type": "creature"}, {"controller": "opponent"}]} if m[1] else {"type": "creature"}
            return [{"exile_instead_of_dying": f}]
        m = re.fullmatch(r"(.+?) ((?:gets?|has|have|can't|attacks?|doesn't|don't|can block|loses?) .+)", t, re.I)
        if not m:
            raise Unsupported("line: " + whole)
        who = m[1].lower()
        if who in ("~", "it"):
            # "As long as enchanted creature is blue, it gets +1/+1."
            f = "this" if who == "~" else c.it
            if f not in ("this", "host"):
                raise Unsupported("unclear: " + whole)
        elif who in ("enchanted creature", "equipped creature", "enchanted permanent", "enchanted land", "enchanted artifact"):
            f = "host"
        elif re.match(r"(you|players?|each player|your|opponents?|spells?|cards?|enchanted|equipped|a |an |the |that)\b", who):
            raise Unsupported("line: " + whole)
        else:
            f = exact_noun(re.sub(r"^(each|all) ", "", who))
            if re.search(r"spell|card", who):
                raise Unsupported("line: " + whole)
        rest = m[2]
        c.it = f if f in ("this", "host") else None
        g = fx.gives(rest, c, self.quoted)
        if c.has_x:
            raise Unsupported("X in a static ability: " + whole)
        s = {"affects": f, "gives": g}
        if cond is not None:
            s["if"] = cond
        return [{"static": s}]

    def while_(self, t, c):
        return fx.condition(t, c)

    # ---- Whole cards ----

    def card(self, card):
        words.SELF = card["name"]
        if card["layout"] not in ("normal", "mutate", "leveler", "class", "saga", "prototype", "case", "meld"):
            raise Unsupported("layout: " + card["layout"])
        if card["layout"] != "normal":
            raise Unsupported("layout: " + card["layout"])
        left, _, right = card["type_line"].partition(" \u2014 ")
        types, supers = [], []
        for w in left.lower().split():
            if w in SUPER:
                supers.append(w)
            elif w in TYPES:
                types.append(w)
            else:
                raise Unsupported("card type: " + w)
        d = {"name": card["name"]}
        if card.get("mana_cost"):
            d["cost"] = mana_cost(card["mana_cost"])
        d["types"] = types
        if supers:
            d["supertypes"] = supers
        if right:
            subs = right.replace("Time Lord", "Time_Lord").split()
            d["subtypes"] = [s.replace("_", " ") for s in subs]
        if "battle" in types:
            raise Unsupported("card type: battle")
        if not card.get("mana_cost") and "land" not in types:
            d["colors"] = card.get("colors", [])
        elif card.get("color_indicator"):
            d["colors"] = card["color_indicator"]
        if "creature" in types or "power" in card:
            if "creature" not in types:
                raise Unsupported("subtype: Vehicle or Spacecraft")
            star = "*" in card["power"] + card["toughness"]
            self.printed = (card["power"], card["toughness"]) if star else None
            if star and not re.search(r"'s power and toughness are each equal to|'s (?:power|toughness) is equal to", card["oracle_text"]):
                raise Unsupported("star power: " + card["power"] + "/" + card["toughness"])
            num = lambda x: 0 if "*" in x else int(x)
            try:
                d["power"], d["toughness"] = num(card["power"]), num(card["toughness"])
            except ValueError:
                raise Unsupported("star power: " + card["power"] + "/" + card["toughness"])
        if "planeswalker" in types:
            if not str(card.get("loyalty", "")).isdigit():
                raise Unsupported("loyalty: X")
            d["loyalty"] = int(card["loyalty"])
        d["keywords"], d["abilities"] = [], []
        lines = clean(card)
        # Modes belong to the line before them.
        joined = []
        for x in lines:
            if x.startswith("\u2022") and joined:
                joined[-1] += "\n" + x
            else:
                joined.append(x)
        problems = []
        if "instant" in types or "sorcery" in types:
            rest = []
            for x in joined:
                try:
                    if self.keyword_line(x, d) or self.special(x, d, "spell"):
                        continue
                    if re.fullmatch(r"~ can't be countered\.?", x):
                        d["abilities"].append({"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}]}})
                        continue
                except Unsupported as e:
                    problems.append(e)
                    continue
                rest.append(ABILITY_WORD.sub("", x))
            c = self.ctx(spell=True)
            if d.get("additional_costs") and any("sacrifice" in x for x in d["additional_costs"] if isinstance(x, dict)):
                c.last = "sacrificed"
            try:
                if len(rest) > 1 and any("\n" in x for x in rest):
                    raise Unsupported("modes: with other text")
                text = " ".join(rest) if rest else ""
                if not text:
                    raise Unsupported("effect: none")
                d["spell"] = self.do(text, c)
                if c.has_x and "X" not in d.get("cost", ""):
                    raise Unsupported("X without a cost")
            except Unsupported as e:
                problems.append(e)
        else:
            for x in joined:
                try:
                    self.line(x, d, types[0])
                except Unsupported as e:
                    problems.append(e)
        if problems:
            raise Problems(problems)
        if ("Aura" in d.get("subtypes", [])) != ("enchant" in d):
            raise Unsupported("enchant: missing")
        if "planeswalker" in types and any("activated" not in a for a in d["abilities"]):
            pass
        for k in ("keywords", "abilities"):
            if not d[k]:
                del d[k]
        return d


class Problems(Exception):
    pass


# Keywords that the format can already spell out as ordinary abilities.
EXPANDED = []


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
    d["abilities"].append(trigger({"enters": "this"}, [{"may": {
        "do": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": n}}],
        "otherwise": [{"create_token": {"token": tok, "count": n}}]}}]))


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
    d["abilities"].append({"activated": {"cost": [{"mana": mana_cost(m[1].upper())}, "tap"], "sorcery_speed": True,
                                         "do": {"effects": [{"put_counters": {"on": "this", "kind": "+1/+1"}}]}}})


@expanded(r"(plains|island|swamp|mountain|forest|basic land|land|artifact|artifact land|sliver|wizard)cycling (" + MANA + ")")
def x_landcycling(self, m, d):
    d["abilities"].append({"activated": {"cost": [{"mana": mana_cost(m[2].upper())}, "discard_this"], "from": "hand",
                                         "do": {"effects": [{"search": {"what": exact_noun(m[1], "library"), "to": "hand"}}]}}})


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
    return trigger({"dies": "this"}, [{"put_onto_battlefield": {"what": "this"}}, {"put_counters": {"on": "last", "kind": kind}}],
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


def convert(cards):
    conv = Converter()
    done, failed = {}, {}
    for card in cards:
        before = dict(conv.tokens.defs)
        try:
            done[card["name"]] = conv.card(card)
        except (Unsupported, Problems) as e:
            conv.tokens.defs = before
            failed[card["name"]] = [str(x) for x in e.args[0]] if isinstance(e, Problems) else [str(e)]
    return done, failed, conv.tokens.defs


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("cards", help="JSON list of cards in Scryfall's format")
    ap.add_argument("--out", type=pathlib.Path, help="folder for the definitions")
    ap.add_argument("--failed", type=pathlib.Path, help="write what was not understood to this file")
    a = ap.parse_args()
    cards = json.load(open(a.cards))
    learn_subtypes(cards)
    done, failed, tokens = convert(cards)
    print(f"{len(done)} of {len(cards)} cards, {len(tokens)} tokens")
    if a.failed:
        a.failed.write_text(json.dumps(failed, indent=0, ensure_ascii=False))
    if a.out:
        import output
        output.write(a.out, cards, done, tokens)


if __name__ == "__main__":
    main()
