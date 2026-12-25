import { Link } from '@tanstack/react-router'
import { ChevronRightIcon, GraduationCapIcon } from 'lucide-react'
import { useStore } from 'zustand'
import { buttonVariants } from '@/components/ui/button'
import { hasChoice } from '@/features/quickplay/quickPlay'
import { COURSE } from './course'
import { doneStore } from './tutorials'

/**
 * A newcomer's way to the tutorials on the Play page: what they are, how many are done here, and a link to `/learn`.
 * It goes once the course is done or a quick game was made in this browser; the main navigation keeps Learn.
 */
export function LearnCard() {
  const done = useStore(
    doneStore,
    (state) => COURSE.filter((lesson) => state.done.includes(lesson.id)).length,
  )
  if (done === COURSE.length || hasChoice()) return null
  return (
    <section
      data-slot="learn-card"
      aria-labelledby="learn-card-title"
      className="surface flex items-center gap-x-3 px-3 py-2 sm:gap-x-4 sm:px-4 sm:py-3"
    >
      <GraduationCapIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
      <div className="grid min-w-0 flex-1 gap-0.5">
        <h2 id="learn-card-title" className="text-sm font-semibold">
          {done === 0 ? 'New here? Learn to play' : 'Learn'}
        </h2>
        <p className="text-sm text-muted-foreground">
          <span className="max-sm:hidden">
            Seven short lessons at a practice table, then decks, lobbies and more.{' '}
          </span>
          <span className="tabular-nums">{`${done} of ${COURSE.length} lessons done.`}</span>
        </p>
      </div>
      <Link to="/learn" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
        Learn
        <ChevronRightIcon aria-hidden="true" />
      </Link>
    </section>
  )
}
