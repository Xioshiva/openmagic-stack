// Every JSON message of a game and of a draft, as TypeScript types. docs/SESSION.md and docs/DRAFT.md explain how they
// are used, and docs/HOST.md has the requests around them. Written by tools/messages.py from the code. Do not edit it by hand.
//
// - A field with `?` is left out when there is nothing to say.
// - Ids of cards that a player may not know are `null` in events.
// - New versions can add fields and new kinds of events, decisions and choices. Ignore what you don't know.

/** A part of a card's definition, see docs/CARD_FORMAT.md. */
export type CardPart = unknown

export type Request =
  /** Changes nothing. */
  | {
    type: "look"
    /** How many events the client already has. It gets the later ones. */
    seen?: number
  }
  | {
    type: "choose"
    revision: number
    /** `index` of an entry in `decision.options`. */
    option: number
    seen?: number
  }
  | {
    type: "take_back"
    revision: number
    seen?: number
  }
  | {
    type: "concede"
    seen?: number
  }
  /**
   * Between two games of a `Match`: I play the next game with this deck. Without the lists I keep the one I
   * have.
   */
  | {
    type: "sideboard"
    main?: [string, number][]
    sideboard?: [string, number][]
    seen?: number
  }
  /** I give up the whole `Match`. */
  | {
    type: "concede_match"
    seen?: number
  }
  /** Once the game is over: turn up the next card of my library. See `Session.next_card`. */
  | {
    type: "next_card"
    seen?: number
  }
  /** Once the game is over: everybody may see my hand. See `Session.show_hand`. */
  | {
    type: "show_hand"
    seen?: number
  }
  /** Which option these `Prefs` stand for now. Changes nothing. */
  | {
    type: "automatic"
    prefs: Prefs
  }
  /** What the engine would use to pay the mana, see `Game.payment_ahead`. Changes nothing. */
  | {
    type: "payment"
    revision: number
    /** Without it, for what is being announced. */
    option?: number
  }
  /**
   * How the fight ends if nobody does anything else, as it stands or with these attackers or blocks. Changes
   * nothing.
   */
  | {
    type: "foresee_fight"
    revision: number
    plan?: Fight[]
  }

export type Response =
  | { type: "update" } & Update
  /**
   * The answer to `Request.Automatic`: `null` if the player has to say it themselves, or it is not their
   * decision.
   */
  | {
    type: "automatic"
    revision: number
    option: number | null
  }
  /** The answer to `Request.Payment`: `null` if there is nothing to pay for. */
  | {
    type: "payment"
    revision: number
    payment: AutoPayment | null
  }
  /** The answer to `Request.ForeseeFight`. */
  | {
    type: "fight_foreseen"
    revision: number
    /** Permanents that leave the battlefield, mostly creatures that die. */
    gone: ObjectId[]
    /** Creatures that die or not, as somebody divides damage. */
    may_go: ObjectId[]
    /** Attackers that a single creature could block and kill. Only known until blocks are declared. */
    at_risk: ObjectId[]
    /** Everybody who is different after it. */
    players: ForeseenPlayer[]
    /**
     * Somebody would have to choose something, or it takes luck or a card that the player doesn't know. Then
     * this is the fight without any triggered abilities.
     */
    unsure: boolean
  }
  /** Nothing changed. */
  | { type: "error" } & Refusal

export type EventLine = {
  /** Plain English, or nothing if it is not worth a line in a log. */
  text: string | null
  /** An `Event`. Object ids that this seat may not know are `null`. */
  event: Event
}

export type Event =
  | {
    type: "game_started"
    first: PlayerId
  }
  | {
    type: "mulligan"
    player: PlayerId
  }
  | {
    type: "hand_kept"
    player: PlayerId
  }
  | {
    type: "turn_began"
    player: PlayerId
    turn: number
  }
  | {
    type: "step_began"
    step: Step
  }
  /** `card` is empty when the move is between hidden zones. `new` is empty when a token left the battlefield. */
  | {
    type: "moved"
    old: ObjectId | null
    new: ObjectId | null
    card: CardId | null
    owner: PlayerId
    from: Zone
    to: Zone
    /** Another card of the same melded or merged permanent. */
    part?: boolean
  }
  | {
    type: "token_created"
    token: ObjectId
    card: CardId
    controller: PlayerId
  }
  | {
    type: "drew"
    player: PlayerId
    card: ObjectId | null
  }
  | {
    type: "discarded"
    player: PlayerId
    card: ObjectId
  }
  /** The card was discarded to pay for cycling it. */
  | {
    type: "cycled"
    player: PlayerId
    card: ObjectId
  }
  | {
    type: "land_played"
    player: PlayerId
    land: ObjectId
    from: Zone
  }
  /** The card was put from the library into the graveyard by milling. */
  | {
    type: "milled"
    player: PlayerId
    card: ObjectId
  }
  | {
    type: "sacrificed"
    player: PlayerId
    object: ObjectId
  }
  | {
    type: "destroyed"
    object: ObjectId
  }
  | {
    type: "regenerated"
    object: ObjectId
    /** The spell or ability that did it. */
    by?: ObjectId
  }
  /** Another player controls this permanent now. */
  | {
    type: "control_changed"
    object: ObjectId
    from: PlayerId
    to: PlayerId | null
  }
  /** From now on everything is about a game within the game (rule 730), until `subgame_ended`. */
  | { type: "subgame_began" }
  /** Everything starts over (rule 728). */
  | {
    type: "game_restarted"
    by: PlayerId
  }
  | {
    type: "subgame_ended"
    winner: PlayerId | null
  }
  /** A card was flipped onto the table. If it didn't turn over completely, it touches nothing. */
  | {
    type: "card_flipped"
    player: PlayerId
    object: ObjectId
    turned: boolean
    touched: ObjectId[]
  }
  /** Another player owns this card now. Only happens in games for ante. */
  | {
    type: "owner_changed"
    object: ObjectId
    from: PlayerId
    to: PlayerId
  }
  /** Finished scrying, or surveilling. */
  | {
    type: "scried"
    player: PlayerId
    surveil: boolean
    /** How many cards they looked at. */
    count: number
  }
  | {
    type: "shuffled"
    player: PlayerId
  }
  /** `vote` is a word, an object or a player. Secret votes come together. */
  | {
    type: "voted"
    player: PlayerId
    vote: Choice
  }
  | {
    type: "voting_finished"
    votes: [PlayerId, Choice][]
  }
  /** `whose` is the player whose library it is. */
  | {
    type: "searched"
    player: PlayerId
    whose: PlayerId
  }
  | {
    type: "spell_cast"
    player: PlayerId
    spell: ObjectId
    card: CardId
    targets: Target[]
  }
  /** A copy of a spell or ability was put on the stack. It was not cast. */
  | {
    type: "stack_copied"
    player: PlayerId
    item: ObjectId
    of: ObjectId
  }
  /** Casting or activating was taken back; reread the view. */
  | {
    type: "action_taken_back"
    player: PlayerId
  }
  /** Only if something waits for it. */
  | {
    type: "mana_ability_used"
    player: PlayerId
    source: ObjectId
    called?: string
    /** Whether {T} is in its cost. */
    taps?: boolean
    /** How much mana it adds. */
    mana: number
  }
  /**
   * Only if something waits for it. A permanent was tapped for this mana, apart from what others add, or
   * gave it in another way.
   */
  | {
    type: "tapped_for_mana"
    player: PlayerId
    source: ObjectId
    mana: ManaPool
    taps: boolean
  }
  | {
    type: "ability_activated"
    player: PlayerId
    source: ObjectId
    item: ObjectId
    targets: Target[]
    /** "equip", "loyalty", "boast"... Empty if it has no name. */
    called?: string
    /** Whether {T} is in its cost. */
    taps?: boolean
  }
  | {
    type: "ability_triggered"
    player: PlayerId
    source: ObjectId
    item: ObjectId
    targets: Target[]
  }
  | {
    type: "became_target"
    target: Target
    item: ObjectId
    by: PlayerId
  }
  | {
    type: "resolved"
    item: ObjectId
  }
  /** All targets became illegal, or an intervening "if" stopped being true. */
  | {
    type: "did_not_resolve"
    item: ObjectId
    /** What an ability is of. The entry of the stack is gone by now. */
    source?: ObjectId
  }
  | {
    type: "countered"
    item: ObjectId
    /** What an ability is of. The entry of the stack is gone by now. */
    source?: ObjectId
  }
  | {
    type: "mana_added"
    player: PlayerId
    source: ObjectId
    mana: ManaPool
  }
  /** A hidden card is shown to everyone. */
  | {
    type: "revealed"
    player: PlayerId
    object: ObjectId
    card: CardId
  }
  /** A permanent turned over to its other face. */
  | {
    type: "transformed"
    object: ObjectId
    card: CardId
  }
  | {
    type: "turned_face_up"
    object: ObjectId
    card: CardId
  }
  | {
    type: "turned_face_down"
    object: ObjectId
  }
  /** It is a copy of something else now. */
  | {
    type: "became_copy"
    object: ObjectId
    card: CardId
  }
  | {
    type: "tapped"
    object: ObjectId
    /** Because it is declared as an attacker. */
    to_attack?: boolean
  }
  | {
    type: "untapped"
    object: ObjectId
  }
  | {
    type: "damage"
    source: ObjectId
    to: Target
    amount: number
    combat: boolean
    /** How much more than lethal damage it was, together with what else hit the same permanent at that time. */
    excess?: number
  }
  | {
    type: "damage_prevented"
    to: Target
    amount: number
  }
  | {
    type: "life_gained"
    player: PlayerId
    amount: number
  }
  | {
    type: "life_lost"
    player: PlayerId
    amount: number
  }
  | {
    type: "player_got_counters"
    player: PlayerId
    kind: string
    count: number
    /** Who put them there. */
    by: PlayerId
  }
  | {
    type: "player_lost_counters"
    player: PlayerId
    kind: string
    count: number
  }
  | {
    type: "proliferated"
    player: PlayerId
  }
  /** Became the monarch, took the initiative or got the city's blessing. */
  | {
    type: "title_gained"
    player: PlayerId
    title: Title
  }
  /** The Ring tempted the player, who chose this creature if there is one. */
  | {
    type: "ring_tempted"
    player: PlayerId
    bearer: ObjectId | null
  }
  /** The player's marker is in this room of the dungeon now. */
  | {
    type: "ventured"
    player: PlayerId
    dungeon: ObjectId
    room: number
  }
  /** A door of a Room is unlocked, and `whole` if the other one was already. */
  | {
    type: "unlocked"
    player: PlayerId
    object: ObjectId
    door: Door
    whole: boolean
  }
  | {
    type: "dungeon_completed"
    player: PlayerId
    card: CardId
  }
  | {
    type: "speed_changed"
    player: PlayerId
    speed: number
  }
  /** `was` is empty if it was neither day nor night so far. */
  | {
    type: "time_changed"
    now: DayTime
    was: DayTime | null
  }
  | {
    type: "coin_flipped"
    player: PlayerId
    won: boolean
    /** It is only about heads and tails, so nobody wins or loses the flip (rule 705.2). `won` means heads then. */
    uncalled?: boolean
  }
  /** `natural` is the number on the die, `result` is after changes to it. */
  | {
    type: "dice_rolled"
    player: PlayerId
    sides: number
    natural: number
    result: number
    /** The player rolls to visit their Attractions. */
    visit?: boolean
    /** It is the planar die, which has no numbers. */
    planar?: boolean
  }
  | {
    type: "counters_added"
    object: ObjectId
    kind: string
    count: number
    by: PlayerId
  }
  /** See `Effect.Does`. */
  | {
    type: "did"
    object: ObjectId
    word: string
    /** What it did it to: the Vehicle that it crews. */
    to?: ObjectId
  }
  /** The same for what players do, such as "discovers". */
  | {
    type: "player_did"
    player: PlayerId
    word: string
    /** What they did it to. */
    object?: ObjectId
    amount?: number
  }
  /** It has a new mark, such as "saddled". */
  | {
    type: "marked"
    object: ObjectId
    word: string
  }
  | {
    type: "counters_removed"
    object: ObjectId
    kind: string
    count: number
  }
  | {
    type: "attached"
    object: ObjectId
    to: ObjectId
  }
  | {
    type: "unattached"
    object: ObjectId
    from: ObjectId
  }
  /** After all of them were chosen, once for each combat. */
  | {
    type: "attackers_declared"
    player: PlayerId
    attackers: ObjectId[]
  }
  | {
    type: "attacked"
    attacker: ObjectId
    defender: Target
  }
  /** One for every creature that is blocked. */
  | {
    type: "blocked"
    blocker: ObjectId
    attacker: ObjectId
    /** Whether it is the only or first one for this blocker. */
    first: boolean
    /** It entered blocking, so it never "blocked" (rule 509.4). */
    entered?: boolean
  }
  | {
    type: "became_blocked"
    attacker: ObjectId
  }
  /** It was blocked already, and an effect added one more creature that blocks it. */
  | {
    type: "blocker_added"
    attacker: ObjectId
  }
  | {
    type: "not_blocked"
    attacker: ObjectId
    defender: Target
  }
  | {
    type: "player_lost"
    player: PlayerId
    reason: LossReason
  }
  | {
    type: "game_over"
    result: GameResult
  }

/** Contains the seed and all decks, so it gives away hidden cards. Only show it to players after the game. */
export type Record = {
  /** Layout of this struct. */
  version: number
  /** Version of the engine that played the game. */
  engine: string
  /** `Game.cards_fingerprint`: the cards it was played with. */
  cards: string
  setup: Setup
  actions: Action[]
  /**
   * Where the game stood at the end of `actions`. Used to notice when the engine changed and the record no
   * longer leads to the same game. Remove it if you shorten `actions` to go to an earlier moment.
   */
  summary: Summary | null
}

export type DraftRequest =
  /** Changes nothing. */
  | {
    type: "look"
  }
  /** I take this card. */
  | {
    type: "pick"
    /** That of the update with the pack. */
    revision: number
    /** Its place in `pack`, counted from 0. */
    card: number
  }
  /** I play with this main deck. All my other cards are the sideboard. */
  | {
    type: "deck"
    main: [string, number][]
  }
  /**
   * What a bot would do here if it were a person: it goes by what is good for people, if the sets say so.
   * Changes nothing.
   */
  | {
    type: "ask_bot"
    bot?: string
  }

export type DraftResponse =
  | { type: "draft" } & DraftUpdate
  /** The answer to `DraftRequest.AskBot`. Both are `null` if there is nothing to do. */
  | {
    type: "draft_advice"
    revision: number
    /** The place of a card in `pack`. */
    card: number | null
    /** A deck, once all cards are taken. */
    deck: Deck | null
  }
  /** Nothing changed. */
  | { type: "error" } & Refusal

/**
 * A draft written down, to save it or to look at it later. It holds everybody's cards, so only show it to
 * players after their games.
 */
export type DraftRecord = {
  /** Layout of this struct. */
  version: number
  seats: DraftSeat[]
  /** For each round, what each seat opened. */
  packs: Pack[][]
  /** What the sets say about their cards, for the bots. */
  ratings?: { [key: string]: number }
  /** The same for people, who ask what a bot would do. */
  people?: { [key: string]: number }
  actions: DraftAction[]
}

/**
 * A set, and what is in one of its packs. Plain data: `docs/DRAFT.md` explains how to write one, also for
 * a list of your own.
 */
export type CardSet = {
  /** Short and unique, such as "fdn". */
  code: string
  /** For people. */
  name: string
  /** Where the numbers in `pack` come from, if somebody wants to know. */
  source?: string
  /**
   * The names of the cards, in groups. The groups are called after their rarity, or what else their cards
   * have in common.
   */
  sheets: { [key: string]: string[] }
  /** What is in a pack, one place after the other. */
  pack: Slot[]
  /**
   * Whether each name in the list stands for a single card, as in a cube. Once it was in a pack, no other
   * pack has it.
   */
  single?: boolean
  /**
   * How good cards are for the built-in bots, if somebody has measured it. Around 1 is a usual card, and
   * below -4 a deck is better off without it. The bots work out the others by themselves.
   */
  ratings?: { [key: string]: number }
  /**
   * How good they are for people, if somebody knows, on the same scale. Whoever asks what a bot would do is
   * a person, so that goes by these.
   */
  people?: { [key: string]: number }
  /** Who has to be named for the ratings. Show it to people where the ratings are used. */
  credit?: string
}

/** What may be answered for a player. Nothing, if it is left as it is. */
export type Prefs = {
  stops: Stops
  stop_at: StopAt
  /**
   * Their own turn only goes past its last main phase when they say so, even if nothing is left to do.
   * Skipping is saying so.
   */
  end_turn: boolean
  /** Everything is asked, except how to pay if `auto_pay` says so. */
  full_control: boolean
  auto_pay: AutoPay
  skip: Skip | null
  /** Triggers that wait at the same time go on the stack in the order in which they are offered. */
  order_triggers: boolean
  /** What they always say to triggers. */
  triggers: Habit[]
}

/** Who attacks or blocks whom, as somebody has it in mind. */
export type Fight = {
  creature: ObjectId
  against: Target
}

/** Everything a client needs to draw the game for one seat. */
export type Update = {
  seat: PlayerId
  revision: number
  /** Player names by seat. */
  names: string[]
  /** What the client had not seen yet. */
  events: EventLine[]
  /** Pass this as `seen` next time. */
  seen: number
  /** Its `decision` is always empty; use the one below, which has texts. */
  view: PlayerView
  /** Only there when this seat has to decide. */
  decision: DecisionView | null
  can_take_back: boolean
  /** Only there in a `Match` of several games. */
  match?: MatchView
  /** By seat, once the game is over: the cards that were never played, as far as this seat may know them. */
  after?: AfterView[]
}

/** What `Choice.AutoPay` would do. */
export type AutoPayment = {
  /**
   * Everything that is tapped, sacrificed, exiled or used in another way for the mana, in this order. Empty
   * if there is enough mana already.
   */
  objects: ObjectId[]
  /** What is left to pay, such as "{2}{R}", with taxes and reductions. */
  cost: string
  /** Life that it costs as well. */
  life: number
}

/**
 * An object (card, token, spell or ability). An object that changes zones becomes a new object with a new
 * id (rule 400.7).
 */
export type ObjectId = number

/** How a player is after the fight. */
export type ForeseenPlayer = {
  player: PlayerId
  /** The combat damage that they are dealt. */
  damage: number
  life: number
  poison: number
  /** They lose the game. */
  lost: boolean
}

export type Refusal = {
  code: ErrorCode
  message: string
}

/** Seat number, starting at 0. */
export type PlayerId = number

/** Steps and main phases in turn order (rule 500.1). */
export type Step =
  | "untap"
  | "upkeep"
  | "draw"
  | "precombat_main"
  | "begin_combat"
  | "declare_attackers"
  | "declare_blockers"
  | "first_strike_damage"
  | "combat_damage"
  | "end_combat"
  | "postcombat_main"
  | "end"
  | "cleanup"

/**
 * A card definition inside a `CardDb`, and which of its sides: the front has the position of the card as
 * its number.
 */
export type CardId = number

export type Zone =
  | "library"
  | "hand"
  | "battlefield"
  | "graveyard"
  | "stack"
  | "exile"
  | "command"
  /** The sideboard, which is outside the game (rule 400.11). */
  | "outside"
  /** What the winner will own (rule 407). */
  | "ante"

export type Choice =
  | "keep"
  | "mulligan"
  | "pass"
  | { play_land: ObjectId }
  /** Another face of a card, as a land. */
  | { play_land_as: {
    object: ObjectId
    side: number
    name: string
  } }
  | { cast: ObjectId }
  /**
   * Cast it in another way: `by` is "flashback", "escape" and so on, or empty if only the face is another
   * one. `name` is the name of that face.
   */
  | { cast_as: {
    object: ObjectId
    way: number
    name: string
    by: string
  } }
  | { activate: {
    object: ObjectId
    ability: number
  } }
  /** Something that uses no stack, such as turning a card face up. */
  | { special: {
    object: ObjectId
    action: SpecialAction
    cost: CardPart
  } }
  /** Use a mana ability right away. */
  | { tap_for_mana: {
    object: ObjectId
    ability: number
    mana: ManaPool
    /** Another object that is sacrificed, tapped... for it. */
    with?: ObjectId
  } }
  /** Tap this permanent or exile this card to help pay: for a symbol of the colour, or for one generic mana. */
  | { help: {
    object: ObjectId
    by: Help
    color?: Color
  } }
  /** Pay 2 life for this symbol of the cost, such as `{W/P}`. */
  | { pay_life: ManaCost }
  /** Let the engine choose what pays for the rest of the cost. */
  | "auto_pay"
  | { attack: {
    attacker: ObjectId
    defender: Target
  } }
  /** This attacker joins the band of the other one. */
  | { band: {
    creature: ObjectId
    with: ObjectId
  } }
  | { block: {
    blocker: ObjectId
    attacker: ObjectId
  } }
  | { target: Target }
  /** A card or permanent. */
  | { object: ObjectId }
  | { mode: number }
  | { number: number }
  | { color: Color }
  /** A creature type, a name or another word. */
  | { word: string }
  | { sticker: StickerView }
  /** One of the dice with this result, and what happens to it. */
  | { roll: {
    die: number
    to: RollTo
  } }
  | { player: PlayerId }
  /** One half of a Room. */
  | { door: {
    object: ObjectId
    door: Door
  } }
  | { mana: ManaPool }
  /** An effect that changes an event, by its source and position. */
  | { replacement: {
    source: ObjectId
    index: number
  } }
  /** A waiting trigger, by its source and position in the waiting list. */
  | { trigger: {
    source: ObjectId
    index: number
  } }
  | "yes"
  | "no"
  /** Finish a series of choices. */
  | "done"

/** Something that can be targeted, attacked or dealt damage. */
export type Target = { object: ObjectId } | { player: PlayerId }

/** How much there is of each type, colourless last. */
export type ManaPool = [w: number, u: number, b: number, r: number, g: number, c: number]

/** Something that a player is or has (rules 702.131, 726, 727). */
export type Title =
  /** Only one player is the monarch. */
  | "monarch"
  /** Only one player has the initiative. */
  | "initiative"
  | "citys_blessing"
  | "enduring_story"

/** One half of a Room (rule 709.5j). */
export type Door = "left" | "right"

/** Whether it is day or night (rule 732). */
export type DayTime = "day" | "night"

export type LossReason =
  | "life"
  | "empty_library"
  | "poison"
  /** Combat damage from one commander (rule 903.10a). */
  | "commander_damage"
  | "conceded"
  /** A spell or ability said so. */
  | "effect"

export type GameResult = { won: PlayerId } | "draw"

export type Setup = {
  /** Only for information; the numbers that matter are in `config`. */
  format: string
  config: GameConfig
  seed: string
  /** More than 1 if it is a `Match` of several games. */
  best_of?: number
  /** With the decks as they are at the start. */
  seats: Seat[]
}

export type Action =
  /** The deciding player picked this option. */
  | { choose: number }
  | "take_back"
  | { concede: PlayerId }
  /** Plays the next game of the match with these lists, or with the same deck as before. */
  | { sideboard: {
    seat: PlayerId
  } & (DeckLists | {}) }
  | { concede_match: PlayerId }

/** The state of a game in a few numbers, also handy for a list of saves. */
export type Summary = {
  turn: number
  step: Step
  waiting_for: PlayerId | null
  result: GameResult | null
  battlefield: number
  players: PlayerCounts[]
  /** How many games each of them has won, in a `Match` of several games. The rest is about the last one. */
  wins?: number[]
  /** A number for which cards are where, and what they are like. Records have had it since January 2027. */
  sign?: string
}

/** Everything a client needs to show the draft to one seat. */
export type DraftUpdate = {
  seat: PlayerId
  /** How much this seat has done. Unlike in a game, it stays the same when others do something. */
  revision: number
  stage: Stage
  /** From 1 on. One round is one pack for everybody. */
  round: number
  rounds: number
  /**
   * The number of the card in this round that this seat takes next, from 1 on. `null` if it has taken its
   * last one of this round.
   */
  pick: number | null
  /** Who gets the rest of the pack. `null` once all cards are taken. */
  passes_to: PlayerId | null
  seats: DraftSeatView[]
  /** The cards to choose from, or `null` while this seat waits for a pack. */
  pack: DraftCard[] | null
  /** What this seat has taken, in that order. */
  pool: DraftCard[]
  /** The deck of this seat, once it is finished. */
  deck: Deck | null
  /** Cards of which everybody can add as many to their deck as they like: basic lands. */
  free_cards: string[]
}

/** A deck list: card names and how many of each. */
export type Deck = {
  main: [string, number][]
  /** Cards that start in the command zone. They are not part of `main`. */
  commanders?: string[]
  sideboard?: [string, number][]
  /**
   * An Attraction deck: "Name", or "Name (2, 6)" for the version of the card on which these numbers are lit
   * up.
   */
  attractions?: [string, number][]
  /** Sheets of stickers, by name. */
  stickers?: string[]
  /** What its owner noted as they drafted it, for cards that ask for it. Deck lists as text leave it out. */
  drafted?: DraftNote[]
}

export type DraftSeat = {
  name: string
  /** The bot that drafts here, one of `DRAFTERS`. */
  bot?: string
}

/** What one player opens. */
export type Pack = DraftCard[]

/** Something that a seat did. */
export type DraftAction =
  /** The place of the card in the pack. */
  | { pick: [PlayerId, number] }
  /** The main deck. Everything else is the sideboard. */
  | { deck: [PlayerId, [string, number][]] }

/** Some cards of a pack that come from the same place. */
export type Slot = {
  cards?: number
  /**
   * The groups that each of these cards can come from, and how often: with `{"rare": 6, "mythic": 1}` every
   * seventh is from the second group.
   */
  from: { [key: string]: number }
}

/** When a player with priority is asked. */
export type Stops =
  /**
   * When something can be done, and at the moments when that is usual: in their own main phases, at the end
   * of the turns of others, whenever somebody else does something, and in every turn from the beginning of
   * combat to its end. If nobody attacks, only the beginning counts.
   */
  | "useful"
  /** Whenever they can do anything other than tap for mana. */
  | "possible"
  | "always"

/** Steps in which they are always asked when the stack is empty. */
export type StopAt = {
  /** In the player's own turns. */
  mine: Step[]
  theirs: Step[]
}

/** `false`, `true`, or `"always"`, even if it costs life. */
export type AutoPay = boolean | Always

/**
 * Where a player wants to go on to: they pass and attack with nothing until then, but are asked when
 * somebody does something that they could answer.
 */
export type Skip = {
  turn: number
  /** Without it, to the next turn. */
  step?: Step
  /** Also past what others do, and past marked stops. */
  whatever_happens?: boolean
}

/** "Always yes" or "always no" to a trigger that asks whether to do something. */
export type Habit = {
  /** The name of the card with the trigger. */
  card: string
  /** Only this question, as `Game.question` puts it, for cards with several triggers. */
  question?: string
  yes: boolean
}

export type PlayerView = {
  /** The seat that this is for. */
  viewer: PlayerId
  /** 1 for a game within the game (rule 730), 2 for one within that. */
  within?: number
  /** 1 is the first turn of the game. */
  turn: number
  /** Whose turn it is. */
  active: PlayerId
  step: Step
  /** Day or night, once a card cares about it. */
  time?: DayTime
  /** In the order of the seats, so `players[2]` is seat 2. */
  players: PlayerSummary[]
  /** The viewer's own. */
  hand: CardView[]
  /** The viewer's cards outside the game. */
  sideboard?: CardView[]
  /** Everybody's permanents. `now.controller` says whose side they are on. */
  battlefield: CardView[]
  /** Permanents that are phased out, as they were then. They don't exist for the game. */
  phased_out?: CardView[]
  /** Everybody's. `owner` says whose card it is. */
  exile: CardView[]
  /** The last one is on top and resolves first. */
  stack: StackView[]
  /** Set while a player chooses modes, targets or payment. */
  announcing: Announcement | null
  /** All attackers, until the combat is over. */
  combat: AttackView[]
  /** Whether anything attacked in this combat, even if it is gone now. */
  attacked?: boolean
  /**
   * Cards the viewer may play from unusual places, and whether that is free. It may still be the wrong
   * moment for it.
   */
  may_play: [ObjectId, boolean][]
  /** What each way to cast among the viewer's options costs right now. */
  casting: CastOption[]
  /**
   * Cards in libraries and other hands that the viewer can see: the ones to choose from, what is being
   * looked at, top cards that something shows them, and the hands of players that they control.
   */
  looking_at: CardView[]
  /** Who has to decide. */
  waiting_for: PlayerId | null
  /** Only filled in when it is the viewer's decision. */
  decision: Decision | null
  /** Set when the game is over. */
  result: GameResult | null
}

export type DecisionView = {
  kind: DecisionKind
  /**
   * The player whose decision this is, if the seat makes it for somebody they control. The options are about
   * that player's cards then.
   */
  acts_for?: PlayerId
  /** The kind in plain English, such as "Choose a target for Ember Bolt." */
  question: string
  options: OptionView[]
}

/** Where a `Match` stands. */
export type MatchView = {
  best_of: number
  /** The number of the game that the rest of the update is about, from 1 on. */
  game: number
  /** How many games each seat has won. */
  wins: number[]
  /** How each game ended so far. */
  results: GameResult[]
  /** Who won the match, once it is over. */
  result: GameResult | null
  /**
   * Only there between two games, when everybody can change their deck. The rest of the update is about the
   * game before then.
   */
  next: NextGame | null
}

/** What a seat may know about the cards that another one, or itself, never played. */
export type AfterView = {
  /** The cards in hand. Missing if they belong to somebody else who has not shown them. */
  hand?: CardId[]
  /**
   * The cards that they have turned up since the game is over, in the order in which they would have drawn
   * them. Missing in the same way.
   */
  next?: CardId[]
  /** How many are left in the library after those. */
  left: number
  /** Whether everybody may see these cards. */
  shown: boolean
}

export type ErrorCode =
  /** The message is not a valid request. */
  | "bad_request"
  | "unknown_seat"
  | "not_your_decision"
  /** The game went on since the client last looked. Look again. */
  | "stale"
  /** Not possible now. */
  | "illegal"
  | "game_over"

export type SpecialAction =
  /** Turn a face-down permanent face up, or a conspiracy (rules 116.2b, 116.2j). */
  | "turn_face_up"
  /** Exile a card from the hand face down, to cast it on a later turn for its foretell cost (rule 702.143). */
  | "foretell"
  /** Exile a card from the hand, to cast it for free on a later turn (rule 702.170). */
  | "plot"
  /** Exile a card from the hand with time counters, to cast it for free when they are gone (rule 702.62). */
  | "suspend"
  /** Pay the cost of a locked door of a Room (rule 709.5e). */
  | { unlock: Door }
  /** Pay to end what this did (rule 116.2d). */
  | "end_effect"
  /**
   * Pay what something else asks for: "any player may pay {2} to ignore this until end of turn" (rule
   * 116.2e).
   */
  | "offered"
  /** Pay {3} to put the companion into the hand (rule 702.139a). */
  | "companion"
  /**
   * What a card in the hand offers any time its owner could mulligan. It is only an option then (rule
   * 103.5b).
   */
  | "at_mulligan"

/** How something helps to pay. */
export type Help =
  /** Tap a creature (rule 702.51). */
  | "convoke"
  /** Tap an artifact (rule 702.126). */
  | "improvise"
  /** Exile a card from the graveyard (rule 702.66). */
  | "delve"
  /** Tap an artifact or a creature for a waterbend cost (rule 701.67). */
  | "waterbend"

export type Color = "W" | "U" | "B" | "R" | "G"

/** Such as "{2}{R}{R}". */
export type ManaCost = string

/** A sticker as players see it. */
export type StickerView = {
  /** The name of the sheet. */
  sheet: string
  /** Its place on the sheet. */
  number: number
  kind: StickerKind
  /** How many ticket counters it costs. */
  cost: number
  /** The word, the ability in the author's own words, or the size. Art stickers have none. */
  text: string
}

/** What happens to one of the dice in `Choice.Roll`. */
export type RollTo =
  | "again"
  | { number: number }
  /** It is exchanged for a base power or toughness of this much. */
  | { power: number }
  | { toughness: number }
  /** It is as if it was never rolled (rule 706.6). */
  | "ignored"

/** Numbers that differ between formats. The rules themselves do not change. */
export type GameConfig = {
  starting_life: number
  /** Starting life in a game with more than two players, if that is another number (rule 903.12f). */
  multiplayer_life?: number
  starting_hand: number
  max_hand_size: number
  poison_to_lose: number
  /** Whether the first mulligan costs no card. If empty, it is free with more than two players (rule 103.5c). */
  free_mulligan: boolean | null
  /** Who starts. Random if empty. */
  first_player: PlayerId | null
  /**
   * This player decides who starts, such as the one who lost the last game of a match (rule 103.1). Without
   * effect together with `first_player`.
   */
  chooses_first?: PlayerId
  /**
   * Combat damage from one commander that makes a player lose (rule 903.10a). With 0 it never does (rule
   * 903.12h).
   */
  commander_damage: number
  /** How many cards a deck needs, for a companion that wants more. */
  min_deck: number
  /**
   * Everybody puts a random card of their deck at stake, and the winner owns them all at the end (rule 407).
   * This only exists inside the game.
   */
  ante?: boolean
}

export type Seat = {
  name: string
  deck: Deck
  /**
   * Which computer player sits here. The session only remembers it; the program around it makes the bot
   * play.
   */
  bot?: string
}

/** The two parts of a deck that change between the games of a `Match`. */
export type DeckLists = {
  main: [string, number][]
  sideboard: [string, number][]
}

export type PlayerCounts = {
  life: number
  hand: number
  library: number
  graveyard: number
}

export type Stage =
  /** Cards are being taken. */
  | "picking"
  /** All cards are taken, and not everybody has a deck. */
  | "building"
  /** Everybody has a deck. They can still change it until their game starts. */
  | "done"

/** What everybody may know about a seat. */
export type DraftSeatView = {
  name: string
  bot: string | null
  /** How many it has taken. */
  cards: number
  /** How many packs are in front of it. */
  packs: number
  /** Whether its deck is finished. */
  ready: boolean
}

/** A card in a pack or taken out of one. */
export type DraftCard = {
  name: string
  /**
   * The group of its set that it came from. In sets of real cards that is mostly its rarity: "common",
   * "uncommon", "rare" or "mythic".
   */
  sheet: string
}

/** What belongs to one drafted card. */
export type DraftNote = {
  /** The name of the card that says so. */
  with: string
  /** A number that was noted. 1 for a correct guess. */
  number?: number
  /** Names, creature types, or colours such as "red". */
  words?: string[]
  /** Players that were noted, by their seat. */
  players?: PlayerId[]
  /** Cards that were removed from the draft with it. They are not in the game. */
  removed?: string[]
  /** Drafted cards that are exiled with it before the game begins. */
  exiled?: string[]
}

export type Always = "always"

export type PlayerSummary = {
  id: PlayerId
  /** Who makes their decisions now, if they don't (rule 724). */
  controlled_by?: PlayerId
  life: number
  poison: number
  /** All counters, such as energy. */
  counters?: { [key: string]: number }
  /** The mana pool: white, blue, black, red, green, colourless. */
  mana: ManaPool
  /** The part of `mana` that has something special about it. */
  marked?: Mana[]
  /** The part of `mana` that is lost if the step or phase ends now. */
  mana_leaves: ManaPool
  /** What is in the hand is only in `hand` and `looking_at`. */
  hand_size: number
  library_size: number
  /** How many cards they have outside the game. Everybody may count them. */
  sideboard_size?: number
  /** How many cards are left in the Attraction deck. */
  attractions_left?: number
  /** The stickers that they can still put on something. */
  stickers?: StickerView[]
  /** The last one is on top. */
  graveyard: CardView[]
  /** Cards in the command zone. */
  command: CardView[]
  /** Their cards that are at stake (rule 407). */
  ante?: CardView[]
  /** In formats with commanders, wherever they are. */
  commanders: CommanderView[]
  /** The companion that they can still put into their hand (rule 702.139). */
  companion?: CardView
  /** In this turn. */
  lands_played: number
  /** How many they can play in one turn. */
  land_limit: number
  /** What is different for this player, such as hexproof. */
  rules?: CardPart[]
  /** The monarch, dungeons, the Ring and so on. */
  status?: Status
  /** The room of the dungeon that this player is in. */
  room?: CardPart
  /** Whether they are out of the game. */
  lost: boolean
}

export type CardView = {
  /** Changes each time the card goes to another zone (rule 400.7). */
  id: ObjectId
  /** Its definition. */
  card: CardId
  owner: PlayerId
  zone: Zone
  /** As printed, such as "{2}{R}". Lands have none. */
  mana_cost: string | null
  /** Name, types, power and so on, as they are now. */
  now: Characteristics
  token: boolean
  tapped: boolean
  /**
   * Whether its controller didn't have it all the time since their turn began. Then a creature can't attack
   * or pay {T} costs without haste (rule 302.6).
   */
  sick: boolean
  /** Marked on it this turn. */
  damage: number
  /** How many counters of each kind are on it, such as "+1/+1" or "loyalty". */
  counters: { [key: string]: number }
  /** What this Aura, Equipment or Fortification is attached to. */
  attached_to: ObjectId | null
  /** The player that this Aura is attached to. */
  on_player?: PlayerId
  /** The creature that it is paired with. */
  paired_with?: ObjectId
  /** The numbers that are lit up on this Attraction. */
  lights?: number[]
  /** What is stuck on it (rule 123). */
  stickers?: StickerView[]
  /** The rules in this project's own words, ready to show. */
  text: string
  /** Whether this card is somebody's commander. */
  commander: boolean
  /** Set for face-down cards. Then `card` stands for what everyone sees. */
  face_down?: FaceDown
  /** What a face-down card really is, if the viewer may look at it. */
  secret?: CardId
  /** The same as text, with its name, cost and rules, for players without the card definitions. */
  known_as?: string
  /** What was chosen for it, such as a colour or a creature type. */
  chosen?: Chosen
  /** What exiled it. */
  exiled_by?: ObjectId
  /** The doors of a Room on the battlefield. */
  doors?: DoorView[]
  /** What is under it, from the top to the bottom, if other creatures merged with it (rule 731). */
  under?: CardId[]
  /** Who protects this battle. */
  protector?: PlayerId
}

export type StackView = {
  id: ObjectId
  /** Of the spell, or of what the ability comes from. */
  name: string
  kind: StackKind
  controller: PlayerId
  /** The spell itself, or what the ability comes from. */
  source: ObjectId
  /** The card, for spells. */
  card: CardId | null
  /** What the card says that it is or comes from. */
  text: string
  /**
   * The part of `text` about this ability. If something else gave it, this is what that says. Empty if it is
   * not clear.
   */
  own_text?: string
  /** All of them, in the order of the text. */
  targets: Target[]
  /** The number that was chosen for X, 0 without one. */
  x: number
  /** How it was cast: which way, optional costs and so on. */
  cast: CastInfo
  /** The modes that were chosen, counted from 0 as its card lists them. They are left out if it has none. */
  modes?: number[]
  /** What it will do: effects and targets of every chosen mode. */
  parts: CardPart[]
}

/** A spell or ability that is being announced and is not on the stack yet. */
export type Announcement = {
  controller: PlayerId
  /** The spell itself, or the permanent the ability comes from. */
  source: ObjectId
  name: string
  /** The card, for spells. */
  card: CardId | null
  /** What the card says that it is or comes from. */
  text: string
  /**
   * The part of `text` about this ability. If something else gave it, this is what that says. Empty if it is
   * not clear.
   */
  own_text?: string
  triggered: boolean
  /** All targets, modes and effects as printed. */
  body: CardPart
  /** What has been chosen so far. */
  modes: number[]
  targets: Target[]
  x: number
  cast: CastInfo
}

export type AttackView = {
  attacker: ObjectId
  /** The player, planeswalker or battle that it attacks. */
  defender: Target
  /** What blocks it now. */
  blockers: ObjectId[]
  /** Stays true when the blockers are gone. */
  blocked: boolean
  /** Fewer creatures than this can't block it, as with menace. Left out if one is enough. */
  min_blockers?: number
  /** More creatures than this can't block it. */
  max_blockers?: number
  /** Attackers with the same number are a band. */
  band?: number
}

/** What a `Choice.Cast` (way 0) or `Choice.CastAs` stands for. */
export type CastOption = {
  /** The card. */
  object: ObjectId
  /** The number in the choice: 0 is the usual way. */
  way: number
  /** The face that is cast, see `CardId.on_side`. */
  side: number
  /** The name of that face. */
  name: string
  /** "flashback", "evoke"... Empty for the usual way. */
  by: string
  /** Set if it is cast face down. */
  face_down?: FaceDown
  /** With taxes and reductions, before choosing X and optional costs. */
  mana: ManaCost
  /** What else has to be paid. */
  costs: CardPart
  /** Both together as text, such as "{2}{R}, pay 3 life". */
  price: string
  /** All targets, modes and effects. */
  body: CardPart
}

export type Decision = {
  /** Who has to answer. */
  player: PlayerId
  /**
   * Whose decision it is, if somebody else makes it for them (rule 724.5). Then all of it is about this
   * player: their cards, mana and creatures.
   */
  acts_for?: PlayerId
  kind: DecisionKind
  /** Never empty, and every entry is legal. */
  options: Choice[]
}

/** Why the player is being asked. */
export type DecisionKind =
  /**
   * Who takes the first turn (rule 103.1)? Options are all players, the one who decides first. Only asked
   * with `GameConfig.chooses_first`.
   */
  | "first_turn"
  | { mulligan: {
    taken: number
  } }
  /** Act, or pass priority. */
  | "priority"
  | "choose_mode"
  /** Pay this optional cost, such as "kicker"? */
  | { pay_extra: {
    name: string
    cost: string
  } }
  /** Which of these costs to pay; the options are their positions. */
  | { choose_cost: {
    costs: string[]
  } }
  /** Objects to pay this cost with, apart from sacrificing and discarding. */
  | { pay_with: {
    cost: string
  } }
  | "choose_x"
  | { choose_target: {
    source: ObjectId
    index: number
  } }
  /** How much of a divided amount goes to `target`. */
  | { divide: {
    target: Target
    remaining: number
  } }
  /**
   * A colour, a creature type, a name... for this object. There can be many options, such as every creature
   * type.
   */
  | { choose: {
    source: ObjectId
    topic: CardPart
    /** For coins of which one is ignored: all that still have to be decided, this one first. */
    flips?: CoinsSeen[]
  } }
  /**
   * What `player` votes for; that is somebody else if you choose how they vote. `Choice.Done` is no vote, or
   * not another one.
   */
  | { vote: {
    source: ObjectId
    player: PlayerId
    /** The votes that are known already. */
    votes: [PlayerId, Choice][]
    /** What happens once everybody has voted. */
    then: CardPart[]
    /** Everybody only chooses something, which is no vote. */
    no_vote?: boolean
  } }
  /**
   * Which counters of `object` go away, or to `moved`: a kind for one counter, or a number if there is only
   * one kind left. When a cost is paid, `object` is the source, whatever the counters are taken from.
   */
  | { choose_counters: {
    source: ObjectId
    object: ObjectId
    moved?: ObjectId
  } }
  /** Choose a card or permanent, with `Choice.Done` if that is enough. */
  | { pick: {
    source: ObjectId
    /** How many more can be chosen. */
    left: number
    /** What happens next. In it, `last` and `picked` are what is chosen here, and `rest` is what is left. */
    then: CardPart[]
  } }
  /**
   * Which of these permanents of yours does this next, such as explore. Or to which of these permanents and
   * players your effect does it next.
   */
  | { which_next: {
    source: ObjectId
    effects: CardPart[]
  } }
  /**
   * You would draw a card: what happens instead? Options are what the changes are from, and `Choice.Done` if
   * you can just draw. `instead` is what each of them does.
   */
  | { instead_of_draw: {
    instead: CardPart[][]
  } }
  /**
   * You would lose the game: which of these happens instead? Options are what they are from, and `instead`
   * is what each of them does.
   */
  | { instead_of_losing: {
    instead: CardPart[][]
  } }
  /**
   * Which of the two piles is chosen. Options are "the first pile" and "the second pile"; the other one is
   * `rest` in `then`.
   */
  | { choose_pile: {
    source: ObjectId
    piles: [ObjectId[], ObjectId[]]
    then: CardPart[]
  } }
  /** Which door of a Room is unlocked or locked. */
  | { choose_door: {
    source: ObjectId
  } }
  /** Search your library as well, and not only the other zones? */
  | { search_too: {
    source: ObjectId
  } }
  /** Nothing to decide: these cards are shown to you, see `PlayerView.looking_at`. */
  | { look: {
    source: ObjectId
  } }
  /** Who gets another counter of each kind (rule 701.34). */
  | "proliferate"
  /** Which permanent to copy; `Choice.Done` copies nothing. */
  | { choose_copy: {
    object: ObjectId
  } }
  /** Which of these cards to manifest; the other goes to the graveyard. */
  | "choose_to_manifest"
  /** Pay a mana cost. `Choice.AutoPay` is always there and costs `life` on top of the mana. */
  | { pay_mana: {
    cost: string
    life?: number
  } }
  | "declare_attackers"
  | "declare_blockers"
  /**
   * Which of the piles this creature goes into, from 1 on, or 0 for none. Afterwards each pile blocks
   * another attacker, which chance chooses.
   */
  | { put_into_pile: {
    creature: ObjectId
    piles: number
  } }
  /** Which mana ability of this permanent the player has to activate. */
  | { use_mana_ability: {
    object: ObjectId
  } }
  /**
   * Combat damage from `attacker` to `to`. Also used for a blocker with several attackers, which is
   * `attacker` then.
   */
  | { assign_damage: {
    attacker: ObjectId
    to: Target
    remaining: number
  } }
  /** Which waiting trigger goes on the stack next. */
  | "order_triggers"
  | "discard"
  | "sacrifice"
  /** Found cards in the library. */
  | "search"
  /** Scry: pick cards to put on the bottom. Each one goes below the one before. */
  | "to_bottom"
  /** Surveil: pick cards to put into the graveyard. */
  | "to_graveyard"
  /**
   * Put these into a library, one after the other: the last pick ends up above the others. They go on top of
   * it, or to the `bottom`.
   */
  | { order_top: {
    bottom: boolean
  } }
  /** Legend rule: pick the one to keep. */
  | "keep_legend"
  /**
   * Both cards of a melded permanent were exiled: which one is the last, for what `source` says about "the
   * last card exiled with it" (rule 713.8b).
   */
  | { last_exiled: {
    source: ObjectId
  } }
  /** Which card is their companion, or none (rule 103.2b). */
  | "companion"
  /** Which conspiracy do you put into the command zone? Asked again until the answer is `Choice.Done`. */
  | "conspiracy"
  /**
   * Assist: who may help to pay for the spell, and that player is then asked for a number: how much generic
   * mana they pay (rule 702.132a).
   */
  | { assist: {
    spell: ObjectId
  } }
  /**
   * It would be destroyed, and more than one thing can happen instead: an Aura with umbra armor is
   * destroyed, or what the option says.
   */
  | { save_it: {
    object: ObjectId
  } }
  /** The Ring tempts you: which creature is your Ring-bearer (rule 701.54a)? */
  | "ring_bearer"
  /** Which room comes next, or with `enter` which dungeon to begin (rule 701.49). Options are their names. */
  | { venture: {
    enter: boolean
  } }
  /** Pick permanents that you do not untap in your untap step. */
  | "leave_tapped"
  /** What an Aura that was not cast attaches to. */
  | { attach_to: {
    aura: ObjectId
  } }
  /**
   * Whether a mutating creature spell goes on top of the creature that it merges with. It goes under it
   * otherwise (rule 702.140c).
   */
  | { merge_on_top: {
    spell: ObjectId
    with: ObjectId
  } }
  /** "You may". */
  | { may: {
    source: ObjectId
    /** What happens on yes. */
    effects: CardPart[]
    /** Whether a triggered ability asks this. */
    triggered?: boolean
  } }
  /** Pay so that something is not countered. */
  | { pay_to_save: {
    item: ObjectId
    cost: string
    pay: CardPart
  } }
  /** Pay this while something resolves? */
  | { may_pay: {
    source: ObjectId
    cost: string
    pay: CardPart
    /** What happens on yes, and on no. */
    then: CardPart[]
    otherwise: CardPart[]
    /** Whether a triggered ability asks this. */
    triggered?: boolean
  } }
  | "choose_mana"
  /**
   * Several effects change the same damage: which one applies first (rule 616.1). Options are the sources of
   * those effects.
   */
  | { order_replacements: {
    damage: CardPart
  } }
  /**
   * It would be put into a graveyard, and more than one thing can happen instead: which one does?
   * `Choice.Replacement` says what it is from, `Choice.Word` what it is where nothing on the battlefield
   * does it.
   */
  | { instead_of_graveyard: {
    object: ObjectId
  } }
  /** Put this on top of its owner's library instead of into a graveyard? */
  | { onto_library: {
    object: ObjectId
  } }
  /**
   * Put your commander into the command zone instead of `to`, or from there if it is a graveyard or exile
   * (rule 903.9).
   */
  | { command_zone: {
    object: ObjectId
    to: Zone
  } }
  /** Which attackers attack as a band (rule 702.22). Options are `Choice.Band` and `Choice.Done`. */
  | "form_bands"
  /** Which player or planeswalker a creature that enters attacking attacks. */
  | { attack_what: {
    attacker: ObjectId
  } }
  /** Add the text of a card with splice from the hand to this spell, or no more. */
  | { splice: {
    onto: ObjectId
  } }
  /** Cast one of these cards now, or no more of them. */
  | { may_cast: {
    objects: ObjectId[]
    free: boolean
  } }
  /** Which sticker to put on something, or none (rule 123.3). Options are `Choice.Sticker` and `Choice.Done`. */
  | { choose_sticker: {
    source: ObjectId
  } }
  /** What this sticker goes on. */
  | { stick_on: {
    sticker: StickerView
  } }
  /** Which of the cards that were one permanent keeps its stickers (rule 123.5c). */
  | "keep_stickers"
  /**
   * Where the word on a name sticker goes. The options are the names that the object could have then (rule
   * 123.6b).
   */
  | { place_word: {
    object: ObjectId
  } }
  /**
   * What to do with the dice that this player rolled, before anything sees the results (rules 706.2, 706.6).
   * Options are `Choice.Roll`, and `Choice.Done` if nobody has to.
   */
  | { change_roll: {
    source: ObjectId
    player: PlayerId
    rolls: number[]
  } }
  /** A new target for a spell or ability instead of `old`. The first option keeps it. */
  | { new_target: {
    item: ObjectId
    old: Target
  } }

export type OptionView = {
  index: number
  /** Plain English. */
  text: string
  choice: Choice
}

export type NextGame = {
  /** Which seats have said with which deck they play. Once all have, the game begins. */
  ready: boolean[]
  /** Who decides at the start of the game who takes the first turn. */
  chooser: PlayerId
  /**
   * The deck of this seat: what it has just said, or else the one of the last game. Others never see it, and
   * neither do they learn that it changed.
   */
  deck: Deck | null
  /** The deck of this seat at the start of the match. */
  original: Deck | null
  /**
   * Cards of which everybody can take as many as they like, such as basic lands in Limited. All others have
   * to be in `original`.
   */
  free_cards: string[]
}

export type StickerKind = "name" | "ability" | "power_and_toughness" | "art"

/** One mana with something special about it. Its amount is in the `ManaPool` of the player as well. */
export type Mana = {
  kind: ManaType
  snow?: boolean
  treasure?: boolean
  creature?: boolean
  artifact?: boolean
  desert?: boolean
  cave?: boolean
  /** Only noted if something in the game minds it. */
  basic_land?: boolean
  rule?: CardPart
}

export type CommanderView = {
  card: CardId
  /** What it is now, if the viewer may know. */
  object: ObjectId | null
  /** How often it was cast from the command zone. It costs {2} more for each. */
  casts: number
  /** Combat damage it dealt to each player. */
  damage: number[]
}

/** What the rules remember about a player beside life and counters. */
export type Status = {
  titles?: Title[]
  /** From 0 to 4, which is the maximum. */
  speed: number
  /** How often the Ring tempted this player. */
  temptations: number
  ring_bearer?: ObjectId
  /** The dungeon card in the command zone and the room with the marker. */
  dungeon?: [ObjectId, number]
  /** Dungeons that were completed. */
  completed?: CardId[]
}

/** What an object is right now, after all continuous effects. */
export type Characteristics = {
  name: string
  controller: PlayerId
  /** Of the printed cost (rule 202.3). */
  mana_value: number
  colors: Color[]
  types: CardType[]
  supertypes: Supertype[]
  subtypes: string[]
  /** It has every creature type, on top of `subtypes` (rule 702.73). */
  every_creature_type?: boolean
  /** It also has all names of nonlegendary creature cards. */
  every_creature_name?: boolean
  /** Only creatures and Vehicles have one. */
  power: number | null
  toughness: number | null
  /** Before anything was added to it or switched (rule 208.4b). */
  base_power?: number
  base_toughness?: number
  /** Such as flying. Those with a number or a cost are objects. */
  keywords: CardPart[]
  /** All others, as in the definition of the card. */
  abilities: CardPart[]
  /** Only for the engine itself. */
  given?: unknown
  /** What it can't or must do, such as attack. */
  restrictions: CardPart[]
  /** How many creatures it can block beyond the first. */
  extra_blocks: number
  /** How many loyalty abilities more than usual can be activated each turn. */
  more_loyalty: number
  /** Only for the engine itself. */
  more_uses?: unknown
  /** Each blocker has to match all of these. */
  blocked_only_by: CardPart[]
  /** What it blocks has to match all of these. */
  blocks_only?: CardPart[]
  /** How many counters of a kind it can have at most. */
  max_counters?: [string, number][]
  /** What it is attached to has to match all of these. */
  attached_only_to?: CardPart[]
  /** What it must do in combat, and other limits. */
  combat?: CombatDuty[]
  /** How much greater its power counts as when it crews. */
  crew_power?: number
  /** The same when it saddles. */
  saddle_power?: number
  /** How many times as great it counts when it crews, or stations. 0 is once. */
  crew_times?: number
  station_times?: number
  /** Only for the engine itself. */
  enters?: unknown
  /** Words such as "saddled" and "monstrous". */
  marks?: string[]
  /** What it can be attached to if it is an Aura. */
  enchant?: CardPart
  /** What can't target it. */
  untargetable?: Ban[]
  /** What can't be attached to it. */
  repels?: Repelled[]
  /** Only for the engine itself. */
  cant_have?: unknown
  /** Only for the engine itself. */
  more_abilities?: unknown
  /** There is an {X} in its mana cost. */
  x_in_cost?: boolean
  has_adventure?: boolean
}

/** How a card came to be face down. That decides what it looks like and how it can be turned face up. */
export type FaceDown =
  /** A 2/2 creature without anything else. */
  | "morph"
  /** It also has ward {2}. */
  | "disguise"
  /** Like morph. A creature card can be turned up for its mana cost. */
  | "manifest"
  /** Like disguise, and turned up like a manifested card. */
  | "cloak"
  /**
   * Like morph, and it is turned face up right before it becomes tapped, assigns or deals damage or is dealt
   * damage.
   */
  | "masked"
  /** In exile. It has no characteristics at all. */
  | "exiled"
  /** A conspiracy in the command zone, also without any (rule 315.5b). */
  | "agenda"

/** The latest choices of each kind. */
export type Chosen = {
  colors?: Color[]
  creature_types?: string[]
  /** Creature types that were chosen before these, if each has to be new. */
  earlier?: string[]
  land_types?: string[]
  card_types?: CardType[]
  names?: string[]
  players?: PlayerId[]
  number?: number
  /** Words that stand for something on the card. */
  words?: string[]
  /** What a copy of something was at that moment. */
  copy?: Copied
  /** Only this player knows what was chosen. */
  secret?: PlayerId
}

/** One half of a Room (rule 709.5). Only an unlocked one does something. */
export type DoorView = {
  name: string
  cost: ManaCost | null
  text: string
  unlocked: boolean
}

export type StackKind = "spell" | "activated" | "triggered"

/** How a spell was cast. The permanent it becomes remembers it (rule 607.2q). */
export type CastInfo = {
  /** The zone it was cast from. Empty if it was not cast. */
  from: Zone | null
  /** "flashback", "escape"... Empty for the usual way. */
  way: string
  x: number
  /** Optional costs, and how often each was paid. */
  paid: [string, number][]
  spent: ManaPool
  /** How much of it was from snow permanents. */
  snow_spent?: number
  /** The same for Treasures and for creatures. */
  treasure_spent?: number
  creature_spent?: number
  artifact_spent?: number
  desert_spent?: number
  cave_spent?: number
  /** For how many Phyrexian mana symbols life was paid. */
  paid_with_life?: number
  /** The costs contain {X}. */
  costs_x?: boolean
  /** They contain {C}. */
  costs_c?: boolean
  /** Cards that were spliced onto it. */
  spliced?: ObjectId[]
  /** Mana could be spent on it as though it were something else. */
  any_mana?: AnyMana
  /** What the spell and the permanent it becomes got from the mana. */
  gained?: [CardPart[], CardPart][]
  /** Which of the conditions in `as_cast` of the card were true. */
  as_cast?: boolean[]
  counted_as_cast?: number[]
  /** How many modes were chosen, if it has modes. */
  modes?: number
  /** Mana of these types was from snow permanents. */
  snow_mana?: ManaPool
  /** It is exiled instead of going anywhere else from the stack. */
  exile_after: boolean
  /** What happens right after the permanent entered, see `Way.then`. */
  then?: CardPart[]
  /** It is exiled instead of going to the graveyard from the stack. */
  exile_if_buried: boolean
  /** Whose effect says so. */
  exiler?: ObjectId
  /** It goes to the bottom of its owner's library instead. */
  bottom_after?: boolean
  /** What was sacrificed, discarded, exiled... to pay the costs. */
  with?: ObjectId[]
  /** A sorcery couldn't have been cast at that time. */
  off_time?: boolean
  /** The creatures that convoked it. */
  convoked?: ObjectId[]
  /** Who was promised a gift. */
  promised?: PlayerId
  /** Only for the engine itself. */
  payment?: unknown
}

/** Coins that somebody flipped for one flip: all but one are ignored. */
export type CoinsSeen = {
  player: PlayerId
  coins: number
  /** How many came up heads, or are won. */
  good: number
}

/** The six types of mana (rule 106.1b). */
export type ManaType = "W" | "U" | "B" | "R" | "G" | "C"

export type CardType =
  | "artifact"
  | "battle"
  /** Stays in the command zone for the whole game (rule 315). */
  | "conspiracy"
  | "creature"
  /** Waits outside the game until somebody ventures into it (rule 309). */
  | "dungeon"
  | "enchantment"
  | "instant"
  | "kindred"
  | "land"
  | "planeswalker"
  | "sorcery"

export type Supertype = "basic" | "legendary" | "snow" | "world"

/** A rule for a creature in combat, and what says so. */
export type CombatDuty = {
  rule: CardPart
  you: PlayerId
  source: ObjectId
}

/** What can't target a permanent, and what says so. */
export type Ban = {
  rule: CardPart
  you: PlayerId
  source: ObjectId
}

/** What can't be attached to a permanent, and what says so. */
export type Repelled = {
  what: CardPart
  you: PlayerId
  source: ObjectId
}

/** Copiable values that an object has instead of its own (rule 707.2). */
export type Copied = {
  card: CardId
  /** "Except it has haste": copies of this have it too (rule 707.9). */
  except?: CardPart[]
  /**
   * A token of something that only copied a double-faced permanent does not have the other face (rule
   * 707.8a).
   */
  one_face?: boolean
  /** The numbers that are lit up on an Attraction. */
  lights?: number[]
  /** Only for the engine itself. */
  flipped?: unknown
  /** Only for the engine itself. */
  rooms?: unknown
}

/** Whether mana counts as something that it is not. */
export type AnyMana =
  | "no"
  /** Mana from snow sources as though it were mana of any colour. */
  | "snow"
  /** As though it were mana of any colour. */
  | "color"
  /** As though it were mana of any type, which includes colourless. */
  | "type"
  /** Colorless mana as though it were mana of any color. */
  | "colorless"
