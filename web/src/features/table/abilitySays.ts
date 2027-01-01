/** What an ability on the stack does, without what set it off or what it cost: the words its chip in the strip has room for. */

/** Words a condition goes on with after a comma: "a red, white, or blue spell", "enters, attacks, or dies". */
const GOES_ON = /^(?:or|and|nor|and\/or)\b/iu

/** The rest of a name with a comma in it: "Avacyn, the Purifier". */
const TITLE = /^the (?!Ring )[A-Z]/u

/** What stands between a trigger's event and its effect: "if it was kicked, ". */
const PROVIDED = /^if [^.]*?, (?=\S)/iu

/** How an effect begins, where a comma could also stand inside the event ("transforms into Avacyn, the Purifier, it deals"). */
const EFFECT =
  /^(?:you|your|each|target|up to|any number|it|its|it's|that|those|they|the|this|these|another|other|all|creatures|players|for each|choose|create|draw|destroy|exile|return|put|deal|gain|lose|search|sacrifice|discard|mill|scry|surveil|counter|copy|cast|untap|tap|add|remove|look|reveal|double|attach|transform|proliferate|investigate|explore|manifest|amass|populate|regenerate|prevent|switch|shuffle|goad|fight|roll|flip|pay|move|exchange|gets?|have|note|incubate|discover|connive|venture|if|instead|as|until|at|when|whenever|starting|there|no|one|two|three|a|an|cloak|suspect|convert|bolster|support|adapt|learn|conjure|open|take|turn|repeat|unattach|distribute|spells|permanents|lands|activate|phase|detain|clash|forage|collect|endure|harness|airbend|earthbend|blight|behold|seek|empower|monstrosity|assemble|planeswalk|set|abandon|end|skip|begin|\S+ (?:deals?|gets?|gains?|becomes?|enters?|connives?|explores?|fights?|loses?|doesn't|can't|phases?))\b/iu

/** Where the effect of a trigger begins: after the first comma that does not stand inside the event. */
function afterEvent(text: string): string {
  let at = text.indexOf(', ')
  const first = at
  while (at >= 0) {
    const rest = text.slice(at + 2)
    if (!GOES_ON.test(rest) && !TITLE.test(rest) && EFFECT.test(rest)) return rest.replace(PROVIDED, '')
    at = text.indexOf(', ', at + 2)
  }
  return first < 0 ? text : text.slice(first + 2)
}

/**
 * The effect of the ability `text`: "Whenever another creature enters, you gain 1 life." is "you gain 1 life", "{T}:
 * Draw a card." is "draw a card". The words are the card's own; a text of another shape comes back whole.
 */
export function abilitySays(text: string): string {
  const plain = text
    .replace(/ ?\([^()]*\)/gu, '')
    .replace(/\s+/gu, ' ')
    .trim()
  // "Landfall — Whenever a land you control enters, …": the ability word says nothing of its own.
  const bare = plain.replace(/^[^.:"]{1,40} — (?=(?:When|Whenever|At)\b)/u, '')
  const cost = /^(?:[^".]*?): (?=\S)/u.exec(bare)
  const effect = /^(?:When|Whenever|At)\b/u.test(bare)
    ? afterEvent(bare)
    : cost === null
      ? bare
      : bare.slice(cost[0].length)
  // A capital is a name's or a sentence's: only the sentence's gives way, and only before a small word.
  const small = /^[A-Z][a-z']* [a-zX\d{+]/u.test(effect) && cost !== null
  return (small ? effect.charAt(0).toLowerCase() + effect.slice(1) : effect).replace(/\.$/u, '')
}

/** What `text` holds before `says`, its effect (`abilitySays`): the event or the cost. The whole text where it does not end in it. */
export function besides(text: string, says: string): string {
  const whole = text.trimEnd().replace(/\.$/u, '')
  if (says === '' || !whole.toLowerCase().endsWith(says.toLowerCase())) return text
  return whole
    .slice(0, whole.length - says.length)
    .trimEnd()
    .replace(/[,:]$/u, '')
}
