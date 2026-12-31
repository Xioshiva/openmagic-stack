// Finds card pictures on Scryfall. Only addresses are kept, and nothing is
// stored in this project. Their rules: show whole cards, with artist and
// copyright line, and do not ask for the same thing again within a day.
// https://scryfall.com/docs/api

const API = 'https://api.scryfall.com/cards/collection'
const DAY = 24 * 60 * 60 * 1000
const KEY = 'pictures-1'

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

/**
 * wanted: a list of {key, name, set?, number?}. With `number`, the name is not used.
 * Returns a Map from key to {url, artist}. Cards that were not found are missing.
 */
export async function findPictures(wanted) {
  const cache = readCache()
  const id = w => [w.name, w.set, w.number].join('|')
  const missing = wanted.filter(w => !cache[id(w)])
  for (let i = 0; i < missing.length; i += 75) {
    if (i) await new Promise(done => setTimeout(done, 200))
    const part = missing.slice(i, i + 75)
    const identifiers = part.map(({ name, set, number }) =>
      number ? { set, collector_number: number } : set ? { name, set } : { name })
    const reply = await fetch(API, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify({ identifiers }),
    })
    if (!reply.ok) throw new Error(`Scryfall answered ${reply.status}`)
    const { data } = await reply.json()
    for (const w of part) {
      const same = c => (w.number
        ? c.set === w.set && c.collector_number === w.number
        : [c.name, ...(c.card_faces ?? []).map(f => f.name)].includes(w.name))
      const card = data.find(same)
      const face = card?.card_faces?.find(f => f.name === w.name && f.image_uris) ?? card?.card_faces?.[0]
      const url = (card?.image_uris ?? face?.image_uris)?.normal
      if (url) cache[id(w)] = { at: Date.now(), url, artist: card.artist }
    }
  }
  writeCache(cache)
  return new Map(wanted.filter(w => cache[id(w)]).map(w => [w.key, cache[id(w)]]))
}
