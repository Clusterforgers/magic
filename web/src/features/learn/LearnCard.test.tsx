// Goal: the Play page invites a newcomer to the lessons, counts those done, and stops once the course is done or a quick game was made here.
import { screen } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { saveChoice } from '@/features/quickplay/quickPlay'
import { renderInRouter } from '@/test-utils/router'
import { COURSE } from './course'
import { LearnCard } from './LearnCard'
import { doneStore } from './tutorials'

afterEach(() => {
  window.localStorage.clear()
  doneStore.setState({ done: [] })
})

describe('LearnCard', () => {
  it.each([
    ['nothing done', 0, false, 'New here? Learn to play'],
    ['some lessons done', 2, false, 'Learn'],
    ['the whole course done', COURSE.length, false, null],
    ['a game played, no lesson', 0, true, null],
    ['a game played, some lessons', 2, true, null],
  ])('%s', async (_, done, played, title) => {
    doneStore.setState({ done: COURSE.slice(0, done).map((lesson) => lesson.id) })
    if (played) saveChoice({ against: 'bots', players: 3, level: 'normal', freeHands: false })
    await renderInRouter(<LearnCard />)
    expect(screen.queryByRole('heading')?.textContent ?? null).toBe(title)
    if (title !== null) {
      expect(screen.getByText(`${done} of ${COURSE.length} lessons done.`)).toBeInTheDocument()
      expect(screen.getByRole('link', { name: 'Learn' })).toHaveAttribute('href', '/learn')
    }
  })
})
