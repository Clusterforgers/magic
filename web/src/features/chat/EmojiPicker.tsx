import { cn } from '@/lib/utils'
import { SymbolText } from '@/features/table/SymbolText'
import { useEmoji } from './emoji'

/**
 * Every emoji and symbol by group, for a phone and for whoever does not know the names. `onPick` gets what goes into
 * the box; the picker stays until it is closed, so two can be taken. `symbols` adds the mana symbols.
 */
export function EmojiPicker({
  onPick,
  symbols,
  className,
}: {
  onPick(text: string): void
  symbols: boolean
  className?: string
}) {
  const book = useEmoji(true)
  // The last group is the table's own symbols, which stand first here: they are what no keyboard has.
  const groups = book === null ? [] : [...(symbols ? book.groups.slice(-1) : []), ...book.groups.slice(0, -1)]
  return (
    <div
      role="group"
      aria-label="Emoji"
      data-slot="emoji-picker"
      className={cn(
        'max-h-64 min-h-0 overflow-y-auto overscroll-contain rounded-md border bg-popover p-2 text-popover-foreground',
        className,
      )}
    >
      {book === null ? <p className="p-2 text-sm text-muted-foreground">Loading the emoji…</p> : null}
      {groups.map((group) => (
        <section key={group.name} aria-label={group.name}>
          <h3 className="px-1 pt-1 text-xs text-muted-foreground">{group.name}</h3>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(2.25rem,1fr))] pointer-coarse:grid-cols-[repeat(auto-fill,minmax(2.75rem,1fr))]">
            {group.emoji.map((each) => (
              <button
                key={each.text}
                type="button"
                title={`:${each.names[0]}:`}
                aria-label={(each.names[0] ?? '').replaceAll('_', ' ')}
                onClick={() => onPick(each.text)}
                className="flex h-9 items-center justify-center rounded-sm text-xl outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:h-11 pointer-coarse:text-2xl"
              >
                <SymbolText text={each.text} />
              </button>
            ))}
          </div>
        </section>
      ))}
    </div>
  )
}
