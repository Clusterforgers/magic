//! The rules a game plays by: the format's values with the house rules laid over them.

use mtg_core::house::{
    AttackRange, CommanderDamageLimit, EmptyLibrary, HandLimit, HouseRules, MulliganStyle,
    SkipFirstDraw, Timers,
};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::teams::Teams;

use super::{FormatRules, MulliganRule};
use crate::decision::MulliganOptions;
use crate::state::{GameResult, GameState};
use crate::turn::{DRAW_STEP_CARDS, LAND_DROPS_PER_TURN};

/// The format and the house rules of one game, resolved. Every engine call site that needs a rule the
/// house can change reads it here and never from the format.
#[derive(Debug, Clone, Copy)]
pub struct RuleSet<'a> {
    format: &'a dyn FormatRules,
    house: &'a HouseRules,
    /// The players the game began with.
    players: usize,
}

/// The poison counters a Two-Headed Giant team loses at (CR 810.10).
const TEAM_POISON: u32 = 15;

fn count(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

impl<'a> RuleSet<'a> {
    /// The rules of `format` with `house` laid over them, for two players.
    pub fn new(format: &'a dyn FormatRules, house: &'a HouseRules) -> Self {
        RuleSet {
            format,
            house,
            players: 2,
        }
    }

    /// The rules for a game that began with `players`.
    #[must_use]
    pub fn for_players(mut self, players: usize) -> Self {
        self.players = players;
        self
    }

    /// Life `seat` starts with: its handicap, else the table's rule, else the format's. A Two-Headed Giant team shares
    /// one total: the table's rule, else the format's team life (CR 810.4); handicaps do not apply to it.
    pub fn starting_life(&self, seat: PlayerId) -> i32 {
        if self.shares_life() {
            return self
                .house
                .starting_life
                .unwrap_or_else(|| self.format.team_life());
        }
        self.house
            .handicap(seat)
            .and_then(|handicap| handicap.starting_life)
            .or(self.house.starting_life)
            .unwrap_or_else(|| self.format.starting_life())
    }

    /// The opening-hand mulligan rule of `seat`: the hand size (its handicap, else the table's rule, else the
    /// format's) and the mulligans that cost no card.
    pub fn mulligan_rule(&self, seat: PlayerId) -> MulliganRule {
        let format = self.format.mulligan_rule(self.players);
        MulliganRule {
            hand_size: self
                .house
                .handicap(seat)
                .and_then(|handicap| handicap.opening_hand_size)
                .or(self.house.opening_hand_size)
                .map_or(format.hand_size, count),
            free_mulligans: self.house.free_mulligans.unwrap_or(format.free_mulligans),
        }
    }

    /// The most mulligans `seat` may take: the cap if one is set, else its opening hand size, and never more
    /// than the cards a hand can lose after the free ones.
    pub fn max_mulligans(&self, seat: PlayerId) -> u32 {
        let rule = self.mulligan_rule(seat);
        let hand = u32::try_from(rule.hand_size).unwrap_or(u32::MAX);
        self.house
            .mulligan_cap
            .unwrap_or(hand)
            .min(hand.saturating_add(rule.free_mulligans))
    }

    /// The keep-or-mulligan options of `seat` for `hand` after `taken` mulligans, with the size of the next hand, the
    /// bottom counts and the scries worked out.
    pub fn mulligan_options(
        &self,
        seat: PlayerId,
        hand: Vec<ObjectId>,
        taken: u32,
    ) -> MulliganOptions {
        let rule = self.mulligan_rule(seat);
        let next = taken.saturating_add(1);
        let scry = |taken| Some(self.scry_after_keep(taken)).filter(|cards| *cards > 0);
        MulliganOptions {
            hand,
            mulligans_taken: taken,
            can_mulligan: taken < self.max_mulligans(seat),
            free_mulligans: rule.free_mulligans,
            bottom_if_keep: self.bottom_count(seat, taken),
            bottom_if_mulligan: self.bottom_count(seat, next),
            hand_if_mulligan: Some(self.dealt_hand_size(seat, next)),
            scry_if_keep: scry(taken),
            scry_if_mulligan: scry(next),
            r115_powders: Vec::new(),
        }
    }

    /// Which players an attacker may attack.
    pub fn attack_range(&self) -> AttackRange {
        self.house.attack_range.unwrap_or(AttackRange::Any)
    }

    /// The players `attacker` may attack, in turn order from the one after them. The neighbours and the left player
    /// are worked out over the seats still in the game, so a seat that left changes who is next.
    pub fn defending_seats(&self, state: &GameState, attacker: PlayerId) -> Vec<PlayerId> {
        let mut others = state.turn_order_from(attacker);
        others.retain(|seat| state.is_opponent(attacker, *seat));
        match self.attack_range() {
            AttackRange::Any => others,
            AttackRange::Left => others.into_iter().take(1).collect(),
            AttackRange::Neighbours => {
                let (first, last) = (others.first().copied(), others.last().copied());
                first
                    .into_iter()
                    .chain(last.filter(|_| others.len() > 1))
                    .collect()
            }
        }
    }

    /// Whether teams share their life totals (Two-Headed Giant).
    pub fn shares_life(&self) -> bool {
        self.house.teams.as_ref().is_some_and(Teams::shares_life)
    }

    /// Whether every seat sees every hand.
    pub fn open_hands(&self) -> bool {
        self.house.open_hands.unwrap_or(false)
    }

    /// Whether teammates see each other's hands: on at a table with teams unless the house rules turn it off.
    pub fn team_hands(&self) -> bool {
        self.house.teams.is_some() && self.house.team_hands.unwrap_or(true)
    }

    /// Whether every seat sees the top card of every library.
    pub fn revealed_library_top(&self) -> bool {
        self.house.revealed_library_top.unwrap_or(false)
    }

    /// Whether every seat's deck list is public: on unless the house rules hide the lists.
    pub fn open_decks(&self) -> bool {
        self.house.open_decks.unwrap_or(true)
    }

    /// Whether each opening hand is the better of two draws by its share of lands.
    pub fn opening_hand_smoothing(&self) -> bool {
        self.house.opening_hand_smoothing.unwrap_or(false)
    }

    /// How a mulligan gets the next hand.
    pub fn mulligan_style(&self) -> MulliganStyle {
        self.house.mulligan_style.unwrap_or(MulliganStyle::London)
    }

    /// Cards `seat` puts on the bottom when it keeps a hand after `taken` mulligans: the London count, none in the
    /// styles that draw fewer cards instead.
    pub fn bottom_count(&self, seat: PlayerId, taken: u32) -> usize {
        match self.mulligan_style() {
            MulliganStyle::London => self.mulligan_rule(seat).bottom_count(taken),
            MulliganStyle::Paris | MulliganStyle::Vancouver => 0,
        }
    }

    /// Cards in the hand `seat` is dealt after `taken` mulligans: the full hand, or one card fewer for each mulligan
    /// that is not free in the styles that draw fewer cards.
    pub fn dealt_hand_size(&self, seat: PlayerId, taken: u32) -> usize {
        let rule = self.mulligan_rule(seat);
        match self.mulligan_style() {
            MulliganStyle::London => rule.hand_size,
            MulliganStyle::Paris | MulliganStyle::Vancouver => {
                rule.hand_size.saturating_sub(rule.bottom_count(taken))
            }
        }
    }

    /// Cards a player who keeps a hand after `taken` mulligans scries.
    pub fn scry_after_keep(&self, taken: u32) -> usize {
        usize::from(self.mulligan_style() == MulliganStyle::Vancouver && taken > 0)
    }

    /// Whether the starting player skips their first draw in a game of `player_count` players.
    pub fn skips_first_draw(&self, player_count: usize) -> bool {
        match self.house.skip_first_draw {
            Some(SkipFirstDraw::Always) => true,
            Some(SkipFirstDraw::Never) => false,
            None => self.format.skips_first_draw(player_count),
        }
    }

    /// The most cards a player keeps in hand at cleanup; `None` when there is no limit.
    pub fn max_hand_size(&self) -> Option<usize> {
        match self.house.max_hand_size {
            Some(HandLimit::Cards(n)) => Some(count(n)),
            Some(HandLimit::Unlimited) => None,
            None => Some(self.format.max_hand_size()),
        }
    }

    /// Cards each player draws in their draw step.
    pub fn draw_step_cards(&self) -> usize {
        self.house.draw_step_cards.map_or(DRAW_STEP_CARDS, count)
    }

    /// Lands each player may play on their turn.
    pub fn land_plays_per_turn(&self) -> u32 {
        self.house
            .land_plays_per_turn
            .unwrap_or(LAND_DROPS_PER_TURN)
    }

    /// Whether mana left in a pool at the end of a step or phase costs its owner 1 life each (CR 106.4 as it was).
    pub fn mana_burn(&self) -> bool {
        self.house.mana_burn.unwrap_or(false)
    }

    /// Whether a player may ask the table to take back their last action (`Engine::take_back`).
    pub fn take_backs(&self) -> bool {
        self.house.take_backs.unwrap_or(true)
    }

    /// Whether declaring blockers runs on a clock (the server's block clock).
    pub fn blocker_timer(&self) -> bool {
        self.house.blocker_timer.unwrap_or(false)
    }

    /// How long the server lets a seat take (the server's clocks read it alone).
    pub fn timers(&self) -> Timers {
        self.house.timers.unwrap_or_default()
    }

    /// What a draw from an empty library does.
    pub fn empty_library(&self) -> EmptyLibrary {
        self.house.empty_library.unwrap_or(EmptyLibrary::Lose)
    }

    /// The rounds after which the game ends, if it is limited.
    pub fn turn_limit(&self) -> Option<u32> {
        self.house.turn_limit
    }

    /// The life total that wins the game, if one does.
    pub fn winning_life(&self) -> Option<i32> {
        self.house.winning_life
    }

    /// The poison counters that make a player lose; a Two-Headed Giant team loses at 15 of its shared counters
    /// (CR 810.10).
    pub fn poison_threshold(&self) -> u32 {
        self.house.poison_threshold.unwrap_or_else(|| {
            if self.shares_life() {
                TEAM_POISON
            } else {
                self.format.poison_threshold()
            }
        })
    }

    /// The generic mana a commander costs more for each cast from the command zone (CR 903.8).
    pub fn commander_tax(&self) -> u32 {
        self.house
            .commander_tax
            .unwrap_or_else(|| self.format.commander_tax())
    }

    /// The combat damage from one commander that makes a player lose, if the game has the rule (CR 903.10a).
    pub fn commander_damage(&self) -> Option<u32> {
        match self.house.commander_damage {
            Some(CommanderDamageLimit::Lethal(amount)) => Some(amount),
            Some(CommanderDamageLimit::Off) => None,
            None => self.format.commander_damage(),
        }
    }

    /// The cards a deck has, commanders included: the table's size, else `standard`, the format's.
    pub fn deck_size(&self, standard: usize) -> usize {
        self.house.deck.deck_size.map_or(standard, count)
    }

    /// The copies of one card a deck may hold, given the `limit` the format and the card put on it (`None` for no
    /// limit): a table without a singleton rule lifts a limit to its `max_copies`, or entirely without one.
    pub fn copies_limit(&self, limit: Option<u32>) -> Option<u32> {
        let deck = &self.house.deck;
        match (deck.singleton, deck.max_copies) {
            (Some(false), Some(most)) => limit.map(|own| own.max(most)),
            (Some(false), None) => None,
            _ => limit,
        }
    }

    /// Whether every card of a deck must lie within the colour identity of its commanders.
    pub fn checks_color_identity(&self) -> bool {
        self.house.deck.color_identity.unwrap_or(true)
    }

    /// The most commanders a seat may start with: one, or a pair.
    pub fn most_commanders(&self) -> usize {
        match self.house.commanders_per_seat {
            Some(1) => 1,
            _ => 2,
        }
    }

    /// Whether a pair of commanders must be partners of each other (CR 702.124).
    pub fn pair_needs_partner(&self) -> bool {
        self.house.commanders_per_seat != Some(2)
    }

    /// The game result once decided: the last team left at a table with teams, else the format's, else a draw when every player left is at the winning life total
    /// (state-based actions have already removed the others, so one player left is the format's win).
    pub fn game_result(&self, state: &GameState) -> Option<GameResult> {
        if let Some(team) = state.last_team() {
            return Some(GameResult::Team(team));
        }
        self.format.game_result(state).or_else(|| {
            let goal = self.winning_life()?;
            state
                .players()
                .iter()
                .filter(|player| player.is_in_game())
                .all(|player| player.life() >= goal)
                .then_some(GameResult::Draw)
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every rule the house can set wins over the format's value, an unset rule keeps it, and the mulligan options follow the resolved rule, bottom counts and the limit on mulligans included.
    use mtg_core::house::{EmptyLibrary, HandLimit, Handicap, HouseRules, SkipFirstDraw, Timers};
    use rstest::rstest;

    use super::*;
    use crate::format::Normal;

    const SEAT: PlayerId = PlayerId(0);

    fn normal(house: &HouseRules) -> RuleSet<'_> {
        RuleSet::new(&Normal, house)
    }

    #[test]
    fn no_house_rule_is_the_format() {
        let house = HouseRules::default();
        let rules = normal(&house);
        assert_eq!(rules.starting_life(SEAT), 20);
        assert_eq!(rules.mulligan_rule(SEAT), Normal.mulligan_rule(2));
        assert_eq!(rules.max_mulligans(SEAT), 7);
        assert_eq!(rules.max_hand_size(), Some(7));
        assert!(rules.skips_first_draw(2) && !rules.skips_first_draw(4));
    }

    #[rstest]
    fn the_free_mulligans_follow_the_table_until_the_house_sets_them(
        #[values(2, 3, 4, 8)] players: usize,
        #[values(None, Some(0), Some(1), Some(3))] set: Option<u32>,
    ) {
        let house = HouseRules {
            free_mulligans: set,
            ..HouseRules::default()
        };
        let rule = normal(&house).for_players(players).mulligan_rule(SEAT);
        let table = u32::from(players > 2);
        assert_eq!(rule.free_mulligans, set.unwrap_or(table));
    }

    #[rstest]
    #[case::life(HouseRules { starting_life: Some(40), ..HouseRules::default() }, 40, 7, 0, 7)]
    #[case::hand(HouseRules { opening_hand_size: Some(5), ..HouseRules::default() }, 20, 5, 0, 5)]
    #[case::free(HouseRules { free_mulligans: Some(2), ..HouseRules::default() }, 20, 7, 2, 7)]
    #[case::all(HouseRules { starting_life: Some(1), opening_hand_size: Some(1), free_mulligans: Some(1), mulligan_cap: Some(1), ..HouseRules::default() }, 1, 1, 1, 1)]
    #[case::equal_to_the_formats(HouseRules { starting_life: Some(20), opening_hand_size: Some(7), free_mulligans: Some(0), ..HouseRules::default() }, 20, 7, 0, 7)]
    fn a_set_value_wins(
        #[case] house: HouseRules,
        #[case] life: i32,
        #[case] hand: usize,
        #[case] free: u32,
        #[case] most: u32,
    ) {
        let rules = normal(&house);
        let mulligan = rules.mulligan_rule(SEAT);
        assert_eq!(
            (
                rules.starting_life(SEAT),
                mulligan.hand_size,
                mulligan.free_mulligans,
                rules.max_mulligans(SEAT)
            ),
            (life, hand, free, most)
        );
    }

    #[rstest]
    #[case::unset_two(None, 2, true)]
    #[case::unset_four(None, 4, false)]
    #[case::always_two(Some(SkipFirstDraw::Always), 2, true)]
    #[case::always_four(Some(SkipFirstDraw::Always), 4, true)]
    #[case::never_two(Some(SkipFirstDraw::Never), 2, false)]
    #[case::never_four(Some(SkipFirstDraw::Never), 4, false)]
    fn the_first_draw_follows_the_house_or_the_format(
        #[case] rule: Option<SkipFirstDraw>,
        #[case] players: usize,
        #[case] skips: bool,
    ) {
        let house = HouseRules {
            skip_first_draw: rule,
            ..HouseRules::default()
        };
        assert_eq!(normal(&house).skips_first_draw(players), skips);
    }

    #[rstest]
    #[case::format(None, Some(7))]
    #[case::nine(Some(HandLimit::Cards(9)), Some(9))]
    #[case::none_kept(Some(HandLimit::Cards(0)), Some(0))]
    #[case::unlimited(Some(HandLimit::Unlimited), None)]
    fn the_hand_limit_is_a_number_or_none(
        #[case] limit: Option<HandLimit>,
        #[case] most: Option<usize>,
    ) {
        let house = HouseRules {
            max_hand_size: limit,
            ..HouseRules::default()
        };
        assert_eq!(normal(&house).max_hand_size(), most);
    }

    fn options(
        hand: Option<u32>,
        free: Option<u32>,
        cap: Option<u32>,
        taken: u32,
    ) -> MulliganOptions {
        let house = HouseRules {
            opening_hand_size: hand,
            free_mulligans: free,
            mulligan_cap: cap,
            ..HouseRules::default()
        };
        normal(&house).mulligan_options(SEAT, vec![ObjectId(1)], taken)
    }

    #[rstest]
    #[case::normal_fresh(None, None, None, 0, true, 0, 1)]
    #[case::normal_six(None, None, None, 6, true, 6, 7)]
    #[case::normal_seven_is_the_last(None, None, None, 7, false, 7, 8)]
    #[case::free_fresh(None, Some(1), None, 0, true, 0, 0)]
    #[case::free_then_paid(None, Some(1), None, 2, true, 1, 2)]
    #[case::no_card_is_ever_lost(None, Some(100), None, 6, true, 0, 0)]
    #[case::no_card_lost_to_the_last_mulligan(None, Some(100), None, 7, false, 0, 0)]
    #[case::a_cap_removes_the_mulligan(None, None, Some(2), 2, false, 2, 3)]
    #[case::under_the_cap(None, None, Some(2), 1, true, 1, 2)]
    #[case::cap_zero_forbids_them(None, None, Some(0), 0, false, 0, 1)]
    #[case::a_cap_above_the_hand_needs_free_mulligans(None, Some(100), Some(20), 19, true, 0, 0)]
    #[case::a_cap_above_what_a_hand_can_lose(None, None, Some(20), 7, false, 7, 8)]
    #[case::small_hand(Some(5), None, None, 4, true, 4, 5)]
    #[case::small_hand_last(Some(5), None, None, 5, false, 5, 6)]
    #[case::free_cap_and_hand(Some(3), Some(1), Some(10), 4, false, 3, 4)]
    fn the_options_follow_the_resolved_rule(
        #[case] hand: Option<u32>,
        #[case] free: Option<u32>,
        #[case] cap: Option<u32>,
        #[case] taken: u32,
        #[case] can: bool,
        #[case] keep: usize,
        #[case] mulligan: usize,
    ) {
        let got = options(hand, free, cap, taken);
        assert_eq!(
            (
                got.mulligans_taken,
                got.can_mulligan,
                got.bottom_if_keep,
                got.bottom_if_mulligan
            ),
            (taken, can, keep, mulligan)
        );
    }

    #[rstest]
    fn the_next_mulligan_costs_a_card_only_when_no_free_one_is_left(
        #[values(0, 1, 2)] free: u32,
        #[values(0, 1, 2, 3, 4)] taken: u32,
    ) {
        let got = options(None, Some(free), None, taken);
        assert_eq!(
            got.bottom_if_mulligan - got.bottom_if_keep,
            usize::from(taken >= free)
        );
    }

    #[test]
    fn the_rules_of_the_turn_and_life_are_the_formats_when_unset() {
        let house = HouseRules::default();
        let rules = normal(&house);
        assert_eq!(rules.draw_step_cards(), 1);
        assert_eq!(rules.land_plays_per_turn(), 1);
        assert!(!rules.mana_burn());
        assert!(rules.take_backs());
        assert!(rules.open_decks(), "open unless the table hides them");
        assert!(!rules.blocker_timer());
        assert_eq!(rules.timers(), Timers::Relaxed);
        assert_eq!(rules.empty_library(), EmptyLibrary::Lose);
        assert_eq!((rules.turn_limit(), rules.winning_life()), (None, None));
        assert_eq!(rules.poison_threshold(), 10);
    }

    #[rstest]
    #[case::draws(HouseRules { draw_step_cards: Some(3), ..HouseRules::default() }, 3, 1, 10)]
    #[case::lands(HouseRules { land_plays_per_turn: Some(4), ..HouseRules::default() }, 1, 4, 10)]
    #[case::poison(HouseRules { poison_threshold: Some(3), ..HouseRules::default() }, 1, 1, 3)]
    #[case::a_value_equal_to_the_formats(HouseRules { draw_step_cards: Some(1), land_plays_per_turn: Some(1), poison_threshold: Some(10), ..HouseRules::default() }, 1, 1, 10)]
    fn a_set_number_wins(
        #[case] house: HouseRules,
        #[case] draws: usize,
        #[case] lands: u32,
        #[case] poison: u32,
    ) {
        let rules = normal(&house);
        assert_eq!(
            (
                rules.draw_step_cards(),
                rules.land_plays_per_turn(),
                rules.poison_threshold()
            ),
            (draws, lands, poison)
        );
    }

    #[test]
    fn the_switches_follow_the_house() {
        let house = HouseRules {
            mana_burn: Some(true),
            take_backs: Some(false),
            open_decks: Some(false),
            blocker_timer: Some(true),
            timers: Some(Timers::Off),
            empty_library: Some(EmptyLibrary::ReshuffleGraveyard),
            turn_limit: Some(8),
            winning_life: Some(40),
            ..HouseRules::default()
        };
        let rules = normal(&house);
        assert!(rules.mana_burn());
        assert!(!rules.take_backs());
        assert!(!rules.open_decks());
        assert!(rules.blocker_timer());
        assert_eq!(rules.timers(), Timers::Off);
        assert_eq!(rules.empty_library(), EmptyLibrary::ReshuffleGraveyard);
        assert_eq!(
            (rules.turn_limit(), rules.winning_life()),
            (Some(8), Some(40))
        );
    }

    fn handicapped(seat: u64, life: Option<i32>, hand: Option<u32>) -> Handicap {
        Handicap {
            seat: PlayerId(seat),
            starting_life: life,
            opening_hand_size: hand,
        }
    }

    #[rstest]
    #[case::the_handicapped_seat(1, 5, 3)]
    #[case::a_seat_without_one_keeps_the_tables_value(0, 40, 6)]
    #[case::another_seat_too(2, 40, 6)]
    fn a_handicap_is_for_its_seat_only(#[case] seat: u64, #[case] life: i32, #[case] hand: usize) {
        let house = HouseRules {
            starting_life: Some(40),
            opening_hand_size: Some(6),
            handicaps: vec![handicapped(1, Some(5), Some(3))],
            ..HouseRules::default()
        };
        let rules = normal(&house);
        assert_eq!(rules.starting_life(PlayerId(seat)), life);
        assert_eq!(rules.mulligan_rule(PlayerId(seat)).hand_size, hand);
    }

    #[rstest]
    #[case::life_only(handicapped(0, Some(9), None), 9, 7)]
    #[case::hand_only(handicapped(0, None, Some(2)), 20, 2)]
    #[case::both(handicapped(0, Some(1), Some(1)), 1, 1)]
    fn a_handicap_that_sets_one_value_leaves_the_other(
        #[case] handicap: Handicap,
        #[case] life: i32,
        #[case] hand: usize,
    ) {
        let house = HouseRules {
            handicaps: vec![handicap],
            ..HouseRules::default()
        };
        let rules = normal(&house);
        assert_eq!(rules.starting_life(PlayerId(0)), life);
        assert_eq!(rules.mulligan_rule(PlayerId(0)).hand_size, hand);
    }

    #[test]
    fn the_mulligan_options_of_a_seat_use_its_own_hand_size() {
        let house = HouseRules {
            handicaps: vec![handicapped(1, None, Some(3))],
            ..HouseRules::default()
        };
        let rules = normal(&house);
        let own = rules.mulligan_options(PlayerId(1), vec![ObjectId(1)], 3);
        let other = rules.mulligan_options(PlayerId(0), vec![ObjectId(1)], 3);
        // A hand of three can lose at most three cards, a hand of seven seven.
        assert_eq!(
            (own.can_mulligan, own.bottom_if_keep, own.bottom_if_mulligan),
            (false, 3, 4)
        );
        assert_eq!(
            (
                other.can_mulligan,
                other.bottom_if_keep,
                other.bottom_if_mulligan
            ),
            (true, 3, 4)
        );
        assert_eq!(rules.max_mulligans(PlayerId(1)), 3);
        assert_eq!(rules.max_mulligans(PlayerId(0)), 7);
    }
}

#[cfg(test)]
mod table_tests {
    //! Goal: the rules of the table are the format's when unset; the attack range names the players an attacker may attack over the seats still in the game at every table size, whoever is next or left; and the mulligan style sizes the next hand, the bottom count and the scry the options state.
    use mtg_core::house::{AttackRange, HouseRules, MulliganStyle};
    use rstest::rstest;

    use super::*;
    use crate::events::Event;
    use crate::fixtures::state;
    use crate::fold::apply_event;
    use crate::format::Normal;
    use crate::player::LossReason;

    fn rules(set: impl FnOnce(&mut HouseRules)) -> HouseRules {
        let mut house = HouseRules::default();
        set(&mut house);
        house
    }

    fn table(seats: usize, gone: &[u64]) -> GameState {
        let mut game = state(vec![Vec::new(); seats], vec![Vec::new(); seats]);
        for seat in gone {
            let lost = Event::PlayerLost {
                player: PlayerId(*seat),
                reason: LossReason::Conceded,
            };
            apply_event(&mut game, &lost).unwrap();
        }
        game
    }

    fn seats(of: &[u64]) -> Vec<PlayerId> {
        of.iter().copied().map(PlayerId).collect()
    }

    #[test]
    fn the_rules_of_the_table_are_the_formats_when_unset() {
        let house = HouseRules::default();
        let rules = RuleSet::new(&Normal, &house);
        assert_eq!(rules.attack_range(), AttackRange::Any);
        assert!(!rules.open_hands() && !rules.revealed_library_top());
        assert!(!rules.team_hands(), "no teams, no team hands");
        assert!(!rules.opening_hand_smoothing());
        assert_eq!(rules.mulligan_style(), MulliganStyle::London);
    }

    #[rstest]
    fn teammates_see_each_others_hands_unless_the_table_turns_it_off(
        #[values(
            mtg_core::teams::TeamMode::TwoHeadedGiant,
            mtg_core::teams::TeamMode::Teams,
            mtg_core::teams::TeamMode::SharedTurns
        )]
        mode: mtg_core::teams::TeamMode,
        #[values(None, Some(true), Some(false))] set: Option<bool>,
    ) {
        let house = HouseRules {
            teams: Some(Teams::even(mode, 2, 2)),
            team_hands: set,
            ..HouseRules::default()
        };
        assert_eq!(
            RuleSet::new(&Normal, &house).team_hands(),
            set != Some(false)
        );
    }

    #[rstest]
    #[case::two_seats(2, &[], 0, &[1], &[1], &[1])]
    #[case::three_seats(3, &[], 0, &[1, 2], &[1, 2], &[1])]
    #[case::three_seats_from_the_last(3, &[], 2, &[0, 1], &[0, 1], &[0])]
    #[case::four_seats(4, &[], 0, &[1, 2, 3], &[1, 3], &[1])]
    #[case::four_seats_the_third(4, &[], 2, &[3, 0, 1], &[3, 1], &[3])]
    #[case::four_seats_the_last(4, &[], 3, &[0, 1, 2], &[0, 2], &[0])]
    #[case::five_seats(5, &[], 0, &[1, 2, 3, 4], &[1, 4], &[1])]
    #[case::five_seats_the_fourth(5, &[], 3, &[4, 0, 1, 2], &[4, 2], &[4])]
    #[case::the_next_seat_left(5, &[1], 0, &[2, 3, 4], &[2, 4], &[2])]
    #[case::the_previous_seat_left(5, &[4], 0, &[1, 2, 3], &[1, 3], &[1])]
    #[case::both_neighbours_left(4, &[1, 3], 0, &[2], &[2], &[2])]
    #[case::a_seat_between_left(4, &[2], 0, &[1, 3], &[1, 3], &[1])]
    #[case::two_left_of_five(5, &[1, 4], 0, &[2, 3], &[2, 3], &[2])]
    #[case::one_opponent_left(5, &[1, 2, 3], 0, &[4], &[4], &[4])]
    #[case::the_attacker_wraps_past_a_gap(5, &[0, 3], 2, &[4, 1], &[4, 1], &[4])]
    #[case::alone(3, &[1, 2], 0, &[], &[], &[])]
    fn the_attack_range_limits_the_players_by_turn_order_over_the_seats_in_the_game(
        #[case] players: usize,
        #[case] gone: &[u64],
        #[case] attacker: u64,
        #[case] any: &[u64],
        #[case] neighbours: &[u64],
        #[case] left: &[u64],
    ) {
        let game = table(players, gone);
        for (range, want) in [
            (None, any),
            (Some(AttackRange::Any), any),
            (Some(AttackRange::Neighbours), neighbours),
            (Some(AttackRange::Left), left),
        ] {
            let house = rules(|r| r.attack_range = range);
            let got = RuleSet::new(&Normal, &house).defending_seats(&game, PlayerId(attacker));
            assert_eq!(got, seats(want), "{range:?}");
        }
    }

    #[rstest]
    #[case::london(MulliganStyle::London, 0, 7, 0, 0)]
    #[case::london_two(MulliganStyle::London, 2, 7, 2, 0)]
    #[case::paris(MulliganStyle::Paris, 0, 7, 0, 0)]
    #[case::paris_two(MulliganStyle::Paris, 2, 5, 0, 0)]
    #[case::paris_seven(MulliganStyle::Paris, 7, 0, 0, 0)]
    #[case::vancouver(MulliganStyle::Vancouver, 0, 7, 0, 0)]
    #[case::vancouver_one(MulliganStyle::Vancouver, 1, 6, 0, 1)]
    #[case::vancouver_three(MulliganStyle::Vancouver, 3, 4, 0, 1)]
    fn a_style_sizes_the_hand_the_bottom_and_the_scry(
        #[case] style: MulliganStyle,
        #[case] taken: u32,
        #[case] hand: usize,
        #[case] bottom: usize,
        #[case] scry: usize,
    ) {
        let house = rules(|r| r.mulligan_style = Some(style));
        let rules = RuleSet::new(&Normal, &house);
        assert_eq!(
            (
                rules.dealt_hand_size(PlayerId(0), taken),
                rules.bottom_count(PlayerId(0), taken),
                rules.scry_after_keep(taken)
            ),
            (hand, bottom, scry)
        );
    }

    #[rstest]
    fn free_mulligans_shrink_no_hand_in_any_style(
        #[values(MulliganStyle::London, MulliganStyle::Paris, MulliganStyle::Vancouver)]
        style: MulliganStyle,
        #[values(0, 1, 2, 3)] free: u32,
        #[values(0, 1, 2, 3, 4)] taken: u32,
    ) {
        let house = rules(|r| {
            r.mulligan_style = Some(style);
            r.free_mulligans = Some(free);
        });
        let rules = RuleSet::new(&Normal, &house);
        let paid = taken.saturating_sub(free) as usize;
        let (hand, bottom) = match style {
            MulliganStyle::London => (7, paid),
            _ => (7 - paid, 0),
        };
        assert_eq!(rules.dealt_hand_size(PlayerId(0), taken), hand);
        assert_eq!(rules.bottom_count(PlayerId(0), taken), bottom);
    }

    #[rstest]
    #[case::london(MulliganStyle::London, 0, (Some(7), 0, 1), (None, None))]
    #[case::london_later(MulliganStyle::London, 3, (Some(7), 3, 4), (None, None))]
    #[case::paris(MulliganStyle::Paris, 0, (Some(6), 0, 0), (None, None))]
    #[case::paris_later(MulliganStyle::Paris, 3, (Some(3), 0, 0), (None, None))]
    #[case::vancouver_first(MulliganStyle::Vancouver, 0, (Some(6), 0, 0), (None, Some(1)))]
    #[case::vancouver_later(MulliganStyle::Vancouver, 2, (Some(4), 0, 0), (Some(1), Some(1)))]
    fn the_options_state_the_next_hand_the_bottoms_and_the_scries(
        #[case] style: MulliganStyle,
        #[case] taken: u32,
        #[case] hand_and_bottoms: (Option<usize>, usize, usize),
        #[case] scries: (Option<usize>, Option<usize>),
    ) {
        let house = rules(|r| r.mulligan_style = Some(style));
        let got = RuleSet::new(&Normal, &house).mulligan_options(PlayerId(0), Vec::new(), taken);
        assert_eq!(
            (
                got.hand_if_mulligan,
                got.bottom_if_keep,
                got.bottom_if_mulligan
            ),
            hand_and_bottoms
        );
        assert_eq!((got.scry_if_keep, got.scry_if_mulligan), scries);
    }
}

#[cfg(test)]
mod commander_tests {
    //! Goal: the rules of Commander are the format's when unset: the tax, the commander damage, the deck size, the copies a card may have, the colour identity and the commanders a seat starts with each follow the house rule, a value equal to the format's as given and `off` and 0 meaning none.
    use mtg_core::house::{CommanderDamageLimit, HouseRules};
    use rstest::rstest;

    use super::*;
    use crate::format::Commander;

    fn rules(set: impl FnOnce(&mut HouseRules)) -> HouseRules {
        let mut house = HouseRules::default();
        set(&mut house);
        house
    }

    #[rstest]
    #[case::the_formats(None, 2)]
    #[case::none(Some(0), 0)]
    #[case::one(Some(1), 1)]
    #[case::the_formats_value_as_given(Some(2), 2)]
    #[case::ten(Some(10), 10)]
    fn the_tax_is_the_rules_or_the_formats(#[case] tax: Option<u32>, #[case] expected: u32) {
        let house = rules(|r| r.commander_tax = tax);
        assert_eq!(RuleSet::new(&Commander, &house).commander_tax(), expected);
    }

    #[rstest]
    #[case::the_formats(None, Some(21))]
    #[case::one(Some(CommanderDamageLimit::Lethal(1)), Some(1))]
    #[case::the_formats_value_as_given(Some(CommanderDamageLimit::Lethal(21)), Some(21))]
    #[case::a_hundred(Some(CommanderDamageLimit::Lethal(100)), Some(100))]
    #[case::off(Some(CommanderDamageLimit::Off), None)]
    fn the_commander_damage_is_the_rules_or_the_formats(
        #[case] limit: Option<CommanderDamageLimit>,
        #[case] expected: Option<u32>,
    ) {
        let house = rules(|r| r.commander_damage = limit);
        assert_eq!(
            RuleSet::new(&Commander, &house).commander_damage(),
            expected
        );
    }

    #[rstest]
    #[case::the_formats_singleton(None, None, Some(1), Some(1))]
    #[case::singleton_on(Some(true), None, Some(1), Some(1))]
    #[case::singleton_off(Some(false), None, Some(1), None)]
    #[case::singleton_off_basics(Some(false), None, None, None)]
    #[case::a_cap_lifts_a_singleton(Some(false), Some(4), Some(1), Some(4))]
    #[case::a_cap_keeps_a_larger_limit(Some(false), Some(4), Some(7), Some(7))]
    #[case::a_cap_leaves_basics_free(Some(false), Some(4), None, None)]
    fn the_copies_limit_is_the_cards_unless_the_table_relaxes_it(
        #[case] singleton: Option<bool>,
        #[case] most: Option<u32>,
        #[case] own: Option<u32>,
        #[case] expected: Option<u32>,
    ) {
        let house = rules(|r| {
            r.deck.singleton = singleton;
            r.deck.max_copies = most;
        });
        assert_eq!(RuleSet::new(&Commander, &house).copies_limit(own), expected);
    }

    #[rstest]
    #[case::the_formats(None, None, 100, true)]
    #[case::sixty(None, Some(60), 60, true)]
    #[case::identity_off(Some(false), Some(40), 40, false)]
    fn the_deck_checks_are_the_rules_or_the_formats(
        #[case] identity: Option<bool>,
        #[case] size: Option<u32>,
        #[case] expected_size: usize,
        #[case] checks_identity: bool,
    ) {
        let house = rules(|r| {
            r.deck.color_identity = identity;
            r.deck.deck_size = size;
        });
        let set = RuleSet::new(&Commander, &house);
        assert_eq!(set.deck_size(100), expected_size);
        assert_eq!(set.checks_color_identity(), checks_identity);
    }

    #[rstest]
    #[case::the_formats(None, 2, true)]
    #[case::one(Some(1), 1, true)]
    #[case::two(Some(2), 2, false)]
    fn the_commanders_a_seat_may_start_with(
        #[case] per_seat: Option<u32>,
        #[case] most: usize,
        #[case] needs_partner: bool,
    ) {
        let house = rules(|r| r.commanders_per_seat = per_seat);
        let set = RuleSet::new(&Commander, &house);
        assert_eq!(
            (set.most_commanders(), set.pair_needs_partner()),
            (most, needs_partner)
        );
    }
}
