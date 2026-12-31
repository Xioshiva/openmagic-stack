// The start screen, and the wiring between engine, game and view.
import init, * as engine from '../crates/wasm/pkg/rules_wasm.js'
import { decks } from './decks.js'
import { Table } from './game.js'
import { h, View } from './view.js'

const root = document.getElementById('app')
const settings = { stops: 'useful', autoPay: true, delay: 400 }
const OWN = 'own'

function startScreen(problem) {
  const deckPicker = (label, name, selected) => {
    const list = h('textarea', { name: `${name}-list`, rows: 12, spellcheck: false, 'aria-label': `${label}: card list` })
    const select = h('select', { name }, Object.keys(decks).map((d, i) => h('option', { value: d, selected: i === selected }, d)),
      h('option', { value: OWN }, 'My own list'))
    const update = () => {
      list.readOnly = select.value !== OWN
      if (select.value !== OWN) list.value = decks[select.value]
    }
    select.addEventListener('change', update)
    update()
    return h('fieldset', {}, h('legend', {}, label), select, list)
  }
  // Previews in other apps often forbid sending forms, so the button does it all.
  const form = h('form.start', { onsubmit: e => e.preventDefault() },
    h('h1', {}, 'OpenMagic Stack test table'),
    h('p', {}, 'Play a two-player game against a bot. The rules come from the engine; this page only draws them.'),
    h('div.decks', {}, deckPicker('Your deck', 'mine', 0), deckPicker("The bot's deck", 'theirs', 1)),
    h('div.fields', {},
      h('label', {}, 'Opponent ', h('select', { name: 'bot' }, JSON.parse(engine.bots()).map(b => h('option', { value: b }, b)))),
      h('label', {}, 'Your name ', h('input', { name: 'name', value: 'Player', size: 10, maxLength: 30, required: true })),
      h('label', {}, 'Your seat ', h('select', { name: 'who' }, h('option', { value: 'me' }, 'I play'), h('option', { value: 'bot' }, 'a bot plays, I watch'))),
      h('label', {}, 'Deck rules ', h('select', { name: 'format' }, JSON.parse(engine.formats()).map(f => h('option', { value: f.id }, f.name)))),
      h('label', {}, 'Seed ', h('input', { name: 'seed', inputMode: 'numeric', placeholder: 'random', size: 12, title: 'The same seed and decks give the same shuffles' }))),
    h('p.problem', { role: 'alert' }, problem ?? ''),
    h('button.main', { type: 'button', onclick: () => begin(new FormData(form)) }, 'Start game'),
    h('p.small', {}, 'Unofficial fan project, not affiliated with Wizards of the Coast. All cards are original to this project.'))
  root.replaceChildren(form)

  function begin(data) {
    const bot = data.get('bot')
    const seed = data.get('seed').trim() || String(crypto.getRandomValues(new Uint32Array(1))[0])
    try {
      if (!/^\d+$/.test(seed)) throw new Error('The seed must be a whole number.')
      const format = data.get('format')
      const deck = (key, owner) => {
        const parsed = engine.parseDeck(data.get(`${key}-list`))
        const problems = JSON.parse(engine.checkDeck(format, parsed))
        if (problems.length) throw new Error(`${owner}: ${problems.map(p => p.message).join('; ')}`)
        return JSON.parse(parsed)
      }
      const watching = data.get('who') === 'bot'
      play({
        format, seed,
        seats: [
          { name: watching ? 'Bot 1' : data.get('name').trim() || 'Player', deck: deck('mine', 'Your deck'), ...(watching && { bot }) },
          { name: watching ? 'Bot 2' : 'Bot', deck: deck('theirs', "The bot's deck"), bot },
        ],
      })
    } catch (e) {
      form.querySelector('.problem').textContent = e.message
    }
  }
}

function play(setup) {
  let table
  const view = new View(root, {
    onLeave() {
      table.close()
      view.destroy()
      startScreen()
    },
    onSave() {
      // Such previews also forbid downloads.
      if (self !== top) return view.showText('Copy this record of the game', table.game.record())
      const url = URL.createObjectURL(new Blob([table.game.record()], { type: 'application/json' }))
      h('a', { href: url, download: `game-${setup.seed}.json` }).click()
      setTimeout(() => URL.revokeObjectURL(url), 1000)
    },
  })
  try {
    table = new Table(engine, setup, settings, t => view.draw(t))
  } catch (e) {
    view.destroy()
    throw e
  }
  table.run()
}

try {
  await init(globalThis.RULES_WASM && { module_or_path: await globalThis.RULES_WASM })
  startScreen()
} catch (e) {
  root.replaceChildren(h('p.notice', {}, `The rules engine did not load (${e.message}). Build it with crates/wasm/build.sh web and open this page through a web server; see web/README.md.`))
}
