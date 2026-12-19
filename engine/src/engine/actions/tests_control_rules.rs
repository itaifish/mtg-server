use super::tests_support::{
    assert_illegal, creature, free_spell, in_hand, in_library, main_phase_game, on_battlefield,
    ALICE, BOB,
};
use super::{cast_spell, pass_priority};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{
    chosen_number_counter, ControlRule, Duration, RuleAbility, RuleEffectKind,
};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const DRAW_LIMIT: u32 = 1;
const CHOSEN_NUMBER: u32 = 2;
const NOT_SORCERY_SPEED: &str = "this is possible only in your main phase while the stack is empty";
const MANA_VALUE_FORBIDDEN: &str = "an effect says spells with that mana value can't be cast";

fn rule_permanent(state: &mut GameState, owner: &str, rule: ControlRule) -> ObjectId {
    let ability: StaticAbility = RuleAbility::from(rule).into();
    let definition = CardDefinition {
        name: "Test Rule".into(),
        card_types: vec![CardType::Enchantment],
        abilities: Abilities {
            static_abilities: [(ZoneType::Battlefield, vec![ability])].into(),
            ..Default::default()
        },
        ..Default::default()
    };
    on_battlefield(state, owner, definition)
}

fn gain_one() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

/// A spell with mana value 2 that costs nothing more than its symbols say.
fn two_mana_spell(card_type: CardType) -> CardDefinition {
    CardDefinition {
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::Generic(CHOSEN_NUMBER)],
        }),
        ..free_spell(card_type, gain_one())
    }
}

#[test]
fn the_draw_limit_stops_an_opponent_and_not_the_controller() {
    let mut state = main_phase_game();
    rule_permanent(
        &mut state,
        ALICE,
        ControlRule::OpponentsDrawLimit(DRAW_LIMIT),
    );
    in_library(&mut state, ALICE, 3);
    in_library(&mut state, BOB, 3);

    assert!(state.draw_card(BOB));
    assert!(!state.draw_card(BOB), "the second draw does not happen");
    assert!(state.draw_card(ALICE));
    assert!(state.draw_card(ALICE));

    assert_eq!(state.player_zones[BOB].library.len(), 2);
    assert!(!state.get_player(BOB).unwrap().drew_from_empty_library);
}

#[test]
fn the_draw_limit_counts_each_turn_apart() {
    let mut state = main_phase_game();
    rule_permanent(
        &mut state,
        ALICE,
        ControlRule::OpponentsDrawLimit(DRAW_LIMIT),
    );
    in_library(&mut state, BOB, 3);
    assert!(state.draw_card(BOB));

    state.turn_trackers.reset_for_new_turn();

    assert!(state.draw_card(BOB));
}

// CR 307.5: an instant in response is not "any time they could cast a
// sorcery".
#[test]
fn an_opponent_under_the_sorcery_rule_cannot_respond_with_an_instant() {
    let mut state = main_phase_game();
    rule_permanent(&mut state, ALICE, ControlRule::OpponentsCastOnlyAsSorcery);
    let alice_spell = in_hand(&mut state, ALICE, free_spell(CardType::Instant, gain_one()));
    let bob_spell = in_hand(&mut state, BOB, free_spell(CardType::Instant, gain_one()));
    cast_spell(&mut state, ALICE, alice_spell, &[], vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    let response = cast_spell(&mut state, BOB, bob_spell, &[], vec![]);

    assert_illegal(response, NOT_SORCERY_SPEED);
    assert!(state.casts_only_as_sorcery(BOB));
    assert!(!state.casts_only_as_sorcery(ALICE));
}

// CR 101.2: the restriction wins over a permission to cast sorceries as
// though they had flash.
#[test]
fn the_sorcery_rule_wins_over_a_flash_permission() {
    let mut state = main_phase_game();
    rule_permanent(&mut state, ALICE, ControlRule::OpponentsCastOnlyAsSorcery);
    state.add_rule_effect(
        RuleEffectKind::MayCastSorceriesAsFlash(BOB.into()),
        Duration::UntilEndOfTurn,
    );
    let sorcery = in_hand(&mut state, BOB, free_spell(CardType::Sorcery, gain_one()));
    pass_priority(&mut state, ALICE).unwrap();

    assert!(state.may_cast_sorceries_as_flash(BOB));
    assert_illegal(
        cast_spell(&mut state, BOB, sorcery, &[], vec![]),
        NOT_SORCERY_SPEED,
    );
}

#[test]
fn a_flash_permission_lets_a_sorcery_be_cast_on_an_opponents_turn() {
    let mut state = main_phase_game();
    state.add_rule_effect(
        RuleEffectKind::MayCastSorceriesAsFlash(BOB.into()),
        Duration::UntilEndOfTurn,
    );
    let sorcery = in_hand(&mut state, BOB, free_spell(CardType::Sorcery, gain_one()));
    let creature_card = in_hand(&mut state, BOB, creature(1, 1));
    pass_priority(&mut state, ALICE).unwrap();

    cast_spell(&mut state, BOB, sorcery, &[], vec![]).unwrap();
    assert!(cast_spell(&mut state, BOB, creature_card, &[], vec![]).is_err());
}

#[test]
fn the_chosen_number_forbids_noncreature_spells_with_that_mana_value_only() {
    let mut state = main_phase_game();
    let rule = ControlRule::NoncreatureSpellsWithChosenManaValueCantBeCast;
    let source = rule_permanent(&mut state, BOB, rule);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .add_counters(chosen_number_counter(CHOSEN_NUMBER), 1);
    let forbidden = in_hand(&mut state, ALICE, two_mana_spell(CardType::Instant));
    let creature_spell = in_hand(&mut state, ALICE, two_mana_spell(CardType::Creature));
    let free = in_hand(&mut state, ALICE, free_spell(CardType::Instant, gain_one()));

    let listed: Vec<ObjectId> = for_player(&state, ALICE)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::CastSpell { object_id, .. } => Some(object_id),
            _ => None,
        })
        .collect();

    assert!(!listed.contains(&forbidden));
    assert!(listed.contains(&creature_spell));
    assert!(listed.contains(&free));
    assert_illegal(
        cast_spell(&mut state, ALICE, forbidden, &[], vec![]),
        MANA_VALUE_FORBIDDEN,
    );
}

#[test]
fn a_permanent_with_no_chosen_number_forbids_nothing() {
    let mut state = main_phase_game();
    let rule = ControlRule::NoncreatureSpellsWithChosenManaValueCantBeCast;
    rule_permanent(&mut state, BOB, rule);

    assert_eq!(
        state.spell_mana_value_prohibition(&[CardType::Instant], 0),
        None
    );
}
