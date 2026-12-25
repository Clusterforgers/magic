/**
 * Counts what React renders: the components each commit drew, by name. It takes the place of React's developer tools,
 * so it is imported before React's renderer is (`test-setup.ts`) and costs nothing while nobody counts.
 */

/** The parts of a React fiber the count reads. */
interface Fiber {
  child: Fiber | null
  sibling: Fiber | null
  alternate: Fiber | null
  flags: number
  subtreeFlags: number
  type: unknown
}

/** React's flag on a component that rendered in the commit. */
const PERFORMED_WORK = 1

/** The components one commit drew, each name with how often. */
export type Commit = Map<string, number>

let commits: Commit[] | null = null

/** The name of a component; null for an element of the page. */
function nameOf(type: unknown): string | null {
  if (typeof type === 'function') return type.name
  if (typeof type !== 'object' || type === null) return null
  const {
    displayName,
    render,
    type: inner,
  } = type as { displayName?: string; render?: unknown; type?: unknown }
  return displayName ?? nameOf(render ?? inner) ?? 'anonymous'
}

function walk(fiber: Fiber, drawn: Commit): void {
  for (let child = fiber.child; child !== null; child = child.sibling) {
    const before = child.alternate
    // A child the parent did not go through again is the same object as before, with the flags of an older commit.
    if ((child.flags & PERFORMED_WORK) !== 0) {
      const name = nameOf(child.type)
      if (name !== null) drawn.set(name, (drawn.get(name) ?? 0) + 1)
    }
    if (before === null || child.child !== before.child) walk(child, drawn)
  }
}

Object.assign(globalThis, {
  __REACT_DEVTOOLS_GLOBAL_HOOK__: {
    supportsFiber: true,
    inject: () => 1,
    checkDCE: () => undefined,
    onCommitFiberUnmount: () => undefined,
    onPostCommitFiberRoot: () => undefined,
    onCommitFiberRoot(_renderer: number, root: { current: Fiber }) {
      if (commits === null) return
      const drawn: Commit = new Map()
      if (root.current.child !== root.current.alternate?.child) walk(root.current, drawn)
      commits.push(drawn)
    },
  },
})

/** Runs `change` and returns what each commit it set off drew. */
export function commitsOf(change: () => void): Commit[] {
  const seen: Commit[] = []
  commits = seen
  try {
    change()
  } finally {
    commits = null
  }
  return seen
}

/** How many components `seen` drew in all, or how often those called `name`. */
export function drawnIn(seen: readonly Commit[], name?: string): number {
  return seen.reduce(
    (sum, commit) =>
      sum +
      (name === undefined
        ? [...commit.values()].reduce((all, one) => all + one, 0)
        : (commit.get(name) ?? 0)),
    0,
  )
}
