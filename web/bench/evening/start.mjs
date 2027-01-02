/** Sits down at a table of bots: what an evening and a game by hand share. */
import { Seat, order } from '../lib/table.mjs'

/** Starts `table` on the servers with everybody ready and returns the address of its first seat; `name` stands in an error. */
export async function start(servers, name, table) {
  const body = JSON.stringify(order(table))
  const headers = { 'content-type': 'application/json' }
  const response = await fetch(`${servers.orders}/table`, { method: 'POST', headers, body })
  if (!response.ok) throw new Error(`no table for ${name}: ${await response.text()}`)
  const { game: id, tokens } = await response.json()
  const seat = new Seat(`${servers.server.replace('http', 'ws')}/ws/${id}/${tokens[0]}`, table.seats[0].name)
  seat.reply = () => undefined
  await seat.join(id, servers.protocol)
  seat.say({ type: 'Ready' })
  // The bots sit down and ready themselves: the game starts, and the page joins it at its opening hand. A staged position
  // may ask the others first: any question of a seat shows that it began.
  const began = new Promise((resolve, reject) => {
    seat.heard = ({ type, message }) => {
      if (type === 'Decision' || type === 'Deciding') resolve()
      if (type === 'Error') reject(new Error(`${name} was refused: ${message}`))
    }
    setTimeout(() => reject(new Error(`${name} never began`)), 20_000)
  })
  await began
  seat.close()
  return `${servers.web}/game/${id}#seat=0&token=${tokens[0]}`
}
