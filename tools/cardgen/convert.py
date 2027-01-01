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

import actions  # noqa: F401 (adds its rules)
import again  # noqa: F401
import aiming  # noqa: F401
import amounts  # noqa: F401
import alike  # noqa: F401
import bands  # noqa: F401
import battles  # noqa: F401
import by_hand
import casting  # noqa: F401
import chance
import chosen
import attractions
import conspiracy
import copying  # noqa: F401
import trading  # noqa: F401
import wording  # noqa: F401
import costs
import counters  # noqa: F401
import curses
import decks
import defending
import soulbond
import dungeons
import stickers
import twopiles  # noqa: F401
import damage  # noqa: F401
import effects as fx
import fighting  # noqa: F401
import drawing
import given
import handing  # noqa: F401
import instead  # noqa: F401
import itself
import keywords
import kinds  # noqa: F401
import later
import levels
import loyalty  # noqa: F401 (after players)
import making
import mana  # noqa: F401
import often  # noqa: F401
import outside  # noqa: F401
import payments  # noqa: F401 (after counters)
import opening  # noqa: F401
import past
import pairs  # noqa: F401
import digging  # noqa: F401 (after picking)
import doing  # noqa: F401
import searching  # noqa: F401
import strength  # noqa: F401
import sums  # noqa: F401 (after theirs, thisway)
import players
import prices
import protect
import same
import statics
import taps  # noqa: F401
import thisway  # noqa: F401
import thisturn  # noqa: F401
import foreach  # noqa: F401
import friends
import settled
import spread  # noqa: F401
import staples  # noqa: F401
import tolls  # noqa: F401 (after players)
import turns  # noqa: F401
import permissions  # noqa: F401 (after statics)
import limits  # noqa: F401 (after casting, players and statics)
import hidden  # noqa: F401
import howcast  # noqa: F401
import landed  # noqa: F401
import piles  # noqa: F401
import phasing  # noqa: F401
import rare
import shown  # noqa: F401 (after picking, thisway)
import naming
import odds  # after shown
import rooms  # noqa: F401
import merging
import either  # noqa: F401 the last one
import titles
import triggers
import events  # noqa: F401 (after triggers)
import votes  # noqa: F401
import keeping  # noqa: F401 (before everyone)
import everyone  # noqa: F401
import whochooses  # noqa: F401
import seats  # noqa: F401
import deciding  # noqa: F401
import windows
import words
import chain  # noqa: F401 (last, for what no other rule reads)
from conditions import at_least
from words import (COLORS, KEYWORDS, OTHER_TYPES, SUBTYPES, SUPER, TYPES, Unsupported, all_of, any_of, exact_noun, learn_subtypes,
                   noun_phrase, number)

MANA = fx.MANA
ABILITY_WORD = re.compile(r"^(?:(?:~'s )?(?:[A-Z]|\d[\d,]* )[A-Za-z'!,-]*(?: (?:[a-zA-Z'!-]+|\d+)){0,4}) \u2014 (?=[A-Z~{])")
CHAPTER_NAME = re.compile(r"^[A-Z][A-Za-z' ]* \u2014 (?=[A-Z~{])")
# Words before a dash that change the rules, unlike ability words.
RULE_WORD = re.compile(r"^(Boast|Exhaust|Forecast|Power-up|Max speed|To solve|Solved|Harness|Station|\u221e|[IVX, ]+) \u2014 ")
NAMED = ("artifact|aura|battle|card|case|class|creature|enchantment|equipment|land|permanent|planeswalker|room|saga|siege|spacecraft|"
         "spell|token|vehicle")


KINDS = "(?:artifact|creature|enchantment|land|planeswalker)"


def clean(card):
    """Card text with "~" for the card itself and without reminder text."""
    t = card["oracle_text"]
    t = making.named(re.sub(r" ?\([^()]*\)", "", t))
    t = re.sub(r'," and ', '", and ', t)  # The comma belongs to what is around the ability.
    names = [card["name"]]
    if "Legendary" in card["type_line"]:
        short = re.split(r", | the | of | from ", card["name"])[0]
        names.append(short)
        if " " in short and "Creature" in card["type_line"]:
            first, *_, last = short.split()
            names += [f"{first} {last}", first]  # "Captain Kirk"
    # 'Equipped creature has "{T}, Sacrifice Blazing Torch: ..."' is not about the creature that has it.
    own = re.compile(r"(?<![\w-])(?<!named )(?:" + "|".join(map(re.escape, names)) + r")(?![\w-])")
    t = re.sub(r"^(?:[\w ']+ \u2014 )?(?=equipped|enchanted|as long as (?:equipped|enchanted)).+", lambda line: re.sub(
        r'"[^"]+"', lambda q: own.sub("that giver", q[0]), line[0]), t, flags=re.I | re.M)
    # A token that talks about the card means what created it, not itself.
    t = re.sub(r'(\btokens?\b[^".\n]*)("[^"\n]*")', lambda m: m[1] + (m[2] if set(names) & words.PLANESWALKERS else own.sub("that giver", m[2])), t)
    for n in names:
        if len(n) > 2 and n.lower() not in ("the",) and n.lower() not in SUBTYPES:
            t = re.sub(r"(?<![\w-])" + re.escape(n) + r"(?![\w-])", "~", t)
        elif n in words.PLANESWALKERS:
            # Its name is a planeswalker type as well: "a Jace planeswalker".
            t = re.sub(r"(?<![\w-])(?<!\ba )(?<!\ban )(?<!target )(?<!each )(?<!other )(?<!named )" + re.escape(n) + r"(?![\w-])(?! planeswalker| [a-z]+s you control)", "~", t)
        elif n == names[-1] and len(names) == 2 and n != card["name"]:
            # A creature type as well: "Wraith can't be blocked" is the card, "a Wraith" is not.
            t = re.sub(r"(?<![\w-])" + "".join(rf"(?<!\b{w} )" for w in ("a", "an", "another", "target", "each", "other", "all", "nontoken", "or", "and"))
                       + re.escape(n) + r"(?![\w-])(?! (?:creature|card|token|spell|you)\b)", "~", t)
        elif n == card["name"]:
            t = re.sub(r"(?<![\w-])" + re.escape(n) + r"(?![\w-])(?= (?:enters|deals|dies|gets|attacks))", "~", t)
    t = re.sub(r"\bthis (?:%s)\b" % NAMED, "~", t, flags=re.I)
    t = attractions.tidy(conspiracy.tidy(stickers.tidy(naming.tidy(odds.plainer(friends.tidy(curses.tidy(t)))))))
    t = given.with_costs(t.replace("\u2212", "-").replace("\u2019", "'").replace("\u200b", ""))
    if "Legendary" in card["type_line"] and not re.search(r"\bhe or she\b", t):
        t = nameless(t)
    t = re.sub(r"(Whenever you cast) a spell, if it's the (first|second|third) (\w+) spell you cast this turn,", r"\1 your \2 \3 spell each turn,", t)
    t = re.sub(r"\b(each (?:(?:other|legendary) )?" + KINDS + ") and (" + KINDS + r")\b(?! token)", r"\1 or \2", t)
    # "are" would seem to belong to what they do.
    t = re.sub(r"\bcreatures you control that are (enchanted|equipped|modified|tapped|untapped|attacking|blocking)(?= (?:get|have|gain|can't|assign)s?\b)", r"\1 creatures you control", t)
    t = re.sub(r"\bCreatures you control that are (enchanted|equipped|modified|tapped|untapped|attacking|blocking)(?= (?:get|have|gain|can't|assign)s?\b)",
               lambda m: m[1].capitalize() + " creatures you control", t)
    t = re.sub(r"(^|[.:] |\u2014 |\u2022 )(Creatures|Permanents|All creatures|Destroy all creatures|Return all creatures) of the creature type of your choice\b", r"\1Choose a creature type. \2 of the chosen type", t, flags=re.M)
    # Nobody plays in teams here, and then a player is their own team.
    t = re.sub(r"\byour team controls\b", "you control", t)
    t = re.sub(r"(~ deals [^\n]*?)\bit also deals\b", r"\1~ deals", t)
    # "Create three 1/1 red Hamster creature tokens, then it deals ...": several tokens aren't "it".
    t = re.sub(r"(\bcreate (?:two|three|four|five|x) [^.\n]* tokens, then )it deals\b", r"\1~ deals", t, flags=re.I)
    # "Also" only tells people that it comes on top.
    t = re.sub(r"(?<=[.,] )((?:~|it|that \w+|those \w+|they) )also (?=(?:gains?|gets?|deals?|has|have)\b)", r"\1", t)
    t = re.sub(r"(?<=\. )Also put\b", "Put", t)
    # Its static abilities do nothing elsewhere anyway.
    t = re.sub(r"(becomes blocked by a |blocks a )(Wall)(,[^.\n]+?\bthat )Wall\b", r"\1\2\3creature", t)
    t = re.sub(r"(blocks or becomes blocked by [^.,\n]+, [^.\n]+?)the other creature\b", r"\1that creature", t)
    t = re.sub(r"(\b[Pp]ut up to X (\S+) counters on ~)\. This ability can't cause the total number of \2 counters on ~ to be greater than (\w+)\.", r"\1 but not more than \3 in total.", t)
    t = re.sub(r"^As long as ~ is on the battlefield, (it's|you may)", lambda m: "~ is" if m[1][0] == "i" else "You may", t, flags=re.M)
    t = re.sub(r"^(As long as )another player controls enchanted creature, it ([^.\n]+)\. Otherwise, ([^.\n]+)\.$",
               r"\1an opponent controls enchanted creature, enchanted creature \2.\n\1you control enchanted creature, \3.", t, flags=re.M)
    t = re.sub(r"(You may tap or untap target \w+), then you may (?=tap or untap another target)", r"\1. You may ", t)
    t = re.sub(r"(\byou may put an? [^.,]+ from among them [^.,]+), then you put the rest of those cards ", r"\1. Put the rest ", t)
    t = re.sub(r"~ loses this ability and becomes an Aura enchantment with enchant creature\. Attach it to (target creature)\. "
               r"You may pay (\S+) to end this effect\.", r"~ is an Aura on \1 until \2 is paid.", t)
    t = re.sub(r"^([Cc]reatures you (?:don't )?control) also get", r"\1 get", t, flags=re.M)
    t = re.sub(r"^Creatures (you (?:don't )?control) get (\S+) for each (\S+) counter on them\.", r"Each creature \1 gets \2 for each \3 counter on it.", t, flags=re.M)
    # What it costs is a sentence of its own.
    t = re.sub(r"^(As an additional cost to cast ~, [^.\n]+\.) (?=~ costs [^\n]*(?<!this way)\.$)", r"\1\n", t, flags=re.M)
    return [x.strip() for x in t.split("\n") if x.strip()]


def nameless(t):
    """Legendary creatures are he or she in their own text."""
    t = re.sub(r"\b(?:[Hh]is|[Hh]er) (power|toughness|mana value)\b", r"~'s \1", t)
    t = re.sub(r"\b(?:his|her)(?= (?:owner|name|controller|other|additional|loyalty|base|sneak|kicker)\b)", "its", t)
    t = re.sub(r"\b(?:he|she)'s\b", "it's", t)
    t = re.sub(r"(with (?:an?|X|two|three|\w+ additional|an? [^.\n]*?|X [^.\n]*?|two [^.\n]*?|three [^.\n]*?) counters? on) (?:him|her)\b", r"\1 it", t)
    return re.sub(r"\b(?:he|she|him|her|He|She)\b", "~", t)


def mana_cost(s):
    return fx.check_mana(s)


ROMAN = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"]


def each_for_itself(f, cond, whole):
    """ "Each land gets +2/+2 as long as it's a creature": what is asked about the
    permanents themselves belongs to the filter."""
    parts, rest = [f], []
    for x in cond["all"] if isinstance(cond, dict) and "all" in cond else [cond]:
        no = isinstance(x, dict) and "not" in x
        m = x["not"] if no else x
        if isinstance(m, dict) and "matches" in m and m["matches"][0] == "that":
            parts.append({"not": m["matches"][1]} if no else m["matches"][1])
        elif '"that"' in json.dumps(x):
            raise Unsupported("line: " + whole)
        else:
            rest.append(x)
    return all_of(parts), all_of(rest) if rest else None


DONE = "does it this turn"


EXILES = re.compile(r"\bexiles?\b(?!:)", re.I)


def linked(x, lines):
    """Which ability "the exiled card" is about (rule 607.2): "other" if this one
    exiles nothing and exactly one other does."""
    if EXILES.search(re.sub(r"\bin exile\b", "", x)):
        return None
    others = [y for y in lines if EXILES.search(re.sub(r"\bin exile\b", "", y))]
    return "other" if len(others) == 1 and not re.match(r"As an additional cost(?!.*\bbehold)|Craft|[^\"]*\bexile\b[^:\"]*:", others[0], re.I) else None


class Converter:
    def __init__(self):
        self.tokens = fx.Tokens()
        self.marks = 0
        self.notes = []  # conditions that the spell remembers
        self.x_cost = False  # whether the card is cast for {X}
        self.gift = None  # what an opponent gets if they were promised a gift
        # Whether it is cycled, kicked or turned face up for {X}, or has "monstrosity X".
        self.x_cycling = self.x_kicker = self.x_monstrosity = self.x_morph = False
        self.linked = None  # see `linked`
        self.printed = None  # power and toughness of the card, if they have a star

    def links(self, x, lines):
        self.linked = linked(x, lines)

    # ---- One line of a permanent, or a quoted ability ----

    def quoted(self, text):
        """For granted abilities: (keywords, abilities, other fields)."""
        text = re.sub(r"\bthis (?:%s)\b" % NAMED, "~", text, flags=re.I)
        d = {"keywords": [], "abilities": []}
        self.line(text, d, "creature")
        extra = {k: v for k, v in d.items() if k not in ("keywords", "abilities")}
        return d["keywords"], d["abilities"], extra

    def ctx(self, **kw):
        c = fx.Ctx(self.tokens, **kw)
        c.notes = self.notes
        c.linked = self.linked
        return c

    def do(self, text, c):
        """An effect text as the engine's body."""
        head, _, modes = text.partition("\n")
        if chance.ROW.match(modes):
            e = fx.body(head, c, self.quoted)
            chance.table(e, modes.split("\n"), c, self.quoted)
            return {"effects": e, **({"targets": c.targets} if c.targets else {})}
        if modes:
            return self.modes(head, modes.split("\n"), c)
        e = fx.body(text, c, self.quoted)
        out = {"effects": e}
        if c.targets:
            out["targets"] = c.targets
        return settled.settle(out)

    def modes(self, head, lines, c):
        """ "Choose one or both" and the list after it."""
        out, new = {}, lambda: self.ctx(it=c.it, they=c.they, spell=c.spell, amount=c.amount, instants=c.instants, about_spell=c.about_spell,
                                        aims=c.aims, aimed=c.aimed, pair=c.pair)
        head, apart = re.subn(r"\. Each mode must target a different player(?=\.?$|\. \u2014$)", "", head)
        head, maybe = re.subn(r"^you may (?=choose (?:two|three)\b)", "", head, flags=re.I)
        m = re.fullmatch(r"(?:(.+?)(?: |, then ))??(choose .+?|spree|tiered)[. \u2014]*", head, re.I)
        if not m:
            raise Unsupported("modes: " + head)
        if maybe:
            out["or_none"] = True
        if m[1]:
            out = self.do(m[1], c)
        price = m[2].lower() in ("spree", "tiered")
        worth = re.fullmatch(r"choose up to (\w+) \{P\} worth of modes\. you may choose the same mode more than once", m[2].rstrip(". "), re.I)
        entries = []
        for x in lines:
            points = re.match(r"((?:\{P\})+) (?=\u2014 )", x) if worth else None
            if worth:
                x = "\u2022" + x[points.end() + 1:] if points else fx.fail("modes", x)
            q = re.fullmatch(r"(?:\+|\u2022 [^\u2014]+ \u2014) (" + MANA + r") \u2014 (.+)", x) if price else re.fullmatch(r"\u2022 (?:[A-Z][^\u2014.\"]{1,60} \u2014 )?(?=(.))(.+)", x)
            if not q:
                raise Unsupported("modes: " + x)
            n = new()
            n.last, n.paid, n.gone, n.x = c.last, c.paid, c.gone, c.x
            mode = {"effects": fx.body(q[2], n, self.quoted)}
            if apart:
                if [set(s) - {"what"} or list(s["what"]) for s in n.targets] != [["player"]]:
                    raise Unsupported("modes: each a different player")
                n.targets[0]["apart"] = True
            if n.targets:
                mode["targets"] = n.targets
            if price:
                mode["cost"] = mana_cost(q[1])
            if points and len(points[1]) > 3:
                mode["worth"] = len(points[1]) // 3
            c.has_x |= n.has_x
            entries.append(mode)
        out["modes"] = entries
        n = len(entries)
        if price:
            choose, least = (n, 1) if m[2].lower() == "spree" else (1, 1)
        elif worth:
            choose, least, out["repeat"] = words.number(worth[1]), 0, True
        else:
            choose, least = self.how_many(m[2], n, c, out)
        if choose != 1:
            out["choose"] = choose
        if least != choose:
            out["at_least"] = least
        return out

    def how_many(self, t, n, c, out):
        """The most and the fewest modes to choose."""
        low = t.lower().rstrip(".")
        m = re.fullmatch(r"(.+?)\. you may choose the same mode more than once", low)
        if m:
            low, out["repeat"] = m[1], True
        m = re.fullmatch(r"(choose one) that hasn't been chosen( this turn)?", low)
        if m:
            low, out["unchosen"] = m[1], "this_turn" if m[2] else "ever"
        m = re.fullmatch(r"choose one\. if (.+?)(?: as you cast ~)?, (you may )?choose (both|two|any number|one or more) instead", low)
        if m:
            cond = fx.condition(m[1], c)
            if m[3] in ("both", "two"):
                many, few = 2, 1 if m[2] else 2
            else:
                many, few = n, 0 if m[3] == "any number" else 1
            either = lambda x: x if x == 1 else {"if": {"is": cond, "then": x, "else": 1}}
            return either(many), either(few)
        m = re.fullmatch(r"choose (up to )?(one|two|three|four|five|x|one or both|one or more|any number)", low)
        if not m:
            raise Unsupported("modes: " + t)
        w = m[2]
        if w in ("one or both", "one or more", "any number"):
            return n, 0 if w == "any number" else 1
        v = fx.value(w, c)
        return v, 0 if m[1] else v

    def keyword_line(self, t, d):
        """ "Flying, vigilance". Returns False if this is not a list of keywords."""
        t = t.rstrip(".")
        low = t.lower()
        if self.layout == "split" and low == "fuse":
            return True  # The layout says it, see `card`.
        k = rare.with_value(t, self.ctx(it="this")) or (self.simple_keyword(t) if " from " in low else None)
        if k:
            d["keywords"] += k if isinstance(k, list) else [k]
            return True
        # "Protection from Vampires, from Werewolves, and from Zombies"
        parts = re.split(r"[,;] (?!(?:and )?from )", t)
        if all(self.simple_keyword(x) for x in parts):
            for x in parts:
                k = self.simple_keyword(x)
                d["keywords"] += k if isinstance(k, list) else [k]
            return True
        m = re.fullmatch(r"enchant (.+)", low)
        if m:
            if m[1] in ("player", "opponent"):
                d["enchant_player"] = "any" if m[1] == "player" else "opponent"
                return True
            q = re.fullmatch(r"(\w+ card) in a graveyard", m[1])
            if q:
                d["enchant_card"] = exact_noun(q[1], "graveyard")
                return True
            if re.search(r"player|opponent$|graveyard|without|card", m[1]):
                raise Unsupported("enchant: " + t)
            d["enchant"] = exact_noun(m[1])
            return True
        k = keywords.named(t)
        if k is not None:
            d["keywords"].append(k)
            return True
        for rx, f in keywords.EXPANDED:
            m = rx.fullmatch(low)
            if m:
                f(self, m, d)
                return True
        return False

    def simple_keyword(self, x):
        name = keywords.named(x.strip()) if "," not in x else None
        if name is not None:
            return name
        x = x.strip().lower()
        if x in KEYWORDS:
            return KEYWORDS[x]
        try:
            return protect.read(x, self.ctx(it="this")) or fx.keyword(x)
        except Unsupported as e:
            if "mana symbol" in str(e):
                raise
            return None

    def line(self, t, d, kind):
        ab = d["abilities"]
        if t.startswith("Companion \u2014 "):
            d["companion"] = decks.companion(t.split(" \u2014 ")[1])
            return
        if self.keyword_line(t, d):
            return
        m = re.match(r"([IVX]+(?:, [IVX]+)*) \u2014 (.+)", t, re.S)
        if m and "Saga" in d.get("subtypes", []):
            c = self.ctx(it="this")
            b = self.do(CHAPTER_NAME.sub("", m[2]), c)
            if c.has_x:
                raise Unsupported("X in a trigger: " + t)
            ab.append({"triggered": {"when": {"chapter": [ROMAN.index(x) for x in m[1].split(", ")]}, "do": b}})
            return
        m = RULE_WORD.match(t)
        if m and m[1] in levels.WORDS:
            # It has the ability only as long as the speed is 4 (rule 702.178a).
            levels.gated(self, t[m.end():], levels.WORDS[m[1]], d, kind)
            return
        if m:
            ab.append(self.limited(m[1], t[m.end():]))
            return
        whole, t = t, ABILITY_WORD.sub("", t)
        if t != whole and self.keyword_line(t, d):
            return
        if chosen.anchors(self, t, d, kind) or self.special(t, d, kind):
            return
        # Triggered abilities.
        if re.match(r"(when|whenever|at) ", t, re.I) and not t.startswith("At any time"):
            ab += self.triggered(t)
            return
        # Activated abilities.
        # A loyalty ability that something else is given.
        t = re.sub(r"^\[([+-]?\d+)\](?=: )", r"\1", t)
        m = re.match(r"((?:[^\":]|\{[^}]+\})+): (.+)", t, re.S)
        if m and (re.match(r"\{|[+-]?[\dX]+$|sacrifice|discard|pay|remove|exile|tap|return|put|reveal|blight|exert|collect evidence|forage|waterbend", m[1], re.I)):
            ab.append(self.activated(m[1], m[2]))
            return
        try:
            ab += self.static(t)
        except Unsupported as e:
            ab += self.several_statics(t, e)

    def several_statics(self, t, why):
        """ "Enchanted creature gets +1/+1 and has flying. It's a Dragon in addition to its other types." """
        parts = [x.rstrip(".") for x in fx.sentences(t)]
        who = re.match(r"~|(?:enchanted|equipped) \w+", t, re.I)
        if len(parts) < 2 or any(re.match(r"(?:when|whenever|at) ", x, re.I) for x in parts):
            raise why
        out = []
        try:
            for x in parts:
                x = re.sub(r"^It(?:'s| is) ", who[0] + " is ", re.sub(r"^It (?=(?:has|gets|can't|loses) )", who[0] + " ", x)) if who else x
                if who and who[0] != "~":
                    # "As long as it's legendary, it gets ...": what it is attached to.
                    x = re.sub(r"\"[^\"]*\"|\bit(?:('s)|(?= (?:is|gets|has)\b))",
                               lambda q: q[0] if q[0][0] == '"' else who[0].lower() + (" is" if q[1] else ""), x)
                if re.search(r"\b(?:it|its)\b", re.sub(r'"[^"]*"', "", x), re.I) and not (who and re.match(re.escape(who[0]), x, re.I)):
                    raise why
                out += self.static(x)
        except Unsupported:
            raise why from None
        return out

    def limited(self, word, t):
        """Activated abilities with a limit in their name."""
        fields = {"Boast": {"once_per_turn": True, "if": ATTACKED}, "Exhaust": {"only_once": True},
                  "Power-up": {"only_once": True, "costs": [{"if": {"matches": ["this", {"this_turn": {"enters": "any"}}]}, "less_cost_of": "this"}]},
                  "Forecast": {"once_per_turn": True, "if": all_of(windows.window("during your upkeep", None)), "from": "hand"}}.get(word)
        m = re.match(r"((?:[^\":]|\{[^}]+\})+): (.+)", t, re.S)
        if not fields or not m:
            raise Unsupported("keyword: " + word)
        cost = m[1]
        if word == "Forecast":
            cost = cost.replace(", Reveal ~ from your hand", "")
        a = self.activated(cost, m[2])["activated"]
        if set(a) & set(fields):
            raise Unsupported("activation limit: " + t)
        body = a.pop("do")
        return {"activated": {**a, "called": prices.name(word), **fields, "do": body}}

    def special(self, t, d, kind):
        """Lines about the card itself."""
        return itself.read(self, t, d)

    # ---- Costs ----

    def activated(self, cost, text):
        a = {}
        c = self.ctx(it="this", spell=False)
        text, changes = prices.of_ability(text, c)
        text, nonzero = re.subn(r"(^|(?<=\.)) ?X can't be 0\.", "", text)
        limits = Limits(text.strip())
        a["cost"] = costs.parse(cost, c)
        c.attacks = any(re.fullmatch(r"activate only if (?:~|this card) is attacking", x, re.I) for x in limits.found)
        c.has_x = False
        frm = None
        where = re.search(r"(?:exile|reveal|put) ~ from your (graveyard|hand)", cost, re.I)
        if where:
            frm = where[1].lower()
        elif re.search(r"discard ~", cost, re.I):
            frm = "hand"
        elif re.search(r"return ~ from your graveyard|put ~ from your graveyard", limits.text, re.I):
            frm = "graveyard"
        elif re.match(r"put ~ from (?:your hand|exile) onto the battlefield", limits.text, re.I):
            frm = "exile" if "from exile" in limits.text.lower() else "hand"
        found = [x for x in limits.found if re.fullmatch(r"activate only if (?:~|this card) is in your graveyard", x)]
        if found:
            limits.found = [x for x in limits.found if x not in found]
            frm = "graveyard"
        a.update(limits.fields(c))
        if frm:
            a["from"] = frm
        if changes:
            a["costs"] = changes
        costs.given(a["cost"], c)
        if '"giver"' in json.dumps(a["cost"]) and re.match(r"it deals ", limits.text, re.I):
            limits.text = "That giver" + limits.text[2:]  # "{T}, Unattach Razor Boomerang: It deals ..."
        if nonzero:
            a["cost"].append("nonzero_x")
        if "if" in a and later.suspended(a["if"]):
            a["from"] = "exile"
        a["do"] = self.do(limits.text, c)
        if c.has_x and not costs.has_x(a["cost"]):
            raise Unsupported("X without a cost: " + text)
        return {"activated": a}

    # ---- Triggers ----

    def triggered(self, t):
        m = re.match(r"(when|whenever|at) (.+)", t, re.I | re.S)
        rest, more = m[2], {}
        q = re.search(r"\.? this ability triggers only once each turn\.$", rest, re.I)
        if q:
            rest, more = rest[:q.start()] + ".", {"once_per_turn": True}
        q = re.search(r"\.? do this only once each turn\.$", rest, re.I)
        if q:
            # Doing it leaves a mark, and with that mark it does not trigger for the
            # player who did it (rule 603.2h).
            self.marks += 1
            mark = f"{DONE} {self.marks}" if self.marks > 1 else DONE
            rest, more = rest[:q.start()] + ".", {"if": {"not": at_least({"happened": {"does": {"who": "you", "what": "this", "word": mark}}}, 1)}}
        if re.search(r"this ability triggers|do this only once", rest, re.I):
            raise Unsupported("trigger limit: " + t)
        # The event ends at some comma; take the shortest that is understood.
        why = None
        for q in re.finditer(r", ", rest):
            event, text = rest[:q.start()], rest[q.end():]
            try:
                events = triggers.events(m[1].lower(), event)
            except Unsupported as e:
                why = why or e
                continue
            if "once_per_turn" in more and len(events) > 1:
                if any(set(fields) != {"when"} or about != events[0][1] for fields, about in events):
                    raise Unsupported("trigger limit: " + t)
                events = [({"when": {"any_of": [fields["when"] for fields, _ in events]}}, events[0][1])]
            try:
                out = [self.trigger({**fields, **more}, about, text, t) for fields, about in events]
            except Unsupported as e:
                # "Whenever ~ attacks, blocks, or becomes the target of a spell, ..."
                why = e
                continue
            if "if" in more:
                for a in out:
                    self.once(a["triggered"]["do"].get("effects", []), mark, t)
            return out
        raise why or Unsupported("trigger: " + t)

    def once(self, effects, mark, whole):
        for e in effects:
            for name, inside in (("may", "do"), ("pay", "then")):
                if isinstance(e, dict) and name in e:
                    e[name].setdefault(inside, []).insert(0, {"does": {"who": "you", "word": mark}})
                    return
        raise Unsupported("trigger limit: " + whole)

    def trigger(self, a, about, text, whole):
        c = self.ctx(**about)
        c.when = a["when"]
        c.those = "one_or_more" in a or "attack_with" in a["when"]
        # An ability about the card in the graveyard works there (rule 113.6k).
        buried = re.match(r"if ~ is in your graveyard(?: and (.+?))?, ", text, re.I)
        if buried:
            a["from"], c.buried = "graveyard", True
            text = (f"if {buried[1]}, " if buried[1] else "") + text[buried.end():]
            c.it = "this"  # "... you may return it to your hand"
        elif re.search(r"~ from your graveyard", text, re.I) and "this" not in dict(a["when"] if isinstance(a["when"], dict) else {}).values() and "from" not in a:
            # An Aura still lies on the battlefield when what it enchants dies.
            if a["when"] != {"dies": "host"}:
                a["from"] = "graveyard"
        m = re.match(r"if it isn't a mana ability, ", text, re.I)
        if m and "activates" in a["when"]:
            a["when"]["activates"]["not_mana"] = True
            text = text[m.end():]
        if re.match(r"if (?!you do\b|able)", text, re.I):
            parts = text[3:].split(", ")
            err = None
            for n in range(1, len(parts)):
                try:
                    a["if"] = all_of(([a["if"]] if "if" in a else []) + [fx.condition(", ".join(parts[:n]), c)])
                    c.asked, text = ", ".join(parts[:n]), ", ".join(parts[n:])
                    err = None
                    break
                except Unsupported as e:
                    err = err or e
            else:
                raise err or Unsupported("trigger: " + whole)
        if "if" in a and later.suspended(a["if"]):
            a["from"], c.it = "exile", "this"
        if "if" in a and c.it == "that" and isinstance(a["when"], dict) and set(a["when"]) & {"enters", "attacks", "attacks_player"}:
            # "Whenever a Mountain you control enters, if you control at least
            # five other Mountains": others than that one.
            a["if"] = than(a["if"], {"not": {"is": "that"}})
        c.compared = a.get("if")
        attacker = next((v for k, v in a["when"].items() if k in ATTACKING), None) if isinstance(a["when"], dict) else None
        if c.they == "that_player" and attacker in ("this", "host") and "defending player" in text.lower():
            c.they = {"defending": attacker}  # Who that is by then (rule 508.5).
        a["do"] = self.do(text, c)
        known = (self.x_cost and a["when"] in ({"enters": "this"}, {"casts_spell": {"what": "this"}})
                 or self.x_cycling and a["when"] == {"cycles": {"what": "this"}}
                 or self.x_kicker and a["when"] == {"enters": "this"} and "kicked" in str(a.get("if"))
                 or self.x_morph and a["when"] == {"turned_face_up": "this"}
                 or self.x_monstrosity and a["when"] == {"becomes": {"what": "this", "word": "monstrous"}})
        if c.has_x and not known:
            raise Unsupported("X in a trigger: " + whole)
        if c.locked is not None:
            a["amount"] = c.locked
        order = ("when", "while", "one_or_more", "players_too", "each_counter", "nth", "once_per_turn", "from", "if", "amount", "do")
        return {"triggered": {k: a[k] for k in order if k in a}}

    # ---- Static abilities ----

    def static(self, t):
        t = t.strip().rstrip(".")
        # "~ has first strike during your turn."
        t = re.sub(r"^([^\",]+? (?:has|have|gets?) [^\",]+) during your turn$", r"during your turn, \1", t, flags=re.I)
        out = same.line(self, t) or players.elsewhere(self, t) or players.searchers(t) or drawing.line(self, t) or drawing.shown(self, t) \
            or defending.line(self, t) or soulbond.line(self, t)
        if out:
            return out
        # What a condition says about this turn is fine.
        says = re.sub(r"^as long as [^\",]+?, |(?:as long as|unless|if) [^\"]+$", "", t, flags=re.I)
        says = re.sub(r'"[^"]*"', '""', says)
        says = re.sub(r" cost.*? (?:for each|where X is) .+", "", says)
        says = re.sub(r"(?: get|enter|power is| are).*? (?:for each|where X is|equal to) [^,.]+$", "", says)
        if re.search(r"until end of turn|this turn", re.sub(r"dealt damage by ~ this turn|w(?:as|ere) put there from [a-z ]+? this turn", "", says)):
            raise Unsupported("line: " + t)
        cond = None
        whole = t
        m = re.fullmatch(r"(?:as long as|during your turn) ?(.*?), (.+)", t, re.I)
        c = self.ctx(it="this")
        c.attacks = bool(re.search(r"\bas long as (?:~|it)(?: is|'s) attacking\b", t, re.I))
        m0 = re.fullmatch(r"during (your turn|turns other than yours), (.+)", t, re.I)
        if m0:
            cond, t = "your_turn" if m0[1].lower() == "your turn" else {"not": "your_turn"}, m0[2]
        elif m:
            cond, t = self.while_(m[1], c), m[2]
        else:
            m = re.fullmatch(r"([^\"]+|.+\") as long as ([^\"]+)", t, re.I)
            if m:
                # "Equipped creature has flying as long as it's white": the creature.
                about = re.match(r"(~|it\b|you\b|your\b)|(?:enchanted|equipped|fortified) ", m[1], re.I)
                c.it = "this" if about and about[1] else "host" if about else "that"
                cond, t = self.while_(m[2], c), m[1]
                c.it = "this"
        t = re.sub(r"^it's (?=an? )", "it is ", t)
        low = t.lower()
        c.defines = bool(re.match("~'s (power|toughness)", low))
        m = re.fullmatch(r"~'s power and toughness are each equal to (.+)", low)
        if m and not cond:
            v = fx.value(m[1], c)
            return [{"static": {"affects": "this", "gives": [{"define_pt": [v, v]}]}}]
        m = re.fullmatch(r"~'s power is equal to (.+?) and ~'s toughness is equal to (.+)", low)
        if m and not cond:
            return [{"static": {"affects": "this", "gives": [{"define_pt": [fx.value(m[1], c), fx.value(m[2], c)]}]}}]
        m = re.fullmatch(r"~'s (power|toughness) is equal to (.+?)(?: and its toughness is equal to that number plus (\d+))?", low)
        if m and not cond and self.printed:
            v = fx.value(m[2], c)
            other = self.printed[1 if m[1] == "power" else 0]
            if m[3]:
                if m[1] != "power" or other not in (f"{m[3]}+*", f"*+{m[3]}"):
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
        try:
            return self.simple_static(t, c, cond, whole)
        except Unsupported:
            out = chain.line(t, c, self.quoted)
            if out is None or c.has_x:
                raise
            return [self.only_if(a, cond, whole) for a in out]

    def simple_static(self, t, c, cond, whole):
        meaning = re.fullmatch(r"([^\"]+?(?:[+-]X|\bX/X)[^\"]*?), where X is ([^\"]+)", t)
        if meaning:
            t = meaning[1]
        out = None if meaning else statics.read(t, c, self.quoted)
        if out is not None:
            if c.has_x:
                raise Unsupported("X in a static ability: " + whole)
            return [self.only_if(a, cond, whole) for a in out]
        m = re.fullmatch(r"(.+?) ((?:gets?|has|have|can't|attacks?|doesn't|don't|can block|loses?|must be blocked|blocks?|can attack|can only|saddles|crews?|assigns?"
                         r"|(?:is|are) (?=goaded)) .+)", t, re.I) or re.fullmatch(r"(.+?) ((?:is|are) goaded)", t, re.I)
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
        elif re.match(r"(?!(?:enchanted|equipped) \w+s you control$)(you|players?|each player|your|opponents?|spells?|cards?|enchanted|equipped|a |an |the |that)\b", who):
            raise Unsupported("line: " + whole)
        else:
            f = exact_noun(re.sub(r"^(each|all) ", "", who))
            if re.search(r"spell|card", who):
                raise Unsupported("line: " + whole)
        rest = m[2]
        # "Each creature gets +1/+1 for each counter on it": the one that gets it.
        c.it = f if f in ("this", "host") else "that"
        if meaning:
            c.x = fx.value(meaning[2], c)
        g = fx.others(fx.gives(rest, c, self.quoted), f, static=True)
        if c.has_x:
            raise Unsupported("X in a static ability: " + whole)
        return [self.only_if({"static": {"affects": f, "gives": g}}, cond, whole)]

    def only_if(self, a, cond, whole):
        """A static ability that works only sometimes."""
        if cond is None:
            return a
        a = statics.as_rule(a)
        name, e = next(iter(a.items()))
        if name not in ("static", "change_cost", "rules_for", "triggers_again", "change_tokens", "change_counters", "change_player_counters",
                        "change_life_gain", "change_life_loss", "change_damage"):
            raise Unsupported("line: " + whole)
        if '"that"' in json.dumps(cond):
            if name != "static" or e["affects"] in ("this", "host"):
                raise Unsupported("line: " + whole)
            f, cond = each_for_itself(e["affects"], cond, whole)
            e = {**e, "affects": f}
            if cond is None:
                return {name: e}
        return {name: {**e, "if": {"all": [cond, e["if"]]} if "if" in e else cond}}

    def while_(self, t, c):
        return fx.condition(t, c)

    # ---- Whole cards ----

    def card(self, card):
        """A whole card with all of its faces."""
        layout = card["layout"]
        if layout in ("normal", "mutate", "meld", "saga", "class", "case", "leveler"):
            return past.those_that_convoked(self.face(card))
        if layout == "prototype":
            return self.prototype(card)
        if layout not in ("transform", "modal_dfc", "split", "adventure", "flip", "prepare"):
            raise Unsupported("layout: " + layout)
        problems, faces = [], []
        for i, f in enumerate(card["card_faces"]):
            try:
                faces.append(self.face(f, layout, i))
            except Problems as e:
                problems += e.args[0]
            except Unsupported as e:
                problems.append(e)
        if problems:
            raise Problems(problems)
        text = "\n".join(f["oracle_text"] for f in card["card_faces"])
        if layout == "split":
            if re.search(r"^Aftermath\b", text, re.M):
                layout = "aftermath"
            elif re.search(r"^Fuse\b", text, re.M):
                layout = "fuse"
            elif all("Room" in f["subtypes"] for f in map(lambda f: {"subtypes": [], **f}, faces)):
                layout = "room"
            return {"name": card["name"], "types": [], "layout": layout, "faces": faces}
        if layout == "adventure":
            layout = {"Adventure": "adventure", "Omen": "omen"}[faces[1]["subtypes"][0]]
        return {**faces[0], "layout": {"modal_dfc": "modal"}.get(layout, layout), "faces": faces[1:]}

    def prototype(self, card):
        m = re.search(r"^Prototype (\S+) \u2014 (\d+)/(\d+)[^\n]*\n?", card["oracle_text"], re.M)
        d = self.face({**card, "oracle_text": card["oracle_text"].replace(m[0], "")})
        small = {"name": card["name"], "cost": mana_cost(m[1]), "types": d["types"], "power": int(m[2]), "toughness": int(m[3])}
        return {**d, "layout": "prototype", "faces": [small]}

    def face(self, card, layout="normal", side=0):
        words.SELF = self.name = card["name"]
        words.TOPICS = chosen.topics(" ".join(clean(card))) | conspiracy.topics(card["oracle_text"])
        cost = card.get("mana_cost") or ""
        self.x_cost = "{X}" in cost
        self.marks, self.notes = 0, []
        self.gift = None
        self.x_cycling, self.x_kicker, self.x_monstrosity, self.x_morph = (
            bool(re.search(x, card["oracle_text"])) for x in (r"Cycling \S*\{X\}", r"Kicker \S*\{X\}", r"Monstrosity X\b", r"(?:Morph|Megamorph|Disguise) \S*\{X\}"))
        self.layout, self.side = layout, side
        # What keywords leave for later, when the rest is known.
        self.other_texts, self.awaken, self.backup, self.escalate, self.flash_at = [], None, None, None, None
        self.other_places = []
        left, _, right = card["type_line"].partition(" \u2014 ")
        types, supers = [], []
        for w in left.lower().split():
            if w in SUPER:
                supers.append(w)
            elif w in TYPES or w in OTHER_TYPES:
                types.append(w)
            else:
                raise Unsupported("card type: " + w)
        d = {"name": card["name"]}
        if cost:
            d["cost"] = mana_cost(cost)
        d["types"] = types
        if supers:
            d["supertypes"] = supers
        if right:
            subs = right.replace("Time Lord", "Time_Lord").split()
            d["subtypes"] = [s.replace("_", " ") for s in subs]
            if "Attraction" in subs:
                d["lights"] = attractions.lights(card)
        if "battle" in types:
            if not str(card.get("defense", "")).isdigit():
                raise Unsupported("defense: X")
            d["defense"] = int(card["defense"])
        if card.get("color_indicator"):
            d["colors"] = card["color_indicator"]
        elif not cost and "land" not in types and layout != "flip":
            d["colors"] = card.get("colors", [])
        # A Spacecraft has them only once it is a creature.
        if "creature" in types or "power" in card and "Spacecraft" not in d.get("subtypes", []):
            if "creature" not in types and not {"Vehicle", "Spacecraft"} & set(d.get("subtypes", [])):
                raise Unsupported("subtype: " + right)
            star = "*" in card["power"] + card["toughness"]
            self.printed = (card["power"], card["toughness"]) if star else None
            if star and not re.search(r"'s power and toughness are each equal to|'s (?:power|toughness) is equal to|^As (?:this creature|~) enters\b", card["oracle_text"], re.M) \
                    and card["name"] not in by_hand.CARDS:
                raise Unsupported("star power: " + card["power"] + "/" + card["toughness"])
            num = lambda x: int((re.findall(r"\d+", x) or ["0"])[0]) if "*" in x else int(x)  # "1+*", "*+1", "7-*"
            try:
                d["power"], d["toughness"] = num(card["power"]), num(card["toughness"])
            except ValueError:
                raise Unsupported("star power: " + card["power"] + "/" + card["toughness"])
        loyal = []
        if "planeswalker" in types:
            # The other side of some planeswalkers has no number of its own.
            if card.get("loyalty") is not None:
                if card["loyalty"] == "X":
                    d["loyalty"] = 0
                    loyal.append({"enters_with": {"counters": [["loyalty", "x"]]}})
                elif str(card["loyalty"]).isdigit():
                    d["loyalty"] = int(card["loyalty"])
                else:
                    raise Unsupported(f"loyalty: {card['loyalty']}")
        d["keywords"], d["abilities"] = [], loyal
        words.INSTANT = "instant" in types or "sorcery" in types
        # Modes belong to the line before them.
        lines = []
        for x in clean(card):
            if x == "Aftermath" and layout == "split" and side == 1:
                continue  # The layout says it.
            if lines and re.match(r"~'s toughness is equal to ", x) and re.match(r"~'s power is equal to [^.]+\.$", lines[-1]):
                lines[-1] = lines[-1][:-1] + " and " + x
                continue
            row = chance.ROW.match(x) and "Station" not in lines
            if (re.match(r"[\u2022+] |(?:\{P\})+ \u2014 ", x) or row) and lines:
                lines[-1] += "\n" + x
            else:
                lines.append(x)
        problems = []
        if "instant" in types or "sorcery" in types:
            self.spell(lines, d, problems)
        else:
            for x in levels.read(self, lines, card, d, types[0], problems):
                self.links(x, lines)
                hand = by_hand.find(d["name"], x)
                try:
                    if hand is not None:
                        by_hand.abilities(self, hand, d, types[0])
                    else:
                        self.line(x, d, types[0])
                except Unsupported as e:
                    problems.append(e)
        if problems:
            raise Problems(problems)
        self.supports = any(re.search(r"\bsupport (?:\d|X)", x) for x in lines)
        self.finish(d)
        if self.notes:
            d["as_cast"] = self.notes
        if ("Aura" in d.get("subtypes", [])) != any(k in d for k in ("enchant", "enchant_player", "enchant_card")):
            raise Unsupported("enchant: missing")
        for k in ("keywords", "abilities"):
            if not d[k]:
                del d[k]
        return d

    def spell(self, lines, d, problems):
        """What an instant or sorcery does."""
        rest, given = [], []
        for x in lines:
            try:
                hand = by_hand.find(d["name"], x)
                if isinstance(hand, list):
                    by_hand.abilities(self, hand, d, "spell")
                    continue
                if hand is not None:
                    by_hand.abilities(self, [{"card": hand.get("card", {})}], d, "spell")
                    given.append((hand, x))
                    continue
                if self.keyword_line(x, d) or self.special(x, d, "spell"):
                    continue
                if re.fullmatch(r"~ can't be countered\.?", x):
                    d["abilities"].append({"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}]}})
                    continue
            except Unsupported as e:
                problems.append(e)
                continue
            if RULE_WORD.match(x):
                problems.append(Unsupported("keyword: " + x))
                continue
            if re.match(r"when you (?:cast|cycle|discard) ~|(?:when(?:ever)?|at the beginning of) .*~ from your graveyard", x, re.I):
                try:
                    d["abilities"] += self.triggered(x)
                except Unsupported as e:
                    problems.append(e)
                continue
            try:
                x, own = prices.of_spell(ABILITY_WORD.sub("", x), self)
            except Unsupported as e:
                problems.append(e)
                continue
            d["abilities"] += own
            if x:
                rest.append(x)

        def text(change, other=True):
            c = self.ctx(spell=True)
            costs.given(d.get("additional_costs", []), c)
            if given:
                if rest:
                    raise Unsupported("by hand: not all of the text")
                # Another text, such as that of overload, has its own definition.
                bodies = [by_hand.find(d["name"], change(x)) if other else b for b, x in given]
                if None in bodies:
                    raise Unsupported("by hand: not for the other text")
                return by_hand.body(self, bodies)
            if not rest and "cascade" in d["keywords"]:
                return {"effects": []}
            if not rest:
                raise Unsupported("effect: none")
            b = self.paragraphs([change(x) for x in rest], c)
            if c.has_x and "X" not in d.get("cost", "") and not costs.has_x(d.get("additional_costs", [])):
                raise Unsupported("X without a cost")
            return b
        try:
            d["spell"] = text(lambda t: re.sub(r"[\[\]]", "", t), other=False)
            if self.gift:
                d["spell"].setdefault("effects", [])[:0] = self.gift
            if "ascend" in d["keywords"]:
                d["keywords"].remove("ascend")
                d["spell"]["effects"].insert(0, titles.ASCEND)
            for name, cost, change in self.other_texts:
                keywords.way(d, name, cost, spell=text(change))
        except Unsupported as e:
            problems.append(e)

    def paragraphs(self, lines, c):
        """The text of a spell, which may have modes in the middle."""
        n = [i for i, x in enumerate(lines) if "\n" in x]
        if not n:
            return self.do(" ".join(lines), c)
        if n[0] != len(lines) - 1:
            raise Unsupported("modes: with other text")
        return self.do(" ".join(lines), c)

    def finish(self, d):
        """What some keywords add at the end."""
        if {"Aura", "Equipment"} & set(d.get("subtypes", [])) and "creature" not in d["types"]:
            # "Other creatures you control get -1/-1": others than the one that has it.
            d["abilities"] = [a if self.supports else than(a, {"not": "host"}, creatures) for a in d["abilities"]]
        if "spell" in d and than(d["spell"], None, lambda f: re.search('"type": "(?:creature|land)"', json.dumps(f))) != d["spell"]:
            raise Unsupported("other than what: " + json.dumps(d["spell"])[:300])
        def spell_effects():
            if "modes" in d["spell"]:
                raise Unsupported("keyword: with modes")
            return d["spell"]
        if any("entwine" in k for k in d["keywords"] if isinstance(k, dict)):
            b = d["spell"]
            n = b.get("choose", 1)
            if "modes" not in b or not isinstance(n, int) or "at_least" in b:
                raise Unsupported("keyword: entwine")
            b["choose"] = {"if": {"is": {"paid": "entwine"}, "then": len(b["modes"]), "else": n}}
        if any("splice" in k for k in d["keywords"] if isinstance(k, dict)):
            spell_effects()
        if self.escalate:
            if "modes" not in d["spell"]:
                raise Unsupported("keyword: escalate")
            d["spell"]["escalate"] = self.escalate
        if self.awaken:
            n, cost = self.awaken
            b = json.loads(json.dumps(spell_effects()))
            targets = b.setdefault("targets", [])
            targets.append({"what": {"permanent": {"all": [{"type": "land"}, {"controller": "you"}]}}})
            land = {"target": len(targets) - 1}
            b["effects"] += [keywords.counters(land, n), {"modify": {"what": land, "until": "forever", "gives": [
                {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"add_keyword": "haste"}, {"set_pt": [0, 0]}]}}]
            keywords.way(d, "awaken", cost, spell=b)
        merging.other_places(self, d)
        if self.flash_at is not None:
            itself.with_target(d, self.flash_at)
        if self.backup:
            effects, a, k = self.backup
            gives = [{"add_keyword": x} for x in d["keywords"][k:]] + [{"add_ability": x} for x in d["abilities"][a:]]
            if not gives:
                raise Unsupported("keyword: backup")
            other = {"not": {"matches": [{"target": 0}, "this"]}}
            effects.append({"if": {"is": other, "then": [{"modify": {"what": {"target": 0}, "gives": gives}}]}})


def than(x, which, fits=lambda f: True):
    """ "Other" in the filters of this definition: other than what."""
    if isinstance(x, list):
        return [than(y, which, fits) for y in x]
    if not isinstance(x, dict):
        return x
    return {k: [which if y == "other" else than(y, which, fits) for y in v] if k == "all" and isinstance(v, list) and "other" in v and fits(x)
            else v if k in ("add_ability", "casts_spell") else than(v, which, fits) for k, v in x.items()}


def creatures(f):
    return '"creature"' in json.dumps(f) and not re.search('"(?:artifact|enchantment|Aura|Equipment)"', json.dumps(f))


# Triggers of something that attacks a player.
ATTACKING = ("attacks", "attacks_alone", "unblocked", "becomes_blocked")
ATTACKED = {"matches": ["this", {"this_turn": {"attacks": "any"}}]}


class Limits:
    """ "Activate only during your turn and only once each turn." """

    def __init__(self, text):
        self.found = []
        text, _, modes = text.partition("\n")
        self.modes = "\n" + modes if modes else ""
        self.by = None
        while True:
            text = re.sub(r"(?<=\. )You can't activate this ability during combat(?=\.$)", "Activate only not during combat", text)
            m = re.search(r"(?:^|\.? )(activate only [^.]+|activate no more than [^.]+)\.$", text, re.I)
            if not m:
                m = windows.USERS.search(text)
                if not m:
                    break
                self.by = windows.users(m)
                if m["rest"]:
                    self.found.append("activate only " + m["rest"].lower())
            else:
                self.found.append(m[1].lower())
            text = text[:m.start()].rstrip(".") + "."
        self.text = text + self.modes
        if re.search(r"(?<!as you )(?<!spent to )\bactivate (?:only|this)|may activate this", text, re.I):
            raise Unsupported("activation limit: " + text[text.lower().index("activate"):])

    def fields(self, c):
        out, conds = {}, []
        if self.by:
            out["by"] = self.by
        for whole in self.found:
            m = re.fullmatch(r"activate no more than (twice|three times) each turn", whole)
            if m:
                out["times_per_turn"] = {"twice": 2, "three times": 3}[m[1]]
                continue
            rest = whole[len("activate only "):]
            for part in re.split(r",? and only |, and | and (?=during|if|once|as)", rest):
                part = part.strip()
                if part == "as a sorcery":
                    out["sorcery_speed"] = True
                elif part == "as an instant":
                    out["instant_speed"] = True
                elif part == "once each turn":
                    out["once_per_turn"] = True
                elif part == "once":
                    out["only_once"] = True
                else:
                    conds += windows.window(part, c)
        if conds:
            out["if"] = all_of(conds)
        return out


def both(a, b):
    return a if b is None else {"all": [a, b]}


class Problems(Exception):
    pass


def convert(cards, melds=()):
    conv = Converter()
    conv.tokens.melded = {c["name"]: merging.result(conv, c) for c in melds}
    done, failed = {}, {}
    for card in cards:
        before = dict(conv.tokens.defs)
        try:
            done[card["name"]] = conv.card(card)
        except (Unsupported, Problems) as e:
            conv.tokens.defs = before
            failed[card["name"]] = [str(x) for x in e.args[0]] if isinstance(e, Problems) else [str(e)]
    return done, failed, conv.tokens.defs


def sheets(cards):
    """Sheets of stickers. An ability sticker is read as if it was all that a
    creature says."""
    from describe import describe
    conv, done, failed = Converter(), {}, {}

    def read(text, name):
        try:
            return understood(text, name)
        except Problems as e:
            raise Unsupported("; ".join(str(x) for x in e.args[0]))

    def understood(text, name):
        d = conv.card({"name": name, "layout": "normal", "mana_cost": "{0}", "type_line": "Creature", "power": "0",
                       "toughness": "0", "oracle_text": text})
        gives = [{"add_keyword": k} for k in d.pop("keywords", [])] + [{"add_ability": a} for a in d.pop("abilities", [])]
        more = set(d) - {"name", "cost", "types", "power", "toughness"}
        if more or not gives:
            raise Unsupported(f"sticker with {more}: {text}")
        return gives, describe({"name": "", "types": ["creature"], "keywords": [g["add_keyword"] for g in gives if "add_keyword" in g],
                                "abilities": [g["add_ability"] for g in gives if "add_ability" in g]})
    for card in cards:
        try:
            done[card["name"]] = stickers.sheet(card, read)
        except Unsupported as e:
            failed[card["name"]] = [str(e)]
    return done, failed, conv.tokens.defs


def melded(card):
    """The big backs of two cards are in the list as if they were cards."""
    return card["layout"] == "meld" and not card["mana_cost"] and "Land" not in card["type_line"]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("cards", help="JSON list of cards in Scryfall's format")
    ap.add_argument("--out", type=pathlib.Path, help="folder for the definitions")
    ap.add_argument("--stickers", help="the same for sheets of stickers")
    ap.add_argument("--failed", type=pathlib.Path, help="write what was not understood to this file")
    a = ap.parse_args()
    cards = json.load(open(a.cards))
    learn_subtypes(cards)
    melds, cards = [c for c in cards if melded(c)], [c for c in cards if not melded(c)]
    done, failed, tokens = convert(cards, melds)
    print(f"{len(done)} of {len(cards)} cards, {len(tokens)} tokens")
    sticky = {}
    if a.stickers:
        all_sheets = json.load(open(a.stickers))
        sticky, no, more = sheets(all_sheets)
        failed.update(no)
        tokens.update(more)
        print(f"{len(sticky)} of {len(all_sheets)} sheets of stickers")
    if a.failed:
        a.failed.write_text(json.dumps(failed, indent=0, ensure_ascii=False))
    if a.out:
        import output
        conv = Converter()
        below = list(dungeons.cards(conv))
        tokens.update(conv.tokens.defs)
        output.write(a.out, cards, done, tokens, sticky, below)


if __name__ == "__main__":
    main()
