import { cn } from '@/lib/utils'

/** The key that answers, drawn small beside a label and left out on a touch screen. Decoration: the button carries `aria-keyshortcuts` and a label of its own. */
export function KeyHint({ children }: { children: string }) {
  return (
    <kbd
      aria-hidden="true"
      data-slot="key-hint"
      className="ml-2 inline-flex min-w-5 items-center justify-center rounded border border-current/30 px-1 font-mono text-xs opacity-70 pointer-coarse:hidden"
    >
      {children}
    </kbd>
  )
}

/** The number key that chooses a card, at the foot of its picture, or over its top edge (`raised`); left out on a touch screen. */
export function CornerKey({ children, raised = false }: { children: string; raised?: boolean }) {
  return (
    <kbd
      aria-hidden="true"
      data-slot="key-hint"
      className={cn(
        'absolute z-10 inline-flex min-w-5 items-center justify-center rounded border border-border-strong bg-background px-1 font-mono text-xs text-foreground pointer-coarse:hidden',
        raised ? '-top-4 left-1/2 -translate-x-1/2' : 'bottom-1 left-1',
      )}
    >
      {children}
    </kbd>
  )
}
