import { getRouteApi } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { PageShell } from '@/components/PageShell'
import { Button } from '@/components/ui/button'
import { dealTable, linkOf, listFlows } from './dealTable'
import type { Flow } from './dealTable'

const route = getRouteApi('/dev/deal')

const EXAMPLE = `{
  "seats": [
    { "hand": ["Lightning Bolt"], "battlefield": ["Mountain*3"] },
    { "by": "passes", "battlefield": ["Grizzly Bears"] }
  ]
}`

/** `/dev/deal`: deals a real game from a named flow or a description and opens a seat of it (docs/testing.md, Dev table). */
export function DevDealRoute() {
  const { flow, seat } = route.useSearch()
  const [flows, setFlows] = useState<readonly Flow[]>([])
  const [text, setText] = useState(EXAMPLE)
  const [problem, setProblem] = useState<string | null>(null)

  const deal = (table: unknown): void => {
    dealTable(table).then(
      (dealt) => window.location.assign(linkOf(dealt, seat)),
      (error: Error) => setProblem(error.message),
    )
  }
  useEffect(() => {
    if (flow === undefined) listFlows().then(setFlows, (error: Error) => setProblem(error.message))
    else
      dealTable({ flow }).then(
        (dealt) => window.location.replace(linkOf(dealt, seat)),
        (error: Error) => setProblem(error.message),
      )
  }, [flow, seat])

  const describe = (): void => {
    try {
      deal(JSON.parse(text))
    } catch (error) {
      setProblem(String(error))
    }
  }
  return (
    <PageShell>
      <h1 className="font-display text-display">Deal a table</h1>
      {problem === null ? null : <p role="alert">{problem}</p>}
      <textarea
        aria-label="Table"
        className="min-h-48 w-full rounded-lg border p-3 font-mono text-sm"
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      <Button onClick={describe}>Deal this table</Button>
      <ul className="grid gap-2">
        {flows.map((entry) => (
          <li key={entry.id}>
            <Button variant="outline" onClick={() => deal({ flow: entry.id })}>
              {entry.id}
            </Button>{' '}
            {entry.play}
          </li>
        ))}
      </ul>
    </PageShell>
  )
}
