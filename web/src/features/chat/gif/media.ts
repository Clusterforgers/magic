/** Where the pictures of the GIF service lie: a line of the chat shows a picture from there and from nowhere else. */

/** Where its pictures lie; the server takes no address off this list (`talk/gif.rs`). */
export const MEDIA = ['https://static.klipy.com/'] as const

/** The longest text a picture's address or name may have (`MAX_GIF_TEXT`). */
export const MOST_TEXT = 300

/** Whether `url` is a picture on a media host of the service and carries nothing else. */
export function isMedia(url: string): boolean {
  const host = MEDIA.find((media) => url.startsWith(media))
  return (
    host !== undefined &&
    url.length <= MOST_TEXT &&
    /^(?!\/|.*(?:\.\.|\/\/))[\w./-]+\.(?:gif|webp)$/.test(url.slice(host.length))
  )
}
