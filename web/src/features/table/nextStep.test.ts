// Goal: the preview of a Saga, a Class or a Case says in one sentence what comes next from its printed text and its state: the chapter after its lore counters (chapters that share a text included), the price and ability of the next level, what still solves it; the last chapter, the last level and a solved Case say so, and every other card, or one off the battlefield, says nothing.
import { describe, expect, it } from 'vitest'
import type { ObjectView } from '@/protocol/generated'
import { nextStep } from './nextStep'

const SAGA = '(Reminder.)\nI, II — Draw a card. (Reminder.)\nIII — Win.\nIV — Rest.'
const CLASS = '(Reminder.)\nEnter.\n{1}{G}: Level 2\nAttack.\n{3}{G}: Level 3\nLook.\nCast.'
const CASE = 'Enter.\nTo solve — You have no cards in hand. (If unsolved, solve.)\nSolved — Draw.'

const card = (subtype: string, over: Partial<ObjectView> = {}): ObjectView =>
  ({ id: 1, zone: 'Battlefield', subtypes: [subtype], permanent: {}, ...over }) as unknown as ObjectView
const lore = (count: number): Partial<ObjectView> => ({ counters: [[{ Other: 'lore' }, count]] })
const level = (at: number) => ({ permanent: { level: at } }) as unknown as Partial<ObjectView>

describe('what a card does next (pure)', () => {
  it.each<[string, ObjectView, string | null, string | null]>([
    ['a Saga before its first chapter', card('Saga'), SAGA, 'Next is chapter I: Draw a card.'],
    ['a chapter that shares its text', card('Saga', lore(1)), SAGA, 'Next is chapter II: Draw a card.'],
    ['a later chapter', card('Saga', lore(3)), SAGA, 'Next is chapter IV: Rest.'],
    ['a Saga at its last chapter', card('Saga', lore(4)), SAGA, 'Its last chapter has come.'],
    ['a Class at level 1', card('Class', level(1)), CLASS, 'Level 1. Level 2 for {1}{G}: Attack.'],
    [
      'a Class whose next level has two abilities',
      card('Class', level(2)),
      CLASS,
      'Level 2. Level 3 for {3}{G}: Look. Cast.',
    ],
    ['a Class at its last level', card('Class', level(3)), CLASS, 'Level 3, its last.'],
    ['a Case', card('Case'), CASE, 'Not solved yet: You have no cards in hand.'],
    [
      'a solved Case',
      card('Case', { permanent: { solved: true } } as unknown as Partial<ObjectView>),
      CASE,
      'Solved.',
    ],
    ['a Saga in a graveyard', card('Saga', { zone: { Graveyard: 0 } }), SAGA, null],
    ['a Saga without its text', card('Saga'), null, null],
    ['any other card', card('Bear'), SAGA, null],
  ])('is said for %s', (_, object, printed, said) => {
    expect(nextStep(object, printed)).toBe(said)
  })
})
