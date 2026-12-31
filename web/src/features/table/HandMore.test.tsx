// Goal: a hand that runs past its line says at each edge how many cards stand beyond it, counts a card whose name cannot be read as one of them, follows the scrolling, brings them into view at a press and says nothing where every card shows.
import { act, fireEvent, render } from '@testing-library/react'
import { createRef } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { HandMore } from './HandMore'

/** A hand of `count` cards, 44 px apart and 68 px wide, in a line of `width` px scrolled by `at`. */
function hand(count: number, width: number, at = 0) {
  let scrolled = at
  const zone = createRef<HTMLDivElement>()
  const scrollBy = vi.fn()
  const box = (left: number, size: number): DOMRect => ({ left, right: left + size, width: size }) as DOMRect
  const cards = Array.from({ length: count }, (_, index) => index)
  const line = (node: HTMLUListElement | null): void => {
    if (node === null) return
    node.getBoundingClientRect = () => box(0, width)
    node.scrollBy = scrollBy
    ;[...node.children].forEach((card, index) => {
      card.getBoundingClientRect = () => box(index * 44 - scrolled, 68)
    })
  }
  render(
    <div ref={zone}>
      <ul data-slot="hand-fan" ref={line}>
        {cards.map((card) => (
          <li key={card} />
        ))}
      </ul>
      <HandMore zone={zone} count={count} />
    </div>,
  )
  const fan = document.querySelector('[data-slot="hand-fan"]') as HTMLElement
  const scrollTo = (next: number): void => {
    scrolled = next
    act(() => void fireEvent.scroll(fan))
  }
  return { scrollBy, scrollTo }
}
const said = (): string[] =>
  [...document.querySelectorAll('[data-slot="hand-more"]')].map(
    (sign) => `${sign.getAttribute('data-way')} ${sign.textContent}`,
  )

describe('the cards past the edge of the hand', () => {
  it.each<[string, number, number, number, string[]]>([
    ['all in view', 5, 260, 0, []],
    ['one past the right edge', 7, 260, 0, ['right +1']],
    ['three past the right edge', 9, 260, 0, ['right +3']],
    ['one past each edge', 8, 260, 50, ['left +1', 'right +1']],
    ['no card', 0, 260, 0, []],
  ])('%s', (_what, count, width, at, signs) => {
    hand(count, width, at)
    expect(said()).toEqual(signs)
  })

  it('follows the scrolling and scrolls at a press', () => {
    const { scrollBy, scrollTo } = hand(7, 260)
    fireEvent.click(document.querySelector('[data-way="right"]') as HTMLElement)
    expect(scrollBy).toHaveBeenCalledOnce()
    scrollTo(72)
    expect(said()).toEqual(['left +1'])
  })
})
