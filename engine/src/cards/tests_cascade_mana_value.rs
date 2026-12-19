use super::builders::{cost, M1, M2, R};
use super::tests_living_end_support::{choose_named, yes_or_no, YES};
use super::tests_support::{add_mana, cast, game, in_hand, in_library, life, resolve, ALICE};
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::mana::{Color, ManaType};
use crate::game::state::GameState;

const SPLIT_NAME: &str = "Small // Large";
const SMALL: &str = "Small: You gain 1 life.";
const LARGE: &str = "Large: You gain 3 life.";
const SMALL_GAIN: u32 = 1;
const LARGE_GAIN: u32 = 3;
const ONE_HALF: u32 = 1;

fn gain_mode(label: &str, amount: u32) -> Mode {
    Mode {
        label: label.into(),
        effect: ModeEffect::Fixed(Effect::GainLife {
            amount: Value::Constant(amount),
            player: PlayerSpec::Controller,
        }),
    }
}

/// A test-only split card with mana value 2 in the library. Its {R} half
/// is a spell with mana value 1, and its {2}{R} half a spell with mana
/// value 3.
fn split_card() -> CardDefinition {
    CardDefinition {
        name: SPLIT_NAME.into(),
        mana_cost: Some(cost(&[M1, R])),
        colors: vec![Color::Red],
        card_types: vec![CardType::Sorcery],
        casting: CastingRules {
            modes: Some(Modes {
                min: ONE_HALF,
                max: ONE_HALF,
                options: vec![gain_mode(SMALL, SMALL_GAIN), gain_mode(LARGE, LARGE_GAIN)],
            }),
            mode_costs: vec![cost(&[R]), cost(&[M2, R])],
            ..Default::default()
        },
        ..Default::default()
    }
}

fn split_card_on_top(state: &mut GameState) -> ObjectId {
    let id = state.new_object_id();
    let mut card = CardInstance::new(id, ALICE, split_card());
    card.zone_timestamp = state.continuous_effects.take_timestamp();
    state.objects.insert(id, card);
    state.player_zones.get_mut(ALICE).unwrap().library.push(id);
    id
}

/// Violent Outburst has mana value 3.
fn cast_violent_outburst(state: &mut GameState) {
    let outburst = in_hand(state, ALICE, "Violent Outburst");
    add_mana(state, ALICE, ManaType::Red, 1);
    add_mana(state, ALICE, ManaType::Green, 2);
    cast(state, ALICE, outburst, vec![]).unwrap();
}

/// Cascade finds the split card and asks which half to cast.
fn cascade_into_split_card(state: &mut GameState) -> ObjectId {
    let split = split_card_on_top(state);
    cast_violent_outburst(state);
    resolve(state);
    yes_or_no(state, ALICE, YES);
    split
}

// CR 702.85a: the resulting spell's mana value must be less than the
// cascading spell's.
#[test]
fn cascade_cannot_cast_a_half_whose_mana_value_is_not_less() {
    let mut state = game();
    let split = cascade_into_split_card(&mut state);

    choose_named(&mut state, ALICE, LARGE);

    assert!(!state.stack.contains(&split));
    assert!(state.player_zones[ALICE].library.contains(&split));
    assert!(!state.may_cast_free_from_exile(ALICE, split));
}

// CR 608.2g: the cascade ability goes on after the half is cast, so the
// other exiled cards go to the bottom.
#[test]
fn cascade_casts_a_half_whose_mana_value_is_less() {
    let mut state = game();
    let split = split_card_on_top(&mut state);
    let forest = in_library(&mut state, ALICE, &["Forest"])[0];
    cast_violent_outburst(&mut state);
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    let before = life(&state, ALICE);

    choose_named(&mut state, ALICE, SMALL);
    assert!(state.stack.contains(&split));
    assert!(state.exile.is_empty());
    assert!(state.player_zones[ALICE].library.contains(&forest));
    resolve(&mut state);

    assert_eq!(
        life(&state, ALICE),
        before + i32::try_from(SMALL_GAIN).unwrap()
    );
}
