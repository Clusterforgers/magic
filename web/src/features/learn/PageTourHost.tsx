import { useStore } from 'zustand'
import { lazyPart } from '@/features/table/lazyPart'
import { pageTourStore } from './pageTourStore'

// The tour, its stops and the coach load with a tour's first stop, so a page that never tours never loads them.
const TOUR = lazyPart(() => import('./PageTour').then((module) => module.PageTour))

/** The page tour on show (`PageTour`) over whatever page the router shows, while one runs. Lives once in the root layout. */
export function PageTourHost() {
  const touring = useStore(pageTourStore, (state) => state.tour !== null)
  return touring ? <TOUR.Part /> : null
}
