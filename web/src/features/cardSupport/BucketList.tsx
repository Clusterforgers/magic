import { cn } from '@/lib/utils'
import type { SupportBucket } from '@/protocol/generated'
import { BANDS, cardsIn } from './bands'
import type { Band } from './bands'
import { BandWord } from './BandWord'
import { count, percent } from './model'

/** "top 100" as "Top 100", "all ranked" as "All ranked". */
const label = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1)

/** The cards of `band` in `bucket`; null where a snapshot of an older release did not count them. */
function inBucket(band: Band, bucket: SupportBucket): number | null {
  if (bucket.states !== null) return cardsIn(band, bucket.states)
  if (band.key === 'verified') return bucket.verified
  return band.key === 'byHand' ? bucket.cards - bucket.automatic : null
}

/** The share of every group among the most played cards (EDHREC rank): a bar per bucket with the four shares under it. */
export function BucketList({ buckets }: { buckets: readonly SupportBucket[] }) {
  if (buckets.length === 0) return null
  return (
    <section aria-labelledby="buckets-title" className="surface grid content-start gap-3 p-4 sm:p-6">
      <div className="grid gap-1">
        <h2 id="buckets-title" className="text-lg font-semibold tracking-tight">
          By popularity
        </h2>
        <p className="text-sm text-muted-foreground">The most played cards first, by EDHREC rank.</p>
      </div>
      <p aria-hidden="true" className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
        {BANDS.map((band) => (
          <BandWord key={band.key} band={band} />
        ))}
      </p>
      <ul className="grid gap-3">
        {buckets.map((bucket) => (
          <li key={bucket.label} data-bucket={bucket.label} className="grid gap-1 text-sm">
            <div className="flex items-baseline justify-between gap-2">
              <span>{label(bucket.label)}</span>
              <span className="text-xs text-muted-foreground tabular-nums">{`${count(bucket.cards)} cards`}</span>
            </div>
            <span aria-hidden="true" className="flex h-2 gap-0.5 overflow-hidden rounded-full bg-muted">
              {BANDS.map((band) => {
                const cards = inBucket(band, bucket)
                return cards ? (
                  <span
                    key={band.key}
                    className={cn('h-full', band.fill)}
                    style={{ width: `${(cards / Math.max(1, bucket.cards)) * 100}%` }}
                  />
                ) : null
              })}
            </span>
            <dl className="grid grid-cols-4 text-xs tabular-nums">
              {BANDS.map((band) => {
                const cards = inBucket(band, bucket)
                return (
                  <div key={band.key} title={band.word} className="flex items-center gap-1">
                    <dt>
                      <span aria-hidden="true" className={cn('block size-2 rounded-[2px]', band.fill)} />
                      <span className="sr-only">{band.word}</span>
                    </dt>
                    <dd>{cards === null ? '–' : percent(cards, bucket.cards)}</dd>
                  </div>
                )
              })}
            </dl>
          </li>
        ))}
      </ul>
    </section>
  )
}
