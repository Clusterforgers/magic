/** Goal: a done trigger of a run says by name what was chosen for it, for targets, players and cards, "None" for nothing, and stays silent where a name is unknown or the answer chose nothing by name; one run is remembered at a time. */
import { afterEach, describe, expect, it } from 'vitest'
import type { Answer } from '@/protocol/generated'
import { chosenWords, forgetOutcomes, outcomeOf, rememberOutcome } from './runMemory'

const object = (id: number) => ({ Object: { id, counter: 0 } })
const nameOf = (id: number): string | undefined => ({ 1: 'Centaur Courser', 2: 'Grizzly Bears' })[id]

afterEach(forgetOutcomes)

describe('chosenWords', () => {
  it.each<[Answer, string | undefined]>([
    [{ ChooseTargets: { Targets: [object(1)] } }, 'Centaur Courser'],
    [{ ChooseTargets: { Targets: [object(1), { Player: 1 }] } }, 'Centaur Courser, Bo'],
    [{ ChooseTargets: { Targets: [] } }, 'None'],
    [{ ChooseCards: [2, 1] }, 'Grizzly Bears, Centaur Courser'],
    [{ ChooseCards: [9] }, undefined],
    [{ YesNo: 'Yes' } as unknown as Answer, undefined],
    ['Undo', undefined],
  ])('%j is %j', (answer, words) => {
    expect(chosenWords(answer, nameOf, () => 'Bo')).toBe(words)
  })
})

it('remembers one run', () => {
  rememberOutcome(1, 1, 'Centaur Courser')
  expect(outcomeOf(1, 1)).toBe('Centaur Courser')
  rememberOutcome(2, 1, 'None')
  expect([outcomeOf(1, 1), outcomeOf(2, 1), outcomeOf(2, 2)]).toEqual([undefined, 'None', undefined])
})
