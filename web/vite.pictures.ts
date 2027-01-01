/** Drawn pictures of cards where no game server answers, so a page of the dev tables shows cards with art all the same. */
import type { ServerResponse } from 'node:http'
import type { HttpProxy } from 'vite'

/**
 * The picture of a card as a printed one is built: a black border, a light name line, art that is bright on one card
 * and dark on the next, a light text box and a stat box. The cloud holds no real pictures and the audit needs none.
 */
export function cardPicture(seed: string): string {
  let hash = 7
  for (const letter of seed) hash = (hash * 31 + letter.charCodeAt(0)) % 9973
  const hue = (hash * 47) % 360
  const light = [22, 48, 78, 92][hash % 4] ?? 48
  const frame = `hsl(${hue} 35% ${hash % 3 === 0 ? 24 : 62}%)`
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="488" height="680" viewBox="0 0 488 680">` +
    `<rect width="488" height="680" rx="24" fill="#111"/><rect x="18" y="18" width="452" height="620" rx="14" fill="${frame}"/>` +
    `<rect x="30" y="30" width="428" height="44" rx="10" fill="hsl(${hue} 30% 85%)"/><rect x="42" y="42" width="190" height="20" fill="#222"/>` +
    `<circle cx="430" cy="52" r="15" fill="hsl(${hue} 60% 45%)"/><circle cx="396" cy="52" r="15" fill="#bbb"/>` +
    `<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${hue} 60% ${light}%)"/>` +
    `<stop offset="1" stop-color="hsl(${(hue + 70) % 360} 55% ${Math.max(10, light - 25)}%)"/></linearGradient></defs>` +
    `<rect x="36" y="80" width="416" height="306" fill="url(#g)"/><circle cx="250" cy="235" r="95" fill="hsl(${(hue + 180) % 360} 50% ${100 - light}%)"/>` +
    `<rect x="30" y="392" width="428" height="40" rx="8" fill="hsl(${hue} 30% 85%)"/><rect x="42" y="403" width="230" height="17" fill="#333"/>` +
    `<rect x="36" y="438" width="416" height="188" fill="hsl(${hue} 25% 90%)"/>` +
    [455, 480, 505, 530]
      .map((y) => `<rect x="50" y="${y}" width="${330 + (y % 60)}" height="11" fill="#444"/>`)
      .join('') +
    `<rect x="372" y="606" width="86" height="42" rx="10" fill="hsl(${hue} 25% 82%)"/><rect x="392" y="618" width="46" height="18" fill="#222"/></svg>`
  )
}

/** Answers a picture with a drawn one when the server behind the proxy is not there; a server that answers is believed. */
export function drawnWithoutServer(proxy: Pick<HttpProxy.ProxyServer, 'on'>): void {
  proxy.on('error', (_error, request, response) => {
    if (!('writeHead' in response)) return
    const answer = response as ServerResponse
    if (answer.headersSent) return
    answer.writeHead(200, { 'content-type': 'image/svg+xml', 'cache-control': 'no-store' })
    // One picture a card, whatever the size asked for.
    answer.end(cardPicture((request.url ?? '').replace(/\/\d+\/\w+(?=\?|$)/, '')))
  })
}
