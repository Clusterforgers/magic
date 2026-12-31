/** What the table shows against what the server said: every figure and every card, once. */

/** Runs in the page: the figures and the cards as they are drawn. */
export function shown() {
  const drawn = (one) => one.checkVisibility({ visibilityProperty: true }) && one.getClientRects().length > 0
  const figure = (text, pattern) => {
    const found = pattern.exec(text)
    return found === null ? undefined : Number(found[1].replaceAll(',', '').replace('−', '-'))
  }
  const seats = {}
  const add = (seat, key, value) => {
    if (value === undefined || Number.isNaN(value)) return
    seats[seat] ??= {}
    ;(seats[seat][key] ??= []).push(value)
  }
  const ZONES = { hand: 'Hand', library: 'Library', graveyard: 'Graveyard', exile: 'Exile' }
  for (const pod of document.querySelectorAll('section[data-seat]')) {
    if (!drawn(pod)) continue
    const seat = pod.dataset.seat
    const life = pod.querySelector('[data-slot="life"]')
    if (life !== null && drawn(life))
      add(seat, 'life', figure(life.textContent, /(-?−?[\d,]+)\s*(?:shared)?\s*$/))
    for (const one of pod.querySelectorAll('[aria-label]'))
      for (const [zone, name] of Object.entries(ZONES))
        add(seat, zone, figure(one.getAttribute('aria-label'), new RegExp(`^${name} (\\d+) cards?\\b`)))
  }
  // The chip of folded lands stands in the pod or on the board.
  for (const chip of document.querySelectorAll('[data-slot="land-summary"]')) {
    const seat =
      chip.closest('section[data-seat]')?.dataset.seat ??
      chip.closest('[data-battlefield-seat]')?.dataset.battlefieldSeat
    const name = /^(?:Show|Hide) (.*)'s lands/.exec(chip.getAttribute('aria-label') ?? '')?.[1]
    if (drawn(chip))
      add(seat ?? `of ${name}`, 'lands', figure(chip.getAttribute('aria-label'), /: (\d+) lands?/))
  }
  for (const tile of document.querySelectorAll('[data-seat-tile]')) {
    const label =
      tile.getAttribute('aria-label') ?? tile.querySelector('[aria-label]')?.getAttribute('aria-label') ?? ''
    const seat = tile.dataset.seatTile
    add(seat, 'life', figure(label, /Life (-?[\d,]+)/))
    add(seat, 'hand', figure(label, /(\d+) cards? in hand/))
    add(seat, 'library', figure(label, /(\d+) in library/))
    add(seat, 'graveyard', figure(label, /(\d+) in graveyard/))
  }
  // A seat that is out may be one thin strip: its name and how it fell.
  for (const strip of document.querySelectorAll('[data-slot="left-strip"]'))
    seats[strip.dataset.seatArea] ??= {}
  const boards = {}
  for (const board of document.querySelectorAll('[data-battlefield-seat]')) {
    if (!drawn(board)) continue
    boards[board.dataset.battlefieldSeat] = [...board.querySelectorAll('button[data-object-id]')].flatMap(
      (one) => (one.dataset.pile ?? one.dataset.objectId).split(' ').map(Number),
    )
  }
  const hand = [...document.querySelectorAll('[data-region="hand"] button[data-object-id]')].map((one) =>
    Number(one.dataset.objectId),
  )
  const banner = document.querySelector('[data-slot="banner"]')
  return {
    seats,
    boards,
    hand,
    turn: Number(banner?.dataset.turn ?? 0),
    banner: banner?.textContent ?? '',
    decision: document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') ?? null,
    windows: [
      ...document.querySelectorAll(
        '[data-slot="decision-window"],[data-slot="choice-overlay"],[data-slot="decision-sheet"],[data-slot="ability-chooser"]',
      ),
    ]
      .filter(drawn)
      .map((one) => one.dataset.slot),
    over: document.querySelector('#over-title') !== null,
    table: document.querySelector('[data-slot="table-grid"]') !== null,
  }
}

/** One line for everything the page says otherwise than `table`, the seat's own fold of the server's messages. */
export function differs(page, table, asked, viewer = 0) {
  const found = []
  if (!page.table || page.over || table.players === undefined) return found
  const objects = [...table.objects.values()]
  // An attachment is drawn with the card that wears it, on whosever board that is.
  const anywhere = Object.values(page.boards).flat()
  for (const player of table.players) {
    const said = page.seats[player.seat]
    if (said === undefined) {
      found.push(`seat ${player.seat} has no pod and no tile`)
      continue
    }
    if (player.lost !== null) continue
    const want = {
      life: player.life,
      hand: player.hand.count,
      library: player.library.count,
      graveyard: player.graveyard.count,
    }
    for (const [key, value] of Object.entries(want))
      for (const one of said[key] ?? [])
        if (one !== value) found.push(`seat ${player.seat}: ${key} shows ${one}, is ${value}`)
    const board = page.boards[player.seat]
    if (board === undefined) continue
    const folded = [...(said.lands ?? []), ...(page.seats[`of ${table.names[player.seat]}`]?.lands ?? [])]
    const mine = objects.filter((one) => one.zone === 'Battlefield' && one.controller === player.seat)
    for (const one of mine) {
      const where = one.attached_to == null ? board : anywhere
      const times = where.filter((id) => id === one.id).length
      const land = one.types.includes('Land') && !one.types.includes('Creature')
      if (times > 1) found.push(`seat ${player.seat}: ${one.name} ${one.id} is drawn ${times} times`)
      if (times === 0 && !(land && folded.length > 0))
        found.push(
          `seat ${player.seat}: ${one.name} ${one.id} is on no board${one.attached_to == null ? '' : ' (attached)'}`,
        )
    }
    for (const id of new Set(board)) {
      const one = table.objects.get(id)
      if (one === undefined || one.zone !== 'Battlefield')
        found.push(
          `seat ${player.seat}: the board draws ${one?.name ?? 'a card'} ${id} that is ${one === undefined ? 'gone' : JSON.stringify(one.zone)}`,
        )
    }
    const lands = mine.filter((one) => one.types.includes('Land')).length
    for (const one of folded)
      if (one !== lands) found.push(`seat ${player.seat}: the lands chip says ${one}, are ${lands}`)
  }
  const own = objects.filter((one) => one.zone.Hand === viewer).map((one) => one.id)
  if (table.stage !== 'Mulligan') {
    for (const id of own) {
      const times = page.hand.filter((one) => one === id).length
      if (times !== 1) found.push(`the hand draws ${table.objects.get(id).name} ${id} ${times} times`)
    }
  }
  if (page.turn !== 0 && page.turn !== table.turn.number)
    found.push(`the badge says turn ${page.turn}, is ${table.turn.number}`)
  if (asked === null && page.windows.length > 0)
    found.push(`a window stays with no question: ${page.windows.join(', ')}`)
  if (asked !== null && page.decision !== String(asked.id))
    found.push(`question ${asked.id} (${asked.kind}) is asked, the page shows ${page.decision}`)
  if (asked === null && page.decision !== null)
    found.push(`the page shows question ${page.decision}, none is asked`)
  return found
}
