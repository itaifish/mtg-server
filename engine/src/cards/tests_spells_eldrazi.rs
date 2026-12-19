use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, object,
    permanent, player, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_mana_ability, cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

#[test]
fn all_is_dust_makes_each_player_sacrifice_their_colored_permanents() {
    let mut state = game();
    let pride = permanent(&mut state, ALICE, "Ocelot Pride");
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let trinisphere = permanent(&mut state, BOB, "Trinisphere");
    let plains = permanent(&mut state, BOB, "Plains");
    let dust = in_hand(&mut state, ALICE, "All Is Dust");
    add_mana(&mut state, ALICE, ManaType::Colorless, 7);

    cast(&mut state, ALICE, dust, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), [pride, dust]);
    assert_eq!(graveyard(&state, BOB), [lions, moon]);
    assert!(state.battlefield.contains(&trinisphere));
    assert!(state.battlefield.contains(&plains));
}

fn cast_kozileks_command(
    state: &mut GameState,
    modes: &[u32],
    targets: Vec<SpellTarget>,
) -> Result<ObjectId, ActionError> {
    let command = in_hand(state, ALICE, "Kozilek's Command");
    add_mana(state, ALICE, ManaType::Colorless, 4);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: command,
            modes: Some(modes.to_vec()),
            targets: Some(targets),
            x: Some(2),
            ..Default::default()
        },
    )?;
    Ok(command)
}

#[test]
fn kozileks_command_makes_spawn_and_exiles_a_creature_with_mana_value_x_or_less() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");

    cast_kozileks_command(&mut state, &[0, 2], vec![player(ALICE), object(bears)]).unwrap();
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
    resolve(&mut state);

    assert_eq!(tokens_named(&state, "Eldrazi Spawn").len(), 2);
    assert!(state.exile.contains(&bears));
}

#[test]
fn kozileks_command_cannot_target_a_creature_with_mana_value_above_x() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");

    let result = cast_kozileks_command(&mut state, &[0, 2], vec![player(ALICE), object(giant)]);

    assert_illegal(result.map(|_| ()), ILLEGAL_TARGET);
}

#[test]
fn kozileks_command_scries_draws_and_exiles_cards_from_graveyards() {
    let mut state = game();
    let library = in_library(&mut state, ALICE, &["Plains", "Forest", "Mountain"]);
    let (forest, mountain) = (library[1], library[2]);
    let hers = in_graveyard(&mut state, ALICE, "Plains");
    let his = in_graveyard(&mut state, BOB, "Forest");

    let targets = vec![player(ALICE), object(hers), object(his)];
    cast_kozileks_command(&mut state, &[1, 3], targets).unwrap();
    resolve(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(mountain)]),
    );

    assert_eq!(state.player_zones[ALICE].library.first(), Some(&mountain));
    assert_eq!(hand(&state, ALICE), [forest]);
    assert!(state.exile.contains(&hers) && state.exile.contains(&his));
}

#[test]
fn an_eldrazi_spawn_is_sacrificed_for_colorless_mana() {
    let mut state = game();
    cast_kozileks_command(&mut state, &[0, 3], vec![player(ALICE)]).unwrap();
    resolve(&mut state);
    let spawn = tokens_named(&state, "Eldrazi Spawn")[0];

    activate_mana_ability(&mut state, ALICE, spawn, 0).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Colorless), 1);
    assert!(!state.battlefield.contains(&spawn));
}
