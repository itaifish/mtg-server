use super::{for_player, LegalAction};
use crate::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const MARCH: &str = "March of Otherworldly Light";
const BEARS: &str = "Grizzly Bears";
const ULAMOG: &str = "Ulamog, the Ceaseless Hunger";

fn listed_targets(state: &GameState, spell: ObjectId) -> Option<Vec<SpellTarget>> {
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
}

/// CR 601.2b: X is announced after the spell is listed, so March of
/// Otherworldly Light lists every artifact, creature and enchantment, whatever
/// its mana value.
#[test]
fn march_of_otherworldly_light_is_listed_with_targets_of_any_mana_value() {
    let mut state = main_phase_game();
    let march = in_hand(&mut state, ALICE, registered(MARCH));
    let bears = on_battlefield(&mut state, BOB, registered(BEARS));
    let ulamog = on_battlefield(&mut state, BOB, registered(ULAMOG));

    let targets = listed_targets(&state, march).expect("March is listed");

    assert!(targets.contains(&SpellTarget::Object(bears)));
    assert!(targets.contains(&SpellTarget::Object(ulamog)));
}
