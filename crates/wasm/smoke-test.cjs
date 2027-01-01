// Plays a whole game through the bindings: crates/wasm/build.sh nodejs && node crates/wasm/smoke-test.cjs
const assert = require('node:assert')
const { GameSession, cards, formats, bots, parseDeck, importDeck, checkDeck, useCards, cardNames, card } = require('./pkg/rules_wasm.js')

const deck = JSON.parse(parseDeck('24 Forest\n4 Timber Bear\n4 Trampling Boar\n4 Grove Mystic\n24 Mountain'))
assert.deepEqual(JSON.parse(checkDeck('sixty_card', JSON.stringify(deck))), [])
assert.deepEqual(JSON.parse(importDeck('4 timber bear (ABC) 12 *F*')).deck.main, [['Timber Bear', 4]])
assert.equal(JSON.parse(checkDeck('sixty_card', '{"main": [["Forest", 1]]}')).length, 1)
assert(JSON.parse(cards()).some(c => c.name === 'Forest'))
assert(JSON.parse(formats()).some(f => f.id === 'sixty_card'))
assert.deepEqual(JSON.parse(bots()), ['rules', 'random'])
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
assert.throws(() => card('Unfinished'), /power/)
assert.throws(() => new GameSession(JSON.stringify({ format: 'open', seed: 5, seats: [{ name: 'A', deck: JSON.parse(parseDeck('60 Unfinished')) }, { name: 'B', deck: JSON.parse(parseDeck('60 Heath')) }] })), /power/)
useCards()
assert(JSON.parse(cards()).some(c => c.name === 'Timber Bear'))

console.log(`ok: ${steps} choices, ${seen} events`)
