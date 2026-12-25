import { anchor } from '@/features/learn/anchors'
import { BookOpenIcon, CircleHelpIcon, RouteIcon, TagsIcon } from 'lucide-react'
import { useContext, useState } from 'react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { CardSigns } from './CardSigns'
import { showLexicon } from './lexicon/lexiconStore'
import { TableOptionsContext } from './tableOptions'
import { startTour } from './tour/tourStore'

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
          <DropdownMenuItem onClick={() => setSigns(true)}>
            <TagsIcon aria-hidden="true" />
            Signs on the cards
          </DropdownMenuItem>
          <DropdownMenuItem {...anchor('help.lexicon')} onClick={() => showLexicon()}>
            <BookOpenIcon aria-hidden="true" />
            Rules lexicon
          </DropdownMenuItem>
          <DropdownMenuItem onClick={startTour}>
            <RouteIcon aria-hidden="true" />
            Table tour
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <CardSigns open={signs} onOpenChange={setSigns} />
    </>
  )
}
