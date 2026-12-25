import { useStore } from 'zustand'
import { lazyPart } from '@/features/table/lazyPart'
import { feedbackWindow } from './store'

// Its code loads with the first opening, so no page pays for it.
const WINDOW = lazyPart(() => import('./FeedbackWindow').then((module) => module.FeedbackWindow))

/** The feedback window over whatever page the router shows, while it is open. Lives once in the root layout. */
export function FeedbackHost() {
  const open = useStore(feedbackWindow, (state) => state.open)
  return open ? <WINDOW.Part /> : null
}
