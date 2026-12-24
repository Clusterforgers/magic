import type { BotLevel } from '@/net/api'

/** The levels a bot plays at, with what each means. */
export const BOT_LEVELS: readonly { level: BotLevel; short: string; label: string }[] = [
  { level: 'easy', short: 'Easy', label: 'Easy — random plays' },
  { level: 'normal', short: 'Normal', label: 'Normal — plays sensibly' },
  { level: 'hard', short: 'Hard', label: 'Hard — thinks ahead' },
  { level: 'very_hard', short: 'Very Hard', label: 'Very Hard — weighs what you might hold (slower)' },
]
