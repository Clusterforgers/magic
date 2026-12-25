/** Says that the server still judges `count` cards, which join the list on show; nothing when it judges none. */
export function JudgingNote({ count }: { count: number }) {
  if (count === 0) return null
  return (
    <p role="status" data-slot="judging" className="text-sm text-muted-foreground tabular-nums">
      {`Still checking ${count === 1 ? '1 more card' : `${count} more cards`}. Those that need your read join the list by themselves.`}
    </p>
  )
}
