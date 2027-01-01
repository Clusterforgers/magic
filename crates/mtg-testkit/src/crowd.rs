//! Tables of hundreds or thousands of tokens alike, each with what one move over them asks of the engine: a pass, a trigger
//! of each token, an attack with all of them, half as many more at once, all of them dying; and random crowds of mixed
//! tokens (`docs/performance.md`, Crowds). The example `crowd_cost` times them and the `cost` family bounds how they grow.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, Decision, DecisionKind, PriorityAction};
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameSetup};

use crate::cards::free_creature;
use crate::corpus::card;
use crate::driver::Driver;
use crate::scenario::{Scenario, ScenarioError, ready};

/// Seats at every crowd.
pub const SEATS: usize = 3;

/// What happens over a crowd of tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crowd {
    /// Everybody passes priority once.
    Pass,
    /// Every token triggers as the next step begins, and the triggers resolve.
    Triggers,
    /// Every token attacks one player, and nobody blocks.
    Attack,
    /// Half as many tokens again come at once.
    Arrive,
    /// Every token dies at once.
    Die,
}

impl Crowd {
    /// Every crowd.
    pub const ALL: [Crowd; 5] = [
        Crowd::Pass,
        Crowd::Triggers,
        Crowd::Attack,
        Crowd::Arrive,
        Crowd::Die,
    ];

    /// The name on a command line.
    pub const fn name(self) -> &'static str {
        match self {
            Crowd::Pass => "pass",
            Crowd::Triggers => "triggers",
            Crowd::Attack => "attack",
            Crowd::Arrive => "arrive",
            Crowd::Die => "die",
        }
    }

    /// The table: `count` tokens of the first seat under an anthem.
    pub fn setup(self, count: usize) -> Result<GameSetup, ScenarioError> {
        let device = match self {
            Crowd::Pass | Crowd::Attack | Crowd::Triggers => None,
            Crowd::Arrive => Some(makes(count.div_ceil(2))),
            Crowd::Die => Some(SWEEP.to_owned()),
        };
        let own = std::iter::once(ready(card("Glorious Anthem")?))
            .chain(device.map(|effect| device_with(&effect)).transpose()?)
            .chain(std::iter::repeat_n(ready(self.token()?), count));
        Scenario::new(SEATS)
            .seed(7)
            .at(9, 0, Step::Main1)
            .life(0, 1_000_000)
            .life(1, 1_000_000)
            .life(2, 1_000_000)
            .library(0, vec![free_creature("Card", 1, 1); 20])
            .library(1, vec![free_creature("Card", 1, 1); 20])
            .battlefield(0, own)
            .battlefield(1, vec![ready(free_creature("Watcher", 2, 2)); 3])
            .setup()
    }

    fn token(self) -> Result<Arc<CardDefinition>, ScenarioError> {
        let mut token = (*free_creature("Faerie", 1, 1)).clone();
        token.subtypes.push(Subtype("Faerie".to_owned()));
        if self == Crowd::Triggers {
            token = token.with_rules(rules(TRIGGER)?);
        }
        Ok(Arc::new(token))
    }

    /// The answer the crowd is there for when this is the question for it, else the one that decides least.
    pub fn answer(self, engine: &Engine, decision: &Decision) -> Answer {
        let first = decision.player == PlayerId::from_index(0);
        match &decision.kind {
            DecisionKind::Priority(options) if first => {
                let device = options.abilities.iter().find(|ability| {
                    let source = engine.state().object(ability.object);
                    source.is_some_and(|object| object.card().name == "Device")
                });
                Answer::Priority(device.map_or(PriorityAction::Pass, |ability| {
                    PriorityAction::Activate(*ability)
                }))
            }
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            DecisionKind::DeclareAttackers(options) if self == Crowd::Attack => {
                let target = AttackTarget::Player(PlayerId::from_index(1));
                let all = options.attackers.iter();
                Answer::DeclareAttackers(all.map(|option| (option.object, target)).collect())
            }
            _ => Driver::passive_answer(decision),
        }
    }

    /// Whether what the crowd is there for has happened, `given` answers in.
    pub fn is_over(self, engine: &Engine, given: usize) -> bool {
        let state = engine.state();
        let empty = state.zone(Zone::Stack).is_empty();
        match self {
            Crowd::Pass => given >= SEATS,
            Crowd::Triggers => given > SEATS && empty && state.turn().step() != Step::Main1,
            Crowd::Attack => state.turn().step() == Step::Main2,
            Crowd::Arrive | Crowd::Die => given > 1 && empty,
        }
    }
}

/// What the creatures of a mixed crowd do, beside nothing: triggers of their own and on others, on steps, on life and on
/// damage, statics that reach others or read the board, and tokens that bring tokens.
const KINDS: [&str; 16] = [
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"GainLife":{"who":"You","amount":1}}]}}"#,
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"LoseLife":{"who":"Opponents","amount":1}}]}}"#,
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"GainLife":{"who":"You","amount":1}}]}}"#,
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1","count":1}}]}}"#,
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"LoseLife":{"who":"Opponents","amount":1}}]}}"#,
    r#"{"Triggered":{"when":{"Attacks":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"effects":[{"GainLife":{"who":"You","amount":1}}]}}"#,
    TRIGGER,
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"LoseLife":{"who":"You","amount":1}}]}}"#,
    r#"{"Triggered":{"when":{"LifeGained":{"who":"You"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1","count":1}}]}}"#,
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"]}},"effects":[{"Draw":{"who":"You","count":1}}]}}"#,
    r#"{"Triggered":{"when":{"SpellCast":{"what":[],"by":"You"}},"effects":[{"DealDamage":{"to":"Opponents","amount":1}}]}}"#,
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":0}}]}}"#,
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"Type":"Creature"}]},"toughness":3}}]}}"#,
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"In":"Graveyard"}]},"toughness":2}}]}}"#,
    r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#,
    r#"{"Keyword":"Flying"}"#,
];

/// The devices of a mixed crowd: each is free, taps and does this.
const DEVICES: [&str; 5] = [
    SWEEP,
    r#"{"PutCounters":{"on":{"Each":[{"Type":"Creature"}]},"counter":"-1/-1","count":1}}"#,
    r#"{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"counter":"+1/+1","count":1}}"#,
    r#"{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":1}}"#,
    r#"{"ReturnToHand":{"what":{"Each":[{"Type":"Creature"}]}}}"#,
];

/// A table of three seats with about `count` creatures each, in runs of equal ones of a few kinds, and devices that make
/// tokens, double them, hurt or remove them all: what random games over many alike permanents are played on. A device the
/// rules of this build do not read is left out.
pub fn mixed(seed: u64, count: usize) -> Result<GameSetup, ScenarioError> {
    let mut rng = GameRng::substream(seed, 77);
    let mut scenario = Scenario::new(SEATS).seed(seed).at(3, 0, Step::Main1);
    for seat in 0..SEATS {
        let mut own = Vec::new();
        while own.len() < count {
            let mut card = (*free_creature("", 1, 1)).clone();
            let first = rng.index(KINDS.len() + 2);
            let second = rng.index(KINDS.len() * 2);
            card.name = format!("Kind {first} {second}");
            for kind in [first, second] {
                if let Some(json) = KINDS.get(kind) {
                    card = card.with_rules(rules(json)?);
                }
            }
            let card = Arc::new(card);
            own.extend(vec![ready(card); 1 + rng.index(8)]);
        }
        own.truncate(count);
        own.push(device_with(&makes(2 + rng.index(count)))?);
        if let Ok(device) = device_with(DEVICES[rng.index(DEVICES.len())]) {
            own.push(device);
        }
        if rng.index(3) == 0 {
            own.push(ready(card("Parallel Lives")?));
        }
        if rng.index(3) == 0 {
            own.push(ready(card("Glorious Anthem")?));
        }
        scenario = scenario
            .life(seat, 200)
            .library(seat, vec![free_creature("Card", 1, 1); 60])
            .battlefield(seat, own);
    }
    scenario.setup()
}

/// Tables of thousands of permanents for a bot to think at: what one of its plays asks of the engine there takes far longer
/// than its clock (`docs/performance.md`, Thoughts in a crowd).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Throng {
    /// Tokens of every seat beside token doublers, and an Astral Dragon in hand that copies one of them.
    Doubled,
    /// Creatures of every kind of trigger and static ability, and devices that make, hurt or remove them.
    Mixed,
    /// Tokens alike under an anthem on both sides, some spells in hand.
    Alike,
    /// Creatures that count each other, under several Coats of Arms.
    Counted,
}

impl Throng {
    /// Every table.
    pub const ALL: [Throng; 4] = [
        Throng::Doubled,
        Throng::Mixed,
        Throng::Alike,
        Throng::Counted,
    ];

    /// The name on a command line.
    pub const fn name(self) -> &'static str {
        match self {
            Throng::Doubled => "doubled",
            Throng::Mixed => "mixed",
            Throng::Alike => "alike",
            Throng::Counted => "counted",
        }
    }

    /// The table with about `count` permanents in all.
    pub fn setup(self, count: usize) -> Result<GameSetup, ScenarioError> {
        let each = count / SEATS;
        let lands = || -> Result<Vec<_>, ScenarioError> {
            let names = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
            let cycle = names.iter().cycle().take(20);
            cycle.map(|name| Ok(ready(card(name)?))).collect()
        };
        let (own, hand): (&[&str], &[&str]) = match self {
            Throng::Mixed => return mixed(7, each.saturating_sub(3)),
            Throng::Doubled => (
                &["Doubling Season", "Doubling Season", "Parallel Lives"],
                &["Astral Dragon", "Rite of Replication", "Lightning Bolt"],
            ),
            Throng::Alike => (
                &["Glorious Anthem"],
                &["Overrun", "Wrath of God", "Lightning Bolt", "Clone"],
            ),
            Throng::Counted => (
                &["Coat of Arms", "Coat of Arms", "Glorious Anthem"],
                &["Overrun", "Wrath of God", "Murder"],
            ),
        };
        let mut scenario = Scenario::new(SEATS).seed(7).at(9, 0, Step::Main1);
        for seat in 0..SEATS {
            let mut laid = lands()?;
            for name in own {
                laid.push(ready(card(name)?));
            }
            let token = ready(Crowd::Attack.token()?);
            let left = each.saturating_sub(laid.len());
            laid.extend(std::iter::repeat_n(token, left));
            let hand: Result<Vec<_>, _> = hand.iter().map(|name| card(name)).collect();
            scenario = scenario
                .life(seat, 40)
                .library(seat, vec![free_creature("Card", 1, 1); 30])
                .hand(seat, hand?)
                .battlefield(seat, laid);
        }
        scenario.setup()
    }
}

/// Each token's own trigger: its controller gains a life as combat begins.
const TRIGGER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"GainLife":{"who":"You","amount":1}}]}}"#;

const SWEEP: &str = r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#;

fn makes(count: usize) -> String {
    let token = r#"{"Custom":{"name":"Faerie","colors":["Blue"],"types":["Creature"],"subtypes":["Faerie"],"power":1,"toughness":1}}"#;
    format!(r#"{{"CreateToken":{{"token":{token},"count":{count}}}}}"#)
}

fn rules(json: &str) -> Result<Ability, ScenarioError> {
    serde_json::from_str(json).map_err(|error| ScenarioError::Unread(error.to_string()))
}

fn device_with(effect: &str) -> Result<mtg_engine::PresetPermanent, ScenarioError> {
    let ability = format!(r#"{{"Activated":{{"cost":["Tap"],"effects":[{effect}]}}}}"#);
    let device = CardDefinition::new("Device").with_type(CardType::Artifact);
    Ok(ready(Arc::new(device.with_rules(rules(&ability)?))))
}
