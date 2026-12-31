/** At whose card an item of the stack aims, in the words of a phone and of a table of more than two. */
import type { ObjectId, ObjectView, PlayerId } from '@/protocol/generated'
import { possessive } from './prompt/targetText'
import { NO_LEGAL_TARGET } from './stackText'
import { live } from './stackTargets'
import type { StackEntry } from './stackTargets'

type Objects = Readonly<Record<ObjectId, ObjectView>>
type Names = (seat: PlayerId) => string

/** The most targets a phone's chip names; more are counted. */
const NAMED = 2

/** "Cy's Hill Giant, you +1": the targets still legal of a stack item, each card with its player, the viewer as "you". */
export function ownedTargets(
  entry: StackEntry,
  objects: Objects,
  viewer: PlayerId | null,
  name: Names,
): string {
  if (entry.targets.length === 0) return ''
  const targets = live(entry)
  if (targets.length === 0) return NO_LEGAL_TARGET
  const words = targets.slice(0, NAMED).map(({ target }) => {
    if ('Player' in target) return target.Player === viewer ? 'you' : name(target.Player)
    const aimed = objects[target.Object.id]
    if (aimed === undefined) return 'a card'
    const owner = aimed.controller === viewer ? 'your' : possessive(name(aimed.controller))
    return `${owner} ${aimed.name || 'card'}`
  })
  const more = targets.length - words.length
  return `${words.join(', ')}${more > 0 ? ` +${more}` : ''}`
}
