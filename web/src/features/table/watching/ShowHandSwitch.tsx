import { Switch } from '@/components/ui/switch'
import { useGame, usePlay } from '@/features/game/gameContext'

/** The player's switch "Spectators see my hand", for this game: in the lobby, at the eye and in the table menu. */
export function ShowHandSwitch() {
  const { session } = useGame()
  const hidden = usePlay((state) => state.handHidden)
  return (
    <label className="flex items-start gap-2 text-sm">
      <Switch
        data-slot="show-hand"
        checked={!hidden}
        onCheckedChange={(shown) => session.hideHand(!shown)}
        aria-label="Spectators see my hand"
        className="mt-0.5"
      />
      <span className="grid gap-0.5">
        <span aria-hidden="true">Spectators see my hand</span>
        <span className="text-xs text-muted-foreground">
          {hidden ? 'They see card backs in this game.' : 'Off, they see card backs in this game.'}
        </span>
      </span>
    </label>
  )
}
