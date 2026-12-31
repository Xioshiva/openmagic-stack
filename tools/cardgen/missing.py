#!/usr/bin/env python3
"""Ranks what the engine or the converter still lacks by the cards it blocks."""
import collections
import json
import re
import sys

# (name, pattern over the messages). The first match wins.
FEATURES = [
    ("Vehicles and Spacecraft (crew, station; power/toughness on a noncreature)", r"Vehicle|line: crew|line: station"),
    ("Double-faced cards (transform)", r"layout: transform|transform"),
    ("Sagas (lore counters, chapters)", r"layout: saga"),
    ("Adventures", r"layout: adventure"), ("Split and aftermath cards, fuse", r"layout: split|line: Fuse"),
    ("Modal double-faced cards", r"layout: modal_dfc"), ("Prepare layout", r"layout: prepare"), ("Class layout", r"layout: class"),
    ("Mutate", r"layout: mutate"), ("Meld", r"layout: meld"), ("Flip cards", r"layout: flip"),
    ("Level up", r"layout: leveler"), ("Prototype", r"layout: prototype"), ("Cases", r"layout: case"),
    ("Other card types (conspiracy, plane, scheme ...)", r"card type|layout"),
    ("Effect: you may pay a cost; if you do / unless you pay / unless that player pays", r"may pay|unless (you|that player|its controller|they|he) (pay|sacrifice|discard)|pays?\b.*if|if you do.*pay"),
    ("Look at the top N cards, take some, rest to the bottom / graveyard (dig)", r"look at the top|reveal the top|reveal cards from the top"),
    ("Reveal a hand and choose a card from it", r"reveals? (?:their|your|his) hand|reveals? .*hand|look at target player's hand"),
    ("Target player or planeswalker / opponent or planeswalker", r"player or planeswalker|opponent or planeswalker|players and/or"),
    ("Destroy without regeneration", r"can't be regenerated"),
    ("Choose one or both / one or more / any number / up to N modes; escalate, spree", r"modes: choose|escalate|spree|tiered"),
    ("Modes and other text on the same card", r"modes: with other"),
    ("Power or toughness with only one *", r"star power"),
    ("Trigger: ~ becomes tapped / untapped", r"trigger: whenever .* becomes (un)?tapped"),
    ("Trigger: you draw / cast your second (third, first) ... each turn", r"your (first|second|third|fourth)|first .* each turn|second .* each turn"),
    ("Trigger: you attack / attack with N or more creatures / one or more attack", r"trigger: whenever (you|one or more|a player) .*attack|at least .* attack"),
    ("Trigger: one or more ... (once per event)", r"one or more"),
    ("Trigger: attacks alone, exalted", r"attacks alone|exalted"),
    ("Trigger: attacks and isn't blocked", r"isn't blocked"),
    ("Trigger: blocks or becomes blocked by a creature ('that creature' is the other one)", r"blocked by|blocks a|basilisk"),
    ("Trigger: when you cast this spell (from the stack)", r"when you cast ~"),
    ("Trigger: a spell that targets ~ (heroic, valiant)", r"that targets|for the first time"),
    ("Trigger: when you cycle ~ / whenever you cycle or discard", r"cycle"),
    ("Trigger: whenever you sacrifice ...", r"trigger: whenever (you|a player|an opponent) sacrifice"),
    ("Trigger limit: only once each turn", r"trigger limit"),
    ("Turn history: a creature died, you attacked, gained life, permanent left, spells cast this turn", r"this turn$|condition: .*this turn|noun: .*this turn"),
    ("Damaged by ~ this turn", r"dealt damage"),
    ("Changing how much this spell costs (costs {N} less if/for each)", r"costs? \{.*\} (less|more)|costs? \{?x"),
    ("Affinity", r"affinity"),
    ("Convoke, delve, improvise, waterbend", r"line: (convoke|delve|improvise|assist)|convoke|delve|waterbend"),
    ("Landwalk", r"walk"), ("Shadow, horsemanship, skulk, intimidate, fear as keywords", r"shadow|horsemanship|skulk|intimidate|\bfear"),
    ("Changeling (every creature type)", r"changeling|every creature type|all creature types"),
    ("Can block only creatures with flying", r"can block only"),
    ("Can't be blocked by more than one creature / except by two or more", r"more than one creature|except by (two|three)"),
    ("Morph, megamorph, disguise, manifest, cloak, face-down", r"morph|disguise|manifest|cloak|face.?down|turned face up"),
    ("Persist and undying (return with a counter)", r"persist|undying"),
    ("Storm, cascade, ripple, replicate, gravestorm", r"storm\b|cascade|replicate|ripple|discover"),
    ("Rebound, buyback, retrace, jump-start, aftermath", r"rebound|buyback|retrace|jump-start"),
    ("Flashback, kicker, equip, cycling, ward with other costs; multikicker; entwine; overload; evoke ...",
     r"flashback|kicker|kicked|equip\b.*(line|noun)|line: (equip|cycling|ward|echo|madness|suspend|evoke|dash|escape|unearth|foretell|plot|bestow|embalm|eternalize|encore|blitz|ninjutsu|emerge|warp|overload|awaken|surge|spectacle|bargain|casualty|offspring|squad|entwine|splice|disturb|harmonize|impending|freerunning|web-slinging|sneak|mayhem)"),
    ("Alternative cost: rather than pay this spell's mana cost", r"rather than pay"),
    ("Proliferate", r"proliferate"), ("Explore", r"explore"), ("Connive", r"connive"), ("Amass", r"amass"), ("Goad", r"goad"),
    ("Counters with rules: stun, shield, finality, keyword counters", r"\bcounter: |(stun|shield|finality|flying|indestructible) counter"),
    ("Energy counters", r"\{e\}|energy"), ("Experience, rad, ticket counters on players", r"experience|rad counter"),
    ("The Ring, the initiative, monarch, dungeon, city's blessing, day and night, max speed",
     r"ring tempts|initiative|monarch|dungeon|city's blessing|ascend|\bday\b|night|speed|start your engines"),
    ("Snow mana, Phyrexian mana, {Q}, {2/W}, {C/W}", r"mana symbol"),
    ("Mana that can only be spent on something", r"spend this mana|spend mana"),
    ("Damage can't be prevented; prevention other than the simple kinds", r"prevent"),
    ("Choose a creature type / colour / player / card name; 'the chosen ...'", r"chosen|choose an? (creature type|color|player|opponent|card name|basic land type|number)|of your choice"),
    ("Exile until ~ leaves the battlefield", r"until ~ leaves|leaves the battlefield"),
    ("Gain control / effects for as long as ...", r"for as long as|as long as"),
    ("Activation limits: only during ..., only if ...", r"activation limit"),
    ("Cost: tap untapped creatures you control", r"cost: tap"), ("Cost: exile cards from your graveyard / hand", r"cost: exile"),
    ("Cost: discard a certain card", r"cost: discard"), ("Cost: return a permanent to hand", r"cost: return"),
    ("Cost: remove counters from anywhere / X counters", r"cost: remove"), ("Cost: reveal", r"cost: reveal"),
    ("Cost: put counters on something", r"cost: put"), ("Cost: sacrifice X / other", r"cost: sacrifice"),
    ("Cost: anything else", r"cost: "),
    ("Its activated abilities can't be activated; activated abilities cost more", r"activated abilities"),
    ("Coin flips and dice", r"flip|roll"), ("Votes, piles, clash, secret choices", r"vote|pile|clash|secretly"),
    ("Return / put a card you choose (not a target)", r"return chosen|onto the battlefield|from your hand|effect: put (a|an|two|one) .*(hand|battlefield|library)|library:"),
    ("Hexproof from ..., protection from a chosen colour", r"hexproof from|protection from|\bhexproof"),
    ("Players have hexproof / no maximum hand size / extra land plays / life rules", r"line: (you|players|your|each player)"),
    ("Can't cast, spells cost more for others, can't be cast", r"can't (cast|be cast)|spells .*cost|opponents"),
    ("Replacement effects: if ... would ..., instead", r"would|instead"),
    ("Emblems", r"emblem"), ("Copy a permanent (becomes a copy, copy except)", r"copy|copies"),
    ("Suspect, exert, support, bolster, adapt, monstrosity and other keyword actions", r"exert|bolster|monstro|adapt|suspect|populate|fateseal|conjure|learn|venture|endure|earthbend|airbend"),
    ("Target: X targets, target with a condition, target activated ability", r"^target|x targets|target .*ability"),
    ("Each player chooses / that player chooses", r"chooses?\b"),
    ("Becomes a creature / type changes", r"becomes?\b|animate|are .* in addition|is an? "),
    ("Tokens with unusual descriptions", r"^token"),
    ("Counting something unusual", r"^(count|value)"),
    ("Conditions of other kinds", r"^condition"),
    ("Triggers of other kinds", r"^trigger"),
    ("Noun phrases of other kinds", r"^noun"),
    ("Keywords of other kinds", r"^keyword|^line: [A-Z][a-z]+( \d+)?$"),
    ("Restrictions of other kinds", r"^restriction"),
    ("Effects of other kinds", r""),
]
FEATURES = [(n, re.compile(p, re.I)) for n, p in FEATURES]


def main():
    failed = json.load(open(sys.argv[1]))
    alone, any_, ex = collections.Counter(), collections.Counter(), collections.defaultdict(collections.Counter)
    names = {}
    left = {}
    for card, problems in failed.items():
        fs = {next(n for n, rx in FEATURES if rx.search(p)) for p in problems}
        left[card] = fs
        for f in fs:
            any_[f] += 1
        if len(fs) == 1:
            f = next(iter(fs))
            alone[f] += 1
            for p in problems:
                k = re.sub(r"\d+", "N", p)[:120]
                ex[f][k] += 1
                names.setdefault((f, k), card)
    print("# Rules and texts still missing, by the number of real cards they block\n")
    print(f"{len(failed)} cards are not supported yet. \"Alone\" counts the cards that need nothing else.\n")
    print("| Missing | Alone | In all |\n|---|---|---|")
    for f, _ in FEATURES and sorted(any_.items(), key=lambda x: -alone[x[0]]):
        print(f"| {f} | {alone[f]} | {any_[f]} |")
    print("\n## Most common texts of each kind\n\n`N` is any number, `~` the card itself.")
    for f, _ in alone.most_common():
        print(f"\n### {f}\n")
        for k, n in ex[f].most_common(8):
            print(f"- {n}x `{k}` ({names[f, k]})")


main()
