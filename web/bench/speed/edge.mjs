/** Serves a built app as the live site does (`deploy/nginx.conf` behind the ingress): HTTP/2, the `.gz` twins, the same cache headers. */
import { execFileSync } from 'node:child_process'
import { createHash, X509Certificate } from 'node:crypto'
import { existsSync, mkdtempSync, readFileSync, statSync } from 'node:fs'
import http from 'node:http'
import http2 from 'node:http2'
import net from 'node:net'
import os from 'node:os'
import path from 'node:path'
import { gzipSync } from 'node:zlib'

const TYPES = {
  '.html': 'text/html',
  '.js': 'application/javascript',
  '.css': 'text/css',
  '.svg': 'image/svg+xml',
  '.woff2': 'font/woff2',
}

/** A certificate for 127.0.0.1 and the browser flag that trusts it: a page over a faulty one would keep nothing in its cache. */
export function certificate() {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'magic-speed-'))
  const [key, cert] = ['key.pem', 'cert.pem'].map((name) => path.join(dir, name))
  const made = ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-keyout', key, '-out', cert]
  made.push('-subj', '/CN=127.0.0.1', '-addext', 'subjectAltName=IP:127.0.0.1')
  execFileSync('openssl', made, { stdio: 'ignore' })
  const pem = readFileSync(cert)
  const spki = new X509Certificate(pem).publicKey.export({ type: 'spki', format: 'der' })
  const pin = createHash('sha256').update(spki).digest('base64')
  return { key: readFileSync(key), cert: pem, flag: `--ignore-certificate-errors-spki-list=${pin}` }
}

/** Serves `dir`; `/api` and `/ws` go to `game`, card pictures come from `pictures` (size to JPEG). */
export async function edge(dir, game, pictures, { key, cert }) {
  const target = new URL(game)
  const files = new Map()
  const read = (file) => {
    const known = files.get(file)
    if (known !== undefined) return known
    const found = {
      body: readFileSync(file),
      gz: existsSync(`${file}.gz`) ? readFileSync(`${file}.gz`) : null,
    }
    files.set(file, found)
    return found
  }
  const answer = (request, response) => {
    const url = new URL(request.url, 'https://edge')
    const picture = /^\/api\/images\/.*\/(small|normal|large)$/.exec(url.pathname)
    if (picture !== null) {
      response.writeHead(200, {
        'content-type': 'image/jpeg',
        'cache-control': 'public, max-age=31536000, immutable',
      })
      response.end(pictures[picture[1]])
      return
    }
    if (url.pathname.startsWith('/api')) {
      const headers = { host: target.host }
      for (const [name, value] of Object.entries(request.headers))
        if (!name.startsWith(':') && name !== 'host' && name !== 'connection') headers[name] = value
      const asked = http.request(
        { host: target.hostname, port: target.port, path: request.url, method: request.method, headers },
        (got) => {
          const kept = Object.entries(got.headers).filter(
            ([name]) => !['connection', 'keep-alive', 'transfer-encoding'].includes(name),
          )
          response.writeHead(got.statusCode, Object.fromEntries(kept))
          got.pipe(response)
        },
      )
      asked.on('error', () => {
        response.writeHead(502)
        response.end()
      })
      request.pipe(asked)
      return
    }
    const asset = url.pathname.startsWith('/assets/')
    let file = path.join(dir, path.normalize(url.pathname))
    if (!existsSync(file) || !statSync(file).isFile()) {
      if (asset) {
        response.writeHead(404)
        response.end()
        return
      }
      file = path.join(dir, 'index.html')
    }
    const { body, gz } = read(file)
    const etag = `"${createHash('sha1').update(body).digest('hex').slice(0, 16)}"`
    const headers = {
      'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream',
      'cache-control': asset ? 'public, max-age=31536000, immutable' : 'no-cache',
      etag,
    }
    if (request.headers['if-none-match'] === etag) {
      response.writeHead(304, headers)
      response.end()
      return
    }
    response.writeHead(200, gz === null ? headers : { ...headers, 'content-encoding': 'gzip' })
    response.end(gz ?? body)
  }
  const server = http2.createSecureServer({ key, cert, allowHTTP1: true }, answer)
  // The browser opens its socket over HTTP/1.1; the bytes pass through as they are.
  server.on('upgrade', (request, socket, head) => {
    const far = net.connect(Number(target.port), target.hostname, () => {
      const headers = Object.entries(request.headers).map(([name, value]) => {
        if (name === 'host') return `host: ${target.host}`
        return name === 'origin' ? `origin: ${game}` : `${name}: ${value}`
      })
      far.write(`GET ${request.url} HTTP/1.1\r\n${headers.join('\r\n')}\r\n\r\n`)
      far.write(head)
      far.pipe(socket).pipe(far)
    })
    for (const one of [far, socket]) one.on('error', () => [far, socket].forEach((each) => each.destroy()))
  })
  server.on('sessionError', () => undefined)
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  return { url: `https://127.0.0.1:${server.address().port}`, stop: () => server.close() }
}

/** Pictures the size and weight of Scryfall's, drawn once in the browser: the cloud holds no real ones. */
export async function drawPictures(browser) {
  const page = await browser.newPage()
  const draw = (width, height) => {
    const canvas = Object.assign(document.createElement('canvas'), { width, height })
    const on = canvas.getContext('2d')
    let seed = 7
    const next = () => (seed = (seed * 16807) % 2147483647) / 2147483647
    for (let at = 0; at < 900; at += 1) {
      on.fillStyle = `hsl(${next() * 360} 50% ${next() * 70}% / 0.5)`
      const size = (next() * width) / 5
      on.beginPath()
      on.ellipse(next() * width, next() * height, size, size * next(), next() * 3, 0, 7)
      on.fill()
    }
    return canvas.toDataURL('image/jpeg', 0.85).split(',')[1]
  }
  const sizes = { small: [146, 204], normal: [488, 680], large: [672, 936] }
  const drawn = {}
  for (const [name, [width, height]] of Object.entries(sizes))
    drawn[name] = Buffer.from(await page.evaluate(`(${draw})(${width}, ${height})`), 'base64')
  await page.close()
  return drawn
}

/** The bytes of `text` as gzip sends them. */
export const packed = (text) => gzipSync(text, { level: 6 }).length
