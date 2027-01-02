import { useMemo, useRef, useState } from 'react'
import type { CSSProperties } from 'react'
import { Button } from '@/components/ui/button'
import {
  askerWords,
  barWords,
  modeKeysWords,
  modeLabel,
  modeWeight,
  modesAnswer,
  modesSentence,
  numberKey,
  pressedMode,
} from '../choiceText'
import { answersWhenFull, lastPickAnswers } from '../home'
import { KeyHint } from '../KeyHint'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { PromptPicture } from '../PromptPicture'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useChoiceTargets } from '../useChoiceTargets'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'
import { costPips } from '../../cardModel'
import { SIZE } from '../../cardSize'
import { ManaPips } from '../../ManaPips'
import { SymbolText } from '../../SymbolText'

/**
 * ChooseMode: the modes of a modal spell or ability. A choice of exactly one answers at once from a button or from
 * its number key; a choice of several toggles modes (again, a mode that may repeat is added again), the last one of an
 * exact or full number answers while the cast can be backed out of (an exact number has no Confirm then), and Confirm
 * modes sends them in the order they happen, which is the order on the card. A cast can be backed out of with its Undo button or
 * Escape, and a triggered ability that must choose has none. Where modes cost, the total cost with those chosen stands under the modes. Focus starts on the answer the response clock gives: Undo
 * where there is one, else the first mode.
 */
/** The room the card's picture is sized by (`PROMPT_CARD_BOX`): a whole card up to 7 rem wide beside the modes. */
const MODE_PICTURE_ROOM = '12rem'

export const ChooseModePrompt: PromptComponent<'ChooseMode'> = ({ options }) => {
  const { answer } = usePrompt()
  const { modes, min, max, repeat, can_cancel: canCancel } = options
  // Every mode the card prints stands at its place; one that cannot be chosen now says why and takes no press.
  const lines = [
    ...modes.map((mode, place) => ({ mode, place, why: undefined })),
    ...(options.barred ?? []).map(({ why, ...mode }) => ({ mode, place: undefined, why })),
  ].sort((one, other) => one.mode.index - other.mode.index)
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  // One mode, or up to one, answers with its press; none has a button of its own.
  const noneOrMost = options.none_or_most === true
  const single = max === 1 && !modes.some((mode) => mode.weight !== undefined)
  // The indices of the chosen modes in the order they were chosen.
  const [chosen, setChosen] = useState<readonly number[]>([])
  const weights = new Map(modes.map((mode) => [mode.index, modeWeight(mode)]))
  const weight = (index: number): number => weights.get(index) ?? 1
  const pawprints = modes.some((mode) => mode.weight !== undefined)
  // What the chosen modes take from the most: one each, or their pawprints.
  const spent = chosen.reduce((sum, index) => sum + weight(index), 0)
  // A press on a target that one mode alone takes answers both.
  const aimed = useChoiceTargets((choice) => {
    const index =
      typeof choice === 'object' &&
      'ChooseMode' in choice &&
      typeof choice.ChooseMode === 'object' &&
      'Modes' in choice.ChooseMode
        ? choice.ChooseMode.Modes[0]
        : undefined
    const mode = modes.find((one) => one.index === index)
    return mode === undefined ? '' : modeLabel(mode)
  }, 'the mode')
  const first = useRef<HTMLButtonElement>(null)
  const cancel = useRef<HTMLButtonElement>(null)
  useDefaultFocus(canCancel ? cancel : first)

  const press = (index: number): void => {
    if (single) {
      aimed.choose({ ChooseMode: { Modes: [index] } })
      return
    }
    const next = pressedMode(chosen, index, { max, repeat, weight })
    setChosen(next)
    // The last mode of an exact or full number answers while the cast can be taken back (`answersWhenFull`).
    const taken = next.reduce((sum, mode) => sum + weight(mode), 0)
    if (next.length > chosen.length && answersWhenFull(options, taken, repeat ? Infinity : modes.length))
      void answer({ ChooseMode: { Modes: modesAnswer(next) } })
  }
  usePromptKeys(
    Object.fromEntries(
      modes.slice(0, 10).flatMap((mode, place) => {
        const key = numberKey(place)
        return key === undefined ? [] : [[key, () => press(mode.index)] as const]
      }),
    ),
  )

  const said = (spentNow: number): string =>
    modesSentence({
      asker: askerWords(source?.name),
      min,
      max,
      repeat,
      offered: lines.length,
      chosen: spentNow,
      pawprints,
      noneOrMost,
    })
  // The question stays while modes are chosen, which their rows show; what is left is heard. Pawprints are counted in view.
  const stays = pawprints !== true && noneOrMost !== true
  const text = said(stays ? 0 : spent)
  const heard = stays && spent > 0 ? `${said(spent)} ` : ''
  // Modes that cost: what the spell costs with those chosen so far, as the server worked it out.
  const whole = options.totals?.find(
    (total) => total.modes.length === chosen.length && total.modes.every((mode) => chosen.includes(mode)),
  )?.mana
  const total =
    whole === undefined ? null : (
      <p data-slot="modes-total" className="flex basis-full items-center gap-1.5 text-sm">
        Total cost
        <ManaPips pips={costPips(whole)} sizeClass={SIZE.compact.pip} label="Total cost" />
      </p>
    )
  const times = (index: number): number => chosen.filter((mode) => mode === index).length

  return (
    <PromptLayout
      through={aimed.marks !== null}
      text={
        <>
          {[text, aimed.said].filter(Boolean).join(' ')}
          {aimed.marks}
          <span className="sr-only">
            {' '}
            {heard}
            {modeKeysWords(modes.length, single)}
          </span>
        </>
      }
      choices={
        // The modes stand beside the card's picture, so each reads against the card it is a mode of; they fill the
        // band's width in columns of at least 16 rem.
        <div
          data-slot="mode-choice"
          style={{ '--choice-room': MODE_PICTURE_ROOM } as CSSProperties}
          className="flex basis-full flex-wrap items-start gap-x-3 gap-y-2"
        >
          <PromptPicture object={source} size="normal" />
          <div
            role="group"
            aria-label="Modes"
            data-slot="mode-list"
            className="grid max-h-56 min-w-0 flex-1 grid-cols-[repeat(auto-fill,minmax(min(100%,16rem),1fr))] content-start gap-1 overflow-y-auto p-0.5"
          >
            {lines.map(({ mode, place, why }) => {
              if (why !== undefined) {
                return (
                  <p
                    key={mode.index}
                    data-slot="mode-barred"
                    className="flex min-h-9 flex-wrap items-center gap-x-2 rounded-lg border border-dashed border-border px-3 py-0.5 text-sm leading-snug text-muted-foreground pointer-coarse:min-h-11"
                  >
                    <span className="min-w-0">
                      <SymbolText text={modeLabel(mode)} />
                    </span>
                    <span className="ml-auto text-xs font-medium">{barWords(why)}</span>
                  </p>
                )
              }
              const key = numberKey(place)
              const label = modeLabel(mode)
              const count = times(mode.index)
              const picked = count > 0
              return (
                <Button
                  key={mode.index}
                  ref={place === 0 ? first : undefined}
                  variant={picked ? 'default' : 'outline'}
                  className="h-auto min-h-9 justify-start whitespace-normal px-3 py-0.5 text-left text-sm leading-snug"
                  aria-label={label}
                  aria-keyshortcuts={key}
                  aria-pressed={single ? undefined : picked}
                  disabled={
                    single
                      ? !aimed.fits({ ChooseMode: { Modes: [mode.index] } })
                      : spent + weight(mode.index) > max && (repeat || !picked)
                  }
                  focusableWhenDisabled
                  onClick={() => press(mode.index)}
                >
                  {key === undefined ? null : <KeyHint>{key}</KeyHint>}
                  <span className="ml-2 min-w-0">
                    <SymbolText text={label} />
                  </span>
                  {count > 1 ? <span className="ml-2 text-xs">x{count}</span> : null}
                </Button>
              )
            })}
          </div>
          {total}
        </div>
      }
    >
      {single && min === 0 ? (
        <Button
          variant="outline"
          className="h-9 px-4"
          data-slot="no-mode"
          onClick={() => void answer({ ChooseMode: { Modes: [] } })}
        >
          No mode
        </Button>
      ) : null}
      {single || (lastPickAnswers(options) && !pawprints) ? null : (
        <Button
          className="h-9 px-4"
          disabled={chosen.length < min || (noneOrMost && chosen.length > 0 && chosen.length < max)}
          onClick={() => void answer({ ChooseMode: { Modes: modesAnswer(chosen) } })}
        >
          {chosen.length === 0 && min === 0 ? 'Choose none' : 'Confirm modes'}
        </Button>
      )}
      {single || !repeat ? null : (
        <Button
          variant="outline"
          className="h-9 px-4"
          disabled={chosen.length === 0}
          onClick={() => setChosen((current) => current.slice(0, -1))}
        >
          Undo
        </Button>
      )}
      {canCancel ? (
        <UndoButton
          ref={cancel}
          zone={source?.zone}
          className="h-9 px-4"
          onUndo={() => void answer('Undo')}
        />
      ) : null}
    </PromptLayout>
  )
}
