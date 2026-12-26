/** The key to the signs the table draws on cards, and its keys, opened from the help menu. */
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { cn } from '@/lib/utils'
import { KEYS, SIGNS } from './cardSignList'

/** The dialog with the signs and the keys; a finger has only the first of the presses. */
export function CardSigns({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-xl">
        <DialogTitle>Signs and keys</DialogTitle>
        <dl
          data-slot="table-keys"
          className="grid grid-cols-[auto_minmax(0,1fr)] items-baseline gap-x-3 gap-y-2 text-sm sm:grid-cols-[auto_minmax(0,1fr)_auto_minmax(0,1fr)]"
        >
          {KEYS.map(({ press, means }, index) => (
            <div key={press} className={cn('contents', index > 0 && 'pointer-coarse:hidden')}>
              <dt>
                <kbd className="rounded-sm border font-sans px-1.5 py-0.5 text-xs font-semibold whitespace-nowrap">
                  {press}
                </kbd>
              </dt>
              <dd>{means}</dd>
            </div>
          ))}
        </dl>
        <h3 className="text-base font-semibold">Signs on the cards</h3>
        <ul data-slot="card-signs" className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
          {SIGNS.map(({ icon: Icon, text, tone, means }) => (
            <li key={means} className="flex items-center gap-3">
              <span
                aria-hidden="true"
                className={cn(
                  'inline-flex h-6 min-w-10 shrink-0 items-center justify-center gap-0.5 rounded-sm px-1 text-xs font-semibold text-background',
                  tone ?? 'bg-foreground',
                )}
              >
                {Icon === undefined ? null : <Icon className="size-3.5" />}
                {text}
              </span>
              {means}
            </li>
          ))}
        </ul>
      </DialogContent>
    </Dialog>
  )
}
