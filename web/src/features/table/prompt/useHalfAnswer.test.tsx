/** Goal: an answer counts as half given from the first press on the dock, the question, a card, a player or a window, or the first key, until its decision is gone; the chat, a field and a pass never hold the page. */
import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { pageHeld } from '@/lib/newPage'
import { useHalfAnswer } from './useHalfAnswer'

function Table({ whole }: { whole: boolean }) {
  useHalfAnswer(whole)
  return null
}

const places = (
  <>
    <div data-region="controls">
      <button>dock</button>
    </div>
    <div data-decision="Mulligan">question</div>
    <div data-object-id="7">card</div>
    <section data-seat="1">player</section>
    <div data-seat-tile="2">tile</div>
    <div role="dialog">window</div>
    <button>chat</button>
    <input aria-label="field" />
  </>
)

describe.each([
  ['dock', true],
  ['question', true],
  ['card', true],
  ['player', true],
  ['tile', true],
  ['window', true],
  ['chat', false],
])('a press on the %s', (name, holds) => {
  it.each([false, true])('with a decision that is only a pass: %s', (whole) => {
    const view = render(
      <>
        {places}
        <Table whole={whole} />
      </>,
    )
    expect(pageHeld()).toBe(false)
    fireEvent.pointerDown(screen.getByText(name))
    expect(pageHeld()).toBe(holds && !whole)
    view.rerender(places)
    expect(pageHeld()).toBe(false)
  })
})

it.each([
  ['1', 'body', true],
  ['Tab', 'body', false],
  ['a', 'field', false],
])('the key %s in the %s', (key, where, holds) => {
  render(
    <>
      {places}
      <Table whole={false} />
    </>,
  )
  fireEvent.keyDown(where === 'field' ? screen.getByLabelText('field') : document.body, { key })
  expect(pageHeld()).toBe(holds)
})
