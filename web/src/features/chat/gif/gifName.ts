import type { ChatGif } from '@/protocol/generated'

/** What a GIF is called: its title, or "GIF" for one without. */
export const gifName = ({ title }: ChatGif): string => (title.trim() === '' ? 'GIF' : title)
