/** The signs of the piles of cards beside a player: a gravestone, and a card that has left the game. */
import type { ComponentPropsWithoutRef, ReactNode } from 'react'
import { cn } from '@/lib/utils'

/** A sign drawn as the icons beside it are. Not `createLucideIcon`: with it every page would load the icons of the table. */
function sign(name: string, lines: ReactNode) {
  return function Sign({ className, ...rest }: ComponentPropsWithoutRef<'svg'>) {
    return (
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2}
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
        className={cn('lucide', `lucide-${name}`, className)}
        {...rest}
      >
        {lines}
      </svg>
    )
  }
}

/** A gravestone with a cross on it: the graveyard. */
export const Gravestone = sign(
  'gravestone',
  <path d="M6 21V9.5a6 6 0 0 1 12 0V21M3.5 21h17M12 8v7M9.5 10.5h5" />,
)

/** A card of which only a broken outline is left, with an arrow out of it: exile. */
export const CardGone = sign(
  'card-gone',
  <path d="M13 21H7a2 2 0 0 1-2-2v-3M5 11V5a2 2 0 0 1 2-2h3M10 14 20 4M14 4h6v6" />,
)
