use super::{check_actions, Tally};
use crate::engine::actions::tests_support::{
    chosen, creature, free_spell, in_hand, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::effect::{Effect, TargetKind, Value};
use crate::game::mana::{Color, ManaCost, ManaSymbol};

const DAMAGE: u32 = 1;
/// The mana cost and the pitch cost.
const WAYS: u64 = 2;

/// An instant that deals 1 damage to target creature for {R}, or for
/// nothing with evoke.
fn shock_with_evoke() -> CardDefinition {
    let mut card = free_spell(
        CardType::Instant,
        Effect::DealDamage {
            amount: Value::Constant(DAMAGE),
            target: chosen(0, TargetKind::Creature),
        },
    );
    card.mana_cost = Some(ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::Red)],
    });
    card.casting = CastingRules {
        alternative_costs: vec![AlternativeCost::evoke(ManaCost { symbols: vec![] })],
        ..Default::default()
    };
    card
}

#[test]
fn the_check_casts_a_spell_each_way_the_player_can_cast_it() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, BOB, creature(2, 2));
    let spell = in_hand(&mut state, ALICE, shock_with_evoke());
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == spell))
        .collect();
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert_eq!(found, vec![]);
    assert_eq!(tally.casts, WAYS);
    assert_eq!(tally.unsettled_unlisted, 0);
}
