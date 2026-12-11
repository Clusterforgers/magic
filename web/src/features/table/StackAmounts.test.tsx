// Goal: a stack item that counts something shows the live value on its row ("Now: the number of creatures you control is 3"), says in its tip that it may change before it resolves, at two and four seats; an item that counts nothing has no such line.
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderTable } from '@/test-utils/tableHarness'
import { withCrowd } from './dev/crowdScene'
import { buildFixture } from './dev/fixture'
import { StackPanel } from './StackPanel'

describe.each([2, 4])('the counted amounts of the stack at %i seats', (seats) => {
  it('preview the value now on the row of the item that counts, and on no other', () => {
    const fixture = withCrowd(buildFixture({ seats }))
    const counting = fixture.view.objects.find((object) => (object.amounts?.length ?? 0) > 0)
    expect(counting).toBeDefined()
    const creatures = counting?.amounts?.[0]?.value ?? -1
    renderTable({ fixture, ui: <StackPanel /> })
    const lines = within(screen.getByRole('region', { name: 'Stack' })).getAllByText(/^Now: /)
    expect(lines.map((line) => line.textContent)).toEqual([
      `Now: the number of creatures you control is ${creatures}`,
    ])
    expect(lines[0]).toHaveAttribute('title', 'The value right now; it can change before it resolves')
  })
})
