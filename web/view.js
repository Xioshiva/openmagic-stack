// Draws a table (game.js) into the page. Replace this file to change the look.
import { choiceOf, kindOf } from './game.js'

/** h('div.card', {title: 'x'}, child, 'text'). Text is never read as HTML. */
export function h(tag, props = {}, ...children) {
  const [name, ...classes] = tag.split('.')
  const el = document.createElement(name)
  el.className = classes.join(' ')
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v)
    else if (k in el) el[k] = v
    else el.setAttribute(k, v)
  }
  el.append(...children.flat().filter(c => c !== null && c !== undefined && c !== false))
  return el
}

const colorNames = { W: 'white', U: 'blue', B: 'black', R: 'red', G: 'green' }
const landColors = { Plains: 'W', Island: 'U', Swamp: 'B', Mountain: 'R', Forest: 'G' }
const title = s => s.replace(/_/g, ' ').replace(/^./, c => c.toUpperCase())

/** Text with symbols such as {2}{G} drawn as small circles. */
function symbols(text) {
  return (text ?? '').split(/(\{[^}]+\})/).filter(Boolean).map(part => {
    if (!/^\{.+\}$/.test(part)) return part
    const s = part.slice(1, -1)
    return h('span.symbol', { 'data-color': s.length === 1 ? s : s[0], title: colorNames[s] ?? s }, s)
  })
}

function colorClass(card) {
  const colors = card.now.types.includes('land')
    ? card.now.subtypes.map(s => landColors[s]).filter(Boolean)
    : card.now.colors
  return colors.length === 1 ? colorNames[colors[0]] : colors.length ? 'gold' : 'grey'
}

function typeLine(card) {
  const { supertypes, types, subtypes } = card.now
  const left = [...supertypes, ...types].map(title).join(' ')
  return (card.token ? 'Token ' : '') + left + (subtypes.length ? ` – ${subtypes.join(' ')}` : '')
}

function stats(card) {
  const { power, toughness, types } = card.now
  if (types.includes('creature')) return `${power}/${toughness}`
  if (types.includes('planeswalker')) return card.counters.loyalty ? `♦ ${card.counters.loyalty}` : ''
  return ''
}

const keyword = k => typeof k === 'string'
  ? k.replace(/_/g, ' ')
  : Object.entries(k).map(([n, v]) => (typeof v === 'string' ? `${n} ${v}` : n)).join('')

function isLandOnly(card) {
  return card.now.types.includes('land') && !card.now.types.includes('creature')
}

/** Id of the card an option is about, if any. */
function objectOf(option) {
  const [kind, v] = choiceOf(option)
  switch (kind) {
    case 'play_land': case 'cast': case 'object': return v
    case 'activate': case 'tap_for_mana': return v.object
    case 'attack': return v.attacker
    case 'block': return v.blocker
    case 'target': return v.object
  }
}
const playerOf = option => (choiceOf(option)[0] === 'target' ? option.choice.target.player : undefined)

/** Cards have one picture per name. Tokens can share names, so they go by `id` if they have one. */
export const pictureKey = card => (card.token ? `token ${card.id ?? card.name}` : card.name)

export class View {
  /**
   * looks: {cards, pictures, credit}. `cards` are the engine's definitions,
   * `pictures` a Map from pictureKey to {url, artist}. Without a picture, a
   * card is drawn as text.
   */
  constructor(root, { onLeave, onSave, looks }) {
    this.root = root
    this.looks = looks
    this.onLeave = onLeave
    this.onSave = onSave
    this.previewId = null
    this.logFollows = true
    this.logTop = 0
    this.menu = null
    this.graveyardOpen = null
    this.redrawArrows = () => this.drawArrows()
    this.onResize = () => { if (this.table) this.fit(); this.drawArrows() }
    addEventListener('resize', this.onResize)
    addEventListener('scroll', this.redrawArrows)
    this.onKey = e => {
      if (e.key === 'Escape') return this.closeMenu()
      if (e.key !== ' ' || e.target.closest?.('button, input, select, textarea')) return
      e.preventDefault()
      this.root.querySelector('.prompt .main')?.click()
    }
    addEventListener('keydown', this.onKey)
    this.onOutside = e => { if (!e.target.closest('.menu, .can-act')) this.closeMenu() }
    addEventListener('pointerdown', this.onOutside)
  }

  destroy() {
    removeEventListener('resize', this.onResize)
    removeEventListener('scroll', this.redrawArrows)
    removeEventListener('keydown', this.onKey)
    removeEventListener('pointerdown', this.onOutside)
  }

  // ---- What the player can click ----

  sortOptions() {
    const { table } = this
    this.byObject = new Map()
    this.byPlayer = new Map()
    this.plain = []
    if (!table.myTurnToChoose) return
    const add = (map, key, option) => map.set(key, [...(map.get(key) ?? []), option])
    const [kind] = kindOf(this.state.decision)
    for (const option of this.state.decision.options) {
      // Tapping for mana early is only useful when paying by hand.
      if (kind === 'priority' && table.settings.autoPay && option.choice.tap_for_mana) continue
      if (objectOf(option) !== undefined) add(this.byObject, objectOf(option), option)
      else if (playerOf(option) !== undefined) add(this.byPlayer, playerOf(option), option)
      else this.plain.push(option)
    }
  }

  pick(options, element) {
    if (options.length === 1) return this.table.choose(options[0])
    this.closeMenu()
    const box = element.getBoundingClientRect()
    this.menu = h('div.menu', { role: 'menu' }, options.map(o =>
      h('button', { role: 'menuitem', onclick: () => { this.closeMenu(); this.table.choose(o) } }, symbols(this.label(o)))))
    document.body.append(this.menu)
    const { offsetWidth: w, offsetHeight: height } = this.menu
    this.menu.style.left = `${Math.max(8, Math.min(box.left, innerWidth - w - 8))}px`
    this.menu.style.top = `${Math.max(8, box.top > height + 8 ? box.top - height - 4 : Math.min(box.bottom + 4, innerHeight - height - 8))}px`
    this.menu.querySelector('button').focus()
  }

  closeMenu() {
    this.menu?.remove()
    this.menu = null
  }

  /** The engine's text for an option, or a better one where the view knows more. */
  label(option) {
    const [choice, value] = choiceOf(option)
    const { view } = this.state
    const [kind, info] = kindOf(this.state.decision)
    if (choice === 'mode') return view.announcing?.body.modes[value]?.text || option.text
    if (choice === 'pass') {
      const top = view.stack.at(-1)
      if (top) return `Let ${top.name} resolve`
      if (view.active !== view.viewer) return 'Continue'
      return { precombat_main: 'Go to combat', postcombat_main: 'End turn' }[view.step] ?? 'Continue'
    }
    if (choice === 'done') {
      const mine = view.combat.reduce((n, a) => n + a.blockers.length, 0)
      if (kind === 'declare_attackers') return view.combat.length ? `Attack with ${view.combat.length}` : 'No attack'
      if (kind === 'choose_copy') return 'Copy nothing'
      if (kind === 'search') return 'Take nothing'
      if (kind === 'declare_blockers') return mine ? 'Confirm blocks' : 'No blocks'
    }
    if (kind === 'pay_to_save' && choice === 'yes') return `Pay ${info.cost}`
    if (kind === 'command_zone') return choice === 'yes' ? 'To the command zone' : 'No'
    if (kind === 'may_cast' && choice === 'yes') return info.free ? 'Cast it for free' : 'Cast it'
    return this.table.withNames(option.text)
  }

  question() {
    const { view, decision, names } = this.state
    const [kind, info] = kindOf(decision)
    const name = id => this.nameOf(id)
    const spell = view.announcing?.name
    const forSpell = spell ? ` for ${spell}` : ''
    switch (kind) {
      case 'mulligan': return info.taken ? `Keep this hand? Mulligans so far: ${info.taken}.` : 'Keep this hand?'
      case 'priority': {
        const top = view.stack.at(-1)
        if (top && top.controller !== view.viewer) return `${names[top.controller]} is using ${top.name}. Respond?`
        const hint = this.byObject.size ? 'Click a highlighted card to use it.' : 'You have nothing to use now.'
        return `${view.active === view.viewer ? 'Your move.' : `${names[view.active]}'s turn.`} ${hint}`
      }
      case 'choose_mode': return `Choose a mode${forSpell}.`
      case 'pay_kicker': return `Pay the kicker${forSpell}?`
      case 'choose_x': return `Choose X${forSpell}.`
      case 'choose_target': return `Choose a target${forSpell || ` for ${name(info.source)}`}.`
      case 'divide': return `How much goes to ${this.targetName(info.target)}? ${info.remaining} left.`
      case 'choose_copy': return `What should ${name(info.object)} copy?`
      case 'pay_mana': return `Pay ${info.cost}${forSpell}.`
      case 'declare_attackers': return 'Click your creatures to attack.'
      case 'declare_blockers': return 'Click your creatures to block.'
      case 'assign_damage': return `How much damage does ${name(info.attacker)} deal to ${this.targetName(info.to)}? ${info.remaining} left.`
      case 'order_triggers': return 'Which ability goes on the stack next? The last one resolves first.'
      case 'discard': return 'Choose a card to discard.'
      case 'sacrifice': return 'Choose a permanent to sacrifice.'
      case 'search': return 'Choose a card from your library.'
      case 'to_bottom': return 'Choose cards to put on the bottom of the library.'
      case 'to_graveyard': return 'Choose cards to put into the graveyard.'
      case 'order_top': return 'Put cards back on top. The last one you pick ends up on top.'
      case 'keep_legend': return 'Choose which legendary permanent to keep.'
      case 'attach_to': return `What does ${name(info.aura)} attach to?`
      case 'may': return `Use the optional effect of ${name(info.source)}? ${this.find(info.source)?.text ?? ''}`
      case 'pay_to_save': return `Pay ${info.cost} so that ${name(info.item)} is not countered?`
      case 'command_zone': return `Put ${name(info.object)} into the command zone instead of ${{ hand: 'your hand', library: 'your library', graveyard: 'your graveyard' }[info.to] ?? info.to}?`
      case 'may_cast': return `Cast ${name(info.object)} now${info.free ? ' without paying for it' : ''}?`
      case 'new_target': return `Choose a new target for ${name(info.item)} instead of ${this.targetName(info.old)}.`
      case 'attack_what': return `What does ${name(info.attacker)} attack?`
      case 'choose_mana': return 'Choose which mana to add.'
      case 'order_replacements': return 'Which effect changes the damage first?'
      default: return title(kind)
    }
  }

  showText(label, text) {
    const box = h('section.drawer', { 'aria-label': label },
      h('button', { onclick: () => box.remove() }, 'Close'),
      h('h2', {}, label),
      h('textarea', { readOnly: true, rows: 16, value: text, onfocus: e => e.target.select() }))
    this.root.append(box)
    box.querySelector('textarea').focus()
  }

  // ---- Looking things up ----

  everyCard() {
    const { view } = this.state
    return [...view.battlefield, ...view.hand, ...view.looking_at, ...view.exile, ...view.players.flatMap(p => [...p.graveyard, ...p.command])]
  }
  find(id) {
    return this.everyCard().find(c => c.id === id)
  }
  nameOf(id) {
    return this.find(id)?.now.name ?? this.state.view.stack.find(s => s.id === id)?.name ?? 'this card'
  }
  targetName(t) {
    return t.player !== undefined ? this.state.names[t.player] : this.nameOf(t.object)
  }

  definition(cardId) {
    return this.looks.cards[cardId]
  }

  picture(card) {
    const own = this.definition(card.card)
    // A copy of another card has that card's name and picture.
    return this.looks.pictures.get(own?.name === card.now.name ? pictureKey(own) : card.now.name)
  }

  /** A whole card as a picture. If it does not load, the card is drawn as text. */
  image(picture) {
    return h('img', {
      src: picture.url, alt: '', draggable: false,
      onerror: () => {
        const before = this.looks.pictures.size
        for (const [key, p] of this.looks.pictures) if (p.url === picture.url) this.looks.pictures.delete(key)
        this.looks.failed = true
        if (this.looks.pictures.size === before) return
        clearTimeout(this.redraw)
        this.redraw = setTimeout(() => this.root.contains(this.preview) && this.draw(this.table), 50)
      },
    })
  }

  // ---- Drawing ----

  draw(table) {
    this.table = table
    this.state = table.state
    this.closeMenu()
    this.sortOptions()
    const { view } = this.state
    const me = view.viewer
    const others = view.players.map(p => p.id).filter(id => id !== me)
    // The log follows the game until the player scrolls it up.
    const logTop = this.log?.scrollTop ?? 0
    if (this.log && Math.abs(logTop - this.logTop) > 2) {
      this.logFollows = this.log.scrollHeight - logTop - this.log.clientHeight < 40
    }
    const handLeft = this.root.querySelector('.hand')?.scrollLeft ?? 0
    const focus = document.activeElement?.dataset?.id

    this.drawn = new Set()
    const board = h('div.board', {},
      h('div.others', {}, others.map(id => h('div.side', {}, this.player(id), this.field(id)))),
      this.steps(),
      this.field(me),
      this.player(me),
    )
    const hand = h('div.hand', { 'aria-label': 'Your hand' }, view.hand.map(c => this.card(c)))
    // After board, hand and stack, so that it knows which cards are already on the page.
    const stack = this.stack()
    const prompt = this.prompt()
    this.preview = h('section.preview', { 'aria-label': 'Card details' })
    this.log = h('ol.log', { 'aria-label': 'Game log' }, table.log.slice(-300).map(line =>
      line.startsWith('---') ? h('li.turn', {}, line.replaceAll('---', '').trim()) : h('li', {}, line)))
    this.arrows = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
    this.arrows.classList.add('arrows')
    this.root.replaceChildren(h('div.table', {},
      h('div.play', {}, board, prompt, hand),
      h('aside', {}, this.preview, stack, h('h2', {}, 'Log'), this.log, this.tools()),
      this.graveyard(),
      this.arrows))

    hand.scrollLeft = handLeft
    for (const f of this.root.querySelectorAll('.field')) f.addEventListener('scroll', this.redrawArrows)
    if (focus) this.root.querySelector(`[data-id="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true })
    this.showPreview(this.previewId)
    this.log.scrollTop = this.logFollows ? this.log.scrollHeight : logTop
    this.logTop = this.log.scrollTop
    this.fit()
    this.drawArrows()
  }

  /** Makes the cards of a crowded side smaller, so that all of them fit. */
  fit() {
    if (matchMedia('(max-width: 820px)').matches) return
    for (const field of this.root.querySelectorAll('.field')) {
      for (const size of [1, 0.85, 0.7, 0.58, 0.48]) {
        field.style.setProperty('--size', size)
        if (field.scrollHeight <= field.clientHeight + 2) break
      }
    }
  }

  player(seat) {
    const { view, names } = this.state
    const p = view.players[seat]
    const options = this.byPlayer.get(seat)
    const mana = ['W', 'U', 'B', 'R', 'G', 'C'].flatMap((s, i) => Array(p.mana[i]).fill(`{${s}}`)).join('')
    const name = options
      ? h('button.name.can-act', { onclick: () => this.pick(options, name), 'data-id': `p${seat}` }, names[seat])
      : h('span.name', { 'data-id': `p${seat}` }, names[seat])
    const hits = view.players.flatMap(q => q.commanders.map(c => c.damage[seat] ?? 0))
    const commanderDamage = Math.max(0, ...hits)
    return h(`header.player${view.active === seat ? '.active' : ''}${p.lost ? '.lost' : ''}`, {},
      name,
      h('span.life', { title: 'Life' }, `${p.life}`, h('small', {}, ' life')),
      p.lost ? h('span', {}, 'Out') : null,
      p.poison ? h('span', {}, `${p.poison} poison`) : null,
      commanderDamage ? h('span', { title: '21 from one commander loses the game' }, `${commanderDamage} from a commander`) : null,
      h('span', {}, `Hand ${p.hand_size}`),
      h('span', {}, `Library ${p.library_size}`),
      h('button.quiet', { onclick: () => { this.graveyardOpen = seat; this.draw(this.table) }, disabled: !p.graveyard.length && !view.exile.length },
        `Graveyard ${p.graveyard.length}`),
      mana ? h('span', {}, 'Mana ', symbols(mana)) : null)
  }

  field(seat) {
    const { view } = this.state
    const here = view.battlefield.filter(c => c.now.controller === seat && !this.hostOnTable(c))
    const rest = here.filter(c => !isLandOnly(c))
    // Equal lands lie on a pile, tapped ones on another.
    const piles = new Map()
    for (const c of here.filter(isLandOnly)) {
      const key = view.battlefield.some(a => a.attached_to === c.id) ? c.id : `${c.now.name} ${c.tapped}`
      piles.set(key, [...(piles.get(key) ?? []), c])
    }
    const commanders = view.players[seat].command
    return h('div.field', {},
      h('div.lands', {},
        commanders.length ? h('div.command', {}, h('small', {}, 'Command zone'), commanders.map(c => this.card(c))) : null,
        [...piles.values()].map(p => h('div.pile', {}, p.map(c => this.withAttachments(c))))),
      h('div.row', {}, rest.map(c => this.withAttachments(c))))
  }

  hostOnTable(card) {
    return card.attached_to !== null && this.state.view.battlefield.some(c => c.id === card.attached_to)
  }

  withAttachments(card) {
    const attached = this.state.view.battlefield.filter(c => c.attached_to === card.id)
    if (!attached.length) return this.card(card)
    return h('div.group', {}, this.card(card), h('div.attached', {}, attached.map(c => this.card(c, true))))
  }

  card(card, small = false) {
    this.drawn.add(card.id)
    const { view } = this.state
    const options = this.byObject.get(card.id)
    const attack = view.combat.find(a => a.attacker === card.id)
    const blocks = view.combat.some(a => a.blockers.includes(card.id))
    const picture = small ? null : this.picture(card)
    const chip = small || (!picture && card.zone === 'battlefield' && isLandOnly(card))
    const classes = ['card', picture ? 'pic' : colorClass(card), chip && 'chip', isLandOnly(card) && 'land', card.tapped && 'tapped', attack && 'attacking', blocks && 'blocking', options && 'can-act']
    const badges = [
      ...Object.entries(card.counters).filter(([k]) => k !== 'loyalty').map(([k, n]) => (n > 1 ? `${k} ×${n}` : k)),
      card.damage ? `${card.damage} damage` : null,
      attack ? 'attacks' : null,
      blocks ? 'blocks' : null,
      card.tapped ? 'tapped' : null,
    ].filter(Boolean)
    const el = h(`button.${classes.filter(Boolean).join('.')}`, {
      'data-id': card.id,
      'aria-label': [card.now.name, typeLine(card), stats(card), ...badges].filter(Boolean).join(', '),
      onclick: () => { this.showPreview(card.id); if (options) this.pick(options, el) },
      onmouseenter: () => this.showPreview(card.id),
      onfocus: () => this.showPreview(card.id),
    },
    picture ? [
      this.image(picture),
      h('span.badges', {}, badges.filter(b => b !== 'tapped').map(b => h('i', {}, b))),
      card.zone === 'battlefield' && stats(card) ? h(`b.stats${this.changed(card) ? '.changed' : ''}`, {}, stats(card)) : null,
    ] : [
    h('span.title', {}, h('span', {}, card.now.name), chip ? null : h('span.cost', {}, symbols(card.mana_cost))),
    chip ? null : h('span.type', {}, typeLine(card)),
    chip ? null : h('span.text', {}, symbols(card.text)),
    chip ? null : h('span.foot', {}, h('span.badges', {}, badges.map(b => h('i', {}, b))), h('b', {}, stats(card))),
    ])
    return el
  }

  /** Whether power or toughness differ from the printed card. */
  changed(card) {
    const own = this.definition(card.card)
    return card.now.types.includes('creature') && (own?.power !== card.now.power || own?.toughness !== card.now.toughness)
  }

  showPreview(id) {
    this.previewId = id
    const card = id === null ? null : this.find(id)
    if (!card) {
      const item = this.state.view.stack.find(i => i.id === id)
      const picture = item && this.stackPicture(item)
      this.preview.replaceChildren(picture
        ? h('div.big.pic', {}, this.image(picture))
        : h('p.hint', {}, 'Point at a card to read it here.'))
      return
    }
    const attached = this.state.view.battlefield.filter(c => c.attached_to === card.id).map(c => c.now.name)
    const facts = [
      card.commander ? 'Commander' : null,
      card.now.keywords.length ? `Has ${card.now.keywords.map(keyword).join(', ')}` : null,
      ...Object.entries(card.counters).map(([k, n]) => `${n} ${k} counter${n === 1 ? '' : 's'}`),
      card.damage ? `${card.damage} damage this turn` : null,
      card.tapped ? 'Tapped' : null,
      card.zone === 'battlefield' && card.sick && card.now.types.includes('creature') && !card.now.keywords.includes('haste') ? "Can't attack or use {T} yet" : null,
      attached.length ? `With ${attached.join(', ')}` : null,
      this.hostOnTable(card) ? `On ${this.nameOf(card.attached_to)}` : null,
    ].filter(Boolean)
    const list = facts.length ? h('ul', {}, facts.map(f => h('li', {}, symbols(f)))) : null
    const picture = this.picture(card)
    if (picture) {
      this.preview.replaceChildren(h('div.big.pic', {}, this.image(picture)),
        this.changed(card) ? h('p', {}, `Now ${stats(card)}`) : '', list ?? '')
      return
    }
    this.preview.replaceChildren(h(`div.big.${colorClass(card)}`, {},
      h('div.title', {}, h('strong', {}, card.now.name), h('span.cost', {}, symbols(card.mana_cost))),
      h('div.type', {}, typeLine(card)),
      h('p', {}, symbols(card.text)),
      list,
      h('b.stats', {}, stats(card))))
  }

  /** The picture of a spell, or of the permanent an ability comes from. */
  stackPicture(item) {
    const source = this.find(item.source)
    if (source) return this.picture(source)
    const own = this.definition(item.card)
    return this.looks.pictures.get(own ? pictureKey(own) : item.name)
  }

  steps() {
    const { view, names } = this.state
    const shown = {
      upkeep: ['untap', 'upkeep'], draw: ['draw'], 'main 1': ['precombat_main'],
      combat: ['begin_combat', 'declare_attackers', 'declare_blockers', 'first_strike_damage', 'combat_damage', 'end_combat'],
      'main 2': ['postcombat_main'], end: ['end', 'cleanup'],
    }
    return h('div.steps', {},
      h('strong', {}, `Turn ${view.turn}: ${names[view.active]}`),
      h('span', {}, Object.entries(shown).map(([label, steps]) =>
        h(`i${steps.includes(view.step) ? '.now' : ''}`, {}, label === 'combat' && steps.includes(view.step) ? title(view.step) : title(label)))))
  }

  stack() {
    const { view, names } = this.state
    const items = [...view.stack]
    if (view.announcing) items.push({ ...view.announcing, id: 'announcing', draft: true })
    return h('section.stack', { 'aria-label': 'Stack' }, h('h2', {}, 'Stack'),
      items.length ? h('ol', {}, items.reverse().map(s => {
        const options = this.byObject.get(s.id)
        if (options) this.drawn.add(s.id)
        const targets = s.targets.length ? ` → ${s.targets.map(t => this.targetName(t)).join(', ')}` : ''
        const what = `${s.name}${s.kind && s.kind !== 'spell' || s.triggered ? ' (ability)' : ''}${targets}`
        const el = h(options ? 'button.item.can-act' : 'div.item', {
          'data-id': s.id, onmouseenter: () => this.showPreview(s.draft ? s.source : s.id), ...(options && { onclick: () => this.pick(options, el) }),
        }, this.stackPicture(s) ? this.image(this.stackPicture(s)) : null, h('span', {}, what), h('small', {}, s.draft ? 'being announced' : names[s.controller]))
        return h('li', {}, el)
      })) : h('p.hint', {}, 'Empty'))
  }

  prompt() {
    const { table } = this
    const { view, names } = this.state
    const text = message => h('p', { role: 'status' }, symbols(message))
    if (view.result) {
      const won = view.result.won
      const message = won === undefined ? 'The game is a draw.' : won === view.viewer && !table.bots[0] ? 'You win!' : `${names[won]} wins.`
      return h('div.prompt.over', {}, text(message), h('div.buttons', {}, h('button.main', { onclick: this.onLeave }, 'New game')))
    }
    if (!table.myTurnToChoose) {
      return h('div.prompt', {}, text(view.waiting_for === null ? '…' : `${names[view.waiting_for]} is playing…`))
    }

    const [kind] = kindOf(this.state.decision)
    // Cards that are not on the page, for example in a library or graveyard.
    const elsewhere = [...this.byObject].filter(([id]) => !this.drawn.has(id))
    const tray = elsewhere.length ? h('div.tray', {}, elsewhere.map(([id, options]) => {
      const card = this.find(id)
      if (card) return this.card(card)
      return options.map(o => h('button', { onclick: () => table.choose(o) }, this.label(o)))
    })) : null
    const main = this.plain.find(o => ['pass', 'done', 'auto_pay', 'keep', 'yes'].includes(o.choice))
    const buttons = this.plain.map(o =>
      h(`button${o === main ? '.main' : ''}`, { onclick: () => table.choose(o) }, symbols(this.label(o))))
    if (kind === 'priority' && !(view.active === view.viewer && view.step === 'postcombat_main' && !view.stack.length)) {
      buttons.push(h('button.quiet', { onclick: () => table.skipRestOfTurn(), title: 'Only stops when you can answer something, or have to block' }, 'Skip to next turn'))
    }
    if (this.state.can_take_back) buttons.push(h('button.quiet', { onclick: () => table.takeBack() }, 'Take back'))
    return h('div.prompt.asking', {},
      h('div.line', {}, text(table.error ? `${table.error}. ${this.question()}` : this.question()), h('div.buttons', {}, buttons)), tray)
  }

  graveyard() {
    const seat = this.graveyardOpen
    if (seat === null) return null
    const { view, names } = this.state
    const close = () => { this.graveyardOpen = null; this.draw(this.table) }
    const list = (label, cards) => [h('h2', {}, label), cards.length ? h('div.row', {}, cards.map(c => this.card(c))) : h('p.hint', {}, 'Empty')]
    return h('section.drawer', { 'aria-label': 'Graveyard and exile' },
      h('button', { onclick: close }, 'Close'),
      list(`Graveyard of ${names[seat]}`, view.players[seat].graveyard),
      list('Exile', view.exile.filter(c => c.owner === seat)))
  }

  tools() {
    const { settings } = this.table
    const { view } = this.state
    const option = (value, label, current) => h('option', { value, selected: value === String(current) }, label)
    const changed = () => { this.table.run() }
    return h('div.tools', {},
      h('label', {}, 'Ask me ', h('select', { onchange: e => { settings.stops = e.target.value; changed() } },
        option('useful', 'at useful moments', settings.stops),
        option('possible', 'whenever I can act', settings.stops),
        option('always', 'at every step', settings.stops))),
      h('label', {}, 'Speed ', h('select', { onchange: e => { settings.delay = Number(e.target.value) } },
        option('900', 'slow', settings.delay), option('400', 'normal', settings.delay), option('0', 'instant', settings.delay))),
      h('label', {}, h('input', { type: 'checkbox', checked: settings.autoPay, onchange: e => { settings.autoPay = e.target.checked; changed() } }), ' Pay mana for me'),
      this.looks.failed ? h('p.problem', {}, 'The card pictures did not load here. Open this file in your normal browser, with internet.') : null,
      this.looks.credit ? h('p.small', {}, this.looks.credit) : null,
      h('div.buttons', {},
        h('button.quiet', { onclick: this.onSave, title: 'A file that replays this game, for bug reports' }, 'Save record'),
        view.result || this.table.bots[0] || view.players[view.viewer].lost ? h('button.quiet', { onclick: this.onLeave }, 'Leave') : h('button.quiet', { onclick: () => this.table.concede() }, 'Concede')))
  }

  /** Lines from blockers to attackers and from spells to targets. */
  drawArrows() {
    if (!this.arrows?.isConnected) return
    this.arrows.replaceChildren()
    const { view } = this.state
    const spot = id => {
      const el = this.root.querySelector(`.play [data-id="${id}"], .stack [data-id="${id}"]`)
      if (!el) return null
      const r = el.getBoundingClientRect()
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 }
    }
    const line = (from, to, kind) => {
      const a = spot(from)
      const b = spot(to)
      if (!a || !b) return
      const el = document.createElementNS('http://www.w3.org/2000/svg', 'path')
      el.setAttribute('d', `M${a.x},${a.y} Q${(a.x + b.x) / 2 + (b.y - a.y) / 8},${(a.y + b.y) / 2 - (b.x - a.x) / 8} ${b.x},${b.y}`)
      el.classList.add(kind)
      const dot = document.createElementNS('http://www.w3.org/2000/svg', 'circle')
      for (const [k, v] of Object.entries({ cx: b.x, cy: b.y, r: 5 })) dot.setAttribute(k, v)
      dot.classList.add(kind)
      this.arrows.append(el, dot)
    }
    const key = t => (t.player !== undefined ? `p${t.player}` : t.object)
    for (const a of view.combat) for (const b of a.blockers) line(b, a.attacker, 'block')
    for (const s of view.stack) for (const t of s.targets) line(s.id, key(t), 'aim')
    for (const t of view.announcing?.targets ?? []) line('announcing', key(t), 'aim')
  }
}
