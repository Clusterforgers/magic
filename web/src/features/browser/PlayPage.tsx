import { Link } from '@tanstack/react-router'
import { BotIcon, CircleAlertIcon, PlusIcon } from 'lucide-react'
import { useRef } from 'react'
import { useFitList } from '@/components/appChrome'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button, buttonVariants } from '@/components/ui/button'
import { LearnCard } from '@/features/learn/LearnCard'
import { PlayDeck } from '@/features/quickplay/PlayDeck'
import { useQuickPlay } from '@/features/quickplay/useQuickPlay'
import { cn } from '@/lib/utils'
import { usePageTitle } from '@/hooks/usePageTitle'
import { api as sharedApi } from '@/net/api'
import type { Api } from '@/net/api'
import { ContinueGames } from './ContinueGames'
import { GuestJoinDialog } from './GuestJoinDialog'
import { JoinWithCode } from './JoinWithCode'
import { OpenGamesPanel } from './OpenGamesPanel'
import { lazyPart } from '@/features/table/lazyPart'
import { ToReadNotice } from './ToReadNotice'
import { useJoinGame } from './useJoinGame'
import { useOpenGames } from './useOpenGames'

// The last line of the page, asked for once the page stands.
const INVITE = lazyPart(() => import('@/features/reads/ShareInvite').then((module) => module.ShareInvite))

/** What `PlayPage` takes. */
export interface PlayPageProps {
  /** The client; the shared one by default. */
  api?: Pick<Api, 'listLobbies' | 'joinGame' | 'joinByCode'>
}

/**
 * `/`: Play. The main button plays the last quick game's deck again, or opens the quick game dialog when there is none;
 * beside it stand a button to create a game, the open games to join and a field for a join code. The page fits the window
 * under the header; only the list of games scrolls. A Join, a row's or the code's, takes a seat and opens the game: in
 * one click for a signed-in visitor, after a name in a dialog for a guest.
 */
export function PlayPage({ api = sharedApi }: PlayPageProps) {
  usePageTitle('Play')
  useFitList()
  const open = useOpenGames(api)
  const join = useJoinGame(api, open.refresh)
  const code = useRef<HTMLInputElement>(null)
  const refreshButton = useRef<HTMLButtonElement>(null)
  const quick = useQuickPlay()
  const { last } = quick
  const { asking, failure } = join
  return (
    <PageShell width="wide" className="flex min-h-0 flex-1 flex-col gap-3 sm:gap-4 sm:py-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-semibold tracking-tight">Play</h1>
        <div className="flex min-w-0 gap-2 max-sm:contents">
          <Link to="/new" className={cn(buttonVariants({ size: 'lg', variant: 'outline' }), 'max-sm:px-4')}>
            <PlusIcon aria-hidden="true" />
            Create game
          </Link>
          {last === null ? (
            <Button
              type="button"
              size="lg"
              className="max-sm:w-full"
              aria-haspopup="dialog"
              onClick={(event) => quick.play(null, event.currentTarget)}
            >
              <BotIcon aria-hidden="true" />
              Quick game
            </Button>
          ) : (
            <PlayDeck
              wide
              name={last.name}
              atOnce
              starting={quick.starting === last.id}
              onStart={(from) => quick.start(last, from)}
              onChoose={(from) => quick.play(null, from)}
            />
          )}
        </div>
      </header>
      {/* One row, as high as the code's field, so a game to continue arrives without moving the list. */}
      <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
        <ContinueGames />
        <JoinWithCode
          inputRef={code}
          onJoin={join.startCode}
          pending={join.joiningCode}
          busy={join.busy}
          failure={join.codeProblem}
          onEdit={join.dismissCode}
        />
      </div>
      <LearnCard />
      {failure === null ? null : (
        <Alert variant="destructive">
          <CircleAlertIcon aria-hidden="true" />
          <AlertTitle>{`Could not join ${failure.game.host}'s game`}</AlertTitle>
          <AlertDescription>{failure.text}</AlertDescription>
          {/* Under the words, so the icon's column stays as wide as the icon. */}
          <div className="col-start-2 mt-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => {
                join.dismiss()
                refreshButton.current?.focus()
              }}
            >
              Dismiss
            </Button>
          </div>
        </Alert>
      )}
      <OpenGamesPanel
        open={open}
        onJoin={join.start}
        joining={join.joining}
        busy={join.busy}
        refreshRef={refreshButton}
        onQuickGame={(from) => quick.play(null, from)}
        onFocusCode={() => code.current?.focus()}
      />
      <INVITE.Part instead={<ToReadNotice />} />
      {asking === null ? null : (
        <GuestJoinDialog
          title={
            asking.target.kind === 'game' ? `Join ${asking.target.game.host}'s game` : 'Join with a code'
          }
          open={asking.open}
          pending={join.busy}
          failure={join.dialogFailure}
          // The button that asked; if polling took the row away meanwhile, the one control that is always there.
          returnFocus={() => (asking.opener?.isConnected === true ? asking.opener : refreshButton.current)}
          onSubmit={join.submit}
          onCancel={join.cancel}
          onClosed={join.closed}
        />
      )}
      {quick.dialog}
    </PageShell>
  )
}
