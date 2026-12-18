use super::{for_player, LegalAction};
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const MARCH: &str = "March of Otherworldly Light";
const BEARS: &str = "Grizzly Bears";

/// March of Otherworldly Light ("mana value X or less") with `{W}` in
/// place of its `{X}{W}` cost.
fn march_without_x() -> CardDefinition {
    CardDefinition {
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::Colored(Color::White)],
        }),
        ..registered(MARCH)
    }
}

fn listed_targets(state: &GameState, spell: ObjectId) -> Vec<SpellTarget> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                ..
            } if object_id == spell => target_requirements
                .first()
                .map(|requirement| requirement.legal_targets.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// CR 107.3: a spell whose cost has no X has X = 0, so "mana value X or
/// less" allows only mana value 0.
#[test]
fn a_spell_with_no_x_lists_only_targets_of_mana_value_zero() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, march_without_x());
    let free_creature = on_battlefield(&mut state, BOB, creature(1, 1));
    let bears = on_battlefield(&mut state, BOB, registered(BEARS));

    let targets = listed_targets(&state, spell);

    assert!(targets.contains(&SpellTarget::Object(free_creature)));
    assert!(!targets.contains(&SpellTarget::Object(bears)));
}
