/** A message of the server, read off its frame with objects alike written out. */
export function readFrame(text: string | Buffer): { type: string } & Record<string, unknown>
