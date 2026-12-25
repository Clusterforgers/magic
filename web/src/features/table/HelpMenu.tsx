import { anchor } from '@/features/learn/anchors'
import { CircleHelpIcon } from 'lucide-react'
import { useContext, useState } from 'react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { CardSigns } from './CardSigns'
import { helpEntries } from './helpEntries'
import { TableOptionsContext } from './tableOptions'

/** The help button of the top bar: the signs on the cards, the rules lexicon and the table tour. */
export function HelpMenu({ compact = false }: { compact?: boolean }) {
  const [signs, setSigns] = useState(false)
  const { help } = useContext(TableOptionsContext)
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <Button
              data-slot="help-menu"
              {...anchor('help.menu')}
              variant="ghost"
              size={compact ? 'icon-sm' : 'icon'}
              title="Help"
              aria-label="Help"
            />
          }
        >
          <CircleHelpIcon aria-hidden="true" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {help}
          {helpEntries(() => setSigns(true)).map(({ label, Icon, open, anchor: at }) => (
            <DropdownMenuItem key={label} {...(at === undefined ? {} : anchor(at))} onClick={open}>
              <Icon aria-hidden="true" />
              {label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <CardSigns open={signs} onOpenChange={setSigns} />
    </>
  )
}
