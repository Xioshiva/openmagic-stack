# Keywords that are data

Generated from `crates/core/src/keywords.json` by `cargo run -p rules-cards --bin card-list`. Do not edit it by
hand. A card has them in `keywords`, and `add_keyword` gives them to others. See
[CARD_FORMAT.md](CARD_FORMAT.md#keywords) for how to add one.

| Keyword | What it does |
|---|---|
| `{"affinity": FILTER}` | This spell costs {1} less for each of these that you control. |
| `{"afflict": N}` | Whenever this becomes blocked, the defending player loses so much life. |
| `{"amplify": N}` | As this enters, reveal any number of cards from your hand that share a creature type with it. It gets so many +1/+1 counters for each. |
| `{"annihilator": N}` | Whenever this attacks, the defending player sacrifices so many permanents. |
| `"any_number_in_deck"` | A deck can have any number of these. |
| `"assist"` | Another player can pay some or all of the generic mana for this spell. |
| `"bargain"` | As you cast this spell, you may sacrifice an artifact, an enchantment or a token. |
| `"battle_cry"` | Whenever this attacks, each other attacker gets +1/+0 until end of turn. |
| `{"beam_me_up": COST}` | You may cast this card as an instant or sorcery from your graveyard for this cost if you also return a creature of yours to its owner's hand. Then it is exiled. |
| `{"bestow": COST}` | You may cast this for its bestow cost. Then it is an Aura that enchants a creature, and not a creature itself, until it is no longer attached. |
| `{"blitz": COST}` | You may cast this for its blitz cost. Then it has haste, is sacrificed at the next end step, and you draw a card when it dies. |
| `{"bloodthirst": N}` | If an opponent was dealt damage this turn, this enters with so many +1/+1 counters. |
| `{"bushido": N}` | Whenever this blocks or becomes blocked, it gets so much power and toughness until end of turn. |
| `{"buyback": COST}` | You may pay this on top of the other costs. If you do, the card goes back to your hand as the spell resolves. |
| `"can_be_commander"` | This can be a commander, although it is no creature. |
| `"cascade"` | When you cast this spell, exile cards from the top of your library until a nonland card with a lower mana value turns up. You may cast it for free. The other cards go to the bottom in a random order. |
| `{"casualty": N}` | As you cast this spell, you may sacrifice a creature with this much power. If you do, copy the spell when you cast it. |
| `{"champion": FILTER}` | When this enters, sacrifice it unless you exile another one of these that you control. That card comes back when this leaves. |
| `"changeling"` | This has every creature type, in every zone. |
| `"character_select"` | Two cards with this can be the commanders of one deck. |
| `"choose_a_background"` | A legendary Background can be a second commander besides this. |
| `"cipher"` | As this resolves, you may exile it encoded on a creature you control. Whenever that creature deals combat damage to a player, its controller may cast a copy of the card for free. |
| `{"commander_ninjutsu": COST}` | Like ninjutsu, also from the command zone. |
| `"compleated"` | This enters with two fewer loyalty counters for each mana symbol like {G/P} for which life was paid. |
| `"conspire"` | As you cast this spell, you may tap two untapped creatures of yours that share a colour with it. If you do, copy the spell when you cast it. |
| `{"cumulative_upkeep": COST}` | At your upkeep, put an age counter on this. Then sacrifice it unless you pay this cost for each age counter on it. |
| `{"dash": COST}` | You may cast this for its dash cost. Then it has haste and goes back to its owner's hand at the next end step. |
| `"decayed"` | This can't block. When it attacks, it is sacrificed at end of combat. |
| `"demonstrate"` | When you cast this spell, you may copy it. If you do, an opponent of your choice copies it too. |
| `"dethrone"` | Whenever this attacks a player who has the most life, put a +1/+1 counter on it. |
| `"devoid"` | This has no colour, in every zone. |
| `{"devour": {"number": N, "filter": FILTER}}` | As this enters, you may sacrifice any number of these. It gets so many +1/+1 counters for each. |
| `"discard at any time"` | You may discard this any time you could cast an instant. |
| `{"disturb": COST}` | You may cast this card from your graveyard turned over for this cost. |
| `"doctors_companion"` | A Time Lord Doctor without other creature types can be a second commander besides this. |
| `"double_agenda"` | Start the game with this face down in the command zone and secretly choose two different card names. You may turn it face up any time and reveal the names. |
| `{"dredge": N}` | If you would draw a card, you may mill so many cards instead and return this card from your graveyard to your hand. |
| `{"echo": COST}` | At your upkeep, if this came under your control since your last upkeep began, sacrifice it unless you pay this. |
| `{"embalm": COST}` | Exile this card from your graveyard: create a token copy of it that is a white Zombie without a mana cost. Only as a sorcery. |
| `{"emerge": COST}` | You may cast this for its emerge cost if you sacrifice a creature. That creature's mana value is taken off the generic mana. |
| `{"emerge_from": {"cost": COST, "filter": FILTER}}` | You may cast this for its emerge cost if you sacrifice such a permanent. Its mana value is taken off the generic mana. |
| `{"encore": COST}` | Exile this card from your graveyard: for each opponent, create a token copy that attacks them this turn if able. The tokens have haste and are sacrificed at the next end step. Only as a sorcery. |
| `"enlist"` | As this attacks, you may tap a creature of yours that does not attack and could. If you do, this gets its power until end of turn. |
| `{"entwine": COST}` | You may pay this on top of the other costs to choose all modes instead of one. |
| `"epic"` | You can't cast spells for the rest of the game. At the beginning of each of your upkeeps you copy this spell without epic, and may choose new targets for the copy. |
| `{"escape": COST}` | You may cast this card from your graveyard for this cost. |
| `{"eternalize": COST}` | Exile this card from your graveyard: create a token copy of it that is a 4/4 black Zombie without a mana cost. Only as a sorcery. |
| `{"evoke": COST}` | You may cast this for its evoke cost. Then it is sacrificed when it enters. |
| `"evolve"` | Whenever a creature with more power or toughness enters under your control, put a +1/+1 counter on this. |
| `"exalted"` | Whenever a creature you control attacks alone, it gets +1/+1 until end of turn. |
| `"exploit"` | When this enters, you may sacrifice a creature. |
| `"extort"` | Whenever you cast a spell, you may pay {W/B}. If you do, each opponent loses 1 life and you gain as much. |
| `{"fading": N}` | This enters with so many fade counters. At your upkeep, remove one. If you can't, sacrifice it. |
| `"father_and_son"` | Two cards with this can be the commanders of one deck. |
| `"fear"` | Only artifact creatures and black creatures can block this. |
| `{"firebending": N}` | Whenever this attacks, add so much {R}, which stays until end of combat. |
| `"flanking"` | Whenever a creature without flanking blocks this, that creature gets -1/-1 until end of turn. |
| `{"flashback": COST}` | You may cast this card from your graveyard for its flashback cost. Then exile it. |
| `{"foretell": COST}` | During your turn, you may pay {2} and exile this card from your hand face down. Cast it on a later turn for its foretell cost. |
| `{"fortify": COST}` | Attach this to a land you control. Only as a sorcery. |
| `{"freerunning": COST}` | You may cast this for its freerunning cost if an Assassin or a commander of yours dealt combat damage to a player this turn. |
| `{"frenzy": N}` | Whenever this attacks and isn't blocked, it gets so much power until end of turn. |
| `"friends_forever"` | Two cards with this can be the commanders of one deck. |
| `{"graft": N}` | This enters with so many +1/+1 counters. Whenever another creature enters, you may move one of them onto it. |
| `"gravestorm"` | When you cast this spell, copy it for each permanent that was put into a graveyard this turn. You may choose new targets for the copies. |
| `{"harmonize": COST}` | You may cast this card from your graveyard for its harmonize cost. You may tap a creature to take its power off the generic mana. Then exile the card. |
| `"haunt"` | When this dies, or is put into a graveyard as it resolves, exile it haunting target creature. |
| `"hidden_agenda"` | Start the game with this face down in the command zone and secretly choose a card name. You may turn it face up any time and reveal the name. |
| `{"hideaway": N}` | When this enters, look at that many cards from the top of your library, exile one of them face down, and put the rest on the bottom in a random order. You may look at the exiled card. |
| `"horsemanship"` | Only creatures with horsemanship can block this. |
| `{"impending": {"number": N, "cost": COST}}` | You may cast this for its impending cost. Then it enters with this many time counters, loses one at each of your end steps, and is not a creature until all are gone. |
| `"increment"` | Whenever you cast a spell with more mana than this creature has power or toughness, put a +1/+1 counter on this. |
| `"ingest"` | Whenever this deals combat damage to a player, that player exiles the top card of their library. |
| `"intimidate"` | Only artifact creatures and creatures that share a colour with this can block it. |
| `"jump_start"` | You may cast this card from your graveyard if you also discard a card. Then it is exiled. |
| `{"landwalk": FILTER}` | This can't be blocked while the defending player controls such a land. |
| `{"level_up": COST}` | Put a level counter on this. Only as a sorcery. |
| `"living_metal"` | During your turn, this is also a creature. |
| `{"madness": COST}` | If you discard this card, it is exiled, and you may cast it for its madness cost. Otherwise it is put into your graveyard. |
| `{"mayhem": COST}` | You may cast this card from your graveyard for this cost if you discarded it this turn. |
| `"melee"` | Whenever this attacks, it gets +1/+1 until end of turn for each opponent that you attacked this combat. |
| `"mentor"` | Whenever this attacks, put a +1/+1 counter on target attacker with less power. |
| `{"miracle": COST}` | You may reveal this card as you draw it if it's the first card you've drawn this turn. When you do, you may cast it for its miracle cost. |
| `{"modular": N}` | This enters with so many +1/+1 counters. When it dies, you may put as many on target artifact creature as it had. |
| `{"more_than_meets_the_eye": COST}` | You may cast this turned over for this cost. |
| `{"mutate": COST}` | You may cast this for its mutate cost. Then it merges with a creature that isn't a Human and has the same owner: it goes on top of it or under it, and they are one creature with what is on top and the abilities of everything under it. |
| `"myriad"` | Whenever this attacks, you may create a token copy for each other opponent that attacks them. The tokens are exiled at end of combat. |
| `{"ninjutsu": COST}` | Pay this and return an unblocked attacker to its owner's hand: put this card from your hand onto the battlefield tapped and attacking. |
| `{"number_in_deck": N}` | A deck can have up to this many of these. |
| `{"offering": FILTER}` | You may cast this as though it had flash if you sacrifice such a permanent as you cast it. The mana cost of that permanent is taken off the cost. |
| `{"offspring": COST}` | You may pay this on top of the other costs. If you do, a 1/1 token copy comes along when the creature enters. |
| `{"outlast": COST}` | Tap this: put a +1/+1 counter on it. Only as a sorcery. |
| `"paradigm"` | It is exiled as it resolves. If it is the first spell of yours with this name that resolves, you may cast a copy of it for free at the beginning of each of your first main phases. |
| `"partner"` | Two cards with this can be the commanders of one deck. |
| `{"partner_with": FILTER}` | When this enters, target player may put a card with that name from their library into their hand. Both can be commanders of one deck. |
| `"persist"` | When this dies without a -1/-1 counter, it comes back with one. |
| `"phasing"` | Before its controller untaps, this phases out if it is there, and phases in if it is not. While it is phased out, it is treated as though it didn't exist. |
| `{"plot": COST}` | You may pay this cost and exile this card from your hand, whenever you could cast a sorcery. Cast it for free on a later turn, as a sorcery. |
| `{"poisonous": N}` | Whenever this deals combat damage to a player, that player gets so many poison counters. |
| `"provoke"` | Whenever this attacks, you may untap a creature of the defending player and have it block this if able. |
| `{"prowl": COST}` | You may cast this for its prowl cost if a creature of yours that shares a creature type with it dealt combat damage to a player this turn. |
| `{"rampage": N}` | Whenever this becomes blocked, it gets so much power and toughness until end of turn for each blocker after the first. |
| `"ravenous"` | This enters with X +1/+1 counters. If X is 5 or more, draw a card when it enters. |
| `"read_ahead"` | As this Saga enters, choose one of its chapters. It enters with that many lore counters, and the chapters before that one don't happen. |
| `"rebound"` | If you cast this from your hand, it is exiled as it resolves, and at your next upkeep you may cast it from there for free. |
| `{"reconfigure": COST}` | Attach this to another creature you control, or unattach it. Only as a sorcery. While attached it is not a creature. |
| `{"recover": COST}` | When a creature goes to your graveyard from the battlefield, you may pay this to return this card from your graveyard to your hand. Otherwise it is exiled. |
| `{"reinforce": {"number": N, "cost": COST}}` | Discard this card: put this many +1/+1 counters on a creature. |
| `{"renown": N}` | When this deals combat damage to a player for the first time, put so many +1/+1 counters on it. Then it is renowned. |
| `{"replicate": COST}` | You may pay this any number of times as you cast the spell. For each time, copy it when you cast it. |
| `"retrace"` | You may cast this card from your graveyard if you also discard a land card. |
| `"riot"` | This enters with a +1/+1 counter or with haste, as you choose. |
| `{"ripple": N}` | When you cast this spell, you may reveal so many cards from the top of your library and cast those with the same name for free. The others go to the bottom. |
| `{"scavenge": COST}` | Exile this card from your graveyard: put as many +1/+1 counters on a creature as it has power. Only as a sorcery. |
| `"shadow"` | This can block and be blocked only by creatures with shadow. |
| `"siege"` | An opponent protects this battle; you and others can attack it. When its last defense counter is removed, exile it, then you may cast it with its other side up without paying its mana cost. |
| `"skulk"` | Creatures with more power can't block this. |
| `{"sneak": COST}` | During your declare blockers step, you may cast this for its sneak cost if you also return an unblocked attacker to its owner's hand. A permanent enters tapped and attacking. |
| `"soulbond"` | When this or another creature enters under your control, you may pair the two if neither is paired. They stay paired as long as you control both. |
| `{"soulshift": N}` | When this dies, you may return a Spirit card with this mana value or less from your graveyard to your hand. |
| `"space sculptor"` | While this is on the battlefield, each creature is in one of three sectors, which its controller chooses. |
| `{"spectacle": COST}` | You may cast this for its spectacle cost if an opponent lost life this turn. |
| `{"splice": {"cost": COST, "filter": FILTER}}` | As you cast a matching spell, you may show this card in your hand and pay its splice cost as well. The spell then also does what this card says. |
| `"split_second"` | As long as this is on the stack, nobody can cast spells or activate abilities, except for mana. |
| `{"squad": COST}` | You may pay this any number of times on top of the other costs. For each time, a token copy comes along when the creature enters. |
| `"station"` | Tap another untapped creature of yours: put as many charge counters on this as it has power. Only as a sorcery. |
| `{"sticker_kicker": COST}` | You may pay this on top of the other costs. If you do, you get a ticket and may put a sticker on the spell. |
| `"storm"` | When you cast this spell, copy it for each spell that was cast before it this turn. You may choose new targets for the copies. |
| `"sunburst"` | This enters with a +1/+1 counter for each colour of mana that was spent on it, or with charge counters if it is not a creature. |
| `{"surge": COST}` | You may cast this for its surge cost if you or a teammate cast another spell this turn. |
| `"survivors"` | Two cards with this can be the commanders of one deck. |
| `{"suspend": {"number": N, "cost": COST}}` | Instead of casting this from your hand, pay this cost and exile it with this many time counters. At each of your upkeeps, one is removed. When the last one is, you may cast it for free. Creatures have haste then. |
| `{"teamwork": N}` | As you cast this spell, you may tap creatures you control with this total power. |
| `"training"` | Whenever this attacks together with a creature that has more power, put a +1/+1 counter on it. |
| `{"transfigure": COST}` | Sacrifice this: search your library for a creature card with the same mana value and put it onto the battlefield. Only as a sorcery. |
| `{"transmute": COST}` | Discard this card: search your library for a card with the same mana value and put it into your hand. Only as a sorcery. |
| `{"tribute": N}` | As this enters, an opponent of your choice may put this many +1/+1 counters on it. |
| `"umbra_armor"` | If the enchanted permanent would be destroyed, all damage is removed from it and this Aura is destroyed instead. |
| `"undaunted"` | This spell costs {1} less for each opponent. |
| `"undying"` | When this dies without a +1/+1 counter, it comes back with one. |
| `{"unearth": COST}` | Put this card from your graveyard onto the battlefield. It has haste, and it is exiled at the next end step or if it would leave. Only as a sorcery. |
| `"unleash"` | You may have this enter with a +1/+1 counter. It can't block while it has one. |
| `{"vanishing": N}` | This enters with so many time counters. At your upkeep, remove one. When the last is removed, sacrifice it. |
| `{"warp": COST}` | You may cast this for its warp cost. Then it is exiled at the next end step, and its owner may cast it from there on a later turn. |
| `{"web_slinging": COST}` | You may cast this for its web-slinging cost if you also return a tapped creature of yours to its owner's hand. |

# Keyword actions that are data

Generated from `crates/core/src/actions.json`. They are effects. What an action comes with stands in brackets,
with what it is if a card does not say it. An action that takes only one thing gets it directly:
`{"bolster": 2}`.

| Action | What it does |
|---|---|
| `airbend` (`what`) | Exile it. As long as it stays exiled, its owner may cast it for {2} instead of its mana cost. |
| `amass` (`number`, `token`, `word`) | If you control no Army, create this 0/0 Army token. Then choose an Army you control. It gets so many +1/+1 counters, and this creature type if it does not have it. |
| `blight` (`number`, `who`: `"you"`) | Put so many -1/-1 counters on a creature you control. With `who`, these players do that with theirs. |
| `bolster` (`number`) | Choose a creature with the least toughness among those you control. It gets so many +1/+1 counters. |
| `cascade` (`what`: `"this"`) | What you may do as you cascade, for cards that add something to it. |
| `clash` (`who`) | You and that opponent each reveal the top card of your library and may put it on the bottom. You win if yours has the higher mana value: then `{"chose": "won the clash"}` is true for the rest of the effect. |
| `connive` (`number`: `1`, `what`: `"this"`) | Its controller draws so many cards, then discards as many. It gets a +1/+1 counter for each nonland card that was discarded. |
| `detain` (`what`) | Until your next turn, it can't attack or block, and its activated abilities can't be activated. |
| `discover` (`number`) | Exile cards from the top of your library until a nonland card with at most this mana value turns up. Cast it for free or put it into your hand. The others go to the bottom in a random order. |
| `earthbend` (`number`, `what`) | This land of yours also becomes a 0/0 creature with haste and gets so many +1/+1 counters. When it dies or is exiled, it comes back tapped under your control. |
| `empower_jace` (`number`, `token`) | If you control no Jace planeswalker token, create this one. Then a Jace planeswalker token of yours gets so many loyalty counters. |
| `endure` (`number`, `token`, `what`: `"this"`) | Its controller puts so many +1/+1 counters on it, or creates this token with that size instead. |
| `exert` (`what`: `"this"`) | It does not untap in your next untap step. |
| `explore` (`what`: `"this"`) | Its controller reveals the top card of their library. A land goes to their hand. Otherwise, this gets a +1/+1 counter, and the card can go to the graveyard. |
| `harness` (`what`: `"this"`) | It becomes harnessed. |
| `investigate` (`number`: `1`, `who`: `"you"`) | Create a Clue token, as often as this says. With `who` these players do that. |
| `learn` | You may discard a card and draw one. If you did not, you may put a Lesson of yours from outside the game into your hand. |
| `plot` (`what`) | These exiled cards become plotted: their owner may cast them for free on a later turn, as a sorcery. |
| `populate` | Create a copy of a creature token that you control. |
| `recruit` (`token`) | Draw a card, then discard a card. If that was no land, create this token. |
| `suspend` (`what`) | These exiled cards gain suspend if they do not have it. |
| `time_travel` | For each suspended card you own and each permanent you control with a time counter on it, you may take one time counter away or add one. |
