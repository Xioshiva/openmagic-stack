// Plays whole games through game.js, without a page:
// crates/wasm/build.sh web && node web/test.mjs
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import init, * as engine from '../crates/wasm/pkg/rules_wasm.js'
import { autoChoice, fighters, steps, Table } from './game.js'
import { packs } from './packs/index.js'

await init({ module_or_path: await readFile(new URL('../crates/wasm/pkg/rules_wasm_bg.wasm', import.meta.url)) })

let asked = 0
let attacks = 0
async function playGame(setup, settings) {
  const table = new Table(engine, setup, { delay: 0, ...settings }, () => {})
  await table.run()
  for (let step = 0; !table.state.view.result; step++) {
    assert(step < 20000, 'the game does not end')
    if (table.state.view.players[0].lost) break
    assert(table.myTurnToChoose)
    const { options } = table.state.decision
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
