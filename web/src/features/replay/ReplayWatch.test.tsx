// Goal: a replay with a head is watched by its moments: each stands on the time line and as a button in words, a press plays it from its lead-in and stops on it, the highlights play nothing else and stop at the end, turns, speeds and moments have keys the help lists, the address follows the viewer and opens at the step, the seat, the highlights or the record it names, a link is copied beside each moment, a jump plays nothing of the steps it passes, notes say what is rebuilt or cut short, and a phone has all of it in the controls.
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import type { Viewport } from '@/features/table/layout'
import type { MomentKind } from '@/protocol/generated'
import { fakeFetch, jsonResponse } from '@/test-utils/fakeFetch'
import { renderInRouter } from '@/test-utils/router'
import { TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { ReplayPage } from './ReplayPage'
import { cutShort, loadFilm } from './dev/films'
import type { Film } from './dev/films'
import { HOLD_MS, stretchesOf } from './highlights'
import { REPLAY_KEYS } from './keys'
import type { ReplaySearch } from './place'

const GAME = '8f2c1a52-31de-4c77-9a35-0d1d3f6a7b10'
const PHONE: Viewport = { width: 390, height: 844 }
let short: Film
let long: Film

beforeAll(async () => {
  ;[short, long] = await Promise.all([loadFilm('short'), loadFilm('long')])
})

afterEach(() => {
  vi.useRealTimers()
  cleanup()
})

interface Opened {
  cues?: boolean
  film?: Film
  head?: boolean
  place?: ReplaySearch
  viewport?: Viewport
}

async function open({ cues, film = short, head = true, place, viewport = TEST_VIEWPORT }: Opened = {}) {
  const places: ReplaySearch[] = []
  const server = fakeFetch(({ url }) => {
    if (!url.endsWith('/head')) {
      const seat = new URL(url, 'http://test.invalid').searchParams.get('seat')
      return jsonResponse(200, { ...film.replay, viewer: Number(seat ?? film.replay.viewer) })
    }
    return head ? jsonResponse(200, film.head) : jsonResponse(404, { error: 'not_found' })
  })
  const onPlace = (next: ReplaySearch) => places.push(next)
  await renderInRouter(
    <ReplayPage
      game={GAME}
      fetch={server.fetch}
      options={{ viewport, cues }}
      place={place}
      onPlace={onPlace}
    />,
  )
  await screen.findByRole('toolbar', { name: 'Replay' })
  if (head) await waitFor(() => expect(chips().length).toBe(film.head.moments.length))
  return { places }
}

const step = () =>
  Number(document.querySelector('[data-slot="replay-step"]')?.textContent?.split(' / ')[0]) - 1
const slider = () => screen.getByRole('slider', { name: 'Step' })
const chips = () => [...document.querySelectorAll('[data-slot="replay-moments"] > li')]
const press = (key: string, more: object = {}) => fireEvent.keyDown(document.body, { key, ...more })
const pass = (ms: number) => act(() => vi.advanceTimersByTime(ms))
const button = (name: string) => screen.getByRole('button', { name })

describe('the moments', () => {
  it.each([
    ['a desk', TEST_VIEWPORT],
    ['a phone', PHONE],
  ])('stand on the line and in words on %s', async (_, viewport) => {
    await open({ film: long, viewport })
    expect(document.querySelectorAll('[data-slot="replay-mark"]')).toHaveLength(long.head.moments.length)
    const list = screen.getByRole('list', { name: 'Moments' })
    expect(within(list).getByRole('button', { name: /^Ada lives at 1/ })).toBeInTheDocument()
    expect(within(list).getByRole('button', { name: /^Dee wins/ })).toBeInTheDocument()
    expect(document.querySelector('[data-slot="replay-foot"]') === null).toBe(viewport === PHONE)
    expect(document.querySelectorAll('[data-slot="replay-life"] [data-seat]')).toHaveLength(4)
  })

  it('come whole into the row when the keyboard reaches one', async () => {
    await open()
    const shown: Element[] = []
    Element.prototype.scrollIntoView = function (this: Element) {
      shown.push(this)
    }
    for (const chip of chips())
      for (const one of within(chip as HTMLElement).getAllByRole('button')) {
        act(() => one.focus())
        expect(shown.at(-1)).toBe(chip)
      }
  })

  it('play from their lead-in and stop on what happened', async () => {
    await open()
    const [hit] = short.head.moments
    vi.useFakeTimers()
    fireEvent.click(within(chips()[0] as HTMLElement).getAllByRole('button')[0] as HTMLElement)
    expect(step()).toBe((hit?.from ?? 0) - 1)
    expect(button('Pause')).toBeInTheDocument()
    for (let n = 0; n < 10; n += 1) pass(HOLD_MS)
    expect(step()).toBe(hit?.to)
    expect(button('Play')).toBeInTheDocument()
    expect(chips()[0]).toHaveAttribute('data-now')
  })

  it('come with what people showed the table then', async () => {
    const [hit] = short.head.moments
    const shown = (short.head.reactions ?? []).filter((one) => one.step === hit?.to)
    expect(shown.length).toBeGreaterThan(0)
    await open({ place: { step: hit?.to } })
    const said = () => document.querySelector('[data-slot="talk-layer"] p')?.textContent
    await waitFor(() => expect(said()).toBe(''))
    press('ArrowRight')
    await waitFor(() => expect(said()).toContain(shown.at(-1)?.by.name))
  })

  it('play one after the other as the highlights, with nothing between, and end with the last', async () => {
    await open()
    const { moments, total } = short.head
    vi.useFakeTimers()
    fireEvent.click(button('Highlights'))
    const seen = new Set([step()])
    for (let n = 0; n < 40; n += 1) {
      pass(HOLD_MS)
      seen.add(step())
    }
    const want = stretchesOf(moments, total - 1).flatMap(({ from, to }) =>
      Array.from({ length: to - from + 1 }, (_, by) => from + by),
    )
    expect([...seen]).toEqual(want)
    expect(button('Highlights')).toBeInTheDocument()
    fireEvent.click(button('Highlights'))
    expect(step()).toBe(want[0])
    fireEvent.click(button('Step forward'))
    expect(button('Highlights')).toBeInTheDocument()
  })

  it('are left out where the server sends no head, and the line still shows turns and lives', async () => {
    // For who held no seat; a player keeps the row for the way to play on.
    await open({ film: { ...long, replay: { ...long.replay, seat: null } }, head: false })
    expect(screen.queryByRole('button', { name: 'Play on from here' })).toBeNull()
    await waitFor(() =>
      expect(document.querySelector<HTMLElement>('[data-slot="replay-foot"]')?.style.height).toBe('52px'),
    )
    expect(screen.queryByRole('button', { name: 'Highlights' })).toBeNull()
    expect(document.querySelectorAll('[data-slot="replay-life"] [data-seat]')).toHaveLength(4)
    expect(slider()).toHaveAttribute('aria-valuetext', expect.stringContaining('Life: Ada 40, Bo 40'))
  })
})

describe('the keys of a replay', () => {
  it('go by step, by turn, to the ends and to the moments', async () => {
    await open()
    const { turns, moments, total } = short.head
    const walk: [string, object, number][] = [
      ['ArrowRight', {}, 1],
      ['ArrowRight', {}, 2],
      ['ArrowLeft', {}, 1],
      ['ArrowRight', { shiftKey: true }, turns[1]?.step ?? -1],
      ['ArrowRight', { shiftKey: true }, turns[2]?.step ?? -1],
      ['ArrowLeft', { shiftKey: true }, turns[1]?.step ?? -1],
      ['End', {}, total - 1],
      ['Home', {}, 0],
      ['n', {}, (moments[0]?.from ?? 0) - 1],
      ['N', {}, (moments[1]?.from ?? 0) - 1],
    ]
    for (const [key, more, want] of walk) {
      press(key, more)
      expect([key, step()]).toEqual([key, want])
    }
    press('End')
    press('p')
    expect(step()).toBe((moments[0]?.from ?? 0) - 1)
  })

  it('play, change the speed and start the highlights', async () => {
    await open()
    press(' ')
    expect(button('Pause')).toBeInTheDocument()
    press(' ')
    expect(button('Play')).toBeInTheDocument()
    const speed = screen.getByLabelText('Speed')
    for (const [key, want] of [
      ['+', '2'],
      ['+', '4'],
      ['+', '4'],
      ['-', '2'],
      ['-', '1'],
      ['-', '0.5'],
    ] as const) {
      press(key)
      expect(speed).toHaveValue(want)
    }
    press('h')
    expect(button('Stop')).toBeInTheDocument()
    press('h')
    expect(button('Highlights')).toBeInTheDocument()
  })

  it('leave a select and a chord alone', async () => {
    await open()
    fireEvent.keyDown(screen.getByLabelText('Speed'), { key: 'End' })
    press('ArrowRight', { ctrlKey: true })
    press('n', { altKey: true })
    expect(step()).toBe(0)
  })

  it('are listed in the help', async () => {
    await open()
    fireEvent.click(button('Help'))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Keys of the replay' }))
    const dialog = await screen.findByRole('dialog', { name: 'Keys of the replay' })
    for (const { words } of REPLAY_KEYS) expect(within(dialog).getByText(words)).toBeInTheDocument()
  })
})

describe('the address of a replay', () => {
  it('opens at its step and its seat', async () => {
    await open({ place: { step: 31, seat: 1 } })
    expect(step()).toBe(30)
    await waitFor(() => expect(screen.getByLabelText('Seen from')).toHaveValue('1'))
  })

  it('starts the highlights, one moment or the record it asks for', async () => {
    const [hit, end] = short.head.moments
    const asked: [ReplaySearch, number, string][] = [
      [{ play: 'highlights' }, (hit?.from ?? 0) - 1, 'Stop'],
      [{ step: (end?.to ?? 0) + 1, play: 'moment' }, (end?.from ?? 0) - 1, 'Pause'],
      [{ moment: 'BigHit' as MomentKind, by: 'Bo' }, (end?.from ?? 0) - 1, 'Pause'],
      [{ step: 9, play: 'moment' }, 8, 'Play'],
    ]
    for (const [place, want, name] of asked) {
      await open({ place })
      await waitFor(() => expect(step()).toBe(want))
      expect(button(name)).toBeInTheDocument()
      cleanup()
    }
  })

  it('follows the viewer once they stand still, not while the steps run', async () => {
    const { places } = await open()
    fireEvent.change(slider(), { target: { value: '12' } })
    fireEvent.change(slider(), { target: { value: '14' } })
    await waitFor(() => expect(places.at(-1)).toEqual({ step: 15 }))
    expect(places).not.toContainEqual({ step: 13 })
    fireEvent.click(button('Highlights'))
    await waitFor(() => expect(places.at(-1)).toEqual({ play: 'highlights' }))
  })

  it('says on the page what to do where the browser will not copy', async () => {
    const writeText = vi.fn(() => Promise.reject(new Error('refused')))
    vi.stubGlobal('navigator', Object.assign(Object.create(navigator), { clipboard: { writeText } }))
    await open()
    fireEvent.click(screen.getAllByRole('button', { name: /^Copy link to this moment/ })[0] as HTMLElement)
    expect(await screen.findByText(/^The browser would not copy/)).not.toHaveClass('sr-only')
  })

  it('is copied beside a moment with the seat the table is seen from', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    vi.stubGlobal('navigator', Object.assign(Object.create(navigator), { clipboard: { writeText } }))
    await open()
    fireEvent.click(screen.getAllByRole('button', { name: /^Copy link to this moment/ })[0] as HTMLElement)
    await screen.findByText('Link copied.')
    const { to } = short.head.moments[0] ?? { to: 0 }
    expect(writeText).toHaveBeenCalledWith(
      `${location.origin}/replay/${GAME}?step=${to + 1}&seat=0&play=moment`,
    )
    vi.unstubAllGlobals()
  })

  it('goes along through signing in', async () => {
    const server = fakeFetch(() => jsonResponse(401, { error: 'unauthenticated', message: 'x' }))
    await renderInRouter(<ReplayPage game={GAME} fetch={server.fetch} place={{ step: 7, play: 'moment' }} />)
    const link = await screen.findByRole('link', { name: 'Sign in' })
    const next = new URL(link.getAttribute('href') ?? '', 'http://test.invalid').searchParams.get('next')
    expect(next).toBe(`/replay/${GAME}?step=7&play=moment`)
  })
})

describe('the notes', () => {
  it.each([
    ['rebuilt', () => ({ ...long, head: { ...long.head, source: 'Rebuilt' as const } }), ['Rebuilt']],
    ['cut short', () => cutShort(long), ['Rebuilt', 'Ends early']],
    ['recorded', () => long, []],
  ])('of a %s game', async (_, film, notes) => {
    await open({ film: film() })
    const shown = [...document.querySelectorAll('[data-slot="replay-note"] summary')]
    expect(shown.map((note) => note.textContent)).toEqual(notes)
  })

  it('are one sign on a phone, which says all of them', async () => {
    const film = cutShort(long)
    await open({ film, viewport: PHONE })
    const shown = [...document.querySelectorAll('[data-slot="replay-note"]')]
    expect(shown).toHaveLength(1)
    expect(shown[0]?.querySelector('summary')?.textContent).toBe('Rebuilt, Ends early')
    expect(shown[0]?.querySelector('p')?.textContent).toMatch(/^These steps were made after the game/)
    expect(shown[0]?.querySelector('p')?.textContent).toContain(film.head.cut_short)
  })
})

describe('the two ends of the film', () => {
  it.each([
    ['a desk', TEST_VIEWPORT, 'replay-transport'],
    ['a phone', PHONE, 'replay-controls'],
    ['a phone on its side', { width: 844, height: 390 }, 'replay-controls'],
  ])('are one press away on %s', async (_, viewport, place) => {
    await open({ film: long, viewport })
    const { total } = long.head
    const ends = () => [
      screen.getAllByRole('button', { name: 'First step' }),
      screen.getAllByRole('button', { name: 'Last step' }),
    ]
    expect(ends().map((found) => found.length)).toEqual([1, 1])
    for (const [one] of ends()) expect(one?.closest(`[data-slot="${place}"]`)).not.toBeNull()
    fireEvent.click(button('Last step'))
    await waitFor(() => expect(slider()).toHaveValue(String(total - 1)))
    expect(button('Last step')).toBeDisabled()
    fireEvent.click(button('First step'))
    await waitFor(() => expect(slider()).toHaveValue('0'))
    expect(button('First step')).toBeDisabled()
  })
})

describe('what the table plays of the film', () => {
  const told = () => document.querySelector('[data-slot="turn-announcement"]')?.textContent ?? ''

  it.each([
    ['the end', () => fireEvent.click(button('Last step'))],
    ['a step further on', () => fireEvent.change(slider(), { target: { value: '30' } })],
  ])('is nothing of the way there when the viewer jumps to %s', async (_, jump) => {
    await open({ film: long, cues: true })
    await waitFor(() => expect(button('Last step')).toBeEnabled())
    jump()
    await waitFor(() => expect(step()).toBeGreaterThan(20))
    expect(told()).toBe('')
  })

  it('is every step the viewer walks', async () => {
    await open({ film: long, cues: true })
    const heard = new Set<string>()
    for (let taken = 0; taken < 30; taken += 1) {
      fireEvent.click(button('Step forward'))
      heard.add(told())
    }
    expect([...heard].filter((line) => / turn/.test(line)).length).toBeGreaterThan(1)
  })
})
