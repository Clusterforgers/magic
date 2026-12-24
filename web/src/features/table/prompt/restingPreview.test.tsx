// Goal: the last card of a choice rests large in the preview in every home but a phone's bar, where it would lie over the cards still to choose from; it follows the choice, goes with it and comes back on `restore`.
import { act, render } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ObjectId } from '@/protocol/generated'
import { createPreviewStore, PreviewContext } from '../preview'
import { useRestingPreview } from './restingPreview'
import type { RestingPreview } from './restingPreview'
import { useDecisionHome } from './useDecisionHome'

vi.mock('./useDecisionHome', () => ({ useDecisionHome: vi.fn() }))

let resting: RestingPreview
function Probe({ chosen }: { chosen: ObjectId[] }) {
  resting = useRestingPreview(chosen)
  return [1, 2].map((id) => <i key={id} data-object-id={id} />)
}

function mount(home: 'bar' | 'dock' | 'panel' | null, chosen: ObjectId[]) {
  vi.mocked(useDecisionHome).mockReturnValue({ home, element: null, card: null } as ReturnType<
    typeof useDecisionHome
  >)
  const store = createPreviewStore()
  const ui = (cards: ObjectId[]) => (
    <PreviewContext value={store}>
      <Probe chosen={cards} />
    </PreviewContext>
  )
  const view = render(ui(chosen))
  return {
    shown: () => store.get()?.id ?? null,
    choose: (cards: ObjectId[]) => view.rerender(ui(cards)),
    store,
  }
}

beforeEach(() => vi.clearAllMocks())

describe('useRestingPreview', () => {
  it.each([
    [null, 2],
    ['panel', 2],
    ['dock', 2],
    ['bar', null],
  ] as const)('in the home %s the card at rest is %s', (home, id) => {
    const { shown, choose, store } = mount(home, [1, 2])
    expect(shown()).toBe(id)
    act(() => store.dismiss())
    act(() => resting.restore())
    expect(shown()).toBe(id)
    choose([])
    expect(shown()).toBeNull()
  })
})
