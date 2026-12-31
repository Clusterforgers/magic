import { useEffect, useState } from 'react'
import type { ReactNode } from 'react'
import { whenIdle } from '@/features/cards/prefetch'
import { MANUAL_MENU } from '../later'
import { FORM } from './formPart'
import { createMenuStore, ManualMenuContext } from './menuStore'
import { PickBanner } from './panel/PickBanner'
import { createPickStore, PickContext } from './panel/pick'

/** The menu store of a table and the host that draws its menu, around the cards. */
export function ManualMenuProvider({ children }: { children: ReactNode }) {
  const [store] = useState(createMenuStore)
  const [picks] = useState(createPickStore)
  useEffect(() => whenIdle(() => void FORM.load().catch(() => undefined)), [])
  return (
    <ManualMenuContext value={store}>
      <PickContext value={picks}>
        {children}
        <MANUAL_MENU.Part />
        <PickBanner />
      </PickContext>
    </ManualMenuContext>
  )
}
