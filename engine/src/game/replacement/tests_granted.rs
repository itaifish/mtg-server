use super::tests::dies;
use crate::game::ability::StaticAbility;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::event::{EventModification, TriggerFilter};
use crate::game::state::tests_helper::{add_creature, two_player_game};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";

fn exile_if_it_would_die() -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: dies(),
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::RedirectToZone(ZoneType::Exile),
        is_self_replacement: true,
    }
}

#[test]
fn a_granted_replacement_ability_exiles_a_creature_that_would_die() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);
    let other = add_creature(&mut state, ALICE, 2, 2);
    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(creature),
        Modification::AddReplacement(Box::new(exile_if_it_would_die())),
    ));

    state.send_to_graveyard(creature);
    state.send_to_graveyard(other);

    // CR 613.1f, 614.1a: the creature has the ability, so it applies.
    assert!(state.exile.contains(&creature));
    assert_eq!(state.player_zones[ALICE].graveyard, [other]);
}

#[test]
fn a_creature_that_lost_its_replacement_ability_dies() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);
    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(creature),
        Modification::AddReplacement(Box::new(exile_if_it_would_die())),
    ));
    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(creature),
        Modification::RemoveAbilities,
    ));

    state.send_to_graveyard(creature);

    // CR 613.1f, 613.7b: the later effect removes the granted ability.
    assert_eq!(state.player_zones[ALICE].graveyard, [creature]);
}
