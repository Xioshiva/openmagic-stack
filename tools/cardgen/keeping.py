"""What each player chooses to keep or to lose: "each player chooses an
artifact, a creature, and a land, then sacrifices the rest"."""
import re

import effects as fx
import phrases
import picking
import words
from phrases import N, fail, value
from picking import chosen, pick
from theirs import own
from words import exact_noun, number

ALL = {
    "color": [{"color": x} for x in "WUBRG"],
    "basic land type": [{"subtype": x} for x in ("Plains", "Island", "Swamp", "Mountain", "Forest")],
    "permanent type": [{"type": x} for x in ("artifact", "creature", "enchantment", "land", "planeswalker", "battle")],
    "card type": [{"type": x} for x in sorted(words.TYPES)],
}
BOARD = "battlefield"


def one_of_each(t, zone=None):
    """ "an artifact, a creature, and a land", "a card of each colour" -> what
    all is chosen from, and a filter for each"""
    m = re.fullmatch(r"(?:an?|one) (.+?)( they control| that player controls| you control)? of each (color|basic land type|permanent type|card type)", t)
    if m:
        return m[1] + (m[2] or ""), ALL[m[3]]
    parts = re.split(r", and |, | and ", t)
    if len(parts) < 2 or not all(re.match(r"an? ", x) for x in parts):
        return None
    return None, [exact_noun(re.sub(r"^an? ", "", x), zone) if zone else exact_noun(re.sub(r"^an? ", "", x)) for x in parts]


def kept(t, c):
    """What they choose from, and how."""
    m = re.fullmatch(r"from (?:among )?the (.+? (?:they control|that player controls)) (.+)", t) or None
    there, what = (m[1], m[2]) if m else (None, t)
    if not m:
        m = re.fullmatch(r"(.+) from among the (.+ (?:they control|that player controls))", t)
        there, what = (m[2], m[1]) if m else (None, t)
    each = one_of_each(what)
    if each and (there or each[0]):
        whole = exact_noun(there or each[0], c=c)
        kinds = [words.all_of([exact_noun(each[0], c=c), k]) for k in each[1]] if there and each[0] else each[1]
        return whole, {"limit": {"each_of": kinds}}
    m = re.fullmatch(r"a number of (.+ they control) equal to the number of (.+) controlled by the player who controls the fewest", what)
    if m and not there and m[1] == m[2] + " they control":
        whole = exact_noun(m[1], c=c)
        return whole, {"count": fewest({"count_sel": {"each": whole}})}
    m = re.fullmatch(r"(?:(up to )?(" + N + r")|(any number of)) (.+?)(?: with total (power|toughness|mana value) (\d+) or less)?", what) or fail("the rest", t)
    whole = exact_noun(there or m[4], c=c)
    limit = {"total": {"of": m[5].replace(" ", "_"), "at_most": number(m[6])}} if m[5] else None
    if limit and not m[3]:
        fail("the rest", t)
    how = {"count": value(m[2], c) if m[2] else 1, "up_to": bool(m[1]), "any_number": bool(m[3]), "limit": limit}
    return whole, {**how, **({"what": exact_noun(m[4], c=c)} if there else {})}


def fewest(n):
    return {"lowest": {"among": "each_player", "value": n}}


def every(f, who):
    """All that match which these players control."""
    return {"cards_in": {"zone": BOARD, "who": who, "filter": plain(f)}}


def plain(f):
    """Without "they control"."""
    mine = {"controlled_by": "that_player"}
    if f == mine:
        return "any"
    rest = [x for x in f.get("all", []) if x != mine]
    if len(rest) != len(f.get("all", [])) - 1:
        fail("the rest", str(f))
    return words.all_of(rest)


WHO = r"(each player|each opponent|that player|target opponent|target player)"


def keep_some(t, c, p, before):
    m = re.fullmatch(WHO + r" chooses (.+?),? (?:then|and) sacrifices (?:the rest|all other (.+?) they control)", t, re.I)
    if not m:
        return None
    who = phrases.player(m[1], c)
    c.they = "that_player"
    whole, how = kept(m[2].lower(), c)
    if m[3] and exact_noun(m[3].lower() + " they control", c=c) != whole:
        fail("the rest", t)
    c.board = (who, whole)
    return [pick({"each": whole}, who=who, **how), {"controller_sacrifices": {"except": [every(whole, who), "picked"]}}]


fx.SENTENCES.append(keep_some)


@fx.SENTENCES.append
def same_way(t, c, p, before):
    """ "Players discard cards and sacrifice creatures the same way." """
    m = re.fullmatch(r"players (discard cards|sacrifice creatures)(?: and (discard cards|sacrifice creatures))? the same way", t, re.I)
    if not m:
        return None
    if '"lowest"' not in fx.json.dumps(before):
        fail("the rest", t)
    out = []
    for x in m.groups():
        if x and "discard" in x.lower():
            out.append({"discard": {"who": "each_player", "count": {"plus": [{"hand_size_of": "whom"}, {"times": [-1, fewest({"hand_size_of": "that_player"})]}]}}})
        elif x:
            out += keep_some("each player chooses a number of creatures they control equal to the number of creatures controlled by the player who controls"
                             " the fewest, then sacrifices the rest", c, p, [])
    return out


@fx.rule(WHO + r" puts (an?) ([a-z]+) counter on (an? .+? they control),? (?:then|and) sacrifices the rest")
def r_marked(m, c, p):
    who = phrases.player(m[1], c)
    c.they = "that_player"
    whole, how = kept(m[4].lower(), c)
    c.board, c.moved, c.it, c.last = (who, whole), None, "picked", "chosen"
    return [pick({"each": whole}, who=who, **how), {"put_counters": {"on": "picked", "kind": words.counter_kind(m[3], m[0])}},
            {"controller_sacrifices": {"except": [every(whole, who), "picked"]}}]


@fx.rule(WHO + r" sacrifices all (.+? they control) except for (" + N + r")")
def r_but_three(m, c, p):
    who = phrases.player(m[1], c)
    c.they = "that_player"
    whole = exact_noun(m[2].lower(), c=c)
    return [pick({"each": whole}, who=who, count=value(m[3], c)), {"controller_sacrifices": {"except": [every(whole, who), "picked"]}}]


@fx.rule(WHO + r" chooses (.+?) (?:from|in) their (hand|graveyard),? (?:then|and) (exiles|discards|shuffles) the rest( into their library)?")
def r_keep_cards(m, c, p):
    who = phrases.player(m[1], c)
    c.they = "that_player"
    if chosen(f"{m[2]} from their {m[3]}".lower(), c) is None or (m[4].lower() == "shuffles") != bool(m[5]) or m[4].lower() == "discards" and m[3] != "hand":
        fail("the rest", m[0])
    c.picks[-1]["pick"] = {"who": who, **c.picks[-1]["pick"]}
    do = {"exiles": {"exile": "rest"}, "discards": {"discard_cards": "rest"}, "shuffles": {"shuffle_into_library": "rest"}}[m[4].lower()]
    c.moved = c.it = c.last = None
    return [do]


@fx.SENTENCES.append
def for_each_you_choose(t, c, p, before):
    """ "For each player, you choose from among the permanents that player
    controls an artifact, a creature, and an enchantment." """
    m = re.fullmatch(r"for each (player|opponent), (?:you )?choose (.+)", t, re.I)
    if not m or "that player controls" not in m[2] or "target" in m[2] or not re.search(r" from among |^from | of each ", m[2]):
        return None
    who = "each_" + m[1].lower()
    c.they = "that_player"
    whole, how = kept(m[2].lower(), c)
    c.they, c.board = None, (who, whole)
    c.moved, c.it, c.last = None, "picked", "chosen"
    return [pick({"each": whole}, who=who, chosen_by="you", **how)]


@fx.SENTENCES.append
def not_chosen(t, c, p, before):
    m = re.fullmatch(r"(?:then )?(each player|each opponent) sacrifices all (other )?(.+? they control)( not chosen this way| that weren't chosen(?: this way)?)?", t, re.I)
    if not m or not (m[2] or m[4]) or c.last != "chosen":
        return None
    if "the chosen" in m[3] or c.it != "picked" or bool(m[2]) == bool(m[4]):
        fail("sacrifice", t)
    who = phrases.player(m[1], c)
    c.they = "that_player"
    s = every(exact_noun(m[3].lower(), c=c), who)
    c.they = c.it = c.moved = c.last = None
    return [{"controller_sacrifices": {"except": [s, "picked"]}}]


@fx.rule(WHO + r" chooses (.+?),? (?:and|then) (exiles|sacrifices|discards|taps|untaps|puts an? [a-z0-9/+-]+ counter on|returns) (it|that card|that creature|that permanent)( to its owner's hand)?")
def r_chooses_and(m, c, p):
    """ "Each opponent chooses a creature they control and exiles it." """
    who = phrases.player(m[1], c)
    c.they = "that_player"
    what = re.sub(r"^(an? .+?) they control that shares a card type with", r"\1 they control that shares a card type with", m[2].lower())
    if chosen(what, c) is None:
        w = re.fullmatch(r"an? ([a-z ]*?(?:permanent|creature|artifact|enchantment|land))", what) or fail("choice", m[0])
        c.picks.append(pick({"each": exact_noun(w[1], c=c)}))
    c.picks[-1]["pick"] = {"who": who, **c.picks[-1]["pick"]}
    c.group, c.it, c.moved, c.last = m[1].lower().startswith("each"), "picked", None, "chosen"
    verb = m[3].lower()
    if verb == "sacrifices":
        out = [{"controller_sacrifices": "picked"}]
    elif verb == "discards":
        out = [{"discard_cards": "picked"}]
    else:
        out = fx.sentence(re.sub(r"^(\w+?)s\b", r"\1", verb) + " it" + (m[5] or ""), c, p, [])
    c.it, c.moved, c.last = "last", None, "sacrificed" if verb == "sacrifices" else "moved"
    return out


EACH = re.compile(r"(up to one|an?|one) (.+? of each (?:color|basic land type|permanent type|card type))(?: (?:from|in) ((?:your|their|that player's|defending player's) (?:hand|graveyard)))?")


@picking.OTHERS.append
def one_for_each(t, c):
    """ "up to one card of each card type from your graveyard" """
    m = EACH.fullmatch(t)
    if not m or c.picks is None:
        return None
    if c.picks:
        fail("two choices", t)
    if m[3]:
        zone = m[3].split()[-1]
        who, first = picking.whose(m[3][:-len(zone) - 1], c) if "defending" not in m[3] else (phrases.player("defending player", c), [])
        f, kinds = one_of_each("a " + m[2], zone)
        f, source = exact_noun(f, zone, c=c), {"cards_in": {"zone": zone, "who": who}}
    else:
        f, kinds = one_of_each("a " + m[2])
        f, source = "any", {"each": exact_noun(f, c=c)}
        first = []
    up_to = m[1].startswith("up to")
    c.picks += first + [pick(source, f, limit={"each_of": kinds}, up_to=up_to, count=len(kinds) if up_to else 1)]
    c.counted, c.moved, c.it = True, None, "picked"
    return "picked"


@picking.OTHERS.append
def here_or_there(t, c):
    """ "a card from their hand or a permanent they control" """
    m = re.fullmatch(r"(an?|x|" + N + r") (?:(cards?) from (their|your) hand (?:or|and/or) (?:an? )?([a-z ]+ (?:they|you) control)|([a-z ]+ (?:they|you) control) (?:or|and/or) (?:an? )?(cards?) from (their|your) hand)", t)
    if not m or c.picks is None:
        return None
    if c.picks:
        fail("two choices", t)
    who = "you" if (m[3] or m[7]) == "your" else c.they or fail("player", t)
    c.picks.append(pick({"together": [{"cards_in": {"zone": "hand", "who": who}}, {"each": exact_noun(m[4] or m[5], c=c)}]}, count=value(m[1], c)))
    c.counted, c.moved, c.it = False, None, "picked"
    return "picked"


@fx.rule(WHO + r" exiles? (.+? from their hand) until ~ leaves the battlefield")
def r_until_it_leaves(m, c, p):
    who = phrases.player(m[1], c)
    many = m[1].lower().startswith("each")
    c.they = "that_player" if many else who
    if chosen(m[2].lower(), c) is None:
        fail("choice", m[0])
    c.picks[-1]["pick"] = {"who": who, **c.picks[-1]["pick"]}
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"exile_until_leaves": "picked"}]


@fx.rule(r"(each player|each opponent|target player|target opponent|you) exiles? all but the bottom (" + N + r") cards of (?:their|your) library( face down)?")
def r_but_the_bottom(m, c, p):
    who = phrases.player(m[1], c)
    if words.number(m[2]) is None or c.targets and fx.is_group(who):
        fail("exile", m[0])
    one = "that_player" if fx.is_group(who) else who
    top = {"top_cards": {"who": one, "count": {"plus": [{"count_sel": {"cards_in": {"zone": "library", "who": one}}}, -words.number(m[2])]}}}
    do = [{"exile_face_down": {"what": top}} if m[3] else {"exile": top}]
    c.it = c.moved = c.last = None
    return [{"for_each": {"of": who, "do": do}}] if one != who else do


@fx.SENTENCES.append
def you_instead(t, c, p, before):
    """ "If {B}{R} was spent to cast this spell, you choose the permanents for
    each player instead." """
    m = re.fullmatch(r"if (.+), you choose the permanents for each player instead", t, re.I)
    if not m or not before or "pick" not in before[0]:
        return None
    import conditions
    how = before[0]["pick"]
    before[0] = {"if": {"is": conditions.condition(m[1], c), "then": [{"pick": {**how, "chosen_by": "you"}}], "else": [{"pick": how}]}}
    return []


@fx.rule(r"each other player chooses (an? .+?) they don't control that hasn't been chosen this way")
def r_none_twice(m, c, p):
    f = exact_noun(re.sub(r"^an? ", "", m[1].lower()), c=c)
    c.it, c.moved, c.last = "picked", None, "chosen"
    return [pick({"each": words.all_of([f, {"not": {"controlled_by": "that_player"}}])}, who="each_opponent", more=True, apart=True)]


@fx.SENTENCES.append
def one_of_each_from_hand(t, c, p, before):
    m = re.fullmatch(r"each player reveals their hand, chooses (one card of each \w+) from it, then discards all other (.+ cards)", t, re.I)
    if not m:
        return None
    hand = {"zone": "hand", "who": "each_player"}
    return [{"reveal": {"cards_in": hand}}, pick({"cards_in": {"zone": "hand", "who": "that_player"}}, who="each_player", limit={"each_of": one_of_each(m[1])[1]}),
            {"discard_cards": {"except": [{"cards_in": {**hand, "filter": exact_noun(m[2].lower(), "hand")}}, "picked"]}}]


@fx.SENTENCES.append
def shuffles_all(t, c, p, before):
    """ "Each player shuffles their hand, graveyard, and all permanents they
    own into their library, then draws seven cards." """
    m = re.fullmatch(r"each player shuffles (their hand, graveyard, and all permanents they own|all cards from their hand and all permanents they own|"
                     r"(?:their hand|all cards from their hand), their graveyard, and all permanents they own) into their library, then draws (" + N + r"|that many) cards", t, re.I)
    if not m:
        return None
    here = [{"cards_in": {"zone": z, "who": "each_player", "filter": f}} for z, f in (("hand", "any"), ("graveyard", "any"), (BOARD, "any")) if z in m[1].lower() or z == BOARD]
    if m[2].lower() != "that many":
        return [{"shuffle_into_library": {"together": here}}, {"draw": {"count": value(m[2], c), "who": "each_player"}}]
    if len(here) != 2:
        fail("shuffle", t)
    mine = {"count_sel": {"together": [{"cards_in": {"zone": "hand", "who": "that_player"}}, {"each": {"owned_by": "that_player"}}]}}
    return [{"for_each": {"of": "each_player", "do": [{"add_up": mine}]}}, {"shuffle_into_library": {"together": here}},
            {"draw": {"count": {"added_up": "whom"}, "who": "each_player"}}]
