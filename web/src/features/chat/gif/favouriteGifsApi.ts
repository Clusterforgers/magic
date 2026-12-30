/**
 * The favourite-GIF endpoints of `mtg-server` (docs/server.md, Favourite GIFs): list what the account keeps, keep a GIF
 * and take it away. Every failure is a `DeckError` with a stable code, as with the favourite precons.
 */
import { readKept } from './media'
import type { FavouriteGif } from '@/protocol/generated'
import { isRecord } from '@/net/check'
import { callFavourites } from '@/net/favourites'
import type { FavouritesOptions } from '@/net/favourites'

/** The favourite-GIF calls; each rejects with a `DeckError`. */
export interface FavouriteGifsApi {
  /** `GET /api/favourites/gifs`: what the account keeps, the newest first. */
  list(): Promise<FavouriteGif[]>
  /** `PUT /api/favourites/gifs`: keeps the GIF; resolves when it was kept already. */
  keep(gif: FavouriteGif): Promise<void>
  /** `DELETE /api/favourites/gifs/{id}`: takes the GIF away; resolves when it was not kept. */
  takeAway(id: string): Promise<void>
}

/** Builds the client; call it once, or use the shared `favouriteGifsApi`. */
export function createFavouriteGifsApi(options: FavouritesOptions = {}): FavouriteGifsApi {
  const route = '/api/favourites/gifs'
  return {
    list: () =>
      callFavourites(
        options,
        route,
        (body) =>
          isRecord(body) && Array.isArray(body.gifs)
            ? body.gifs.map(readKept).filter((gif) => gif !== null)
            : null,
        {},
      ),
    keep: async (gif) => {
      await callFavourites(options, route, () => true, {
        method: 'PUT',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(gif),
      })
    },
    takeAway: async (id) => {
      await callFavourites(options, `${route}/${encodeURIComponent(id)}`, () => true, { method: 'DELETE' })
    },
  }
}

/** The client for the page origin, using the global `fetch`. */
export const favouriteGifsApi: FavouriteGifsApi = createFavouriteGifsApi()
