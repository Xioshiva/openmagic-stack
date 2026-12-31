# Card packs

A pack is a set of cards that the page can play with. It is a block you can take
out: delete its file and its line in `packs/index.js`.

```js
export default {
  name: 'My cards',
  load: () => '[{"name": "Heath", ...}]',  // JSON as in docs/CARD_FORMAT.md, or undefined for the starter set
  decks: { 'Name of the deck': '24 Heath\n36 Badger' },
  pictures: {                              // leave it out to draw text cards
    printings: { Badger: 'abc' },          // which set to take the picture from
    tokens: { Goblin: ['abc', '12'] },     // set and collector number, by `id` or name
  },
  credit: 'Who the cards belong to',
}
```

A pack that replaces the starter set needs its own basic lands and tokens.

Do not put card art, logos or official card text into this repository. Pictures
are looked up by name while playing, see `pictures.js`.
