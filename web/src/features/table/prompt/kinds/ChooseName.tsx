import { useContext, useEffect, useId, useMemo, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type { CardHit, NameKinds } from '@/protocol/generated'
import { CardsApiContext } from '../../cardsContext'
import { askerWords, optionSentence } from '../choiceText'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus } from '../usePromptKeys'

/** How long typing pauses before the catalog is searched. */
const SEARCH_DELAY_MS = 250

/** Any card may be named. */
const ANY: NameKinds = { is: [], isnt: [], nonbasic: false }

/** A name to choose, with the card that bears it. */
export interface Named {
  name: string
  card: CardHit
}

/**
 * The names of the hits that may be chosen under the kinds the card says. A card of two parts has a name for each, judged
 * by the types of that part (CR 201.4b to 201.4f); the names that hold what was typed come first.
 */
export function nameable(hits: CardHit[], kinds: NameKinds, typed = ''): Named[] {
  const found = new Map<string, Named>()
  for (const card of hits) {
    const names = card.name.split(' // ')
    const types = card.type_line.split(' // ')
    names.forEach((name, part) => {
      const words = (types[part] ?? card.type_line).split(/[ —]+/)
      const fits =
        kinds.is.every((kind) => words.includes(kind)) &&
        !kinds.isnt.some((kind) => words.includes(kind)) &&
        !(kinds.nonbasic && words.includes('Basic'))
      if (fits && !found.has(name)) found.set(name, { name, card })
    })
  }
  const text = typed.trim().toLowerCase()
  const says = (named: Named): number => (named.name.toLowerCase().includes(text) ? 0 : 1)
  return [...found.values()].sort((a, b) => says(a) - says(b))
}

/**
 * ChooseName: any card of the game may be named (CR 201.3), so the prompt searches the whole catalog by what is typed
 * and answers with the name chosen. The list holds at most eight names, only of cards the source lets be named. A name has to be given; while the catalog cannot be searched, what is typed is taken as it stands.
 */
export const ChooseNamePrompt: PromptComponent<'ChooseName'> = ({ options }) => {
  const { answer } = usePrompt()
  const api = useContext(CardsApiContext)
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const [typed, setTyped] = useState('')
  const [hits, setHits] = useState<Named[]>([])
  const [failed, setFailed] = useState(false)
  const field = useRef<HTMLInputElement>(null)
  useDefaultFocus(field)
  const fieldId = useId()
  const kinds = options.kinds ?? ANY
  // The hand looked at just before naming ("look at an opponent's hand, then choose any card name"), each name once.
  const looked = useMemo(() => [...new Set(options.looked ?? [])], [options.looked])

  useEffect(() => {
    const text = typed.trim()
    if (text === '') {
      setHits([])
      return
    }
    const controller = new AbortController()
    const timer = setTimeout(() => {
      api.search({ text, perPage: 24 }, controller.signal).then(
        (page) => {
          setFailed(false)
          setHits(nameable(page.cards, kinds, text).slice(0, 8))
        },
        () => {
          if (!controller.signal.aborted) setFailed(true)
        },
      )
    }, SEARCH_DELAY_MS)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [api, typed, kinds])

  const name = (card: string): void => void answer({ ChooseName: card })
  const submit = (event: FormEvent): void => {
    event.preventDefault()
    // Enter takes the card typed exactly, else the only hit.
    const text = typed.trim().toLowerCase()
    const hit =
      hits.find((named) => named.name.toLowerCase() === text) ?? (hits.length === 1 ? hits[0] : undefined)
    if (hit !== undefined) name(hit.name)
  }

  return (
    <PromptLayout
      text={optionSentence(askerWords(source?.name), options.text ?? 'Name a card.')}
      choices={
        <form
          className="flex basis-full flex-wrap items-center gap-2"
          data-slot="name-form"
          onSubmit={submit}
        >
          <label htmlFor={fieldId} className="sr-only">
            Card name
          </label>
          <Input
            ref={field}
            id={fieldId}
            type="search"
            autoComplete="off"
            placeholder="Search for a card"
            className="h-10 min-w-48 flex-1"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
          {failed ? (
            <>
              <span role="alert">The card search is not available.</span>
              <Button
                type="button"
                variant="outline"
                className="h-10 px-4"
                disabled={typed.trim() === ''}
                onClick={() => name(typed.trim())}
              >
                Name what I typed
              </Button>
            </>
          ) : null}
          {looked.length > 0 ? (
            <div
              role="group"
              aria-label="Cards you looked at"
              data-slot="name-looked"
              className="flex basis-full flex-wrap items-center gap-2"
            >
              <span className="text-xs text-muted-foreground">You looked at:</span>
              {looked.map((seen) => (
                <Button
                  key={seen}
                  type="button"
                  variant="secondary"
                  className="h-10 px-4"
                  onClick={() => name(seen)}
                >
                  {seen}
                </Button>
              ))}
            </div>
          ) : null}
          <div
            role="group"
            aria-label="Cards"
            data-slot="name-hits"
            className="flex basis-full flex-wrap gap-2"
          >
            {hits.map((hit) => (
              <Button
                key={hit.name}
                type="button"
                variant="outline"
                className="h-10 px-4"
                onClick={() => name(hit.name)}
              >
                {hit.name}
              </Button>
            ))}
          </div>
        </form>
      }
    />
  )
}
