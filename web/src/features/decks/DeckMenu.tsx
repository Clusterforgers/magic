import { EllipsisIcon, FolderPlusIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import type { DecksApi, ExportFormat } from '@/net/decks'
import type { DeckListItem } from '@/protocol/generated'

const DOWNLOADS: ReadonlyArray<{ format: ExportFormat; label: string }> = [
  { format: 'text', label: 'Plain text' },
  { format: 'arena', label: 'MTG Arena' },
  { format: 'mtgo', label: 'MTG Online' },
]

/** A group a deck can join. */
export interface GroupChoice {
  id: string
  name: string
}

interface DeckMenuProps {
  deck: Pick<DeckListItem, 'id' | 'name'>
  api: DecksApi
  /** The groups and what changes the deck's place in them; absent while the account's groups are unknown. */
  grouping?: {
    groups: readonly GroupChoice[]
    /** The ids of the groups the deck sits in. */
    memberOf: readonly string[]
    /** The deck joins the group (`member`) or leaves it; its other groups stay. */
    onToggle(group: string, member: boolean): void
    /** Asks for a new group the deck joins. */
    onNewGroup(): void
  }
}

/**
 * What a deck's row offers beside Play, Edit and Delete: a checkbox for each group the deck can sit in (a toggle leaves
 * the menu open) and the three files the server writes as links, so the browser saves them under the server's name.
 */
export function DeckMenu({ deck, api, grouping }: DeckMenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant="ghost" size="icon-sm" aria-label={`More for ${deck.name}`} />}
      >
        <EllipsisIcon aria-hidden="true" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {grouping === undefined ? null : (
          <>
            <DropdownMenuGroup>
              <DropdownMenuLabel>Groups</DropdownMenuLabel>
              {grouping.groups.map((group) => (
                <DropdownMenuCheckboxItem
                  key={group.id}
                  checked={grouping.memberOf.includes(group.id)}
                  onCheckedChange={(checked: boolean) => grouping.onToggle(group.id, checked)}
                >
                  {group.name}
                </DropdownMenuCheckboxItem>
              ))}
              <DropdownMenuItem onClick={grouping.onNewGroup}>
                <FolderPlusIcon aria-hidden="true" className="size-4" />
                New group…
              </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
          </>
        )}
        <DropdownMenuGroup>
          <DropdownMenuLabel>Download as</DropdownMenuLabel>
          {DOWNLOADS.map(({ format, label }) => (
            <DropdownMenuItem
              key={format}
              nativeButton={false}
              render={<a href={api.exportUrl(deck.id, format)} download />}
            >
              {label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
