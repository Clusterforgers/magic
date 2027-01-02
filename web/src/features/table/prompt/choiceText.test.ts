// Goal: the questions of effects are put in the words of the card when the engine gave them and in plain ones when not, the number keys cover the first ten entries, a mode is chosen, repeated or taken back by the rules of its bounds, and the answer lists the chosen modes in the order they happen; modes counted in pawprints fit within the most.
import { describe, expect, it } from 'vitest'
import {
  noYesReason,
  askerWords,
  modeBounds,
  modeKeysWords,
  modeLabel,
  modeWeight,
  modesAnswer,
  modesSentence,
  numberKey,
  numberKeysWords,
  optionLabel,
  optionSentence,
  pressedMode,
  yesNoLabels,
  yesNoSentence,
} from './choiceText'

describe('the answers of a yes or no', () => {
  it.each([
    ['Draw a card', 'Draw a card', "Don't"],
    ['Pay {2}', 'Pay {2}', "Don't"],
    ['', 'Yes', 'No'],
    [undefined, 'Yes', 'No'],
  ])('with the verb %j are "%s" and "%s"', (verb, yes, no) => {
    expect(yesNoLabels(verb)).toEqual({ yes, no })
  })

  it('take the words of a No that does something of its own', () => {
    expect(yesNoLabels('On top', 'Under')).toEqual({ yes: 'On top', no: 'Under' })
  })
})

describe('the questions', () => {
  it.each([
    ['Rhystic Study', 'Pay {1}?', 'Rhystic Study: Pay {1}?'],
    ['Rhystic Study', '', 'Rhystic Study: do you want to do this?'],
  ])('%s asking "%s" reads "%s"', (asker, text, sentence) => {
    expect(yesNoSentence(asker, text)).toBe(sentence)
  })

  it.each([
    ['Treasure', 'Choose a color.', 'Treasure: Choose a color.'],
    ['Treasure', '', 'Treasure: choose one.'],
  ])('%s asking "%s" reads "%s"', (asker, text, sentence) => {
    expect(optionSentence(asker, text)).toBe(sentence)
  })

  it('names a source the view does not hold as a card', () => {
    expect(askerWords(undefined)).toBe('A card')
    expect(askerWords('Mulldrifter')).toBe('Mulldrifter')
  })
})

describe('the number keys', () => {
  it.each([
    [0, '1'],
    [8, '9'],
    [9, '0'],
    [10, undefined],
  ])('entry %i has the key %s', (index, key) => {
    expect(numberKey(index)).toBe(key)
  })

  it.each([
    [1, 'Press 1 to choose it.'],
    [2, 'Press 1 or 2 to choose.'],
    [5, 'Press 1 to 5 to choose.'],
    [9, 'Press 1 to 9 to choose.'],
    [10, 'Press 1 to 9, or 0, to choose.'],
    [12, 'Press 1 to 9, or 0, to choose one of the first ten.'],
  ])('a list of %i is told as "%s"', (count, words) => {
    expect(numberKeysWords(count)).toBe(words)
  })

  it.each([
    [3, true, 'Press 1 to 3 to choose.'],
    [3, false, 'Press 1 to 3 to choose a mode or take it back.'],
    [1, false, 'Press 1 to choose a mode or take it back.'],
    [11, false, 'Press 1 to 9, or 0, to choose a mode or take it back.'],
  ])('%i modes, one asked for: %s, are told as "%s"', (count, single, words) => {
    expect(modeKeysWords(count, single)).toBe(words)
  })
})

describe('what an answer is called', () => {
  const seat = (n: number): string => ['Ana', 'Bo', 'Cy'][n] ?? '?'

  it.each([
    [{ Player: 0 }, 0, 'Ana (you)'],
    [{ Player: 1 }, 0, 'Bo'],
    [{ Player: 1 }, null, 'Bo'],
    [{ SecretPlayer: 2 }, 0, 'Cy'],
    [{ SecretPlayer: 0 }, 0, 'Ana (you)'],
    [{ Color: 'Red' }, 0, 'Red'],
    [{ Label: 'Goblin' }, 0, 'Goblin'],
    [{ Label: 'Counters on seat 2' }, 0, 'Counters on Bo'],
    [{ SecretObject: 7 }, 0, 'Grizzly Bears'],
    [{ Object: 7 }, 0, 'Grizzly Bears'],
  ] as const)('%j seen from seat %s is "%s"', (option, viewer, label) => {
    expect(optionLabel(option, seat, viewer, (id) => (id === 7 ? 'Grizzly Bears' : '?'))).toBe(label)
  })

  it('calls a permanent voted for "a permanent" when its name is not known', () => {
    expect(optionLabel({ SecretObject: 9 }, seat, 0)).toBe('a permanent')
  })

  it.each([
    [{ index: 0, label: 'Draw a card' }, 'Draw a card'],
    [{ index: 2, label: null }, 'A mode the card describes'],
    [{ index: 0, label: 'Draw a card', cost: '{1}{G}' }, 'Draw a card ({1}{G})'],
    [{ index: 1, label: null, cost: '{2}' }, 'A mode the card describes ({2})'],
  ])('%j is "%s"', (mode, label) => {
    expect(modeLabel(mode)).toBe(label)
  })
})

describe('how many modes', () => {
  it.each([
    [1, 1, 'one'],
    [2, 2, 'two modes'],
    [0, 2, 'up to two modes'],
    [1, 3, 'one to three modes'],
    [11, 11, '11 modes'],
  ])('from %i to %i is "%s"', (min, max, words) => {
    expect(modeBounds(min, max)).toBe(words)
  })

  it.each([
    [{ min: 1, max: 1, repeat: false, chosen: 0 }, 'Charm: choose one.'],
    [{ min: 2, max: 2, repeat: false, chosen: 0 }, 'Charm: choose two modes.'],
    [{ min: 0, max: 2, repeat: false, chosen: 0 }, 'Charm: choose up to two modes, or none.'],
    [{ min: 1, max: 3, repeat: false, offered: 3, chosen: 0 }, 'Charm: choose one or more modes.'],
    [{ min: 1, max: 2, repeat: false, offered: 3, chosen: 0 }, 'Charm: choose one to two modes.'],
    [
      { min: 3, max: 3, repeat: true, chosen: 0 },
      'Charm: choose three modes, a mode more than once if you like.',
    ],
    [{ min: 2, max: 2, repeat: false, chosen: 1 }, 'Charm: 1 of 2 modes chosen. Choose 1 more.'],
    [
      { min: 1, max: 3, repeat: false, chosen: 1 },
      'Charm: 1 mode chosen. Confirm the modes, or choose up to 2 more.',
    ],
    [
      { min: 2, max: 2, repeat: false, chosen: 2 },
      'Charm: 2 modes chosen. Confirm the modes, or take one back.',
    ],
  ])('%j reads "%s"', (asked, sentence) => {
    expect(modesSentence({ asker: 'Charm', ...asked })).toBe(sentence)
  })
})

describe('a choice of none or the most modes', () => {
  it.each([
    [0, 2, 'Shadrix: choose two modes, or none.'],
    [1, 2, 'Shadrix: 1 of 2 modes chosen. Choose 1 more, or take it back.'],
    [2, 2, 'Shadrix: 2 modes chosen. Confirm the modes, or take one back.'],
  ])('%i of %i reads "%s"', (chosen, max, sentence) => {
    expect(modesSentence({ asker: 'Shadrix', min: 0, max, repeat: false, chosen, noneOrMost: true })).toBe(
      sentence,
    )
  })
})

describe('pressing a mode', () => {
  it.each([
    ['chooses a mode', [], 4, { max: 2, repeat: false }, [4]],
    ['takes a chosen mode back', [4, 2], 4, { max: 2, repeat: false }, [2]],
    ['changes nothing once the most are chosen', [1, 2], 3, { max: 2, repeat: false }, [1, 2]],
    ['chooses a mode again when it may repeat', [4], 4, { max: 3, repeat: true }, [4, 4]],
    ['adds nothing past the most when it may repeat', [4, 4, 4], 4, { max: 3, repeat: true }, [4, 4, 4]],
  ])('%s', (_what, chosen, index, bounds, expected) => {
    expect(pressedMode(chosen, index, bounds)).toEqual(expected)
  })

  it.each([
    [
      [3, 1],
      [1, 3],
    ],
    [
      [2, 2, 0],
      [0, 2, 2],
    ],
    [[], []],
  ])('answers %j in the order on the card, %j', (chosen, answer) => {
    expect(modesAnswer(chosen)).toEqual(answer)
  })

  it('does not change the list it is given', () => {
    const chosen = [3, 1]
    modesAnswer(chosen)
    pressedMode(chosen, 2, { max: 3, repeat: false })
    expect(chosen).toEqual([3, 1])
  })
})

describe('modes counted in pawprints', () => {
  const weight = (index: number): number => index + 1
  it.each([
    ['adds a mode that fits', [2], 1, { max: 5, repeat: true, weight }, [2, 1]],
    ['adds nothing past the pawprints', [2, 0], 1, { max: 5, repeat: true, weight }, [2, 0]],
    ['adds a mode that fills them exactly', [2, 0], 0, { max: 5, repeat: true, weight }, [2, 0, 0]],
  ])('%s', (_what, chosen, index, bounds, expected) => {
    expect(pressedMode(chosen, index, bounds)).toEqual(expected)
  })

  it.each([
    [0, 'Season: choose up to five {P} worth of modes, a mode more than once if you like, or none.'],
    [3, 'Season: 3 {P} chosen. Confirm the modes, or choose up to 2 {P} more.'],
    [5, 'Season: 5 {P} chosen. Confirm the modes, or take one back.'],
  ])('%i pawprints read "%s"', (chosen, sentence) => {
    expect(modesSentence({ asker: 'Season', min: 0, max: 5, repeat: true, chosen, pawprints: true })).toBe(
      sentence,
    )
  })

  it('labels a mode with its pawprints', () => {
    expect(modeLabel({ index: 1, label: 'Draw a card.', weight: 2 })).toBe('{P}{P} — Draw a card.')
    expect(modeWeight({ index: 1, label: null, weight: 3 })).toBe(3)
    expect(modeWeight({ index: 1, label: null })).toBe(1)
  })
})

describe('noYesReason', () => {
  it.each([
    ['Pay {2}?', 'Yes', "You can't pay that."],
    ['Echo {3}?', 'Pay {3}', "You can't pay that."],
    ['Put a land card from your hand onto the battlefield?', 'Put', 'You have nothing to put.'],
    ['Sacrifice a creature?', 'Yes', 'You have nothing to sacrifice.'],
    ['Do this again?', 'Yes', "You can't do that now."],
  ])('%s answered by "%s" says "%s"', (question, yes, says) => expect(noYesReason(question, yes)).toBe(says))
})
