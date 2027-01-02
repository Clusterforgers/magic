/** The account's share of the week for the invitations, and putting an invitation away (docs/web.md, Reviewing cards). */
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { useAuth } from '@/features/auth/context'
import { JUDGING_RETRY_MS } from '@/features/precons/usePrecons'
import { readsApi } from '@/net/reads'
import type { ReadsApi } from '@/net/reads'
import type { ReadShare } from '@/protocol/generated'
import { SHARE_KEY, toReadClient } from './useToReadCount'

const AWAY_KEY = 'mtg.share-away:'

/** The week whose invitation `account` put away in this browser, which holds until the server has heard of it. */
export function weekPutAway(account: string): string | null {
  try {
    return window.localStorage.getItem(AWAY_KEY + account)
  } catch {
    return null
  }
}

function putWeekAway(account: string, week: string): void {
  try {
    window.localStorage.setItem(AWAY_KEY + account, week)
  } catch {
    // Without storage the invitation is away until the page loads again.
  }
}

/** What an invitation shows: how many cards wait for the reader, or that this week's was put away; null for neither. */
export type Invitation = { kind: 'waits'; cards: number } | { kind: 'away' }

/** The invitation for `share`: none while it loads, once it is done and while no card waits; `away` is the week put away here. */
export function invitationOf(share: ReadShare | undefined, away: string | null): Invitation | null {
  if (share === undefined || share.cards.length === 0) return null
  return share.away === true || share.week === away
    ? { kind: 'away' }
    : { kind: 'waits', cards: share.cards.length }
}

/** The invitation of the signed-in account and the way to put it away until its next share, on every device; none for a guest. */
export function useInvitation(api: Pick<ReadsApi, 'share' | 'putShareAway'> = readsApi) {
  const account = useAuth((state) => (state.status === 'signed-in' ? (state.user?.id ?? null) : null))
  const [gone, setGone] = useState<string | null>(null)
  const { data: share } = useQuery(
    {
      queryKey: [SHARE_KEY, account],
      queryFn: () => api.share(),
      enabled: account !== null,
      refetchInterval: (read) => ((read.state.data?.judging ?? 0) > 0 ? JUDGING_RETRY_MS : false),
    },
    toReadClient,
  )
  const invitation = account === null ? null : invitationOf(share, gone ?? weekPutAway(account))
  const putAway = (): void => {
    if (account === null || share === undefined) return
    putWeekAway(account, share.week)
    setGone(share.week)
    // Unheard, the invitation is away in this browser alone.
    api.putShareAway(share.week).catch(() => undefined)
  }
  return { invitation, putAway }
}
