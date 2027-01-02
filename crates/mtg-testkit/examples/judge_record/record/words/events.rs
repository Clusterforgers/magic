//! The words of what an effect does: every event that is no play, no move and no damage, life or counter.

use std::collections::BTreeSet;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Event;
use mtg_engine::abilities::AbilityRef;
use mtg_engine::events::Bending;
use mtg_engine::manual::ManualRoll;
use mtg_engine::spotlight_aim::AimWhy;
use mtg_engine::state::GameState;

use super::{Scribe, place, result, seat};

/// What happens to one object, for the events that say no more than that.
fn of_object(event: &Event) -> Option<(ObjectId, &'static str)> {
    Some(match event {
        Event::PermanentPhasedIn { object } => (*object, "phases in"),
        Event::RemovedFromCombat { object } => (*object, "is removed from combat"),
        Event::R6400Unblocked { attacker } => (*attacker, "becomes unblocked"),
        Event::DamageRemoved { object } => (*object, "has its damage removed"),
        Event::ObjectLeftGame { object } => (*object, "leaves the game"),
        Event::R112Grouped { object } => (*object, "is put in the group of its source"),
        Event::Unattached { object } => (*object, "becomes unattached"),
        Event::Flipped { object } => (*object, "is flipped"),
        Event::Prepared { object } => (*object, "becomes prepared"),
        Event::Unprepared { object } => (*object, "is no longer prepared"),
        Event::Suspected { object } => (*object, "becomes suspected"),
        Event::Unsuspected { object } => (*object, "is no longer suspected"),
        Event::Solved { object } => (*object, "becomes solved"),
        Event::Harnessed { object } => (*object, "is harnessed"),
        Event::R406TurnedUp { object } => (*object, "is turned face up in exile"),
        Event::CopyCeased { object } => (
            *object,
            "ceases to exist (a copy that left the stack or its place)",
        ),
        Event::CopyEnded { object, .. } => (*object, "is no longer the copy it was"),
        Event::R6051EmblemEnded { object } => (*object, "ends"),
        Event::CommanderStayed { object } => {
            (*object, "stays where it is, not put into the command zone")
        }
        _ => return None,
    })
}

/// What one player does or becomes, for the events that say no more than that.
fn of_player(event: &Event) -> Option<(PlayerId, &'static str)> {
    Some(match event {
        Event::FirstPlayerChosen { player } => (*player, "is the starting player"),
        Event::ExtraTurnSkipped { player } => (*player, "skips an extra turn"),
        Event::DrewFromEmptyLibrary { player } => (*player, "draws from an empty library"),
        Event::R109DrawReplaced { player } => (*player, "has a draw replaced"),
        Event::LoopStopped { player } => (*player, "goes on without the loop"),
        Event::RingBearerLost { player } => (*player, "no longer has a Ring-bearer"),
        Event::CitysBlessingGained { player } => (*player, "gets the city's blessing"),
        Event::EnduringStoryGained { player } => (*player, "gets an enduring story"),
        Event::Learned { player } => (*player, "learns"),
        Event::EvidenceCollected { player } => (*player, "collects evidence"),
        Event::Investigated { player } => (*player, "investigates"),
        Event::R115CountersPutBy { player } => (*player, "is who puts the next counters"),
        Event::Foraged { player } => (*player, "forages"),
        Event::R706VisitAsks { player } => (*player, "is asked about the dice of a visit"),
        Event::Proliferated { player } => (*player, "proliferates"),
        Event::CompanionRevealed { player } => (*player, "reveals a companion"),
        _ => return None,
    })
}

/// What a player does to one object, for the events that say no more than that.
fn of_both(event: &Event) -> Option<(PlayerId, &'static str, ObjectId, &'static str)> {
    Some(match event {
        Event::SpellControlGained { object, player } => {
            (*player, "gains control of", *object, " on the stack")
        }
        Event::ManaUndone { player, source } => (*player, "takes back the mana of", *source, ""),
        Event::PhaseBegan { player, emblem } => (*player, "begins the phase of", *emblem, ""),
        Event::BecameSpirit { player, emblem } => (*player, "becomes a spirit with", *emblem, ""),
        Event::SchemeSetInMotion { player, emblem } => (*player, "sets in motion", *emblem, ""),
        Event::R707PutBack { object, player } => (*player, "puts back", *object, ""),
        Event::RadiationBegan { player, object } => {
            (*player, "gets rad counters, whose trigger is", *object, "")
        }
        Event::DungeonCompleted { player, object } => (*player, "completes", *object, ""),
        Event::InitiativeTaken { player, object } => (
            *player,
            "takes the initiative, whose triggers are",
            *object,
            "",
        ),
        Event::PrizeClaimed { player, attraction } => {
            (*player, "claims the prize of", *attraction, "")
        }
        Event::Amassed { object, player } => (*player, "amasses:", *object, " is the Army"),
        Event::Renowned { object, player } => (*player, "has", *object, " become renowned"),
        Event::FaceDownLooked { object, player } => {
            (*player, "looks at the face-down", *object, "")
        }
        Event::Adapted { object, player } => (*player, "adapts", *object, ""),
        Event::Bolstered { object, player } => (*player, "bolsters", *object, ""),
        Event::Connived { object, player } => (*player, "has", *object, " connive"),
        Event::Exerted { object, player } => (*player, "exerts", *object, ""),
        Event::ExertEnded { object, player } => (*player, "no longer has", *object, " exerted"),
        Event::CompanionBrought { player, object } => {
            (*player, "puts the companion", *object, " into their hand")
        }
        Event::AttachedToPlayer { object, player } => {
            (*player, "is what", *object, " is attached to now")
        }
        _ => return None,
    })
}

impl Scribe {
    /// The words of an effect.
    pub(super) fn effect_words(&self, state: &GameState, event: &Event) -> String {
        if let Some((object, words)) = of_object(event) {
            return format!("{} {words}", self.name(object));
        }
        if let Some((player, words)) = of_player(event) {
            return format!("{} {words}", seat(player));
        }
        if let Some((player, before, object, after)) = of_both(event) {
            return format!("{} {before} {}{after}", seat(player), self.name(object));
        }
        self.game_words(state, event)
            .or_else(|| self.zone_words(state, event))
            .or_else(|| self.object_words(state, event))
            .or_else(|| self.keyword_words(event))
            .or_else(|| self.chance_words(event))
            .or_else(|| self.odd_words(event))
            .unwrap_or_else(|| self.wordless("event", event))
    }

    /// The words of the game, its turns, its effects and its end.
    #[expect(clippy::too_many_lines, reason = "one arm for each event")]
    fn game_words(&self, state: &GameState, event: &Event) -> Option<String> {
        Some(match event {
            Event::ExtraTurnAdded {
                player,
                skip_untap,
                r6703_end,
                ..
            } => format!(
                "{} is to take an extra turn{}{}",
                seat(*player),
                if *skip_untap {
                    " without its untap step"
                } else {
                    ""
                },
                r6703_end.as_deref().map_or_else(String::new, |set| {
                    format!("; then: {}", self.delayed(state, set))
                })
            ),
            Event::PlayerControlGained {
                player,
                by,
                extra_turn,
                combat,
                while_resolving,
                land_mana,
            } => {
                let when = match (while_resolving, extra_turn, combat) {
                    (Some(id), ..) => format!("while {} resolves", self.name(*id)),
                    (_, true, _) => "during their next turn, an extra turn follows".to_owned(),
                    (.., true) => "during their next combat phase".to_owned(),
                    _ => "during their next turn".to_owned(),
                };
                let lands = if *land_mana {
                    ", and only their lands make mana for them"
                } else {
                    ""
                };
                format!(
                    "{} is to control {} {when}{lands}",
                    seat(*by),
                    seat(*player)
                )
            }
            Event::GameRestarted { by, kept } => format!(
                "THE GAME RESTARTS by {}; kept in exile: {}",
                seat(*by),
                self.names_of(kept.iter().copied())
            ),
            Event::PhasesAdded { steps, .. } => {
                let steps: Vec<String> = steps.iter().map(|step| format!("{step:?}")).collect();
                format!("additional steps are to follow: {}", steps.join(" · "))
            }
            Event::StepAdded { step } => format!("an additional {step:?} step is to follow"),
            Event::TriggerRemoved {
                source,
                ability,
                origin,
                ..
            } => {
                let address = AbilityRef {
                    object: source.id,
                    ability: *ability,
                    source: *origin,
                };
                let aims = mtg_engine::ability_reader::ability(state, address)
                    .and_then(|rules| Self::aims(&rules));
                let lacks = aims.map_or_else(
                    || "no legal target or no mode was chosen".to_owned(),
                    |aims| format!("nothing is a legal {aims}"),
                );
                format!(
                    "a trigger of {} does not go on the stack: {lacks} (CR 603.3d)",
                    self.name(source.id)
                )
            }
            Event::PlayerLost { player, reason } => {
                format!(
                    "{} LOSES THE GAME ({})",
                    seat(*player),
                    self.told_plainly(reason)
                )
            }
            Event::SpiritRevived { player, life } => {
                format!("{} is back in the game at {life} life", seat(*player))
            }
            Event::GameEnded { result: ended } => format!("THE GAME ENDS: {}", result(*ended)),
            Event::LoopDrawn { cards } => {
                format!("the game is a draw by a loop of {}", cards.join(", "))
            }
            Event::LoopRepeated(summary) => format!(
                "a loop of {} runs {} times{}",
                summary.cards.join(", "),
                summary.iterations,
                self.in_brackets("in all", &summary.total)
            ),
            Event::LoopOffered(offer) => {
                format!("a loop is seen: {}", offer.options.cards.join(", "))
            }
            Event::AnnouncementRewound {
                player,
                object,
                reason,
                ..
            } => format!(
                "{}'s announcement of {} is taken back ({})",
                seat(*player),
                self.name(*object),
                self.told_plainly(reason)
            ),
            Event::TookBack { player, name, .. } => format!("{} takes back {name}", seat(*player)),
            Event::WentBack { player, step, .. } => {
                format!("{} goes back to {step:?}", seat(*player))
            }
            Event::ConditionsFailed { object, conditions } => format!(
                "{}: a condition is not met: {}",
                self.name(*object),
                conditions.join("; ")
            ),
            Event::AbilityLeftToTable(left) => format!(
                "LEFT TO THE TABLE of {}: “{}”",
                self.name(left.source.id),
                left.text
            ),
            Event::ByHandDue(due) => format!(
                "BY HAND, now due, of {}: “{}”",
                self.name(due.source.id),
                due.text
            ),
            Event::DayNightChanged { to } => format!("it becomes {}", self.told_plainly(to)),
            Event::ManualAction { player, action } => {
                format!(
                    "{} does by hand: {}",
                    seat(*player),
                    self.told_plainly(action)
                )
            }
            Event::ManualRolled {
                player,
                kind: ManualRoll::Coin {},
                result,
            } => format!(
                "{} flips a coin by hand: {}",
                seat(*player),
                if *result == 1 { "heads" } else { "tails" }
            ),
            Event::ManualRolled { player, result, .. } => {
                format!("{} rolls a die by hand: {result}", seat(*player))
            }
            _ => return None,
        })
    }

    /// The words of cards looked at, revealed and moved, of life paid and of mana.
    #[expect(clippy::too_many_lines, reason = "one arm for each event")]
    fn zone_words(&self, state: &GameState, event: &Event) -> Option<String> {
        let cards = |cards: &[ObjectId]| match cards {
            [] => "nothing".to_owned(),
            cards => self.names_of(cards.iter().copied()),
        };
        Some(match event {
            Event::LibraryShuffled { player, .. } => format!("{} shuffles", seat(*player)),
            Event::LibraryRefilled { player, .. } => {
                format!("{}'s library is made of these cards anew", seat(*player))
            }
            Event::R115HandExiled {
                player,
                exiled,
                drawn,
            } => format!(
                "{} exiles the hand {} and draws {}",
                seat(*player),
                cards(exiled),
                cards(drawn)
            ),
            Event::CardsBottomed {
                player,
                cards: held,
            } => format!(
                "{} puts on the bottom of the library: {}",
                seat(*player),
                cards(held)
            ),
            Event::OpeningCardsPlayed {
                player,
                cards: held,
            } => format!(
                "{} uses from the opening hand: {}",
                seat(*player),
                cards(held)
            ),
            Event::LibraryBottomed {
                player,
                cards: held,
                random,
            } => format!(
                "on the bottom of {}'s library{}: {}",
                seat(*player),
                if *random { " in a random order" } else { "" },
                cards(held)
            ),
            Event::LibraryInserted {
                player,
                cards: held,
                below,
            } => format!(
                "into {}'s library, under its top {below} cards: {}",
                seat(*player),
                cards(held)
            ),
            Event::LibraryLooked(looked) => format!(
                "{} looks at the top of the library: {}",
                seat(looked.player),
                cards(&looked.cards)
            ),
            Event::HandLooked(looked) => format!(
                "{} looks at the hand of {}: {}",
                seat(looked.player),
                seat(looked.of),
                cards(&looked.cards)
            ),
            Event::CardsFound(found) => format!(
                "{} searches {} and finds {}",
                seat(found.player),
                place(found.zone),
                cards(&found.cards)
            ),
            Event::Scried(scried) => format!(
                "{} scries: on top {}; on the bottom {}",
                seat(scried.player),
                cards(&scried.top),
                cards(&scried.bottom)
            ),
            Event::Surveilled(kept) => format!(
                "{} surveils: on top {}; into the graveyard {}",
                seat(kept.player),
                cards(&kept.top),
                cards(&kept.graveyard)
            ),
            Event::Revealed(shown) => {
                let owners: BTreeSet<PlayerId> = shown
                    .cards
                    .iter()
                    .filter_map(|id| Some(state.object(*id)?.owner()))
                    .collect();
                let of = match owners.iter().collect::<Vec<_>>().as_slice() {
                    [owner] if **owner != shown.player => format!(" of {}", seat(**owner)),
                    _ => String::new(),
                };
                let cards = cards(&shown.cards);
                format!("{} reveals {cards}{of}", seat(shown.player))
            }
            Event::FirstDrawRevealed { player, card, .. } => format!(
                "{} reveals {}, the first card drawn",
                seat(*player),
                self.name(*card)
            ),
            Event::CardConjured(made) => format!(
                "{} conjures {} into {}",
                seat(made.owner),
                made.name,
                place(made.zone)
            ),
            Event::Sought { player, count } => format!("{} seeks {count}", seat(*player)),
            Event::Cycled { player, object, x } => format!(
                "{} cycles {}{}",
                seat(*player),
                self.name(*object),
                if *x > 0 {
                    format!(", X={x}")
                } else {
                    String::new()
                }
            ),
            Event::LifePaid {
                player,
                amount,
                beyond,
            } => format!(
                "{} pays {amount} life{}",
                seat(*player),
                if *beyond > 0 {
                    format!(" ({beyond} beyond the total)")
                } else {
                    String::new()
                }
            ),
            Event::ManaBurned { player, amount } => {
                format!("{} loses {amount} life for unspent mana", seat(*player))
            }
            Event::SpellPaid { object, words } => {
                format!("{} is paid with: {}", self.name(*object), words.join("; "))
            }
            Event::R111GraveyardOrdered { player, order } => format!(
                "{} puts the graveyard in order: {}",
                seat(*player),
                cards(order)
            ),
            Event::Ce8GraveTogether {
                player,
                cards: held,
            } => format!(
                "these go to the graveyard of {} together: {}",
                seat(*player),
                cards(held)
            ),
            Event::CardParted {
                permanent,
                card,
                to,
            } => format!(
                "{} parts from {} and goes to {}",
                self.name(*card),
                self.name(*permanent),
                place(*to)
            ),
            _ => return None,
        })
    }

    /// The words of what a permanent, a spell or an ability on the stack becomes.
    #[expect(clippy::too_many_lines, reason = "one arm for each event")]
    fn object_words(&self, state: &GameState, event: &Event) -> Option<String> {
        Some(match event {
            Event::PermanentPhasedOut { object, .. } => {
                format!("{} phases out", self.name(*object))
            }
            Event::EmblemCreated(made) => format!(
                "{} gets the emblem {}{}",
                seat(made.owner),
                made.definition.name,
                if made.this_turn { " for this turn" } else { "" }
            ),
            Event::Attached { object, to } => {
                format!("{} is attached to {}", self.name(*object), self.name(*to))
            }
            Event::ChosenAsAttached { object, chosen }
            | Event::R111ChoiceKept { object, chosen }
            | Event::R110ChoiceRevealed { object, chosen } => {
                format!(
                    "chosen for {}: {}",
                    self.name(*object),
                    self.told_plainly(chosen)
                )
            }
            Event::R110ChoseSecretly { object, chosen } => format!(
                "chosen in secret for {}: {}",
                self.name(*object),
                self.told_plainly(chosen)
            ),
            Event::JoinedAttack { object, target } => {
                format!("{} attacks {}", self.name(*object), self.attacked(*target))
            }
            Event::AttackRedirected { object, target } => {
                format!(
                    "{} now attacks {}",
                    self.name(*object),
                    self.attacked(*target)
                )
            }
            Event::Paired { object, with } => {
                format!("{} is paired with {}", self.name(*object), self.name(*with))
            }
            Event::Unpaired { object, with } => {
                format!(
                    "{} is no longer paired with {}",
                    self.name(*object),
                    self.name(*with)
                )
            }
            Event::Transformed { object, face } => format!(
                "{} transforms{}",
                self.name(*object),
                face.map_or_else(String::new, |face| format!(" to face {}", face + 1))
            ),
            Event::BecameCopy(copy) => format!(
                "{} becomes a copy of {} ({})",
                self.name(copy.object),
                self.name(copy.of.id),
                copy.definition.name
            ),
            Event::SpellCopied(copy) => format!(
                "{} copies {} as #{}{}",
                seat(copy.controller),
                self.name(copy.of.id),
                copy.object.get(),
                self.choices(state, &copy.choices)
            ),
            Event::CardCopied(copy) => format!(
                "{} makes a copy of the card {} (#{})",
                seat(copy.owner),
                copy.definition.name,
                copy.object.get()
            ),
            Event::AbilityCopied(copy) => format!(
                "{} copies {} as #{}{}",
                seat(copy.controller),
                self.name(copy.of.id),
                copy.object.get(),
                self.choices(state, &copy.choices)
            ),
            Event::TargetsChanged(changed) => format!(
                "{} changes the targets of {}{}",
                seat(changed.controller),
                self.name(changed.object.id),
                self.choices(state, &changed.choices)
            ),
            Event::R6008Listed(listed) => format!(
                "{} is noted as {}",
                self.name(listed.object),
                listed.definition.name
            ),
            Event::R707Kept(kept) => format!(
                "{} is kept with its choices{}",
                self.name(kept.object),
                self.choices(state, &kept.choices)
            ),
            Event::Ce8WorldsTogether { objects } => format!(
                "these world permanents came together: {}",
                self.names_of(objects.iter().copied())
            ),
            Event::ClassLevelGained {
                object,
                player,
                level,
            } => format!(
                "{} has {} reach level {level}",
                seat(*player),
                self.name(*object)
            ),
            Event::TurnedFaceUp { object, player, x } => format!(
                "{} turns {} face up{}",
                seat(*player),
                self.name(*object),
                if *x > 0 {
                    format!(", X={x}")
                } else {
                    String::new()
                }
            ),
            Event::TurnedFaceDown { object, player, .. } => {
                format!("{} turns {} face down", seat(*player), self.name(*object))
            }
            Event::DoorUnlocked {
                object,
                door,
                player,
            } => format!(
                "{} unlocks door {} of {}",
                seat(*player),
                door + 1,
                self.name(*object)
            ),
            Event::DoorLocked {
                object,
                door,
                player,
            } => format!(
                "{} locks door {} of {}",
                seat(*player),
                door + 1,
                self.name(*object)
            ),
            Event::Mutated {
                object,
                spell,
                over,
                player,
            } => format!(
                "{} mutates {} {} {}",
                seat(*player),
                self.name(*spell),
                if *over { "over" } else { "under" },
                self.name(*object)
            ),
            Event::Melded(melded) => format!(
                "{} and {} meld into {}",
                self.name(melded.object),
                self.name(melded.with),
                melded.name
            ),
            Event::Monstrous { object, player, x } => format!(
                "{} has {} become monstrous with {x}",
                seat(*player),
                self.name(*object)
            ),
            Event::R112XChanged { object, x } => {
                format!("X of {} is now {x}", self.name(object.id))
            }
            Event::StickerPut {
                player,
                object,
                sheet,
                sticker,
                ..
            } => format!(
                "{} puts sticker {} of sheet {} on {}",
                seat(*player),
                sticker + 1,
                sheet + 1,
                self.name(*object)
            ),
            _ => return None,
        })
    }

    /// The words of an action a keyword names and of what it leaves with a player.
    #[expect(clippy::too_many_lines, reason = "one arm for each event")]
    fn keyword_words(&self, event: &Event) -> Option<String> {
        Some(match event {
            Event::MonarchChanged { player, .. } => {
                format!("{} becomes the monarch", seat(*player))
            }
            Event::RingTempted {
                player,
                level,
                bearer,
            } => format!(
                "the Ring tempts {} (level {level}), Ring-bearer: {}",
                seat(*player),
                bearer.map_or_else(|| "none".to_owned(), |id| self.name(id))
            ),
            Event::SpeedChanged { player, speed, .. } => {
                format!("{} has speed {speed}", seat(*player))
            }
            Event::Ventured(ventured) => format!(
                "{} ventures into {}, room “{}”",
                seat(ventured.player),
                ventured.dungeon,
                ventured.room_name
            ),
            Event::Bent { player, element } => format!(
                "{} {}bends",
                seat(*player),
                match element {
                    Bending::Water => "water",
                    Bending::Earth => "earth",
                    Bending::Fire => "fire",
                    Bending::Air => "air",
                }
            ),
            Event::R112UntapTypeChosen { player, kind } => format!(
                "{} chooses to untap {}s",
                seat(*player),
                self.told_plainly(kind)
            ),
            Event::IgnoredEffect { player, source } => format!(
                "{} pays to ignore the effect of {}",
                seat(*player),
                self.name(source.id)
            ),
            Event::Discovered {
                player,
                value,
                card,
            } => format!(
                "{} discovers {value}: {}",
                seat(*player),
                card.map_or_else(|| "no card".to_owned(), |id| self.name(id))
            ),
            Event::DreadManifested { player, card } => format!(
                "{} manifests dread: {}",
                seat(*player),
                card.map_or_else(|| "no card".to_owned(), |id| self.name(id))
            ),
            Event::UpkeepSettled {
                player,
                object,
                echo,
                paid,
                ..
            } => format!(
                "{} {} the {} of {}",
                seat(*player),
                if *paid { "pays" } else { "does not pay" },
                if *echo { "echo" } else { "cumulative upkeep" },
                self.name(*object)
            ),
            Event::R6401Mentored {
                mentor, mentored, ..
            } => format!("{} mentors {}", self.name(*mentor), self.name(*mentored)),
            Event::GiftGiven { player, to } => {
                format!("{} gives {} the gift", seat(*player), seat(*to))
            }
            Event::Explored {
                object,
                player,
                land,
            } => format!(
                "{} has {} explore: {}",
                seat(*player),
                self.name(*object),
                match land {
                    Some(true) => "a land",
                    Some(false) => "no land",
                    None => "nothing to reveal",
                }
            ),
            Event::Devoured {
                object, devoured, ..
            } => format!(
                "{} devours {}",
                self.name(*object),
                if devoured.is_empty() {
                    "nothing".to_owned()
                } else {
                    self.names_of(devoured.iter().copied())
                }
            ),
            Event::Enlisted {
                object, enlisted, ..
            } => format!("{} enlists {}", self.name(*object), self.name(*enlisted)),
            Event::Fought { object, other } => {
                format!("{} fights {}", self.name(*object), self.name(*other))
            }
            Event::Exploited {
                object, sacrificed, ..
            } => format!("{} exploits {}", self.name(*object), self.name(*sacrificed)),
            Event::Crewed {
                object,
                player,
                creatures,
                saddle,
            } => format!(
                "{} {} {} with {}",
                seat(*player),
                if *saddle { "saddles" } else { "crews" },
                self.name(*object),
                self.names_of(creatures.iter().copied())
            ),
            Event::Regenerated { object, .. } => format!("{} regenerates", self.name(*object)),
            Event::DamagePrevented {
                source,
                target,
                amount,
            } => format!(
                "{amount} damage of {} to {} is prevented",
                self.name(*source),
                self.damaged(*target)
            ),
            Event::DamageAssigned {
                attacker,
                assignment,
            } => {
                let shares: Vec<String> = assignment
                    .iter()
                    .map(|(id, amount)| format!("{amount} to {}", self.name(*id)))
                    .collect();
                format!(
                    "{} assigns its damage: {}",
                    self.name(*attacker),
                    shares.join(", ")
                )
            }
            Event::BandFormed { attackers, .. } => format!(
                "a band is formed: {}",
                self.names_of(attackers.iter().copied())
            ),
            Event::R5081AttackersChosen { chooser, attackers } => format!(
                "{} chooses who attacks: {}",
                seat(*chooser),
                self.names_of(attackers.iter().copied())
            ),
            Event::R6400Blocks { blocker, attacker } => {
                format!("{} blocks {}", self.name(*blocker), self.name(*attacker))
            }
            Event::R115BlockMoved { blocker, from, to } => format!(
                "{} now blocks {}{}",
                self.name(*blocker),
                self.name(*to),
                from.map_or_else(String::new, |id| format!(", no longer {}", self.name(id)))
            ),
            Event::AttackersBlocked { attackers } => format!(
                "these attackers become blocked: {}",
                self.names_of(attackers.iter().copied())
            ),
            Event::AttackChoicesRefused { reason } => {
                format!("the attack chosen together is refused: {reason}")
            }
            Event::FocusShifted {
                player,
                eyed,
                instead,
                why,
                ..
            } => format!(
                "{} looks from {} to {}: {}",
                seat(*player),
                seat(*eyed),
                seat(*instead),
                match why {
                    AimWhy::Unreachable => "out of reach".to_owned(),
                    AimWhy::Overwhelming => "too strong".to_owned(),
                    AimWhy::Deadly { boss } => format!("{} is deadlier", seat(*boss)),
                    AimWhy::Futile => "of no use".to_owned(),
                    AimWhy::Lethal => "can be finished".to_owned(),
                }
            ),
            _ => return None,
        })
    }

    /// The words of coins, dice, votes and other chances and contests.
    #[expect(clippy::too_many_lines, reason = "one arm for each event")]
    fn chance_words(&self, event: &Event) -> Option<String> {
        Some(match event {
            Event::ChosenAtRandom { cards } => {
                format!("chosen at random: {}", self.names_of(cards.iter().copied()))
            }
            Event::PlayersChosenAtRandom { players } => {
                let players: Vec<String> = players.iter().copied().map(seat).collect();
                format!("players chosen at random: {}", players.join(", "))
            }
            Event::KindChosenAtRandom { object, kind } => format!(
                "a counter chosen at random for {}: {}",
                self.name(*object),
                self.told_plainly(kind)
            ),
            Event::OptionTaken { player, option } => {
                format!(
                    "the choice {} makes is: {}",
                    seat(*player),
                    self.option(option)
                )
            }
            Event::DieRolled {
                player,
                sides,
                result,
                natural,
            } => format!(
                "{} rolls a d{sides}: {result}{}",
                seat(*player),
                natural.map_or_else(String::new, |natural| format!(" (natural {natural})"))
            ),
            Event::R6402DieChanged {
                player,
                source,
                from,
                to,
            } => format!(
                "{} changes the roll from {from} to {to} with {}",
                seat(*player),
                self.name(source.id)
            ),
            Event::R706DiceRerolled {
                player,
                source,
                from,
            } => format!(
                "{} rolls again what came up {} with {}",
                seat(*player),
                numbers(from),
                self.name(source.id)
            ),
            Event::R706DieIgnored {
                roller,
                effect: None,
                result,
                ..
            } => format!("{} ignores the lowest roll, {result}", seat(*roller)),
            Event::R706DieIgnored {
                roller,
                chooser,
                result,
                ..
            } => format!(
                "{} has a roll of {result} by {} ignored",
                seat(*chooser),
                seat(*roller)
            ),
            Event::CoinFlipped {
                player,
                won,
                call,
                side,
                coins,
                uncalled,
            } => {
                let coins = if coins.len() > 1 {
                    let sides: Vec<String> =
                        coins.iter().map(|side| self.told_plainly(side)).collect();
                    format!(" of {}", sides.join(", "))
                } else {
                    String::new()
                };
                let side = self.told_plainly(side);
                if *uncalled {
                    format!("{} flips a coin: {side}{coins}", seat(*player))
                } else {
                    format!(
                        "{} calls {} and flips {side}{coins}: {} the flip",
                        seat(*player),
                        self.told_plainly(call),
                        if *won { "wins" } else { "loses" }
                    )
                }
            }
            Event::Clashed {
                player,
                opponent,
                won,
            } => format!(
                "{} clashes with {} and {}",
                seat(*player),
                seat(*opponent),
                if *won { "wins" } else { "does not win" }
            ),
            Event::VotesFinished { ballots } => {
                let votes: Vec<String> = ballots
                    .iter()
                    .map(|(player, vote)| format!("{} for number {}", seat(*player), vote + 1))
                    .collect();
                format!("the votes: {}", votes.join(", "))
            }
            Event::RolledToVisit {
                player,
                result,
                visited,
            } => format!(
                "{} rolls {result} to visit: {}",
                seat(*player),
                self.names_of(visited.iter().copied())
            ),
            _ => return None,
        })
    }

    /// The words of piles, sectors, stickers, attractions, contraptions and colors chosen.
    fn odd_words(&self, event: &Event) -> Option<String> {
        Some(match event {
            Event::PilesReopened { player, stand } => {
                format!(
                    "{} goes back to an earlier pile, {stand} stand",
                    seat(*player)
                )
            }
            Event::R509PilesAssigned { player, piles } => {
                let piles: Vec<String> = piles
                    .iter()
                    .map(|(attacker, pile)| {
                        format!(
                            "for {}: {}",
                            self.name(*attacker),
                            self.names_of(pile.iter().copied())
                        )
                    })
                    .collect();
                format!(
                    "{} makes piles of blockers {}",
                    seat(*player),
                    piles.join("; ")
                )
            }
            Event::P170aSectorsAssigned { player, sectors } => format!(
                "{} assigns sectors: {}",
                seat(*player),
                self.told_plainly(sectors)
            ),
            Event::P170aSectorsLost => "the sectors are no more".to_owned(),
            Event::AttractionDeckShuffled { player, .. } => {
                format!("{} shuffles the Attraction deck", seat(*player))
            }
            Event::P170bContraptionDeckShuffled { player, .. } => {
                format!("{} shuffles the Contraption deck", seat(*player))
            }
            Event::P170bAssembled {
                player,
                contraption,
                sprocket,
            } => format!(
                "{} assembles {} on sprocket {sprocket}",
                seat(*player),
                self.name(*contraption)
            ),
            Event::P170bSprocketMoved { player, sprocket } => {
                format!("{}'s crank moves to sprocket {sprocket}", seat(*player))
            }
            Event::P170bCranked {
                player,
                sprocket,
                contraptions,
            } => format!(
                "{} cranks sprocket {sprocket}: {}",
                seat(*player),
                self.names_of(contraptions.iter().copied())
            ),
            Event::P170bReassembled { player, moved } => format!(
                "{} reassembles {}",
                seat(*player),
                moved.map_or_else(
                    || "nothing".to_owned(),
                    |(id, sprocket)| format!("{} on sprocket {sprocket}", self.name(id))
                )
            ),
            Event::StickerSheetsChosen { player, sheets } => {
                let sheets: Vec<String> =
                    sheets.iter().map(|sheet| (sheet + 1).to_string()).collect();
                format!(
                    "{} has the sticker sheets {}",
                    seat(*player),
                    sheets.join(", ")
                )
            }
            Event::CommanderColorChosen {
                player,
                object,
                color,
            } => format!(
                "{} chooses {} as the color of {}",
                seat(*player),
                self.told_plainly(color),
                self.name(*object)
            ),
            Event::ColorsCircled {
                player,
                object,
                colors,
            } => format!(
                "{} circles {} on {}",
                seat(*player),
                self.told_plainly(colors),
                self.name(*object)
            ),
            Event::R115Continued { source, .. } => {
                format!("what is left of {} goes on", self.name(source.id))
            }
            _ => return None,
        })
    }

    /// `words` and `value` in brackets, or nothing when the value says nothing.
    fn in_brackets(&self, words: &str, value: &impl std::fmt::Debug) -> String {
        let said = self.told_plainly(value);
        if said.is_empty() {
            said
        } else {
            format!(" ({words} {said})")
        }
    }
}

/// Numbers after each other.
fn numbers(numbers: &[u32]) -> String {
    numbers
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
