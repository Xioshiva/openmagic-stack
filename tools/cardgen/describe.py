"""Describes a definition in our own words. The printed text is never used, so
the description also shows what the converter really understood."""

COLOR = {"W": "white", "U": "blue", "B": "black", "R": "red", "G": "green"}


BASIC = {"Plains": "{W}", "Island": "{U}", "Swamp": "{B}", "Mountain": "{R}", "Forest": "{G}"}


def say(x):
    return str(x).replace("_", " ")


def only(d):
    return next(iter(d.items()))


def join(parts, word="and"):
    parts = [p for p in parts if p]
    return parts[0] if len(parts) == 1 else ", ".join(parts[:-1]) + f" {word} " + parts[-1] if parts else ""


def keyword(k):
    if isinstance(k, str):
        return say(k)
    name, v = only(k)
    return f"protection from {noun(v)}" if name == "protection" else f"{name} {v}"


def noun(f, one=False):
    """A filter as words."""
    pre, main, post = [], [], []

    def add(f):
        if f == "any":
            return
        if isinstance(f, str):
            {"this": lambda: main.append("this"), "host": lambda: main.append("attached permanent"),
             "token": lambda: main.append("token")}.get(f, lambda: pre.append(f))()
            return
        k, v = only(f)
        if k == "all":
            for x in v:
                add(x)
        elif k == "any_of":
            if len(v) == 10 and "color" in str(v):
                pre.append("multicoloured")
            elif len(v) == 6 and all(isinstance(x, dict) and "type" in x for x in v):
                main.append("permanent")
            else:
                main.append("(" + join([noun(x) for x in v], "or") + ")")
        elif k in ("type", "subtype"):
            main.append(v)
        elif k == "supertype":
            pre.append(v)
        elif k == "color":
            pre.append(COLOR[v])
        elif k == "not":
            if isinstance(v, str):
                pre.append("non-" + v)
            elif only(v)[0] in ("type", "subtype", "supertype"):
                pre.append("non-" + only(v)[1])
            elif only(v)[0] == "color":
                pre.append("non-" + COLOR[only(v)[1]])
            else:
                post.append("not " + noun(v))
        elif k == "controller":
            post.append({"you": "you control", "opponent": "opponents control"}.get(v, ""))
        elif k == "owner":
            post.append({"you": "you own", "opponent": "opponents own"}.get(v, ""))
        elif k == "keyword":
            post.append("with " + keyword(v))
        elif k == "has_counter":
            post.append(f"with a {v} counter")
        elif k.endswith("at_least"):
            post.append(f"with {say(k[:-9])} {v}+")
        elif k.endswith("at_most"):
            post.append(f"with {say(k[:-8])} {v} or less")
        else:
            post.append(f"{say(k)} {v}")
    add(f)
    # "Goblin creature", not "creature Goblin".
    main.sort(key=lambda w: w.islower() and not w.startswith("("))
    return " ".join(pre + (main or ["object" if post or pre else "anything"]) + post)


# Effects that hold a selector instead of fields.
OBJECT = {"destroy", "exile", "tap", "untap", "regenerate", "counter", "return_to_hand", "shuffle_into_library", "scry", "surveil",
          "sacrifice_objects", "new_targets", "lose_game", "extra_turn", "damage_divided"}


class Say:
    def __init__(self, targets):
        self.targets = targets

    def target(self, i):
        t = self.targets[i]
        w, lo, hi = t["what"], t.get("min", 1), t.get("max", 1)
        if w == "any_target":
            n = "any target"
            if hi > 1:
                n = "targets"
        else:
            k, v = only(w)
            n = {"permanent": lambda: "target " + (noun(v) if v != "any" else "permanent"),
                 "player": lambda: "target opponent" if v == "opponent" else "target player",
                 "spell": lambda: "target " + ("" if v == "any" else noun(v).replace("object", "").strip() + " ") + "spell",
                 "card_in": lambda: f"target {noun(v['filter']).replace('object', '').replace('anything', '').strip()} card in a {v['zone']}"}[k]()
        if t.get("another"):
            n = "another " + n
        if (lo, hi) != (1, 1):
            n = ("any number of " if hi > 20 else f"up to {hi} " if lo == 0 else f"{hi} " if lo == hi else f"{lo} to {hi} ") + n
        return " ".join(n.split())

    def sel(self, s):
        if isinstance(s, str):
            return {"this": "this", "that": "that object", "that_player": "that player", "last": "it", "host": "the attached permanent",
                    "you": "you", "each_opponent": "each opponent", "each_player": "each player"}[s]
        k, v = only(s)
        if k == "target":
            return self.target(v)
        if k == "each":
            return "each " + noun(v)
        if k in ("controller_of", "owner_of"):
            return f"the {k[:-3]} of {self.sel(v)}"
        if k == "cards_in":
            f = "" if v["filter"] == "any" else noun(v["filter"]) + " "
            return f"the {f}cards in the {v['zone']} of {self.sel(v['who'])}"
        if k == "top_cards":
            return f"the top {self.val(v.get('count', 1))} cards of the library of {self.sel(v.get('who', 'you'))}"
        return say(s)

    def val(self, v):
        if isinstance(v, int):
            return str(v)
        if isinstance(v, str):
            return {"x": "X", "that_much": "that much"}[v]
        k, w = only(v)
        if k == "count":
            return f"the number of {noun(w)}"
        if k == "count_sel":
            return "how many it is" if w == "last" else f"the number of {self.sel(w)}"
        if k == "counters_on":
            return f"the number of {w['kind']} counters on {self.sel(w['on'])}"
        if k == "plus":
            return " plus ".join(self.val(x) for x in w)
        if k == "times":
            return " times ".join(self.val(x) for x in w)
        return f"the {say(k[:-3])} of {self.sel(w)}"

    def cond(self, c):
        if isinstance(c, str):
            return {"kicked": "it was kicked", "your_turn": "it is your turn"}[c]
        k, v = only(c)
        if k == "at_least":
            return f"{self.val(v[0])} is at least {self.val(v[1])}"
        if k == "not":
            return f"not ({self.cond(v)})"
        if k == "matches":
            return f"{self.sel(v[0])} is {noun(v[1])}"
        return "(" + join([self.cond(x) for x in v]) + ")"

    def mods(self, gives):
        out = []
        for g in gives:
            if isinstance(g, str):
                out.append({"lose_all_abilities": "loses all abilities", "gain_control": "is controlled by you",
                            "switch_pt": "switches power and toughness"}.get(g, say(g)))
                continue
            k, v = only(g)
            if k == "add_pt":
                if all(isinstance(x, int) for x in v):
                    out.append("gets %+d/%+d" % tuple(v))
                else:
                    out.append(f"gets +({self.val(v[0])})/+({self.val(v[1])})")
            elif k in ("set_pt", "define_pt"):
                out.append(f"is {self.val(v[0])}/{self.val(v[1])}")
            elif k == "add_keyword":
                out.append("has " + keyword(v))
            elif k == "remove_keyword":
                out.append("loses " + keyword(v))
            elif k == "add_ability":
                out.append(f'has "{ability(v)}"')
            elif k == "rule":
                out.append({"cant_attack": "can't attack", "cant_block": "can't block", "cant_be_blocked": "can't be blocked",
                            "must_attack": "must attack", "doesnt_untap": "doesn't untap in the untap step",
                            "cant_be_countered": "can't be countered"}[v])
            elif k == "block_more":
                out.append(f"can block {v} more")
            elif k == "blocked_only_by":
                out.append(f"can only be blocked by {noun(v)}")
            elif k == "set_colors":
                out.append("is " + (join([COLOR[c] for c in v]) or "colourless"))
            elif k in ("add_type", "add_subtype"):
                out.append(f"is also a {v}")
            else:
                out.append(f"{say(k)} {v}")
        return join(out)

    def effect(self, e):
        if isinstance(e, str):
            return say(e)
        k, v = only(e)
        s, val = self.sel, self.val
        who = s(v["who"]) + " has to " if isinstance(v, dict) and v.get("who", "you") != "you" else ""
        n = val(v.get("count", 1)) if isinstance(v, dict) and "gives" not in v and k not in OBJECT else ""
        if k == "damage":
            frm = f" from {s(v['from'])}" if "from" in v else ""
            return f"{val(v['amount'])} damage{frm} to {s(v['to'])}"
        if k == "damage_divided":
            return f"{val(self.targets[v]['divide'])} damage divided among {self.target(v)}"
        if k in ("destroy", "exile", "tap", "untap", "regenerate", "counter"):
            return f"{k} {s(v)}"
        if k == "return_to_hand":
            return f"return {s(v)} to its owner's hand"
        if k == "put_on_library":
            return f"put {s(v['what'])} on the {'bottom' if v.get('bottom') else 'top'} of its library"
        if k == "shuffle_into_library":
            return f"shuffle {s(v)} into its library"
        if k == "put_onto_battlefield":
            return f"put {s(v['what'])} onto the battlefield" + (" tapped" if v.get("tapped") else "") + (" under your control" if v.get("yours") else "")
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
            return "add " + ("one mana of any colour" if len(v["mana"]) == 5 else join(v["mana"], "or")) + t
        if k == "counter_unless_pays":
            return f"counter {s(v['what'])} unless its controller pays {v['cost']}"
        if k in ("create_token", "create_copy"):
            what = f"[{v['token']}] token" if k == "create_token" else f"copy token of {s(v['of'])}"
            tail = (" tapped" if v.get("tapped") else "") + (" and attacking" if v.get("attacking") else "")
            return f"{who}create {n} {what}{tail}"
        if k == "copy_spell":
            return f"copy {s(v['what'])}"
        if k == "may_play":
            return f"you may play {s(v['what'])} {'until the end of your next turn' if v.get('until') else 'this turn'}"
        if k == "later":
            return f"{when(v['when'])}, {self.all(v['do'])}"
        if k in ("put_counters", "remove_counters"):
            return f"{'put' if k[0] == 'p' else 'remove'} {n} {v['kind']} counters {'on' if k[0] == 'p' else 'from'} {s(v.get('on', v.get('from')))}"
        if k == "modify":
            until = {"forever": "", "your_next_turn": " until your next turn"}.get(v.get("until"), " this turn")
            return f"{s(v['what'])} {self.mods(v['gives'])}{until}"
        if k == "sacrifice":
            return f"{who}sacrifice {n} {noun(v['what'])}"
        if k == "sacrifice_objects":
            return f"sacrifice {s(v)}"
        if k == "search":
            to = {"battlefield": "onto the battlefield", "hand": "into your hand", "graveyard": "into your graveyard", "library": "on top of it"}[v["to"]]
            return f"search your library for {n} {noun(v['what'])} card, put it {to}{' tapped' if v.get('tapped') else ''}, shuffle"
        if k in ("scry", "surveil"):
            return f"{k} {val(v)}"
        if k == "fight":
            return f"{s(v[0])} fights {s(v[1])}"
        if k == "attach":
            return f"attach {s(v['what'])} to {s(v['to'])}"
        if k == "may" and [*v["do"][0]] == ["tap"] and v.get("otherwise") == [{"untap": v["do"][0]["tap"]}]:
            return f"tap or untap {s(v['do'][0]['tap'])}"
        if k == "may":
            t = f"you may {self.all(v['do'])}"
            return t + (f", otherwise {self.all(v['otherwise'])}" if v.get("otherwise") else "")
        if k == "if":
            t = f"if {self.cond(v['is'])}: {self.all(v['then'])}"
            return t + (f"; otherwise {self.all(v['else'])}" if v.get("else") else "")
        if k == "poison":
            return f"{who}get {n} poison counters"
        if k == "prevent_damage":
            return f"prevent the next {val(v['amount'])} damage to {s(v['to'])} this turn"
        return f"{say(k)}: {s(v)}"

    def all(self, es):
        return ", then ".join(self.effect(e) for e in es)


def body(b):
    if b.get("modes"):
        parts = [Say(m.get("targets", [])).all(m["effects"]) for m in b["modes"]]
        return f"choose {b.get('choose', 1)}: " + "; or ".join(parts)
    return Say(b.get("targets", [])).all(b["effects"])


def when(t):
    k, v = only(t)
    if k == "step_begins":
        w = {"you": "your", "opponent": "each opponent's"}.get(v.get("whose", "you"), "each")
        return f"at {w} {say(v['step'])}"
    if k == "deals_damage":
        to = "" if v["to"] == "anything" else f" to a {v['to']}"
        return f"when {noun(v['source'])} deals {'combat ' if v.get('combat_only') else ''}damage{to}"
    if k == "blocks_one":
        return f"when {noun(v['who'])} blocks {noun(v['what'])}"
    if k == "blocked_by":
        return f"when {noun(v['by'])} blocks {noun(v['who'])}"
    if k == "casts_spell":
        return f"when {v.get('who', 'you').replace('any', 'anyone')} cast {noun(v.get('what', 'any')).replace('anything', 'a')} spell"
    if k == "becomes_target":
        return f"when {noun(v['what'])} becomes a target" + (" of an opponent" if v["by"] == "opponent" else "")
    if isinstance(v, str) and k in ("gains_life", "loses_life", "draws", "discards"):
        return f"when {v.replace('any', 'anyone')} {say(k)}"
    return f"when {noun(v)} {say(k)}"


def costs(cs):
    out = []
    for c in cs:
        if isinstance(c, str):
            out.append(say(c))
            continue
        k, v = only(c)
        out.append({"mana": lambda: v, "sacrifice": lambda: f"sacrifice {v.get('count', 1)} {noun(v['what'])}",
                    "discard": lambda: f"discard {v.get('count', 1)}", "pay_life": lambda: f"pay {v} life",
                    "remove_counters": lambda: f"remove {v['count']} {v['kind']} counters", "loyalty": lambda: f"{v:+d}"}[k]())
    return ", ".join(out)


def ability(a):
    k, v = only(a)
    none = Say([])
    if k == "activated":
        t = f"{costs(v['cost'])}: {body(v['do'])}"
        t += " (sorcery timing)" if v.get("sorcery_speed") else ""
        t += " (once each turn)" if v.get("once_per_turn") else ""
        return t + (f" (from the {v['from']})" if v.get("from") else "")
    if k == "triggered":
        c = f", if {none.cond(v['if'])}" if "if" in v else ""
        return f"{when(v['when'])}{c}: {body(v['do'])}"
    if k == "static":
        c = f" as long as {none.cond(v['if'])}" if "if" in v else ""
        f = v["affects"]
        return f"{noun(f)} {none.mods(v['gives'])}{c}"
    if k == "enters_with":
        t = "enters" + (" tapped" if v.get("tapped") else "")
        for kind, n in v.get("counters", []):
            t += f" with {none.val(n)} {kind} counters"
        return t + (f" if {none.cond(v['if'])}" if "if" in v else "")
    if k == "enters_as_copy":
        return f"may enter as a copy of a {noun(v)}"
    if k == "change_cost":
        return f"{noun(v['spells']).replace('anything', 'your')} spells you cast cost {{{abs(v['by'])}}} {'less' if v['by'] < 0 else 'more'}"
    if k == "exile_instead_of_dying":
        return f"{noun(v)} that would die is exiled instead"
    return say(a)


def describe(d):
    out = []
    if d.get("colors") == [] and d.get("cost"):
        out.append("colourless")
    if d.get("keywords"):
        out.append(", ".join(keyword(k) for k in d["keywords"]))
    if d.get("enchant"):
        out.append("enchant " + noun(d["enchant"]))
    if d.get("additional_costs"):
        out.append("extra cost: " + costs(d["additional_costs"]))
    for k in ("kicker", "flashback"):
        if d.get(k):
            out.append(f"{k} {d[k]}")
    if d.get("spell"):
        out.append(body(d["spell"]))
    out += [ability(a) for a in d.get("abilities", [])]
    basics = [b for b in d.get("subtypes", []) if b in BASIC]
    if "land" in d["types"] and basics:
        out.append("tap: add " + join([BASIC[b] for b in basics], "or"))
    if not out:
        return "No abilities."
    return " ".join(x[0].upper() + x[1:] + "." for x in out)
