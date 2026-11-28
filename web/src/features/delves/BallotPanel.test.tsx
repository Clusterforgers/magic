// Goal: the party vote shows every hero the risky relic or the party event with the tie rule, the clock and each hero's vote; a press sends the player's vote or abstention, a shut event option takes none, the asker's relic pick and the event's own scene give way to the vote, and a risky relic asks the party.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { Ballot, DelveAction, DelveView } from '@/protocol/generated'
import { BallotPanel } from './BallotPanel'
import { DelveOffer } from './DelveOffer'
import { DelvePage } from './DelvePage'
import { renderInRouter } from '@/test-utils/router'
import { CONTENT, delveView, fakeDelves, hero } from './fakeDelves'
import { pickerDecks } from './fakePickerDecks'
import { clockWords, partyVotes, tieRule } from './partyVote'

const ana = hero()
const bo = hero({ name: 'Bo', user: 'u1' })
const bot = hero({ name: 'Bot', user: null, bot: 'Normal' })

function relicBallot(votes: Ballot['votes'] = { 0: 0 }): Ballot {
  return {
    number: 1,
    subject: { Relic: { hero: 0, relic: 'pact' } },
    choices: ['Take it', 'Refuse it'],
    shut: [null, null],
    safe: 1,
    votes,
  }
}

function eventBallot(
  votes: Ballot['votes'] = {},
  shut: (string | null)[] = [null, null, null, null],
): Ballot {
  return {
    number: 2,
    subject: { Event: { event: 'toll' } },
    choices: ['Pay the toll', 'Push past', 'Reach into the sack', 'Turn back'],
    shut,
    safe: 2,
    votes,
  }
}

function voting(ballot: Ballot, me = 1, seconds: number | null = 95): DelveView {
  return delveView(
    { me, ballot_seconds: seconds ?? undefined },
    { status: 'Room', content: 21, at: 1, heroes: [ana, bo, bot], ballot, cleared: [0] },
  )
}

function panel(view: DelveView) {
  const act = vi.fn<(action: DelveAction) => void>()
  render(<BallotPanel view={view} content={CONTENT} act={act} busy={false} />)
  return act
}

describe('BallotPanel', () => {
  it('shows nothing without a vote', () => {
    const { container } = render(
      <BallotPanel view={delveView({}, { status: 'Room' })} content={CONTENT} act={vi.fn()} busy={false} />,
    )
    expect(container).toBeEmptyDOMElement()
  })

  it('asks every hero about the risky relic with the tie rule, the clock and each vote', () => {
    const act = panel(voting(relicBallot({ 0: 0, 2: 1 })))
    const vote = screen.getByRole('region', { name: 'Ana asks to take Wildfire Pact' })
    expect(within(vote).getByText(/Dangerous:/)).toBeInTheDocument()
    expect(
      within(vote).getByText(/A tie refuses the relic, else goes to the torch bearer, Bo\./),
    ).toBeInTheDocument()
    expect(within(vote).getByRole('timer')).toHaveTextContent('1:35')
    const votes = within(within(vote).getByRole('list', { name: 'Party votes' }))
    expect(votes.getByText('Ana').closest('li')).toHaveTextContent('take it')
    expect(votes.getByText('Bo (you)').closest('li')).toHaveAttribute('data-ballot', 'pending')
    expect(votes.getByText('Bot').closest('li')).toHaveTextContent('refuse it')
    fireEvent.click(within(vote).getByRole('button', { name: 'Refuse it' }))
    expect(act).toHaveBeenCalledWith({ kind: 'ballot', choice: 1 })
    fireEvent.click(within(vote).getByRole('button', { name: 'Abstain' }))
    expect(act).toHaveBeenLastCalledWith({ kind: 'ballot' })
  })

  it('marks the player’s own vote and leaves out a clock the run does not keep', () => {
    panel(voting(relicBallot({ 0: 0, 1: 0 }), 1, null))
    expect(screen.getByRole('button', { name: /Take it/ })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByRole('timer')).toBeNull()
  })

  it('votes on a party event with its options, a shut one taking no vote', () => {
    const ballot = eventBallot({ 1: 1, 2: null }, [null, 'Bot needs more than 8 life', null, null])
    const act = panel(voting(ballot, 0))
    const vote = screen.getByRole('region', { name: 'The Goblin Toll' })
    expect(within(vote).getByText('Every hero gets the option the party chooses.')).toBeInTheDocument()
    expect(within(vote).getByText(/A tie keeps “Reach into the sack”/)).toBeInTheDocument()
    expect(within(vote).getByRole('button', { name: 'Push past' })).toBeDisabled()
    expect(within(vote).getByText('Bot needs more than 8 life')).toBeInTheDocument()
    fireEvent.click(within(vote).getByRole('button', { name: 'Pay the toll' }))
    expect(act).toHaveBeenCalledWith({ kind: 'ballot', choice: 0 })
    const votes = within(within(vote).getByRole('list', { name: 'Party votes' }))
    expect(votes.getByText('Bot').closest('li')).toHaveAttribute('data-ballot', 'abstained')
  })
})

describe('party vote words', () => {
  it.each([
    [0, '0:00'],
    [9, '0:09'],
    [65, '1:05'],
    [120, '2:00'],
  ])('reads %i seconds as %s', (seconds, words) => {
    expect(clockWords(seconds)).toBe(words)
  })

  it('lists each hero’s part in party order', () => {
    const view = voting(relicBallot({ 0: 0, 2: null }))
    expect(partyVotes(view.run, relicBallot({ 0: 0, 2: null })).map((p) => p.state)).toEqual([
      'voted',
      'pending',
      'abstained',
    ])
    expect(tieRule(view.run, eventBallot())).toContain('A tie keeps “Reach into the sack”')
  })
})

describe('the room during a vote', () => {
  it('asks the party for a risky relic in a party run and takes a safe one at once', () => {
    const onPick = vi.fn()
    render(
      <DelveOffer
        offer={{ Relics: { relics: ['pact', 'idol'] } }}
        gold={0}
        content={CONTENT}
        busy={false}
        partyVotes
        onPick={onPick}
      />,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Ask the party for Wildfire Pact' }))
    expect(onPick).toHaveBeenCalledWith({ Take: 0 })
    expect(screen.getByRole('button', { name: 'Take Ember Idol' })).toBeInTheDocument()
  })

  it('shows the asker the vote in place of their relic pick', async () => {
    const asker = { ...ana, offers: [{ Relics: { relics: ['pact', 'idol'] } }] }
    const view = delveView(
      { me: 0 },
      { status: 'Room', content: 21, at: 1, heroes: [asker, bo], ballot: relicBallot(), cleared: [0] },
    )
    await renderInRouter(
      <DelvePage id="d1" client={fakeDelves(view)} loadDecks={pickerDecks} find={async () => null} />,
    )
    expect(await screen.findByRole('region', { name: 'Ana asks to take Wildfire Pact' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Relic pick' })).toBeNull()
  })

  it('shows a party event once, as the vote', async () => {
    const at = (h: typeof ana) => ({ ...h, offers: [{ Event: { event: 'toll' } }] })
    const view = delveView(
      { me: 0 },
      { status: 'Room', content: 21, at: 2, heroes: [at(ana), at(bo)], ballot: eventBallot(), cleared: [0] },
    )
    await renderInRouter(
      <DelvePage id="d1" client={fakeDelves(view)} loadDecks={pickerDecks} find={async () => null} />,
    )
    expect(await screen.findByRole('region', { name: 'The Goblin Toll' })).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Pay the toll' })).toHaveLength(1)
  })
})
