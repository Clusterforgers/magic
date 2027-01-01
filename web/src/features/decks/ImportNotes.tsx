import { InfoIcon, TriangleAlertIcon } from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import type { ImportResult } from '@/protocol/generated'
import { cardsText } from './format'

const SUGGESTED = 3

/** A message ends with a full stop, so a suggestion after it reads as a sentence of its own. */
const sentence = (text: string): string => (/[.!?]$/.test(text.trim()) ? text.trim() : `${text.trim()}.`)

const lines = (count: number): string => `${count} ${count === 1 ? 'line' : 'lines'}`

interface ImportNotesProps {
  result: ImportResult
  /** A list is being read or saved. */
  busy?: boolean
  /** The way to put another card's name in the place of `name`, or null when the list does not hold it word for word. */
  correctedTo(name: string): ((suggestion: string) => void) | null
}

/**
 * What an import left out, in words: the lines no card was found for (with a button for each name that might have been
 * meant, never applied by itself), the lines that were no card entries, and the parts of the list that are not deck cards, such as the
 * maybeboard; and the cards whose set and number are not known, which are in the deck with their usual art. Nothing is drawn for a clean list.
 */
export function ImportNotes({ result, busy = false, correctedTo }: ImportNotesProps) {
  const { unresolved, problems, ignored, other_art: otherArt } = result
  return (
    <>
      {unresolved.length === 0 ? null : (
        <Alert variant="warning" role="status" data-note="unresolved">
          <TriangleAlertIcon aria-hidden="true" />
          <AlertTitle>
            {unresolved.length === 1
              ? '1 line was not found and is left out of the deck'
              : `${unresolved.length} lines were not found and are left out of the deck`}
          </AlertTitle>
          <AlertDescription>
            <ul className="grid max-h-48 gap-1 overflow-y-auto">
              {unresolved.map((line, index) => {
                const use = correctedTo(line.name)
                return (
                  <li key={`${line.zone}:${line.name}:${index}`}>
                    <span className="font-medium text-foreground">
                      {line.count} {line.name}
                    </span>
                    {`: ${line.suggestions.length === 0 ? line.message : sentence(line.message)}`}
                    {line.suggestions.length === 0 ? null : use === null ? (
                      ` Did you mean ${line.suggestions
                        .slice(0, SUGGESTED)
                        .map((suggestion) => suggestion.name)
                        .join(', ')}?`
                    ) : (
                      <span className="mt-1 mb-2 flex flex-wrap items-center gap-2">
                        Did you mean
                        {line.suggestions.slice(0, SUGGESTED).map((suggestion) => (
                          <Button
                            key={suggestion.name}
                            type="button"
                            size="sm"
                            variant="outline"
                            className="h-auto min-h-8 whitespace-normal"
                            data-use={suggestion.name}
                            aria-label={`Use ${suggestion.name} for ${line.name}`}
                            disabled={busy}
                            onClick={() => use(suggestion.name)}
                          >
                            Use {suggestion.name}
                          </Button>
                        ))}
                      </span>
                    )}
                  </li>
                )
              })}
            </ul>
          </AlertDescription>
        </Alert>
      )}
      {problems.length === 0 ? null : (
        <Alert variant="warning" role="status" data-note="problems">
          <TriangleAlertIcon aria-hidden="true" />
          <AlertTitle>
            {lines(problems.length)} {problems.length === 1 ? 'is' : 'are'} no card{' '}
            {problems.length === 1 ? 'entry' : 'entries'}
          </AlertTitle>
          <AlertDescription>
            <ul className="grid max-h-48 gap-1 overflow-y-auto">
              {problems.map((problem) => (
                <li key={problem.line}>{`Line ${problem.line}: ${problem.message}`}</li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      )}
      {ignored.length === 0 ? null : (
        <Alert role="status" data-note="ignored">
          <InfoIcon aria-hidden="true" />
          <AlertTitle>Left out of the deck</AlertTitle>
          <AlertDescription>
            <ul className="grid gap-1">
              {ignored.map((part) => (
                <li key={part.name}>
                  <span className="font-medium text-foreground">{part.name}</span>
                  {` (${cardsText(part.count)}) is not part of the deck.`}
                </li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      )}
      {otherArt.length === 0 ? null : (
        <Alert role="status" data-note="other-art">
          <InfoIcon aria-hidden="true" />
          <AlertTitle>
            {otherArt.length === 1
              ? '1 card gets its usual art'
              : `${otherArt.length} cards get their usual art`}
          </AlertTitle>
          <AlertDescription>
            <p className="max-h-24 overflow-y-auto">
              {`The set and number in the list are not known for ${otherArt.join('; ')}. `}
              You can choose another art in the deck.
            </p>
          </AlertDescription>
        </Alert>
      )}
    </>
  )
}
