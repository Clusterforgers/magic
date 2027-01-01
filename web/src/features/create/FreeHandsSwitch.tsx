import { useId } from 'react'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'

interface FreeHandsSwitchProps {
  on: boolean
  disabled?: boolean
  onChange(on: boolean): void
}

/** One press for a table where new opening hands cost nothing, in words that need no "mulligan"; quick play and the create form share it. */
export function FreeHandsSwitch({ on, disabled = false, onChange }: FreeHandsSwitchProps) {
  const id = useId()
  return (
    <div data-slot="free-hands" className="flex items-start gap-3">
      <Switch
        id={id}
        className="mt-1"
        checked={on}
        disabled={disabled}
        aria-labelledby={`${id}-label`}
        aria-describedby={`${id}-help`}
        onCheckedChange={onChange}
      />
      <div className="grid">
        <Label id={`${id}-label`} htmlFor={id}>
          Free new opening hands
        </Label>
        <p id={`${id}-help`} className="text-xs text-muted-foreground">
          Not happy with your first cards? Draw new ones as often as you like.
        </p>
      </div>
    </div>
  )
}
