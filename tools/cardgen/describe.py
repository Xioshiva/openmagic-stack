"""Describes a definition in our own words. The printed text is never used, so
the description also shows what the converter really understood."""
import ast
import re

import settled
import words

COLOR = {"W": "white", "U": "blue", "B": "black", "R": "red", "G": "green"}


BASIC = {"Plains": "{W}", "Island": "{U}", "Swamp": "{B}", "Mountain": "{R}", "Forest": "{G}"}


def say(x):
    return str(x).replace("_", " ")


def only(d):
    return next(iter(d.items()))


def token_words(t):
    """The name of a token is what it is. Some of its keywords need words."""
    out, at = "", 0
    for m in re.finditer(r"\b([a-z_]+)-(?=\{'|\[)", t):
        if m.start() < at:
            continue
        depth, end = 0, m.end()
        while end < len(t):
            depth += (t[end] in "{[") - (t[end] in "}]")
            end += 1
            if not depth:
                break
        out += t[at:m.start()] + keyword({m[1]: ast.literal_eval(t[m.end():end])})
        at = end
    return re.sub(r" #\d+$", "", out + t[at:])


def join(parts, word="and"):
    parts = [p for p in parts if p]
    return parts[0] if len(parts) == 1 else ", ".join(parts[:-1]) + f" {word} " + parts[-1] if parts else ""


def keyword(k):
    if k == "any_number_in_deck":
        return "a deck can have any number of these"
    if isinstance(k, str):
        return say(k)
    name, v = only(k)
    if name in ("protection", "hexproof_from"):
        return f"{name.split('_')[0]} from {noun(v)}"
    if name == "bands_with_other":
        return f"bands with other {noun(v)}"
    if name in ("affinity", "champion", "partner_with"):
        return f"{say(name)}{' for' * (name == 'affinity')} {noun(v)}"
    if name == "offering":
        return f"offering of {noun(v)}"
    if name == "number_in_deck":
        return f"a deck can have {v} of these"
    if name == "landwalk" and v == {"chosen": "land_type"}:
        return "landwalk of the chosen type"
    if name == "landwalk":
        return v["subtype"] + "walk" if set(v) == {"subtype"} else f"{noun(v)}walk"
    if name == "emerge_from":
        return f"emerge from {noun(v['filter'])} {cost(v['cost'])}"
    if name == "devour":
        return f"devour {v['number']} of {noun(v['filter'])}"
    if name == "splice":
        return f"splice onto {spells(v['filter'], '')} for {cost(v['cost'])}"
    if any(e["name"] == name and e.get("takes") == ["number"] for e in words.NAMED.values()) and not isinstance(v, int):
        return f"{say(name)} X, where X is {PLAIN.val(v)}"
    if isinstance(v, dict) and set(v) == {"number", "cost"}:
        return f"{say(name)} {v['number']} for {cost(v['cost'])}"
    return f"{say(name)} {v if isinstance(v, int) else cost(v)}"


ZONE = {"graveyard": "the graveyard", "exile": "exile", "hand": "the hand", "library": "the library", "battlefield": "the battlefield",
        "stack": "the stack", "command": "the command zone", "outside": "outside the game"}


OUTLAW = {"any_of": [{"subtype": t} for t in ("Assassin", "Mercenary", "Pirate", "Rogue", "Warlock")]}


def plain_verb(t):
    """ "visits an Attraction" after "you"."""
    verb, *rest = t.split(" ", 1)
    for end, instead in (("ies", "y"), ("ches", "ch"), ("shes", "sh"), ("sses", "ss"), ("s", "")):
        if verb.endswith(end):
            verb = verb[:-len(end)] + instead
            break
    return " ".join([verb, *rest])


def untargetable(v):
    what = {"spells": "spells", "abilities": "abilities", "spells_and_activated": "spells or activated abilities"}.get(v.get("only"), "spells or abilities")
    what += f" ({noun(v['from'])})" if "from" in v else ""
    what += f" that can target only {noun(v['aimed_only_at'])}" if "aimed_only_at" in v else ""
    return f"can't be the target of {what}" + {"opponent": " from opponents", "you": " of yours"}.get(v.get("by"), "")


def noun(f, one=False):
    """A filter as words."""
    pre, main, post = [], [], []

    def add(f):
        if f == "any":
            return
        if isinstance(f, str):
            {"this": lambda: main.append("this"), "host": lambda: main.append("attached permanent"),
             "giver": lambda: main.append("giver of this ability"),
             "token": lambda: main.append("token"), "has_counters": lambda: post.append("with counters"), "has_mana_ability": lambda: post.append("with a mana ability"),
             "attached_to_own": lambda: main.append("own"),
             "exiled_with_this": lambda: post.append("exiled with this"),
             "outside_identity": lambda: pre.append("(other colors than in your commander's identity)"),
             "was_exiled_with_this": lambda: post.append("that was exiled with this"),
             "created_with_this": lambda: post.append("that this created"),
             "has_dealt_damage": lambda: post.append("that has dealt damage"),
             "has_dealt_combat_damage": lambda: post.append("that has dealt combat damage"),
             "had_to_attack": lambda: post.append("that attacks because something made it"),
             "newly_controlled": lambda: post.append("that came under its controller's control since their last turn began"),
             "could_attack": lambda: post.append("that could have attacked this turn"),
             "has_other_ability": lambda: post.append("with an activated ability that is no mana ability"),
             "began_untapped": lambda: post.append("that was untapped as this turn began"),
             "noted": lambda: post.append("remembered by this"),
             "single_target": lambda: post.append("with a single target"),
             "with_targets": lambda: post.append("with a target"),
             "modal": lambda: post.append("with modes"),
             "no_abilities": lambda: post.append("with no abilities"),
             "has_adventure": lambda: post.append("with an Adventure"),
             "x_in_cost": lambda: post.append("with {X} in its mana cost"),
             "has_tap_ability": lambda: post.append("with an activated ability that taps it"),
             "has_locked_door": lambda: post.append("with a locked door"),
             "on_battlefield": lambda: post.append("on the battlefield")}.get(f, lambda: pre.append(f.replace("_", "-")))()
            return
        if f == OUTLAW:
            main.append("outlaw")
            return
        if f == {"all": [{"has_counter": "time"}, {"has_keyword": "suspend"}]}:
            pre.append("suspended")
            return
        k, v = only(f)
        if f == {"is": {"partner_of": "this"}}:
            post.append("paired with it")
        elif k == "all" and v[:1] == [{"is": "picked"}]:
            add(v[0])
            kind = re.sub(r"\b(permanent|object)\b", "source", noun({"all": v[1:]}))
            post.append(f"(if it is still a{'n' if kind[0] in 'aeiou' else ''} {kind})")
        elif k == "all":
            exact = [x["mana_value_at_most"] for x in v if isinstance(x, dict) and "mana_value_at_most" in x]
            exact = [n for n in exact if {"mana_value_at_least": n} in v]
            for x in v:
                if isinstance(x, dict) and x.get("mana_value_at_least") in exact:
                    continue
                if isinstance(x, dict) and x.get("mana_value_at_most") in exact:
                    post.append(f"with mana value {NOW.val(x['mana_value_at_most'])}")
                    continue
                add(x)
        elif k == "any_of":
            if "color" in str(v) and all(isinstance(x, dict) and len(x.get("all", [])) == 5 for x in v):
                pre.append(f"{sum('color' in x for x in v[0]['all'])}-coloured")
            elif len(v) == 10 and "color" in str(v):
                pre.append("multicoloured")
            elif len(v) > 20 and all(isinstance(x, dict) and "named" in x for x in v):
                post.append(f"with one of {len(v)} names ({', '.join(x['named'] for x in v[:3])}...)")
            elif len(v) == 6 and all(isinstance(x, dict) and "type" in x for x in v):
                main.append("permanent")
            else:
                main.append("(" + join([noun(x) for x in v], "or") + ")")
        elif k == "targets_only":
            post.append("that targets only one " + Say([]).kind(v).replace("target ", ""))
        elif k == "ability_called":
            pre.append(v.replace("_", " "))
        elif k == "targets":
            post.append("that targets " + ("you" if v == {"player": "you"} else Say([]).kind(v).replace("target ", "")))
        elif k in ("type", "subtype"):
            main.append(v)
        elif k == "supertype":
            pre.append(v)
        elif k == "stickered":
            post.append("with a" + ("n" if (v or "")[:1] == "a" else "") + f" {v.replace('_', ' ') + ' ' if v else ''}sticker")
        elif k == "card_type":
            main.append(v + " card itself")
        elif k == "color":
            pre.append(COLOR[v])
        elif k == "odd":
            post.append(f"with an odd {say(v)}")
        elif k == "not":
            if isinstance(v, dict) and "odd" in v:
                post.append(f"with an even {say(v['odd'])}")
            elif isinstance(v, str):
                pre.append("non-" + v)
            elif only(v)[0] in ("type", "subtype", "supertype"):
                pre.append("non-" + only(v)[1])
            elif only(v)[0] == "color":
                pre.append("non-" + COLOR[only(v)[1]])
            else:
                post.append("not " + noun(v))
        elif k == "marked":
            pre.append(v)
        elif k == "controller":
            post.append({"you": "you control", "opponent": "opponents control"}.get(v, ""))
        elif k == "activated_at_least":
            post.append(f"with {v} or more activated abilities")
        elif k == "exiled_by":
            post.append({"you": "exiled by you", "opponent": "exiled by opponents"}.get(v, ""))
        elif k == "owner":
            post.append({"you": "you own", "opponent": "opponents own"}.get(v, ""))
        elif k == "keyword":
            post.append("with " + keyword(v))
        elif k == "keeps":
            post.append(f"(this doesn't remove {noun(v)})")
        elif k == "has_counter":
            post.append(f"with a {v} counter")
        elif k in ("blocks", "blocked_by"):
            post.append(f"blocking {NOW.sel(v)}" if k == "blocks" else f"that {NOW.sel(v)} blocks")
        elif k == "banded_with":
            post.append(f"in a band with {NOW.sel(v)}")
        elif k == "attached_to":
            post.append(f"attached to {NOW.sel(v)}")
        elif k == "under":
            n = v.get("at_least", 1)
            post.append(f"directly under {noun(v['what'])} card" if v.get("directly") else f"with {n} or more {noun(v['what'])} card{'s' * (n != 1)} above it")
        elif k == "was":
            post.append(f"that is or was {NOW.sel(v)}")
        elif k == "could_be_target_of":
            post.append(f"that {PLAIN.sel(v)} could target")
        elif k == "could_enchant":
            post.append(f"that could enchant {NOW.sel(v)}")
        elif k == "enchantable_by":
            post.append(f"that {NOW.sel(v)} could enchant")
        elif k == "has_attached":
            post.append(f"with {noun(v)} attached")
        elif k == "controlled_by":
            post.append(f"that {NOW.sel(v)} controls")
        elif k == "owned_by":
            post.append(f"that {NOW.sel(v)} owns")
        elif k == "shares":
            post.append(f"that shares a {say(v['what'])} with {'another of ' if v.get('another') else ''}{NOW.sel(v['with'])}")
        elif k == "in_zone":
            post.append(f"in {ZONE[v]}")
        elif k == "attacking_player" and v == "each_player":
            post.append("attacking a player")
        elif k in ("attacking_player", "attacking_near") and isinstance(v, dict):
            post.append(f"{say(k)} {NOW.sel(v)}")
        elif k == "attacking_a":
            post.append(f"attacking {noun(v)}")
        elif k == "protected_by":
            post.append(f"that {NOW.sel(v)} protects")
        elif k == "named":
            post.append(f"named {v}")
        elif k == "is":
            main.append({"last": "that permanent", "picked": "the chosen permanent"}.get(str(v)) or NOW.sel(v))
        elif k == "mana_costs":
            post.append(f"with mana cost {join(v, 'or')}")
        elif k == "where":
            post.append("where " + re.sub(r"\bthey\b", "it", PLAIN.cond(v)))
        elif k == "this_turn":
            post.append(f"about which \"{when(v)}\" was true this turn")
        elif k.endswith("at_least"):
            post.append(f"with {say(k[:-9])} {NOW.val(v)} or more")
        elif k.endswith("at_most"):
            post.append(f"with {say(k[:-8])} {NOW.val(v)} or less")
        elif k == "cast_from":
            post.append("cast from " + ("elsewhere than the hand" if len(v) > 2 and "hand" not in v else join([ZONE.get(z, z) for z in v], "or")))
        elif k == "has_enchant":
            post.append(f"that says it enchants {noun(v)}")
        elif k == "could_produce":
            post.append("that could produce {%s}" % v)
        elif k == "drafted":
            post.append({"name": "with a name that you noted", "creature_type": "with a creature type that you noted", "color": "with a color that you noted",
                         "exiled": "that you exiled before the game"}[v["by"]] + f" for cards named {v['with']}")
        elif k == "first_each_turn":
            post.append(f"(the first {noun(v)} spell of the turn)")
        elif k == "cast_as_number":
            post.append(f"cast as number {v} this turn")
        elif k == "may_be_cast":
            pre.append({"foretell": "foretold", "plot": "plotted"}.get(v) or f"[may be cast by {v}]")
        elif k == "has_keyword":
            post.append("with " + say(v))
        elif k == "chosen":
            post.append({"player": "that the chosen player controls", "number": "with the chosen mana value"}.get(v, f"with the chosen {say(v)}"))
        else:
            post.append(f"{say(k)} {v}")
    add(f)
    # "Goblin creature", not "creature Goblin".
    main.sort(key=lambda w: w.islower() and not w.startswith("("))
    return " ".join(pre + (main or ["object" if post or pre else "anything"]) + post)


# Effects that hold a selector instead of fields.
OBJECT = {"destroy", "exile", "tap", "untap", "regenerate", "counter", "return_to_hand", "shuffle_into_library", "scry", "surveil",
          "sacrifice_objects", "new_targets", "lose_game", "extra_turn", "damage_divided", "look_at", "reveal", "discard_cards", "shuffle", "put_into_graveyard", "exile_until_leaves", "skip_turn"}


# Effects that hold other effects.
NESTED = {"repeat", "may", "if", "pay", "later", "when_you_do", "flip_coins", "roll_dice", "for_each"}


class Say:
    def __init__(self, targets):
        self.targets = targets

    def kind(self, w):
        if w == "any_target":
            return "any target"
        k, v = only(w)
        if k == "permanent":
            return "target " + (noun(v) if v != "any" else "permanent")
        if k == "player":
            return "target opponent" if v == "opponent" else "target player"
        if k == "spell":
            return "target " + ("" if v == "any" else noun(v).replace("object", "").strip() + " ") + "spell"
        if k == "ability":
            # "Triggered ability you control of a colorless permanent": the first ones are about the ability itself.
            parts = v["all"] if isinstance(v, dict) and "all" in v else [v]
            own = [f for f in parts if f in ("activated_ability", "triggered_ability", "single_target", "with_targets") or isinstance(f, dict) and ({"controller", "targets_only", "targets"} & set(f) or f == {"not": {"controller": "you"}})]
            of = [f for f in parts if f not in own and f != "any"]
            kind_ = next((f.replace("_", " ") for f in own if str(f).endswith("_ability")), "ability")
            rest = noun({"all": [f for f in own if not str(f).endswith("_ability")]}).replace("object", "").replace("anything", "").strip()
            return f"target {kind_}" + (f" {rest}" if rest else "") + (f" of {noun({'all': of})}" if of else "")
        if k == "any_of":
            return join([self.kind(x) for x in v], "or")
        if k == "player_who":
            who, more = v["one_of"], ""
            if isinstance(who, dict) and "players_who" in who:
                who, cond = who["players_who"]
                more = f" for whom {self.cond(cond)}" + (" at first" if v.get("at_first") else "")
            if isinstance(who, dict) and "except" in who:
                who, but = who["except"]
                more = f" other than {self.sel(but)}{more}"
            if isinstance(who, dict):
                return f"target one of {self.sel(who)}{more}"
            return "target " + {"each_opponent": "opponent", "each_player": "player"}[who] + more
        return f"target {noun(v['filter']).replace('object', '').replace('anything', '').strip()} card in {'a ' if v['zone'] == 'graveyard' else ''}{v['zone']}"

    def target(self, i):
        t = self.targets[i]
        lo, hi = (settled.chosen(t.get(k, 1)) for k in ("min", "max"))
        n = self.kind(t["what"])
        if t["what"] == "any_target" and hi != 1:
            n = "targets"
        if t.get("another"):
            n = "another " + n
        if (lo, hi) != (1, 1):
            a, b = self.val(lo), self.val(hi)
            n = ("any number of " if a == "0" and b == "99" else f"up to {b} " if a == "0" else f"{b} " if a == b else f"{a} to {b} ") + n
        for k, x in t.get("limit", {}).items():
            n += self.limit(k, x)
        if t.get("chosen_by"):
            by = self.sel(t["chosen_by"])
            n += " chosen by " + {"each opponent": "an opponent"}.get(by, by)
        if t.get("random"):
            n += " chosen at random"
        if t.get("at_first"):
            n += f" (as it is chosen, it has to be {noun(t['at_first'])})"
        return " ".join(n.split())

    def sel(self, s):
        if isinstance(s, str):
            return {"this": "this", "that": "that object", "that_player": "that player", "last": "it", "last_noted": "what this remembered last", "all_noted": "everything that this remembered", "host": "the attached permanent",
                    "giver": "the giver of this ability", "aimed": "the permanent in question",
                    "you": "you", "each_opponent": "each opponent", "each_player": "each player", "paid": "what was given up",
                    "damaged": "what was dealt damage this way", "drawn": "the cards drawn this way", "chosen_player": "the chosen player", "enchanted_player": "enchanted player", "your_commanders": "your commander", "picked": "what was chosen",
                    "those": "all of those", "those_players": "all of those players", "convoked": "each creature that convoked it", "promised": "whoever was promised the gift",
                    "rest": "the rest", "dug": "all of these cards", "attacked_players": "each player you attacked", "searched": "each player who searched",
                    "moved": "what this took away", "affected": "whoever this affected", "last_noted": "the last chosen card", "agreed": "each player who did it", "whom": "they",
                    "voted": "each one with votes", "most_voted": "each one with the most votes or tied for most votes",
                    "voted_as_you": "each opponent who voted for a choice that you voted for",
                    "voted_differently": "each opponent who voted for a choice that you did not vote for"}[s]
        k, v = only(s)
        if s == words.FROM_NEXT:
            return "each opponent in turn order"
        if s == words.NEXT_THEN_YOU:
            return "each player in turn order (you last)"
        if k == "starting_with":
            return "each player, starting with " + self.sel(v)
        if k in ("left_of", "right_of"):
            return f"the player to the {k[:-3]} of {self.sel(v)}"
        if k == "target":
            return self.target(v) if v < len(self.targets) else "that target"
        if k == "each":
            return "each " + noun(v)
        if k in ("controller_of", "owner_of"):
            return f"the {k[:-3]} of {self.sel(v)}"
        if k == "voters_of_number":
            return f"each player who chose {self.val(v)}"
        if k == "attached_to":
            return f"each Aura and Equipment that is or was attached to {self.sel(v)}"
        if k == "became":
            return f"what {self.sel(v)} became"
        if k == "newest":
            return f"the last of {self.sel(v)}"
        if k == "voters":
            return f"each player who voted for {v}, once for each vote"
        if k == "targets_of":
            return f"what {self.sel(v)} targets"
        if k == "moved_to":
            return f"what went to the {v} this way"
        if k == "now":
            return f"{self.sel(v)} (as of now)"
        if k == "attacked_by":
            return f"what {self.sel(v)} attacks"
        if k == "defending":
            return "the defending player" if v == "this" else f"the player {self.sel(v)} attacks"
        if k == "cards_in":
            f = "" if v.get("filter", "any") == "any" else noun(v["filter"]) + " "
            if v["zone"] == "outside":
                return f"the {f}cards {'they own' if v['who'] != 'you' else 'you own'} from outside the game"
            if v["zone"] == "battlefield":
                return f"each {f or 'permanent '}that {self.sel(v['who'])} controls"
            return f"the {f}cards in {self.whose(v['who'])} {v['zone']}"
        if k == "together":
            return join([self.sel(x) for x in v], "and")
        if k == "except":
            return f"{self.sel(v[0])} except {self.sel(v[1])}"
        if k == "players_who" and v == ["each_player", {"turn_of": "whom"}]:
            return "the player whose turn it is"
        if k == "players_who" and v == ["each_player", {"has_title": {"who": "whom", "title": "monarch"}}]:
            return "the monarch"
        if k == "players_who":
            return f"{self.sel(v[0])} for whom {self.cond(v[1])}"
        if k == "noted_players":
            return f"each player you noted for cards named {v}"
        if k == "hurt_by":
            return f"everyone that {self.sel(v)} dealt damage to this game"
        if k == "partner_of":
            return f"the creature paired with {self.sel(v)}"
        if k == "among":
            return f"each {noun(v['what'])} among {self.sel(v['those'])}"
        if k == "on_stack":
            return "each " + self.kind(v).replace("target ", "")
        if k in ("top_cards", "bottom_cards"):
            n = self.val(v.get("count", 1))
            return f"the {k.split('_')[0]} {'card' if n == '1' else n + ' cards'} of {self.whose(v.get('who', 'you'))} library"
        if k == "objects_of":
            return f'everything about which "{when(v)}" was true this turn'
        if k == "shared_card_type":
            return f"a card type that two of {self.sel(v)} share"
        if k == "last_of":
            return f'the last one about which "{when(v)}" was true this turn'
        if k == "spliced_onto":
            return f"the cards spliced onto {self.sel(v)}"
        if k == "top_of_graveyard":
            n, what = self.val(v.get("count", 1)), noun(v.get("what", "any"))
            what = "" if what == "anything" else what + " "
            side = "bottom" if v.get("bottom") else "top"
            return f"the {side} {what}{'card' if n == '1' else n + ' cards'} of {self.whose(v.get('who', 'you'))} graveyard"
        return say(s)

    def while_defending(self, f):
        """What can't block, when that depends on what the defending player has:
        "can't be blocked as long as the defending player controls an artifact" """
        parts = f["not"] if isinstance(f, dict) and "not" in f else None
        parts = parts["all"] if isinstance(parts, dict) and "all" in parts else [parts]
        whose = [p["controlled_by"] for p in parts if isinstance(p, dict) and "controlled_by" in p]
        if len(whose) != 1 or not isinstance(whose[0], dict) or "players_who" not in whose[0]:
            return None
        them, is_ = whose[0]["players_who"]
        if them != "each_player" or "at_least" not in is_:
            return None
        (what, n), rest = is_["at_least"], [p for p in parts if "controlled_by" not in p]
        by = f" by {noun({'all': rest})}" if rest else ""
        if "player_counters" in what:
            has = f"has {n} or more {what['player_counters']['kind']} counters"
        elif "cards_in" in what.get("count_sel", ()):
            has = f"controls at least {n} {noun(what['count_sel']['cards_in']['filter'])}"
        else:
            return None
        return f"can't be blocked{by} as long as the defending player {has}"

    def limit(self, k, x):
        """What a set of things has to be like together."""
        if k == "total":
            return f" with total {say(x['of'])} {self.val(x['at_most'])} or less"
        if k == "each_of":
            return ", one for each of these: " + ", ".join(noun(y) for y in x)
        return f" with different {say(x)}s" if k == "different" else f" that share a {say(x)}"

    def whose(self, s):
        """ "your", "target player's" """
        who = self.sel(s)
        return {"you": "your", "they": "their"}.get(who, who + "'s")

    def pick(self, v):
        """What is chosen without a target."""
        who = "" if v.get("who", "you") == "you" else self.sel(v["who"]) + " "
        what = "" if v.get("what", "any") == "any" else noun(v["what"]) + " "
        if isinstance(v["from"], dict) and "each" in v["from"] and not what:
            what, source = noun(v["from"]["each"]) + " ", ""
        elif isinstance(v["from"], dict) and ("each" in v["from"] or "except" in v["from"]):
            source = "from " + self.sel(v["from"])
        elif v["from"] == "damage_sources":
            what, source = re.sub(r"\b(permanent|object)\b ?", "", what).lstrip(), "source of damage"
            if re.match(r"\(|(with|you|that) ", what):
                what, source = "", f"{source} {what.rstrip()}"
        else:
            what = re.sub(r"\b(permanent|object) ", "card ", what)
            what += "card " if what and "card " not in what else ""
            source = {"last": "of these", "rest": "of the rest"}.get(str(v["from"])) or "from " + self.sel(v["from"])
        n = self.val(v.get("count", 1))
        n = "any number" if v.get("any_number") else "every" if v.get("all") else "as many as possible" if v.get("most") else "up to " + n if v.get("up_to") else n
        verb = "choose" if not v.get("search") else "look for" if v.get("library_optional") else "find"
        if v.get("chosen_by"):
            who = f"for {who}{self.sel(v['chosen_by'])} "
        t = f"{who}{verb} {n} {what}{source}".rstrip() + (" at random" if v.get("random") else "")
        for k, x in v.get("limit", {}).items():
            t += self.limit(k, x)
        return t + (" that nobody has chosen" if v.get("apart") else "") + (" and reveal it" if v.get("reveal") else "")

    def stickers(self, v):
        """How many there are, or what is on them."""
        kind = v["kind"].replace("_", " ") + " " if "kind" in v else ""
        those = f"the {kind}sticker" if v.get("newest") else f"{kind}stickers"
        those += "" if v["on"] == "last" else f" on {self.sel(v['on'])}"
        those += f" with {v['at_least']} letters or more" if "at_least" in v else ""
        those += f" with {v['at_most']} letters or less" if "at_most" in v else ""
        those += " that begin with the chosen letter" if v.get("begins_as_chosen") else ""
        count = v.get("count", "stickers")
        if isinstance(count, dict):
            return f"how often {count['letter']} is on {those}"
        return {"stickers": "the number of ", "vowels": "the number of different vowels on "}.get(count, f"the total {count} of ") + those

    def val(self, v):
        if isinstance(v, int):
            return str(v)
        if isinstance(v, str):
            return {"x": "X", "that_much": "that much", "highest_vote": "the highest number", "lowest_vote": "the lowest number", "chosen_number": "the chosen number", "mana_spent": "the mana spent on it", "players_lost": "the number of players who have lost the game", "snow_spent": "the mana from snow sources spent on it",
                    "colors_spent": "the number of colours of mana spent on it", "rolled": "the result", "highest_roll": "the highest result",
                    "lowest_roll": "the lowest result", "other_roll": "the other result", "different_rolls": "the number of different results",
                    "alike_rolls": "the number of equal results", "even_rolls": "the number of even results", "odd_rolls": "the number of odd results", "counters_removed": "the number of counters taken away", "times_resolved": "how often this ability resolved this turn",
                    "starting_life": "the life total at the start of the game", "identity_colors": "the number of colours in your commanders' colour identity", "attack_power": "the total power of the attackers"}[v]
        k, w = only(v)
        if k == "rolls_of":
            return f"the number of results that are {w}"
        if k == "players_lost":
            return "the number of players who have lost the game"
        if k == "cycled_this_game":
            return f"how many cards named {w} you have cycled this game"
        if k == "draft_number":
            return f"the highest number you noted for cards named {w}"
        if k == "draft_removed":
            what = noun(w["what"]) + " " if "what" in w else ""
            return f"the number of {what}cards you removed from the draft with cards named {w['with']}"
        if k == "removed_for":
            return f"the number of counters removed to activate {self.sel(w)}"
        if k == "alike_stored":
            return f"the number of equal results stored on {self.sel(w)}"
        if k == "count":
            return f"the number of {noun(w)}"
        if k == "count_sel":
            many = {"last": "them", "moved": "them", "those": "them", "affected": "players affected", "agreed": "players who did it"}
            if isinstance(w, dict) and w.get("among", {}).get("those") == "moved":
                return f"the number of {noun(w['among']['what'])} among them"
            return "the number of " + (many.get(w) if isinstance(w, str) and w in many else self.sel(w))
        if k == "done_to":
            return "how much that was" + ("" if w == "affected" else f" for {self.sel(w)}")
        if k == "power_of_two":
            return f"2 to the power of {self.val(w)}"
        if k == "half":
            return f"half of {self.val(w['of'])}, rounded {'up' if w.get('rounded_up') else 'down'}"
        if k == "happened_to":
            return f"{'the total' if w.get('total') else 'how many different ones' if w.get('different') else 'how often'} this turn \"{when(w['what'])}\" for {self.sel(w['who'])}"
        if k == "share":
            of = {3: "a third", 4: "a quarter"}.get(str(w["parts"]) in "34" and w["parts"]) or "a share (1 of " + self.val(w["parts"]) + ")"
            return f"{of} of {self.val(w['of'])}, rounded {'up' if w.get('rounded_up') else 'down'}"
        if k == "added_up":
            return f"what {self.sel(w)} paid" if w != "each_player" else "what all players paid"
        if k == "excess_on":
            return "the excess damage"
        if k == "counted_as_cast":
            return f"{self.val(COUNTED[w])}, when it was cast"
        if k == "votes":
            return f"the number of {w} votes"
        if k == "votes_for":
            return f"the number of votes for {self.sel(w)}"
        if k == "counters_on":
            return f"the number of {w['kind'] + ' ' if 'kind' in w else ''}counters on {self.sel(w['on'])}"
        if k == "player_counters":
            return f"the number of {w['kind'] + ' ' if 'kind' in w else ''}counters of {self.sel(w.get('of', 'you'))}"
        if k == "plus":
            return " plus ".join(self.val(x) for x in w)
        if k == "times":
            return " times ".join(self.val(x) for x in w)
        if k == "happened":
            return f"how often this turn \"{when(w)}\""
        if k == "mana_symbols":
            kinds = " ".join([*(COLOR[c] for c in w.get("colors", [])), *(["Phyrexian"] if w.get("phyrexian") else [])]) or "colored"
            return f"the number of {kinds} mana symbols in the mana cost of {self.sel(w['of'])}"
        if k == "generic_of":
            return f"the generic mana in the mana cost of {self.sel(w)}"
        if k == "stickers":
            return self.stickers(w)
        if k == "unlocked_doors":
            return f"the number of unlocked doors of {noun(w)}"
        if k == "objects_of":
            return f"how many permanents were in \"{when(w)}\" this turn"
        if k == "players_of":
            return f"how many players were in \"{when(w)}\" this turn"
        if k == "total_of":
            return f"the total this turn \"{when(w)}\""
        if k == "devotion":
            return "your devotion to " + join([COLOR[c] for c in w])
        if k == "kinds":
            return f"the number of different {say(w['what'])}s among {self.sel(w['of'])}"
        if k == "unspent_mana_of":
            return f"the unspent {join([COLOR.get(x, 'colorless') for x in w['kinds']])} mana of {self.sel(w.get('who', 'you'))}"
        if k == "unspent_mana":
            return f"the unspent mana of {self.sel(w)}"
        if k in ("highest", "lowest"):
            return f"the {k} of these numbers for {self.sel(w['among'])}: {self.val(w['value'])}"
        if k == "least":
            return f"the least {say(w['what'])} among {self.sel(w['of'])}"
        if k == "alike":
            return f"the most of {self.sel(w['of'])} that share a {say(w['what'])}"
        if k == "greatest":
            return f"the greatest {say(w['what'])} among {self.sel(w['of'])}"
        if k == "tally":
            what = {"dungeons": "how many dungeons {} completed", "dungeon_names": "how many dungeons with different names {} completed", "commander_casts": "how often {} cast a commander from the command zone",
                    "spells_cast": "how many spells {} cast this turn", "ring_temptations": "how often the Ring tempted {}", "speed": "the speed of {}",
                    "turns": "how many turns {} had this game", "extra_turns": "how many extra turns {} had this game"}[w["of"]]
            return what.format(self.sel(w.get("who", "you")))
        if k == "spent_of":
            what = COLOR.get(w["what"], {"C": "colourless", "creature": "creatures'", "snow_of_its_colors": "snow (of its colours)"}.get(w["what"], w["what"]))
            on = "this payment" if w.get("on") == "paid" else self.sel(w["on"]) if "on" in w else "it"
            return f"how much {what} mana was spent on {on}"
        if k == "x_of":
            return f"the X of {self.sel(w)}"
        if k in ("life_paid_for", "sacrificed_for", "modes_chosen", "life_before", "voted_number", "most_of"):
            return {"life_paid_for": "how much life was paid for {}", "sacrificed_for": "how many permanents were sacrificed to pay for {}",
                    "modes_chosen": "how many modes were chosen for {}", "life_before": "the life total that {} had before this",
                    "voted_number": "the number that {} chose", "most_of": "the greatest amount this turn {}"}[k].format(
                        when(w) if k == "most_of" else self.sel(w))
        if k == "would_be_excess":
            return f"how much of {self.val(w['amount'])} damage would be too much for {self.sel(w['on'])}"
        if k == "command_zone_casts":
            return f"how often {self.sel(w)} was cast from the command zone"
        if k == "colors_spent_on":
            return f"the number of colours of mana spent on {self.sel(w)}"
        if k == "mana_spent_on":
            return f"how much mana was spent on {self.sel(w)}"
        if k == "cast_this_game":
            return f"how many {w + ' ' if w else ''}spells you cast this game"
        if k == "party":
            return f"the size of the party of {self.sel(w)}"
        if k == "times_paid_for":
            return f"how often {w['cost']} was paid for {self.sel(w['of'])}"
        if k == "hand_at_turn_start":
            return f"how many cards {self.sel(w)} had in hand as this turn began"
        if k == "life_at_turn_start":
            return f"the life total of {self.sel(w)} as this turn began"
        if k == "keyword_of":
            return f"the total {say(w['named'])} number of {self.sel(w['of'])}"
        if k == "types_noted_for":
            return f"the number of creature types noted for {self.sel(w)}"
        if k == "toxic_of":
            return f"the total toxic value of {self.sel(w)}"
        if k == "times_paid":
            return f"how often {w} was paid"
        if k == "times_mutated":
            return f"how often {self.sel(w)} mutated"
        if k == "if":
            return f"{self.val(w['then'])} if {self.cond(w['is'])}, or else {self.val(w['else'])}"
        return f"the {say(k[:-3])} of {self.sel(w)}"

    def on_it(self, w, many):
        return f"{self.sel(w['on'])} has {many} {w['kind'] + ' ' if 'kind' in w else ''}counters"

    def cond(self, c):
        if isinstance(c, str):
            return {"kicked": "it was kicked", "your_turn": "it is your turn", "was_cast": "it was cast", "done": "that happened",
                    "cast_off_time": "it was cast at a time when a sorcery couldn't have been",
                    "starting_player": "you are the starting player", "extra_turn": "it is an extra turn",
                    "pool_used": "no card was left outside the game when it started"}[c]
        k, v = only(c)
        if k == "came_since_upkeep":
            return self.sel(v) + " has come under its controller's control since the beginning of their last upkeep"
        if k == "first_upkeep":
            return "it is the first upkeep of " + self.sel(v)
        if k == "at_least" and v in ([{"count_sel": "last"}, 1], [{"count_sel": "picked"}, 1], [{"count_sel": "moved"}, 1]):
            return "that happened"
        if k == "at_least" and v == [{"count_sel": "agreed"}, 1]:
            return "somebody did it"
        if k == "not" and v == {"at_least": [{"count_sel": "agreed"}, 1]}:
            return "nobody did it"
        if k == "not" and v in [{"at_least": [{"count_sel": x}, 1]} for x in ("last", "picked", "moved")]:
            return "that did not happen"
        if k == "at_least":
            if isinstance(v[0], dict) and "counters_on" in v[0] and v[1] != 1:
                return self.on_it(v[0]["counters_on"], f"{self.val(v[1])} or more")
            return f"{self.val(v[0])} is at least {self.val(v[1])}"
        if k == "prime":
            return f"{self.val(v)} is a prime number"
        if k == "not":
            return f"not ({self.cond(v)})"
        if k == "all" and len(v) == 2 and all(isinstance(x, dict) for x in v) and "at_least" in v[0] and "not" in v[1]:
            # "LEVEL 1-3"
            (n, least), no = v[0]["at_least"], v[1]["not"]
            if isinstance(no, dict) and "at_least" in no and no["at_least"][0] == n and "counters_on" in n:
                return self.on_it(n["counters_on"], f"{least} to {no['at_least'][1] - 1}")
        if k == "matches" and v[1] == "paired":
            return f"{self.sel(v[0])} is paired"
        if k == "matches" and v == [{"partner_of": "this"}, v[1]]:
            return f"this is paired with a {noun(v[1])}"
        if k == "matches":
            if v[0] == {"each": "this"}:
                return "this is still there" + (f" as {noun(v[1])}" if v[1] != "any" else "")
            if isinstance(v[1], dict) and "marked" in v[1]:
                return f"{self.sel(v[0])} is {v[1]['marked']}"
            return f"{self.sel(v[0])} is {noun(v[1])}"
        if k == "paid":
            return f"{v} was paid"
        if k == "cast_as":
            return f"it was cast with {v}"
        if k == "cast_from":
            return f"it was cast from {ZONE[v]}"
        if k == "last_turn":
            when = {"its_start": "since the beginning of", "its_end": "since", None: "in"}[v.get("since")]
            return f"({when} the last turn{' of ' + self.sel(v['of']) if 'of' in v else ''}: {self.cond(v['is'])})"
        if k == "last_combat":
            return f"(in the last combat phase{' of ' + self.sel(v['of']) if 'of' in v else ''}: {self.cond(v['is'])})"
        if k in ("this_combat", "this_step"):
            return self.cond(v).replace("this turn", say(k))
        if k == "as_cast":
            return f"({self.cond(NOTES[v])} when it was cast)"
        if k == "shares_produced_color":
            return f"{self.sel(v)} has a colour of that mana"
        if k == "are_among":
            return f"{self.sel(v[0])} is {self.sel(v[1])}"
        if k == "turn_of":
            return f"it is the turn of {self.sel(v)}"
        if k == "has_title":
            return f"{self.sel(v.get('who', 'you')).replace('each', 'any')} {'had' if v.get('as_turn_began') else 'has'} {TITLE[v['title']]}{' as this turn began' * bool(v.get('as_turn_began'))}".replace('you has', 'you have')
        if k == "time":
            return f"it is {v}"
        if k == "chose" and v in COLOR:
            return f"{COLOR[v]} was chosen"
        if k == "chose":
            return f"{v} was chosen"
        if k == "struck_by":
            return f"a creature named {v['by']} has dealt combat damage to {self.sel(v['who'])} this game"
        if k == "completed_dungeon":
            return f"you have completed {v}"
        if k == "would_destroy":
            return f"{self.sel(v['spell'])} would destroy {noun(v['what'])} as things are now"
        if k == "during":
            return "it is " + join([say(x) for x in v], "or")
        if k == "any_player":
            return f"for {self.sel(v[0]).replace('each', 'any')}, {self.cond(v[1])}"
        return "(" + join([self.cond(x) for x in v], "or" if k == "any_of" else "and") + ")"

    def fighting(self, v):
        """Whether something enters attacking or blocking."""
        a = v.get("attacking")
        if isinstance(a, dict) and "blocking" in a:
            return f" blocking {self.sel(a['blocking'])}"
        return " attacking" if a else ""

    def mods(self, gives):
        out = []
        for g in gives:
            if isinstance(g, str):
                out.append({"lose_all_abilities": "loses all abilities", "lose_non_mana_abilities": "loses all abilities except mana abilities", "gain_control": "is controlled by you",
                            "switch_pt": "switches power and toughness", "every_creature_type": "is every creature type", "become_noted": "is a copy of what this noted", "every_creature_name": "has all names of nonlegendary creature cards, too",
                            "no_mana_cost": "has no mana cost", "this_ability": "has this ability", "lose_this_ability": "loses this ability"}.get(g, say(g)))
                continue
            k, v = only(g)
            if k == "more_uses":
                times = v.get("times", 1)
                more_times = "one more time" if times == 1 else f"{self.val(times)} more times"
                out.append(f"can have its {say(v['called']).replace('power up', 'power-up')} abilities activated {more_times} than they say")
                continue
            if k == "add_pt":
                if all(isinstance(x, int) for x in v):
                    out.append("gets %+d/%+d" % tuple(v))
                else:
                    out.append(f"gets +({self.val(v[0])})/+({self.val(v[1])})")
            elif k in ("set_pt", "define_pt"):
                if None in v:
                    out.append(f"has {'power' if v[1] is None else 'toughness'} {self.val(v[0] if v[1] is None else v[1])}")
                else:
                    out.append(f"is {self.val(v[0])}/{self.val(v[1])}")
            elif k == "add_keyword":
                out.append("has " + keyword(v))
            elif k == "remove_keyword":
                out.append("loses " + keyword(v))
            elif k in ("lose_named", "cant_have"):
                out.append(("loses " if k == "lose_named" else "can't have ") + v.replace("_", " "))
            elif k in ("set_creature_types", "set_land_types") and not v:
                out.append(f"loses all {k[4:].replace('_', ' ')}")
            elif k == "set_subtypes":
                out.append(f"is a {' '.join(v)}" if v else "loses all subtypes")
            elif k == "enchants":
                out.append(f"can be attached to {noun(v)}")
            elif k == "controlled_by":
                out.append(f"is controlled by {self.sel(v)}")
            elif k == "full_text_of":
                out.append(f"has the full text of {self.sel(v)} instead of its own")
            elif k == "add_sticker_abilities":
                out.append(f"has the abilities of all stickers on {self.sel(v)}")
            elif k == "add_abilities_of":
                out.append(f"has all {v['only'].replace('_', ' ')} abilities of {self.sel(v['of'])}"
                           + (f", for {any_mana(v)}" if "any_mana" in v else "")
                           + (f", for {COLOR[v['mana_as'][0]]} mana as though it were mana of any color" if "mana_as" in v else "")
                           + (", each of them once each turn" if v.get("once_per_turn") else ""))
            elif k == "starting_loyalty":
                out.append(f"starts with loyalty {self.val(v)}")
            elif k == "set_creature_types_of":
                out.append(f"has the creature types of {self.sel(v)} instead of its own")
            elif k == "add_keywords_of":
                out.append(f"has the {v['named']} of {self.sel(v['of'])}")
            elif k == "add_ability":
                out.append(f'has "{ability(v)}"')
            elif k == "rule":
                out.append({"cant_attack": "can't attack", "cant_block": "can't block", "cant_be_blocked": "can't be blocked",
                            "must_attack": "must attack", "must_block": "must block", "ignores_defender": "can attack in spite of defender",
                            "attacks_with_haste": "can attack at once", "abilities_with_haste": "can use its {T} abilities at once",
                            "as_though_unblocked": "may assign its combat damage as if nothing blocked it", "doesnt_untap": "doesn't untap in the untap step", "cant_become_untapped": "can't become untapped", "cant_transform": "can't transform", "cant_become_suspected": "can't become suspected",
                            "damage_by_toughness": "deals combat damage by its toughness, not its power", "no_combat_damage": "deals no combat damage",
                            "damage_by_absolute_power": "deals combat damage as though its power was not negative", "attacks_untapped": "doesn't get tapped by attacking",
                            "may_hit_creature": "may deal its combat damage to a creature of the defending player if it is not blocked", "divides_damage": "may divide its combat damage among the defending player and creatures of that player",
                            "lethal_by_power": "takes its power and not its toughness in damage to die", "keeps_one_loyalty": "keeps one loyalty counter if damage would take all of them",
                            "lives_without_loyalty": "stays on the battlefield without loyalty counters", "blocks_tapped": "can block while it is tapped",
                            "tramples_over_planeswalkers": "tramples over planeswalkers",
                            "survives_shared_damage": "is only destroyed by damage if one source alone dealt lethal damage to it", "colorless_damage": "is a colorless source of damage",
                            "damage_for_sure": "can't have damage to it prevented or dealt to something else instead",
                            "crews_by_toughness": "crews with its toughness, not its power", "saddles_by_toughness": "saddles with its toughness, not its power",
                            "stations_by_toughness": "stations with its toughness, not its power",
                            "cant_be_countered": "can't be countered", "cant_be_copied": "can't be copied", "cant_be_regenerated": "can't be regenerated", "cant_get_counters": "can't have counters put on it", "cant_crew": "can't crew Vehicles", "always_regenerates": "regenerates whenever it would be destroyed", "cant_be_sacrificed": "can't be sacrificed", "keeps_controller": "can't come under the control of another player",
                            "may_stay_tapped": "may stay tapped in the untap step", "boast_twice": "can boast twice each turn", "loyalty_twice": "can use loyalty abilities twice each turn", "exiled_instead_of_dying": "is exiled if it would go to the graveyard",
                            "cant_activate_but_mana": "can't use activated abilities except mana abilities",
                            "cant_activate": "can't use activated abilities", "cant_activate_with_tap": "can't use activated abilities with {T} in the cost",
                            "keeps_stun_counters": "keeps its stun counters", "keeps_damage": "keeps its damage when the turn ends", "cant_be_turned_face_up": "can't be turned face up", "cant_transform": "can't transform",
                            "cant_phase_in": "can't phase in", "cant_phase_out": "can't phase out", "exiled_instead_of_leaving": "is exiled if it would leave the battlefield"}.get(v) or say(v))
            elif k == "block_more":
                out.append(f"can block {self.val(v)} more")
            elif k == "mana_costs_life":
                out.append(f"has mana abilities that cost {v} life more")
            elif k == "more_loyalty":
                out.append(f"can use loyalty abilities {v} more time{'s' * (v != 1)}")
            elif k == "blocked_only_by" and v == {"not": {"named": ""}}:
                out.append("can't be blocked by creatures without a name")
            elif k == "blocked_only_by":
                out.append(self.while_defending(v) or f"can only be blocked by {noun(v)}")
            elif k == "blocks_only":
                out.append(f"can only block {noun(v)}")
            elif k == "max_counters":
                out.append(f"can't have more than {v['count']} {v['kind']} counters")
            elif k == "attached_only_to":
                out.append(f"can be attached only to {noun(v, True)}")
            elif k == "cant_be_attached":
                out.append(f"can't have {noun(v)} attached to it")
            elif k == "cant_be_target_of":
                out.append(untargetable(v))
            elif k == "combat":
                out.append(self.duty(v))
            elif k == "enters_with":
                out.append(ability({k: v}))
            elif k in ("crew_power", "saddle_power"):
                out.append(f"has {v} more power when it {k[:-6]}s")
            elif k in ("crew_times", "station_times"):
                out.append(f"{'crews' if k[0] == 'c' else 'stations'} as if its power were {v} times as great")
            elif k == "set_colors":
                out.append("is " + (join([COLOR[c] for c in v]) or "colourless"))
            elif g == {"chosen": "color_words"}:
                out.append("has the chosen colour in place of every colour word in its text")
            elif k == "chosen":
                how, _, topic = v.partition("_")
                out.append(f"is {'also ' if how == 'add' else ''}the chosen {say(topic)}")
            elif k == "set_name":
                out.append(f"is named {v}")
            elif k in ("mark", "late_mark"):
                out.append("can block creatures with shadow as if it had shadow" if v == "blocks shadow" else f"becomes {v}")
            elif k in ("add_type", "add_subtype", "add_supertype"):
                out.append(f"is also {'an' if v[0] in 'aeiouAEIOU' else 'a'} {v}")
            elif k in ("remove_type", "remove_supertype"):
                out.append(f"isn't {v}")
            elif k == "lose_ability":
                out.append(f"doesn't have: {ability(v)}")
            elif k == "add_color":
                out.append(f"is also {COLOR[v]}")
            elif k == "set_types":
                out.append("is only " + join(v))
            elif k in ("set_creature_types", "set_land_types"):
                out.append("is a " + " ".join(v))
            else:
                out.append(f"{say(k)} {v}")
        return join(out)

    def duty(self, d):
        """A rule for combat."""
        k, v = (d, None) if isinstance(d, str) else only(d)
        if k in ("must_attack", "cant_attack", "haste_against", "attacks_despite_defender"):
            how, whom = only(v)
            does = {"m": "must attack", "c": "cannot attack", "h": "can at once attack", "a": "can in spite of defender attack"}[k[0]]
            return f"{does} {self.sel(whom)}{' and their planeswalkers' * (how == 'near')}"
        if k in ("attacks_only_if", "blocks_only_if"):
            return f"can only {k[:6].rstrip('s')} if {self.cond(v)} ({'defending' if k[0] == 'a' else 'attacking'} player)"
        if k in ("attacks_only_with", "blocks_only_with"):
            others = noun(v.get("what", "any")).replace("anything", "creature")
            return f"can only {k[:6].rstrip('s')} together with {v.get('count', 1)} other {others}"
        if k == "attacks_if":
            return f"attacks if able if {noun(v)} attacks"
        if k in ("must_block", "cant_block"):
            return f"{'must' if k[0] == 'm' else 'cannot'} block {self.sel(v)}"
        if k == "must_be_blocked_by":
            return f"must be blocked by {v} or more creatures if able"
        if k in ("must_be_blocked", "lures"):
            return f"must be blocked by {'each' if k == 'lures' else 'a'} {noun(v).replace('anything', 'creature')} if able"
        if k in ("min_blockers", "max_blockers"):
            return f"can only be blocked by {v} or {'more' if k[1] == 'i' else 'fewer'} creatures"
        if k == "reach_against":
            return f"can block {noun(v)} as though this had reach"
        if k == "attack_cost":
            return f"cannot attack unless its controller pays {self.toll(v)}"
        if k == "block_cost":
            what = "" if "what" not in v else f" {noun(v['what'])}"
            return f"cannot block{what} unless its controller pays {self.toll(v)}"
        if k == "max_attackers":
            return f"cannot be attacked by more than {v} creature{'s' * (v != 1)} each combat"
        if k == "walks":
            return f"can't be blocked while the defending player controls {noun(v)}"
        if k == "walks_in_vain":
            return "can be blocked as if it didn't have " + (f"landwalk ({noun(v)})" if v else "landwalk")
        return {"goaded": "is goaded", "attacks_only_alone": "can only attack alone",
                "blocked_by_all": "can only be blocked by all creatures of the defending player together",
                "blocks_walkers": "can block creatures as if they didn't have landwalk"}[k]

    def toll(self, v):
        """What attacking and blocking costs."""
        return cost(v["cost"]) + (f", as many times as {self.val(v['times'])}" if "times" in v else "")

    def until(self, u):
        """How long something lasts."""
        if isinstance(u, dict):
            k, v = only(u)
            if k == "until_paid":
                return f" until you pay {v}, which you may do any time you have priority"
            if k == "while":
                return f" for as long as {self.cond(v)}"
            if k == "until":
                return " until " + when(v).removeprefix("when ")
            if k == "untap_step_of":
                return f" until the next untap step of {self.sel(v)}"
            if k == "end_of_next_turn_of":
                return f" until the next turn of {self.sel(v)} ends"
            if k == "turn_of":
                return f" until the next turn of {self.sel(v)} begins"
            if k == "next_turn_of":
                return f" during the next turn of {self.sel(v)}"
            if k == "end_of_turn_or":
                return " this turn, or until " + when(v).removeprefix("when ")
            return f" for as long as {'this' if k == 'while_this' else 'it'} is {'on the battlefield' if v == 'any' else noun(v)}"
        return {"forever": "", "end_of_combat": " this combat", "your_next_upkeep": " until your next upkeep", "your_next_end_step": " until your next end step", "your_next_turn": " until your next turn", "end_of_combat_on_your_next_turn": " until the end of combat in your next turn", "end_of_next_turn": " this turn and the next turn", "end_of_your_next_turn": " until the end of your next turn", "end_of_your_next_upkeep": " until the end of your next upkeep"}.get(u, " this turn")

    def effect(self, e):
        if isinstance(e, str):
            return {"win_game": "you win the game", "draw_game": "the game is a draw", "prevent_all_combat_damage": "prevent all combat damage this turn",
                    "manifest_dread": "manifest dread", "again": "do all of this again",
                    "reverse_turn_order": "the turns go round the other way from now on",
                    "play_subgame": "everybody plays a game within the game, with their library as their deck"}.get(e) or say(e)
        k, v = only(e)
        s, val = self.sel, self.val
        if k == "action":
            return self.action(v)
        who = s(v["who"]) + " has to " if isinstance(v, dict) and v.get("who", "you") != "you" else ""
        n = val(v.get("count", 1)) if isinstance(v, dict) and "gives" not in v and k not in OBJECT else ""
        if k == "for_each":
            if v.get("as_them"):
                return f"{s(v['of'])} does this, as \"you\": {self.all(v['do'])}"
            return f"for {s(v['of']) if s(v['of']).startswith('each') else 'each of ' + s(v['of'])}: {self.all(v['do'])}"
        if k == "repeat":
            t = "" if v.get("times", 1) == 1 else f" {val(v['times'])} times"
            return f"do this{t}: {self.all(v['do'])}"
        if k == "vote":
            f = v["for"]
            f = {"players": "a player", "other_players": "another player"}.get(f) if isinstance(f, str) else \
                f"a number from {val(f['numbers'][0])} to {val(f['numbers'][1])}" if "numbers" in f else \
                " or ".join(f["words"]) if "words" in f else "one of " + self.sel(f["objects"])
            if "choosers" in v:
                return f"{s(v['choosers'])} {'secretly ' * bool(v.get('secret'))}chooses {f}"
            return ("each player secretly" if v.get("secret") else "starting with you, each player") + " votes for " + f + (", or for none" if v.get("optional") else "")
        if k == "does":
            return "count this" if v["word"] == "resolves" else f"{'this counts' if 'who' not in v else s(v['who']) + (' count' if v['who'] == 'you' else ' counts')} as \"{v['word']}\"" + (f" {s(v['to'])}" if "to" in v else "")
        if k == "damage":
            frm = f" from {s(v['from'])}" if "from" in v else ""
            return f"{val(v['amount'])} damage{frm} to {s(v['to'])}" + (", which can't be prevented" if v.get("for_sure") else "") + \
                (f", and what is more than it takes to {s(v['excess'])} instead" if "excess" in v else "")
        if k == "prevent_divided":
            return f"prevent the next {val(self.targets[v]['divide'])} damage divided among {self.target(v)}, this turn"
        if k == "damage_divided":
            return f"{val(self.targets[v]['divide'])} damage divided among {self.target(v)}"
        if k in ("destroy", "exile", "tap", "untap", "regenerate", "counter"):
            return f"{k} {s(v)}"
        if k == "return_to_hand":
            return f"return {s(v)} to its owner's hand"
        if k == "put_on_library":
            at = f"under the top {val(v['under'])} cards" if v.get("under") else "on the bottom" if v.get("bottom") else "on the top"
            t = f"put {s(v['what'])} {at} of its library" + (" in a random order" if v.get("random") else f" in an order that {s(v['by'])} says" if "by" in v else " in an order that you say" if v.get("ordered") else "")
            return "shuffle the rest and " + t if v.get("shuffled") else t
        if k == "pick":
            return self.pick(v)
        if k == "dig_until":
            verb = "exile" if v.get("exile") else "reveal"
            if "at_most" in v:
                return f"{verb} cards from the top of {self.whose(v.get('who', 'you'))} library until {n} {noun(v['until'])} card is found, at most {self.val(v['at_most'])}"
            if v.get("by_mana_value"):
                return f"{verb} cards from the top of {self.whose(v.get('who', 'you'))} library until their total mana value is {n} or greater"
            return f"{verb} cards from the top of {self.whose(v.get('who', 'you'))} library until {n} {noun(v['until'])} card is found"
        if k == "choose_pile":
            seen = {"rest": ", without seeing the second one", "both": ", without seeing either"}.get(v.get("face_down"), "")
            return f"{'' if v.get('who', 'you') == 'you' else s(v['who']) + ' '}choose one of the two piles{seen}"
        if k == "shuffle_pile":
            return f"shuffle {s(v)} as a face-down pile"
        if k == "piles":
            return f"{s(v[0])} are one pile, and {s(v[1])} are the other one"
        if k == "exiled_with":
            return f"{s(v['what'])} counts as exiled with {s(v['with'])} from now on"
        if k == "join_attack":
            a = v["attacking"]
            whom = s(a["player"]) if isinstance(a, dict) and "player" in a else ""
            whom = f"what {s(a['like'])} attacks" if isinstance(a, dict) and "like" in a else whom
            by = f" ({s(v['who'])} choose which)" if "who" in v else ""
            return f"{s(v['what'])} is attacking {whom} now{by}".replace("  ", " ")
        if k == "pair":
            return f"pair {s(v.get('what', 'this'))} with {s(v['with'])}"
        if k in ("look_at", "reveal"):
            return f"{say(k)} {s(v)}"
        if k == "discard_cards":
            return f"discard {s(v)}"
        if k == "shuffle":
            return "shuffle every library that was searched" if v == "searched" else f"shuffle {self.whose(v)} library"
        if k == "put_into_graveyard":
            return f"put {s(v)} into its owner's graveyard"
        if k == "shuffle_into_library":
            # "None of those in the graveyard" only says whose library it is.
            there = [x for x in v["together"] if "cards_in" not in x or x["cards_in"].get("filter") != {"not": "any"}] if "together" in v else [v]
            v = there[0] if len(there) == 1 else {"together": there}
            return f"shuffle {s(v)} into its library"
        if k == "put_onto_battlefield":
            return f"put {s(v['what'])} onto the battlefield" + "".join(
                t for x, t in (("tapped", " tapped"), ("attacking", self.fighting(v)), ("transformed", " with its back up"),
                               ("yours", " under your control")) if v.get(x)) + (
                f" under the control of {s(v['under'])}" if "under" in v else "") + (
                " with " + join([f"{val(n)} {kind} counters" for kind, n in v["counters"]], "and") if v.get("counters") else "") + (
                f" attached to {s(v['attached_to'])}" if v.get("attached_to") else "") + (f", where it {self.mods(v['gives'])}" if v.get("gives") else "") + (
                (" face down" + (f", where it {self.mods(v['face_down'])}" if v["face_down"] else "")) if "face_down" in v else "")
        if k == "meld":
            return f"these meld into {v['into']}" + (" tapped" if v.get("tapped") else "") + (" and attacking" if v.get("attacking") else "")
        if k == "exile_until":
            return f"exile {s(v['what'])} until this happens: {when(v['until'])}"
        if k == "exile_until_leaves":
            return f"exile {s(v)} until this leaves the battlefield"
        if k == "rules_for":
            return player_rules(v) + self.until(v.get("until"))
        if k == "set_life":
            return f"the life total of {s(v.get('who', 'you'))} becomes {val(v['to'])}"
        if k == "phase_out":
            t = f"{s(v['what'])} phases out" + (" until this leaves the battlefield" if v.get("until_this_leaves") else "")
            t += " until " + when(v["until"]).removeprefix("when ") if "until" in v else ""
            t += ", tapped as it phases in" if v.get("tapped") else ""
            return t + (f" while each phased-out {noun(v['back'])} phases in" if "back" in v else "")
        if k == "exchange_control":
            return "exchange control of " + " and ".join(s(x) for x in v)
        if k == "change_text":
            kinds = {"color": "colour word", "land_type": "basic land type", "creature_type": "creature type"}
            ways = " or ".join(f"1 {kinds[w]} becomes {v.get('to', 'another')}" for w in v["words"])
            no = f", but not {' or '.join(v['not'])}" if "not" in v else ""
            return f"in the whole text of {s(v['what'])}, {ways}{no}{self.until(v.get('until', 'forever'))}"
        if k == "exchange_text":
            return "exchange the text boxes of " + " and ".join(s(x) for x in v["what"]) + self.until(v.get("until", "forever"))
        if k == "exchange_power":
            return "exchange the power of " + " and ".join(s(x) for x in v["what"]) + self.until(v.get("until", "end_of_turn"))
        if k == "exchange_life_with":
            return f"{s(v.get('who', 'you'))}: exchange the life total with the {'toughness' if v.get('toughness') else 'power'} of {s(v['what'])}"
        if k == "exchange_life":
            return f"{s(v[0])} and {s(v[1])} exchange life totals"
        if k == "control_player" and v["during"] == "resolving":
            return f"you make every decision of {s(v['who'])} while {s(v['spell']) if 'spell' in v else 'this'} resolves"
        if k == "control_player":
            t = f"you make every decision of {s(v['who'])} during their next {'turn' if v['during'] == 'next_turn' else 'combat phase'}"
            return t + (", and after that turn they get another one" if v.get("extra_turn") else "")
        if k == "slow_down":
            return f"the speed of {s(v)} goes down by 1, but not below 1"
        if k == "skip_turn":
            return f"{s(v)} skip{'s' * (v != 'you')} the next turn"
        if k == "skip_step":
            which = "every %s this turn" if v.get("this_turn") else "the next %s"
            return f"{s(v['who'])} skip{'s' * (v['who'] != 'you')} {which % STEP.get(v['step'], say(v['step']) + ' step')}"
        if k == "as_you_untap":
            return f"in your next untap step, as you untap your permanents: {self.all(v)}"
        if k == "end":
            return {"turn": "the turn ends", "combat": "the combat phase ends"}[v]
        if k == "extra_phases":
            return "after this phase there is a new " + join([f"{x} phase" for x in v], "and then a")
        if k == "extra_combat":
            limit = f" in which only {noun(v['only'], True)} can attack" if "only" in v else ""
            now = "the first combat phase this turn" if v.get("after_first") else "the second main phase this turn" if v.get("after_second_main") else "this phase"
            return f"after {now} there is a new combat phase" + " and then a main phase" * v.get("after_second_main", False) + limit + (f", and as it begins: {self.all(v['begins'])}" if v.get("begins") else "")
        if k == "extra_steps":
            n = "" if v.get("count", 1) == 1 else f"{val(v['count'])} times "
            return f"after this {'phase' if v.get('after_phase') else 'step'} there is {n}another {say(v['step'])} step"
        if k == "emblem" and "until" in v:
            return f"for {s(v.get('who', 'you'))}{self.until(v['until'])}: \"{' '.join(sentence(ability(a)) for a in v['abilities'])}\""
        if k == "reveal_choice":
            return f"everyone sees what was chosen in secret for {s(v)}"
        if k == "reorder_graveyard":
            return f"{s(v)} puts the cards in their graveyard in any order"
        if k == "bottom_after":
            return f"{s(v)} is put on the bottom of its owner's library if it would go to the graveyard"
        if k == "emblem":
            return f"{s(v.get('who', 'you'))} get{'s' * ('who' in v)} an emblem with \"{' '.join(sentence(ability(a)) for a in v['abilities'])}\""
        if k == "exert":
            return f"{s(v)} doesn't untap in your next untap step"
        if k == "stays_tapped":
            return f"{s(v)} doesn't untap in its next untap step"
        if k == "stays_tapped_for":
            return f"{s(v['what'])} doesn't untap in its next {val(v['times'])} untap steps"
        if k == "keep_tapped":
            whose = "you control" if v.get("who", "you") == "you" else f"that {s(v['who'])} controls"
            if v.get("everyones"):
                return f"whatever {noun(v['what'])} there is doesn't untap in the next untap step of {s(v.get('who', 'you'))}"
            return f"whatever {noun(v['what'])} {whose} doesn't untap in the next untap step"
        if k == "exile_spell":
            with_ = "".join(f" with {self.val(n)} {kind} counters on it" for kind, n in v.get("counters", []))
            return f"exile {s(v['what'])}{with_}, with everything that was chosen for it"
        if k == "resume_spell":
            return f"put {s(v)} onto the stack as a copy of the spell that it was"
        if k == "exile_after":
            return f"{s(v)} is exiled if it would go to the graveyard"
        if k == "draw":
            return f"{who}draw {n}"
        if k == "discard":
            return f"{who}discard {'the hand' if n == '999' else n}" + (" at random" if v.get("random") else "")
        if k == "mill":
            return f"{who}mill {n}"
        if k in ("gain_life", "lose_life"):
            return f"{who}{k[:4]} {val(v['amount'])} life"
        if k == "add_mana":
            t = f", {val(v['times'])} times" if "times" in v else ""
            t += " in any mix" if v.get("mixed") else ""
            each = [mana_of(v["of"])] if "of" in v else []
            mana = v.get("mana", [])
            each = ["one mana of any colour"] if len(mana) == 5 and not each else mana + each
            return (f"{s(v['who'])} adds " if who else "add ") + join(each if len(each) < 12 else [f"mana in one of {len(each)} combinations"], "or") + t + mana_rule(v.get("rule", {}))
        if k == "counter_unless_pays":
            return f"counter {s(v['what'])} unless its controller pays {cost(v['cost'])}"
        if k == "counter_into":
            return f"counter {s(v['what'])} and put it into {ZONE[v['zone']]} instead of the graveyard"
        if k == "transform":
            return f"transform {s(v)}"
        if k == "cast":
            many = v.get("rest") and "count" not in v and v["what"] == "last"
            t = (s(v["who"]) if "who" in v else "you") + (" must, if possible, " if v.get("must") else " may ") + ("play " if v.get("play") else "cast ") + (f"{val(v['count'])} of " if "count" in v else "")
            t += "any number of them" if many else s(v["what"])
            t += " as " + noun(v["spell"]).replace("anything", "") + " spells" if "spell" in v else ""
            t += f" with total mana value {val(v['total_mana_value'])} or less" if "total_mana_value" in v else ""
            t += f" by paying {cost(v['cost'])}" if "cost" in v else ""
            t += f" for {cost(v['plus'])} in addition" if "plus" in v else ""
            t += " with its other side up" if v.get("transformed") else ""
            t = t.replace(" may ", " has to ", 1) if v.get("must") else t
            t += f", with {any_mana(v)}" if "any_mana" in v else ""
            if v.get("masked"):
                return (t + " face down as a 2/2 creature without paying its mana cost, if it is a creature card whose mana cost the mana spent on this could pay; "
                        "it is turned face up right before it becomes tapped, assigns or deals damage or is dealt damage")
            return t.replace("  ", " ") + (" without paying its mana cost" if v.get("free", True) and "cost" not in v else "")
        if k == "when_you_do":
            return f"when you do, {body(v)}"
        if k == "new_targets":
            return f"you may choose new targets for {s(v)}"
        if k == "lose_game":
            return f"{s(v)} loses the game"
        if k == "flip_card":
            return f"flip this card onto the table, aiming at {s(v['at'])}; chance decides whether it turns over completely and which {noun(v.get('what', 'any'))} it touches"
        if k == "ante":
            return f"{who}put {s(v['what'])} into the ante"
        if k == "change_owner":
            return f"{s(v['to']) + ' owns' if 'to' in v else 'you own'} {s(v['what'])} from now on"
        if k == "restart":
            return f"everybody starts the game again, except that {self.sel(v['leaving'])} stay there" + (f", and just before the first turn {self.all(v['then'])}" if "then" in v else "")
        if k == "extra_turn":
            return f"{s(v)} takes an extra turn"
        if k == "extra_turn_with":
            return f"{s(v.get('who', 'you'))} takes an extra turn, and as it begins: {self.all(v['begins'])}"
        if k == "stop_blocking":
            return f"remove {s(v)} from combat; what nothing else blocked in this combat becomes unblocked"
        if k == "swap_blocks":
            return f"{s(v)} swap what blocks them, or what they block, if all of that is possible"
        if k == "no_longer_goaded":
            return f"{s(v)} are no longer goaded"
        if k == "blocks_now":
            return f"{s(v['what'])} blocks {s(v['whom'])}, if it can"
        if k == "remove_from_combat":
            return f"remove {s(v)} from combat"
        if k == "pay":
            t = f", {val(v['times'])} times" if "times" in v else ""
            out = f"{who.replace('has to', 'may') or 'you may '}pay: {cost(v['cost'])}{t}"
            out += f"; if so, {self.all(v['then'])}" if v.get("then") else ""
            return out + (f"; if not, {self.all(v['else'])}" if v.get("else") else "")
        if k in ("create_token", "create_copy"):
            what = f"[{token_words(v['token'])}] token" if k == "create_token" else f"copy token of {s(v['of'])}"
            tail = (" tapped and" if v.get("tapped") and v.get("attacking") else " tapped" if v.get("tapped") else "") + self.fighting(v)
            tail += f", except it {self.mods(v['except'])}" if v.get("except") else ""
            tail += f" attached to {s(v['attached'])}" if v.get("attached") else ""
            tail += "".join(f" with {val(n)} {kind} counters" for kind, n in v.get("counters", []))
            return f"{who}create {n} {what}{tail}"
        if k == "give_control":
            who = s(v["to"]) if "to" in v else "its owner"
            until = v.get("until", "forever")
            until = "" if until == "forever" else self.until(until)
            return f"{who} gains control of {s(v['what'])}{until}"
        if k == "create_together":
            return " and ".join(self.effect(e) for e in v) + " at the same time"
        if k == "become_copy":
            until = self.until(v["until"]) if "until" in v else ""
            t = f"{s(v.get('what', 'this'))} becomes a copy of {s(v['of'])}{until}"
            return t + (f", except it {self.mods(v['except'])}" if v.get("except") else "")
        if k == "manifest":
            who = f"{s(v['who'])}: " if "who" in v else ""
            return who + f"{'cloak' if v.get('cloak') else 'manifest'} {s(v['what'])}{' tapped' if v.get('tapped') else ''}"
        if k in ("turn_face_up", "turn_face_down"):
            return f"turn {s(v)} {say(k[5:])}"
        if k == "turn_face_down_as":
            return f"turn {s(v['what'])} face down; then it {self.mods(v['looks'])}"
        if k == "exile_face_down":
            return f"exile {s(v['what'])} face down" + (f", {s(v['seen_by'])} may look at it" if "seen_by" in v else "")
        if k in ("prepare", "unprepare"):
            return f"{s(v)} becomes {k}d"
        if k == "change_door":
            door = f"the {v['door']} door" if "door" in v else "a door"
            return f"{'lock or unlock' if v['how'] == 'either' else v['how']} {door} of {s(v['what'])}"
        if k == "copy_named":
            return f"create a copy of the card {v}"
        if k == "copy_cards":
            return f"copy the card {s(v['what'])}" + (f", {n} times" if v.get("count", 1) != 1 else "") + (f", into {v['into']}" if "into" in v else "")
        if k == "copy_spell":
            t = f"copy {s(v['what'])}" + (f", {n} times" if v.get("count", 1) != 1 else "")
            t = (f"{s(v['who'])} has to " if "who" in v else "") + t
            t += f" for each of {s(v['aimed_at'])} that it could target, which is its target" if "aimed_at" in v else ""
            t += f", except it {self.mods(v['except'])}" if v.get("except") else ""
            return t + (", without new targets" if v.get("new_targets") is False else "")
        if k == "change_targets" and v.get("random"):
            which = f", of these: {self.kind(v['only'])}" if "only" in v else ""
            return f"each target of {s(v['of'])} becomes any legal one at random{which}"
        if k == "change_targets":
            t = f"change {'one of ' if v.get('one') else ''}the targets of {s(v['of'])}"
            return t + (f" to {s(v['to'])}" if "to" in v else "") + (f" to another {self.kind(v['only'])}" if "only" in v else "")
        if k == "may_play":
            until = {"end_of_your_next_turn": " until the end of your next turn", "end_of_combat_on_your_next_turn": " until the end of combat in your next turn", "your_next_turn": " until your next turn", "your_next_end_step": " until your next end step", "forever": "",
                     "until_another": " until you exile another card with this"}
            t = f"{s(v['who']) if 'who' in v else 'you'} may {'cast' if v.get('only_cast') else 'play'} {str(v['count']) + ' of ' if 'count' in v else ''}{s(v['what'])}"
            t += f" as {noun(v['spell']).replace(' permanent', '')} spells" if "spell" in v else ""
            t += f" for {cost(v['cost'])}" if "cost" in v else " without paying its mana cost" if v.get("free") else ""
            t += f" for {cost(v['plus'])} in addition" if "plus" in v else ""
            t += " at sorcery speed" if v.get("at_sorcery_speed") else ""
            t += ", which is exiled instead of going to the graveyard" if v.get("exile_after") else ""
            t += ", which is put on the bottom of its owner's library instead of going to the graveyard" if v.get("bottom_after") else ""
            t += f", and it {self.mods(v['gives'])}" if v.get("gives") else ""
            t += f", with {any_mana(v)}" if "any_mana" in v else ""
            long = v.get("until")
            t += self.until(long) if isinstance(long, dict) else until.get(long, " this turn")
            t += f", any time that {self.cond(v['if'])}" if "if" in v else ""
            return t + (", not before the next turn" if v.get("later") else "")
        if k == "later":
            global NOW
            before, NOW = NOW, self
            t = when(v["when"])
            NOW = before
            if v.get("every"):
                t = re.sub(r"^when\b", "whenever", t)
            else:
                t = re.sub(r"^at (each|your) ", r"at \1 next ", t).replace("at each next", "at the next")
            t += self.until(v["until"]) if "until" in v else ""
            t += ", once for all of them" if v.get("one_or_more") else ""
            t += f", if {self.cond(v['if'])}" if "if" in v else ""
            does = body({"effects": v["do"], "targets": v["targets"]}) if "targets" in v else self.all(v["do"])
            if "unless" in v:
                does += f", unless {s(v['unless']['who'])} pays {costs(as_list(v['unless']['cost']))} before that"
            return f"{t}, {does}"
        if k == "get_counters":
            if v["kind"] == "ticket":
                return f"{who}get {n} ticket{'' if n == '1' else 's'}"
            return f"{who}get {n} {v['kind']} counters"
        if k == "lose_counters":
            return f"{s(v.get('who', 'you'))} loses {n if 'count' in v else 'all'} {v.get('kind', '')} counters".replace("  ", " ")
        if k == "flip_coins":
            t = f"{who}flip " + ("coins until one is lost" if v.get("until_lose") else f"{n} coins")
            t += f" for {s(v['each'])}" if "each" in v else ""
            good, bad = ("with heads", "with tails") if v.get("uncalled") else ("won", "lost")
            t += f"; for each one {good}, {self.all(v['win'])}" if v.get("win") else ""
            return t + (f"; for each one {bad}, {self.all(v['lose'])}" if v.get("lose") else "")
        if k == "set_copiable":
            return f"it {self.mods(v)}, which copies of it copy"
        if k == "put_sticker":
            many = v.get("up_to", 1)
            what = join([x.replace("_", " ") for x in v.get("kinds", [])], "or")
            t = f"you may put {'a' if many == 1 else 'up to ' + val(many)} {what + ' ' if what else ''}sticker{'' if many == 1 else 's'} on {s(v['on'])}"
            return t + (f", for free if it costs at most {val(v['free_up_to'])} tickets" if "free_up_to" in v else "")
        if k == "open_attraction":
            return f"{who}open {'an Attraction' if n == '1' else n + ' Attractions'}"
        if k == "note_mana":
            return "this remembers which mana was spent on it"
        if k == "use_mana_of":
            return f"{s(v['who'])} activates a mana ability of each {noun(v['what'])} under their control"
        if k == "take_mana":
            return f"{s(v)} loses all unspent mana, and you add as much"
        if k == "note_objects":
            return f"this remembers {s(v)}"
        if k == "roll_dice" and v.get("visit"):
            return f"{who}roll to visit your Attractions"
        if k == "roll_dice":
            t = f"{who}roll {n} dice with {val(v['sides'])} sides" + (f" plus {val(v['plus'])}" if v.get("plus") else "")
            t = f"{who}roll the planar die" if v.get("planar") else t
            t += ", choose one result" if v.get("choose") else ""
            t += f", only the highest {v['keep']} count" if v.get("keep") else ""
            t += ", store the results on this" if v.get("store") else ""
            for row in v.get("results", []):
                to = f" to {row['to']}" if row.get("to", row["from"]) != row["from"] else "" if "to" in row else " or more"
                t += f"; {row['from']}{to}: {self.all(row['do'])}"
            return t
        if k == "extra_die":
            who, they = s(v), "you" if v == "you" else "they"
            return f"the next time {who} roll{'s' * (v != 'you')} dice this turn, {they} roll one more and you choose one to ignore"
        if k == "reroll_stored":
            return f"you may roll any number of the results stored on {s(v)} again"
        if k == "double_x":
            return f"double X of {s(v)}"
        if k == "note_copy":
            return f"note what a copy of {s(v)} is now"
        if k == "reselect" and "to" in v:
            return f"{s(v['what'])} attacks {s(v['to'])} now"
        if k == "reselect":
            return f"choose anew which player {'or permanent ' * (not v.get('players'))}{s(v['what'])} attacks"
        if k == "unmark":
            return f"{s(v['what'])} is not {v['word']} any more"
        if k == "multiply_pt":
            how = {2: "double", 3: "triple"}.get(v.get("times", 2)) or f"{self.val(v['times'])} times"
            until = {"end_of_turn": "this turn"}.get(v.get("until", "end_of_turn"), say(v.get("until", "")))
            return f"{how} the {join([x for x in ('power', 'toughness') if v.get(x)])} of {s(v['what'])} {until}"
        if k == "double_counters":
            return f"double the {v.get('kind') or 'kinds of'} counters on {s(v['on'])}"
        if k == "gain_title":
            return f"{s(v.get('who', 'you'))} gets {TITLE[v['title']]}".replace("you gets", "you get")
        if k == "venture":
            return f"{who}venture into {v.get('into', 'the dungeon')}"
        if k == "the_ring_tempts":
            return f"the Ring tempts {s(v)}"
        if k == "set_time":
            return f"it becomes {v}"
        if k == "remove_all_counters":
            return f"remove all {v.get('kind', '')} counters from {s(v['from'])}".replace("  ", " ")
        if k == "move_counters":
            return f"move {self.how_many(v, 'all')} counters from {s(v['from'])} to {s(v['to'])}"
        if k == "put_counters_of":
            return f"put as many counters of each kind as {s(v['of'])} has or had on {s(v['on'])}"
        if k == "damage_shared":
            by = "you divide" if v.get("by", "you") == "you" else f"{s(v['by'])} divides"
            return f"{val(v['amount'])} damage from {s(v.get('from', 'this'))} that {by} among {s(v['among'])}"
        if k == "distribute_counters":
            return f"distribute {val(v.get('count', 1))} {v['kind']} counters among {s(v['among'])}"
        if k == "counters_divided":
            return f"{val(self.targets[v['targets']]['divide'])} {v['kind']} counters divided among {self.target(v['targets'])}"
        if k == "remove_counters" and ("kind" not in v or "up_to" in v):
            return f"remove {self.how_many(v, '1')} counters from {s(v['from'])}"
        if k in ("put_counters", "remove_counters") and v.get("kind") == "chosen":
            return f"{'put' if k[0] == 'p' else 'remove'} {n} counters of that kind {'on' if k[0] == 'p' else 'from'} {s(v.get('on', v.get('from')))}"
        if k in ("put_counters", "remove_counters"):
            return f"{'put' if k[0] == 'p' else 'remove'} {n} {v['kind']} counters {'on' if k[0] == 'p' else 'from'} {s(v.get('on', v.get('from')))}"
        if k == "modify":
            return f"{s(v['what'])} {self.mods(v['gives'])}{self.until(v.get('until'))}"
        if k == "for_each_kind":
            return f"for each kind of counter {'on ' + self.sel(v['on']) if 'on' in v else 'that this is about'} (the chosen one): {self.all(v['do'])}"
        if k == "choose" and v["what"] == {"word": list("abcdefghijklmnopqrstuvwxyz")}:
            return "choose a letter"
        if k == "choose":
            t = f"{'' if v.get('who', 'you') == 'you' else s(v['who']) + ' '}choose {offer(v['what'])}"
            t += ", next to those chosen before" if v.get("adds") else ""
            if v.get("or_more"):
                return t + (", or several" if v.get("count", 1) == 1 else ", any number")
            return t + (f", {n} different ones" if v.get("count", 1) != 1 else "") + (" at random" if v.get("random") else "") + (" in secret" if v.get("secret") else "")
        if k == "enter":
            t = "this enters" + (" tapped" if v.get("tapped") else "") + (" attacking" if v.get("attacking") else "") + "".join(f" with {val(m)} {kind} counters" for kind, m in v.get("counters", []))
            t += f" attached to {s(v['attached_to'])}" if "attached_to" in v else ""
            return f"put this into {ZONE[v['instead']]} instead" if "instead" in v else t
        if k == "sacrifice":
            # The filter is read as the player who does it.
            what = noun(v["what"])
            of = f" among {s(v['among'])}" if "among" in v else ""
            n = "any number of" if v.get("any_number") else n
            return f"{who}sacrifice {n} {what.replace('you control', 'they control') if who else what}{of}"
        if k == "sacrifice_objects":
            return f"sacrifice {s(v)}"
        if k == "search":
            to = {"battlefield": "onto the battlefield", "hand": "into your hand", "graveyard": "into your graveyard", "library": "on top of it"}[v["to"]]
            if who:
                to = to.replace("your", "their")
            return f"{who}search {'their' if who else 'your'} library for {n} {re.sub(r'(permanent|object) ', 'card ', noun(v['what'])) if 'that shares' in noun(v['what']) else noun(v['what']) + ' card'}, put it {to}{' tapped' if v.get('tapped') else ''}, shuffle"
        if k == "they_scry":
            return f"{self.sel(v['who'])} {'surveil' if v.get('surveil') else 'scry'} {self.val(v.get('count', 1))}"
        if k in ("scry", "surveil"):
            return f"{k} {val(v)}"
        if k == "become_blocked":
            return f"{s(v)} becomes blocked"
        if k == "fight":
            return f"{s(v[0])} fights {s(v[1])}"
        if k == "fight_each":
            return f"{s(v['each'])} fight, each with a different one of {s(v['different'])}"
        if k == "attach":
            return f"attach {s(v['what'])} to {s(v['to'])}"
        if k == "may" and isinstance(v["do"][0], dict) and [*v["do"][0]] == ["tap"] and v.get("otherwise") == [{"untap": v["do"][0]["tap"]}]:
            return f"tap or untap {s(v['do'][0]['tap'])}"
        if k == "may" and "otherwise" in v and "under" not in str(v["do"][0]) and [*v["otherwise"][0]] == ["put_on_library"] == [*v["do"][0]]:
            return f"{who}put {s(v['do'][0]['put_on_library']['what'])} on the top or bottom of its library".replace("has to", "chooses to")
        if k == "may" and who and [*v["do"][0]] == ["draw"] and "who" not in v["do"][0]["draw"]:
            return f"{who.replace('has to', 'may')}have you {self.all(v['do'])}" + (f", otherwise {self.all(v['otherwise'])}" if v.get("otherwise") else "")
        if k == "may" and v.get("villainous"):
            return f"{s(v['who'])} chooses: {self.all(v['do'])}, or {self.all(v['otherwise'])}"
        if k == "may":
            t = f"{who.replace('has to', 'may') or 'you may '}{re.sub(f"^({re.escape(who)}|that player (has to )?)", '', self.all(v['do'])) if who else self.all(v['do'])}"
            return t + (f", otherwise {self.all(v['otherwise'])}" if v.get("otherwise") else "")
        if k == "if":
            t = f"if {self.cond(v['is'])}: {self.all(v['then'])}"
            return t + (f"; otherwise {self.all(v['else'])}" if v.get("else") else "")
        if k == "note":
            return f"remember \"{v}\""
        if k == "lose_mana":
            return f"{self.sel(v)} loses all unspent mana"
        if k == "add_up":
            return f"add up {val(v)}"
        if k == "poison":
            return f"{who}get {n} poison counters"
        if k == "change_damage":
            if "amount" in v:
                return f"{change_of_damage(v['how'], 'for the next ' + val(v['amount']) + ' damage: if')},{self.until(v.get('until'))}"
            return f"{change_of_damage(v['how'], 'the next time' if v.get('next') else 'if')},{self.until(v.get('until'))}"
        if k == "prevent_damage":
            return f"prevent the next {val(v['amount'])} damage to {s(v['to'])} this turn"
        return f"{say(k)}: {s(v)}"

    def action(self, a):
        """A keyword action: "clash with an opponent"."""
        if isinstance(a, str):
            return say(a)
        k, v = only(a)
        if k == "plot":
            return f"{self.sel(v)} becomes plotted"
        if k == "suspend":
            return f"{self.sel(v)} gains suspend if it does not have it"
        if k in ("explore", "exert", "harness", "airbend", "clash", "detain"):
            v = {"what": v}
        elif not isinstance(v, dict) or "number" not in v and k not in ("connive", "investigate"):
            v = {"number": v} if k != "recruit" else {}
        n = self.val(v["number"]) if "number" in v else ""
        who = self.sel(v["what"]) if "what" in v else ""
        if k == "clash":
            return f"clash with {who}"
        if k == "blight":
            who = "" if v.get("who", "you") == "you" else self.sel(v["who"]) + ": "
            return f"{who}blight {n}"
        if k in ("earthbend", "airbend", "detain"):
            return f"{k} {n}{' on ' if n else ''}{who}"
        if k == "investigate":
            who = "" if v.get("who", "you") == "you" else self.sel(v["who"]) + ": "
            return f"{who}investigate" + (f" {n} times" if n else "")
        if k == "amass":
            return f"amass {v['word']} {n}"
        return f"{who or 'this'} {k}s {n}".strip() if k in ("explore", "connive", "endure", "exert") else f"{say(k)} {n}".strip()

    def how_many(self, v, else_):
        """ "up to 2 +1/+1", "any number of" """
        n = self.val(v["count"]) if "count" in v else "any number of" if v.get("up_to") else else_
        return ("up to " if v.get("up_to") and "count" in v else "") + n + " " + v.get("kind", "of any kind").replace("of any kind", "(of any kind)")

    def all(self, es):
        global NOW
        before, NOW = NOW, self
        # "You may draw 1; then discard 1": the second one happens anyway.
        nested = [isinstance(e, dict) and [*e][0] in NESTED for e in es]
        out = "".join(("" if i == 0 else "; then " if nested[i - 1] else ", then ") + self.effect(e) for i, e in enumerate(es))
        NOW = before
        return out


def offer(w):
    """What can be chosen."""
    if isinstance(w, str):
        return "a " + say(w)
    k, v = only(w)
    if k == "player":
        return f"a player out of {PLAIN.sel(v)}"
    if k == "number":
        return f"a number from {PLAIN.val(v[0])} to {PLAIN.val(v[1])}"
    if k == "unmarked_number":
        return f"a number from {v[0]} to {v[1]} that it is not marked with"
    if k == "name":
        return f"the name of a {noun(v)} card".replace("anything card", "card")
    if k == "name_of":
        return f"the name of one of {PLAIN.sel(v)}"
    if k == "counter_kind":
        return f"a kind of counter on {PLAIN.sel(v)}"
    if k == "new_counter_kind":
        return f"a kind of counter that {PLAIN.sel(v['without'])} does not have, out of {join(v['of'], 'or')}"
    if k == "new_creature_type_of":
        return f"a creature type of {PLAIN.sel(v)} that this hasn't noted yet"
    if k == "creature_type_but":
        return "a creature type except " + join(v, "and")
    return join([COLOR.get(x, x) for x in v], "or")


def mana_of(of):
    if isinstance(of, str):
        return {"chosen": "one mana of a chosen colour", "commander": "one mana of a colour of your commander",
                "produced": "one mana of a type that it gave", "noted": "the mana that this remembered last", "devotion": "mana of one color for your devotion to it"}[of]
    k, v = only(of)
    if k == "cost_of":
        return f"mana equal to the mana cost of {PLAIN.sel(v)}"
    if k == "type":
        return "{%s}" % v
    if k == "noted_colors":
        return f"one mana of a colour that you noted for cards named {v}"
    if k == "symbols_of":
        return f"one mana for each coloured symbol in the mana cost of {PLAIN.sel(v)}"
    if k == "each_color_of":
        return f"one mana of each colour that {PLAIN.sel(v)} has"
    if k == "colors_of":
        return f"one mana of a colour that {PLAIN.sel(v)} has"
    return f"one mana of a {'type' if 'type' in k else 'colour'} that a {noun(v)} could make"


def spend_on(on):
    if on == "anything_else":
        return "pay for anything else that is not a spell"
    if on in ("unlock", "turn_face_up"):
        return {"unlock": "unlock doors", "turn_face_up": "turn permanents face up"}[on]
    if on in ("costs_with_x", "costs_with_colorless", "foretell"):
        return {"costs_with_x": "pay costs that contain {X}", "costs_with_colorless": "pay costs that contain {C}", "foretell": "foretell cards"}[on]
    k, v = only(on)
    if k == "ability_called" and v == "cumulative_upkeep":
        return "pay cumulative upkeep costs"
    if k == "ability_called":
        return f"activate [{v}] abilities"
    if k in ("any_of", "all_of"):
        return join([spend_on(x) for x in v], "or" if k == "any_of" else "and")
    return f"cast {noun(v)} spells".replace("anything spells", "spells") if k == "spell" else f"activate abilities of {noun(v)}"


def mana_rule(r):
    t = f", only to {spend_on(r['only'])}" if "only" in r else ""
    if "gives" in r:
        until = " this turn" if r.get("until") else ""
        t += f"; a {noun(r['to']) + ' ' if 'to' in r else ''}spell that it is spent on {PLAIN.mods(r['gives'])}{until}"
    if r.get("not_generic"):
        t += "; it can't pay generic costs"
    if "when_spent" in r:
        b = r["when_spent"]
        more = " or an ability" if "to_abilities" in r else ""
        t += f"; when it is spent on a {noun(r['to']) + ' ' if 'to' in r else ''}spell{more}, {body(b)}"
    return t + ("; it stays until the end of the turn" if r.get("keeps") else "")


PLAIN = Say([])
# Whose targets a filter means.
NOW = PLAIN


def body(b):
    out = Say(b.get("targets", [])).all(b["effects"]) if b.get("effects") else ""
    if b.get("target_is_chosen"):
        out += " (the target is the chosen player from when this triggers)"
    if b.get("modes"):
        parts = [(f"(+ {cost(m['cost'])}) " if "cost" in m else f"({m['worth']} each) " if "worth" in m else "") + Say(m.get("targets", [])).all(m["effects"]) for m in b["modes"]]
        n = PLAIN.val(b.get("choose", 1)) + (" or none" if b.get("or_none") else "")
        if "at_least" in b:
            n = f"{PLAIN.val(b['at_least'])} to {n}"
        again = " (the same one again if you like)" if b.get("repeat") else f" (+ {cost(b['escalate'])} for each after the first)" if "escalate" in b else ""
        if any(t.get("apart") for m in b["modes"] for t in m.get("targets", [])):
            again += ", each with another target"
        again += {"ever": " that was not chosen before", "this_turn": " that was not chosen this turn"}.get(b.get("unchosen"), "")
        out += ("; " if out else "") + ("an opponent chooses" if b.get("opponent_chooses") else "choose") + f" {n}{again}{' at random' if b.get('random') else ''}: " + "; or ".join(parts)
    return out


WHO = {"you": "you", "opponent": "an opponent", "any": "anyone"}
TO = {"player": "a player", "you": "you", "opponent": "an opponent", "creature": "a creature", "player_or_planeswalker": "a player or planeswalker",
      "player_or_battle": "a player or battle", "opponent_or_battle": "an opponent or battle"}


TITLE = {"monarch": "the title of monarch", "initiative": "the initiative", "citys_blessing": "the blessing of the city", "enduring_story": "a story that lasts"}


def zones(z):
    return join([ZONE[x] for x in (z if isinstance(z, list) else [z])], "or")


def how_much(v):
    n = "" if "at_least" not in v else f"exactly {v['at_least']} " if v.get("at_most") == v["at_least"] else f"{v['at_least']} or more "
    return n + ("combat " if v.get("combat_only") else "noncombat " if v.get("noncombat_only") else "")


def when(t):
    if t == "time_changes":
        return "when day turns into night or night into day"
    if isinstance(t, str):
        return say(t)
    k, v = only(t)
    if k == "any_of":
        return " or ".join(when(e) for e in v)
    if k == "causes_trigger":
        return f"{when(v['by'])} and an ability{'' if v.get('of_any') else ' of that permanent'} triggers because of it"
    if k == "step_begins":
        w = {"you": "your", "opponent": "each opponent's"}.get(v.get("whose", "you"), "each")
        return f"at {w} {say(v['step'])}"
    if k == "deals_damage":
        to = "" if v.get('to', 'anything') == "anything" else f" to {TO[v['to']]}"
        return f"when {noun(v['source'])} deals {how_much(v)}damage{to}"
    if k == "is_dealt" and v.get("source"):
        by = noun(v["by"]) if "by" in v else "a source"
        return f"when {'a spell' if v.get('by') == {'in_zone': 'stack'} else by} deals {how_much(v)}damage to {noun(v['what'])}" + (", which is its target" if v.get("aimed") else "")
    if k == "is_dealt":
        return f"when {noun(v['what'])} is dealt {how_much(v)}damage" + (f" by {noun(v['by'])}" if "by" in v else "")
    if k == "while_here":
        return when(v) + " since this came"
    if k == "caused":
        who = {"you": " of yours", "opponent": " of an opponent"}.get(v.get("by"), "")
        what = f"{noun(v['of'])} spell" if "of" in v else "spell or ability"
        return f"{when(v['event'])} because of a {what}{who}"
    if k in ("countered", "destroyed"):
        return f"when {noun(v).replace(' permanent', '')} is {k}"
    if k == "regenerates":
        return f"when {noun(v['what'])} regenerates{' this way' if v.get('this_way') else ''}"
    if k == "loses_control":
        to = f" and {WHO[v['to']]} gets it" if "to" in v else ""
        return f"when {WHO[v.get('who', 'you')]} loses control of {noun(v['what'])}{to}"
    if k == "player_loses_counters":
        return f"when {WHO[v.get('who', 'you')]} pays or loses {v['kind']} counters"
    if k == "mills":
        return f"when {WHO[v.get('who', 'you')]} mills {noun(v.get('what', 'any')).replace('anything', 'a card')}"
    if k == "becomes_attached":
        return f"when {noun(v['what'])} becomes attached to {noun(v.get('to', 'any'))}"
    if k == "becomes_unattached":
        return f"when {noun(v['what'])} is no longer attached to {noun(v.get('from', 'any'))}"
    if k == "draws_card":
        first = "the first card of the draw step" if v["first_of_draw_step"] else "a card other than the first one of their draw step"
        return f"when {WHO[v.get('who', 'you')]} draws {first}"
    if k == "blocks_one":
        return f"when {noun(v['who'])} blocks {noun(v.get('what', 'any'))}"
    if k == "blocked_by_many":
        return f"when {noun(v['who'])} becomes blocked by {v['at_least']} or more creatures"
    if k == "blocked_by":
        return f"when {noun(v.get('by', 'any'))} blocks {noun(v['who'])}"
    if k == "casts_spell":
        t = f"when {WHO[v.get('who', 'you')]} casts {'or copies ' if v.get('copies') else ''}{noun(v.get('what', 'any')).replace('anything', 'a')} spell"
        return t + (f" that targets {noun(v['targets'])}" if "targets" in v else "")
    if k == "copies_spell":
        return f"when {WHO[v.get('who', 'you')]} copies {noun(v.get('what', 'any')).replace('anything', 'a')} spell"
    if k == "activates":
        t = f"when {WHO[v.get('who', 'you')]} use{'' if v.get('who', 'you') == 'you' else 's'} " + (f"[{v['called']}] ability" if "called" in v else "an ability")
        t += (f" of {noun(v['of'])}" if "of" in v else "") + (" that isn't a mana ability" if v.get("not_mana") else "") + (
            " with X in its cost" if v.get("x_in_cost") else "") + (f" of a card in {zones(v['from'])}" if "from" in v else "")
        t += f" with{'' if v['with_tap'] else 'out'} tapping in its cost" if "with_tap" in v else ""
        return t + (f" that targets {noun(v['targets'])}" if "targets" in v else "")
    if k == "state":
        return f"as soon as {NOW.cond(v)}"
    if k == "put_on_stack":
        return f"when a {noun(v).replace('object', 'spell or ability')} is put onto the stack"
    if k == "chooses_targets":
        no = f", unless an ability of {noun(v['except_by'])} changes them" if "except_by" in v else ""
        return f"when {WHO[v.get('who', 'any')]} chooses one or more targets{no}"
    if k == "becomes_target":
        what = [noun(v["what"])] if v["what"] != {"not": "any"} else []
        what += [f"{noun(v['what'])} spell"] if v.get("spells") else []
        what += [WHO[v["player"]]] if "player" in v else []
        return f"when {' or '.join(what)} becomes a target" + (" of an opponent" if v["by"] == "opponent" else " of yours" if v["by"] == "you" else "") + (
            "" if "of" not in v else " of a spell" if v["of"] == SPELL else " of an ability" if v["of"] == {"any_of": SPELL["not"]["any_of"]} else
            f" of an {v['of'].replace('_', ' ')}" if isinstance(v["of"], str) else
            f" of a {v['of']['ability_called'].replace('_', ' ')} ability" if "ability_called" in v["of"] else f" of a spell that is {noun({'all': v['of']['all'][:-1]})}")
    if k == "attack_with":
        n = f"exactly {v['at_least']}" if v.get("exactly") else f"{v.get('at_least', 1)} or more"
        t = f"when {WHO[v.get('who', 'you')]} attacks with {n} {noun(v.get('what', 'any')).replace('anything', 'creatures')}"
        return t + (", this among them" if v.get("this") else "") + (f" and total power {v['total_power']} or more" if "total_power" in v else "")
    if k == "attacks_player":
        return f"when {noun(v['what'])} attacks {WHO[v['whom']]}" + (" or their planeswalker" if v.get("planeswalkers") else "")
    if k == "attacks_a":
        return f"when {noun(v['what'])} attacks {noun(v['permanent'])}"
    if k in ("turned_face_up", "unblocked"):
        return f"when {noun(v)} is " + ("turned face up" if k[0] == "t" else "not blocked")
    if k == "moves":
        t = f" from {zones(v['from'])}" if "from" in v else ""
        to = v["to"] if isinstance(v.get("to"), list) else [v["to"]] if "to" in v else []
        return f"when {noun(v['what'])} is put" + t + (f" into {join([ZONE[z] for z in to], 'or')}" if to else " anywhere else")
    if k in ("does", "becomes"):
        what = "" if v.get("what", "any") == "any" and "who" in v else noun(v.get("what", "any"))
        if v["word"].endswith(" sticker"):
            what = "on " + (what or "something")
        who = f"{WHO[v['who']]} {plain_verb(v['word']) if v['who'] == 'you' else v['word']}" if "who" in v else ""
        if "who" in v and what == "this" and re.search(r"\b(its|this)\b", v["word"]):
            what = ""
        to = f" {noun(v['to'])}" if "to" in v else ""
        return f"when {who} {what if 'who' in v else what + ' ' + ('becomes ' if k == 'becomes' else '') + v['word'] + to}".replace("  ", " ").strip()
    if k == "chapter":
        return "chapter " + join([str(x) for x in v])
    if k == "gets_counters":
        who = {"you": "you put", "opponent": "an opponent puts"}.get(v.get("by"))
        t = f"when {who} {v.get('kind', '')} counters on {noun(v['what'])}" if who else f"when {noun(v['what'])} gets {v.get('kind', '')} counters"
        return t.replace("  ", " ") + (f" and has {v['reaches']} then" if "reaches" in v else "")
    if k == "loses_counters":
        return f"when {'the last ' if v.get('last') else ''}{v.get('kind', '')} counters are taken from {noun(v['what'])}"
    if k == "player_gets_counters":
        by = {"you": "you give", "opponent": "an opponent gives"}.get(v.get("by"))
        who = WHO[v.get("who", "you")]
        return (f"when {by} {who} {v.get('kind', '')} counters" if by else f"when {who} gets {v.get('kind', '')} counters").replace("  ", " ")
    if k == "gains_title":
        return f"when {WHO[v.get('who', 'you')]} gets {TITLE[v['title']]}".replace("you gets", "you get")
    if k == "unlocks":
        what = {"this_door": "this door", "whole_room": "the last locked door of a Room"}[v["what"]]
        who = WHO[v.get("who", "you")]
        return f"when {who} unlock{'' if who == 'you' else 's'} {what}"
    if k in ("ring_tempts", "ventures", "completes_dungeon"):
        t = {"ring_tempts": "the Ring tempts {}", "ventures": "{} venture into a dungeon", "completes_dungeon": "{} complete a dungeon"}[k]
        return "when " + t.format(WHO[v])
    if k == "flips_coin":
        return f"when {WHO[v.get('who', 'you')]} " + {None: "flips a coin", True: "wins a coin flip", False: "loses a coin flip"}[v.get("won")]
    if k == "rolls_dice":
        low, high = v.get("at_least"), v.get("at_most")
        more = f" with a {low}" if low and low == high else f" with {low} or more" if low else f" with {high} or less" if high else ""
        more += " with the highest number" if v.get("highest") else ""
        more += f" that shows {v['natural']}" if "natural" in v else ""
        more = f" with a {low} or {high}" if low and high == low + 1 else more
        return f"when {WHO[v.get('who', 'you')]} {'roll' if v.get('who', 'you') == 'you' else 'rolls'} a die{more}{' to visit their Attractions' if v.get('to_visit') else ''}"
    if k == "taps_for_mana":
        what, mana = noun(v.get("what", "any")), mana_of(v["mana"]).replace("one mana", "mana") if "mana" in v else "mana"
        who = WHO[v.get("who", "any")]
        if v.get("in_any_way"):
            return f"when an ability of {what} gives {who} {mana}"
        return f"when {who} tap{'' if who == 'you' else 's'} {what} for {mana}"
    if k == "damage_prevented":
        return f"when damage that would be dealt to {say(v['to'])} is prevented"
    if k == "is_dealt_excess":
        return f"when {noun(v['what'])} is dealt excess {'noncombat ' if v.get('noncombat_only') else ''}damage"
    if k == "creates":
        return f"when {WHO[v.get('who', 'you')]} creates {noun(v.get('what', 'any')).replace('anything', 'a token')}"
    if k in ("sacrifices", "discards_one", "cycles", "plays_land"):
        what = noun(v.get("what", "any")).replace("anything", "land" if k == "plays_land" else "a card")
        verb = {"discards_one": "discards", "plays_land": "plays"}.get(k, k)
        return f"when {WHO[v.get('who', 'you')]} {verb} {what}" + (f" from {zones(v['from'])}" if "from" in v else "")
    if isinstance(v, str) and v in WHO and k in ("gains_life", "loses_life", "draws", "discards", "commits_crime", "scries", "surveils", "searches_library", "proliferates",
                                               "shuffles", "loses_game"):
        return f"when {WHO[v]} {say(k)}"
    return f"when {noun(v)} {say(k)}"


# The conditions that the card being described remembers from when it was cast.
NOTES = []
COUNTED = []


def part(c):
    if isinstance(c, str):
        return {"tap": "tap", "untap": "untap", "return_this": "return this to its owner's hand", "loyalty_minus_x": "-X", "nonzero_x": "X is not 0",
                "only_chosen_color": "with mana of the chosen color only", "different_names": "all of them with different names",
                "same_owner": "all of them from one player", "less_its_cost": "which takes its mana cost off the cost", "plus_its_cost": "pay its mana cost",
                "reveal_hand": "reveal your hand", "reveal_this": "reveal this card", "this_to_bottom": "put this on the bottom of its owner's library"}.get(c) or say(c)
    k, v = only(c)
    if k == "sharing":
        return f"all of them with the same {say(v)}"
    if k == "x_is_one_of":
        return f"X is {PLAIN.val(v['value'])} for one of {PLAIN.sel(v['among'])}"
    if k == "generic":
        return f"as much mana as {PLAIN.val(v)}"
    if k == "x_at_most":
        return f"X is at most {PLAIN.val(v)}"
    n = PLAIN.val(v.get("count", 1)) if isinstance(v, dict) else ""
    if k == "mana":
        return v
    if k == "waterbend":
        return f"waterbend {v}"
    if k == "x_of":
        return f"with only {join([COLOR[x] for x in v], 'or')} mana for X"
    if k == "mana_x_times":
        return f"{v} any number of times"
    if k == "its_mana":
        less = f" less {v['less']}" if v.get("less") else ""
        less += " (you may tap artifacts and creatures to pay for generic mana)" if v.get("waterbend") else ""
        whose = f"the %s of {NOW.sel(v['of'])}" if "of" in v else "its %s"
        return "as much generic mana as " + whose % "mana value" + less if v.get("as_generic") else whose % "mana cost" + less
    if k == "to_do":
        return f"what it costs to {say(v['action'])} {NOW.sel(v['with'])}"
    if k == "loyalty":
        return f"{v:+d}"
    if k == "pay_life":
        return f"pay {PLAIN.val(v)} life"
    if k in ("mill", "exile_top"):
        return f"{'mill' if k == 'mill' else 'exile from the top of the library'} {PLAIN.val(v)}"
    if k == "one_of":
        return "either " + " or ".join(cost(x) for x in v)
    if k == "discard":
        return f"discard {n} {noun(v.get('what', 'any')).replace('anything', '')}".strip() + (" at random" if v.get("random") else "")
    if k == "named":
        return ""
    if k == "do":
        return " and ".join(PLAIN.effect(x) for x in v)
    if k == "exile" and "mana_value" in v:
        return f"exile cards with total mana value {PLAIN.val(v['mana_value'])} or more from {ZONE[v.get('from', 'graveyard')]}"
    if k == "exile" and "or_from" in v:
        part_of = join([ZONE[v.get("from", "graveyard")], ZONE[v["or_from"]]], "or")
        many = f", as many as it takes until {PLAIN.cond(v['until'])}" if "until" in v else ""
        return f"exile {'any number of' if many else n} {noun(v.get('what', 'any')).replace('anything', 'cards')} from {part_of}{many}"
    if k == "exile" and "until" in v:
        return f"exile any number of {noun(v.get('what', 'any')).replace('anything', 'cards')} from {ZONE[v.get('from', 'graveyard')]}, as many as it takes until {PLAIN.cond(v['until'])}"
    if k == "exile":
        top = "the top " if v.get("top") else ""
        return f"exile {top}{n} {noun(v.get('what', 'any')).replace('anything', 'cards')} from {ZONE[v.get('from', 'graveyard')]}"
    if k == "put":
        to = "on the bottom of its owner's library" if v.get("bottom") else "on top of its owner's library" if v["to"] == "library" else f"into its owner's {v['to']}"
        return f"put {n} {noun(v.get('what', 'any')).replace('anything', 'cards')} from {ZONE[v['from']]} {to}"
    if k == "behold":
        return f"behold {n} {noun(v['what'])}" + (f" (or such a card from {ZONE[v['from']]})" if "from" in v else "") + (" and exile it" if v.get("exile") else "")
    if k == "sacrifice" and "power" in v:
        return f"sacrifice any number of {noun(v['what'])} with total power {PLAIN.val(v['power'])} or more"
    if k == "pay_counters":
        return f"pay {n} {v['kind']}"
    if k in ("remove_counters", "add_counters"):
        t = f"{k[:-9]} {n} {v.get('kind', '(any kind)')} counters"
        return t + (f" from {noun(v['from'])}" if "from" in v else f" on {noun(v['on'])}" + (" (of any player)" if v.get("anyones") else "") if "on" in v else "")
    if k == "do":
        return PLAIN.all(v)
    if k == "less_for_it":
        return f"which takes {PLAIN.val(v)} off the cost"
    verb = {"tap_others": "tap", "untap_others": "untap", "return": "return to hand:"}.get(k, k)
    if "power" in v:
        n = f"any number (total power {PLAIN.val(v['power'])}) of"
    return f"{verb} {n} {noun(v['what'])}"


def spells(f, you="you cast"):
    """ "creature spells you cast" """
    parts = f.get("all", [f]) if isinstance(f, dict) else [f]
    first = [p["first_each_turn"] for p in parts if isinstance(p, dict) and "first_each_turn" in p]
    if first:
        return "the first " + re.sub(r"\bspells\b", "spell", spells({"all": [first[0], {"controller": "you"}]}, you)) + " each turn"
    t = noun(f).replace("anything", "").replace("you control", you)
    t = re.sub(r"( you cast| cast from| with | that | not |$)", r" spells\1", t, count=1)
    return re.sub(r"^object | (?= )", "", t).strip()


def elsewhere(zones, f):
    """What a static ability is about that works on cards and spells."""
    if zones == ["stack"]:
        return spells(f)
    where = "outside the battlefield" if len(zones) > 2 else "in " + join([ZONE.get(z, z) for z in zones], "or")
    t = noun(f).replace("anything", "")
    t = "your " + t.replace(" you own", "", 1) if " you own" in t else t
    return re.sub(r"\bobject | (?= )", "", f"{t} cards {where}").strip()


STEP = {"begin_combat": "combat phase"}
RULE = {"no_max_hand_size": "no maximum hand size", "blocks_chosen_by_attacker": "the attacking player chooses how creatures block", "plays_instead_of_countering": "may play for free whatever a spell or ability of theirs would counter, which is exiled", "hand_revealed": "play with the hand revealed", "discards_on_library": "may put what an effect makes you discard on top of the library", "others_graveyards": "may use cards in other graveyards as though they were in their own", "any_number_of_lands": "may play any number of lands", "cant_play_lands": "can't play lands",
        "ignores_hexproof_of_opponents": "can target opponents as though they didn't have hexproof", "cant_gain_life": "can't gain life", "cant_lose_life": "can't lose life", "pays_life_from_library": "pays life by exiling that many cards from the top of the library instead, if there are enough", "survive_damage": "keep at least 1 life when dealt damage",
        "blocks_in_piles": "put their creatures into one pile for each attacker instead of declaring blockers, and chance says which pile blocks which attacker",
        "assigns_attackers_damage": "assign the combat damage of creatures that attack you among their blockers",
        "no_loss_from_life": "don't lose for having no life left", "cant_lose": "can't lose the game", "cant_win": "can't win the game",
        "cant_get_counters": "can't get counters", "cant_search": "can't search libraries", "faces_choices_again": "faces each villainous choice once more", "cant_make_themselves_search": "can't be made to search their library by what they control themselves", "cant_phase_in": "can't have permanents phase in", "mana_burns": "loses as much life as the unspent mana that goes away",
        "votes_chosen_by_you": "vote as you choose", "attacks_chosen_by_you": "attack with the creatures that you choose",
        "blocks_chosen_by_you": "block as you choose", "wins_first_flips": "win the first coin flips each turn", "draws_from_bottom": "draw cards from the bottom of the library", "draws_instead_of_scrying": "draw that many cards instead of scrying", "skips_extra_turns": "skips extra turns", "proliferates_twice": "proliferates twice each time",
        "damage_costs_no_life": "don't lose life when they are dealt damage", "damage_as_infect": "are dealt damage as though its source had infect",
        "damage_as_wither": "have damage dealt to their creatures as though its source had wither", "gains_life_from_radiation": "gain the life that they would lose from rad counters",
        "copies_spells_once_more": "copies spells once more each time, with new targets if they like"}


def player_rule(r):
    if isinstance(r, dict) and "change_cost" in r:
        return cost_change(r["change_cost"])
    if isinstance(r, str):
        return RULE.get(r) or say(r)
    k, v = only(r)
    if k == "cant_get_more":
        return f"can't get more {v} counters"
    if k == "extra_vote":
        return ("may " if v.get("optional") else "") + "vote once more"
    if k == "may_add_cost":
        c = v["cost"]
        return f"may pay {cost(c['cost'])} more {'any number of times ' * bool(c.get('any_number'))}for {noun(v['what'])} spells ({c['name']})"
    if k == "taps_others":
        return f"may use {{T}} abilities for mana of {noun(v['what'], True)} that others control, only to {spend_on(v['only'])}"
    if k == "reveals":
        return f"play with {noun(v)} in their hand revealed"
    if k == "venture_limit":
        return f"can venture into the dungeon at most {v} time{'s' * (v != 1)} each turn"
    if k in ("protection", "hexproof_from"):
        return f"{k.split('_')[0]} from {noun(v)}"
    if k == "spells_gain":
        the = "the next " + re.sub(r"\bspells\b", "spell", spells(v["what"], "")) + " cast" if v.get("next") else spells(v["what"], "") + " cast"
        return f"{the}: {PLAIN.mods(v['gives'])}"
    if k == "may_play":
        return may_play_rule(v)
    if k == "before_untapping":
        return f"before they untap their permanents, {PLAIN.all(v)}"
    if k == "cant_pay_with":
        what = ["pay life"] * bool(v.get("life")) + ([f"sacrifice {noun(v['sacrifices'])}"] if "sacrifices" in v else [])
        return f"can't {join(what, 'or')} to cast spells or activate abilities" + (" that aren't mana abilities" if v.get("but_mana") else "")
    if k == "more_devotion":
        return f"devotion to each color is {v} greater"
    if k == "change_scry" and v.get("surveil"):
        return f"surveils {v.get('plus', 0)} more"
    if k in ("max_hand_size", "change_hand_size"):
        return f"maximum hand size {'' if k[0] == 'm' else 'changed by '}{PLAIN.val(v)}"
    if k == "searches_top":
        return f"search only the top {PLAIN.val(v)} cards of a library"
    if k == "extra_lands":
        return f"may play {v} more land{'s' * (v != 1)} each turn"
    if k == "cant_cast":
        t = f"can't cast {noun(v.get('what', 'any')).replace('anything', '')} spells".replace("  ", " ")
        t += f" from {join([ZONE.get(z, z) for z in v['from']], 'or')}" if "from" in v else ""
        if v.get("from_now"):
            return t + (f" beyond {v['limit']} more this turn" if v.get("limit") else "")
        return t + (f" beyond {v['limit']} each turn" if "limit" in v else "")
    if k == "cant_enter":
        return f"{noun(v.get('what', 'any'), True)} can't enter the battlefield{' from ' + join([ZONE.get(z, z) for z in v['from']], 'or') if 'from' in v else ''}"
    if k == "cant_be_made_to":
        return f"effects of opponents can't make them {join(v, 'or')}"
    if k == "cant_play":
        return f"can't play {re.sub('card$', 'land', noun(v))}"
    if k == "cast_as_sorcery":
        return f"can cast {noun(v).replace('anything', '')} spells only when they could cast a sorcery".replace("  ", " ")
    if k == "cant_activate":
        t = f"can't activate {v['called'] + ' ' if 'called' in v else ''}abilities of {noun(v.get('what', 'any'))}" + (" in any zone" if v.get("cards") else "")
        t += f", except for {v['except_called']} abilities" if "except_called" in v else ""
        return t + ("" if v.get("mana") or v.get("called") == "loyalty" else ", except for mana")
    if k == "spells_cant_be_countered":
        return f"{noun(v).replace('anything', '')} spells can't be countered".strip()
    if k == "cant_be_countered":
        which = {} if "by" not in v else v["by"]
        kinds = join([PLAIN.kind(x).replace("target ", "") for x in v["what"].get("any_of", [v["what"]])], "or")
        return f"{kinds} can't be countered" + (f" by {noun(which.get('from', 'any')).replace('anything', '')} {which.get('only', 'spells or abilities')}" if which else "")
    if k == "cant_be_attacked":
        return f"{noun(v.get('by', {'type': 'creature'}))} can't attack them" + (" or their planeswalkers" if v.get("planeswalkers") else "") + (" or battles" if v.get("battles") else "")
    if k == "draw_limit":
        return f"can't draw more than {v} cards each turn"
    if k == "plots_from_library":
        price = v["plot"]
        price = "its mana cost" if price == [{"its_mana": {}}] else costs(as_list(price))
        return f"the top card of their library has plot for {price}, and they may plot nonland cards from there"
    if k == "may_do":
        return f"can do this at any time ({costs(as_list(v['cost']))}): {PLAIN.all(v['do'])}"
    if k == "damage_leaves":
        return f"keep at least {v} life when dealt damage if they have that much"
    if k == "instead_of_losing":
        return f"{'the next time' if v.get('once') else 'if'} they would lose the game, this happens instead: " + NOW.all(v["do"])
    if k == "instead_of_draw":
        n = v.get("at_least")
        if "cycling" in v:
            return f"if they would draw a card by cycling {noun(v['cycling'])}, this happens instead: {NOW.all(v['do'])}"
        what = "a card" if n is None else f"{n} or more cards"
        if v.get("once"):
            t = f"the next time they would draw {what}"
        else:
            t = f"{'the first time each turn that' if v.get('first') else 'if'} they would draw {what}"
        t += ", except the first one in their draw step" if v.get("except_first_in_draw_step") else ""
        return t + (", they may instead do this: " if v.get("optional") else ", this happens instead: ") + (NOW.all(v["do"]) if v["do"] else "nothing")
    if k == "controlled_while_searching":
        return "makes no decisions while searching their own library, you do"
    if k == "exiles_what_they_find":
        return "exiles what they find in their own library, and you may play it from there with mana of any color"
    if k == "special_action":
        does = {"plot": "plotting cards", "unlock": "unlocking doors", "foretell": "foretelling cards", "morph": "turning creatures face up"}[v["name"]]
        less = v.get("less", 0)
        t = f"{does} costs {{{abs(less)}}} {'less' if less > 0 else 'more'}" if less else does
        return t + (f"{' and' if v.get('less') else ''} can be done in any turn" if v.get("any_turn") else "")
    if k == "untaps_at_most":
        return f"can't untap more than {PLAIN.val(v['count'])} {noun(v.get('what', 'any'))} during their untap steps"
    if k == "may_skip_step":
        return f"may skip any {STEP.get(v['step'], say(v['step']) + ' step')}, and for that: {NOW.all(v['do'])}"
    if k == "may_skip_turn":
        return f"may skip any turn, and for that: {NOW.all(v['do'])}"
    if k == "skip_step":
        return f"skips every {STEP.get(v, say(v) + ' step')}"
    if k == "mana_becomes":
        return f"unspent mana that would go away becomes {{{v}}} instead"
    if k == "keeps_mana":
        return "keeps unspent mana of the types " + " ".join(v)
    if k == "attack_cost":
        return attack_cost(v, "them", "their")
    if k == "block_cost":
        return f"pays {PLAIN.toll(v)} for each creature that they block with"
    if k == "max_attackers":
        return f"can't be attacked by more than {v} creature{'s' * (v != 1)} each combat"
    if k == "must_attack_with_one":
        whom = "" if v is True else f" {PLAIN.sel(next(iter(v.values())))}" + (" or a planeswalker they control" if "near" in v else "")
        return f"has to attack{whom} with at least one creature each combat if able"
    if k == "cant_gain_title":
        return f"can't get {TITLE[v]}"
    if k in ("attacks_with_at_most", "blocks_with_at_most"):
        return f"can't {k[:6].rstrip('s')} with more than {v} creature{'s' * (v != 1)} each combat"
    if k == "blocks_in_all":
        return f"can't block if {v} creature{'s' * (v != 1)} of all players would already block"
    if k == "shuffled_instead_of_entering":
        return f"{noun(v['what'])} that would enter from {' or '.join(v['from'])}, or that was cast from there, is shuffled into its owner's library instead"
    if k == "exiled_unless_cast":
        return f"{noun(v)} that would enter without being cast is exiled instead"
    if k == "activates_as_instant":
        return f"may use {v['called']} abilities" + (f" of {noun(v['of'])}" if "of" in v else "") + " at any time that an instant can be cast"
    if k == "pays_life_for":
        if "spells" in v:
            return f"may pay 2 life for one {COLOR[v['color']]} mana symbol in the cost of each {noun(v['spells'])} spell"
        return f"may pay 2 life for each {COLOR[v['color']]} mana symbol in a cost"
    if k == "change_mill":
        return f"mills {more(v)}"
    if k == "change_scry":
        return f"scries {more(v)}"
    if k == "discards_on_library_for":
        return f"may put what a spell or ability of {'an opponent' if v == 'opponent' else v} makes them discard on top of the library"
    if k == "instead_of_no_life":
        return "if they would have 0 or less life, this happens instead: " + NOW.all(v)
    if k == "exiled_instead_of_graveyard":
        return f"exile {noun(v)} instead of putting it into your graveyard"
    if k == "cant_be_target_of":
        return untargetable(v)
    if k == "cant_target":
        return f"can't target {noun(v)}"
    if k == "spared_by_triggers":
        return f"triggered abilities of yours can't make you sacrifice or exile {noun(v)}"
    if k == "must_target":
        return f"have to choose at least one {noun(v)} as a target of spells and activated abilities if that is possible"
    if k == "hits_as_unblocked":
        return f"{noun(v)} deals combat damage as if nothing blocked it"
    if k == "spared_by_triggers":
        return f"triggered abilities of yours can't make you sacrifice or exile {noun(v)}"
    if k == "no_legend_rule":
        return f"the legend rule is not for {noun(v)}"
    if k == "cant_prevent_combat_damage":
        return "combat damage" + ("" if v == "any" else f" from {noun(v)}") + " can't be prevented"
    if k == "ignores_shroud":
        return f"can target {noun(v)} as though it didn't have shroud"
    if k == "change_mana":
        return change_of_mana({"who": "you", **v})
    if k == "ignores_hexproof":
        return f"can target {noun(v)} as though it didn't have hexproof"
    if k == "sees_top_card" and v.get("by_you"):
        return "let you look at the top card of their library any time"
    if k == "sees_top_card":
        return "may look at the top card of the library any time" if not v.get("everyone") else "plays with the top card of the library revealed"
    if k == "may_look_at":
        return f"may look at {noun(v)}"
    if k == "cant_prevent_damage":
        return "damage" + ("" if v == "any" else f" from {noun(v)}") + " can't be prevented"
    return f"{say(k)} {say(v)}"


def may_play_rule(v):
    """Playing cards from unusual places, or for something else."""
    what = noun(v["what"]).replace("anything", "") if "what" in v else ""
    t = f"may play {what} cards" if v.get("from") not in (None, "hand") else f"may cast {what} spells"
    if "from" in v:
        t += " from " + ("the top of the library" if v["from"] == "library" else ZONE[v["from"]])
    t += " of any player" if v.get("anyones") else ""
    t += " without paying the mana cost" if v.get("free") else ""
    t += f" for {cost(v['cost'])} instead of the mana cost" if "cost" in v else ""
    t += f" for {cost(v['plus'])} in addition" if "plus" in v else ""
    t += " at any time" if v.get("flash") else ""
    t += f", with {any_mana(v)}" if "any_mana" in v else ""
    t += ", which are then exiled instead of going to a graveyard" if v.get("exile_after") else ""
    t += f", which get: {PLAIN.mods(v['gives'])}" if "gives" in v else ""
    t += f", by its {say(v['way'])} ability" if "way" in v else ""
    t += f". If they do: {NOW.all(v['then'])}" if "then" in v else ""
    return ("once each turn, " if v.get("once") else "") + t.replace("  ", " ")


def any_mana(v):
    """What may be spent as though it were something else."""
    return f"{v['any_mana']} mana as though it were of any color" if v["any_mana"] in ("snow", "colorless") else f"mana as though it were of any {v['any_mana']}"


def cost_change(v, own=False):
    """What costs more or less. `own` is for the cost of the ability itself."""
    of = PLAIN
    who = v.get("who", "you")
    if own:
        what = "costs"
    elif "spells" in v:
        what = "this costs" if v["spells"] == "this" else noun(v["spells"]).replace("anything", "") + " spells " + \
            {"you": "you cast", "opponent": "opponents cast", "any": "everyone casts"}[who] + " cost"
    else:
        f = v["abilities"]
        what = "activated abilities" + ("" if f == "any" else " of " + noun(f)) + \
            {"you": " that you activate", "opponent": " that opponents activate", "any": ""}[who] + " cost"
    if "called" in v:
        what = f"[{v['called']}] " + what
    if "from" in v:
        what += " (from " + " or ".join(ZONE.get(z, "the " + z + " zone") for z in v["from"]) + ")"
    parts = []
    if "by" in v:
        by = v["by"]
        first = by.get("times", [0])[0] if isinstance(by, dict) else by
        less = isinstance(first, int) and first < 0
        n = by if not less else -by if isinstance(by, int) else by["times"][1] if first == -1 else {"times": [-first, by["times"][1]]}
        parts.append(f"{of.val(n)} generic mana {'less' if less else 'more'}")
    for k in ("more", "less"):
        if k in v:
            parts.append(f"{v[k]} {k}" + (f" for each of {of.val(v['times'])}" if "times" in v else ""))
    if "instead" in v:
        parts.append(f"{v['instead']} instead")
    if "plus" in v:
        parts.append(f"{cost(v['plus'])} on top" + (f" for each of {of.val(v['times'])}" if "times" in v else ""))
    if "less_cost_of" in v:
        parts.append(f"less by the mana cost of {of.sel(v['less_cost_of'])}")
    if "at_least" in v:
        parts.append(f"at least {v['at_least']} mana")
    t = what + " " + " and ".join(parts)
    t += f" if its {v['of_extra']} cost is paid (at most the generic mana of that cost)" if "of_extra" in v else ""
    t += " for each target beyond the first" if v.get("each_target") else ""
    t += f" for each {{{v['each_symbol']}}} in the mana cost or the activation cost" if "each_symbol" in v else ""
    if "targets" in v:
        t += f" if it targets {str(v['targets_at_least']) + ' ' if 'targets_at_least' in v else ''}{noun(v['targets'])}"
    t += f" if it targets {PLAIN.sel(v['targets_these'])}" if "targets_these" in v else ""
    t += (" for each target" if v["for_targets"] == "any" else f" for each {noun(v['for_targets'])} that it targets") if "for_targets" in v else ""
    t += f" if {of.cond(v['if'])}" if "if" in v else ""
    t += " (only colored mana)" if v.get("only_colored") else ""
    t += " (not mana abilities)" if v.get("except_mana") else ""
    return (t + (f" (never to less than {v['keeps']} mana)" if v.get("keeps") else "")).strip()


def player_rules(v):
    return f"for {PLAIN.sel(v.get('who', 'you')) if NOW is PLAIN else NOW.sel(v.get('who', 'you'))}: " + join([player_rule(r) for r in v["rules"]])


def as_list(cost):
    return [{"mana": cost}] if isinstance(cost, str) else cost


def costs(cs):
    return ", ".join(p for p in map(part, cs) if p)


def cost(c):
    return c if isinstance(c, str) and c[:1] == "{" else costs(c if isinstance(c, list) else [c])


def more(v):
    """ "twice as much", "2 more", "half" """
    if v.get("half"):
        return "half as much, rounded down"
    if v.get("times") == 0:
        return "none"
    if "becomes" in v:
        return f"only {v['becomes']}" + (", and no more of them this turn" if v.get("no_more_this_turn") else "")
    out = [{2: "twice", 3: "three times"}.get(v["times"], f"{v['times']} times") + " as much"] if v.get("times", 1) != 1 else []
    plus = v.get("plus", 0)
    if isinstance(plus, int) and plus:
        out.append(f"{abs(plus)} {'more' if plus > 0 else 'less'}")
    elif plus:
        out.append(f"{PLAIN.val(plus)} more")
    return join(out)


def attack_cost(v, them, their):
    what = [them] * v.get("player", True) + [f"{their} {x}" for x in ("planeswalkers", "battles") if v.get(x)]
    who = noun(v["by"]) if "by" in v else "creatures"
    return f"{who} can't attack {join(what, 'or')} unless their controller pays {PLAIN.toll(v)} for each"


def with_if(t, v):
    return t + (f", if {PLAIN.cond(v['if'])}" if "if" in v else "")


def change_of_tokens(v):
    who = WHO[v.get("who", "you")]
    what = noun(v.get("what", "any")).replace("anything", "tokens")
    names = lambda l: join([f"[{x}]" for x in l])
    out = [more(v)] if more(v) else []
    if v.get("also"):
        out.append(("as many " if v.get("as_many") else "one ") + names(v["also"]) + " as well")
    if v.get("yours"):
        out.append("under your control")
    if "may_be" in v:
        how, which = only(v["may_be"])
        which = f"copies of one of {PLAIN.sel(which)}" if how == "copies_of" else " or ".join(names([x]) for x in which)
        return with_if(f"if {who} would create {what}, {who} may create as many {which} instead", v)
    if v.get("into"):
        out.append(("one of each of " if len(v["into"]) > 1 else "") + names(v["into"]) + " instead of each")
    return with_if(f"if {who} would create {what}: {join(out)}", v)


def change_of_mana(v):
    who = WHO[v.get("who", "you")]
    of = "".join("{%s}" % x for x in v.get("of", [])) + " " * ("of" in v)
    of = "colored " if len(v.get("of", [])) == 5 else of
    t = f"if {who} tap{'' if who == 'you' else 's'} {noun(v.get('what', 'any'))} for {'%s or more ' % v['at_least'] if 'at_least' in v else ''}{of}mana, "
    if v.get("any_way"):
        t = f"if a spell or ability that {who} control{'' if who == 'you' else 's'} would add {of}mana, "
    if "into" in v or "into_chosen" in v:
        into = ["{%s}" % x for x in v.get("into", [])] + ["mana of the chosen color"] * ("into_chosen" in v)
        mana = "mana of any colour" if len(into) == 5 else join(into, "or")
        return t + f"it gives {'one ' if v.get('only_one') else 'as much '}{mana} instead"
    return t + "it gives " + more(v)


def change_of_counters(v, on):
    by = {"you": "you would put", "opponent": "an opponent would put"}.get(v.get("by"))
    kind = f"{v['kind']} counters" if v.get("kind") else "counters"
    if v.get("times") == 0:
        return with_if(f"{kind} can't be put on {on}", v)
    t = f"if {by} {kind} on {on}" if by else f"if {'an effect would put ' + kind if v.get('not_costs') else kind + ' would be put'} on {on}"
    return with_if(f"{t}: {more(v)}", v)


DEALT = {**TO, "anything": "anything"}


def change_of_damage(v, start="if"):
    to = v.get("to", "anything")
    if isinstance(to, dict):
        both = to.get("players"), (to.get("permanents") or {})
        if both[0] and both[1] == {"is": both[0]}:
            to = NOW.sel(both[0])
        else:
            to = join([NOW.sel(x) for x in both[:1] if x] + [noun(x) for x in both[1:] if x], "or")
    else:
        to = DEALT[to]
    kind = {True: "combat ", False: "noncombat ", None: ""}[v.get("combat")]
    size = "" if "at_least" not in v else f"{NOW.val(v['at_least'])} or more "
    size += "" if "at_most" not in v else f"{NOW.val(v['at_most'])} or less "
    source = noun(v.get("from", "any")).replace("the chosen permanent", "the chosen source")
    t = f"{start} {source} would deal {size}{kind}damage to {to}"
    t += " because of a spell or ability that targets it" if v.get("aimed") else ""
    t += " if the source is somebody else's" if v.get("across") else ""
    out = []
    if "prevent" in v:
        n = v["prevent"]
        out.append("you may " * bool(v.get("may")) + "prevent " + ("it" if n == "that_much" else f"{NOW.val(n)} of it" + " for all damage of this source together" * bool(v.get("per_source"))))
    if "becomes" not in v and more(v):
        out.append("it deals " + more(v))
    if v.get("becomes") == 0:
        out.append("it doesn't")
    elif "becomes" in v:
        out.append(f"it deals {NOW.val(v['becomes'])} instead")
    if "onto" in v:
        out.append(f"{'you may have it deal' if v.get('may') else 'it deals'} that damage to {NOW.sel(v['onto'])} instead")
    if v.get("heals"):
        out.append("all other damage that it was dealt before is healed first")
    if v.get("then"):
        out.append(f"then {NOW.all(v['then'])}" + (" (also for what can't be prevented)" if v.get("anyway") else ""))
    return with_if(f"{t}: {', '.join(out)}", v)


CHANGES = {
    "change_tokens": change_of_tokens,
    "change_mana": change_of_mana,
    "change_damage": change_of_damage,
    "change_counters": lambda v: change_of_counters(v, noun(v.get("on", "any"))),
    "change_player_counters": lambda v: change_of_counters(v, WHO[v["who"]]),
    "change_life_gain": lambda v: with_if(f"if {WHO[v.get('who', 'you')]} would gain life{' because of their own spell or ability' if v.get('by_own') else ''}: "
                                          + (PLAIN.all(v["instead"]) + " instead" if v.get("instead") else more(v)), v),
    "change_life_loss": lambda v: with_if(f"if {WHO[v.get('who', 'you')]} would lose life: {more(v)}", v),
}
SPELL = {"not": {"any_of": ["activated_ability", "triggered_ability"]}}


def enters(v):
    """How it enters."""
    none = Say([])
    t = "enters" + (" tapped" if v.get("tapped") else " untapped" if v.get("untapped") else "") + (" prepared" if v.get("prepared") else "")
    for kind, n in v.get("counters", []):
        t += f" with {none.val(n)} {kind} counters"
    t += f" with a counter of each kind that is on {none.sel(v['kinds_on'])}" if "kinds_on" in v else ""
    t += f" with the same counters as {none.sel(v['counters_of'])}" if "counters_of" in v else ""
    t += f", and {none.mods(v['gives'])}" if "gives" in v else ""
    t += f" under the control of {none.sel(v['under']).replace('each', 'an')} of your choice" if "under" in v else ""
    return t + (f" if {none.cond(v['if'])}" if "if" in v else "")


def ability(a):
    if isinstance(a, str):
        return say(a)
    k, v = only(a)
    none = PLAIN
    if k == "activated":
        t = f"{costs(v['cost'])}: {body(v['do'])}"
        t += " (sorcery timing)" if v.get("sorcery_speed") else ""
        t += " (instant timing)" if v.get("instant_speed") else ""
        t += f" (for {none.sel(v['by'])} to use)" if "by" in v else ""
        t += " (once each turn)" if v.get("once_per_turn") else ""
        t += f" ({v['times_per_turn']} times each turn)" if v.get("times_per_turn") else ""
        t += " (only once)" if v.get("only_once") else ""
        t += f" ({'; '.join(cost_change(c, True) for c in v['costs'])})" if "costs" in v else ""
        t = f"[{v['called']}] " + t if v.get("called", "class_level") != "class_level" else t
        t += f" (only if {none.cond(v['if'])})" if "if" in v else ""
        return t + (f" (from {ZONE[v['from']]})" if v.get("from") else "")
    if k == "triggered":
        c = f", if {none.cond(v['if'])}" if "if" in v else ""
        c += f", while {none.cond(v['while'])}" if "while" in v else ""
        c += ", once for all of them" if v.get("one_or_more") else ""
        c += " and all players" if v.get("players_too") else ""
        c += ", for each counter" if v.get("each_counter") else ""
        c += f", number {v['nth']} each turn" if v.get("nth") else ""
        c += ", once each turn" if v.get("once_per_turn") else ""
        c += f", {v['times_per_turn']} times each turn" if v.get("times_per_turn") else ""
        c += ", only once" if v.get("only_once") else ""
        c += f", from {ZONE[v['from']]}" if "from" in v else ""
        said = f"{when(v['when'])}{c}: {body(v['do'])}"
        return said.replace("what became the target", "the permanent this happened to") if "does" in v["when"] else said
    if k == "static":
        c = f" as long as {none.cond(v['if'])}" if "if" in v else ""
        f = v["affects"]
        f = elsewhere(v["in"], f) if "in" in v else noun(f)
        ends = ", and until the end of the turn in which this leaves the battlefield" if v.get("lingers") else ""
        return f"{f} {none.mods(v['gives'])}{c}{ends}"
    if k == "rules_for":
        return player_rules(v) + (f" as long as {none.cond(v['if'])}" if "if" in v else "")
    if k == "as_drawn":
        what = "this" if v.get("what") == "this" else noun(v["what"]) if "what" in v else "a card"
        return f"as you draw {what}" + (", if it is the first card you draw this turn" if v.get("first") else "") + ": " + none.all(v["do"])
    if k == "opening_hand":
        if v.get("any_mulligan"):
            return "any time you could mulligan with this in your hand, you may: " + none.all(v["do"])
        return "from your opening hand" + (f", if {none.cond(v['if'])}" if "if" in v else "") + ", you may: " + none.all(v["do"])
    if k == "as_resolves":
        return "as it resolves, " + PLAIN.all(v)
    if k == "in":
        return f"while this is in {ZONE.get(v['zone'], 'the ' + v['zone'] + ' zone')}: {ability(v['ability'])}"
    if k == "enters_with":
        return enters(v)
    if k == "enters_as_copy":
        if not isinstance(v, dict) or "of" not in v:
            v = {"of": v}
        t = f"{'enters' if v.get('always') else 'may enter'} as a copy of a {noun(v['of'])}" + (f" card in a {v['from']}" if "from" in v else "") + (none.until(v["until"]) if "until" in v else "")
        t += f" if {NOW.cond(v['if'])}" if "if" in v else ""
        t += f", except it {none.mods(v['except'])}" if v.get("except") else ""
        t += "".join(f", and if it is {noun(f, True)}, it {none.mods(gives)}" for f, gives in v.get("if_it", []))
        t += f" unless that is {noun(v['unless'], True)}" if "unless" in v else ""
        t += "".join(", and then it " + enters(w) for w in v.get("with", []))
        return t + (f"; when you do, {body(v['when_you_do'])}" if "when_you_do" in v else "")
    if k == "keeps_counters":
        return "its counters stay on it as it moves to any zone except a hand or a library"
    if k == "change_action":
        what = "a permanent" if v.get("what", "any") == "any" else noun(v["what"])
        t = f"if {what} would {say(v['action'])}"
        t += f", before that: {none.all(v['first'])}" if v.get("first") else ""
        return t + (f", it does that {'again' if v['more'] == 1 else str(v['more']) + ' more times'} after it" if v.get("more") else "")
    if k == "as_attached":
        return f"as this becomes attached, {none.all(v)}"
    if k == "as_enters":
        return f"before it enters, {none.all(v)}"
    if k == "as_transforms":
        return f"as it transforms into this, {none.all(v)}"
    if k == "as_attacks":
        return f"as it attacks, {none.all(v)}"
    if k == "only_mana_from":
        cast = f"if its {v['as']} cost is paid, " if "as" in v else ""
        source = v["from"]
        if source == "nothing":
            return f"{cast}no mana can be spent on this"
        return f"{cast}only {'{%s} mana' % source if len(source) == 1 else f'mana from {say(source)}s'} can be spent on this"
    if k == "any_mana" and "only" in v:
        kind, instead = v["only"]
        return f"{'each player' if v.get('everyone') else 'you'} may spend {COLOR.get(kind, 'colorless')} mana as though it were {join([COLOR.get(x, 'colorless') for x in instead], 'or')} mana" + (f" to {spend_on(v['on'])}" if "on" in v else "") + (", and other mana only as though it were colorless mana" if "others_as_colorless" in v else "")
    if k == "any_mana":
        return f"{'each player' if v.get('everyone') else 'you'} may spend mana as though it were mana of any {v['any']}" + (f" to {spend_on(v['on'])}" if "on" in v else "")
    if k == "cast_while_searching":
        return "while you search your library, you may cast this from there"
    if k == "as_turned_face_up":
        return f"as it is turned face up, {none.all(v)}"
    if k == "change_cost":
        return cost_change(v)
    if k == "instead_of_graveyard":
        to = f"put it on the {v['at']} of its owner's library" if "at" in v else {"library": "shuffle it into the library", "battlefield": "put it onto the battlefield", "hand": "return it to its owner's hand"}.get(v.get("to"), "exile it")
        if v.get("counters"):
            to += " with " + " and ".join(f"{n} {kind} counters" for kind, n in v["counters"].items())
        if v.get("by") == "opponent":
            return f"if a spell or ability of an opponent makes you discard this, {to} instead"
        where = "die" if v.get("dying") else "go to a graveyard from anywhere"
        to = f"you may {to}" if v.get("may") else to
        return f"if {noun(v['what'])} would {where}, {to} instead" + (f", and {none.all(v['then'])}" if v.get("then") else "")
    if k == "instead_of_destroying":
        healed = "all damage is removed from it and " if v.get("healed") else ""
        return f"if {noun(v['what'])} would be destroyed, {healed}this happens instead: {none.all(v['do'])}"
    if k == "instead_of_untapping":
        return f"if {noun(v['what'])} would untap during the untap step, this happens instead: {none.all(v['do'])}"
    if k == "untaps_each_turn":
        return f"{noun(v)} untaps in the untap step of every other player too"
    if k == "instead_of_dying":
        return f"{noun(v['what'])} that would die is exiled instead, and {PLAIN.all(v['do'])}"
    if k == "exile_instead_of_dying":
        return f"{noun(v)} that would die is exiled instead"
    if k == "play_from":
        what = noun(v["what"]).replace("anything", "")
        if what == "this":
            return f"you may play this card from {ZONE[v['zone']]}"
        return f"you may play {what} cards from {'the top of the library' if v['zone'] == 'library' else ZONE[v['zone']]}".replace("  ", " ")
    if k == "change_rolls":
        how = {"by_one": "raise or lower one result by 1", "reroll": "roll any of those dice again",
               "exchange": "exchange one result with the base power or base toughness of this"}[v["how"]]
        t = "when you roll " + (f"{v['sides']}-sided dice" if "sides" in v else "dice") + ", you may "
        pay = cost(v["cost"]) if v.get("cost") else ""
        t += (f"{'pay ' * pay.startswith('{')}{pay} to " if pay else "") + how
        return t + (" (once each turn)" if v.get("once_each_turn") else "")
    if k == "roll_extra":
        what = {"coins": "flip coins, you flip one more", "dice": "roll dice, you roll one more", "planar_dice": "roll planar dice, you roll one more"}[v]
        return f"each time you {what} and ignore one"
    if k == "see_top_card":
        return ("everyone" if v.get("everyone") else "you") + " may look at the top card of your library at any time"
    if k == "cast_as_instant":
        return f"you may cast {noun(v).replace('anything', '')} spells as though they had flash".replace("  ", " ")
    if k == "attack_cost":
        return attack_cost(v, "you", "your")
    if k in CHANGES:
        return CHANGES[k](v)
    if k == "triggers_again":
        by = f" because of this: {when(v['by'])}" if "by" in v else ""
        of = noun(v.get("of", "any")) + (f" or {noun(v['spells'])} spells" if "spells" in v else "") + " or emblems you own" * bool(v.get("emblems")) + " or the rooms of dungeons you own" * bool(v.get("rooms"))
        of = of.removeprefix("not anything or ")
        return f"abilities of {of} that trigger{by}, trigger once more" + (f", if {PLAIN.cond(v['if'])}" if "if" in v else "")
    if k == "after_entering":
        who = {"you": "you put", "opponent": "an opponent puts"}.get(v.get("by"), "a player puts")
        t = f"after {who} {noun(v['what'])} onto the battlefield" + (f", if {PLAIN.cond(v['if'])} before that" if "if" in v else "")
        return f"{t}, this happens at once: {none.all(v['do'])}"
    if k == "stops_triggers":
        return f"no {'ward ' * bool(v.get('ward'))}ability of {noun(v.get('of', 'any'))} triggers" + (f" {when(v['by'])}" if "by" in v else "")
    if k == "when_mana_spent":
        return f"when you cast {noun(v.get('on', 'any')).replace('anything', 'a')} spell with mana from this: {body(v['do'])}"
    return f"{say(k)}: {say(v)}"


SMOOTH = [(re.compile(a), b) for a, b in (
    (r"deck, then it has to lose half of the life of they, rounded up life", "deck, then whoever doesn't win it loses half of their life, rounded up"),
    (r"\b([Yy]ou) (cast|cycle|draw|discard|sacrifice|gain|lose|attack|scry|surveil|play|commit)(?:s|ies)\b", r"\1 \2"),
    (r"\bnot object with\b", "without"), (r"\bobject (spells?|cards?)\b", r"\1"), (r"\banything spell\b", "a spell"), (r"\bthe life of you\b", "your life total"),
    (r"\bof you\b", "of yours"),
    (r"\bnot \(not (\([^()]*\))\)", r"\1"), (r"\bobject\b", "permanent"), (r"\bthat that\b", "that"),
    (r"\b(\S+ [0-9A-Za-z+-]+) or less \1 or more\b", r"\1"), (r" \)", ")"), (r"\+?\(-1 times X\)", "-X"))]


def smooth(t):
    for rx, new in SMOOTH:
        t = rx.sub(new, t)
    return t


def sentence(x):
    return x[0].upper() + x[1:] + "."


def describe(d):
    return smooth(whole(d))


def whole(d):
    text = face(d) if d["types"] else ""
    if d.get("layout") == "melded":
        return " // ".join([text] * bool(text) + ["What {} and {} meld into".format(*d["melds"])])
    if d.get("layout"):
        halves = [f"{f['name']}: {face({**d, **f} if d['layout'] == 'prototype' else f)}" for f in d["faces"]]
        text = " // ".join(([text] if text else []) + halves)
    return text


def deck_rule(rule):
    k, v = only(rule)
    cards = lambda: noun(v).replace("object", "card")
    return {"every": lambda: "your starting deck has only " + cards(), "larger": lambda: f"your starting deck has {v} cards more than it needs",
            "different_names": lambda: f"each {cards()} in your starting deck has a different name",
            "shared_type": lambda: f"each {cards()} in your starting deck shares a card type"}[k]()


def beginning(b):
    out = []
    if "deck" in b:
        out.append("you can use this only if " + deck_rule(b["deck"]))
    if "smaller_deck" in b:
        out.append(f"your deck needs {b['smaller_deck']} cards less")
    if "hand" in b:
        out.append(f"your starting hand has {b['hand']} cards")
    if "more_hands" in b:
        out.append("draw another hand before mulligans and keep only one of them")
    if b.get("starts"):
        out.append("you take the first turn")
    if "endless" in b:
        out.append(f"you have any number of {join(b['endless'], 'and')} cards outside the game")
    return "; ".join(out)


def face(d):
    NOTES[:] = d.get("as_cast", [])
    COUNTED[:] = d.get("counted_as_cast", [])
    out = []
    if d.get("colors") == [] and d.get("cost"):
        out.append("colourless")
    if d.get("keywords"):
        out.append(", ".join(keyword(k) for k in d["keywords"]))
    if d.get("enchant"):
        out.append("enchant " + noun(d["enchant"]))
    if d.get("enchant_at_first"):
        out.append("its target has to be " + noun(d["enchant_at_first"]) + " as this is cast")
    if d.get("enchant_card"):
        out.append("enchant " + noun(d["enchant_card"]) + " card in a graveyard")
    if d.get("enchant_player"):
        out.append("enchant " + {"any": "player"}.get(d["enchant_player"], d["enchant_player"]))
    if d.get("companion"):
        out.append("companion if " + deck_rule(d["companion"]))
    if d.get("only_for_ante"):
        out.append("only for games that are played for ante")
    if d.get("color_as_commander"):
        out.append("if this is your commander, choose a color before the game begins, which it is then")
    if d.get("circled_colors"):
        out.append(f"choose {d['circled_colors']} colors for it before the game begins")
    if d.get("lights"):
        out.append("lit up: " + " or ".join(", ".join(str(n) for n in v) for v in d["lights"]))
    if d.get("beginning"):
        out.append(beginning(d["beginning"]))
    if d.get("cast_if"):
        out.append("can be cast only if " + PLAIN.cond(d["cast_if"]))
    if d.get("additional_costs"):
        out.append("extra cost: " + costs(d["additional_costs"]))
    for k in ("kicker", "flashback"):
        if d.get(k):
            out.append(f"{k} {cost(d[k])}")
    for o in d.get("optional_costs", []):
        name = "you may" if o["name"] == "additional" else o["name"]
        out.append(f"{name} {cost(o['cost'])}" + (" (any number of times)" if o.get("repeat") or o.get("any_number") else ""))
    for w in d.get("ways", []):
        t = w["name"] + (f" {cost(w['cost'])}" if "cost" in w else "") + (f" for {cost(w['plus'])} on top" if "plus" in w else "")
        t += f" from {ZONE[w['from']]}" if "from" in w else ""
        t += f" if {PLAIN.cond(w['if'])}" if "if" in w else ""
        t += ", then " + body({"effects": w["then"]}) if "then" in w else ""
        out.append(t + (f": {body(w['spell'])}" if w.get("spell", {}).get("effects") or "modes" in w.get("spell", {}) else ""))
    if d.get("spell") and d["spell"] != {"effects": []}:
        out.append(body(d["spell"]))
    out += [ability(a) for a in d.get("abilities", [])]
    basics = [b for b in d.get("subtypes", []) if b in BASIC]
    if "land" in d["types"] and basics:
        out.append("tap: add " + join([BASIC[b] for b in basics], "or"))
    if not out:
        return "No abilities."
    return " ".join(sentence(x) for x in out)
