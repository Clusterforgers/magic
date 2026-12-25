/** The key of what the stats pages read for the signed-in account; every part of it starts with this. */
export const statsKey = (account: string, ...part: string[]): string[] => ['stats', account, ...part]
