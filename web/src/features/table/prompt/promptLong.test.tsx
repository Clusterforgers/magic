/** Goal: a sentence the clamp cuts is marked long, so a phone's bar draws it smaller on one line more, and stays so when it fits in the smaller words (it does not flicker); other words are measured anew, and a sentence that fits is never marked. */
import { act, render } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { PromptSentence } from './PromptLayout'

afterEach(() => vi.restoreAllMocks())

/** Heights of a clamped box: the lines its words need, and the lines it shows. */
const measured = { needs: 1, shows: 2 }

function sentence(text: string) {
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockImplementation(() => measured.needs * 20)
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(() => measured.shows * 20)
  const view = render(<PromptSentence text={text} />)
  const long = (): boolean =>
    view.container.querySelector('[data-slot="prompt-sentence"]')?.hasAttribute('data-long') ?? false
  const say = async (next: string): Promise<void> => {
    view.rerender(<PromptSentence text={next} />)
    await act(async () => Promise.resolve())
  }
  return { long, say }
}

describe('a long sentence', () => {
  it.each([
    [1, false],
    [2, false],
    [3, true],
    [5, true],
  ])('that needs %i lines of two is long: %s', (needs, expected) => {
    measured.needs = needs
    measured.shows = 2
    expect(sentence('Target creature gets -X/-X').long()).toBe(expected)
  })

  it('stays long once its smaller words fit, until other words come', async () => {
    measured.needs = 3
    measured.shows = 2
    const { long, say } = sentence('Long words')
    // The live region takes its words after the first draw.
    await say('Long words')
    expect(long()).toBe(true)
    measured.shows = 3
    await say('Long words')
    expect(long()).toBe(true)
    measured.needs = 1
    await say('Short')
    expect(long()).toBe(false)
  })
})
