/** The key to the signs the table draws on cards, opened from the help menu. */
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { cn } from '@/lib/utils'
import { SIGNS } from './cardSignList'

/** The dialog with the signs. */
export function CardSigns({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-xl">
        <DialogTitle>Signs on the cards</DialogTitle>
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
