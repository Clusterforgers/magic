import { Link, useMatches } from '@tanstack/react-router'
import { XIcon } from 'lucide-react'
import { useEffect, useId, useRef, useState } from 'react'
import { useStore } from 'zustand'
import { useShallow } from 'zustand/react/shallow'
import { useIsFullBleed } from '@/components/appChrome'
import { Button, buttonVariants } from '@/components/ui/button'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useAuth } from '@/features/auth/context'
import { cn } from '@/lib/utils'
import { feedbackApi } from '@/net/feedback'
import { pageOf } from './pageOf'
import { closeFeedback, feedbackWindow } from './store'
import { WriteFeedback } from './WriteFeedback'
import type { FeedbackApis } from './WriteFeedback'
import { YourFeedback } from './YourFeedback'

const APIS: FeedbackApis = { feedback: feedbackApi }

/** What a visitor without an account reads; at a table the sign-in opens in a new tab, so the seat is kept. */
function NeedsAccount({ newTab }: { newTab: boolean }) {
  return (
    <div className="grid justify-items-start gap-3">
      <p className="text-sm">Sign in to send feedback, so you can see what became of it.</p>
      <Link
        to="/login"
        {...(newTab ? { target: '_blank', rel: 'noopener' } : { onClick: closeFeedback })}
        className={buttonVariants({ size: 'sm' })}
      >
        {newTab ? 'Sign in (new tab)' : 'Sign in'}
      </Link>
    </div>
  )
}

/**
 * The feedback window: it stands over the page without taking it away, so a question at the table stays open and can
 * be answered beside it. Only Close or Escape inside it shuts it; what is written stays.
 */
export function FeedbackWindow({ apis = APIS }: { apis?: FeedbackApis }) {
  const { status, user } = useAuth(useShallow((state) => ({ status: state.status, user: state.user })))
  const table = useStore(feedbackWindow, (state) => state.table)
  const bleed = useIsFullBleed()
  const route = useMatches({ select: (matches) => matches.at(-1)?.routeId as string | undefined })
  const title = useId()
  const [tab, setTab] = useState('write')
  const section = useRef<HTMLElement>(null)
  // The menu it was opened from gives the focus back to its button as it closes, so the window takes it after that.
  useEffect(() => {
    let before: Element | null = null
    const timer = window.setTimeout(() => {
      if (section.current?.contains(document.activeElement)) return
      before = document.activeElement
      const target =
        section.current?.querySelector<HTMLElement>('textarea, [aria-pressed]') ?? section.current
      target?.focus({ preventScroll: true })
    }, 60)
    return () => {
      window.clearTimeout(timer)
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true })
    }
  }, [])
  const account = status === 'signed-in' ? (user?.id ?? null) : null
  const known = {
    page: table?.page ?? pageOf(route),
    width: window.innerWidth,
    height: window.innerHeight,
    table,
  }
  return (
    <section
      ref={section}
      role="dialog"
      aria-labelledby={title}
      data-slot="feedback-window"
      tabIndex={-1}
      className={cn(
        'fixed right-2 z-45 flex max-h-[calc(100dvh-5rem)] [@media(max-height:500px)]:max-h-[calc(100dvh-7.5rem)] w-[calc(100vw-1rem)] flex-col rounded-xl border bg-popover text-popover-foreground shadow-e3 outline-none sm:w-96',
        bleed ? 'top-12' : 'top-16',
      )}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || event.nativeEvent.isComposing) return
        // The table reads Escape too: it takes a choice back there.
        event.stopPropagation()
        event.preventDefault()
        closeFeedback()
      }}
    >
      <Tabs value={tab} onValueChange={(value) => setTab(String(value))} className="min-h-0 gap-0">
        <header className="flex items-center gap-2 border-b py-1 pr-1 pl-4">
          <h2 id={title} className="font-heading text-base font-semibold">
            Feedback
          </h2>
          {account === null ? null : (
            <TabsList className="ml-auto">
              <TabsTrigger value="write">Write</TabsTrigger>
              <TabsTrigger value="yours">Yours</TabsTrigger>
            </TabsList>
          )}
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label="Close"
            className={account === null ? 'ml-auto' : undefined}
            onClick={closeFeedback}
          >
            <XIcon aria-hidden="true" />
          </Button>
        </header>
        {account === null ? (
          <div className="p-4">
            <NeedsAccount newTab={bleed} />
          </div>
        ) : (
          <>
            <TabsContent value="write" className="overflow-y-auto p-4">
              <WriteFeedback
                key={account}
                account={account}
                known={known}
                apis={apis}
                onYours={() => setTab('yours')}
              />
            </TabsContent>
            <TabsContent value="yours" className="overflow-y-auto p-4">
              <YourFeedback account={account} api={apis.feedback} />
            </TabsContent>
          </>
        )}
      </Tabs>
    </section>
  )
}
