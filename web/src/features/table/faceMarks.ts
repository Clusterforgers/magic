/**
 * What a text face draws (pure): the lines of its parts, and its marks as words or signs, so that every mark it draws
 * stands whole. The parts give way first (`faceRoom`), then the marks turn from words into signs, then the counters are
 * folded (`counterMarks`) and what stands last is left to the preview.
 */
import { marksFrom } from './attachMarks'
import type { Attach } from './attachMarks'
import type { CounterChip, StatusChip } from './cardModel'
import { counterBoxes, counterMarks } from './counterMarks'
import type { CounterMark } from './counterMarks'
import { toldOnce } from './doing'
import type { Doing } from './doing'
import { doingBoxes, doingMarks } from './DoingMarks'
import type { DoingMark } from './DoingMarks'
import { faceRoom, rowsOf } from './faceRoom'
import type { FaceRoom, FaceWants, MarkBox } from './faceRoom'
import { layoutWords, markPx } from './markLayout'
import { signPx, statusGlyph } from './narrowMarks'
import type { Doors } from './rooms'

/** The state a face has to tell, in the order its marks stand. */
export interface FaceState {
  chips: readonly StatusChip[]
  doings: readonly Doing[]
  counters: readonly CounterChip[]
  /** What it is attached to, by name. */
  host?: string | undefined
  /** Who protects it, by name. */
  protector?: string | undefined
  attaches: readonly Attach[]
  doors?: Doors | undefined
  paired: boolean
  unattached: boolean
  revealed: boolean
  /** The first words of a note. */
  note?: string | undefined
  /** Who checked its rules, in a word. */
  read?: string | undefined
}

/** The marks after the counters: what the card hangs on and carries, then what the table and its rules say. */
export type LaterMark =
  'host' | 'protector' | 'grants' | 'doors' | 'paired' | 'unattached' | 'revealed' | 'note' | 'read'

/** A state of the card and whether its sign stands for its word. */
export interface FaceChip {
  chip: StatusChip
  sign: boolean
}

/** What a face draws. */
export interface FaceMarks extends FaceRoom {
  /** The states that have a place: all of them on any face but the smallest. */
  chips: readonly FaceChip[]
  doings: readonly DoingMark[]
  counters: readonly CounterMark[]
  /** The marks after the counters that have a place, each in words or as its sign. */
  later: ReadonlyMap<LaterMark, 'words' | 'sign'>
  /** The lines of "On Grizzly Bears" and "Protected by Bo", each whole words. */
  hostLines: readonly string[]
  protectorLines: readonly string[]
  /** What the attachments give that no other mark says, and the rows for it: 0 where they are only counted. */
  attaches: readonly Attach[]
  grantRows: number
}

/** The box of a face: its parts, the width of a row of marks and their text size. */
export interface FaceBox {
  parts: Omit<FaceWants, 'rows' | 'least'>
  span: number
  fontPx: number
  /** A face too narrow for words (`NARROW_PX`): its marks are signs. */
  narrow: boolean
}

// An icon of a mark with the gap after it, the padding of a sign, and the widest sign of the attachments ("⛓12").
const ICON_PX = 14
const SIGN_PX = 20
const COUNT_PX = 32
// What the word of who checked the rules has around it beyond a mark: its icon and a wider padding.
const READ_PX = 18
// The most lines for what the card is doing, and those that what its attachments give asks for where not all has room.
const DOING_LINES = 3
const GRANT_LINES = 3
// The least room a counter needs beside other marks.
const LEAST_COUNTER_PX = 44

const linesIn = (boxes: readonly MarkBox[]): number => boxes.reduce((sum, { lines = 1 }) => sum + lines, 0)

interface Later {
  kind: LaterMark
  words: readonly MarkBox[]
  sign: MarkBox
}

const boxOf = (lines: readonly string[], fontPx: number, icon = 0): MarkBox => ({
  px: Math.max(...lines.map((line) => markPx(line, fontPx))) + icon,
  lines: lines.length,
})

/** What `state` has after its counters, with the box of each mark in words and as a sign. */
function laterOf(state: FaceState, span: number, fontPx: number, links: Links): Later[] {
  const sign = { px: SIGN_PX }
  const word = (text: string): MarkBox[] => [{ px: markPx(text, fontPx) + ICON_PX }]
  // A name or a note may end in an ellipsis; a word may not.
  const name = (text: string): MarkBox[] => word(text).map(({ px }) => ({ px: Math.min(span, px) }))
  const all: (Later | false)[] = [
    links.host.length > 0 && { kind: 'host', words: [boxOf(links.host, fontPx)], sign },
    links.protector.length > 0 && { kind: 'protector', words: [boxOf(links.protector, fontPx)], sign },
    state.attaches.length > 0 && {
      kind: 'grants',
      words: marksFrom(state.attaches, { span, fontPx }).map((mark) =>
        boxOf(mark.lines, fontPx, mark.ids.length > 1 ? ICON_PX : 0),
      ),
      sign: { px: COUNT_PX },
    },
    state.doors !== undefined && {
      kind: 'doors',
      words: state.doors.flatMap((door) => name(door.name)),
      sign: { px: 2 * ICON_PX + 8 },
    },
    state.paired && { kind: 'paired', words: word('Paired'), sign },
    state.unattached && { kind: 'unattached', words: word('Unattached'), sign },
    state.revealed && { kind: 'revealed', words: word('Revealed'), sign },
    state.note !== undefined && { kind: 'note', words: name(state.note), sign },
    state.read !== undefined && { kind: 'read', words: [{ px: markPx(state.read, fontPx) + READ_PX }], sign },
  ]
  return all.filter((one) => one !== false)
}

interface Links {
  host: readonly string[]
  protector: readonly string[]
}

/** What a face draws of `state` in its box; what an attachment does to the card is said once (`toldOnce`). */
export function faceMarks(state: FaceState, box: FaceBox): FaceMarks {
  const lay = (written: boolean): FaceMarks =>
    layMarks({ ...state, ...toldOnce(state.doings, state.attaches, written) }, box)
  const found = lay(!box.narrow)
  return box.narrow || state.attaches.length === 0 || found.grantRows > 0 ? found : lay(false)
}

function layMarks(state: FaceState, { parts, span, fontPx, narrow }: FaceBox): FaceMarks {
  const linesOf = (text: string): readonly string[] =>
    layoutWords([{ text, brief: text }], { span, fontPx, maxLines: 2 }).lines
  const links: Links = {
    host: state.host === undefined ? [] : linesOf(`On ${state.host}`),
    protector: state.protector === undefined ? [] : linesOf(`Protected by ${state.protector}`),
  }
  const later = laterOf(state, span, fontPx, links)
  const wide = (boxes: readonly MarkBox[]): boolean => boxes.some(({ px }) => px > span)
  const chipsOf = (signs: boolean): FaceChip[] =>
    state.chips.map((chip) => ({ chip, sign: signs || markPx(chip.label, fontPx) > span }))
  const chipBoxes = (chips: readonly FaceChip[]): MarkBox[] =>
    chips.map(({ chip, sign }) => ({
      px: sign ? signPx(statusGlyph(chip), fontPx) : markPx(chip.label, fontPx),
    }))
  const doings = (lines: number): DoingMark[] =>
    doingMarks(state.doings, { lines: parts.low ? Math.min(1, lines) : lines, span, fontPx })
  // The boxes of a later mark; what the attachments give is a sum in its lines where a face has the width.
  const boxesOf = ({ kind, words, sign }: Later, signs: boolean): readonly MarkBox[] => {
    if (!signs) return wide(words) ? [sign] : words
    return kind === 'grants' && !narrow
      ? [{ px: span, lines: Math.min(GRANT_LINES, linesIn(words)) }]
      : [sign]
  }
  const taken = (...boxes: readonly (readonly MarkBox[])[]): number => rowsOf(boxes.flat(), span)
  const asking = later.filter((one) => one.kind !== 'read')
  const wanted = (signs: boolean): number =>
    taken(
      chipBoxes(chipsOf(signs)),
      doingBoxes(doings(DOING_LINES), fontPx),
      counterBoxes(counterMarks(state.counters, { span, rows: Infinity, fontPx }), fontPx),
      asking.flatMap((one) => boxesOf(one, signs)),
    )
  const counter = state.counters.length === 0 ? [] : [{ px: LEAST_COUNTER_PX }]
  const least = taken(chipBoxes(chipsOf(true)), doingBoxes(doings(1), fontPx), counter)
  // On a low face the states alone can stand beside the number, so they take nothing from the name.
  const free = parts.low && later.length + state.doings.length + state.counters.length === 0
  const roomFor = (rows: number): FaceRoom =>
    faceRoom({ ...parts, rows: free ? 0 : rows, least: free ? 0 : Math.max(1, least) })
  const signs = narrow || wanted(false) > roomFor(wanted(false)).rows
  const asked = roomFor(wanted(signs))
  // Who checked the rules comes last: its sign gets a row where the face can give one, and takes no word from a mark.
  const more = state.read === undefined ? asked : roomFor(wanted(signs) + 1)
  const face =
    state.read !== undefined && asked.rows <= wanted(signs) && more.rows > wanted(signs) ? more : asked
  const rows = Math.max(1, face.rows)

  // The marks after the counters keep their place as signs: the words and the counters can be cut short, they can not.
  const kept = asking.map((one) => one.sign)
  const all = chipsOf(signs)
  // On the lowest face the number and the by-hand mark can leave less room than one sign.
  const chips = all.filter(
    (_, at) => !wide(chipBoxes(all.slice(at, at + 1))) && taken(chipBoxes(all.slice(0, at + 1))) <= rows,
  )
  const lead = chipBoxes(chips)
  // The most lines of words for what it is doing that fit beside `others`.
  const beside = (others: readonly MarkBox[]): DoingMark[] => {
    for (let lines = DOING_LINES; lines >= 1; lines -= 1) {
      const marks = doings(lines)
      const boxes = doingBoxes(marks, fontPx)
      if (!wide(boxes) && taken(lead, boxes, others) <= rows) return marks
    }
    return []
  }
  // A sign alone tells less than its words, so they come before what stands after the counters.
  const mute = (marks: readonly DoingMark[]): boolean =>
    marks.length === 0 || marks.some((mark) => mark.lines.length === 0)
  const tries = [[...counter, ...kept], counter, []].map(beside)
  const now = tries.slice(0, 2).find((marks) => !mute(marks)) ?? tries.find((marks) => marks.length > 0) ?? []
  const drawn = [...lead, ...doingBoxes(now, fontPx)]
  const count = (room: number): CounterMark[] =>
    counterMarks(state.counters, { span, rows: room, fontPx, before: drawn })
  let counters = count(rows)
  if (taken(drawn, counterBoxes(counters, fontPx), kept) > rows) counters = count(rows - rowsOf(kept, span))
  if (taken(drawn, counterBoxes(counters, fontPx)) > rows) counters = []
  drawn.push(...counterBoxes(counters, fontPx))

  const shown = new Map<LaterMark, 'words' | 'sign'>()
  let grantRows = 0
  for (const { kind, words, sign } of later) {
    const left = rows - rowsOf(drawn, span)
    // The words where they fit, for the attachments their sum in the rows that are left, else the sign.
    const whole = !signs && !wide(words) && taken(drawn, words) <= rows
    const summed = kind === 'grants' && !narrow && left >= 2
    const how = whole || summed ? 'words' : 'sign'
    const boxes = whole ? words : summed ? [{ px: span, lines: Math.min(left, linesIn(words)) }] : [sign]
    if (wide(boxes) || taken(drawn, boxes) > rows) continue
    if (kind === 'grants' && how === 'words') grantRows = Math.max(2, linesIn(boxes))
    shown.set(kind, how)
    drawn.push(...boxes)
  }
  return {
    ...face,
    chips,
    doings: now,
    counters,
    later: shown,
    hostLines: links.host,
    protectorLines: links.protector,
    attaches: state.attaches,
    grantRows,
  }
}
