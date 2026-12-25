import type { Page } from '@playwright/test'

/** The account of one play: what it answers for a call, or null for what the real server answers. */
export interface World {
  answer(method: string, path: string, body: unknown): [status: number, body: unknown] | null
}

export function account(options?: { signedIn?: boolean }): World

export function answerFrom(page: Page, world: World): Promise<void>
