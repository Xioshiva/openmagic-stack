// Plays a whole game through the bindings: crates/wasm/build.sh nodejs && node crates/wasm/smoke-test.cjs
const assert = require('node:assert')
const { GameSession, DraftSession, draftBots, version, cards, formats, bots, parseDeck, importDeck, checkDeck, useCards, useFormats, withLeaders, readyDecks, cardNames, card, searchCards, prepareSearch, isBuiltIn } = require('./pkg/rules_wasm.js')

const deck = JSON.parse(parseDeck('24 Forest\n4 Timber Bear\n4 Trampling Boar\n4 Grove Mystic\n24 Mountain'))
assert.deepEqual(JSON.parse(checkDeck('sixty_card', JSON.stringify(deck))), [])
assert.deepEqual(JSON.parse(importDeck('4 timber bear (ABC) 12 *F*')).deck.main, [['Timber Bear', 4]])
assert.equal(JSON.parse(checkDeck('sixty_card', '{"main": [["Forest", 1]]}')).length, 1)
assert(JSON.parse(cards()).some(c => c.name === 'Forest'))
assert(JSON.parse(formats()).some(f => f.id === 'sixty_card'))
assert.deepEqual(JSON.parse(bots()), ['rules', 'random'])
assert(JSON.parse(version()).messages >= 1)
assert.throws(() => new GameSession('{"seed": 1, "seats": []}'), Error)

let game = new GameSession(JSON.stringify({ seed: 5, seats: [{ name: 'Ann', deck }, { name: 'Bot', deck, bot: 'random' }] }))
const ask = request => JSON.parse(game.handle(0, JSON.stringify(request)))
let seen = 0
let steps = 0
for (;;) {
  game.runBots(100000)
  const now = ask({ type: 'look', seen })
  seen = now.seen
  if (now.view.result) break
  assert(now.decision.options.length > 0)
  const option = (steps * 7) % now.decision.options.length
  const after = ask({ type: 'choose', revision: now.revision, option, seen })
  assert.equal(after.type, 'update')
  seen = after.seen
  // Save and load in the middle, through JavaScript's own JSON.
  if (++steps === 50) game = GameSession.fromRecord(JSON.stringify(JSON.parse(game.record())))
  assert(steps < 100000)
}
assert(steps > 50)
assert.equal(game.waitingFor(), undefined)

// Two bots play by themselves.
const seats = JSON.parse(bots()).map(bot => ({ name: bot, deck, bot }))
const match = new GameSession(JSON.stringify({ seed: 5, seats }))
match.runBots(100000)
assert.equal(match.waitingFor(), undefined)

// Best of three against a bot, with sideboarding after each game.
const beside = JSON.parse(parseDeck('24 Forest\n36 Timber Bear\nSideboard\n4 Trampling Boar'))
let three = new GameSession(JSON.stringify({ format: 'open', seed: 5, best_of: 3, seats: [{ name: 'Ann', deck: beside }, { name: 'Bot', deck, bot: 'rules' }] }))
const tell = request => JSON.parse(three.handle(0, JSON.stringify(request)))
let now = tell({ type: 'look' })
let changed = 0
while (!now.match.result) {
  three.runBots(100000)
  now = tell({ type: 'look' })
  if (now.match.next) {
    assert.deepEqual(now.match.next.ready, [false, true])
    assert.equal(three.waitingFor(), 0)
    three = GameSession.fromRecord(three.record())
    now = tell({ type: 'sideboard', main: [['Forest', 24], ['Timber Bear', 32], ['Trampling Boar', 4]], sideboard: [['Timber Bear', 4]] })
    assert.equal(now.type, 'update', now.message)
    assert.equal(now.match.game, ++changed + 1)
  } else if (now.decision) {
    now = tell({ type: 'choose', revision: now.revision, option: 0 })
  }
}
assert(changed >= 1)
assert.equal(Math.max(...now.match.wins), 2)
assert.throws(() => new GameSession(JSON.stringify({ seed: 5, best_of: 2, seats })), /odd/)

// Other cards instead of the starter set.
useCards(JSON.stringify([
  { name: 'Heath', types: ['land'], supertypes: ['basic'], subtypes: ['Forest'] },
  { name: 'Badger', cost: '{G}', types: ['creature'], power: 1, toughness: 1 },
]))
assert.deepEqual(JSON.parse(cards()).map(c => c.name), ['Heath', 'Badger'])
const own = JSON.parse(parseDeck('30 Heath\n30 Badger'))
const other = new GameSession(JSON.stringify({ format: 'open', seed: 5, seats: [{ name: 'A', deck: own, bot: 'rules' }, { name: 'B', deck: own, bot: 'rules' }] }))
other.runBots(100000)
assert.equal(other.waitingFor(), undefined)
assert.throws(() => useCards('[{"name": "Badger"}]'), Error)
// The same as a pack: one card per line, read when needed.
useCards('{"name":"Heath","types":["land"],"supertypes":["basic"],"subtypes":["Forest"]}\n{"name":"Unfinished","types":["creature"]}\n')
new GameSession(JSON.stringify({ format: 'open', seed: 5, seats: [{ name: 'A', deck: JSON.parse(parseDeck('60 Heath')) }, { name: 'B', deck: JSON.parse(parseDeck('60 Heath')) }] }))
assert.deepEqual(JSON.parse(cardNames()), ['Heath', 'Unfinished'])
assert.equal(JSON.parse(card('Heath')).types[0], 'land')
// The numbers that docs/SESSION.md names: a card, its back, and what comes from the rules.
assert.deepEqual([0, 268435456, 268435391, 268435392].map(isBuiltIn), [false, false, false, true])
assert.throws(() => card('Unfinished'), /power/)
assert.throws(() => new GameSession(JSON.stringify({ format: 'open', seed: 5, seats: [{ name: 'A', deck: JSON.parse(parseDeck('60 Unfinished')) }, { name: 'B', deck: JSON.parse(parseDeck('60 Heath')) }] })), /power/)
assert.equal(JSON.parse(searchCards('{}')).total, 1)
useCards()
assert(JSON.parse(cards()).some(c => c.name === 'Timber Bear'))
assert.equal(JSON.parse(searchCards('{"words": "timber bear"}')).total, 1)

console.log(`ok: ${steps} choices, ${seen} events`)

// The real cards with their formats and ready-made decks.
const data = name => require('node:fs').readFileSync(`${__dirname}/../cards/data/magic/${name}`, 'utf8')
useCards(data('tokens.jsonl') + data('cards.jsonl'))
useFormats(data('formats.json'), data('pools.txt'))
assert.equal(JSON.parse(formats())[0].id, 'commander')
const ready = JSON.parse(readyDecks(data('decks.txt'), 'commander'))
assert(ready.length > 3)
const krenko = JSON.parse(importDeck('1 Krenko, Mob Boss\n1 Goblin Guide\n98 Mountain')).deck
assert.deepEqual(JSON.parse(withLeaders('commander', JSON.stringify(krenko)))[0].deck.commanders, ['Krenko, Mob Boss'])
assert(prepareSearch(1000) > 30000)
const goblins = JSON.parse(searchCards('{"words": "goblin", "colors": ["R"], "format": "modern", "limit": 10}'))
assert(goblins.total > 100 && goblins.cards.length === 10 && goblins.cards[0].name.startsWith('Goblin'))
assert.equal(prepareSearch(0), 0)
assert.throws(() => searchCards('{"format": "none"}'), /none/)
const led = ready.slice(0, 2).map(d => ({ name: d.name, deck: JSON.parse(parseDeck(d.list)), bot: 'rules' }))
const commander = new GameSession(JSON.stringify({ format: 'commander', seed: 5, seats: led }))
commander.runBots(100000)
assert.equal(commander.waitingFor(), undefined)
assert.throws(() => useFormats('[{"id": "a", "name": "A", "pool": "none"}]'), /none/)
useFormats()
assert.equal(JSON.parse(formats())[0].id, 'sixty_card')
useCards()

// A draft against three bots, and the games with its decks.
useCards(data('tokens.jsonl') + data('cards.jsonl'))
useFormats(data('formats.json'), data('pools.txt'))
const set = JSON.parse(data('sets/fdn.json'))
const people = [{ name: 'Ann' }, ...[1, 2, 3].map(i => ({ name: `Bot ${i}`, bot: JSON.parse(draftBots())[0] }))]
let draft = new DraftSession(JSON.stringify({ sets: [set, set, set], seed: 5, seats: people }))
const say = request => JSON.parse(draft.handle(0, JSON.stringify(request)))
let table = say({ type: 'look' })
while (table.pack) {
  assert.equal(table.pool.length, table.revision)
  const { card } = say({ type: 'ask_bot' })
  table = say({ type: 'pick', revision: table.revision, card })
  if (table.revision === 20) draft = DraftSession.fromRecord(JSON.stringify(JSON.parse(draft.record())))
}
assert.equal(table.stage, 'building')
assert.equal(draft.deck(0), undefined)
assert.equal(say({ type: 'deck', main: [['Forest', 39]] }).type, 'error')
table = say({ type: 'deck', main: say({ type: 'ask_bot' }).deck.main })
assert.equal(table.stage, 'done')
const drafted = people.slice(0, 2).map((p, i) => ({ name: p.name, deck: JSON.parse(draft.deck(i)), bot: 'rules' }))
const limited = new GameSession(JSON.stringify({ format: 'limited', seed: 5, best_of: 3, seats: drafted }))
limited.runBots(100000)
assert.equal(limited.waitingFor(), undefined)
assert.throws(() => new DraftSession(JSON.stringify({ sets: [set], seed: 5, seats: people.slice(0, 1) })), /2 to 8/)
useFormats()
useCards()
