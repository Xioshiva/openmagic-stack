// Finds card pictures on Scryfall. Only addresses are kept, and nothing is
// stored in this project. Their rules: show whole cards, with artist and
// copyright line, and do not ask for the same thing again within a day.
// https://scryfall.com/docs/api

const API = 'https://api.scryfall.com/cards'
const DAY = 24 * 60 * 60 * 1000
const KEY = 'pictures-2'
const wait = ms => new Promise(done => setTimeout(done, ms))

function readCache() {
  try {
    const all = JSON.parse(localStorage.getItem(KEY)) ?? {}
    return Object.fromEntries(Object.entries(all).filter(([, v]) => Date.now() - v.at < DAY))
  } catch {
    return {}
  }
}

function writeCache(cache) {
  try {
    localStorage.setItem(KEY, JSON.stringify(cache))
  } catch {
    // Some previews have no storage. Then it asks again next time.
  }
}

/** The picture of one side of a card, by default the front. */
function pictureOf(card, name) {
  const face = card.card_faces?.find(f => f.name === name && f.image_uris) ?? card.card_faces?.[0]
  const url = (card.image_uris ?? face?.image_uris)?.normal
  return url && { at: Date.now(), url, artist: card.artist }
}

/**
 * wanted: a list of {key, name, set?}. `set` picks a printing.
 * Returns a Map from key to {url, artist}. Cards that were not found are missing.
 */
export async function findPictures(wanted) {
  const cache = readCache()
  const id = w => [w.name, w.set].join('|')
  const missing = wanted.filter(w => !cache[id(w)])
  for (let i = 0; i < missing.length; i += 75) {
    if (i) await wait(500)
    const part = missing.slice(i, i + 75)
    const reply = await fetch(`${API}/collection`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify({ identifiers: part.map(({ name, set }) => (set ? { name, set } : { name })) }),
    })
    if (!reply.ok) throw new Error(`Scryfall answered ${reply.status}`)
    const { data } = await reply.json()
    for (const w of part) {
      const card = data.find(c => [c.name, ...(c.card_faces ?? []).map(f => f.name)].includes(w.name))
      const picture = card && pictureOf(card, w.name)
      if (picture) cache[id(w)] = picture
    }
  }
  writeCache(cache)
  return new Map(wanted.filter(w => cache[id(w)]).map(w => [w.key, cache[id(w)]]))
}

/**
 * Adds pictures of tokens to `pictures` while the game is already running.
 * Tokens share names, so this searches by size, colours and keywords.
 * tokens: a list of {key, card}, where `card` is the engine's definition.
 */
export async function findTokens(tokens, pictures) {
  const cache = readCache()
  for (const { key, card } of tokens) {
    if (!cache[key]) {
      const { name, power, toughness, colors = [], keywords = [], abilities = [] } = card
      const query = ['include:extras', 'layout:token', `!"${name}"`, `c=${colors.join('') || 'c'}`,
        power === undefined ? '' : `pow=${power} tou=${toughness}`].join(' ')
      const reply = await fetch(`${API}/search?q=${encodeURIComponent(query)}`, { headers: { Accept: 'application/json' } })
      const { data = [] } = reply.ok ? await reply.json() : {}
      const difference = c => Math.abs(c.keywords.length - keywords.length) + (abilities.length ? 0 : (c.oracle_text ?? '').includes('.') ? 1 : 0)
      const [best] = data.sort((a, b) => difference(a) - difference(b))
      const picture = best && pictureOf(best, name)
      if (picture) cache[key] = picture
      writeCache(cache)
      await wait(500)
    }
    if (cache[key]) pictures.set(key, cache[key])
  }
}
