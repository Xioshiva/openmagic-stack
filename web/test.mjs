// Plays whole games through game.js, without a page:
// crates/wasm/build.sh web && node web/test.mjs
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import init, * as engine from '../crates/wasm/pkg/rules_wasm.js'
import { decks } from './decks.js'
import { autoChoice, Table } from './game.js'

await init({ module_or_path: await readFile(new URL('../crates/wasm/pkg/rules_wasm_bg.wasm', import.meta.url)) })

const parsed = Object.entries(decks).map(([name, list]) => {
  const deck = engine.parseDeck(list)
  assert.deepEqual(JSON.parse(engine.checkDeck('sixty_card', deck)), [], name)
  return JSON.parse(deck)
})

let asked = 0
for (const stops of ['useful', 'possible', 'always']) {
  for (const [i, deck] of parsed.entries()) {
    const seats = [{ name: 'Ann', deck }, { name: 'Bot', deck: parsed[(i + 1) % parsed.length], bot: 'rules' }]
    const table = new Table(engine, { seed: 7 + i, seats }, { stops, autoPay: i % 2 === 0, delay: 0 }, () => {})
    await table.run()
    for (let step = 0; !table.state.view.result; step++) {
      assert(step < 20000, 'the game does not end')
      assert(table.myTurnToChoose)
      const { options } = table.state.decision
      if (table.state.can_take_back && step % 5 === 0) await table.takeBack()
      else if (step % 97 === 96) await table.skipRestOfTurn()
      else await table.choose(options.find(o => o.choice.play_land) ?? options[(step * 7) % options.length])
      assert.equal(table.error, null)
      asked++
    }
    assert(table.log.some(l => l.includes('Ann')) && !table.log.some(l => /Player \d/.test(l)))
  }
}

// Skipping a turn still stops for spells of the opponent that can be answered.
const state = controller => ({
  seat: 0,
  view: { turn: 3, active: 0, step: 'end', stack: [{ controller }] },
  decision: { kind: 'priority', options: [{ index: 0, choice: 'pass' }, { index: 1, choice: { cast: 9 } }] },
})
const settings = { stops: 'useful', autoPay: true }
assert.equal(autoChoice(state(1), settings, 3), undefined)
assert.equal(autoChoice(state(0), settings, 3).choice, 'pass')

console.log(`ok: ${asked} choices`)
