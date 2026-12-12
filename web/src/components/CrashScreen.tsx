import { Component, type ReactNode } from 'react'
import { Button } from '@/components/ui/button'

/** What a page shows instead of going blank when it fails to draw: a calm line and a way back. */
export function CrashScreen({ reload = () => location.reload() }: { reload?: () => void }) {
  return (
    <main
      role="alert"
      className="grid min-h-dvh place-content-center justify-items-center gap-3 p-6 text-center"
    >
      <h1 className="text-lg font-semibold">This page hit a snag</h1>
      <p className="text-sm text-muted-foreground">A game keeps running; reload to pick it up.</p>
      <Button onClick={reload}>Reload</Button>
    </main>
  )
}

/** Shows the crash screen in place of a tree that threw while rendering. */
export class CrashBoundary extends Component<{ children: ReactNode }, { failed?: boolean }> {
  override state: { failed?: boolean } = {}

  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true }
  }

  override render(): ReactNode {
    return this.state.failed ? <CrashScreen /> : this.props.children
  }
}
