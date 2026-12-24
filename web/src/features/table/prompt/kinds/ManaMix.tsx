import { useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import type { AsOne, ChoiceOption, OptionOptions } from '@/protocol/generated'
import { ManaDot } from '../../ManaPool'
import { allOf, manaSentence, manaWords, mixAnswer, mixed, withMana } from '../asOne'
import type { Mix } from '../asOne'
import { askerWords, numberKey } from '../choiceText'
import { KeyHint } from '../KeyHint'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { SymbolText } from '../../SymbolText'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'

/** The symbol of a kind of mana, its words where it has none. */
function Kind({ option }: { option: ChoiceOption }) {
  return 'Color' in option ? <ManaDot type={option.Color} /> : <SymbolText text={manaWords(option)} />
}

/**
 * ChooseOption for several mana at once: a row for each kind, whose first button gives all of the mana that kind and
 * answers, and whose stepper mixes; Confirm sends a mix once all of the mana is chosen. The number keys answer with all
 * of one kind, and the focus starts on the first, which the response clock takes.
 */
export function ManaMix({ options, asOne }: { options: OptionOptions; asOne: AsOne }) {
  const { answer } = usePrompt()
  const [source] = useObjects([options.source])
  const { times } = asOne
  const kinds = options.options
  const [mix, setMix] = useState<Mix>(() => kinds.map(() => 0))
  const given = mixed(mix)
  const first = useRef<HTMLButtonElement>(null)
  useDefaultFocus(first)
  const all = (index: number) => () => void answer(allOf(index, times))
  usePromptKeys(Object.fromEntries(kinds.map((_, index) => [numberKey(index) ?? '', all(index)])))
  return (
    <PromptLayout
      text={manaSentence(askerWords(source?.name), times, given)}
      choices={
        <ul
          aria-label="The mana to add"
          data-slot="mana-mix"
          className="grid basis-full grid-cols-[repeat(auto-fill,minmax(min(100%,15rem),1fr))] gap-x-4 gap-y-1.5"
        >
          {kinds.map((option, index) => {
            const words = manaWords(option)
            const count = mix[index] ?? 0
            const set = (wanted: number) => () => setMix(withMana(mix, index, wanted, times))
            return (
              <li key={index} className="flex items-center gap-2">
                <Button
                  ref={index === 0 ? first : undefined}
                  variant="outline"
                  className="h-10 min-w-0 flex-1 justify-start gap-1.5 px-2 pointer-coarse:h-11"
                  aria-label={`All ${times} ${words}`}
                  aria-keyshortcuts={numberKey(index)}
                  onClick={all(index)}
                >
                  All {times}
                  <Kind option={option} />
                  <KeyHint>{numberKey(index) ?? ''}</KeyHint>
                </Button>
                <div role="group" aria-label={`Some ${words}`} className="flex items-center gap-1">
                  <Button
                    variant="outline"
                    className="size-9 px-0 aria-disabled:opacity-50 pointer-coarse:size-11"
                    aria-label={`Less ${words}`}
                    aria-disabled={count === 0}
                    onClick={set(count - 1)}
                  >
                    <span aria-hidden="true">−</span>
                  </Button>
                  <output
                    aria-label={`${count} ${words}`}
                    className="w-6 text-center text-sm font-semibold tabular-nums"
                  >
                    {count}
                  </output>
                  <Button
                    variant="outline"
                    className="size-9 px-0 aria-disabled:opacity-50 pointer-coarse:size-11"
                    aria-label={`More ${words}`}
                    aria-disabled={given >= times}
                    onClick={set(count + 1)}
                  >
                    <span aria-hidden="true">+</span>
                  </Button>
                </div>
              </li>
            )
          })}
        </ul>
      }
    >
      <Button className="h-10 px-4" disabled={given !== times} onClick={() => void answer(mixAnswer(mix))}>
        Confirm mix
      </Button>
    </PromptLayout>
  )
}
