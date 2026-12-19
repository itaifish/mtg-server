use std::collections::HashMap;

use super::tests_resolution_mana::{
    add_mana, cast_the_copy, copy_was_kicked, kick, kicker_is_offered, scepter_with_chant,
    white_in_pool,
};
use crate::engine::actions::tests_support::{on_battlefield, ALICE};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::zone::ZoneType;

/// An artifact with "{T}, Sacrifice this artifact: Add {W}."
fn sacrificed_for_white() -> CardDefinition {
    let ability = ActivatedAbility::mana(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        vec![ManaProduction::new(ManaType::White, 1)],
    );
    CardDefinition {
        name: "Test Petal".into(),
        card_types: vec![CardType::Artifact],
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    }
}

// CR 608.2g, 601.2g: the engine sacrifices no permanent for mana, so the
// copy is not offered a kicker that only the artifact could pay, and it is
// cast without the kicker.
#[test]
fn a_kicker_that_only_a_sacrificed_source_pays_is_not_offered_to_the_copy() {
    let (mut state, scepter) = scepter_with_chant();
    let petal = on_battlefield(&mut state, ALICE, sacrificed_for_white());

    cast_the_copy(&mut state, scepter);

    assert!(state.pending_decision.is_none());
    assert!(!copy_was_kicked(&state));
    assert!(state.battlefield.contains(&petal));
}

// CR 608.2g: mana that the artifact added before the ability resolved is
// in the pool, so the kicker is offered and paid.
#[test]
fn mana_floated_from_a_sacrificed_source_pays_the_kicker_of_the_copy() {
    let (mut state, scepter) = scepter_with_chant();
    add_mana(&mut state, ManaType::White, 1);

    cast_the_copy(&mut state, scepter);
    assert!(kicker_is_offered(&state));
    kick(&mut state);

    assert!(copy_was_kicked(&state));
    assert_eq!(white_in_pool(&state), 0);
}
