import type { Locator, Page } from '@playwright/test'

/** An object as the wire names it; a player reads what they need of it. */
export type Wire = Record<string, unknown> & { id: number; name: string }

/** The table as the page's seat sees it, folded from its own messages. */
export interface Seen {
  names: string[]
  /** The seat of this player; the first where it is left out. */
  me?: number
  foes: number[]
  shared: boolean
  objects: Map<number, Wire>
  turn: { number: number; active: number; step: string }
  combat: { attackers: unknown[] }
  stack: number
  players: unknown[] | undefined
}

/** A question as the server asked it. */
export interface Question {
  id: number
  kind: string
  options: Record<string, unknown>
}

export class Person {
  constructor(page: Page, table: Seen, touch: boolean)
  page: Page
  table: Seen
  touch: boolean
  object(id: number): Wire
  at(x: number, y: number): Promise<void>
  press(locator: Locator): Promise<boolean>
  css(selector: string): Promise<boolean>
  card(id: number): Locator
  current(): Promise<string | null>
  gone(id: number, ms?: number): Promise<boolean>
  look(kind: string): number
  button(...names: RegExp[]): Promise<boolean>
  anyhow(id: number): Promise<string>
  answer(question: Question): Promise<string>
}
