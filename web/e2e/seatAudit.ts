// The measurements of a player's pod (`docs/ui-seat.md`): what `seat-cases.spec.ts` holds every case to at every size.
// It runs in the page, so it reads nothing from outside its own body.

/** What is wrong with the pods and tiles on the page, each in a line that names the seat; empty when nothing is. */
export function seatFaults(): string[] {
  const found: string[] = []
  const drawn = (element: Element): boolean => {
    const box = element.getBoundingClientRect()
    if (box.width < 2 || box.height < 2) return false
    const style = getComputedStyle(element)
    return style.visibility !== 'hidden' && style.display !== 'none' && element.closest('.sr-only') === null
  }
  const label = (element: Element): string =>
    `${element.getAttribute('data-slot') ?? element.getAttribute('data-zone') ?? element.tagName.toLowerCase()} "${(element.textContent ?? '').trim().slice(0, 40)}"`
  // The fixed effects of a hit or a forecast play over the pod; they are not part of its layout.
  const flying = '[data-slot="life-delta"], [data-slot="legal-badge"], [data-fx], [data-slot="zone-thumbs"]'
  for (const pod of document.querySelectorAll<HTMLElement>('section[data-seat], [data-seat-tile]')) {
    if (!drawn(pod)) continue
    const box = pod.getBoundingClientRect()
    const seat = `seat ${pod.dataset['seat'] ?? pod.dataset['seatTile'] ?? '?'}`
    const parts = [...pod.querySelectorAll<HTMLElement>('*')].filter(
      (part) => drawn(part) && part.closest(flying) === null,
    )
    const own = (part: Element): boolean =>
      [...part.childNodes].some(
        (node) => node.nodeType === Node.TEXT_NODE && (node.textContent ?? '').trim() !== '',
      )
    for (const part of parts) {
      const at = part.getBoundingClientRect()
      const says = own(part) || part instanceof HTMLButtonElement
      if (
        says &&
        (at.left < box.left - 1 ||
          at.right > box.right + 1 ||
          at.top < box.top - 1 ||
          at.bottom > box.bottom + 1)
      )
        found.push(`${seat}: ${label(part)} leaves the pod`)
      if (!own(part)) continue
      const style = getComputedStyle(part)
      // Text that a box above it cuts off without a sign: every box up to the pod that hides what overflows it.
      const signed = style.textOverflow === 'ellipsis' || style.webkitLineClamp !== 'none'
      if (!signed && style.overflowX !== 'visible' && part.scrollWidth > part.clientWidth + 1)
        found.push(`${seat}: ${label(part)} is cut across`)
      for (
        let above = part.parentElement;
        above !== null && pod.contains(above);
        above = above.parentElement
      ) {
        const around = getComputedStyle(above)
        if (around.overflowX === 'visible' && around.overflowY === 'visible') continue
        const edge = above.getBoundingClientRect()
        if (
          at.right > edge.right + 1.5 ||
          at.left < edge.left - 1.5 ||
          at.bottom > edge.bottom + 3 ||
          at.top < edge.top - 3
        ) {
          found.push(`${seat}: ${label(part)} is cut by ${label(above)}`)
          break
        }
      }
      if (parseFloat(style.fontSize) < 12) found.push(`${seat}: ${label(part)} is under 12 px`)
    }
    // Three letters and the sign tell a player from the others; one letter under a badge does not.
    const called = pod.querySelector<HTMLElement>('[data-slot="name-plate"] > :last-child')
    if (called && drawn(called) && called.scrollWidth > called.clientWidth + 1 && called.clientWidth < 28)
      found.push(`${seat}: the name "${called.textContent ?? ''}" has ${called.clientWidth} px`)
    // Things that say something and lie beside each other never overlap.
    const atoms = parts.filter(
      (part) =>
        part.matches(
          'button, [role="img"], h3, [data-slot="life"], [data-slot="name-plate"], [data-slot="tile-more"]',
        ) &&
        !(
          part.parentElement?.closest(
            'button, [role="img"], [data-slot="life"], [data-slot="name-plate"]',
          ) instanceof Element &&
          pod.contains(
            part.parentElement.closest('button, [role="img"], [data-slot="life"], [data-slot="name-plate"]'),
          ) &&
          !part.parentElement.closest('button')?.isSameNode(pod)
        ),
    )
    // The buttons of the count and of the mana are see-through press areas around what they draw; every other chip's
    // area is no box at all.
    const seen = (atom: HTMLElement): { left: number; right: number; top: number; bottom: number } => {
      if (atom.matches('[data-slot="pod-row-more"]'))
        return (atom.firstElementChild ?? atom).getBoundingClientRect()
      const signs = atom.matches('button[data-slot="mana-sources"]')
        ? [...atom.children].filter(drawn).map((sign) => sign.getBoundingClientRect())
        : []
      if (signs.length === 0) return atom.getBoundingClientRect()
      return {
        left: Math.min(...signs.map((sign) => sign.left)),
        right: Math.max(...signs.map((sign) => sign.right)),
        top: Math.min(...signs.map((sign) => sign.top)),
        bottom: Math.max(...signs.map((sign) => sign.bottom)),
      }
    }
    atoms.forEach((one, index) => {
      const a = seen(one)
      for (const other of atoms.slice(index + 1)) {
        if (one.contains(other) || other.contains(one)) continue
        const b = seen(other)
        const across = Math.min(a.right, b.right) - Math.max(a.left, b.left)
        const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)
        if (across > 1.5 && down > 1.5) found.push(`${seat}: ${label(one)} lies on ${label(other)}`)
      }
    })
    const coarse = matchMedia('(pointer: coarse)').matches
    if (coarse)
      for (const card of pod.querySelectorAll('[data-pile-card]'))
        if (card.getBoundingClientRect().height < 43.5)
          found.push(`${seat}: ${label(card)} is no finger high`)
    // A full pod is as high as its column, and its list leaves no line empty while it counts cards it does not show.
    if (pod.dataset['tier'] === 'full') {
      const column = pod.closest<HTMLElement>('[data-slot="pod-column"]')?.getBoundingClientRect()
      if (column !== undefined && column.height - box.height > 6)
        found.push(`${seat}: ${Math.round(column.height - box.height)} px of the column are unused`)
      const list = pod.querySelector('[data-slot="pile-list"]')
      const last = list?.lastElementChild
      if (list && last && pod.querySelector('[data-slot="pile-more"]') !== null) {
        const spare = list.getBoundingClientRect().bottom - last.getBoundingClientRect().bottom
        const line = coarse ? 44 : 20
        // The caption over the first card in exile takes 18 px more.
        if (spare > (line + 18) * 1.4) found.push(`${seat}: ${Math.round(spare)} px of the list are empty`)
      }
    }
  }
  if (document.documentElement.scrollHeight > innerHeight + 1) found.push('the page scrolls')
  return [...new Set(found)]
}
