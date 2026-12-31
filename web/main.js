// The start screen, and the wiring between engine, game and view.
import init, * as engine from '../crates/wasm/pkg/rules_wasm.js'
import { Table } from './game.js'
import { packs } from './packs/index.js'
import { findPictures } from './pictures.js'
import { h, pictureKey, View } from './view.js'

const root = document.getElementById('app')
const settings = { stops: 'useful', autoPay: true, delay: 400 }
const OWN = 'own'
let packId = Object.keys(packs)[0]

function startScreen() {
  const pack = packs[packId]
  const names = Object.keys(pack.decks)
  const formats = JSON.parse(engine.formats())
  const pick = (name, options, selected, props = {}) =>
    h('select', { name, ...props }, options.map(([value, label]) => h('option', { value, selected: value === selected }, label)))
  const deckPicker = (label, name, index) => {
    const list = h('textarea', { name: `${name}-list`, rows: 12, spellcheck: false, 'aria-label': `${label}: card list` })
    const select = pick(name, [...names.map(d => [d, d]), [OWN, 'My own list']], names[index % names.length])
    const update = () => {
      list.readOnly = select.value !== OWN
      if (select.value !== OWN) list.value = pack.decks[select.value]
    }
    select.addEventListener('change', update)
    update()
    return h('fieldset', {}, h('legend', {}, label), select, list)
  }
  const opponents = h('select', { name: 'opponents' })
  const format = pick('format', formats.map(f => [f.id, f.name]), 'sixty_card')
  const seats = () => {
    const most = Math.min(3, formats.find(f => f.id === format.value).max_players - 1)
    opponents.replaceChildren(...Array.from({ length: most }, (_, i) => h('option', { value: i + 1 }, `${i + 1}`)))
  }
  format.addEventListener('change', seats)
  seats()

  const start = h('button.main', { type: 'button', onclick: () => begin(new FormData(form)) }, 'Start game')
  // Previews in other apps often forbid sending forms, so the button does it all.
  const form = h('form.start', { onsubmit: e => e.preventDefault() },
    h('h1', {}, 'OpenMagic Stack test table'),
    h('p', {}, 'Play against bots. The rules come from the engine; this page only draws them.'),
    h('label.wide', {}, 'Cards ', pick('pack', Object.entries(packs).map(([id, p]) => [id, p.name]), packId, {
      onchange: e => { packId = e.target.value; startScreen() },
    })),
    h('div.decks', {}, deckPicker('Your deck', 'mine', 0), deckPicker("The bot's deck", 'theirs', 1)),
    h('div.fields', {},
      h('label', {}, 'Your name ', h('input', { name: 'name', value: 'Player', size: 10, maxLength: 30 })),
      h('label', {}, 'Your seat ', pick('who', [['me', 'I play'], ['bot', 'a bot plays, I watch']])),
      h('label', {}, 'Deck rules ', format),
      h('label', {}, 'Opponents ', opponents),
      h('label', {}, 'Bot ', pick('bot', JSON.parse(engine.bots()).map(b => [b, b]))),
      h('label', {}, 'Seed ', h('input', { name: 'seed', inputMode: 'numeric', placeholder: 'random', size: 12, title: 'The same seed and decks give the same shuffles' }))),
    h('p.problem', { role: 'alert' }),
    start,
    h('p.small', {}, pack.credit ?? 'Unofficial fan project, not affiliated with Wizards of the Coast.'))
  root.replaceChildren(form)

  async function begin(data) {
    form.querySelector('.problem').textContent = ''
    start.disabled = true
    start.textContent = 'Loading cards…'
    try {
      const seed = data.get('seed').trim() || String(crypto.getRandomValues(new Uint32Array(1))[0])
      if (!/^\d+$/.test(seed)) throw new Error('The seed must be a whole number.')
      engine.useCards(await pack.load())
      const format = data.get('format')
      const deck = (key, owner) => {
        const parsed = engine.parseDeck(data.get(`${key}-list`))
        const problems = JSON.parse(engine.checkDeck(format, parsed))
        if (problems.length) throw new Error(`${owner}: ${problems.map(p => p.message).join('; ')}`)
        return JSON.parse(parsed)
      }
      const mine = deck('mine', 'Your deck')
      const theirs = deck('theirs', "The bot's deck")
      const bot = data.get('bot')
      const count = Number(data.get('opponents'))
      const me = data.get('who') === 'bot' ? { name: 'Bot', bot } : { name: data.get('name').trim() || 'Player' }
      const others = Array.from({ length: count }, (_, i) => ({ name: count > 1 || me.bot ? `Bot ${i + 1}` : 'Bot', deck: theirs, bot }))
      const cards = JSON.parse(engine.cards())
      const looks = { cards, credit: pack.credit, ...await findLooks(pack, cards, [mine, theirs]) }
      play({ format, seed, seats: [{ ...me, deck: mine }, ...others] }, looks)
    } catch (e) {
      form.querySelector('.problem').textContent = e.message
      start.disabled = false
      start.textContent = 'Start game'
    }
  }
}

/** Pictures for the cards in these decks and for the tokens they can make. */
async function findLooks(pack, cards, decks) {
  if (!pack.pictures) return { pictures: new Map() }
  const { printings = {}, tokens = {} } = pack.pictures
  const names = new Set(decks.flatMap(d => [...d.main, ...d.sideboard ?? []].map(([name]) => name).concat(d.commanders ?? [])))
  const definitions = JSON.stringify(cards.filter(c => names.has(c.name)))
  const wanted = [
    ...[...names].map(name => ({ key: pictureKey({ name }), name, set: printings[name] })),
    ...cards.map(c => [c, tokens[c.id ?? c.name]])
      .filter(([c, printing]) => c.token && printing && definitions.includes(JSON.stringify(c.id ?? c.name)))
      .map(([c, [set, number]]) => ({ key: pictureKey(c), name: c.name, set, number })),
  ]
  try {
    return { pictures: await findPictures(wanted) }
  } catch (e) {
    console.warn('No card pictures:', e)
    return { pictures: new Map(), failed: true }
  }
}

function play(setup, looks) {
  let table
  const view = new View(root, {
    looks,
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
