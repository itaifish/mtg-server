use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    land, life, main_phase_game, on_battlefield, pass_all, push_ability, registered, ALICE, BOB,
};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_object;
use crate::game::state::{DecisionAnswer, GameState};

/// A modal instant: "Wear: Destroy target artifact."
const MODAL_INSTANT: &str = "Wear // Tear";
const WEAR: u32 = 0;
/// "Each spell that would cost less than three mana to cast costs three
/// mana to cast."
const COST_FLOOR: &str = "Trinisphere";
const LIFE_AFTER_THE_CAST: u32 = 1;

fn exiled_instant(state: &mut GameState) -> ObjectId {
    let card = add_object(state, ALICE, registered(MODAL_INSTANT));
    state.exile.insert(card);
    card
}

fn artifact() -> CardDefinition {
    CardDefinition {
        name: "Test Artifact".into(),
        card_types: vec![CardType::Artifact],
        ..Default::default()
    }
}

/// Resolves an ability of Alice's: "Cast a copy of `card`. You gain 1
/// life."
fn cast_copy_then_gain_life(state: &mut GameState, card: ObjectId) {
    let source = on_battlefield(state, ALICE, land());
    let effect = Effect::Sequence(vec![
        ControlEffect::CastImprintedCopy {
            card_id: card,
            targets: vec![],
        }
        .into(),
        Effect::GainLife {
            amount: Value::Constant(LIFE_AFTER_THE_CAST),
            player: PlayerSpec::Controller,
        },
    ]);
    push_ability(state, ALICE, source, effect, vec![]);
    pass_all(state).unwrap();
}

fn copies(state: &GameState) -> usize {
    state.objects.values().filter(|card| card.is_copy).count()
}

fn answer(state: &mut GameState, answer: DecisionAnswer) {
    resolve_choice(state, ALICE, answer).unwrap();
}

// CR 608.2g, 707.12: the copy is cast while the ability resolves, and the
// rest of the ability goes on after the choices of the cast.
#[test]
fn the_rest_of_the_ability_resolves_after_the_copy_asks_its_mode_and_target() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, artifact());
    let card = exiled_instant(&mut state);
    let before = life(&state, ALICE);

    cast_copy_then_gain_life(&mut state, card);
    answer(&mut state, DecisionAnswer::Modes(vec![WEAR]));
    let targets = vec![SpellTarget::Object(target)];
    answer(&mut state, DecisionAnswer::Objects(targets));

    assert!(state.pending_decision.is_none());
    assert_eq!(copies(&state), 1);
    assert_eq!(state.stack.len(), 1);
    assert_eq!(life(&state, ALICE), before + LIFE_AFTER_THE_CAST as i32);
}

// CR 707.12, 704.5e: a copy of a card that is not cast ceases to exist.
// CR 608.2g: the rest of the ability still resolves. Trinisphere makes the
// copy cost three mana, which Alice finds she cannot pay after she chose
// its mode and target.
#[test]
fn a_copy_whose_cast_is_abandoned_after_its_choices_ceases_to_exist() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, BOB, registered(COST_FLOOR));
    let target = on_battlefield(&mut state, BOB, artifact());
    let card = exiled_instant(&mut state);
    let before = life(&state, ALICE);

    cast_copy_then_gain_life(&mut state, card);
    assert_eq!(copies(&state), 1);
    answer(&mut state, DecisionAnswer::Modes(vec![WEAR]));
    let targets = vec![SpellTarget::Object(target)];
    answer(&mut state, DecisionAnswer::Objects(targets));

    assert!(state.pending_decision.is_none());
    assert_eq!(copies(&state), 0);
    assert_eq!(state.exile.iter().copied().collect::<Vec<_>>(), [card]);
    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), before + LIFE_AFTER_THE_CAST as i32);
}
