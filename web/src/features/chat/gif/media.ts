/** Where the pictures of the GIF service lie: a line of the chat shows a picture from there and from nowhere else. */
import type { ChatGif, FavouriteGif } from '@/protocol/generated'

/** Where its pictures lie; the server takes no address off this list (`talk/gif.rs`). */
export const MEDIA = ['https://static.klipy.com/'] as const

/** The longest text a picture's address or name may have (`MAX_GIF_TEXT`). */
export const MOST_TEXT = 300

/** The longest side a picture may have (`MAX_GIF_SIDE`). */
const MOST_PX = 4096

/** Whether `url` is a picture on a media host of the service and carries nothing else. */
export function isMedia(url: string): boolean {
  const host = MEDIA.find((media) => url.startsWith(media))
  return (
    host !== undefined &&
    url.length <= MOST_TEXT &&
    /^(?!\/|.*(?:\.\.|\/\/))[\w./-]+\.(?:gif|webp)$/.test(url.slice(host.length))
  )
}

/** Whether `value` is a width or a height a picture may have. */
export const isSide = (value: unknown): value is number =>
  Number.isInteger(value) && Number(value) >= 1 && Number(value) <= MOST_PX

/** Reads a kept GIF, from the server or this browser's storage; null when it is none this page would show. */
export function readKept(value: unknown): FavouriteGif | null {
  const { gif, small } = (value ?? {}) as Partial<Record<keyof FavouriteGif, unknown>>
  const { id, url, width, height, title } = (gif ?? {}) as Partial<Record<keyof ChatGif, unknown>>
  if (typeof id !== 'string' || id === '' || typeof title !== 'string') return null
  if (typeof url !== 'string' || !isMedia(url) || !isSide(width) || !isSide(height)) return null
  return {
    gif: { id, url, width, height, title },
    ...(typeof small === 'string' && isMedia(small) ? { small } : {}),
  }
}
