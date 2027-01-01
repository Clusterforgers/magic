import { useId } from 'react'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { FREE_NEW_HANDS_WORDS } from '@/lib/houseRules'

interface FreeHandsSwitchProps {
  on: boolean
  disabled?: boolean
  onChange(on: boolean): void
}

/** One press for a table where new opening hands cost nothing, in words that need no "mulligan"; quick play and the create form share it. */
export function FreeHandsSwitch({ on, disabled = false, onChange }: FreeHandsSwitchProps) {
  const id = useId()
  return (
    <div data-slot="free-hands" className="flex items-center gap-3">
      <Switch
        id={id}
        checked={on}
        disabled={disabled}
        aria-labelledby={`${id}-label`}
        onCheckedChange={onChange}
      />
      <Label id={`${id}-label`} htmlFor={id}>
        {`${FREE_NEW_HANDS_WORDS}, any number`}
      </Label>
    </div>
  )
}
