/** The kinds of moments this page knows, apart from their words and pictures: the address of a replay names one. */
import type { MomentKind } from '@/protocol/generated'

const KINDS: Record<MomentKind, true> = {
  End: true,
  Knockout: true,
  BigHit: true,
  BoardWipe: true,
  Comeback: true,
  CloseCall: true,
  SpellStorm: true,
  Swarm: true,
  BigDraw: true,
  Denied: true,
  Theft: true,
  Commander: true,
}

/** Whether the page knows this kind of moment; a newer server may send others, which are left out. */
export const isKnownKind = (kind: string): kind is MomentKind => Object.hasOwn(KINDS, kind)
