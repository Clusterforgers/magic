import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'

/** The part of the router's blocker the dialog needs: blocked with a way on and a way back, or idle. */
export type Resolver = { status: 'blocked'; proceed: () => void; reset: () => void } | { status: 'idle' }

/**
 * "Save before you leave?", asked when the router stops a navigation away from a deck with unsaved changes. Saving is
 * first and takes the focus; leaving without it keeps the changes in this browser for the next visit, so no answer loses
 * them. Escape keeps editing.
 */
export function LeaveDialog({
  blocker,
  name,
  kept,
  saving,
  onSave,
}: {
  blocker: Resolver
  name: string
  /** The changes wait in this browser for the next visit. */
  kept: boolean
  saving: boolean
  /** Saves the deck; whether it stands saved. */
  onSave: () => Promise<boolean>
}) {
  const blocked = blocker.status === 'blocked'
  return (
    <AlertDialog
      open={blocked}
      onOpenChange={(open) => {
        if (!open && blocked) blocker.reset()
      }}
    >
      <AlertDialogContent>
        <AlertDialogTitle>Save before you leave?</AlertDialogTitle>
        <AlertDialogDescription>
          {`“${name.trim() === '' ? 'This deck' : name.trim()}” has changes that are not saved. ${kept ? 'If you leave without saving, they wait here for you, and games use the deck as it was saved.' : 'If you leave without saving, they are lost.'}`}
        </AlertDialogDescription>
        <AlertDialogFooter>
          <Button
            type="button"
            loading={saving}
            onClick={() => {
              if (!blocked) return
              // A save that fails says why in the deck pane, so the player stays to read it.
              void onSave().then((saved) => (saved ? blocker.proceed() : blocker.reset()))
            }}
          >
            Save and leave
          </Button>
          <Button type="button" variant="outline" onClick={() => blocked && blocker.proceed()}>
            Leave without saving
          </Button>
          <Button type="button" variant="ghost" onClick={() => blocked && blocker.reset()}>
            Keep editing
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
