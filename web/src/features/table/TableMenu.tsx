import { anchor } from '@/features/learn/anchors'
import { setImageChoice, useImageChoice } from '@/features/cards/imageSetting'
import type { ImageChoice } from '@/features/cards/imageSetting'
import { MenuIcon } from 'lucide-react'
import { useContext, useState } from 'react'
import type { ReactNode } from 'react'
import type { PlayerId } from '@/protocol/generated'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { Switch } from '@/components/ui/switch'
import { parseChoice, useTheme } from '@/hooks/useTheme'
import type { ThemeChoice } from '@/hooks/useTheme'
import { setSoundChoice, SOUND_CHOICES, useSoundChoice } from '@/features/sound/soundChoice'
import { TableFeedback } from '@/features/feedback/TableFeedback'
import { usePlay } from '@/features/game/gameContext'
import { DeckListDialog, DeckListMenu } from './DeckListDialog'
import { hasMore } from './deckLists'
import { HandOrderMenu } from './HandOrderMenu'
import { LandsShownContext, setLandsShown } from './landPrefs'
import type { TableMode } from './layout'
import { canConcede } from './selectors'
import { CARD_SIGNS } from './cardSignsPart'
import { helpEntries } from './helpEntries'
import { setTextSize, TEXT_SIZES, useTextSize } from './textSize'
import { ShowHandSwitch } from './watching/ShowHandSwitch'

const THEMES: ReadonlyArray<{ value: ThemeChoice; label: string }> = [
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
  { value: 'system', label: 'System' },
]

const IMAGE_CHOICES: ReadonlyArray<{ value: ImageChoice; label: string }> = [
  { value: 'on', label: 'On' },
  { value: 'text', label: 'Text only' },
]

/** One setting of the menu; `inline` puts a short choice beside its title, so the whole menu fits a low window. */
function Section({
  title,
  inline = false,
  children,
}: {
  title: string
  inline?: boolean
  children: ReactNode
}) {
  return (
    <div
      role="group"
      aria-label={title}
      className={inline ? 'flex items-center justify-between gap-2' : 'grid gap-2'}
    >
      <p aria-hidden="true" className="text-xs font-medium text-muted-foreground">
        {title}
      </p>
      {children}
    </div>
  )
}

interface TableMenuProps {
  /** The mode on screen. */
  mode: TableMode
  /** The player chose a mode; it wins over the rule of the window and the seat count. */
  onMode: (mode: TableMode) => void
  /** True while an opponent has been picked by hand, so "Follow the turn" has something to undo. */
  pinnedFocus: boolean
  onFollow: () => void
  /** Ignored: the stop ladder and Full Control are in the controls dock at every size, never in this menu. */
  stops?: boolean
  /** Asks the table to put the question "Concede the game?" up. */
  onConcede: () => void
  open: boolean
  onOpenChange: (open: boolean) => void
  /** The top bar is low (a phone on its side): a smaller button. */
  compact?: boolean
  /** The help menu's entries stand here, where the bar has no room for its button. */
  help?: boolean
  /** A fight against a boss: boss mode is offered beside grid and focus. */
  bossFight?: boolean
}

const MODE_WORDS: Record<TableMode, string> = { boss: 'Boss', grid: 'Grid', focus: 'Focus' }

/**
 * The table menu at the right of the top bar: the layout (grid or focus, and following the turn), the sounds, the theme, the
 * text size of what is read (`textSize.ts`), the card images, the "Show lands" switch (`landPrefs.ts`), the order of the hand (on a phone its only place), the deck lists
 * the viewer may look through (`DeckListDialog`), Feedback and
 * Concede. A panel, not a list of commands, since it holds controls that keep their state.
 */
export function TableMenu({
  mode,
  onMode,
  pinnedFocus,
  onFollow,
  onConcede,
  open,
  onOpenChange,
  compact = false,
  help = false,
  bossFight = false,
}: TableMenuProps) {
  const modes: TableMode[] = bossFight ? ['boss', 'grid', 'focus'] : ['grid', 'focus']
  const { choice, setChoice } = useTheme()
  const concede = usePlay(canConcede)
  const plays = usePlay((state) => state.view?.spectator !== true)
  const images = useImageChoice()
  const sounds = useSoundChoice()
  const size = useTextSize()
  const landsShown = useContext(LandsShownContext)
  const hasLists = usePlay((state) => state.deckLists.some(hasMore))
  // The seat whose list the menu opened; the dialog outlives the menu, which closes as it opens.
  const [listed, setListed] = useState<PlayerId | null>(null)
  // Null until the first opening, which loads the dialog.
  const [signs, setSigns] = useState<boolean | null>(null)
  return (
    <>
      <Popover open={open} onOpenChange={onOpenChange}>
        <PopoverTrigger
          render={
            <Button
              variant="ghost"
              size={compact ? 'icon-sm' : 'icon'}
              aria-label="Table menu"
              {...anchor('table.menu')}
            />
          }
        >
          <MenuIcon aria-hidden="true" />
        </PopoverTrigger>
        <PopoverContent>
          <PopoverTitle className="sr-only">Table menu</PopoverTitle>
          <Section title="Layout">
            <div role="toolbar" aria-label="Table layout" className="flex flex-wrap items-center gap-2">
              <div className="inline-flex gap-0.5 rounded-lg bg-muted p-0.5">
                {modes.map((value) => (
                  <Button
                    key={value}
                    size="sm"
                    variant={mode === value ? 'default' : 'ghost'}
                    aria-pressed={mode === value}
                    onClick={() => onMode(value)}
                  >
                    {MODE_WORDS[value]}
                  </Button>
                ))}
              </div>
              {mode === 'focus' && pinnedFocus ? (
                <Button size="sm" variant="outline" onClick={onFollow}>
                  Follow the turn
                </Button>
              ) : null}
            </div>
          </Section>
          <Section title="Sounds" inline>
            <div className="inline-flex gap-0.5 rounded-lg bg-muted p-0.5">
              {SOUND_CHOICES.map(({ value, label }) => (
                <Button
                  key={value}
                  size="sm"
                  variant={sounds === value ? 'default' : 'ghost'}
                  aria-pressed={sounds === value}
                  onClick={() => setSoundChoice(value)}
                >
                  {label}
                </Button>
              ))}
            </div>
          </Section>
          <Section title="Theme" inline>
            <div className="inline-flex gap-0.5 rounded-lg bg-muted p-0.5">
              {THEMES.map(({ value, label }) => (
                <Button
                  key={value}
                  size="sm"
                  variant={choice === value ? 'default' : 'ghost'}
                  aria-pressed={choice === value}
                  onClick={() => setChoice(parseChoice(value))}
                >
                  {label}
                </Button>
              ))}
            </div>
          </Section>
          <Section title="Text size">
            <div className="inline-flex w-fit gap-0.5 rounded-lg bg-muted p-0.5">
              {TEXT_SIZES.map(({ value, label }) => (
                <Button
                  key={value}
                  size="sm"
                  variant={size === value ? 'default' : 'ghost'}
                  aria-pressed={size === value}
                  onClick={() => setTextSize(value)}
                >
                  {label}
                </Button>
              ))}
            </div>
            <p className="text-xs text-muted-foreground">Of the card preview, the side panel and the log.</p>
          </Section>
          <Section title="Card images" inline>
            <div className="inline-flex gap-0.5 rounded-lg bg-muted p-0.5">
              {IMAGE_CHOICES.map(({ value, label }) => (
                <Button
                  key={value}
                  size="sm"
                  variant={images === value ? 'default' : 'ghost'}
                  aria-pressed={images === value}
                  onClick={() => setImageChoice(value)}
                >
                  {label}
                </Button>
              ))}
            </div>
          </Section>
          <Section title="Lands">
            <label className="flex items-start gap-2 text-sm">
              <Switch
                data-slot="show-lands"
                checked={landsShown}
                onCheckedChange={setLandsShown}
                aria-label="Show lands"
                className="mt-0.5"
              />
              <span className="grid gap-0.5">
                <span aria-hidden="true">Show lands</span>
                <span className="text-xs text-muted-foreground">Off folds them into a chip on each pod.</span>
              </span>
            </label>
          </Section>
          {plays ? (
            <Section title="Spectators">
              <ShowHandSwitch />
            </Section>
          ) : null}
          <Section title="Hand order">
            <HandOrderMenu />
          </Section>
          {hasLists ? (
            <Section title="Decks">
              <DeckListMenu
                onPick={(seat) => {
                  onOpenChange(false)
                  setListed(seat)
                }}
              />
            </Section>
          ) : null}
          <TableFeedback onOpen={() => onOpenChange(false)} />
          {help ? (
            <Section title="Help">
              <div className="flex flex-wrap gap-2">
                {helpEntries(() => setSigns(true)).map(({ label, Icon, open: show }) => (
                  <Button
                    key={label}
                    size="sm"
                    variant="outline"
                    onClick={() => {
                      onOpenChange(false)
                      show()
                    }}
                  >
                    <Icon aria-hidden="true" />
                    {label}
                  </Button>
                ))}
              </div>
            </Section>
          ) : null}
          {concede ? (
            <Button
              variant="outline"
              className="justify-start text-destructive"
              aria-haspopup="dialog"
              onClick={onConcede}
            >
              Concede
            </Button>
          ) : null}
        </PopoverContent>
      </Popover>
      {signs === null ? null : <CARD_SIGNS.Part open={signs} onOpenChange={setSigns} />}
      {listed === null ? null : (
        <DeckListDialog
          seat={listed}
          open
          onOpenChange={(next) => {
            if (!next) setListed(null)
          }}
        />
      )}
    </>
  )
}
