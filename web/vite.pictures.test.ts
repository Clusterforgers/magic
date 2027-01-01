// Goal: a picture asked for where no game server answers comes drawn, the same for a card at every size and another for another card; an answer already begun and a socket are left alone.
import { describe, expect, it } from 'vitest'
import { drawnWithoutServer } from './vite.pictures'

type Failed = (error: Error, request: { url?: string }, response: object) => void

/** What the page gets for `url` when the proxy finds no server. */
function asked(url: string, headersSent = false): { status?: number; body?: string } {
  const got: { status?: number; body?: string } = {}
  let failed: Failed | undefined
  drawnWithoutServer({ on: (_: string, act: Failed) => (failed = act) } as never)
  const response = {
    headersSent,
    writeHead: (status: number) => (got.status = status),
    end: (body: string) => (got.body = body),
  }
  failed?.(new Error('refused'), { url }, response)
  return got
}

describe('pictures without a server', () => {
  it('draws one picture a card, whatever its size', () => {
    const small = asked('/api/images/oracle/one/0/small')
    expect(small.status).toBe(200)
    expect(small.body).toMatch(/^<svg /)
    expect(asked('/api/images/oracle/one/0/large').body).toBe(small.body)
    expect(asked('/api/images/oracle/two/0/small').body).not.toBe(small.body)
  })

  it('leaves an answer alone that has begun', () => {
    expect(asked('/api/images/oracle/one/0/small', true)).toEqual({})
  })
})
