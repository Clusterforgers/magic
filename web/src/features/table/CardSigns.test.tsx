// Goal: the help menu explains every sign a card can wear: each has a sign to show and words of its own, and the key opens from the menu.
import { render, screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { KEYS, SIGNS } from './cardSignList'
import { HelpMenu } from './HelpMenu'
import { statusGlyph } from './narrowMarks'

describe('the key to the signs on the cards', () => {
  it.each(SIGNS.map((sign) => [sign.means, sign] as const))('shows a sign for "%s"', (_means, sign) => {
    expect(sign.icon ?? sign.text).toBeDefined()
  })

  it.each([
    'Tapped',
    'Sick',
    'Attacking',
    'Blocking',
    'Blocked',
    'Copy',
    'Face down',
    'Back face',
    'Phased out',
  ])('explains the sign of a card that is %s', (label) => {
    expect(
      SIGNS.some((sign) => sign.icon === statusGlyph({ kind: 'identity', label, tone: 'plain' }).icon),
    ).toBe(true)
  })

  it('opens from the help menu', async () => {
    const user = userEvent.setup()
    render(<HelpMenu />)
    await user.click(screen.getByRole('button', { name: 'Help' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Signs and keys' }))
    expect(await screen.findByRole('dialog', { name: 'Signs and keys' })).toBeInTheDocument()
    expect(screen.getAllByRole('listitem')).toHaveLength(SIGNS.length)
    // The keys of the table stand under the signs, first how a card is read.
    expect(screen.getAllByRole('term').map((term) => term.textContent)).toEqual(KEYS.map((key) => key.press))
    expect(KEYS.map((key) => key.press)).toEqual(expect.arrayContaining(['Hold a card', 'Right-click', 'R']))
  })
})
