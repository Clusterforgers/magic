import { X } from 'lucide-react'
import {
  DropdownMenuCheckboxItem,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import { useGame, usePlay } from '@/features/game/gameContext'
import { resetDefaultStops, saveDefaultStops, useFlowPrefs } from '@/play/flowPrefs'
import { defaultStopsWords } from './stopModel'

const PAY_SETTLED = 'Pay for me when nothing I hold needs the mana'
const PAY_SETTLED_HINT =
  'Still asks where paying one way leaves no mana for a card or ability you have, or uses up a permanent.'
const SKIP_IDLE = 'Skip stops with nothing new to do'
const SKIP_IDLE_HINT =
  'Your second main phase too, if nothing happened since the first. A stop for one turn still asks.'

/**
 * The pace settings at the foot of the Full Control menu: "End my turn by hand" (the server holds the seat at its own
 * end step until it ends the turn), the decisions the server answers for the seat outside Full Control (its triggers in
 * timestamp order, combat damage lethal in order, every mana payment with no real choice, and with the switch under it every payment but one of the last life), smart stops (a step where a permanent of the seat can act is a
 * window), pinned stops passed for where there is nothing new to do, the sound cues (kept in this browser, `features/sound`), the abilities it always yields to (a click takes one back), and the pinned stops saved as the default of
 * every new game, with a reset. The end-turn setting, the auto choices and the default stops are kept in this browser
 * (or on the account, `play/flowPrefs`) and applied when a game is joined.
 */
export function FlowMenuItems() {
  const { session } = useGame()
  const prefs = useFlowPrefs()
  const stops = usePlay((state) => state.stops)
  const byHand = usePlay((state) => state.endTurnByHand)
  const auto = usePlay((state) => state.autoChoices)
  const yields = usePlay((state) => state.autoYields)
  const online = usePlay((state) => state.status === 'open')
  const pinned = stops.filter((stop) => stop.keep)
  return (
    <>
      <DropdownMenuSeparator />
      <DropdownMenuCheckboxItem
        data-slot="end-turn-by-hand"
        checked={byHand}
        disabled={!online}
        onCheckedChange={(on) => session.setEndTurnByHand(on)}
      >
        End my turn by hand
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        data-slot="auto-order-triggers"
        checked={auto.order_triggers}
        disabled={!online}
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, order_triggers: on })}
      >
        Order my triggers by timestamp
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        data-slot="auto-assign-damage"
        checked={auto.assign_damage}
        disabled={!online}
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, assign_damage: on })}
      >
        Assign combat damage for me
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        data-slot="smart-stops"
        checked={auto.smart_stops}
        disabled={!online}
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, smart_stops: on })}
      >
        Stop where my permanents can act
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        data-slot="skip-idle"
        checked={auto.skip_idle === true}
        disabled={!online}
        aria-labelledby="skip-idle-name"
        aria-describedby="skip-idle-hint"
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, skip_idle: on })}
      >
        <span className="flex min-w-0 flex-col">
          <span id="skip-idle-name">{SKIP_IDLE}</span>
          <span id="skip-idle-hint" className="max-w-64 text-xs text-muted-foreground">
            {SKIP_IDLE_HINT}
          </span>
        </span>
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        data-slot="auto-pay"
        checked={auto.auto_pay === true}
        disabled={!online}
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, auto_pay: on })}
      >
        Always pay for me
      </DropdownMenuCheckboxItem>
      {/* Under "Always pay for me" and only with it: the payments it asks about, never one of the last life. */}
      <DropdownMenuCheckboxItem
        data-slot="auto-pay-all"
        className="pl-6"
        checked={auto.auto_pay === true && auto.auto_pay_all === true}
        disabled={!online || auto.auto_pay !== true}
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, auto_pay_all: on })}
      >
        Even with life, sacrifices and other costs
      </DropdownMenuCheckboxItem>
      {/* Reads the hand, so the server waits as long as a person takes before it pays (docs/server.md). */}
      <DropdownMenuCheckboxItem
        data-slot="pay-settled"
        checked={auto.auto_pay !== true && auto.show_payment !== true && auto.pay_settled === true}
        disabled={!online || auto.auto_pay === true || auto.show_payment === true}
        aria-labelledby="pay-settled-name"
        aria-describedby="pay-settled-hint"
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, pay_settled: on })}
      >
        <span className="flex min-w-0 flex-col">
          <span id="pay-settled-name">{PAY_SETTLED}</span>
          <span id="pay-settled-hint" className="max-w-64 text-xs text-muted-foreground">
            {PAY_SETTLED_HINT}
          </span>
        </span>
      </DropdownMenuCheckboxItem>
      {/* A payment only one kind of land can make is made at once; "Always pay for me" pays it either way. */}
      <DropdownMenuCheckboxItem
        data-slot="show-payment"
        checked={auto.auto_pay !== true && auto.show_payment === true}
        disabled={!online || auto.auto_pay === true}
        onCheckedChange={(on) => session.setAutoChoices({ ...auto, show_payment: on })}
      >
        Always show the payment
      </DropdownMenuCheckboxItem>
      {yields.length === 0 ? null : (
        <>
          <DropdownMenuSeparator />
          <DropdownMenuGroup>
            <DropdownMenuLabel data-slot="auto-yields">Always yielding to</DropdownMenuLabel>
            {yields.map((ability) => (
              <DropdownMenuItem
                key={`${ability.name}\n${ability.text}`}
                data-slot="clear-auto-yield"
                disabled={!online}
                title={ability.text === '' ? undefined : ability.text}
                aria-label={`Stop yielding to ${ability.name}${ability.text === '' ? '' : `: ${ability.text}`}`}
                onClick={() => session.clearAutoYield(ability)}
              >
                <span className="min-w-0 flex-1 truncate">{ability.name}</span>
                <X aria-hidden="true" className="text-muted-foreground" />
              </DropdownMenuItem>
            ))}
          </DropdownMenuGroup>
        </>
      )}
      <DropdownMenuSeparator />
      <DropdownMenuGroup>
        <DropdownMenuLabel data-slot="default-stops">
          {defaultStopsWords(prefs.defaultStops.length)}
        </DropdownMenuLabel>
        <DropdownMenuItem
          data-slot="save-default-stops"
          disabled={pinned.length === 0}
          onClick={() => saveDefaultStops(pinned)}
        >
          Save pinned stops as default
        </DropdownMenuItem>
        <DropdownMenuItem
          data-slot="reset-default-stops"
          disabled={prefs.defaultStops.length === 0}
          onClick={resetDefaultStops}
        >
          Reset default stops
        </DropdownMenuItem>
      </DropdownMenuGroup>
    </>
  )
}
