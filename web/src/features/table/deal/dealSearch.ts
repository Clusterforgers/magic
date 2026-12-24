/** The address parameters of `/dev/deal`: a flow to deal at once, and whose link to open. */
export interface DevDealSearch {
  /** The id of a named flow; the list is shown without one. */
  flow?: string
  /** The seat to open, 0 without one. */
  seat: number
}

/** Reads `?flow=` and `?seat=`, shrugging off what makes no sense. */
export function parseDevDealSearch(search: Record<string, unknown>): DevDealSearch {
  const seat = Number(search['seat'] ?? 0)
  const flow = search['flow']
  return {
    seat: Number.isInteger(seat) && seat >= 0 ? seat : 0,
    ...(typeof flow === 'string' && flow !== '' ? { flow } : {}),
  }
}
