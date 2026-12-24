import { useEffect } from 'react'
import { Hourglass, Undo2 } from 'lucide-react'
import { Alert, AlertDescription } from '@/components/ui/alert'

/** How long the word that a move was taken back stays. */
export const TAKEN_BACK_MS = 8000

/** What the table is told of a move that takes long: that it is worked on, then, if it was given up, that it was taken back. */
export function WorkingNotice({ stage, onDismiss }: { stage: 'Started' | 'GaveUp'; onDismiss(): void }) {
  useEffect(() => {
    if (stage !== 'GaveUp') return
    const timer = window.setTimeout(onDismiss, TAKEN_BACK_MS)
    return () => window.clearTimeout(timer)
  }, [stage, onDismiss])
  const Icon = stage === 'Started' ? Hourglass : Undo2
  return (
    <Alert role="status" data-slot="working-notice" data-stage={stage} className="mx-auto w-fit max-w-full">
      <Icon aria-hidden="true" />
      <AlertDescription className="text-foreground">
        {stage === 'Started'
          ? 'The table is working on a long move…'
          : 'That move took too long, so it was taken back.'}
      </AlertDescription>
    </Alert>
  )
}
