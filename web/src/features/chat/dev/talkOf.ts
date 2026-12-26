/** Reads `?talk=` of the development pages: the names of `talkScene.ts` joined by dots. */
export function talkOf(value: unknown): string | undefined {
  return typeof value === 'string' && /^[a-z.]+$/.test(value) ? value : undefined
}
