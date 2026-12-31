"""Stickers (rule 123): tickets, putting stickers on things, and the sheets."""
import re

import conditions
import effects as fx
import phrases
import triggers
import words
from phrases import N, fail
from triggers import event
from words import exact_noun, number

KIND = r"(?:(?P<kind>name|ability|power and toughness|art) )?"
WORDS = {None: "puts a sticker", "name": "puts a name sticker", "ability": "puts an ability sticker",
         "power and toughness": "puts a power and toughness sticker", "art": "puts an art sticker"}
FOUND = {"at_least": [{"count_sel": "last"}, 1]}


def key(kind):
    return kind.replace(" ", "_") if kind else None


def tidy(t):
    """Tickets are counters, and placing a sticker is putting it somewhere."""
    def tickets(m):
        n = m[0].count("TK")
        return "a ticket counter" if n == 1 else "%s ticket counters" % ["", "", "two", "three", "four", "five", "six", "seven"][n]
    t = re.sub(r"\bseven \{TK\}", "seven ticket counters", t)
    t = re.sub(r"(must be blocked if able\.) (?=Whenever )", r"\1\n", t)
    t = re.sub(r"\bcards in your graveyard (with an? (?:\w+ )?sticker)", r"cards \1 in your graveyard", t)
    t = re.sub(r"\bAdd \{2\}(?=\. Spend)", "Add {C}{C}", t)
    t = re.sub(r"(?:\{TK\})+", tickets, t)
    return re.sub(r"\byou place a sticker\b", "you put a sticker on something", t)


# ---- Putting them there ----

def places(t, c):
    """What the sticker can go on."""
    low = t.lower()
    if low in ("it", "~", "this permanent", "that permanent"):
        return phrases.known(low, c)
    m = re.fullmatch(r"an? (.+ card) in your graveyard", low)
    if m:
        return {"cards_in": {"zone": "graveyard", "who": "you", "filter": exact_noun(m[1], "graveyard", c=c)}}
    m = re.fullmatch(r"an? (.+)", low)
    if not m or not re.search(r"\byou own\b", low):
        fail("sticker on", t)
    return {"each": exact_noun(m[1], c=c)}


@fx.rule(r"(?:you may )?put (?P<n>an?|up to " + N + r") " + KIND + r"stickers? on (?P<on>.+?)"
         r"(?P<free> with ticket cost x or less)?(?P<rest> without paying that sticker's ticket cost)?")
def r_put(m, c, p):
    on = m["on"]
    e = {}
    if m["rest"]:
        q = re.fullmatch(r"(.+)", on)
        on = q[1]
    e["on"] = places(on, c)
    if m["kind"]:
        e["kinds"] = [key(m["kind"])]
    if m["n"].lower().startswith("up"):
        e["up_to"] = number(m["n"].split()[-1])
    c.did_sticker = True
    return [{"put_sticker": e}]


@fx.rule(r"(?:you may )?put an ability sticker with ticket cost x or less on (it|~) without paying that sticker's ticket cost")
def r_free(m, c, p):
    return [{"put_sticker": {"on": places(m[1], c), "kinds": ["ability"], "free_up_to": "x"}}]


@fx.rule(r"distribute up to two (name|ability|art) stickers among one or two (.+ you own)")
def r_share(m, c, p):
    return [{"put_sticker": {"on": places("a " + re.sub("permanents", "permanent", m[2]), c), "kinds": [m[1]], "up_to": 2}}]


@fx.rule(r"exile ~ from your graveyard")
def r_exile_buried(m, c, p):
    c.last = "moved"
    return [{"exile": "this"}]


@fx.FINISH.append
def asked_once(effects):
    """Putting a sticker on something is always up to the player, so that "may"
    would only ask twice."""
    out = []
    for e in effects:
        do = e["may"].get("do", []) if isinstance(e, dict) and set(e) == {"may"} and set(e["may"]) == {"do"} else []
        if do and isinstance(do[0], dict) and "put_sticker" in do[0]:
            out.append(do[0])
            if do[1:]:
                out.append({"if": {"is": FOUND, "then": do[1:]}})
        else:
            out.append(e)
    return out


# ---- What stickers do for others ----

def abilities_of(t, c):
    """ "All abilities of ability stickers on ~" """
    m = re.fullmatch(r"all abilities of ability stickers on (.+)", t.strip(), re.I)
    if not m:
        return None
    if m[1] == "~":
        return [{"add_sticker_abilities": "this"}]
    m = re.fullmatch(r"other permanents you own and cards in your graveyard", m[1])
    return m and [{"add_sticker_abilities": {"together": [{"each": {"all": ["other", {"owner": "you"}]}}, {"cards_in": {"zone": "graveyard", "who": "you"}}]}}]


# ---- Events ----

@triggers.rule(r"you put an? " + KIND + r"sticker on (?P<on>.+)")
def e_put(m):
    e = {"who": "you", "word": WORDS[m["kind"]]}
    if m["on"] == "~":
        e["what"] = "this"
    elif m["on"] != "something":
        q = re.fullmatch(r"an? (.+)", m["on"])
        e["what"] = words.all_of([exact_noun(q[1]), "on_battlefield"]) if q else fail("sticker on", m["on"])
    return event({"does": e}, {"it": "this" if m["on"] == "~" else "that", "they": None})


# ---- What they are and how many ----

def stickered(m, c):
    f = {"stickered": key(m["kind"])}
    return {"not": f} if m["no"] else f


words.SUFFIXES.append((re.compile(r"with (?:(?P<no>no)|an?) " + KIND + r"stickers?(?: on (?:it|them))?"), stickered))

ON = r"(?P<on>~|this \w+|that \w+|permanents you control|it)"


def where(t, c):
    if t == "permanents you control":
        return {"each": {"controller": "you"}}
    return phrases.known(t, c)


@phrases.NUMBERS.append
def n_stickers(t, c):
    low = t.lower().strip()
    m = re.fullmatch(r"(?:the number of )?" + KIND + r"stickers? on " + ON + r"(?: with (?P<n>" + N + r") or (?P<way>more|fewer) letters)?", low)
    if m:
        v = {"on": where(m["on"], c)}
        if m["kind"]:
            v["kind"] = key(m["kind"])
        if m["n"]:
            v["at_least" if m["way"] == "more" else "at_most"] = number(m["n"])
        return {"stickers": v}
    m = re.fullmatch(r"the number of (\w)'s in name stickers on " + ON, low)
    if m:
        return {"stickers": {"on": where(m["on"], c), "kind": "name", "count": {"letter": m[1]}}}
    if re.fullmatch(r"(?:the number of )?unique vowels? on that sticker", low):
        return {"stickers": {"on": "last", "kind": "name", "newest": True, "count": "vowels"}}
    m = re.fullmatch(r"(?:the total |those stickers' total )(power|toughness)(?: of all stickers on permanents you control)?", low)
    if m:
        return {"stickers": {"on": {"each": {"controller": "you"}}, "count": m[1]}}
    return None


# ---- The sheets ----

def sheet(card, convert):
    """What is on a sheet. `convert` reads the text of an ability sticker as the
    text of a card, and says which modifications that is."""
    lines = card["oracle_text"].split("\n")
    names = {"Ancestral Hot Dog Minotaur": ["Ancestral", "Hot Dog", "Minotaur"]}.get(card["name"]) or card["name"].split(" ")
    if len(names) != 3 or len(lines) != 4:
        fail("sheet", card["name"])
    out = {"names": names, "art": 3, "abilities": [], "sizes": []}
    problems = []
    for line in lines:
        cost, text = line.split(" \u2014 ", 1)
        n = cost.count("{TK}")
        size = re.fullmatch(r"(\d+)/(\d+)", text)
        if size:
            out["sizes"].append({"cost": n, "power": int(size[1]), "toughness": int(size[2])})
        else:
            try:
                gives, said = convert(text, card["name"])
            except words.Unsupported as e:
                problems.append(str(e))
                continue
            out["abilities"].append({"cost": n, "gives": gives, "text": said})
    if problems:
        raise words.Unsupported("; ".join(problems))
    return {"name": card["name"], "types": [], "token": True, "stickers": out}
