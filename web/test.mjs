// Plays whole games through game.js, without a page:
// crates/wasm/build.sh web && node web/test.mjs
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import init, * as engine from '../crates/wasm/pkg/rules_wasm.js'
import { autoChoice, choiceOf, fighters, kindOf, steps, Table } from './game.js'
import { packs } from './packs/index.js'

await init({ module_or_path: await readFile(new URL('../crates/wasm/pkg/rules_wasm_bg.wasm', import.meta.url)) })

let asked = 0
let attacks = 0
const seen = new Set()
async function playGame(setup, settings) {
  const table = new Table(engine, setup, { delay: 0, ...settings }, () => {})
  await table.run()
  for (let step = 0; !table.state.view.result; step++) {
    assert(step < 20000, 'the game does not end')
    if (table.state.view.players[0].lost) break
    assert(table.myTurnToChoose)
    const { options } = table.state.decision
    seen.add(kindOf(table.state.decision)[0])
    for (const o of options) {
      const [name, value] = choiceOf(o)
      seen.add(name)
      if (name !== 'cast' && name !== 'cast_as') continue
      const { object, way } = name === 'cast' ? { object: value, way: 0 } : value
      const { price } = table.state.view.casting.find(c => c.object === object && c.way === way)
      seen.add(price)
    }
    if (table.state.can_take_back && step % 5 === 0) await table.takeBack()
    else if (table.attacks.length && step % 3) {
      const attacked = () => table.log.filter(l => l.includes(' attacks ')).length
      const [before, more] = [attacked(), table.attacks.length + fighters(table.state.view, 0).length]
      await table.attackWithAll()
      assert(attacked() >= before + more)
      attacks++
    }
    else if (step % 97 === 96) await table.skipTo(step % 2 ? undefined : steps[step % steps.length])
    else await table.choose(options.find(o => o.choice.play_land) ?? options[(step * 7) % options.length])
    assert.equal(table.error, null)
    asked++
  }
  assert(table.log.some(l => l.includes('Ann')) && !table.log.some(l => /Player \d/.test(l)))
}

// Node does not fetch files, so a pack that lies next to the page is read here.
globalThis.fetch = async url => ({ ok: true, text: () => readFile(url, 'utf8') })

for (const [id, pack] of Object.entries(packs)) {
  engine.useCards(await pack.load())
  const parsed = Object.entries(pack.decks).map(([name, list]) => {
    const deck = engine.parseDeck(list)
    assert.deepEqual(JSON.parse(engine.checkDeck('sixty_card', deck)), [], `${id}: ${name}`)
    return JSON.parse(deck)
  })
  for (const stops of ['useful', 'possible', 'always']) {
    for (const [i, deck] of parsed.entries()) {
      const seats = [{ name: 'Ann', deck }, { name: 'Bot', deck: parsed[(i + 1) % parsed.length], bot: 'rules' }]
      await playGame({ seed: 7 + i, seats }, { stops, autoPay: i % 2 === 0 })
    }
  }
  const [deck, theirs] = parsed
  const bots = ['Bot 1', 'Bot 2', 'Bot 3'].map(name => ({ name, deck: theirs, bot: 'rules' }))
  await playGame({ format: 'open', seed: 3, seats: [{ name: 'Ann', deck }, ...bots] }, { stops: 'useful', autoPay: true })
}

// Cards with several faces, and other ways to pay for a card.
const creature = (name, power, toughness, more) => ({ name, types: ['creature'], power, toughness, ...more })
const gain = amount => ({ effects: [{ gain_life: { amount } }] })
const sorcery = (name, cost, more) => ({ name, cost, types: ['sorcery'], spell: gain(2), ...more })
const land = name => ({ name, types: ['land'], abilities: [{ activated: { cost: ['tap'], do: { effects: [{ add_mana: { mana: ['{G}'] } }] } } }] })
const cards = [
  { ...land('Forest'), supertypes: ['basic'], subtypes: ['Forest'] },
  creature('Night Child', 2, 2, {
    cost: '{1}{G}', layout: 'transform', faces: [creature('Night Beast', 5, 4, { colors: ['G'] })],
    abilities: [{ activated: { cost: [{ mana: '{2}' }], do: { effects: [{ transform: 'this' }] } } }],
  }),
  sorcery('River Song', '{1}{G}', { layout: 'modal', faces: [land('River Bank')] }),
  creature('Trail Giant', 4, 3, { cost: '{2}{G}', layout: 'adventure', faces: [sorcery('Long Trail', '{G}', { subtypes: ['Adventure'] })] }),
  { name: 'Sun // Rain', layout: 'split', faces: [sorcery('Sun', '{G}'), sorcery('Rain', '{2}{G}')] },
  sorcery('Old Tale', '{G}', { flashback: [{ mana: '{2}{G}' }, { pay_life: 1 }] }),
  creature('Brief Guest', 3, 3, { cost: '{3}{G}', ways: [{ name: 'evoke', cost: '{G}' }] }),
  sorcery('Rich Feast', '{G}', { kicker: '{2}' }),
  sorcery('Hard Bargain', '{G}', { additional_costs: [{ one_of: [{ pay_life: 2 }, { discard: { count: 1 } }] }] }),
]
engine.useCards(JSON.stringify(cards))
const deck = { main: cards.map(({ name }) => [name, name === 'Forest' ? 20 : 5]) }
for (const seed of [1, 2, 3, 4]) {
  await playGame({ format: 'open', seed, seats: [{ name: 'Ann', deck }, { name: 'Bot', deck, bot: 'rules' }] }, { stops: 'useful', autoPay: true })
}
for (const thing of ['cast_as', 'play_land_as', 'pay_extra', 'choose_cost', '{2}{G}, pay 1 life']) assert(seen.has(thing), thing)

// Skipping a turn still stops for spells of the opponent that can be answered.
const state = (step, ...stack) => ({
  seat: 0,
  view: { turn: 3, active: 0, step, stack },
  decision: { kind: 'priority', options: [{ index: 0, choice: 'pass' }, { index: 1, choice: { cast: 9 } }] },
})
const settings = { stops: 'useful', autoPay: true }
assert.equal(autoChoice(state('end', { controller: 1 }), settings, { turn: 3 }), undefined)
assert.equal(autoChoice(state('end', { controller: 0 }), settings, { turn: 3 }).choice, 'pass')
// Going on to a step passes until it is there, and then asks.
const upkeep = { turn: 3, step: 'upkeep' }
assert.equal(autoChoice(state('untap'), settings, upkeep).choice, 'pass')
assert.equal(autoChoice(state('upkeep'), settings, upkeep), undefined)
assert.equal(autoChoice(state('draw'), settings, upkeep).choice, 'pass')
assert.equal(autoChoice(state('precombat_main'), settings, upkeep), undefined)

assert(attacks > 10)
console.log(`ok: ${asked} choices`)
