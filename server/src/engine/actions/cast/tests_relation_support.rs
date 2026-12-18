use crate::engine::actions::tests_support::{main_phase_game, ALICE};
use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedTargetKind, TargetController};
use crate::game::effect::{Effect, TargetKind, TargetSpec, Value};
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState, Player};

pub(crate) const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
pub(crate) const SIZE: i32 = 2;
pub(crate) const FIRST: usize = 0;
pub(crate) const SECOND: usize = 1;
const DAMAGE: u32 = 1;

pub(crate) fn three_player_game() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

pub(crate) fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.to_string())
}

pub(crate) fn object(id: ObjectId) -> SpellTarget {
    SpellTarget::Object(id)
}

pub(crate) fn damage(index: usize, valid_kinds: Vec<TargetKind>) -> Effect {
    Effect::DealDamage {
        amount: Value::Constant(DAMAGE),
        target: TargetSpec::Chosen { index, valid_kinds },
    }
}

/// "Deals 1 damage to target `first` and 1 damage to target creature that
/// player or that planeswalker's controller controls."
pub(crate) fn damage_to_related_targets(first: TargetKind) -> Effect {
    let their_creature = TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(TargetKind::Creature),
        player: TargetController::OfTarget(FIRST),
    });
    Effect::Sequence(vec![
        damage(FIRST, vec![first]),
        damage(SECOND, vec![their_creature]),
    ])
}

pub(crate) fn red_cost() -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::Red)],
    }
}

pub(crate) fn add_red(state: &mut GameState, amount: u32) {
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, amount);
}

pub(crate) fn red_in_pool(state: &GameState) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(ManaType::Red)
}

pub(crate) fn offered(state: &GameState) -> Vec<SpellTarget> {
    match &state.pending_decision.as_ref().expect("a choice").kind {
        DecisionKind::ChooseObjects { legal, .. } => legal.clone(),
        other => panic!("not a choice of targets: {other:?}"),
    }
}

pub(crate) fn stack_targets(state: &GameState) -> Vec<SpellTarget> {
    state.stack.entries()[0].targets.clone()
}
