import { Button } from '@/components/ui/button'
import { useNewPageWaits } from '@/lib/newPage'

/** Says that a newer version waits for what is half done on this page, and gives it at once to who wants it. */
export function NewPageNote({ reload = () => location.reload() }: { reload?: () => void }) {
  if (!useNewPageWaits()) return null
  return (
    <div
      role="status"
      data-slot="new-page"
      className="fixed inset-x-2 top-2 z-[100] mx-auto flex w-fit items-center gap-2 rounded-lg border border-border-strong bg-popover py-1 pr-1 pl-3 text-sm text-popover-foreground shadow-lg"
    >
      <span>A new version is out. It loads once you have finished here.</span>
      <Button size="sm" variant="outline" className="shrink-0 pointer-coarse:h-11" onClick={reload}>
        Load now
      </Button>
    </div>
  )
}
