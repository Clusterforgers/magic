import { anchor } from '@/features/learn/anchors'
import { useMemo, useRef } from 'react'
import { Button } from '@/components/ui/button'
import type { AutoYield, NumberOptions, ObjectView } from '@/protocol/generated'
import { commanderDestination, returnDetail, returnNoLabel, returnQuestion } from '../../commander'
import { useDownfall } from '../../useDownfall'
import { SymbolText } from '../../SymbolText'
import {
  askerWords,
  howMuch,
  NO_KEY,
  noYesReason,
  payWords,
  YES_NO_KEYS,
  yesNoLabels,
  yesNoSentence,
} from '../choiceText'
import { rememberOutcome } from '../detail/runMemory'
import { RunDots } from '../detail/RunDots'
import { KeyHint } from '../KeyHint'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'
import { AlwaysAnswer, useOwnAbility } from './AlwaysAnswer'
import { NumberField } from './ChooseNumber'
import { EachCard } from './EachCard'
import { PileChoice } from './PileChoice'

/** Up to so many characters an answer stands on a button; the longer of two makes both lines. */
const BUTTON_WORDS = 24

/**
 * YesNo: a "may" or a "pay or not", in the words of the card. Yes and No are big buttons, Y and N answer from the
 * keyboard, and focus starts on No, the answer the response clock gives, so a press made without looking is the same
 * as running out of time. The question reads aloud with the keys; the table's cards are left as they are. The
 * question the engine marks as a commander's return is the return choice (`CommanderReturn`); any other question
 * about a commander (its own "you may") is a plain one. A question of the seat's own ability on top of the stack also
 * offers "Always Yes" and "Always No": the server keeps the rule for the rest of the game and answers it from then on.
 * One of two piles is taken by a press on the pile (`PileChoice`). The same question about each of several cards is one prompt (`EachCard`). Where No does something of its own (the other
 * of two piles, under instead of on top), it says so, a yes that leads to a number is asked with it (`PayHowMuch`), and answers too long for a button are lines.
 */
export const YesNoPrompt: PromptComponent<'YesNo'> = ({ options }) => {
  const [source] = useObjects(useMemo(() => [options.source], [options.source]))
  const ability = useOwnAbility(options.source)
  const asOne = usePrompt().asking?.as_one
  if ((asOne?.cards?.length ?? 0) > 1 && asOne !== undefined) {
    return (
      <EachCard
        source={options.source}
        text={options.text ?? ''}
        asOne={asOne}
        labels={null}
        ability={ability}
      />
    )
  }
  const then = asOne?.then
  if (then !== undefined && 'Number' in then) {
    return <PayHowMuch text={options.text ?? ''} number={then.Number} />
  }
  return options.commander_return === true && source !== undefined ? (
    <CommanderReturn source={source} text={options.text ?? ''} />
  ) : (
    <PlainYesNo
      name={source?.name}
      text={options.text ?? ''}
      onlyNo={options.only_no === true}
      ability={ability}
    />
  )
}

/**
 * A yes that leads to a number ("pay any amount of mana") is asked with it: the number and one press that gives it, or
 * the No beside it.
 */
function PayHowMuch({ text, number }: { text: string; number: NumberOptions }) {
  const { answer, asking } = usePrompt()
  const { no } = yesNoLabels(asking?.yes ?? 'Pay')
  return (
    <NumberField
      options={number}
      question={howMuch(asking?.question ?? text)}
      words={(n) => payWords(asking?.yes, n)}
      onNumber={(n) => void answer({ AsOne: [{ YesNo: true }, { ChooseNumber: { Number: n } }] })}
      decline={
        <Button
          variant="outline"
          className="h-10 min-w-24 px-4"
          data-answer="no"
          onClick={() => void answer({ YesNo: false })}
        >
          {no}
        </Button>
      }
    />
  )
}

/** With `onlyNo` (the payment cannot be made) Yes is disabled and Y does nothing, so no refused answer is sent. */
function PlainYesNo({
  name,
  text,
  onlyNo,
  ability,
}: {
  name: string | undefined
  text: string
  onlyNo: boolean
  ability: AutoYield | null
}) {
  const { answer, asking } = usePrompt()
  // The card's words where the decision has none, and Yes as the verb of the question.
  const question = asking?.question ?? text
  const { yes, no: refuse } = yesNoLabels(asking?.yes, asking?.no)
  const run = asking?.run
  // The column's done row of a run says what was answered.
  const send = (accepted: boolean): void => {
    if (run !== undefined) {
      const asked = question.replace(/\?+$/, '')
      rememberOutcome(
        run.id,
        run.index,
        asking?.no !== undefined
          ? accepted
            ? yes
            : refuse
          : asked === ''
            ? accepted
              ? 'Yes'
              : 'No'
            : `${accepted ? 'Yes' : 'No'} · ${asked}`,
      )
    }
    answer({ YesNo: accepted })
  }
  const no = useRef<HTMLButtonElement>(null)
  useDefaultFocus(no)
  const say = (accepted: boolean) => () => send(accepted)
  usePromptKeys(onlyNo ? { n: say(false) } : { y: say(true), n: say(false) })

  const sentence = yesNoSentence(askerWords(name), question)
  const [first, second] = asking?.piles ?? []
  if (first !== undefined && second !== undefined) {
    return <PileChoice text={sentence} piles={[first, second]} onPick={send} />
  }
  if (asking?.no !== undefined && Math.max(yes.length, refuse.length) > BUTTON_WORDS) {
    const lines = [
      { label: yes, accepted: true, key: 'Y', answer: 'yes' },
      { label: refuse, accepted: false, key: 'N', answer: 'no' },
    ]
    return (
      <PromptLayout
        text={
          <>
            {sentence}
            <span className="sr-only"> Press Y for the first, N for the second.</span>
          </>
        }
        meter={run === undefined ? undefined : <RunDots index={run.index} count={run.entries.length} />}
        choices={
          <div
            role="group"
            aria-label="Answers"
            data-slot="answer-lines"
            className="grid basis-full gap-1 p-0.5"
          >
            {lines.map((line) => (
              <Button
                key={line.key}
                ref={line.accepted ? undefined : no}
                variant="outline"
                className="h-auto min-h-9 justify-start whitespace-normal px-3 py-0.5 text-left text-sm leading-snug pointer-coarse:min-h-11"
                data-answer={line.answer}
                aria-label={line.label}
                aria-keyshortcuts={line.key}
                onClick={say(line.accepted)}
              >
                <KeyHint>{line.key}</KeyHint>
                <span className="ml-2 min-w-0">{line.label}</span>
              </Button>
            ))}
          </div>
        }
      >
        {null}
      </PromptLayout>
    )
  }
  return (
    <PromptLayout
      text={
        <>
          {sentence}
          {onlyNo ? (
            <span data-slot="no-yes-reason" className="text-muted-foreground">
              {' '}
              {noYesReason(question, yes)}
            </span>
          ) : null}
          <span className="sr-only"> {onlyNo ? NO_KEY : YES_NO_KEYS}</span>
        </>
      }
      meter={run === undefined ? undefined : <RunDots index={run.index} count={run.entries.length} />}
      standing={
        ability === null ? undefined : <AlwaysAnswer ability={ability} noYes={onlyNo} onAlways={send} />
      }
    >
      {/* No stands at the right end, where the answer the clock gives is; Yes is at its left. */}
      <Button
        ref={no}
        variant="outline"
        className="h-10 min-w-24 px-4"
        data-answer="no"
        aria-label={refuse}
        aria-keyshortcuts="N"
        onClick={say(false)}
      >
        {refuse}
        <KeyHint>N</KeyHint>
      </Button>
      <Button
        variant="outline"
        className="h-10 min-w-24 px-4"
        data-answer="yes"
        aria-label={yes}
        aria-keyshortcuts={onlyNo ? undefined : 'Y'}
        disabled={onlyNo}
        onClick={say(true)}
      >
        <SymbolText text={yes} />
        <KeyHint>Y</KeyHint>
      </Button>
    </PromptLayout>
  )
}

/**
 * The return choice of a commander that would go to a graveyard, exile, a hand or a library: "Return Atraxa to the
 * command zone?", with what took it from the battlefield (`downfall`), or the place a no leaves it in, which its button
 * names too, where the log no longer tells. Returning is what a player almost always wants, so it is the
 * primary button and has the focus; Y and N answer as for any question.
 */
function CommanderReturn({ source, text }: { source: ObjectView; text: string }) {
  const { answer } = usePrompt()
  const yes = useRef<HTMLButtonElement>(null)
  useDefaultFocus(yes)
  const say = (choice: boolean) => () => void answer({ YesNo: choice })
  usePromptKeys({ y: say(true), n: say(false) })
  const destination = commanderDestination(text, source.zone)
  const noLabel = returnNoLabel(destination)
  const why = useDownfall(source.id, text.includes('instead of') ? destination : null)
  return (
    <PromptLayout
      text={
        <span data-slot="commander-return">
          {returnQuestion(source.name)}{' '}
          <span className="text-muted-foreground">{why ?? returnDetail(destination)}</span>
          <span className="sr-only"> {YES_NO_KEYS}</span>
        </span>
      }
    >
      <Button
        ref={yes}
        className="h-10 min-w-24 px-4"
        aria-label="Return to the command zone"
        {...anchor('commander.return')}
        aria-keyshortcuts="Y"
        onClick={say(true)}
      >
        Return
        <KeyHint>Y</KeyHint>
      </Button>
      <Button
        variant="outline"
        className="h-10 min-w-24 px-4"
        aria-label={noLabel}
        aria-keyshortcuts="N"
        onClick={say(false)}
      >
        {noLabel}
        <KeyHint>N</KeyHint>
      </Button>
    </PromptLayout>
  )
}
