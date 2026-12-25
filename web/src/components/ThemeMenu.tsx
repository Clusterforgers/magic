import {
  MonitorIcon,
  MoonIcon,
  SlidersHorizontalIcon,
  SunIcon,
  Volume1Icon,
  Volume2Icon,
  VolumeXIcon,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { setSoundChoice, SOUND_CHOICES, useSoundChoice } from '@/features/sound/soundChoice'
import type { SoundChoice } from '@/features/sound/soundChoice'
import { parseChoice, useTheme } from '@/hooks/useTheme'
import type { ThemeChoice, ThemeStore } from '@/hooks/useTheme'

const OPTIONS: ReadonlyArray<{ value: ThemeChoice; label: string; Icon: LucideIcon }> = [
  { value: 'light', label: 'Light', Icon: SunIcon },
  { value: 'dark', label: 'Dark', Icon: MoonIcon },
  { value: 'system', label: 'System', Icon: MonitorIcon },
]

const SOUND_ICONS: Record<SoundChoice, LucideIcon> = {
  all: Volume2Icon,
  calls: Volume1Icon,
  off: VolumeXIcon,
}

/** The theme and the table's sounds in the header, for a guest too: an icon button that opens both choices. */
export function ThemeMenu({ store }: { store?: ThemeStore }) {
  const { choice, setChoice } = useTheme(store)
  const sounds = useSoundChoice()
  const current = OPTIONS.find((option) => option.value === choice) ?? OPTIONS[2]
  if (current === undefined) return null
  return (
    <DropdownMenu>
      <Tooltip>
        <TooltipTrigger
          render={
            <DropdownMenuTrigger
              render={
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={`Theme and sounds: ${current.label}, ${sounds === 'off' ? 'silent' : 'with sounds'}`}
                />
              }
            />
          }
        >
          <SlidersHorizontalIcon aria-hidden="true" />
        </TooltipTrigger>
        <TooltipContent>Theme and sounds</TooltipContent>
      </Tooltip>
      <DropdownMenuContent align="end">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Theme</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={choice} onValueChange={(value) => setChoice(parseChoice(value))}>
            {OPTIONS.map(({ value, label, Icon }) => (
              <DropdownMenuRadioItem key={value} value={value} closeOnClick>
                <Icon aria-hidden="true" />
                {label}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuLabel>Sounds at the table</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={sounds}
            onValueChange={(value: SoundChoice) => setSoundChoice(value)}
          >
            {SOUND_CHOICES.map(({ value, label }) => {
              const Icon = SOUND_ICONS[value]
              return (
                <DropdownMenuRadioItem key={value} value={value} closeOnClick>
                  <Icon aria-hidden="true" />
                  {label}
                </DropdownMenuRadioItem>
              )
            })}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
