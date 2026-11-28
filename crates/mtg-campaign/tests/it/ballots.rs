//! Goal: risky relics and party events are party votes from their generation on: the most votes win, a tie goes to the
//! safe choice, then the torch, a timeout abstains whoever has not voted, at one to six heroes; every vote and the
//! result reach the chronicle; bots vote by their own worth; a seed's played log replays to the same run; and an
//! earlier generation keeps every choice per hero.
use std::collections::BTreeMap;

use mtg_campaign::run::{CONTENT, PARTY_VOTES_FROM, REFUSE, TAKE};
use mtg_campaign::{
    Ballot, Brain, Content, HeroDeck, Offer, Pick, RoomKind, Run, RunEvent, Status, Subject,
    content,
};
use rstest::rstest;

const RISKY: &str = "font_of_plenty";
const SAFE_RELIC: &str = "hearthstone";

fn relic_ballot(votes: &[Option<u8>]) -> Ballot {
    Ballot {
        number: 1,
        subject: Subject::Relic {
            hero: 0,
            relic: RISKY.into(),
        },
        choices: vec!["Take it".into(), "Refuse it".into()],
        shut: vec![None, None],
        safe: REFUSE,
        votes: cast(votes),
    }
}

fn cast(votes: &[Option<u8>]) -> BTreeMap<u8, Option<u8>> {
    votes
        .iter()
        .enumerate()
        .map(|(at, v)| (u8::try_from(at).unwrap(), *v))
        .collect()
}

const T: Option<u8> = Some(TAKE);
const R: Option<u8> = Some(REFUSE);
const A: Option<u8> = None;

#[rstest]
#[case::one_takes(&[T], TAKE, false)]
#[case::one_refuses(&[R], REFUSE, false)]
#[case::one_abstains(&[A], REFUSE, true)]
#[case::two_split(&[T, R], REFUSE, true)]
#[case::two_one_abstains(&[T, A], TAKE, false)]
#[case::two_abstain(&[A, A], REFUSE, true)]
#[case::three_majority(&[T, T, R], TAKE, false)]
#[case::three_split_one_abstains(&[T, R, A], REFUSE, true)]
#[case::four_split(&[T, T, R, R], REFUSE, true)]
#[case::four_majority(&[T, T, T, R], TAKE, false)]
#[case::five_abstainers_do_not_count(&[T, T, R, A, A], TAKE, false)]
#[case::five_against(&[T, R, R, A, A], REFUSE, false)]
#[case::six_split(&[T, T, T, R, R, R], REFUSE, true)]
#[case::six_half_abstain(&[T, T, T, A, A, A], TAKE, false)]
#[case::six_all_abstain(&[A, A, A, A, A, A], REFUSE, true)]
fn a_relic_vote_goes_to_the_most_votes_and_a_tie_refuses(
    #[case] votes: &[Option<u8>],
    #[case] choice: u8,
    #[case] tie: bool,
    #[values(0, 1)] torch: u8,
) {
    let tally = relic_ballot(votes).tally(torch);
    assert_eq!((tally.choice, tally.tie), (choice, tie), "{votes:?}");
    let abstained = votes.iter().filter(|v| v.is_none()).count();
    assert_eq!(tally.abstained, abstained);
}

fn event_ballot(votes: &[Option<u8>], safe: u8) -> Ballot {
    Ballot {
        number: 1,
        subject: Subject::Event {
            event: "ore_cart".into(),
        },
        choices: vec!["A".into(), "B".into(), "C".into()],
        shut: vec![None, None, None],
        safe,
        votes: cast(votes),
    }
}

#[rstest]
#[case::one(&[Some(1)], 0, 1)]
#[case::torch_breaks_a_tie_without_the_safe_choice(&[Some(0), Some(1), A], 1, 1)]
#[case::torch_of_the_other_side(&[Some(0), Some(1), A], 0, 0)]
#[case::an_abstaining_torch_leaves_the_first_tied(&[Some(1), Some(0), A], 2, 0)]
#[case::the_safe_choice_beats_the_torch(&[Some(0), Some(0), Some(2), Some(2)], 0, 2)]
#[case::five_plurality(&[Some(1), Some(1), Some(0), Some(2), A], 3, 1)]
#[case::six_plurality(&[Some(1), Some(1), Some(1), Some(0), Some(0), Some(2)], 5, 1)]
#[case::six_abstain(&[A, A, A, A, A, A], 0, 2)]
fn an_event_vote_goes_to_the_most_votes_then_the_safe_choice_then_the_torch(
    #[case] votes: &[Option<u8>],
    #[case] torch: u8,
    #[case] choice: u8,
) {
    assert_eq!(event_ballot(votes, 2).tally(torch).choice, choice);
}

#[rstest]
#[case(&[T, R, A], true, "1 for, 1 against, 1 abstaining, on a tie")]
#[case(&[T, T], true, "2 for, 0 against")]
fn the_count_reads_in_words(
    #[case] votes: &[Option<u8>],
    #[case] relic: bool,
    #[case] words: &str,
) {
    assert_eq!(relic_ballot(votes).tally(0).words(relic), words);
}

#[test]
fn an_event_count_reads_per_option() {
    let tally = event_ballot(&[Some(0), Some(2), Some(2)], 2).tally(0);
    assert_eq!(tally.words(false), "1, 0 and 2 votes");
}

fn deck() -> HeroDeck {
    HeroDeck {
        id: "precon:RG".into(),
        name: "Deck".into(),
        colors: "RG".into(),
        commanders: Vec::new(),
        makeup: None,
    }
}

/// A started run of `version` with `players` players and `bots` bot allies.
fn started(
    content: &Content,
    version: u32,
    players: usize,
    bots: usize,
    seed: u64,
) -> Vec<RunEvent> {
    let mut events = vec![RunEvent::Content { version }];
    for n in 0..players {
        events.push(RunEvent::Joined {
            name: format!("P{n}"),
            user: Some(format!("u{n}")),
            bot: None,
        });
    }
    for n in 0..bots {
        events.push(RunEvent::Joined {
            name: format!("Bot {n}"),
            user: None,
            bot: Some(Brain::Normal),
        });
    }
    for hero in 0..players + bots {
        events.push(RunEvent::DeckChosen {
            hero: u8::try_from(hero).unwrap(),
            deck: deck(),
        });
    }
    events.push(RunEvent::Started);
    assert!(Run::replay(content, "warrens", seed, 0, &events).is_ok());
    events
}

/// A run in a camp where hero 0 picks a relic from a risky one and a safe one, the others with nothing to answer.
fn at_relics(content: &Content, version: u32, players: usize) -> Run {
    let events = started(content, version, players, 0, 5);
    let mut run = Run::replay(content, "warrens", 5, 0, &events).unwrap();
    run.status = Status::Room;
    run.at = run
        .map
        .nodes
        .iter()
        .find(|n| n.kind != RoomKind::Boss)
        .map(|n| n.id);
    run.heroes[0].offers = vec![Offer::Relics {
        relics: vec![RISKY.into(), SAFE_RELIC.into()],
    }];
    run
}

#[allow(clippy::needless_pass_by_value)]
fn send(run: &mut Run, event: RunEvent) -> Result<(), String> {
    let content = content().unwrap();
    run.accepts(content, &event)
        .and_then(|()| run.apply(content, &event))
        .map_err(|e| e.to_string())
}

#[rstest]
#[case::one_alone(&[], true)]
#[case::two_split(&[R], false)]
#[case::two_agree(&[T], true)]
#[case::three_against(&[R, R], false)]
#[case::three_with_an_abstention(&[T, A], true)]
#[case::four_split(&[T, R, R], false)]
#[case::five_for(&[T, T, R, A], true)]
#[case::six_split(&[T, T, R, R, R], false)]
#[case::six_abstaining(&[A, A, A, A, A], true)]
fn the_party_decides_a_risky_relic_at_one_to_six_heroes(
    #[case] others: &[Option<u8>],
    #[case] taken: bool,
) {
    let content = content().unwrap();
    let mut run = at_relics(content, CONTENT, others.len() + 1);
    send(
        &mut run,
        RunEvent::Picked {
            hero: 0,
            pick: Pick::Take(0),
        },
    )
    .unwrap();
    for (at, vote) in others.iter().enumerate() {
        assert!(run.ballot.is_some(), "open until every hero voted");
        let hero = u8::try_from(at + 1).unwrap();
        send(
            &mut run,
            RunEvent::Balloted {
                hero,
                choice: *vote,
            },
        )
        .unwrap();
    }
    assert!(run.ballot.is_none(), "every hero voted");
    let log = run.log.join("\n");
    assert!(
        log.contains("P0 asks the party to take the risky relic Font of Plenty."),
        "{log}"
    );
    assert!(log.contains("P0 votes to take it."), "{log}");
    for (at, vote) in others.iter().enumerate() {
        let said = match vote {
            Some(TAKE) => "votes to take it.",
            Some(_) => "votes to refuse it.",
            None => "abstains.",
        };
        assert!(log.contains(&format!("P{} {said}", at + 1)), "{log}");
    }
    if taken {
        assert_eq!(run.heroes[0].relics, vec![RISKY.to_owned()]);
        assert!(
            log.contains("The party lets P0 take the risky relic Font of Plenty"),
            "{log}"
        );
    } else {
        assert_eq!(run.heroes[0].relics, Vec::<String>::new());
        assert_eq!(
            run.heroes[0].offers.first(),
            Some(&Offer::Relics {
                relics: vec![SAFE_RELIC.into()]
            }),
            "the refused relic leaves the offer and the hero picks again"
        );
        assert!(
            log.contains("The party refuses the risky relic Font of Plenty for P0"),
            "{log}"
        );
    }
}

#[rstest]
#[case(2)]
#[case(4)]
#[case(6)]
fn a_timeout_abstains_the_silent_heroes(#[case] heroes: usize) {
    let content = content().unwrap();
    let mut run = at_relics(content, CONTENT, heroes);
    let ask = RunEvent::Picked {
        hero: 0,
        pick: Pick::Take(0),
    };
    send(&mut run, ask).unwrap();
    send(&mut run, RunEvent::BallotClosed).unwrap();
    assert!(run.ballot.is_none());
    // The asker's vote alone outnumbers the abstentions.
    assert_eq!(run.heroes[0].relics, vec![RISKY.to_owned()]);
    let log = run.log.join("\n");
    assert!(log.contains("Time ran out: P1"), "{log}");
    assert!(log.contains(&format!("{} abstaining", heroes - 1)), "{log}");
    assert!(
        send(&mut run, RunEvent::BallotClosed).is_err(),
        "no vote left to close"
    );
}

#[test]
fn the_asker_waits_and_a_second_risky_relic_waits_for_the_vote() {
    let content = content().unwrap();
    let mut run = at_relics(content, CONTENT, 3);
    run.heroes[1].offers = vec![Offer::Relics {
        relics: vec![RISKY.into()],
    }];
    let ask = |hero| RunEvent::Picked {
        hero,
        pick: Pick::Take(0),
    };
    send(&mut run, ask(0)).unwrap();
    let skip = RunEvent::Picked {
        hero: 0,
        pick: Pick::Skip,
    };
    assert!(
        send(&mut run, skip).is_err(),
        "the asker waits for the party"
    );
    assert!(send(&mut run, ask(1)).is_err(), "one vote at a time");
    let out_of_range = RunEvent::Balloted {
        hero: 1,
        choice: Some(5),
    };
    assert!(send(&mut run, out_of_range).is_err());
    // A later vote replaces an earlier one.
    send(&mut run, RunEvent::Balloted { hero: 1, choice: T }).unwrap();
    send(&mut run, RunEvent::Balloted { hero: 1, choice: R }).unwrap();
    assert!(run.ballot.is_some());
    send(&mut run, RunEvent::Balloted { hero: 2, choice: R }).unwrap();
    assert_eq!(
        run.heroes[0].relics,
        Vec::<String>::new(),
        "two against one"
    );
    send(&mut run, ask(1)).unwrap();
    assert!(
        run.ballot.is_some(),
        "the next relic asks once the first vote closed"
    );
}

#[test]
fn a_safe_relic_and_an_older_generation_need_no_vote() {
    let content = content().unwrap();
    let mut run = at_relics(content, CONTENT, 2);
    let take = |i| RunEvent::Picked {
        hero: 0,
        pick: Pick::Take(i),
    };
    send(&mut run, take(1)).unwrap();
    assert_eq!(run.ballot, None);
    assert_eq!(run.heroes[0].relics, vec![SAFE_RELIC.to_owned()]);
    let mut old = at_relics(content, PARTY_VOTES_FROM - 1, 2);
    send(&mut old, take(0)).unwrap();
    assert_eq!(old.ballot, None);
    assert_eq!(old.heroes[0].relics, vec![RISKY.to_owned()]);
}

/// A run of `players` players at the party event `event`, each holding its offer, with the vote open.
fn at_party_event(content: &Content, players: usize, event: &str, gold: u32) -> Run {
    let mut run = at_relics(content, CONTENT, players);
    run.heroes[0].offers.clear();
    let spec = content
        .theme("warrens")
        .unwrap()
        .event(event)
        .unwrap()
        .clone();
    assert!(spec.party, "{event} is a party event");
    for hero in &mut run.heroes {
        hero.gold = gold;
        hero.offers = vec![Offer::Event {
            event: event.into(),
        }];
    }
    // Opened as a room opens it.
    let mut opened = run.clone();
    opened.ballots += 1;
    opened.ballot = Some(Ballot {
        number: opened.ballots,
        subject: Subject::Event {
            event: event.into(),
        },
        choices: spec.options.iter().map(|o| o.label.clone()).collect(),
        shut: vec![None; spec.options.len()],
        safe: 0,
        votes: BTreeMap::new(),
    });
    opened
}

#[rstest]
#[case::one(&[Some(1)], 1)]
#[case::three_dig(&[Some(0), Some(0), Some(1)], 0)]
#[case::four_tie_digs(&[Some(0), Some(1), Some(1), Some(0)], 0)]
#[case::six_squeeze(&[Some(1), Some(1), Some(1), Some(0), A, A], 1)]
fn every_hero_takes_the_option_the_party_chooses(#[case] votes: &[Option<u8>], #[case] chosen: u8) {
    let content = content().unwrap();
    let mut run = at_party_event(content, votes.len(), "collapsed_tunnel_trade", 0);
    for (at, vote) in votes.iter().enumerate() {
        let hero = u8::try_from(at).unwrap();
        let event = match vote {
            // An answer to the event is the hero's vote.
            Some(i) => RunEvent::Picked {
                hero,
                pick: Pick::Take(*i),
            },
            None => RunEvent::Balloted { hero, choice: None },
        };
        send(&mut run, event).unwrap();
    }
    assert!(run.ballot.is_none());
    let label = if chosen == 0 {
        "Dig through"
    } else {
        "Squeeze through the gap"
    };
    assert!(
        run.log
            .iter()
            .any(|l| l.starts_with(&format!("The party chooses “{label}”"))),
        "{:?}",
        run.log
    );
    for hero in &run.heroes {
        if chosen == 0 {
            assert_eq!(hero.gold, 30, "{}", hero.name);
        } else {
            assert!(
                matches!(hero.offers.first(), Some(Offer::Cards { .. })),
                "{}",
                hero.name
            );
        }
    }
    assert_eq!(
        run.results.len(),
        votes.len(),
        "each hero's answer is recorded"
    );
}

#[test]
fn every_theme_holds_a_party_event_with_a_free_option() {
    let content = content().unwrap();
    for theme in &content.themes {
        let party: Vec<_> = theme.events.iter().filter(|e| e.party).collect();
        assert!(!party.is_empty(), "{}", theme.id);
        for event in party {
            assert!(
                event
                    .options
                    .iter()
                    .any(|o| o.needs() == mtg_campaign::Needs::default()),
                "{} has a safe choice for a tie",
                event.id
            );
        }
    }
}

#[test]
fn a_shut_option_takes_no_vote() {
    let content = content().unwrap();
    let mut run = at_party_event(content, 2, "collapsed_tunnel_trade", 0);
    if let Some(ballot) = run.ballot.as_mut() {
        ballot.shut[1] = Some("P1 needs more than 6 life".into());
    }
    let squeeze = RunEvent::Balloted {
        hero: 0,
        choice: Some(1),
    };
    let refused = send(&mut run, squeeze).unwrap_err();
    assert!(refused.contains("P1 needs more than 6 life"), "{refused}");
    let skip = RunEvent::Picked {
        hero: 0,
        pick: Pick::Skip,
    };
    assert!(
        send(&mut run, skip).is_err(),
        "a party event takes votes only"
    );
}

/// Plays a whole floor: the player votes for the first room, answers every offer (alternating votes, every third vote
/// left to the clock) and wins every fight; the bots answer as the server lets them. Gives the log played.
fn play_floor(content: &Content, seed: u64, bots: usize) -> (Run, Vec<RunEvent>) {
    let mut events = started(content, CONTENT, 1, bots, seed);
    let mut run = Run::replay(content, "warrens", seed, 0, &events).unwrap();
    let push = |run: &mut Run, events: &mut Vec<RunEvent>, event: RunEvent| -> bool {
        let ok = run
            .accepts(content, &event)
            .and_then(|()| run.apply(content, &event))
            .is_ok();
        if ok {
            events.push(event);
        }
        ok
    };
    for _ in 0..600 {
        for event in run.bot_moves(content) {
            assert!(push(&mut run, &mut events, event), "a bot move applies");
        }
        let heroes = run.heroes.len();
        match run.status.clone() {
            Status::FloorCleared | Status::Victory | Status::Defeat => break,
            Status::Map => {
                let node = run.map.choices(run.at)[0];
                assert!(push(
                    &mut run,
                    &mut events,
                    RunEvent::Voted { hero: 0, node }
                ));
            }
            Status::Fight { game: None } => {
                let created = RunEvent::FightCreated { game: "g".into() };
                assert!(push(&mut run, &mut events, created));
            }
            Status::Fight { game: Some(_) } => {
                let ended = RunEvent::FightEnded {
                    won: true,
                    lives: vec![40; heroes],
                    spirits: Vec::new(),
                };
                assert!(push(&mut run, &mut events, ended));
            }
            Status::Room => {
                if let Some(ballot) = run.ballot.clone()
                    && !ballot.votes.contains_key(&0)
                {
                    let event = if ballot.number % 3 == 0 {
                        RunEvent::BallotClosed
                    } else {
                        let choice = u8::try_from(ballot.number % 2).unwrap();
                        let open = ballot
                            .shut
                            .get(usize::from(choice))
                            .is_some_and(Option::is_none);
                        RunEvent::Balloted {
                            hero: 0,
                            choice: open.then_some(choice).or(Some(ballot.safe)),
                        }
                    };
                    assert!(push(&mut run, &mut events, event));
                    continue;
                }
                let Some(offer) = run.heroes[0].offers.first().cloned() else {
                    continue;
                };
                let tries: Vec<Pick> = match offer {
                    Offer::Campfire { .. } => vec![Pick::Rest],
                    Offer::Shop { .. } | Offer::Duplicate => vec![Pick::Skip],
                    Offer::Discard => vec![Pick::Discard("Forest".into())],
                    _ => vec![Pick::Take(0), Pick::Take(1), Pick::Take(2), Pick::Skip],
                };
                let answered = tries
                    .into_iter()
                    .any(|pick| push(&mut run, &mut events, RunEvent::Picked { hero: 0, pick }));
                assert!(answered, "the player answers {offer:?}");
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    (run, events)
}

#[rstest]
fn a_seed_replays_its_party_votes_alike(#[values(0, 1, 2, 3, 4, 5)] bots: usize) {
    let content = content().unwrap();
    let mut asked = 0;
    for seed in 1..=6 {
        let (run, events) = play_floor(content, seed, bots);
        assert_eq!(
            run.status,
            Status::FloorCleared,
            "seed {seed} with {bots} bots"
        );
        let again = Run::replay(content, "warrens", seed, 0, &events).unwrap();
        assert_eq!(again, run, "seed {seed} replays to the same run");
        let (twice, _) = play_floor(content, seed, bots);
        assert_eq!(twice, run, "seed {seed} plays the same again");
        asked += run.ballots;
    }
    assert!(asked > 0, "some vote came up with {bots} bots");
}

#[test]
fn a_bot_refuses_a_risky_relic_its_deck_cannot_use() {
    let content = content().unwrap();
    let mut run = at_relics(content, CONTENT, 1);
    run.heroes.push(run.heroes[0].clone());
    let bot = &mut run.heroes[1];
    bot.name = "Bot".into();
    bot.user = None;
    bot.bot = Some(Brain::Normal);
    bot.offers.clear();
    bot.deck.as_mut().unwrap().makeup = Some(mtg_campaign::DeckMakeup::default());
    run.heroes[0].offers = vec![Offer::Relics {
        relics: vec!["battle_frenzy".into()],
    }];
    send(
        &mut run,
        RunEvent::Picked {
            hero: 0,
            pick: Pick::Take(0),
        },
    )
    .unwrap();
    let moves = run.bot_moves(content);
    assert_eq!(
        moves,
        vec![RunEvent::Balloted {
            hero: 1,
            choice: Some(REFUSE)
        }],
        "a creature relic is no use to a deck without creatures"
    );
}
