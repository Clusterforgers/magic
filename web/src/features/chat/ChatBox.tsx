import { ChatLines } from './ChatLines'
import { Composer } from './Composer'

/** The chat of a table: the lines so far and the box to add one. It fills what holds it. */
export function ChatBox() {
  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <ChatLines />
      <Composer />
    </div>
  )
}
