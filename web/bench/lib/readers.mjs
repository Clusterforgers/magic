/** Who reads what, and how an answer is held against a run. */
import { random, share } from './stats.mjs'

/** Pixels a press may miss a target by: a reader names a place by eye. */
export const GRACE = 12

function shuffled(items, next) {
  const mixed = [...items]
  for (let index = mixed.length - 1; index > 0; index -= 1) {
    const other = Math.floor(next() * (index + 1))
    ;[mixed[index], mixed[other]] = [mixed[other], mixed[index]]
  }
  return mixed
}

/**
 * Packets of pictures, one packet for one reader: each flow and side is in `readers` packets, no packet holds a flow
 * twice, and the order inside a packet is random. Names tell nothing.
 */
export function packets(flows, sides, { readers, packet, seed }) {
  const next = random(seed)
  const made = []
  for (let round = 0; round < readers * sides.length; round += 1) {
    // One round shows every flow once, on alternating sides, so a reader sees both versions and never one flow twice.
    const order = shuffled(flows, next)
    const count = Math.ceil(order.length / packet)
    for (let index = 0; index < count; index += 1) {
      const chosen = order.filter((_, place) => place % count === index)
      made.push(chosen.map((flow) => ({ flow, side: sides[(flows.indexOf(flow) + round) % sides.length] })))
    }
  }
  return shuffled(made, next).map((items, index) => ({
    name: `reader-${String(index + 1).padStart(3, '0')}`,
    items: items.map((item, place) => ({
      ...item,
      picture: `picture-${String(place + 1).padStart(2, '0')}.png`,
    })),
  }))
}

/** Whether `answer` lands on one of `boxes` (left, top, width, height). */
export const lands = ({ x, y }, boxes) =>
  boxes.some(
    ([left, top, width, height]) =>
      x >= left - GRACE && x <= left + width + GRACE && y >= top - GRACE && y <= top + height + GRACE,
  )

/** The places that start a way of the flow on `side`: the first target of a play that reached the goal, and the flow's `also`. */
export const starts = (flow, side, size) =>
  flow.plays[size][side]
    .filter((play) => play.ok)
    .flatMap((play) => [play.steps[0].box, ...(play.start?.also ?? [])])

const pattern = (text) => {
  const [, body, flags] = /^\/(.*)\/(\w*)$/.exec(text)
  return new RegExp(body, flags)
}

/** Every reading scored, and for each flow and side the share that pressed right and the share that understood. */
export function scoreAll(run, key, answers) {
  const size = run.sizes[0].name
  const readings = []
  for (const packet of key)
    for (const { flow: id, side, picture } of packet.items) {
      const answer = answers[packet.name]?.[picture]
      const flow = run.flows.find((one) => one.id === id)
      const boxes = starts(flow, side, size)
      if (answer === undefined || boxes.length === 0) continue
      readings.push({
        reader: packet.name,
        flow: id,
        side,
        ...answer,
        click: lands({ x: Number(answer.x), y: Number(answer.y) }, boxes),
        understood: pattern(flow.asks).test(answer.asks),
      })
    }
  const flows = {}
  for (const { id } of run.flows)
    for (const side of ['a', 'b']) {
      const read = readings.filter((one) => one.flow === id && one.side === side)
      if (read.length === 0) continue
      ;(flows[id] ??= {})[side] = {
        click: share(read.filter((one) => one.click).length, read.length),
        asks: share(read.filter((one) => one.understood).length, read.length),
      }
    }
  return { flows, readings }
}
