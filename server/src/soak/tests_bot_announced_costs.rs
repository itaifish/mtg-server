use super::bot::{Bot, BotAction};
use super::coverage::Line;
use super::style::Style;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, registered, ALICE};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::GameState;
use crate::store::action::GameAction;

const SEEDS: u64 = 32;
const TRAINER: &str = "Thundertrap Trainer";
const OFFSPRING: u32 = 0;
/// {1}{U}
const TRAINER_MANA: u32 = 2;
/// {1}{U} and offspring {4}.
const MANA_WITH_OFFSPRING: u32 = 6;
/// {1}, {U} and {4}.
const SYMBOLS_WITH_OFFSPRING: usize = 3;

struct Cast {
    state: GameState,
    bot: Bot,
    trainer: ObjectId,
}

impl Cast {
    /// The request of the cast action in the bot's log.
    fn request(&self) -> &CastRequest {
        self.bot
            .log
            .iter()
            .find_map(|logged| match &logged.action.action {
                GameAction::CastSpell { request, .. } => Some(request.as_ref()),
                _ => None,
            })
            .expect("a logged cast")
    }

    fn paid_costs(&self) -> &[u32] {
        &self.state.cast_record(self.trainer).unwrap().optional_costs
    }

    fn times(&self, line: Line) -> u32 {
        self.bot.coverage.lines.get(&line).copied().unwrap_or(0)
    }
}

/// Alice holds Thundertrap Trainer with `mana` blue mana in her pool. The
/// bot casts it and answers what the cast asks.
fn cast_trainer(seed: u64, style: Style, mana: u32) -> Cast {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, mana);
    let mut bot = Bot::new(seed, style);
    let first = bot.step(&mut state).unwrap();
    assert!(matches!(first, Some(BotAction::Cast { .. })), "{first:?}");
    while state.pending_decision.is_some() {
        bot.step(&mut state).unwrap();
    }
    Cast {
        state,
        bot,
        trainer,
    }
}

fn extended_casts(mana: u32) -> Vec<Cast> {
    (0..SEEDS)
        .map(|seed| cast_trainer(seed, Style::Extended, mana))
        .collect()
}

// CR 601.2b
#[test]
fn the_extended_bot_announces_the_cost_on_some_seeds_and_is_asked_on_the_others() {
    let casts = extended_casts(MANA_WITH_OFFSPRING);
    let announced = |cast: &Cast| cast.request().optional_costs == Some(vec![OFFSPRING]);

    assert!(casts.iter().any(announced));
    assert!(casts
        .iter()
        .any(|cast| cast.request().optional_costs.is_none()));
    assert!(casts.iter().all(|cast| cast.paid_costs() == [OFFSPRING]));
    assert!(casts
        .iter()
        .all(|cast| cast.times(Line::AnnouncedCost) == u32::from(announced(cast))));
}

// CR 601.2h
#[test]
fn an_announced_cost_is_paid_from_the_pool_on_some_seeds_and_by_symbol_on_the_others() {
    let casts = extended_casts(MANA_WITH_OFFSPRING);
    let announced: Vec<&Cast> = casts
        .iter()
        .filter(|cast| cast.request().optional_costs.is_some())
        .collect();
    let named: Vec<&Cast> = announced
        .iter()
        .copied()
        .filter(|cast| cast.request().payment.is_some())
        .collect();

    assert!(!named.is_empty());
    assert!(named.len() < announced.len());
    for cast in &named {
        let payment = cast.request().payment.as_ref().unwrap();
        let mana: usize = payment.iter().map(|symbol| symbol.paid_with.len()).sum();
        assert_eq!(payment.len(), SYMBOLS_WITH_OFFSPRING);
        assert_eq!(mana, MANA_WITH_OFFSPRING as usize);
        assert_eq!(cast.times(Line::AnnouncedCostNamedPayment), 1);
    }
    assert!(casts
        .iter()
        .filter(|cast| cast.request().payment.is_none())
        .all(|cast| cast.times(Line::AnnouncedCostNamedPayment) == 0));
}

#[test]
fn the_bot_casts_without_a_cost_it_cannot_pay() {
    let casts = extended_casts(TRAINER_MANA);

    assert!(casts
        .iter()
        .all(|cast| cast.request().optional_costs.is_none()));
    assert!(casts.iter().all(|cast| cast.paid_costs().is_empty()));
    assert!(casts
        .iter()
        .all(|cast| cast.times(Line::AnnouncedCost) == 0));
}

#[test]
fn the_same_seed_casts_the_same_way() {
    let log = |seed: u64| {
        let cast = cast_trainer(seed, Style::Purposeful, MANA_WITH_OFFSPRING);
        format!("{:?}", cast.bot.log)
    };

    assert!((0..SEEDS).all(|seed| log(seed) == log(seed)));
}

#[test]
fn the_classic_bot_leaves_the_optional_costs_to_the_engine() {
    assert!((0..SEEDS).all(|seed| {
        cast_trainer(seed, Style::Classic, MANA_WITH_OFFSPRING)
            .request()
            .optional_costs
            .is_none()
    }));
}
