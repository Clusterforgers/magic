import { cn } from '@/lib/utils'

/**
 * A stranger's words as plain text: no link, no markup, set apart from the page's own words, broken anywhere so a word
 * without end stays inside, and with a direction of their own.
 */
export function StrangersWords({ first, second }: { first: string; second: string }) {
  return (
    <blockquote data-slot="strangers-words" className="grid min-w-0 gap-1 overflow-hidden border-l-2 pl-3">
      {[first, second].map((text, at) =>
        text === '' ? null : (
          <p
            key={at === 0 ? 'first' : 'second'}
            dir="auto"
            className={cn(
              'min-w-0 text-base leading-normal wrap-anywhere whitespace-pre-wrap isolate',
              at === 1 && 'text-muted-foreground',
            )}
          >
            {text}
          </p>
        ),
      )}
    </blockquote>
  )
}
