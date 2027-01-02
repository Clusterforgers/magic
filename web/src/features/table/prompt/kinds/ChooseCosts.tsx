import { useId, useMemo, useRef, useState } from 'react'
import { Check } from 'lucide-react'
import { Button } from '@/components/ui/button'
import type { Answer, CostsOptions, OptionalCost } from '@/protocol/generated'
import { costPips, costText } from '../../cardModel'
import { SIZE } from '../../cardSize'
import { useSeatNamer } from '../../names'
import { ManaPips } from '../../ManaPips'
import { SymbolText } from '../../SymbolText'
import { askerWords, numberKey, numberKeysWords } from '../choiceText'
import {
  confirmCosts,
  costKeysWords,
  costsAnswer,
  costsSentence,
  extraCost,
  costLabel,
  extraCostWords,
  isSplice,
  labelPieces,
  onlyGifts,
  printedCosts,
  refusal,
  tooMuch,
  wholeCost,
  withCostLine,
  withoutCostLine,
  withXLeft,
  xLeftWith,
} from '../costsText'
import { xLeftWords } from '../numberChoice'
import { BarredLine } from '../BarredLine'
import { KeyHint } from '../KeyHint'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useChoiceTargets } from '../useChoiceTargets'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'

/** A cost as the card prints it, its mana symbols drawn as symbols; a screen reader gets the plain label from the button. */
function CostLabel({ label }: { label: string }) {
  return (
    <span aria-hidden="true" className="inline-flex flex-wrap items-center gap-x-1">
      {labelPieces(label).map((piece, at) =>
        'symbol' in piece ? (
          <ManaPips
            key={at}
            pips={costPips([piece.symbol])}
            sizeClass={SIZE.compact.pip}
            label={piece.inner}
          />
        ) : (
          <span key={at}>{piece.text}</span>
        ),
      )}
    </span>
  )
}

/**
 * ChooseCosts: the optional costs of a spell or ability (kicker, buyback, a gift); one the player cannot pay now stands at
 * its place with why (`BarredLine`). One of them, or
 * a gift, is a line without it and a line with it, and a press answers (`OneCost`); several are each a
 * toggle that shows the cost as the card prints it and a check when it is taken. The line under them adds up what the
 * choice costs extra, and the button, which names the choice ("Cast without kicker"), sends the chosen set, none included. The engine accepts one gift: a second is
 * refused with the reason in words until the first is taken back. The number keys toggle the first ten. A cast can be
 * taken back with Undo or Escape. Focus starts on Confirm, so a press made without looking pays nothing extra, the answer the
 * response clock gives where the cast cannot be taken back.
 */
export const ChooseCostsPrompt: PromptComponent<'ChooseCosts'> = ({ options }) => {
  const seatName = useSeatNamer()
  // A gift is told by the name of the seat it goes to.
  const named = useMemo(
    () => ({
      ...options,
      optional: options.optional.map((cost) => ({ ...cost, label: costLabel(cost, seatName) })),
      barred: (options.barred ?? []).map((cost) => ({ ...cost, label: costLabel(cost, seatName) })),
    }),
    [options, seatName],
  )
  const costs = printedCosts(named)
  return options.can_cancel === true && (costs.length === 1 || onlyGifts(costs)) ? (
    <OneCost options={named} />
  ) : (
    <SeveralCosts options={named} />
  )
}

/** What a set of optional costs is called in the tip of a target it takes. */
const costWords =
  ({ optional }: CostsOptions) =>
  (choice: Answer): string => {
    const costs =
      typeof choice === 'object' && 'ChooseCosts' in choice && typeof choice.ChooseCosts === 'object'
        ? choice.ChooseCosts.Costs
        : []
    const labels = optional.filter(({ index }) => costs.includes(index)).map(({ label }) => label)
    return labels.length === 0 ? 'without the extra cost' : labels.join(', ')
  }

/**
 * One optional cost of a spell or ability being announced: without it or with it, lines a press answers, the plain way
 * first. A gift has a line for each opponent it can go to. The chip of the step takes the answer back.
 */
function OneCost({ options }: { options: CostsOptions }) {
  const { answer } = usePrompt()
  const aimed = useChoiceTargets(costWords(options), true)
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const first = useRef<HTMLButtonElement>(null)
  useDefaultFocus(first)
  const idBase = useId()
  const send = (costs: number[]) => () => aimed.choose({ ChooseCosts: { Costs: costs } })
  const costs = printedCosts(options)
  const gifts = onlyGifts(costs)
  const plain = costs[0]
  const all = [
    {
      label: gifts
        ? 'No gift'
        : plain === undefined
          ? 'No extra cost'
          : withXLeft(withoutCostLine(plain, wholeCost(options, [])), options, []),
      costs: [] as number[],
      why: options.without,
      short: undefined,
    },
    ...costs.map((cost) => ({
      label: gifts
        ? cost.label
        : withXLeft(withCostLine(cost, wholeCost(options, [cost.index])), options, [cost.index]),
      costs: [cost.index],
      why: 'why' in cost ? cost.why : undefined,
      short: 'short' in cost ? cost.short : undefined,
    })),
  ]
  // The keys count the lines that can be pressed.
  const lines = all
    .filter((line) => line.why === undefined)
    .map((line, place) => ({ ...line, key: String(place + 1) }))
  usePromptKeys(Object.fromEntries(lines.map((line) => [line.key, send(line.costs)])))
  return (
    <PromptLayout
      through={aimed.marks !== null}
      text={
        <>
          {[`${askerWords(source?.name)}: ${gifts ? 'promise a gift?' : 'pay the extra cost?'}`, aimed.said]
            .filter(Boolean)
            .join(' ')}
          {aimed.marks}
          <span className="sr-only">
            {lines.length < all.length
              ? ` ${numberKeysWords(lines.length)}`
              : gifts
                ? ` Press 1 for no gift, ${lines.length > 2 ? `2 to ${lines.length}` : '2'} to promise it.`
                : ' Press 1 for no extra cost, 2 to pay it.'}
          </span>
        </>
      }
      choices={
        <div
          role="group"
          aria-label="Optional cost"
          aria-describedby={
            all
              .filter((line) => line.why !== undefined)
              .map((line) => `${idBase}-${line.costs[0] ?? 'none'}`)
              .join(' ') || undefined
          }
          data-slot="cost-list"
          className="grid basis-full gap-1 p-0.5"
        >
          {all.map((one) => {
            if (one.why !== undefined)
              return (
                <BarredLine
                  key={one.costs[0] ?? 'none'}
                  id={`${idBase}-${one.costs[0] ?? 'none'}`}
                  label={one.label}
                  why={one.why}
                  short={one.short}
                />
              )
            const line = lines.find((other) => other.costs === one.costs)
            return line === undefined ? null : (
              <Button
                key={line.costs[0] ?? 'none'}
                ref={line === lines[0] ? first : undefined}
                variant="outline"
                className="h-auto min-h-9 justify-start whitespace-normal px-3 py-0.5 text-left text-sm leading-snug pointer-coarse:min-h-11"
                aria-label={line.label}
                aria-keyshortcuts={line.key}
                data-cost={line.costs[0]}
                disabled={!aimed.fits({ ChooseCosts: { Costs: line.costs } })}
                onClick={send(line.costs)}
              >
                <KeyHint>{line.key}</KeyHint>
                <span className="ml-2 min-w-0">
                  <CostLabel label={line.label} />
                </span>
              </Button>
            )
          })}
        </div>
      }
    >
      <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
    </PromptLayout>
  )
}

/** Several optional costs, or one that cannot be taken back: toggles and a Confirm, since any set is legal. */
function SeveralCosts({ options }: { options: CostsOptions }) {
  const { answer } = usePrompt()
  const aimed = useChoiceTargets(costWords(options), true)
  const { optional } = options
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const idBase = useId()
  // The indices of the chosen costs in the order they were chosen; the only one a spell can be cast with is taken.
  const [chosen, setChosen] = useState<readonly number[]>(() =>
    options.without !== undefined && optional.length === 1 ? optional.map((cost) => cost.index) : [],
  )
  const [problem, setProblem] = useState<string | undefined>(undefined)
  const confirm = useRef<HTMLButtonElement>(null)
  useDefaultFocus(confirm)

  const press = (cost: OptionalCost): void => {
    const why = refusal(cost, chosen, optional)
    setProblem(why)
    if (why !== undefined) return
    setChosen((current) =>
      current.includes(cost.index)
        ? current.filter((index) => index !== cost.index)
        : [...current, cost.index],
    )
  }
  usePromptKeys(
    Object.fromEntries(
      optional.slice(0, 10).flatMap((cost, place) => {
        const key = numberKey(place)
        return key === undefined ? [] : [[key, () => press(cost)] as const]
      }),
    ),
  )

  const extra = extraCost(optional.filter((cost) => chosen.includes(cost.index)).map((cost) => cost.label))
  const whole = wholeCost(options, chosen)
  // A spell that can be cast only with one of its costs waits for one (`CostsOptions.without`).
  const short = options.without !== undefined && chosen.length === 0
  const left = xLeftWords(xLeftWith(options, chosen))
  const none = extra.mana.length === 0 && extra.others.length === 0
  // Costs each within reach, but not together: said while they are chosen, since the cast would only be taken back.
  const over = tooMuch(options, chosen)

  return (
    <PromptLayout
      through={aimed.marks !== null}
      text={
        <>
          {[
            costsSentence(askerWords(source?.name), chosen.length, isSplice(printedCosts(options))),
            aimed.said,
          ]
            .filter(Boolean)
            .join(' ')}
          {aimed.marks}
          <span className="sr-only"> {costKeysWords(optional.length)}</span>
        </>
      }
      choices={
        <>
          <div
            role="group"
            aria-label="Optional costs"
            aria-describedby={
              (options.barred ?? []).map((cost) => `${idBase}-${cost.index}`).join(' ') || undefined
            }
            data-slot="cost-list"
            className="grid max-h-56 basis-full grid-cols-[repeat(auto-fill,minmax(min(100%,16rem),1fr))] content-start gap-1 overflow-y-auto p-0.5"
          >
            {printedCosts(options).map((cost) => {
              if ('why' in cost)
                return (
                  <BarredLine
                    key={cost.index}
                    id={`${idBase}-${cost.index}`}
                    label={cost.label}
                    why={cost.why}
                    short={cost.short}
                  />
                )
              const key = numberKey(optional.indexOf(cost))
              const picked = chosen.includes(cost.index)
              const refused = refusal(cost, chosen, optional) !== undefined
              return (
                <Button
                  key={cost.index}
                  variant={picked ? 'default' : 'outline'}
                  className="h-auto min-h-9 justify-start whitespace-normal px-3 py-0.5 text-left text-sm leading-snug aria-disabled:opacity-50"
                  aria-label={cost.label}
                  aria-keyshortcuts={key}
                  aria-pressed={picked}
                  aria-disabled={refused || undefined}
                  data-cost={cost.index}
                  onClick={() => press(cost)}
                >
                  {key === undefined ? null : <KeyHint>{key}</KeyHint>}
                  <span className="ml-2 min-w-0">
                    <CostLabel label={cost.label} />
                  </span>
                  {picked ? <Check aria-hidden="true" className="ml-auto size-4 shrink-0" /> : null}
                </Button>
              )
            })}
          </div>
          {(problem ?? over) === undefined ? null : (
            <p
              role="status"
              id={`${idBase}-problem`}
              data-slot="costs-problem"
              className="basis-full text-sm text-muted-foreground"
            >
              <SymbolText text={problem ?? over ?? ''} />
            </p>
          )}
        </>
      }
    >
      <Button
        ref={confirm}
        className="h-10 px-4"
        data-slot="costs-confirm"
        disabled={short || over !== undefined}
        aria-describedby={over === undefined ? undefined : `${idBase}-problem`}
        focusableWhenDisabled
        onClick={() => aimed.choose({ ChooseCosts: { Costs: costsAnswer(chosen) } })}
      >
        {confirmCosts(options, chosen, source?.zone === 'Battlefield' ? 'Activate' : 'Cast')}
      </Button>
      {options.can_cancel === true ? (
        <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
      ) : null}
      <p data-slot="costs-total" className="flex items-center gap-1.5 text-sm">
        {whole !== undefined ? (
          <>
            In all
            <ManaPips pips={costPips(whole)} sizeClass={SIZE.compact.pip} label={costText(whole)} />
            {extra.others.length === 0 ? null : <span>{extra.others.join(', ')}</span>}
          </>
        ) : short ? (
          'Needs one of these costs'
        ) : none ? (
          'No extra cost'
        ) : (
          <>
            Extra cost
            {extra.mana.length === 0 ? null : (
              <ManaPips pips={costPips(extra.mana)} sizeClass={SIZE.compact.pip} label="Extra mana" />
            )}
            {extra.others.length === 0 ? null : <span>{extra.others.join(', ')}</span>}
            <span className="sr-only">: {extraCostWords(extra)}</span>
          </>
        )}
        {left === undefined ? null : <span data-slot="x-left">{`(${left})`}</span>}
      </p>
    </PromptLayout>
  )
}
