import { useId } from 'react'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import { isMuted, setMuted, setTalkPrefs, useTalkPrefs } from '@/play/talkPrefs'
import type { TalkPrefs } from '@/play/talkPrefs'
import { personHint, PersonMark } from './PersonMark'
import { usePeople } from './usePeople'

const SWITCHES: ReadonlyArray<{ key: 'spectators' | 'reactions' | 'bubbles'; label: string }> = [
  { key: 'spectators', label: "Show spectators' messages and reactions" },
  { key: 'reactions', label: 'Show reactions at the table' },
  { key: 'bubbles', label: 'Show new messages at the table' },
]

const GIFS: ReadonlyArray<{ value: TalkPrefs['gifs']; label: string }> = [
  { value: 'show', label: 'Show' },
  { value: 'press', label: 'On press' },
  { value: 'never', label: 'Hide' },
]

const ROW = 'flex min-h-8 items-center justify-between gap-3 text-sm pointer-coarse:min-h-11'

/** The switches of the talk, kept in this browser; the one of the GIFs where the server has them (`offered`). */
export function TalkSwitches({ offered = false }: { offered?: boolean }) {
  const prefs = useTalkPrefs()
  return (
    <>
      {SWITCHES.map(({ key, label }) => (
        <label key={key} className={ROW}>
          <span>{label}</span>
          <Switch checked={prefs[key]} onCheckedChange={(on) => setTalkPrefs({ [key]: on })} />
        </label>
      ))}
      {offered ? (
        <div role="group" aria-label="GIFs" className={ROW}>
          <span aria-hidden="true">GIFs</span>
          <span className="inline-flex gap-0.5 rounded-lg bg-muted p-0.5">
            {GIFS.map(({ value, label }) => (
              <Button
                key={value}
                size="sm"
                variant={prefs.gifs === value ? 'default' : 'ghost'}
                aria-pressed={prefs.gifs === value}
                onClick={() => setTalkPrefs({ gifs: value })}
              >
                {label}
              </Button>
            ))}
          </span>
        </div>
      ) : null}
    </>
  )
}

/** One name with the switch that mutes it. */
function MuteRow({ name, muted, children }: { name: string; muted: boolean; children: React.ReactNode }) {
  const id = useId()
  return (
    <div className={ROW}>
      <span id={id} className="flex min-w-0 items-center gap-2">
        {children}
      </span>
      <button
        type="button"
        aria-pressed={muted}
        aria-label={`Mute ${name}`}
        title={muted ? `Hear ${name} again` : `Hide what ${name} says`}
        onClick={() => setMuted(name, !muted)}
        className="h-8 shrink-0 rounded-md border px-3 text-sm outline-primary hover:bg-muted focus-visible:outline-2 aria-pressed:border-primary aria-pressed:bg-primary/15 pointer-coarse:h-11"
      >
        {muted ? 'Muted' : 'Mute'}
      </button>
    </div>
  )
}

/** Everybody at the table with a button that mutes them, and the muted who are not here. */
export function TalkPeople() {
  const prefs = useTalkPrefs()
  const people = usePeople()
  const here = new Set(people.map((person) => person.name.toLowerCase()))
  return (
    <>
      {people.map((person, index) => (
        <MuteRow key={index} name={person.name} muted={isMuted(prefs, person.name)}>
          <PersonMark person={person} />
          <span className="truncate">{person.name}</span>
          <span className="shrink-0 text-xs text-muted-foreground">{personHint(person, people)}</span>
        </MuteRow>
      ))}
      <MutedNames skip={here} />
    </>
  )
}

/** The muted names but those in `skip`, each to be heard again. */
export function MutedNames({ skip }: { skip?: ReadonlySet<string> }) {
  const { muted } = useTalkPrefs()
  return muted
    .filter((name) => skip?.has(name) !== true)
    .map((name) => (
      <MuteRow key={name} name={name} muted>
        <span className="truncate">{name}</span>
      </MuteRow>
    ))
}

/** What the smiley of the table opens as its settings: the switches and the people. */
export function TalkMenu({ offered }: { offered: boolean }) {
  return (
    <>
      <TalkSwitches offered={offered} />
      <TalkPeople />
    </>
  )
}

/** The "Chat" section of the settings page. */
export function TalkSettings() {
  return (
    <section className="grid gap-2" aria-labelledby="chat-heading">
      <h2 id="chat-heading" className="text-lg font-semibold">
        Chat
      </h2>
      <p className="text-sm text-muted-foreground">
        Kept in this browser. Nobody is told what you hide or whom you mute.
      </p>
      <TalkSwitches />
      <MutedNames />
    </section>
  )
}
