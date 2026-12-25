import { EyeIcon } from 'lucide-react'
import { SeatDot } from '@/features/table/PodParts'
import { watches } from '@/play/talk'
import type { ChatPerson } from '@/protocol/generated'

/** The sign before a person's name: the colour of a player's seat, an eye for who watches. */
export function PersonMark({ person }: { person: ChatPerson }) {
  if (person.who === 'Gone' || watches(person.who) || !('Seat' in person.who))
    return <EyeIcon aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
  return <SeatDot seat={person.who.Seat} />
}

/** What tells `person` from others of one name in `people`: that they watch, else the seat when a name is there twice. */
export function personHint(person: ChatPerson, people: readonly ChatPerson[]): string | undefined {
  if (watches(person.who)) return 'watching'
  const twice = people.filter((other) => other.name.toLowerCase() === person.name.toLowerCase()).length > 1
  return twice && person.who !== 'Gone' && 'Seat' in person.who ? `seat ${person.who.Seat + 1}` : undefined
}
