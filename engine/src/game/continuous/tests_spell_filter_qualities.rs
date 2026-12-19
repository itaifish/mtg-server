use super::{RuleAbility, SpellFilter};
use crate::cards::card_by_name;
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::CardDefinition;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const REDUCTION: u32 = 1;
const MINIMUM: u32 = 7;
const DEVOURER: &str = "Devourer of Destiny";
const FLESHRAKER: &str = "Glaring Fleshraker";
const ARCHON: &str = "Archon of Cruelty";

fn with_reduction() -> GameState {
    let mut state = two_player_game();
    let source = CardDefinition {
        name: "Test Reducer".into(),
        abilities: Abilities {
            static_abilities: [(
                ZoneType::Battlefield,
                vec![StaticAbility::from(RuleAbility::SpellsCostLess {
                    spells: SpellFilter::yours().colorless_with_mana_value_at_least(MINIMUM),
                    amount: REDUCTION,
                })],
            )]
            .into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = add_object(&mut state, ALICE, source);
    state.battlefield.insert(id);
    state
}

fn reduction_for(name: &str) -> u32 {
    let state = with_reduction();
    let definition = card_by_name(name).expect("registered").clone();
    state
        .spell_cost_changes_for_card(ALICE, &definition)
        .reduction
}

// CR 601.2f, 105.2c, 202.3
#[test]
fn a_colorless_filter_with_a_mana_value_floor_reduces_only_big_colorless_spells() {
    assert_eq!(reduction_for(DEVOURER), REDUCTION);
    assert_eq!(reduction_for(FLESHRAKER), 0, "mana value 3");
    assert_eq!(reduction_for(ARCHON), 0, "black");
}
