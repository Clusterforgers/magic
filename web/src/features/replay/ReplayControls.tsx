/** The controls of a replay: the transport, the speed, the seat it is seen from and the highlights. */
import {
  ChevronFirst,
  ChevronLast,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Pause,
  Play,
  SparklesIcon,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { cn } from '@/lib/utils'
import type { PlayerId, ReplayTurn } from '@/protocol/generated'
import { turnStep } from './outline'
import { SPEEDS } from './usePlayback'
import type { Playback, Speed } from './usePlayback'

interface TransportProps {
  playback: Playback
  turns: readonly ReplayTurn[]
  last: number
  /** Leaves the first and the last step to the two ends of the time line, where there is no room. */
  short?: boolean
}

interface StepButtonProps {
  label: string
  /** The key that does the same. */
  hotkey: string
  Icon: LucideIcon
  off: boolean
  onPress: () => void
}

function StepButton({ label, hotkey, Icon, off, onPress }: StepButtonProps) {
  return (
    <Button
      size="icon-sm"
      variant="ghost"
      aria-label={label}
      title={`${label} (${hotkey})`}
      disabled={off}
      onClick={onPress}
    >
      <Icon aria-hidden="true" />
    </Button>
  )
}

interface EndProps {
  index: number
  onStep: (step: number) => void
}

/** To the first step of the film. */
export function FirstStep({ index, onStep }: EndProps) {
  return (
    <StepButton
      label="First step"
      hotkey="Home"
      Icon={ChevronFirst}
      off={index === 0}
      onPress={() => onStep(0)}
    />
  )
}

/** To the last step of the film. */
export function LastStep({ index, last, onStep }: EndProps & { last: number }) {
  return (
    <StepButton
      label="Last step"
      hotkey="End"
      Icon={ChevronLast}
      off={index === last}
      onPress={() => onStep(last)}
    />
  )
}

/** First, a turn back, a step back, play, a step on, a turn on, last. */
export function Transport({ playback, turns, last, short = false }: TransportProps) {
  const { index, go } = playback
  const running = playback.show !== 'off'
  const step = (label: string, hotkey: string, Icon: LucideIcon, to: number, off: boolean): ReactNode => (
    <StepButton label={label} hotkey={hotkey} Icon={Icon} off={off} onPress={() => go(to)} />
  )
  const start = index === 0
  const end = index === last
  return (
    <div data-slot="replay-transport" className="flex shrink-0 items-center">
      {short ? null : <FirstStep index={index} onStep={go} />}
      {step('Turn back', 'Shift ←', ChevronsLeft, turnStep(turns, index, -1, last), start)}
      {step('Step back', '←', ChevronLeft, index - 1, start)}
      <Button
        size="icon"
        aria-label={running ? 'Pause' : 'Play'}
        title={`${running ? 'Pause' : 'Play'} (Space)`}
        data-slot="replay-play"
        disabled={end}
        onClick={playback.toggle}
      >
        {running ? <Pause aria-hidden="true" /> : <Play aria-hidden="true" />}
      </Button>
      {step('Step forward', '→', ChevronRight, index + 1, end)}
      {step('Turn forward', 'Shift →', ChevronsRight, turnStep(turns, index, 1, last), end)}
      {short ? null : <LastStep index={index} last={last} onStep={go} />}
    </div>
  )
}

const SPEED_TEXT: Record<Speed, string> = { 0.5: '½×', 1: '1×', 2: '2×', 4: '4×' }

export function SpeedSelect({ playback, className }: { playback: Playback; className?: string }) {
  return (
    <NativeSelect
      size="sm"
      aria-label="Speed"
      title="Speed (− and +)"
      className={cn('shrink-0 [&_select]:pr-7 [&_select]:pl-2 [&_svg]:right-2', className)}
      value={String(playback.speed)}
      onChange={(event) => {
        const speed = SPEEDS.find((one) => String(one) === event.target.value)
        if (speed !== undefined) playback.setSpeed(speed)
      }}
    >
      {SPEEDS.map((speed) => (
        <NativeSelectOption key={speed} value={String(speed)}>
          {SPEED_TEXT[speed]}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  )
}

interface SeatSelectProps {
  names: readonly string[]
  /** The viewer's own seat; null for none. */
  own: PlayerId | null
  value: PlayerId
  onSeat: (seat: PlayerId) => void
  /** Names alone, where there is no room for the words. */
  short?: boolean
  className?: string
}

export function SeatSelect({ names, own, value, onSeat, short = false, className }: SeatSelectProps) {
  return (
    <NativeSelect
      size="sm"
      className={cn('min-w-0 text-ellipsis', className)}
      aria-label="Seen from"
      data-slot="replay-seat"
      value={String(value)}
      aria-describedby="replay-status"
      onChange={(event) => onSeat(Number(event.target.value))}
    >
      {names.map((name, at) => (
        <NativeSelectOption key={at} value={String(at)}>
          {short ? name : `Seen from ${name}${own === at ? ' (you)' : ''}`}
        </NativeSelectOption>
      ))}
      <NativeSelectOption value={String(names.length)}>Hands hidden</NativeSelectOption>
    </NativeSelect>
  )
}

/** Plays the moments one after the other; the page's one gold button, for this is what most come to see. */
export function HighlightsButton({ playback, short = false }: { playback: Playback; short?: boolean }) {
  const on = playback.show === 'highlights'
  return (
    <Button
      size={short ? 'icon-sm' : 'sm'}
      data-slot="replay-highlights"
      aria-label={on ? 'Stop' : 'Highlights'}
      title={on ? 'Stop the highlights (H)' : 'Play only the best moments (H)'}
      className="shrink-0"
      onClick={playback.toggleHighlights}
    >
      {on ? <Pause aria-hidden="true" /> : <SparklesIcon aria-hidden="true" />}
      {short ? null : on ? 'Stop' : 'Highlights'}
    </Button>
  )
}
