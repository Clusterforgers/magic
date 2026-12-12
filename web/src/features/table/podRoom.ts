import { createContext, useContext } from 'react'

/** What a pod column knows about the room around it. */
export interface PodRoom {
  /** The height of the column in the pod's design px (the column's height over its scale); null until it is measured. */
  height: number | null
}

/** Nothing is measured: a pod outside a column (a test, a stand-alone pod) draws the least pictures. */
export const NO_ROOM: PodRoom = { height: null }

/** The room of the column a pod stands in, set by the column (`Seats.tsx`). */
export const PodRoomContext = createContext<PodRoom>(NO_ROOM)

/** How many times its design size a pod column is drawn (`podScale`), set by the table; 1 outside one. */
export const PodScaleContext = createContext(1)

/** The room of the pod's column. */
export function usePodRoom(): PodRoom {
  return useContext(PodRoomContext)
}
