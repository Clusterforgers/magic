import { useMediaQuery } from '@/hooks/useMediaQuery'
import { Link, useRouter } from '@tanstack/react-router'
import { SparklesIcon } from 'lucide-react'
import { memo, useState } from 'react'
import { buttonVariants } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { ConcedeDialog } from './ConcedeDialog'
import { canConcede } from './selectors'
import { HelpMenu } from './HelpMenu'
import { SideSheetButton } from './SideTabs'
import { ReactButton } from '@/features/chat/ReactButton'
import { SpectatorCount } from './SpectatorCount'
import { TableMenu } from './TableMenu'
import { TableStanding } from './TableStanding'
import { TableRules, useBarExtras } from './TableRules'
import type { TableMode } from './layout'
import { TurnBadge } from './TurnBadge'
import { StepLadder } from './turn/StepLadder'
import { TurnBanner } from './turn/TurnBanner'
import { FallBanner } from './FallBanner'
import { PhaseBanner } from './campaign/PhaseBanner'
import { BossPhasePill } from './campaign/PhaseCountdown'
import { SpiritMoment } from './campaign/SpiritMoment'

const HOME = cn(
  buttonVariants({ variant: 'ghost', size: 'sm' }),
  'shrink-0 gap-1.5 px-2 text-base font-semibold',
)

/**
 * Home: a router link where there is a router, a plain one where there is none (a table drawn on its own). A crowded bar
 * keeps the word for its full width, which the open side column takes from a wide window too.
 */
function HomeLink() {
  // The router's context is null outside a router.
  const router = useRouter({ warn: false }) as ReturnType<typeof useRouter> | null | undefined
  const content = (
    <>
      <SparklesIcon aria-hidden="true" className="text-primary" />
      <span className="max-sm:sr-only group-data-crowded/bar:@max-[72rem]/bar:sr-only">Magic</span>
    </>
  )
  return router === undefined || router === null ? (
    <a href="/" aria-label="Magic, home" className={HOME}>
      {content}
    </a>
  ) : (
    <Link to="/" aria-label="Magic, home" className={HOME}>
      {content}
    </Link>
  )
}

interface TopBarProps {
  mode: TableMode
  onMode: (mode: TableMode) => void
  pinnedFocus: boolean
  onFollow: () => void
  /** The stop ladder and Full Control sit in the menu, not in the controls dock. */
  stopsInMenu: boolean
  /** The bar is 32 px high, on a phone on its side: the buttons are smaller. */
  compact?: boolean
  /** A fight against a boss: the menu offers boss mode. */
  bossFight?: boolean
}

/** A phone held upright, whose bar has no button to spare. */
const UPRIGHT = '(max-width: 639px)'

/**
 * The top bar of the table: home, the turn badge, the button of the side sheet on a narrow window, and the table menu
 * (layout, stops and Full Control where the dock has no room, theme, Concede). 44 px high, 32 px on a phone on its
 * side. On a phone the gaps are tighter and the turn badge gives way before a button leaves the window. The turn banner stands in the free room after the step ladder while a new turn is announced.
 */
export const TopBar = memo(function TopBar({
  mode,
  onMode,
  pinnedFocus,
  onFollow,
  stopsInMenu,
  compact = false,
  bossFight = false,
}: TopBarProps) {
  const [menu, setMenu] = useState(false)
  const [conceding, setConceding] = useState(false)
  // The question goes with the right to concede, such as when the game ends while it is open.
  const allowed = usePlay(canConcede)
  // What comes into the bar there, a boss's phase pill too, takes the place of the help, whose entries go to the table menu, so whose turn it is
  // stays whole and a reaction is always two presses away.
  const upright = useMediaQuery(UPRIGHT, false)
  const extras = useBarExtras() > 0
  const helpInMenu = (extras || bossFight) && upright
  return (
    // The 3 px rule under the bar takes the colour of the phase (`turn/phase.css`). A phone's 44 px buttons lie half of
    // it lower, over the rule, so none is cut by the window's top.
    <header
      data-region="bar"
      data-phase-tokens=""
      data-themed=""
      data-crowded={bossFight || extras || undefined}
      className="group/bar @container/bar relative flex min-h-0 min-w-0 items-center gap-2 border-b-[3px] border-phase bg-surface px-2 max-sm:gap-1 max-sm:px-1 max-sm:[&>button]:relative max-sm:[&>button]:top-[1.5px]"
    >
      {/* A phase pill or a button of what goes on takes the room of the word in all but a wide bar. */}
      <HomeLink />
      <TurnBadge narrow={bossFight} />
      <BossPhasePill />
      <StepLadder />
      <TurnBanner />
      <PhaseBanner />
      <FallBanner />
      <SpiritMoment />
      {/* Room in the bar's flow for a development tool (`dev/DevFxControls`), so it covers no control; empty in a game. */}
      <div data-slot="bar-tools" className="relative flex shrink-0 items-center empty:hidden" />
      <TableStanding compact={compact} />
      <ReactButton compact={compact} />
      {helpInMenu ? null : <HelpMenu compact={compact} />}
      <TableRules />
      <SpectatorCount compact={compact} />
      <SideSheetButton compact={compact} />
      <TableMenu
        compact={compact}
        help={helpInMenu}
        mode={mode}
        onMode={onMode}
        bossFight={bossFight}
        pinnedFocus={pinnedFocus}
        onFollow={onFollow}
        stops={stopsInMenu}
        open={menu}
        onOpenChange={setMenu}
        onConcede={() => {
          setMenu(false)
          setConceding(true)
        }}
      />
      {allowed ? <ConcedeDialog open={conceding} onOpenChange={setConceding} /> : null}
    </header>
  )
})
