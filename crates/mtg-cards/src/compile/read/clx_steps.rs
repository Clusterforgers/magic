//! clx: the steps of an ability in the words of a clause: the joints between them, and the steps that hold others ("if
//! ...", "you may ...", "for each ...", "at the beginning of the next end step ..."). What a condition or a choice covers
//! has to show in the words: a later sentence is inside only when it names something that began there.

use std::rc::Rc;

use serde_json::{Value, json};

use super::clx_groups::{counter, owner_in};
use super::clx_names::{names_player, plain, someone, you};
use super::clx_text::{Doer, LEFT, Owed, Place, Said, words_of};
use super::clx_toward::{Script, Whole, same_verb};
use super::cly_picks::{SHOWN, plainer};

/// What stands for a step of the last sentence that "when you do" may ask about.
const DONE: &str = "done";

/// What stands for a sacrifice of yours, which "if you do" may ask about without a "may".
const GIVEN: &str = "given";

/// What stands for a "may" among what the last sentence did.
const MAY: &str = "may";

/// What stands for a choice that may take none: what "then you" does comes in any case.
pub(super) const NONE: &str = "none";

/// The most steps the other writers are asked to word as one.
const RUN: usize = 5;

/// The one entry of an effect or an ability.
pub(super) fn entry(value: &Value) -> Option<(&str, &Value)> {
    let map = value.as_object()?;
    if map.len() != 1 {
        return None;
    }
    map.iter().next().map(|(key, body)| (key.as_str(), body))
}

/// The list under the key, empty when there is none.
pub(super) fn list<'v>(body: &'v Value, key: &str) -> &'v [Value] {
    body.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The player under the key, the controller when there is none.
pub(super) fn who(body: &Value, key: &str) -> Value {
    body.get(key).cloned().unwrap_or_else(you)
}

/// Whether the value names `name` anywhere.
pub(super) fn mentions(value: &Value, name: &Value) -> bool {
    value == name
        || match value {
            Value::Object(map) => map.values().any(|child| mentions(child, name)),
            Value::Array(items) => items.iter().any(|item| mentions(item, name)),
            _ => false,
        }
}

/// The value with every number bound to a name in its place.
fn with_lets(value: &mut Value, lets: &[(String, Value)]) {
    if let Some(name) = value.get("Bound").and_then(Value::as_str)
        && let Some((_, amount)) = lets.iter().find(|(known, _)| known == name)
    {
        *value = amount.clone();
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(|child| with_lets(child, lets)),
        Value::Array(items) => items.iter_mut().for_each(|item| with_lets(item, lets)),
        _ => {}
    }
}

/// The one step that stands for the steps inside another.
fn stand_in() -> Value {
    json!([{ "Proliferate": {} }])
}

impl Script<'_> {
    /// The places after all the steps.
    pub(super) fn steps(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let plainer = plainer(effects);
        let effects = plainer.as_deref().unwrap_or(effects);
        let stays = self.other_stays(effects);
        let effects = stays.as_deref().unwrap_or(effects);
        let shaped = super::cza_shapes::shaped(effects);
        let effects = shaped.as_deref().unwrap_or(effects);
        let mut rows: Vec<Vec<Place>> = vec![Vec::new(); effects.len() + 1];
        rows[0].push(place.clone());
        self.ended(place.at, effects.first());
        'walk: for at in 0..effects.len() {
            let mut here = std::mem::take(&mut rows[at]);
            Self::few(&mut here);
            for place in here {
                // Out of work: what was read to the end already still counts.
                if !self.work() {
                    break 'walk;
                }
                if let Some(on) = Self::silent(&effects[at], &place) {
                    rows[at + 1].push(on);
                }
                // A choice is worded where the next step asks for it, never by a step after.
                let asks = |owed: &Owed| {
                    mentions(&effects[at], &json!({ "Bound": owed.name }))
                        || owed
                            .rest
                            .as_ref()
                            .is_some_and(|rest| mentions(&effects[at], &json!({ "Bound": rest })))
                };
                if !place.owed.is_empty() && !place.owed.iter().any(asks) {
                    continue;
                }
                for start in self.joints(&effects[at], &place) {
                    for (count, mut on) in self.run(&effects[at..], &start) {
                        // A choice made before a step that does not name it was made too early for the words.
                        if !on.owed.is_empty() {
                            continue;
                        }
                        on.fresh = false;
                        self.ended(on.at, effects.get(at + count));
                        if let Some(row) = rows.get_mut(at + count) {
                            row.push(on);
                        }
                    }
                }
            }
        }
        let mut last = rows.pop().unwrap_or_default();
        last.retain(|on| !on.fresh || effects.is_empty());
        Self::few(&mut last);
        last
    }

    /// The place after a step no words are for: a name, a number to keep, or a choice a later step says.
    pub(super) fn silent(effect: &Value, place: &Place) -> Option<Place> {
        let (kind, body) = entry(effect)?;
        let mut on = place.clone();
        match kind {
            "Bind" if body.get("adds") == Some(&json!(true)) => {
                Self::gathered(body, on).map(|on| super::czf_frames::note_part(body, on))
            }
            "Bind" => {
                if body.as_object()?.len() != 2 {
                    return None;
                }
                let what = plain(&body["what"]);
                let name = json!({ "Bound": body.get("as")? });
                let Some(index) = on.find(what, false) else {
                    return super::czf_frames::held_group(body, place);
                };
                let owner = on.owners.iter().find(|(known, _)| known == what).cloned();
                on.said[index].now.push(name.clone());
                Some(on.owned(&name, owner.as_ref().map(|(_, owner)| owner)))
            }
            "Let" => {
                if body.as_object()?.len() != 2 {
                    return None;
                }
                let mut amount = body.get("amount")?.clone();
                with_lets(&mut amount, &on.lets);
                on.lets.push((body.get("as")?.as_str()?.to_owned(), amount));
                Some(on)
            }
            "Performed" | "R111KeepChosen" => Some(on),
            "Move" => Self::left_on_top(body, place),
            "Choose" | "ChooseAtRandom" => {
                let mut owed = Self::owes(body)?;
                owed.random = kind == "ChooseAtRandom";
                on.owed.push(owed);
                Some(on)
            }
            _ => None,
        }
    }

    /// The choice of a `Choose` step.
    pub(super) fn owes(body: &Value) -> Option<Owed> {
        let fields = body.as_object()?;
        if fields
            .keys()
            .any(|key| !["who", "from", "count", "as", "rest_as"].contains(&key.as_str()))
        {
            return None;
        }
        Some(Owed {
            name: body.get("as")?.as_str()?.to_owned(),
            from: body.get("from")?.clone(),
            count: body.get("count").cloned().unwrap_or(json!(1)),
            who: who(body, "who"),
            may: false,
            random: false,
            rest: body
                .get("rest_as")
                .and_then(Value::as_str)
                .map(str::to_owned),
            every: false,
        })
    }

    /// The places where the next step may begin: after a period, "then", "and" or a comma.
    fn joints(&self, next: &Value, place: &Place) -> Vec<Place> {
        let mut found = self.sentences(next, place);
        let labelled: Vec<Place> = found
            .iter()
            .filter(|on| {
                self.words
                    .get(on.at.wrapping_sub(1))
                    .is_some_and(|word| word == ".")
            })
            .filter_map(|on| self.past_label(on))
            .collect();
        found.extend(labelled);
        found
    }

    /// The place a new sentence begins at behind a quote, which holds the period of the sentence it ends.
    fn behind_quote(&self, mut on: Place) -> Option<Place> {
        let quoted = on.at > 0 && self.words.get(on.at - 1).is_some_and(|word| word == "\"");
        on.doer = None;
        on.closed = false;
        on.have = false;
        on.did.clear();
        quoted.then_some(on)
    }

    /// The places [`Script::joints`] finds without a label in front of the next sentence.
    fn sentences(&self, next: &Value, place: &Place) -> Vec<Place> {
        if place.fresh {
            return vec![place.clone()];
        }
        let mut found = Vec::new();
        let inside = place.inner.as_ref().is_none_or(|known| {
            super::czf_frames::shuffles_searched(next, known, place)
                || place
                    .said
                    .iter()
                    .flat_map(|said| &said.now)
                    .chain(place.said.iter().flat_map(|said| &said.was))
                    // A target and the card are there whether or not the choice was taken.
                    .filter(|name| name.get("Bound").is_some())
                    .any(|name| !known.contains(name) && mentions(next, name))
        });
        // "If you search your library this way, shuffle" is about the search of the step before.
        let asked = &next["If"]["condition"];
        // "If you do" is about the step before, which was inside.
        let searched = asked.get("Searched").is_some() || Self::did(asked, place) == Some(true);
        if inside || searched {
            for on in self.settled(place) {
                for words in [".", ". then", ". then ,"] {
                    if let Some(mut on) = self.lit(&on, words) {
                        on.doer = None;
                        on.closed = false;
                        on.have = false;
                        // What "if you do" asks about is the sentence just before.
                        let refused = on.did.iter().any(|did| did == NONE);
                        if self.lit(&on, "if").is_none()
                            && self.lit(&on, "when").is_none()
                            && !(refused && self.lit(&on, "otherwise").is_some())
                            && !self.that_many_next(&on)
                        {
                            on.did.clear();
                        }
                        found.push(on);
                    }
                }
                found.extend(self.behind_quote(on));
            }
        }
        // "Otherwise, put it into your hand": the step asks whether the card still lies where it was before.
        if place.closed
            && let Some((_, body)) = entry(next)
            && let Some(what) = body.get("what")
            && (what.get("Bound").is_some() || list(what, "Each").len() == 2)
        {
            let mut old = place.clone();
            old.said.clone_from(&place.before);
            let there = old.still(what).or(what.get("Bound").and(Some(what)));
            let there = there.is_some_and(|name| {
                old.find(name, false).is_some_and(|at| !old.said[at].many)
                    && place.find(name, false).is_none()
            });
            if there {
                for words in [". otherwise ,", ". if you don't ,"] {
                    if let Some(mut on) = self.lit(&old, words) {
                        on.doer = None;
                        on.have = false;
                        found.push(on);
                    }
                }
                for on in self.lit(&old, ".").iter().flat_map(|on| self.not_put(on)) {
                    found.push(Place {
                        doer: None,
                        have: false,
                        ..on
                    });
                }
            }
        }
        if place.closed && place.did.iter().any(|did| did == NONE) {
            // "You may put a card from among them onto the battlefield, then you put the rest on the bottom".
            found.extend(
                self.lit(place, ", then")
                    .filter(|on| self.lit(on, "you").is_some()),
            );
        }
        if place.closed && Self::skips(next) {
            // "... at the beginning of the next end step and you skip your next draw step": it names its own doer.
            found.extend(
                self.lit(place, "and")
                    .filter(|on| self.lit(on, "you skip").is_some()),
            );
        }
        if !place.closed {
            for words in [
                ", then",
                ", and then",
                "and then",
                ", and",
                "and",
                ",",
                "then",
            ] {
                found.extend(self.lit(place, words));
            }
        }
        found
    }

    /// The places after the first step, or after several said as one, with how many that were.
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    pub(super) fn run(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let raw = effects;
        let mut effects = effects.to_vec();
        if !place.lets.is_empty() {
            for step in &mut effects {
                with_lets(step, &place.lets);
            }
        }
        let effects = effects.as_slice();
        let place = &Place {
            by_name: false,
            ..place.clone()
        };
        let mut found: Vec<(usize, Place)> = Vec::new();
        let Some((kind, body)) = effects.first().and_then(entry) else {
            // A step that is a name alone ("EndTurn") has only the words of the table.
            return match effects.first() {
                Some(Value::String(_)) => self.worded_steps(effects, place),
                _ => found,
            };
        };
        // "Return it to the battlefield. It's a Spirit in addition to its other types": one step, said as two.
        if let Some(two) = super::clread5_enters_as::entered_as(&effects[0]) {
            for on in self.steps(&two, place) {
                found.push((1, Self::told(&effects[..1], on)));
            }
            found.extend(self.worded_steps(effects, place));
            return found;
        }
        found.extend(self.once_more(effects, place));
        // "You may put a creature card from your hand onto the battlefield": the choice may take none.
        let maybe = place.owed.iter().any(|owed| {
            !owed.may
                && owed.count.get("min") == Some(&json!(0))
                && mentions(&effects[0], &json!({ "Bound": owed.name }))
        });
        if maybe {
            let chooser = place
                .owed
                .iter()
                .find(|owed| !owed.may)
                .map(|owed| owed.who.clone());
            for mut on in chooser.map_or_else(Vec::new, |who| self.may(&who, place)) {
                on.owed.iter_mut().for_each(|owed| owed.may = true);
                for (count, mut on) in self.run(effects, &on) {
                    on.closed = true;
                    on.have = false;
                    on.did.push(NONE.to_owned());
                    found.push((count, on));
                }
            }
        }
        let one = match kind {
            "If" => {
                let mut found = self.if_step(body, place);
                if list(body, "otherwise").is_empty() {
                    // Nothing was named either where the condition did not hold.
                    let steps = list(body, "then");
                    for on in &mut found {
                        on.did = super::czf_frames::last_names(steps, on);
                    }
                }
                if let Some(turned) = Self::turned(body) {
                    found.extend(self.if_step(&turned, place));
                }
                if let Some(same) = Self::of_its_kind(body, place) {
                    found.extend(self.if_step(&same, place));
                }
                found.extend(self.if_you_cant(body, place));
                if let Some(way) = super::czf_frames::one_or_other(body) {
                    found.extend(self.may_or(body.get("condition"), way, place));
                }
                found.extend(self.hurt_creature(body, place));
                found.extend(self.exiles_discarded(&effects[0], place));
                found
            }
            "Exile" => {
                let mut found = self.exiles_discarded(&effects[0], place);
                if Self::fields(body, &["what"]).is_some() {
                    for on in self.doing(&you(), "exile", place) {
                        found.extend(Self::places(self.graveyards_of_targets(&body["what"], &on)));
                    }
                }
                found
            }
            "Either" => {
                let mut found = self.one_way(body, place);
                found.extend(self.may_or(None, body, place));
                found
            }
            "May" => self.may_step(body, place),
            "Pay" => {
                let mut found = self.pay_step(&effects[0], body, place);
                found.extend(self.unless(body, place));
                found.extend(self.unless_and(body, place));
                found.extend(self.offered(body, place));
                found
            }
            "RepeatEach" => {
                let mut found = self.each_step(body, place);
                found.extend(self.with_the_held(body, place));
                found.extend(self.casts_a_copy(body, place));
                found.extend(self.each_target(body, place));
                found.extend(self.each_vote(body, place));
                if let Some((body, on)) = self.starting_with_you(body, place) {
                    found.extend(self.each_step(&body, &on));
                }
                found
            }
            "DelayedTrigger" => {
                let mut found = self.later_step(&effects[0], body, place);
                found.extend(self.control_lost(body, place));
                found.extend(self.at_end_of_combat(body, place));
                found
            }
            "Reflexive" => self.when_step(body, place),
            "Together" => {
                let mut found = self.together(body, place);
                found.extend(self.both_hurt(body, place));
                found
            }
            "Choose" => self.choose_step(body, place),
            "Sacrifice" => {
                let mut found = self.sacrifice(body, place);
                found.extend(self.sacrifice_mine(body, place));
                found.extend(self.sacrifices_for_each(body, place));
                found.extend(self.sacrifices_theirs(body, place));
                found.extend(self.sacrifices_all_other(body, place));
                found
            }
            "Move" => {
                let mut found = self.each_returns(body, place);
                found.extend(self.each_takes_back(body, place));
                found.extend(self.the_uncast(body, place));
                found.extend(self.to_their_hands_all(body, place));
                found.extend(self.top_creature_returns(body, place));
                found
            }
            "ExileHidden" => self.hand_face_down(body, place),
            "RemoveAllCounters" => self.remove_all(body, place),
            "SetLife" => self.double_life(body, place),
            "Shuffle" => self.shuffle(body, place),
            "Search" => self.search(body, place),
            "Reveal" => {
                let mut found = self.show_hand(body, place);
                found.extend(self.reveal(body, place));
                found
            }
            "OneOf" => {
                let mut found = self.unless_either(body, place);
                found.extend(self.counter_on_or_off(body, place));
                found.extend(self.may_have_you(body, place));
                found
            }
            "AddMana" => self.mana_of_the_land(body, place),
            "Attach" => self.attach(body, place),
            "ChooseValue" => self.choose_value(body, place),
            "Modal" => self.modal(body, place),
            "Continuous" => {
                let mut found = self.step_changes(body, place);
                found.extend(self.becomes(body, place));
                found.extend(self.named_changes(body, place));
                found.extend(self.stays_tapped(body, place));
                found.extend(self.protected_by_choice(body, place));
                found.extend(self.changed_if(kind, body, place));
                found.extend(self.takes_control(body, place));
                found.extend(self.to_the_most_life(body, place));
                found
            }
            "R6602CreateAttached" => self.role_step(body, place),
            "Rule" => {
                let mut found = self.cast_step(body, place);
                found.extend(self.permits(body, true, place));
                found.extend(self.silenced(body, place));
                found.extend(self.spells_for_a_time(body, place));
                found.extend(self.must_attack(body, place));
                found
            }
            "PutCounters" => {
                let mut found = self.changed_if(kind, body, place);
                found.extend(self.more_counters(body, place));
                found
            }
            "ChangeTargets" => self.chooses_new_targets(body, place),
            "ChooseAtRandom" => self.choose_at_random(body, place),
            "RemoveCounters" => self.remove_every(body, place),
            "Unattach" => self.unattach_all(body, place),
            "Destroy" | "Tap" | "Untap" => self.changed_if(kind, body, place),
            "CastFromZone" | "P160CastWithin" => {
                let mut found = Vec::new();
                if kind == "CastFromZone" {
                    found.extend(self.cast_now(body, place));
                }
                if found.is_empty() {
                    found.extend(self.casts(kind, body, place));
                }
                found
            }
            "CopyCard" => self.copy_card(body, place),
            "Shield" => {
                let mut found = self.exiled_instead(body, place);
                found.extend(self.exiled_anyway(body, place));
                found.extend(self.prevented(body, place));
                found
            }
            "FlipCoin" => self.flipped(body, place),
            "RollDice" => self.rolls(body, place),
            "Seek" => self.seek(body, place),
            "CreateToken" => {
                let mut found = self.tapped_token(body, place);
                found.extend(self.a_number_of_tokens(body, place));
                let sized = self.a_sized_token(body, place).into_iter();
                found.extend(sized.map(|on| Self::told(&effects[..1], on)));
                // The copies are the last thing named, whatever their exceptions are.
                let copies = [
                    self.copy_tokens(body, place),
                    self.copies_of_each(body, place),
                    self.copy_of_every(body, place),
                    self.cle3_enters_with(body, place),
                ];
                let copies = copies.into_iter().flatten();
                found.extend(copies.map(|on| Self::told(&effects[..1], on)));
                found.extend(self.token_then_has(body, place));
                if found.is_empty() {
                    let made = self.token_by_parts(body, place).into_iter();
                    found.extend(made.map(|on| Self::told(&effects[..1], on)));
                }
                found
            }
            "DealDamage" => {
                let mut found = self.divided(body, place);
                found.extend(self.hurts_its_like(body, place));
                found
            }
            "TurnFaceUp" => self.cle3_turned_up(body, place),
            "Draw" | "Mill" | "LoseLife" | "GainLife" => self.counted_step(kind, body, place),
            "BecomeCopy" => self.becomes_a_copy(body, place),
            "Fight" => self.each_other(body, place),
            "CopySpell" | "CopyAbility" => self.copies_a_spell(body, place),
            "Discard" => {
                let mut found = self.taken(body, place);
                found.extend(self.up_to(body, place));
                found.extend(self.discards(body, place));
                found.extend(self.counted_step("Discard", body, place));
                found.extend(self.discard_all(body, place));
                found
            }
            _ => Vec::new(),
        };
        // The card keeps the tokens in mind for "the tokens created with it": no words of their own.
        let one_step = 1 + super::czd_instead::tokens_kept(effects);
        found.extend(one.into_iter().map(|on| (one_step, on)));
        found.extend(self.instead(effects, place));
        found.extend(self.if_it_is(effects, place));
        found.extend(self.does_it(effects, place).into_iter().map(|on| (1, on)));
        found.extend(
            self.chosen_source(effects, place)
                .into_iter()
                .map(|on| (2, on)),
        );
        found.extend(self.blight(effects, place).into_iter().map(|on| (2, on)));
        found.extend(self.owner_puts(effects, place));
        found.extend(self.until(effects, place));
        found.extend(self.keeps(effects, place));
        found.extend(self.all_at_once(effects, place));
        found.extend(self.shuffled_in(effects, place));
        found.extend(self.deals(effects, place));
        found.extend(self.seated(effects, place));
        found.extend(
            self.two_counters(effects, place)
                .into_iter()
                .map(|on| (2, on)),
        );
        if let Some(both) = Self::either(effects) {
            found.extend(self.if_step(&both, place).into_iter().map(|on| (2, on)));
        }
        if Self::populates(effects) {
            for mut on in self.doing(&you(), "populate", place) {
                on.did.push(DONE.to_owned());
                found.push((2, on));
            }
        }
        found.extend(
            self.cle3_flips(effects, place)
                .into_iter()
                .map(|on| (2, on)),
        );
        if matches!(kind, "LookAtTop" | "ExileHidden" | "ExileTop") {
            found.extend(self.exiled_face_down(effects, place));
            found.extend(self.looks_and_plays(effects, place));
        }
        if kind == "LookAtTop" {
            found.extend(self.look(effects, place));
        }
        if kind == "Move" {
            found.extend(self.move_step(effects, place));
        }
        for count in 1..=RUN.min(effects.len()) {
            let steps = &effects[..count];
            // "When you do" asks about the step before it alone, which the other writers leave open.
            if count > 1
                && steps[count - 1].get("Reflexive").is_some()
                && steps[count - 2].get("If").is_some()
            {
                break;
            }
            if Self::too_early(steps) {
                break;
            }
            // A name the last of them would leave unsaid is no wording of theirs.
            let bare = Self::unnamed(steps);
            for on in self.step_leaf(bare.as_deref().unwrap_or(steps), place) {
                found.push((count, Self::told(steps, on)));
            }
            let mut doers = self.doers(steps, place);
            doers.extend(self.owners_do(steps, place));
            for (who, on) in doers {
                for on in self.step_by(bare.as_deref().unwrap_or(steps), &who, &on) {
                    found.push((count, Self::told(steps, on)));
                }
            }
        }
        found.extend(self.worded_steps(effects, place));
        found.extend(self.shares_verb(effects, place));
        self.of_their_choice(effects, place, &mut found);
        found.extend(self.both_do(effects, place));
        found.extend(self.either_zone(effects, place));
        found.extend(self.exile_chosen(effects, place));
        found.extend(self.chooses_and(effects, place));
        found.extend(self.more_kept_instead(effects, place));
        found.extend(self.more_instead_of(effects, place));
        found.extend(self.one_and_or_one(effects, place));
        found.extend(self.next_spell_for_less(effects, place));
        found.extend(self.discards_for_as_many(effects, place));
        found.extend(self.color_of_its_controller(effects, place));
        let for_good = self.destroyed_for_good(&effects[0], place);
        found.extend(for_good.into_iter().map(|on| (1, on)));
        found.extend(self.becomes_and_gets(effects, place).map(|on| (2, on)));
        if let Some(ends) = self.a_number_of_cards(kind, body, place) {
            let after = ends.into_iter();
            found.extend(after.map(|on| (1, Self::told(&effects[..1], on))));
        }
        found.extend(self.top_of_the_shuffled(effects, place));
        found.extend(self.keyword_by_x(effects, place));
        found.extend(self.exiled_with(effects, place));
        found.extend(self.one_of_each(effects, place));
        found.extend(self.casts_one_of_each(effects, place));
        found.extend(self.rounds_each_time(effects, place));
        found.extend(self.named_group(effects, place));
        let first = &effects[0];
        let alone = [
            self.loses_half(first, place),
            self.exiles_again(first, place),
            self.another_hides(first, place),
        ];
        found.extend(alone.into_iter().flatten().map(|on| (1, on)));
        found.extend(self.that_much(&raw[0], place).into_iter().map(|on| (1, on)));
        for (count, on) in &mut found {
            *on = Self::noted(&raw[..*count], place, on.clone());
            super::czf_frames::note_searched(&raw[..*count], on);
            // Whoever worded it, a joint would leave open what the "if" or "may" covers.
            on.closed |= super::czd_joints::open(raw, *count);
        }
        self.tied(place, found)
    }

    /// Whether a choice is made before a step that does not ask for it: the other writers may word it where it is used.
    fn too_early(steps: &[Value]) -> bool {
        steps.windows(2).any(|pair| {
            let Some(("Choose" | "ChooseAtRandom", body)) = entry(&pair[0]) else {
                return false;
            };
            let asks = body
                .get("as")
                .is_some_and(|name| mentions(&pair[1], &json!({ "Bound": name })));
            let silent = entry(&pair[1]).is_some_and(|(kind, _)| {
                matches!(kind, "Choose" | "ChooseAtRandom" | "Bind" | "Let")
            });
            !asks && !silent
        })
    }

    /// The steps without the names only later steps use, when they have any: they change no word.
    fn unnamed(steps: &[Value]) -> Option<Vec<Value>> {
        let mut steps = steps.to_vec();
        let mut changed = false;
        for at in 0..steps.len() {
            let Some((kind, body)) = entry(&steps[at]) else {
                continue;
            };
            let optional = matches!(
                kind,
                "CreateToken"
                    | "Exile"
                    | "Move"
                    | "Destroy"
                    | "Sacrifice"
                    | "Discard"
                    | "Mill"
                    | "Tap"
                    | "Untap"
            );
            let Some(name) = body.get("as").and_then(Value::as_str).filter(|_| optional) else {
                continue;
            };
            let (kind, name) = (kind.to_owned(), name.to_owned());
            let used = steps
                .iter()
                .any(|step| step.to_string().contains(&format!("\"Bound\":\"{name}")));
            if !used && let Some(fields) = steps[at][&kind].as_object_mut() {
                fields.remove("as");
                changed = true;
            }
        }
        changed.then_some(steps)
    }

    /// "Target opponent reveals their hand": the hand is what "from it" means after.
    fn show_hand(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let sel = list(&body["what"], "Each");
        let (true, Some(owner)) = (
            sel.len() == 2 && body["what"]["Each"].is_array(),
            owner_in(sel),
        ) else {
            return found;
        };
        if !sel.contains(&json!({ "In": "Hand" })) || Self::fields(body, &["what"]).is_none() {
            return found;
        }
        for on in self.doing(owner, "reveal", place) {
            for on in self.owner(owner, &on) {
                if let Some(on) = self.lit(&on, "hand") {
                    found.push(on.saying(Said {
                        now: vec![json!({ "Hand": owner })],
                        was: Vec::new(),
                        nouns: Vec::new(),
                        many: false,
                        player: false,
                    }));
                }
            }
        }
        found
    }

    /// "You choose a nonland card from it. That player discards that card".
    fn taken(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = ["who", "filter", "by", "as", "optional"];
        if Self::fields(body, &known).is_none() || body.get("by") != Some(&you()) {
            return Vec::new();
        }
        let owner = who(body, "who");
        let hand = json!({ "Hand": owner });
        let mut found = Vec::new();
        let optional = body.get("optional") == Some(&json!(true));
        let starts = if optional {
            self.may(&you(), place)
        } else {
            vec![place.clone()]
        };
        let joints: &[&str] = if optional {
            &[". if you do ,"]
        } else {
            &[".", ", then", "and"]
        };
        for on in starts
            .iter()
            .flat_map(|on| self.doing(&you(), "choose", on))
        {
            for (on, nouns) in self.of_hand(list(body, "filter"), &hand, &on) {
                let name = json!({ "Bound": body.get("as").cloned().unwrap_or(json!("?taken")) });
                let on = on.owned(&name, Some(&owner)).saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns,
                    many: false,
                    player: false,
                });
                for joint in joints {
                    let Some(mut on) = self.lit(&on, joint) else {
                        continue;
                    };
                    on.doer = None;
                    for on in self.doing(&owner, "discard", &on) {
                        for (on, _) in self.object(&name, &on) {
                            let step = json!({ "Discard": body });
                            found.push(Self::told(std::slice::from_ref(&step), on));
                        }
                    }
                }
            }
        }
        found
    }

    /// "A creature card from it", of the hand a step before revealed.
    pub(super) fn of_hand(
        &self,
        sel: &[Value],
        hand: &Value,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        if Self::only(hand, place).is_none() {
            return Vec::new();
        }
        let mut card = sel.to_vec();
        card.push(json!({ "In": "Pile" }));
        let mut found: Vec<(Place, Vec<String>)> = self
            .one_of(&card, false, place)
            .into_iter()
            .filter_map(|(on, nouns)| self.lit(&on, "from it").map(|on| (on, nouns)))
            .collect();
        // "A card from it with mana value 3 or greater".
        for (at, item) in sel.iter().enumerate() {
            let mut rest = card.clone();
            rest.remove(at);
            for (on, nouns) in self.one_of(&rest, false, place) {
                if let Some(on) = self.lit(&on, "from it") {
                    let ends = self.clause(item, false, &on);
                    found.extend(ends.into_iter().map(|on| (on, nouns.clone())));
                }
            }
        }
        found
    }

    /// "Look at the top four cards of your library", "that player reveals the top card of their library".
    fn look(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let body = &effects[0]["LookAtTop"];
        if Self::fields(body, &["who", "count", "as"]).is_none() {
            return found;
        }
        let owner = who(body, "who");
        let name = json!({ "Bound": body["as"] });
        let count = body.get("count").cloned().unwrap_or(json!(1));
        let revealed = effects.get(1) == Some(&json!({ "Reveal": { "what": name } }));
        let mut starts = Vec::new();
        for on in self.doing(&you(), "look", place) {
            starts.extend(self.lit(&on, "at").map(|on| (1, on)));
        }
        if revealed {
            for doer in [you(), owner.clone()] {
                starts.extend(
                    self.doing(&doer, "reveal", place)
                        .into_iter()
                        .map(|on| (2, on)),
                );
                if owner == you() {
                    break;
                }
            }
        }
        for (steps, on) in starts {
            // "Look at that many cards from the top of your library": as many as the event is about.
            let mut counted: Vec<Place> = (count == "Triggering")
                .then(|| self.lit(&on, "that many cards from the top of"))
                .flatten()
                .into_iter()
                .collect();
            if let Some(on) = self.lit(&on, "the top") {
                if count == json!(1) {
                    counted.extend(self.lit(&on, "card of"));
                } else {
                    let after = self.number(&count, &on);
                    counted.extend(after.iter().filter_map(|on| self.lit(on, "cards of")));
                }
            }
            for on in counted {
                for on in self.owner(&owner, &on) {
                    if let Some(on) = self.lit(&on, "library") {
                        let mut on = Self::told(&effects[..1], on);
                        if steps == 2
                            && let Some(said) = on.said.last_mut()
                        {
                            said.nouns.push("revealed card".to_owned());
                        }
                        found.push((steps, on));
                    }
                }
            }
        }
        found
    }

    /// "Search your library for a creature card", "search target opponent's library for ... , reveal it".
    fn search(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = ["who", "of", "filter", "count", "reveal", "as", "also"];
        if Self::fields(body, &known).is_none() {
            return Vec::new();
        }
        let wheres = super::cly_picks::searched(body);
        let searcher = who(body, "who");
        let of = body.get("of").cloned().unwrap_or_else(|| searcher.clone());
        let filter = list(body, "filter");
        let count = body.get("count").cloned();
        let one = count.is_none();
        let name = json!({ "Bound": body["as"] });
        let mut found = Vec::new();
        for on in self.doing(&searcher, "search", place) {
            for on in self.owner(&of, &on) {
                let Some(on) = wheres.iter().find_map(|words| self.lit(&on, words)) else {
                    continue;
                };
                let mut card = filter.to_vec();
                if body.get("also").is_some() {
                    // Whose zones they are says whose cards.
                    card.retain(|item| *item != json!({ "OwnedBy": of }));
                }
                card.push(json!({ "In": "Pile" }));
                let heads: Vec<(Place, Vec<String>, bool)> = if one {
                    self.one_of(&card, false, &on)
                        .into_iter()
                        .map(|(on, nouns)| (on, nouns, false))
                        .collect()
                } else {
                    self.how_many(count.as_ref(), &on)
                        .into_iter()
                        .flat_map(|(on, many)| {
                            self.group(&card, many, &on)
                                .into_iter()
                                .map(move |(on, nouns)| (on, nouns, many))
                        })
                        .collect()
                };
                for (on, nouns, many) in heads {
                    let on = on.owned(&name, Some(&of)).saying(Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many,
                        player: false,
                    });
                    if body.get("reveal").is_none() {
                        found.push(on);
                        continue;
                    }
                    for joint in [
                        ", reveal",
                        "and reveal",
                        ". reveal",
                        ", reveals",
                        "and reveals",
                    ] {
                        if let Some(on) = self.lit(&on, joint) {
                            found.extend(self.object(&name, &on).into_iter().map(|(on, _)| on));
                        }
                    }
                }
            }
        }
        found
    }

    /// "Choose one —" and a line for each mode, the header from the other writers. A mode has its own targets, and
    /// nothing named in one is known in the next.
    fn modal(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut frame = body.clone();
        let modes = list(body, "modes");
        let known = [
            "modes",
            "choose",
            "repeat",
            "at_random",
            "once_each_turn",
            "once_ever",
            "all_if",
            "different_players",
            "mode_costs",
            "who",
        ];
        // "An opponent chooses one": that opponent is "that player" in every mode.
        let others = match body.get("who") {
            None => false,
            Some(who) if who == "Opponents" && Self::fields(body, &["modes", "who"]).is_some() => {
                true
            }
            Some(_) => return Vec::new(),
        };
        let chooser = || someone(&json!("ModesChooser"), "opponent", false);
        let place = &if others {
            place.clone().saying(chooser())
        } else {
            place.clone()
        };
        let priced = super::czh_modes::priced_marks(body);
        if Self::fields(body, &known).is_none()
            || (body.get("mode_costs").is_some() && priced.is_none())
            || (priced.is_some()
                && Self::fields(body, &["modes", "choose", "mode_costs"]).is_none())
            || !self.targets.is_empty()
            || !place.owed.is_empty()
        {
            return Vec::new();
        }
        let plain = (0..modes.len())
            .map(|at| json!({ "effects": [{ "GainLife": { "amount": 31 + at } }] }));
        frame["modes"] = plain.collect();
        let mut ends: Vec<Place> = match &priced {
            Some((header, _)) => self.lit(place, header).into_iter().collect(),
            None if others => Vec::new(),
            None => self.more_modes(body, place),
        };
        let apart = frame.get("different_players") == Some(&json!(true));
        if let Some(fields) = frame.as_object_mut() {
            fields.remove("different_players");
            fields.remove("who");
        }
        // Each mode has one player to aim at when they must be different ones.
        let aimed = |at: &str| {
            modes.iter().all(|mode| {
                matches!(list(mode, "targets"), [one] if one["what"] == at && one.get("bounds").is_none())
            })
        };
        if apart && !aimed("Player") && !aimed("Opponent") {
            return Vec::new();
        }
        // Different opponents to aim at are no more than there are, whatever the most may be.
        if apart && aimed("Opponent") && body["choose"]["max"] == json!({ "Players": "Opponents" })
        {
            frame["choose"]["max"] = json!(modes.len());
        }
        let headers = if priced.is_some() {
            Rc::default()
        } else {
            self.leaf(&json!({ "Spell": { "effects": [{ "Modal": frame }] } }))
        };
        for words in headers.iter() {
            let head = words.iter().position(|word| word == "•").unwrap_or(0);
            let Some(said) = modal_header(&words[..head].join(" "), others, apart) else {
                continue;
            };
            if let Some(on) = self.lit(place, &said).filter(|_| head > 0)
                && !ends.iter().any(|known| known.at == on.at)
            {
                ends.push(on);
            }
        }
        for (index, mode) in modes.iter().enumerate() {
            if Self::fields(mode, &["label", "targets", "effects"]).is_none() {
                return Vec::new();
            }
            let own = priced.as_ref().and_then(|(_, marks)| marks.get(index));
            ends = self.one_mode(mode, (index, own), &ends, place);
        }
        ends.into_iter()
            .map(|on| Place {
                at: on.at,
                closed: true,
                ..place.clone()
            })
            .collect()
    }

    /// The line of one mode after each of `ends`: its mark (its `own` one with a cost), its name and what it does.
    fn one_mode(
        &self,
        mode: &Value,
        (index, own): (usize, Option<&String>),
        ends: &[Place],
        place: &Place,
    ) -> Vec<Place> {
        let mark = own.map_or("•", String::as_str);
        let marks = if index == 0 {
            vec![mark.to_owned()]
        } else {
            vec![format!(". {mark}"), mark.to_owned()]
        };
        let label = mode.get("label").filter(|_| own.is_none());
        let mut next: Vec<Place> = Vec::new();
        for on in ends
            .iter()
            .flat_map(|end| marks.iter().filter_map(|mark| self.lit(end, mark)))
        {
            let on = match label.and_then(Value::as_str) {
                Some(label) => self.lit(&on, &format!("{} —", words_of(label).join(" "))),
                None => Some(on),
            };
            let Some(on) = on else { continue };
            let start = Place {
                said: place.said.clone(),
                x: place.x.clone(),
                ..Place::start(on.at)
            };
            for on in self.body(mode, &start) {
                if !next.iter().any(|known| known.at == on.at) {
                    next.push(on);
                }
            }
        }
        next
    }

    /// "Choose one. If this spell was kicked, choose any number instead.": the header of modes with more in one case.
    fn more_modes(&self, body: &Value, place: &Place) -> Vec<Place> {
        let modes = list(body, "modes").len();
        let choose = &body["choose"];
        let (least, most) = (&choose["min"], &choose["max"]["When"]);
        let case = |all: &Value| {
            (all.get("otherwise") == Some(&json!(1))).then(|| all.get("condition").cloned())?
        };
        let (condition, words) = if let Some(condition) = body.get("all_if") {
            // Which of these are chosen is up to the player, so all of two are both.
            let words = match (choose.is_null(), modes) {
                (true, 2) => "you may choose both instead .",
                (true, _) if condition == "Kicked" => "choose any number instead .",
                _ => return Vec::new(),
            };
            (condition.clone(), words)
        } else if let Some(condition) = case(most) {
            if most["then"] != json!(modes) {
                return Vec::new();
            }
            let none = least["When"]["then"] == json!(0)
                && case(&least["When"]).as_ref() == Some(&condition);
            let words = match (modes, none) {
                (2, false) if *least == json!(1) => "you may choose both instead .",
                (_, true) => "choose any number instead .",
                _ => return Vec::new(),
            };
            (condition, words)
        } else {
            return Vec::new();
        };
        let known = ["modes", "choose", "all_if"];
        let Some(on) = self
            .lit(place, "choose one . if")
            .filter(|_| Self::fields(body, &known).is_some())
        else {
            return Vec::new();
        };
        let commander = json!({ "Compare": {
            "left": { "Count": ["Commander", { "ControlledBy": "You" }] }, "op": "Ge", "right": 1
        } });
        let mut ends = self.condition(&condition, &on);
        if condition == commander {
            ends.extend(self.lit(&on, "you control a commander as you cast ~"));
            ends.extend(self.lit(&on, "you control a commander"));
        }
        ends.iter()
            .filter_map(|on| self.lit(&self.lit(on, ",")?, words))
            .collect()
    }

    /// "Populate": a creature token chosen and copied (CR 701.36).
    fn populates(effects: &[Value]) -> bool {
        let (Some(choose), Some(create)) = (effects.first(), effects.get(1)) else {
            return false;
        };
        let name = &choose["Choose"]["as"];
        *choose
            == json!({ "Choose": {
                "from": { "Each": [{ "Type": "Creature" }, "Token", { "ControlledBy": "You" }] },
                "as": name,
            } })
            && *create
                == json!({ "CreateToken": { "token": { "CopyOf": { "of": { "Bound": name } } } } })
    }

    /// Two conditions in a row, the second true just when the first is not, as one with "otherwise".
    fn either(effects: &[Value]) -> Option<Value> {
        let (first, second) = (effects.first()?.get("If")?, effects.get(1)?.get("If")?);
        if first.get("otherwise").is_some() || second.get("otherwise").is_some() {
            return None;
        }
        let (yes, no) = (first.get("condition")?, second.get("condition")?);
        if super::cza_shapes::moved_or_not(yes, no) {
            return Some(
                json!({ "condition": yes, "then": first["then"], "otherwise": second["then"] }),
            );
        }
        let count = |condition: &Value| {
            let fields = condition.get("CountOf")?;
            Some((
                fields.get("subject")?.clone(),
                fields.get("selector")?.clone(),
                fields.get("op")?.as_str()?.to_owned(),
                fields.get("right")?.as_i64()?,
            ))
        };
        let opposite = no.get("Not") == Some(yes)
            || super::cza_shapes::either_tapped(yes, no)
            || match (count(yes), count(no)) {
                (Some((a, sel, op, one)), Some((b, other, not, zero))) => {
                    a == b
                        && sel == other
                        && one == 1
                        && matches!(op.as_str(), "Ge" | "Eq")
                        && ((not == "Eq" && zero == 0) || (not == "Lt" && zero == 1))
                }
                _ => false,
            };
        // The first case must leave alone what the second condition asks about, or the second its steps.
        let then = json!(first.get("then")?);
        let subject = yes
            .get("CountOf")
            .or_else(|| yes.get("Matches"))?
            .get("subject")?
            .clone();
        let quiet = ![
            "\"Move\"",
            "\"Exile\"",
            "\"Destroy\"",
            "\"Sacrifice\"",
            "\"Continuous\"",
            "\"Tap\"",
            "\"Untap\"",
        ]
        .iter()
        .any(|kind| then.to_string().contains(kind));
        let guarded = list(second, "then").iter().all(|step| {
            entry(step).is_some_and(|(_, body)| {
                list(&body["what"], "Each").contains(&json!({ "Is": subject }))
                    && body["what"].to_string().contains("\"In\"")
            })
        });
        (opposite && (quiet || guarded))
            .then(|| json!({ "condition": yes, "then": then, "otherwise": second["then"] }))
    }

    /// The other players who can be said to do these steps: who chooses what they name, or who does them already.
    fn doers(&self, steps: &[Value], place: &Place) -> Vec<(Value, Place)> {
        let chooser = place
            .owed
            .iter()
            .find(|owed| {
                steps
                    .iter()
                    .any(|step| mentions(step, &json!({ "Bound": owed.name })))
            })
            .map(|owed| owed.who.clone())
            .filter(|who| *who != you());
        let mut found = Vec::new();
        if let Some(who) = chooser {
            if let Some(doer) = place.doer.as_ref().filter(|doer| doer.who == who) {
                found.push((doer.who.clone(), place.clone()));
            }
            for (mut on, bare) in self.player(&who, place) {
                on.doer = Some(Doer {
                    who: who.clone(),
                    bare,
                });
                found.push((who.clone(), on));
            }
        }
        found
    }

    /// What the steps named and moved, as the clause may name it after.
    #[allow(clippy::too_many_lines)]
    pub(super) fn told(steps: &[Value], mut place: Place) -> Place {
        for step in steps {
            let Some((kind, body)) = entry(step) else {
                continue;
            };
            if kind == "If" {
                // "Sacrifice it if it has five or more counters on it. When you do, ...".
                let did = match list(body, "otherwise") {
                    [] => list(body, "then").last().and_then(entry),
                    _ => None,
                };
                let did = did.and_then(|(_, body)| body.get("as")?.as_str());
                place.did = did.map(str::to_owned).into_iter().collect();
                continue;
            }
            super::czc_done::note_move(kind, body, &mut place);
            let new = body.get("as").and_then(Value::as_str);
            // What a step makes without a name is still the last thing named.
            let name = new.map_or_else(
                || {
                    matches!(
                        kind,
                        "CreateToken"
                            | "R6602CreateAttached"
                            | "Search"
                            | "RevealUntil"
                            | "ExileTop"
                            | "LookAtTop"
                    )
                    .then(|| json!({ "Unnamed": kind }))
                },
                |name| Some(json!({ "Bound": name })),
            );
            place.did.push(DONE.to_owned());
            if matches!(kind, "GainLife" | "LoseLife")
                && let Some(amount) = body.get("amount")
                && !amount.is_number()
                && !amount.to_string().contains("Life")
            {
                place
                    .lets
                    .push((super::cly_again::LIFE.to_owned(), amount.clone()));
            }
            if matches!(kind, "LookAtTop" | "Mill" | "ExileTop")
                && let Some(new) = new
            {
                let count = body.get("count").cloned().unwrap_or(json!(1));
                place.lets.push((format!("{SHOWN}{new}"), count));
            }
            if let Some(only) = body["rule"]["MayCast"].get("only") {
                let card = super::clx_names::plain(only).clone();
                place
                    .lets
                    .push((super::clz_exiles::MAY_CAST.to_owned(), card));
            }
            if let Some(excess) = body["excess"].get("as") {
                place
                    .lets
                    .push((super::clz_amounts::EXCESS.to_owned(), excess.clone()));
            }
            if kind == "Sacrifice" && who(body, "who") == you() {
                place.did.push(GIVEN.to_owned());
            }
            place.did.extend(new.map(str::to_owned));
            if let [one] = list(body, "mods")
                && let Some(who) = one.get("SetController")
            {
                place
                    .did
                    .push(super::cza_taken::given(&body["affected"], who));
            }
            if let Some(shown) = body.get("revealed_as") {
                let shown = json!({ "Bound": shown });
                place
                    .lets
                    .push((super::clz_amounts::REVEALED.to_owned(), shown.clone()));
                let mut nouns = ["rest", "card", "revealed card"]
                    .map(str::to_owned)
                    .to_vec();
                // The card found is one of those shown: once it moved, the name means the others.
                nouns.extend(new.map(|found| format!("{LEFT} {found}")));
                place = place.owned(&shown, Some(&who(body, "who"))).saying(Said {
                    now: vec![shown],
                    was: Vec::new(),
                    nouns,
                    many: true,
                    player: false,
                });
            }
            if let Some(said) = super::clz_lasting::changed_group(kind, body)
                && place.find(&said.now[0], false).is_none()
            {
                place = place.saying(said);
            }
            let gone = matches!(kind, "Exile" | "Move" | "Destroy" | "Sacrifice" | "Discard");
            if let Some(what) = body.get("what").or_else(|| body.get("on"))
                && let Some(index) = place.find(plain(what), false)
            {
                let old = plain(what).clone();
                let owner = place
                    .owners
                    .iter()
                    .find(|(known, _)| *known == old)
                    .map_or_else(|| json!({ "OwnerOf": old }), |(_, owner)| owner.clone());
                let here = place
                    .zones
                    .iter()
                    .any(|(known, zone)| *known == old && zone == "Battlefield")
                    || super::clz_piles::on_the_battlefield(&old);
                let said = &mut place.said[index];
                if gone {
                    let now = std::mem::take(&mut said.now);
                    for name in now {
                        if !said.was.contains(&name) {
                            said.was.push(name);
                        }
                    }
                    if !said.nouns.iter().any(|noun| noun == "card") {
                        said.nouns.push("card".to_owned());
                    }
                    let done = done(kind);
                    if !done.is_empty() {
                        said.nouns.push(format!("{done} card"));
                        said.nouns
                            .extend(super::clz_piles::done_nouns(done, &said.nouns));
                    }
                }
                if kind == "Tap" && name.is_some() {
                    said.nouns.push("tapped card".to_owned());
                }
                if kind == "Move" && body["to"] == "Hand" && here {
                    said.nouns
                        .extend(super::clz_piles::done_nouns("returned", &said.nouns));
                }
                if let Some(name) = name {
                    said.now.push(name.clone());
                    place = place.owned(&name, Some(&owner));
                }
                continue;
            }
            let Some(name) = name else {
                continue;
            };
            let many = |count: Option<&Value>| match count {
                None => false,
                Some(count) => *count != json!(1) && count.get("max") != Some(&json!(1)),
            };
            let (nouns, several, owner): (Vec<String>, bool, Option<Value>) = match kind {
                "CreateToken" | "R6602CreateAttached" => {
                    let mut nouns = vec!["token".to_owned(), "permanent".to_owned()];
                    if let Some(custom) = body["token"].get("Custom") {
                        for word in list(custom, "types").iter().chain(list(custom, "subtypes")) {
                            nouns.extend(word.as_str().map(str::to_lowercase));
                        }
                    } else if let Some(name) = body["token"].get("Named").and_then(Value::as_str) {
                        nouns.extend(["artifact".to_owned(), name.to_lowercase()]);
                    } else {
                        nouns.push("creature".to_owned());
                    }
                    let of = &body["token"]["CopyOf"]["of"];
                    let several = many(body.get("count")) || of.get("Each").is_some();
                    (nouns, several, None)
                }
                "Exile" | "Move" | "Destroy" | "Tap" | "Untap" => {
                    let sel = list(&body["what"], "Each");
                    let mut nouns = vec!["card".to_owned()];
                    if !done(kind).is_empty() {
                        nouns.push(format!("{} card", done(kind)));
                    }
                    for item in sel {
                        nouns.extend(
                            item.get("Type")
                                .and_then(Value::as_str)
                                .map(str::to_lowercase),
                        );
                    }
                    let top = sel.iter().any(|item| {
                        matches!(item.as_str(), Some("TopOfLibrary" | "BottomOfLibrary"))
                    });
                    let several = body["what"].get("Each").is_some() && !top;
                    let lies = sel.iter().any(|item| {
                        item.get("In").is_some() || item.get("AnyOf").is_some_and(asks_zone)
                    });
                    if several && !lies && matches!(kind, "Exile" | "Destroy") {
                        nouns.extend(super::clz_piles::done_nouns(done(kind), &nouns));
                    }
                    (nouns, several, owner_in(sel).cloned())
                }
                "Choose" | "ChooseAtRandom" => {
                    let sel = list(&body["from"], "Each");
                    let mut nouns = vec!["card".to_owned(), "permanent".to_owned()];
                    for item in sel {
                        nouns.extend(
                            item.get("Type")
                                .or_else(|| item.get("Subtype"))
                                .and_then(Value::as_str)
                                .map(str::to_lowercase),
                        );
                    }
                    if names_player(&body["from"]) {
                        place = place.saying(someone(&name, "player", false));
                        continue;
                    }
                    if !sel
                        .iter()
                        .any(|item| item.get("In").is_some() || item.get("Is").is_some())
                    {
                        place.zones.push((name.clone(), "Battlefield".to_owned()));
                    }
                    (nouns, many(body.get("count")), owner_in(sel).cloned())
                }
                "Mill" | "LookAtTop" | "RevealTop" | "ExileTop" | "Discard" | "Search" | "Draw"
                | "Sacrifice" | "SacrificeUpTo" | "DiscardRandom" | "RevealUntil" => {
                    let mut nouns = vec!["card".to_owned()];
                    let done = done(kind);
                    if !done.is_empty() {
                        nouns.push(format!("{done} card"));
                    }
                    for item in list(body, "filter") {
                        nouns.extend(
                            item.get("Type")
                                .or_else(|| item.get("Subtype"))
                                .and_then(Value::as_str)
                                .map(str::to_lowercase),
                        );
                    }
                    if matches!(kind, "Sacrifice" | "SacrificeUpTo") {
                        nouns.push("permanent".to_owned());
                        let kinds: Vec<String> = nouns
                            .iter()
                            .map(|noun| format!("sacrificed {noun}"))
                            .collect();
                        nouns.extend(kinds);
                    }
                    let owner = body.get("of").cloned().unwrap_or_else(|| who(body, "who"));
                    (nouns, many(body.get("count")), Some(owner))
                }
                _ => continue,
            };
            let mut now = vec![name.clone()];
            // "Sacrifice ~. When you do, it deals 7 damage": the thing sacrificed is the card itself.
            if kind == "Sacrifice" && *list(body, "filter") == [json!("This")] {
                now.push(json!("This"));
            }
            place = place.owned(&name, owner.as_ref()).saying(Said {
                now,
                was: Vec::new(),
                nouns,
                many: several,
                player: false,
            });
        }
        place
    }

    /// The places after who does a step and its verb.
    pub(super) fn doing(&self, who: &Value, verb: &str, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let third = match verb {
            "have" => "has".to_owned(),
            _ => format!("{verb}s"),
        };
        let mut took = |on: &Place, bare: bool| {
            let here = self.words.get(on.at);
            let fits = here.is_some_and(|here| {
                if bare {
                    here == verb
                } else {
                    *here == third && same_verb(verb, here)
                }
            });
            if fits {
                let mut on = on.on(1);
                on.doer = Some(Doer {
                    who: who.clone(),
                    bare,
                });
                found.push(on);
            }
        };
        let doer = place.doer.as_ref();
        if let Some(doer) = doer.filter(|doer| doer.who == *who) {
            took(place, doer.bare);
        }
        let yours = *who == you() || self.known_controller(who).as_ref() == Some(&you());
        if yours && doer.is_none_or(|doer| *who != you() && doer.who == you()) {
            took(place, true);
        }
        for (on, bare) in self.player(who, place) {
            took(&on, bare || on.have);
        }
        found
    }

    /// "You may", "that player may", or "may" of who does the sentence; with "have" for what others do.
    pub(super) fn may(&self, who: &Value, place: &Place) -> Vec<Place> {
        let mut starts = Vec::new();
        if place.doer.as_ref().is_some_and(|doer| doer.who == *who) {
            starts.push(place.clone());
        }
        starts.extend(self.player(who, place).into_iter().map(|(on, _)| on));
        let mut found = Vec::new();
        for on in starts {
            let Some(mut on) = self.lit(&on, "may") else {
                continue;
            };
            on.doer = Some(Doer {
                who: who.clone(),
                bare: true,
            });
            if let Some(mut have) = self.lit(&on, "have") {
                have.have = true;
                have.doer = None;
                found.push(have);
            }
            found.push(on);
        }
        found
    }

    /// The names known here.
    pub(super) fn known(place: &Place) -> Vec<Value> {
        place
            .said
            .iter()
            .flat_map(|said| said.now.iter().chain(&said.was))
            .cloned()
            .collect()
    }

    /// The places after the steps inside a condition or a choice that began at `place`.
    pub(super) fn inside(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        self.held(effects, place, Some(Self::known(place)))
    }

    /// The places after the steps of an ability of its own, whose sentences all are its own (CR 603.12).
    pub(super) fn apart(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        self.held(effects, place, None)
    }

    /// The places after steps another holds, with the names known before where a new sentence is outside.
    pub(super) fn held(
        &self,
        effects: &[Value],
        place: &Place,
        inner: Option<Vec<Value>>,
    ) -> Vec<Place> {
        let mut start = place.clone();
        start.fresh = true;
        start.closed = false;
        start.inner = inner;
        let mut found = self.steps(effects, &start);
        for on in &mut found {
            on.inner.clone_from(&place.inner);
            on.did.clear();
            on.before.clone_from(&place.said);
            on.closed = true;
            on.fresh = false;
        }
        found
    }

    /// "If you do": the condition is whether the sentence before did anything; whether it asks for that or for nothing.
    pub(super) fn did(condition: &Value, place: &Place) -> Option<bool> {
        if condition == "Performed" {
            return place
                .did
                .iter()
                .any(|did| did == MAY || did == GIVEN)
                .then_some(true);
        }
        if let Some(not) = condition.get("Not") {
            return Self::did(not, place).map(|yes| !yes);
        }
        // As many as moved, wherever they are by now: some or none.
        if let Some(compare) = condition.get("Compare") {
            let left = compare.get("left")?;
            let bound = match super::clx_amounts::moved(left) {
                Some(bound) => bound,
                None => left.get("Bound")?.as_str()?.strip_suffix("~moved")?,
            };
            if !place.did.iter().any(|did| did == bound) {
                return None;
            }
            return match (
                compare.get("op")?.as_str()?,
                compare.get("right")?.as_i64()?,
            ) {
                ("Ge", 1) | ("Gt", 0) => Some(true),
                ("Eq" | "Le", 0) | ("Lt", 1) => Some(false),
                // One card moved or none did.
                ("Eq", 1) => place
                    .find(&json!({ "Bound": bound }), true)
                    .is_some_and(|at| !place.said[at].many)
                    .then_some(true),
                _ => None,
            };
        }
        let count = condition.get("CountOf")?;
        if let Some(yes) = Self::did_to(count, place) {
            return Some(yes);
        }
        let bound = count.get("subject")?.get("Bound")?.as_str()?;
        // The card asked whether it is itself: "when ~ dies, exile it. If you do, ...".
        let itself = *list(count, "selector") == [json!("This")]
            && place
                .find(&json!({ "Bound": bound }), true)
                .is_some_and(|at| place.said[at].is(&json!("This"), true));
        let plain = list(count, "selector").is_empty() || itself;
        if !plain || !place.did.iter().any(|did| did == bound) {
            return None;
        }
        match (count.get("op")?.as_str()?, count.get("right")?.as_i64()?) {
            ("Ge" | "Eq", 1) => Some(true),
            ("Eq", 0) | ("Lt", 1) => Some(false),
            _ => None,
        }
    }

    /// Whether a condition only asks that the one object is there which each of the steps changes.
    fn needs_it(condition: &Value, steps: &[Value]) -> bool {
        let object = if *condition
            == json!({ "Compare": { "left": { "Count": ["This"] }, "op": "Ge", "right": 1 } })
        {
            json!("This")
        } else {
            let count = &condition["CountOf"];
            let there = count["op"] == "Ge"
                && count["right"] == json!(1)
                && count["selector"] == json!([])
                && count["subject"].get("Target").is_some();
            if !there {
                return false;
            }
            count["subject"].clone()
        };
        !steps.is_empty()
            && steps.iter().all(|step| {
                entry(step).is_some_and(|(kind, body)| match kind {
                    "Continuous" => body["affected"] == object,
                    "PutCounters" => body["on"] == object,
                    "Tap" | "Untap" | "Destroy" | "Exile" => body["what"] == object,
                    "Either" => ["first", "second"]
                        .iter()
                        .all(|way| Self::needs_it(condition, list(body, way))),
                    _ => false,
                })
            })
    }

    /// An `If`: before its steps or, with nothing for the other case, after them.
    #[allow(clippy::too_many_lines)]
    pub(super) fn if_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["condition", "then", "otherwise"]) else {
            return Vec::new();
        };
        let (Some(condition), then, otherwise) = (
            fields.get("condition"),
            list(body, "then"),
            list(body, "otherwise"),
        ) else {
            return Vec::new();
        };
        if Self::elsewhere(condition, place) {
            return Vec::new();
        }
        // "Search your graveyard and library for ..., then shuffle": the library was searched in any case.
        if *condition == json!({ "Searched": { "zone": "Library" } })
            && otherwise.is_empty()
            && *then == [json!({ "Shuffle": {} })]
            && self.both_searched(place)
        {
            return self.inside(then, place);
        }
        // Without the object its steps do nothing, so that it is there goes unsaid.
        let idle = super::czf_frames::idle(condition, then)
            || super::czf_frames::required(condition, self.targets);
        if otherwise.is_empty() && (idle || Self::needs_it(condition, then)) {
            return self.inside(then, place);
        }
        if otherwise.is_empty()
            && let Some(found) = self.when_discarded(condition, then, place)
        {
            return found;
        }
        if otherwise.is_empty() {
            let found = self.when_this_way(condition, then, place);
            if !found.is_empty() {
                return found;
            }
        }
        let mut starts = Vec::new();
        if let Some(on) = self.lit(place, "if") {
            for mut on in self.condition(condition, &on) {
                on.doer = None;
                starts.extend(self.lit(&on, ","));
            }
        }
        if let Some(yes) = Self::did(condition, place) {
            let chosen = place.did.iter().any(|did| did == MAY);
            let all: &[&str] = match (yes, chosen) {
                (true, _) => &[
                    "if you do ,",
                    "if they do ,",
                    "if that player does ,",
                    "if the player does ,",
                ],
                (false, true) => &[
                    "if you don't ,",
                    "if they don't ,",
                    "if that player doesn't ,",
                    "if the player doesn't ,",
                ],
                // Who had no choice "can't".
                (false, false) => &[
                    "if you don't ,",
                    "if they don't ,",
                    "if that player doesn't ,",
                    "if you can't ,",
                    "if they can't ,",
                    "if that player can't ,",
                    "if the player can't ,",
                ],
            };
            // Another player who took control of something did so, not you.
            let theirs = condition
                .get("CountOf")
                .and_then(|count| Self::did_to(count, place))
                .is_some();
            let all = all
                .iter()
                .filter(|words| !(theirs && words.contains(" you ")));
            starts.extend(all.filter_map(|words| self.lit(place, words)));
            if !yes {
                let mut old = place.clone();
                if place.closed || !place.before.is_empty() {
                    old.said.clone_from(&place.before);
                }
                starts.extend(self.not_put(&old));
                // After a choice that took none: "you may put it onto the battlefield. Otherwise, ...".
                if place.did.iter().any(|did| did == NONE) {
                    starts.extend(self.lit(&old, "otherwise ,"));
                }
            }
        }
        let mut found = Vec::new();
        if otherwise.is_empty() && Self::did(condition, place) == Some(true) {
            found.extend(self.when_done(then, place));
        }
        for on in starts {
            for on in self.after_done(condition, then, place, &on) {
                if otherwise.is_empty() {
                    found.push(on);
                    continue;
                }
                for settled in self.settled(&on) {
                    for words in Self::other_words(condition, place) {
                        if let Some(mut other) = self.lit(&settled, words) {
                            other.doer = None;
                            let other = other.other_case(&place.said);
                            found.extend(self.inside(otherwise, &other));
                        }
                    }
                    for other in self.other_said(condition, &settled) {
                        let other = other.other_case(&place.said);
                        found.extend(self.inside(otherwise, &other));
                    }
                }
            }
        }
        if !place.closed {
            if otherwise.is_empty() {
                found.extend(self.if_then_more(condition, then, place));
            }
            for on in self.inside(then, place) {
                let mut ends = self.asked_after(condition, place, &on);
                if otherwise.is_empty() {
                    if ends.is_empty()
                        && let Some(on) = self.lit(&on, "if")
                    {
                        ends = self.condition(condition, &on);
                    }
                    found.extend(ends);
                    found.extend(self.unless_it_is(condition, &on));
                    continue;
                }
                for on in ends {
                    for other in self.other_said(condition, &on) {
                        let other = other.other_case(&place.said);
                        found.extend(self.inside(otherwise, &other));
                    }
                    if let Some(mut other) = self.lit(&on, ". otherwise ,") {
                        other.doer = None;
                        let other = other.other_case(&place.said);
                        found.extend(self.inside(otherwise, &other));
                    }
                }
            }
        }
        found
    }

    /// A `May`.
    fn may_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["who", "effects"]).is_none() {
            return Vec::new();
        }
        let mut found = self.may_and_if(body, place);
        for on in self.may(&who(body, "who"), place) {
            for mut on in self.inside(list(body, "effects"), &on) {
                on.have = place.have;
                on.did.push(MAY.to_owned());
                let steps = list(body, "effects");
                if steps.len() == 1 {
                    on.did.extend(super::czf_frames::last_names(steps, &on));
                }
                found.push(on);
            }
        }
        found
    }

    /// The words of a step around the steps it holds, from the other writers: `frame` has the one step that stands for
    /// them, and `inner` follows the clause through them.
    pub(super) fn around(
        &self,
        frame: &Value,
        place: &Place,
        inner: &dyn Fn(&Place) -> Vec<Place>,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(stood) = self.stood(std::slice::from_ref(frame), place, Whole::Said) else {
            return found;
        };
        for (mut head, tail) in self.frames(&stood) {
            if head.last().is_some_and(|word| word == "you") {
                head.pop();
            }
            for start in self.follow(&head, &stood, place, !head.is_empty()) {
                if head.is_empty() {
                    if self.words.get(start.at).is_some_and(|word| word == "if") {
                        continue;
                    }
                } else if start.at == place.at {
                    continue;
                }
                for on in inner(&start) {
                    found.extend(self.follow(&tail, &stood, &on, false));
                }
            }
            if found.len() > 40 {
                break;
            }
        }
        Self::few(&mut found);
        found
    }

    /// A `Pay`: "you may pay {2}. If you do, ...", "... unless that player pays {2}".
    fn pay_step(&self, step: &Value, body: &Value, place: &Place) -> Vec<Place> {
        let (paid, unpaid) = (list(body, "paid"), list(body, "unpaid"));
        let mut frame = step.clone();
        let mut found = Vec::new();
        if paid.is_empty() && !unpaid.is_empty() {
            frame["Pay"]["unpaid"] = stand_in();
            return self.around(&frame, place, &|on| self.inside(unpaid, on));
        }
        if let [one] = paid
            && let Some(("Reflexive", when)) = entry(one)
        {
            frame["Pay"]["paid"] = json!([{ "Reflexive": { "effects": stand_in() } }]);
            found.extend(self.around(&frame, place, &|on| self.reflexive(when, on)));
        } else {
            frame["Pay"]["paid"] = stand_in();
            if let Some(frame) = frame["Pay"].as_object_mut() {
                frame.remove("unpaid");
            }
            found.extend(self.around(&frame, place, &|on| {
                let mut on = on.clone();
                on.doer = None;
                self.inside(paid, &on)
            }));
        }
        if unpaid.is_empty() {
            return found;
        }
        let mut all = Vec::new();
        for on in found {
            for words in [
                ". otherwise ,",
                ". if you don't ,",
                ". if they don't ,",
                ". if that player doesn't ,",
            ] {
                if let Some(mut on) = self.lit(&on, words) {
                    on.doer = None;
                    all.extend(self.inside(unpaid, &on));
                }
            }
        }
        all
    }

    /// The steps of a `Reflexive` after "when you do,", with its own targets.
    pub(super) fn reflexive(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["targets", "effects", "if"]).is_none() {
            return Vec::new();
        }
        let mut starts = Vec::new();
        match body.get("if") {
            Some(condition) => {
                if let Some(on) = self.lit(place, "if") {
                    for on in self.condition(condition, &on) {
                        starts.extend(self.lit(&on, ","));
                    }
                }
            }
            None => starts.push(place.clone()),
        }
        let targets = list(body, "targets");
        let mut found = Vec::new();
        for mut on in starts {
            on.doer = None;
            if targets.is_empty() {
                found.extend(self.apart(list(body, "effects"), &on));
                continue;
            }
            let outer = on.clone();
            for said in &mut on.said {
                for name in said.now.iter_mut().chain(&mut said.was) {
                    if name.get("Target").is_some() {
                        *name = json!({ "Outer": name.clone() });
                    }
                }
            }
            let script = self.with_targets(targets);
            for mut on in script.apart(list(body, "effects"), &on) {
                let all =
                    (0..targets.len()).all(|at| on.find(&json!({ "Target": at }), true).is_some());
                if all {
                    on.said.clone_from(&outer.said);
                    found.push(on);
                }
            }
        }
        found
    }

    /// A `Reflexive` after a step: "when you do, ...".
    fn when_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        if place.did.is_empty() {
            return Vec::new();
        }
        self.lit(place, "when you do ,")
            .map_or_else(Vec::new, |on| self.reflexive(body, &on))
    }

    /// The place after the time a later trigger has ahead of it: "Until end of turn, whenever a creature dies, ...".
    fn time_ahead(&self, next: bool, place: &Place) -> Option<Place> {
        let words = if next {
            "until your next turn ,"
        } else {
            "until end of turn ,"
        };
        self.lit(place, words)
    }

    /// A `DelayedTrigger`.
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    fn later_step(&self, step: &Value, body: &Value, place: &Place) -> Vec<Place> {
        // "Whenever" waits for every such event; what triggers once is said with "when" or "at".
        let every = ["", "until end of turn ,", "until your next turn ,"];
        if body.get("once") != Some(&json!(false))
            && every.iter().any(|ahead| {
                self.lit(place, ahead)
                    .is_some_and(|on| self.lit(&on, "whenever").is_some())
            })
        {
            return Vec::new();
        }
        let mut frame = step.clone();
        frame["DelayedTrigger"]["effects"] = stand_in();
        if let Some(fields) = frame["DelayedTrigger"].as_object_mut() {
            fields.remove("targets");
        }
        let mut inner = body.clone();
        if let Some(fields) = inner.as_object_mut() {
            fields.retain(|key, _| key == "targets" || key == "effects");
        }
        let when = body.get("when").cloned().unwrap_or_default();
        let steps = |on: &Place| {
            let mut on = on.clone();
            on.doer = None;
            // The later event takes the names of the first, whose objects keep those they were bound to.
            for said in super::cza_events::named(&when, Self::event(&when)) {
                for old in &mut on.said {
                    old.now.retain(|name| !said.now.contains(name));
                }
                if when.get("StepBegins").is_none() {
                    on = on.saying(said);
                }
            }
            self.reflexive(&inner, &on)
        };
        let mut found = self.around(&frame, place, &steps);
        if let Some((condition, then)) = Self::later_if(body) {
            let ends = self.around(&frame, place, &|on| self.inside(then, on));
            let ends = ends.iter().filter_map(|on| self.lit(on, "if"));
            found.extend(ends.flat_map(|on| self.condition(condition, &on)));
        }
        found.extend(self.later_split(&frame, body, place));
        // "Exile those tokens when ~ leaves the battlefield".
        if found.is_empty()
            && Self::fields(body, &["when", "effects"]).is_some()
            && self.lit(place, "when").is_none()
        {
            let stood = self.stood(std::slice::from_ref(&frame), place, Whole::Said);
            for (mut head, tail) in stood
                .as_ref()
                .map_or_else(Vec::new, |stood| self.frames(stood))
            {
                if !tail.is_empty() || head.pop().is_none_or(|word| word != ",") {
                    continue;
                }
                if head.first().is_none_or(|word| word != "when") {
                    continue;
                }
                for on in self.inside(list(body, "effects"), place) {
                    if let Some(stood) = &stood {
                        found.extend(self.follow(&head, stood, &on, false));
                    }
                }
            }
        }
        found.extend(self.later_event(body, place, &steps));
        let turn = body.get("this_turn") == Some(&json!(true));
        let known = ["when", "this_turn", "once", "until", "targets", "effects"];
        let turn = match body.get("until") {
            None => turn,
            Some(until) => !turn && (until == "UntilEndOfTurn" || until == "UntilYourNextTurn"),
        };
        let next = body["until"] == "UntilYourNextTurn";
        if !found.is_empty() || !turn || Self::fields(body, &known).is_none() {
            return found;
        }
        // The event as a trigger of its own, with "this turn" at its end.
        let word = if body.get("once") == Some(&json!(false)) {
            "whenever"
        } else {
            "when"
        };
        let ahead = self.time_ahead(next, place).filter(|_| word == "whenever");
        let (place, close) = match &ahead {
            Some(on) => (on, ","),
            None if next => return found,
            None => (place, "this turn ,"),
        };
        if self.lit(place, word).is_none() {
            return found;
        }
        let trigger = json!({ "when": when, "effects": stand_in() });
        let mut stoods = Self::stood_events(&trigger, place);
        stoods.push(Self::stood_whole(&json!({ "Triggered": trigger })));
        let happened = self.happens(&when, &place.on(1));
        let closed = happened.iter().filter_map(|on| self.lit(on, close));
        let mut found: Vec<Place> = closed.flat_map(|on| steps(&on)).collect();
        for stood in stoods {
            for (mut head, tail) in self.frames(&stood) {
                if !tail.is_empty() || head.last().is_none_or(|word| word != ",") {
                    continue;
                }
                head.pop();
                let Some((first, head)) = head.split_first() else {
                    continue;
                };
                if first != "when" && first != "whenever" {
                    continue;
                }
                for on in self.follow(head, &stood, &place.on(1), false) {
                    if let Some(on) = self.lit(&on, close) {
                        found.extend(steps(&on));
                    }
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// A `RepeatEach`: "each player ...", "for each opponent, ...", "for each creature you control, ...".
    fn each_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["over", "as", "effects"]) else {
            return Vec::new();
        };
        let (Some(over), Some(bound)) = (fields.get("over"), fields.get("as")) else {
            return Vec::new();
        };
        let name = json!({ "Bound": bound });
        let effects = list(body, "effects");
        let mut found = Vec::new();
        let mut starts = Vec::new();
        if names_player(over) {
            for (mut on, bare) in self.player(over, place) {
                let Some(said) = on.said.last_mut() else {
                    continue;
                };
                said.now = vec![name.clone()];
                on.doer = Some(Doer {
                    who: name.clone(),
                    bare,
                });
                starts.push(on);
            }
            for (words, noun) in [
                ("for each opponent ,", "opponent"),
                ("for each player ,", "player"),
            ] {
                let fits = (*over == json!("Opponents")) == (noun == "opponent")
                    && (*over == json!("Opponents") || *over == json!("EachPlayer"));
                if fits && let Some(mut on) = self.lit(place, words) {
                    on.doer = None;
                    starts.push(on.saying(someone(&name, noun, false)));
                }
            }
        } else if let Some(on) = self.lit(place, "for each") {
            if let Some(sel) = over.get("Each").and_then(Value::as_array) {
                for (on, nouns) in self.group(sel, false, &on) {
                    if let Some(mut on) = self.lit(&on, ",") {
                        on.doer = None;
                        starts.push(on.owned(&name, owner_in(sel)).saying(Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns,
                            many: false,
                            player: false,
                        }));
                    }
                }
            }
            if let Some(index) = place.find(plain(place.still(over).unwrap_or(over)), false) {
                let many = place.said[index].many;
                let several = [
                    "of them ,",
                    "of those cards ,",
                    "of those creatures ,",
                    "card exiled this way ,",
                    "card ,",
                ];
                for words in several.iter().filter(|_| many) {
                    if let Some(mut on) = self.lit(&on, words) {
                        on.doer = None;
                        let nouns = place.said[index].nouns.clone();
                        starts.push(on.saying(Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns,
                            many: false,
                            player: place.said[index].player,
                        }));
                    }
                }
                for mut on in self.for_each_done(index, &on) {
                    if starts.iter().any(|known| known.at == on.at) {
                        continue;
                    }
                    on.doer = None;
                    let nouns = place.said[index].nouns.clone();
                    starts.push(on.saying(Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many: false,
                        player: false,
                    }));
                }
            }
        }
        for on in starts {
            found.extend(
                self.inside(effects, &on)
                    .into_iter()
                    .map(|on| Self::after_each(effects, on, place)),
            );
        }
        found.extend(self.each_unsaid(over, &name, effects, place));
        found.extend(self.each_deals(over, &name, effects, place));
        found.extend(self.each_who_controls(over, &name, effects, place));
        found
    }

    /// Steps done as one: only "and" stands between them.
    fn together(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["effects"]).is_none() {
            return Vec::new();
        }
        let mut start = place.clone();
        start.fresh = true;
        let mut found = self.steps(list(body, "effects"), &start);
        found.retain(|on| {
            !self.words[place.at..on.at]
                .iter()
                .any(|word| word == "." || word == "then")
        });
        found
    }

    /// A choice said by itself: "choose a creature you control".
    fn choose_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(owed) = Self::owes(body) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let starts = self
            .opponent_chooses(&owed, place)
            .unwrap_or_else(|| self.doing(&owed.who, "choose", place));
        for on in starts {
            for (mut on, _) in self.choice(&owed, &on) {
                on.did = vec![owed.name.clone()];
                found.push(on);
            }
        }
        found
    }

    /// "Discard up to two cards", which the player may take fewer of.
    fn up_to(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = Self::fields(body, &["who", "count", "optional", "as"]).is_some();
        if !known || body.get("optional") != Some(&json!(true)) {
            return found;
        }
        found.extend(self.any_discarded(body, place));
        let count = body.get("count").cloned().unwrap_or(json!(1));
        let word = if count == json!(1) { "card" } else { "cards" };
        for on in self.doing(&who(body, "who"), "discard", place) {
            for on in self
                .lit(&on, "up to")
                .map_or_else(Vec::new, |on| self.number(&count, &on))
            {
                let step = json!({ "Discard": body });
                found.extend(
                    self.lit(&on, word)
                        .map(|on| Self::told(std::slice::from_ref(&step), on)),
                );
            }
        }
        found
    }

    /// The sacrifice of something named: "sacrifice it", "that player sacrifices those tokens".
    fn sacrifice(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["who", "filter", "count", "as"]) else {
            return Vec::new();
        };
        let filter = list(body, "filter");
        let what = match filter {
            [one] if one == "This" => return Vec::new(),
            [one] => one.get("Is"),
            _ => None,
        };
        let Some(what) = what else {
            return self.sacrifice_some(body, filter, place);
        };
        let all = fields
            .get("count")
            .is_none_or(|count| *count == json!({ "Count": filter }) || *count == json!(1));
        if !all {
            return Vec::new();
        }
        let mut found = Vec::new();
        for on in self.doing(&who(body, "who"), "sacrifice", place) {
            for (on, many) in self.object(what, &on) {
                if many && fields.get("count").is_none_or(Value::is_number) {
                    continue;
                }
                let step = json!([{ "Exile": { "what": what, "as": fields.get("as") } }]);
                found.push(Self::told(list(&json!({ "s": step }), "s"), on));
            }
        }
        found
    }

    /// The sacrifice of any of a group: "sacrifice a creature other than ~", "that player sacrifices two lands of their
    /// choice".
    fn sacrifice_some(&self, body: &Value, filter: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let count = body.get("count").cloned().unwrap_or(json!(1));
        if filter.is_empty() || !(count.is_u64() || count == "X") {
            return found;
        }
        let who = who(body, "who");
        // Whose they are goes unsaid: a player sacrifices only what they control.
        let mut filter = filter.to_vec();
        filter.retain(|item| item.get("ControlledBy") != Some(&who));
        for on in self.doing(&who, "sacrifice", place) {
            let ends: Vec<Place> = if count == json!(1) {
                let mut ends = self.one_of(&filter, false, &on);
                // "Another creature you control": said of your own all the same.
                if who == you() {
                    let mut mine = filter.clone();
                    mine.push(json!({ "ControlledBy": who }));
                    ends.extend(self.one_of(&mine, false, &on));
                }
                ends.into_iter().map(|(on, _)| on).collect()
            } else {
                let on = self.number(&count, &on);
                on.iter()
                    .flat_map(|on| self.group(&filter, true, on))
                    .map(|(on, _)| on)
                    .collect()
            };
            let step = json!({ "Sacrifice": body });
            for on in ends {
                let choice = if who == you() {
                    "of your choice"
                } else {
                    "of their choice"
                };
                found.extend(
                    self.lit(&on, choice)
                        .map(|on| Self::told(std::slice::from_ref(&step), on)),
                );
                found.push(Self::told(std::slice::from_ref(&step), on));
            }
        }
        found
    }

    /// "Then shuffle", "that player shuffles".
    fn shuffle(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["who"]).is_none() {
            return Vec::new();
        }
        let who = who(body, "who");
        let mut found = self.doing(&who, "shuffle", place);
        let mut library = Vec::new();
        for on in &found {
            for on in self.owner(&who, on) {
                library.extend(self.lit(&on, "library"));
            }
        }
        found.extend(library);
        found
    }

    /// Whether the verb of the step before still holds: "put that card into your hand and the rest into your graveyard".
    fn still_puts(&self, doer: &Value, place: &Place) -> bool {
        let same = match &place.doer {
            Some(known) => known.who == *doer,
            None => *doer == you(),
        };
        let before = &self.words[..place.at.min(self.words.len())];
        if !same || place.fresh || before.last().is_none_or(|word| word != "and") {
            return false;
        }
        let verb = before
            .iter()
            .rev()
            .skip(1)
            .take_while(|word| *word != "." && *word != "and")
            .any(|word| word == "put" || word == "puts")
            || before.ends_with(&["tapped", "and", "attacking", "and"].map(str::to_owned));
        verb && self.words.get(place.at).is_some_and(|word| word == "the")
    }

    /// A `Move`, with the attack it joins right after when the words say so.
    fn move_step(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let body = &effects[0]["Move"];
        let Some(fields) = Self::fields(body, &["what", "to", "as"]) else {
            return found;
        };
        let (Some(what), Some(to)) = (fields.get("what"), fields.get("to")) else {
            return found;
        };
        let attacks = effects.get(1).is_some_and(|next| {
            let joins = &next["JoinAttack"];
            Self::fields(joins, &["what"]).is_some()
                && match fields.get("as") {
                    Some(name) => joins["what"] == json!({ "Bound": name }),
                    None => joins["what"] == *what,
                }
        });
        let mut doers = vec![you()];
        if let Some(doer) = &place.doer {
            doers.push(doer.who.clone());
        }
        doers.extend(place.owed.iter().map(|owed| owed.who.clone()));
        doers.extend(
            place
                .owners
                .iter()
                .filter(|(known, _)| known == plain(what))
                .map(|(_, owner)| owner.clone()),
        );
        doers.push(json!({ "OwnerOf": plain(what) }));
        doers.dedup();
        for doer in &doers {
            for (verb, joint) in [("put", "put"), ("return", "return"), ("shuffle", "shuffle")] {
                let mut starts = self.doing(doer, verb, place);
                if verb == "put" && self.still_puts(doer, place) {
                    starts.push(place.clone());
                }
                for on in starts {
                    for (on, many) in self.object(what, &on) {
                        for (on, attacking) in self.goes(what, to, doer, many, joint, &on) {
                            if attacking && !attacks {
                                continue;
                            }
                            let mut on = Self::told(&effects[..1], on);
                            // "Put all land cards from among them onto the battlefield": the others are left.
                            let sel = list(what, "Each");
                            if sel.len() > 2
                                && to.get("Library").is_none()
                                && let Some(is) = sel.iter().find_map(|item| item.get("Is"))
                            {
                                on.leave(is, super::clx_text::MOVED);
                            }
                            found.push((if attacking { 2 } else { 1 }, on));
                        }
                    }
                }
            }
        }
        found
    }

    /// The places after where a card goes, with whether it attacks there.
    #[allow(clippy::too_many_lines)]
    fn goes(
        &self,
        what: &Value,
        to: &Value,
        doer: &Value,
        many: bool,
        verb: &str,
        place: &Place,
    ) -> Vec<(Place, bool)> {
        let what = plain(what);
        let known = known_owner(place, what);
        let its = json!({ "OwnerOf": what });
        // "Return ~ from your graveyard to your hand": the ability says that it works there.
        if known.as_ref() == Some(&you())
            && let Some(at) = place
                .zones
                .iter()
                .position(|(name, zone)| name == what && zone == "Graveyard")
            && let Some(mut on) = self.lit(place, "from your graveyard")
        {
            on.zones.remove(at);
            return self.goes(what, to, doer, many, verb, &on);
        }
        // "Its owner's hand", or the hand of the player known to own it.
        let owners = |on: &Place| -> Vec<Place> {
            let mut found: Vec<Place> = Vec::new();
            for on in self.owner(what, on) {
                for word in ["owner 's", "owners '", "owner '"] {
                    found.extend(self.lit(&on, word));
                }
            }
            if let Some(owner) = &known {
                found.extend(self.owner(owner, on));
            } else if *what == json!("This")
                && (place.zones.iter()).any(|(name, zone)| name == what && zone == "Graveyard")
            {
                // "When ~ dies, return this card to your hand": a card goes to its owner's zone whoever's is named (CR 400.3).
                found.extend(self.owner(&you(), on));
            }
            // "Its owner shuffles it into their library".
            if verb == "shuffle" && *doer == its {
                found.extend(self.lit(on, "their"));
            }
            found
        };
        let zone = |heads: &[&str], word: &str| -> Vec<(Place, bool)> {
            let mut found = Vec::new();
            for on in heads.iter().filter_map(|head| self.lit(place, head)) {
                for on in owners(&on) {
                    let several = match word.strip_suffix('y') {
                        Some(head) => format!("{head}ies"),
                        None => format!("{word}s"),
                    };
                    let on = self.lit(&on, word).or_else(|| self.lit(&on, &several));
                    found.extend(on.map(|on| (on, false)));
                }
            }
            found
        };
        let alone = !many
            || ["the other", "the other card"].iter().any(|words| {
                let words: Vec<String> = words.split(' ').map(str::to_owned).collect();
                self.words[..place.at].ends_with(&words)
            });
        match to.as_str() {
            Some("Hand") if verb == "put" => return zone(&["into"], "hand"),
            Some("Hand") if verb == "return" => return zone(&["to"], "hand"),
            Some("Graveyard") if verb == "put" => return zone(&["into"], "graveyard"),
            Some("Graveyard") if verb == "return" => return zone(&["to"], "graveyard"),
            Some(_) => return Vec::new(),
            None => {}
        }
        match entry(to) {
            Some(("Library", body)) => {
                let Some(fields) = Self::fields(body, &["place", "order"]) else {
                    return Vec::new();
                };
                let mut found = match (fields.get("place").and_then(Value::as_str), verb) {
                    (Some("Top"), "put") => {
                        let mut found = zone(&["on top of"], "library");
                        // Only what lay there goes back.
                        if self.words[..place.at].join(" ").contains("look at the top") {
                            found.extend(zone(&["back on top of"], "library"));
                        }
                        // "Then shuffle and put those cards on top": of the library just searched.
                        let before = self.words[..place.at].join(" ");
                        if known.as_ref() == Some(doer)
                            && before.contains("search your library")
                            && before.contains("shuffle and put")
                        {
                            found.extend(self.lit(place, "on top").map(|on| (on, false)));
                        }
                        found
                    }
                    (Some("Bottom"), "put") => zone(&["on the bottom of"], "library"),
                    (None, "put") if !many && fields.get("order").is_none() => {
                        let mine = known.as_ref() == Some(doer);
                        self.below_the_top(place, &body["place"], &zone, mine)
                    }
                    (Some("Shuffled"), "shuffle") => zone(&["into"], "library"),
                    _ => Vec::new(),
                };
                // "Then put the rest back in any order", of cards looked at on top of a library.
                let back = (to["Library"] == json!({ "place": "Top", "order": "Chosen" })
                    && verb == "put"
                    && self.words[..place.at].join(" ").contains("look at the top"))
                .then(|| self.lit(place, "back in any order"))
                .flatten();
                let tail = match fields.get("order").and_then(Value::as_str) {
                    Some("Random") => "in a random order",
                    Some("Chosen") => "in any order",
                    // Without a word of it the owner orders them.
                    _ if known.as_ref() == Some(doer) => {
                        let any = found
                            .iter()
                            .filter_map(|(on, _)| self.lit(on, "in any order"));
                        let any: Vec<Place> = any.collect();
                        if !any.is_empty() {
                            return any.into_iter().map(|on| (on, false)).collect();
                        }
                        ""
                    }
                    _ => "",
                };
                found = found
                    .into_iter()
                    .flat_map(|(on, _)| {
                        let mut ends: Vec<Place> = self.lit(&on, tail).into_iter().collect();
                        // One card has no order.
                        if tail == "in any order" && alone {
                            ends.push(on);
                        }
                        ends.into_iter().map(|on| (on, false))
                    })
                    .chain(back.map(|on| (on, false)))
                    .collect();
                found
            }
            Some(("BattlefieldAttached", body)) if verb != "shuffle" => {
                let head = if verb == "put" {
                    "onto the battlefield"
                } else {
                    "to the battlefield"
                };
                let (Some(on), Some(fields)) = (
                    self.lit(place, head),
                    Self::fields(body, &["to", "under", "or_stays"]),
                ) else {
                    return Vec::new();
                };
                let Some(host) = fields.get("to") else {
                    return Vec::new();
                };
                // To what an Aura enchants only what can be attached goes; to any other host an Equipment comes unattached.
                let stays = fields.get("or_stays") == Some(&json!(true));
                if stays != (*host == "Attached") {
                    return Vec::new();
                }
                let under = fields.get("under").cloned();
                let mine = match &under {
                    Some(under) => under == doer,
                    None => known_owner(place, what).as_ref() == Some(doer),
                };
                let left = [Part::Attached(host.clone())];
                let mut found = Vec::new();
                let control = under.unwrap_or(its);
                self.arrives(&control, mine, &left, many, false, &on, &mut found);
                found
            }
            Some(("Battlefield", body)) if verb != "shuffle" => {
                let head = if verb == "put" {
                    "onto the battlefield"
                } else {
                    "to the battlefield"
                };
                let Some(on) = self.lit(place, head) else {
                    return Vec::new();
                };
                let known = ["tapped", "under", "counters", "transformed"];
                let Some(fields) = Self::fields(body, &known) else {
                    return Vec::new();
                };
                let tapped = fields.get("tapped") == Some(&json!(true));
                let transformed = fields.get("transformed") == Some(&json!(true));
                let under = fields.get("under").cloned();
                let owner = known_owner(place, what);
                let mine = match &under {
                    Some(under) => under == doer,
                    None => owner.as_ref() == Some(doer),
                };
                let control = under.unwrap_or(its);
                let mut left = Vec::new();
                if tapped {
                    left.push(Part::Tapped);
                }
                if transformed {
                    left.push(Part::Transformed);
                }
                for one in list(body, "counters") {
                    left.push(Part::Counters(one.clone()));
                }
                let mut found = Vec::new();
                self.arrives(&control, mine, &left, many, false, &on, &mut found);
                // "Under your control" of a card you are known to own.
                if fields.get("under").is_none()
                    && let Some(owner) = owner
                {
                    self.arrives(&owner, false, &left, many, false, &on, &mut found);
                }
                found
            }
            _ => Vec::new(),
        }
    }

    /// What is said of a card put onto the battlefield, in any order.
    #[expect(clippy::too_many_arguments, reason = "the state of one short walk")]
    fn arrives(
        &self,
        control: &Value,
        mine: bool,
        left: &[Part],
        many: bool,
        attacking: bool,
        place: &Place,
        found: &mut Vec<(Place, bool)>,
    ) {
        if left.is_empty() && mine {
            found.push((place.clone(), attacking));
        }
        for (at, part) in left.iter().enumerate() {
            let mut rest = left.to_vec();
            rest.remove(at);
            match part {
                Part::Tapped => {
                    if let Some(on) = self.lit(place, "tapped") {
                        if let Some(on) = self.lit(&on, "and attacking") {
                            self.arrives(control, mine, &rest, many, true, &on, found);
                        }
                        self.arrives(control, mine, &rest, many, attacking, &on, found);
                    }
                }
                Part::Transformed => {
                    if let Some(on) = self.lit(place, "transformed") {
                        self.arrives(control, mine, &rest, many, attacking, &on, found);
                    }
                }
                Part::Attached(host) => {
                    if let Some(on) = self.lit(place, "attached to") {
                        for (on, _) in self.object(host, &on) {
                            self.arrives(control, mine, &rest, many, attacking, &on, found);
                        }
                    }
                }
                Part::Counters(pair) => {
                    for on in self.counted(pair, many, place) {
                        self.arrives(control, mine, &rest, many, attacking, &on, found);
                    }
                }
            }
        }
        // Who controls it: said once, and not again after.
        if control.is_null() {
            return;
        }
        if let Some(on) = self.lit(place, "under") {
            let mut ends = Vec::new();
            if let Some(of) = control.get("OwnerOf") {
                for on in self.owner(of, &on) {
                    for word in ["owner 's control", "owners ' control"] {
                        ends.extend(self.lit(&on, word));
                    }
                }
            } else {
                for on in self.owner(control, &on) {
                    ends.extend(self.lit(&on, "control"));
                }
            }
            for on in ends {
                self.arrives(&Value::Null, true, left, many, attacking, &on, found);
            }
        }
    }

    /// "With two +1/+1 counters on it".
    pub(super) fn counted(&self, pair: &Value, many: bool, place: &Place) -> Vec<Place> {
        let (Some(kind), Some(count)) = (pair.get(0), pair.get(1)) else {
            return Vec::new();
        };
        let Some(on) = self.lit(place, "with") else {
            return Vec::new();
        };
        let kind = counter(kind);
        let mut found = Vec::new();
        let end = if many { "on them" } else { "on it" };
        if *count == json!(1) {
            for article in ["a", "an", "an additional"] {
                found.extend(self.lit(&on, &format!("{article} {kind} counter {end}")));
            }
        } else {
            for on in self.number(count, &on) {
                for more in ["", "additional "] {
                    found.extend(self.lit(&on, &format!("{more}{kind} counters {end}")));
                }
            }
        }
        found
    }
}

/// The word for the cards of a step.
fn done(kind: &str) -> &'static str {
    match kind {
        "Mill" => "milled",
        "Discard" | "DiscardRandom" => "discarded",
        "RevealTop" | "RevealUntil" => "revealed",
        "Sacrifice" | "SacrificeUpTo" => "sacrificed",
        "ExileTop" | "Exile" => "exiled",
        "Destroy" => "destroyed",
        "Tap" => "tapped",
        "Draw" => "drawn",
        _ => "",
    }
}

/// Whether one of the ways a selector allows names a zone.
pub(super) fn asks_zone(ways: &Value) -> bool {
    ways.to_string().contains("\"In\"")
}

/// Who is known to own the card.
pub(super) fn known_owner(place: &Place, what: &Value) -> Option<Value> {
    // Cards among those shown have their owner.
    let among = what
        .get("Each")
        .and_then(Value::as_array)
        .and_then(|sel| sel.iter().find_map(|item| item.get("Is")))
        .map(plain);
    let what = among.unwrap_or(what);
    place
        .owners
        .iter()
        .find(|(known, _)| known == what)
        .map(|(_, owner)| owner.clone())
}

/// Something said of a card as it enters.
#[derive(Clone)]
enum Part {
    /// "Tapped".
    Tapped,
    /// "Transformed".
    Transformed,
    /// "Attached to ~".
    Attached(Value),
    /// "With a +1/+1 counter on it".
    Counters(Value),
}

/// The header of a choice of modes an opponent makes (`others`), or whose modes aim at different players (`apart`).
fn modal_header(said: &str, others: bool, apart: bool) -> Option<String> {
    let mut said = said.to_owned();
    if others {
        said = format!("an opponent chooses {}", said.strip_prefix("choose ")?);
    }
    if apart {
        let plain = said.strip_suffix("—")?;
        said = format!("{plain}. each mode must target a different player .");
    }
    Some(said)
}
