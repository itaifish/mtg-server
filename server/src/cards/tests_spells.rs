use super::spells::CHARGE;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::cast::NOT_ENOUGH_MANA;
use crate::engine::actions::combat::{declare_attackers, CREATURES_CANT_ATTACK};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{
    activate_mana_ability, cast_spell_with, pass_priority, play_land, ActionError,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::ability::{AbilityEffect, MOUNTAIN, PLAINS};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::continuous::{CANT_CAST_SPELLS, SPELL_LIMIT_REACHED};
use crate::game::counter::CounterType;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;

fn paid_with(mana: &[ManaType]) -> SymbolPayment {
    SymbolPayment {
        paid_with: mana.to_vec(),
    }
}

fn subtypes(state: &GameState, object_id: ObjectId) -> Vec<String> {
    state.effective_card(object_id).unwrap().subtypes
}

/// The mana types that the mana abilities of a permanent add.
fn produced(state: &GameState, object_id: ObjectId) -> Vec<ManaType> {
    state
        .effective_card(object_id)
        .unwrap()
        .activated_abilities(ZoneType::Battlefield)
        .into_iter()
        .filter_map(|ability| match ability.effect {
            AbilityEffect::AddMana(productions) => Some(productions),
            AbilityEffect::AddManaConditional { base, .. } => Some(base),
            AbilityEffect::Effect(_) => None,
        })
        .flatten()
        .map(|production| production.mana_type)
        .collect()
}

fn cast_blood_moon(state: &mut GameState) -> ObjectId {
    let moon = in_hand(state, ALICE, "Blood Moon");
    add_mana(state, ALICE, ManaType::Red, 3);
    cast(state, ALICE, moon, vec![]).unwrap();
    resolve(state);
    moon
}

#[test]
fn blood_moon_makes_nonbasic_lands_mountains() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let plains = permanent(&mut state, BOB, "Plains");

    let moon = cast_blood_moon(&mut state);

    assert!(state.battlefield.contains(&moon));
    assert_eq!(subtypes(&state, foundry), [MOUNTAIN]);
    assert_eq!(produced(&state, foundry), [ManaType::Red]);
    assert_eq!(subtypes(&state, plains), [PLAINS]);
}

#[test]
fn blood_moon_removes_the_enters_text_of_a_nonbasic_land() {
    let mut state = game();
    cast_blood_moon(&mut state);
    let foundry = in_hand(&mut state, ALICE, "Sacred Foundry");

    play_land(&mut state, ALICE, foundry).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.battlefield.contains(&foundry));
    assert!(!state.objects[&foundry].tapped);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn blood_moon_ends_when_it_leaves_the_battlefield() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let moon = cast_blood_moon(&mut state);

    state.send_to_graveyard(moon);

    assert_eq!(subtypes(&state, foundry), [MOUNTAIN, PLAINS]);
    assert_eq!(produced(&state, foundry), [ManaType::Red, ManaType::White]);
}

#[test]
fn galvanic_discharge_deals_damage_equal_to_the_energy_paid() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, discharge, vec![object(giant)]).unwrap();
    resolve(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.kind, DecisionKind::ChooseNumber { min: 0, max: 3 });
    answer(&mut state, ALICE, DecisionAnswer::Number(3));

    assert_eq!(graveyard(&state, BOB), [giant]);
    assert_eq!(graveyard(&state, ALICE), [discharge]);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 0);
}

#[test]
fn galvanic_discharge_keeps_the_energy_that_is_not_paid() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, discharge, vec![object(giant)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(1));

    assert_eq!(state.objects[&giant].damage_marked, 1);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 2);
}

#[test]
fn thraben_charm_asks_for_its_mode_and_deals_twice_the_creature_count() {
    let mut state = game();
    permanent(&mut state, ALICE, "Savannah Lions");
    permanent(&mut state, ALICE, "Savannah Lions");
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, charm, vec![]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 1, max: 1, .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(giant)]),
    );

    assert!(state.stack.contains(&charm));
    resolve(&mut state);
    assert_eq!(graveyard(&state, BOB), [giant]);
}

#[test]
fn thraben_charm_destroys_target_enchantment() {
    let mut state = game();
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: charm,
            modes: Some(vec![1]),
            targets: Some(vec![object(moon)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [moon]);
}

#[test]
fn thraben_charm_exiles_any_number_of_target_players_graveyards() {
    let mut state = game();
    let hers = in_graveyard(&mut state, ALICE, "Plains");
    let his = in_graveyard(&mut state, BOB, "Forest");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: charm,
            modes: Some(vec![2]),
            targets: Some(vec![player(ALICE), player(BOB)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&hers) && state.exile.contains(&his));
    assert!(graveyard(&state, BOB).is_empty());
    assert_eq!(graveyard(&state, ALICE), [charm]);
}

fn cast_chalice(state: &mut GameState, x: usize) -> ObjectId {
    let chalice = in_hand(state, ALICE, "Chalice of the Void");
    add_mana(state, ALICE, ManaType::Colorless, 2 * x as u32);
    let for_x = paid_with(&vec![ManaType::Colorless; x]);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: chalice,
            payment: (x > 0).then(|| vec![for_x.clone(), for_x]),
            targets: Some(vec![]),
            x: Some(x as u32),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    chalice
}

fn bob_bolts_alice(state: &mut GameState) -> ObjectId {
    let bolt = in_hand(state, BOB, "Lightning Bolt");
    add_mana(state, BOB, ManaType::Red, 1);
    pass_priority(state, ALICE).unwrap();
    cast(state, BOB, bolt, vec![player(ALICE)]).unwrap();
    bolt
}

#[test]
fn chalice_of_the_void_enters_with_x_counters_and_counters_spells_of_that_mana_value() {
    let mut state = game();
    let chalice = cast_chalice(&mut state, 1);
    let charge = CounterType::Named(CHARGE.into());
    assert_eq!(state.objects[&chalice].counter_count(&charge), 1);

    let bolt = bob_bolts_alice(&mut state);
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);

    assert!(state.stack.is_empty());
    assert_eq!(graveyard(&state, BOB), [bolt]);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn chalice_of_the_void_with_no_counters_lets_a_one_mana_spell_resolve() {
    let mut state = game();
    let chalice = cast_chalice(&mut state, 0);
    assert!(state.battlefield.contains(&chalice));

    bob_bolts_alice(&mut state);
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 3);
}

fn cast_cost(state: &GameState, object_id: ObjectId) -> Vec<String> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                mana_cost,
                ..
            } if id == object_id => Some(mana_cost.symbol_strings()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn trinisphere_makes_a_one_mana_spell_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_eq!(cast_cost(&state, bolt), ["{R}", "{2}"]);
    assert_illegal(
        cast(&mut state, ALICE, bolt, vec![player(BOB)]),
        NOT_ENOUGH_MANA,
    );

    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}

#[test]
fn trinisphere_does_nothing_while_it_is_tapped() {
    let mut state = game();
    let trinisphere = permanent(&mut state, BOB, "Trinisphere");
    state.objects.get_mut(&trinisphere).unwrap().tapped = true;
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_eq!(cast_cost(&state, bolt), ["{R}"]);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
}

#[test]
fn dismember_is_paid_with_life_and_gives_minus_five_minus_five() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let dismember = in_hand(&mut state, ALICE, "Dismember");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    cast(&mut state, ALICE, dismember, vec![object(giant)]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 4);
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [giant]);
}

#[test]
fn dismember_is_paid_with_black_mana_when_the_pool_has_it() {
    let mut state = game();
    let wurm = permanent(&mut state, BOB, "Craw Wurm");
    let dismember = in_hand(&mut state, ALICE, "Dismember");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, dismember, vec![object(wurm)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
    assert_eq!(graveyard(&state, BOB), [wurm]);
}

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

fn cast_rest_in_peace(state: &mut GameState) -> ObjectId {
    let rest = in_hand(state, ALICE, "Rest in Peace");
    add_mana(state, ALICE, ManaType::White, 2);
    cast(state, ALICE, rest, vec![]).unwrap();
    resolve(state);
    rest
}

#[test]
fn rest_in_peace_exiles_all_graveyards_when_it_enters() {
    let mut state = game();
    let hers = in_graveyard(&mut state, ALICE, "Plains");
    let his = in_graveyard(&mut state, BOB, "Forest");

    cast_rest_in_peace(&mut state);
    resolve(&mut state);

    assert!(state.exile.contains(&hers) && state.exile.contains(&his));
}

#[test]
fn rest_in_peace_exiles_a_card_that_would_go_to_a_graveyard() {
    let mut state = game();
    cast_rest_in_peace(&mut state);
    resolve(&mut state);
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(lions)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&lions));
    assert!(state.exile.contains(&bolt));
    assert!(graveyard(&state, ALICE).is_empty() && graveyard(&state, BOB).is_empty());
}

#[test]
fn celestial_purge_exiles_a_red_permanent_and_cannot_target_a_white_one() {
    let mut state = game();
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let purge = in_hand(&mut state, ALICE, "Celestial Purge");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    assert_illegal(
        cast(&mut state, ALICE, purge, vec![object(lions)]),
        ILLEGAL_TARGET,
    );
    cast(&mut state, ALICE, purge, vec![object(moon)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&moon));
}

fn cast_prismatic_ending(state: &mut GameState, for_x: &[ManaType], target: ObjectId) {
    let ending = in_hand(state, ALICE, "Prismatic Ending");
    add_mana(state, ALICE, ManaType::White, 1);
    for mana_type in for_x {
        add_mana(state, ALICE, *mana_type, 1);
    }
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: ending,
            payment: (!for_x.is_empty())
                .then(|| vec![paid_with(for_x), paid_with(&[ManaType::White])]),
            targets: Some(vec![object(target)]),
            x: Some(for_x.len() as u32),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
}

#[test]
fn prismatic_ending_exiles_a_permanent_with_mana_value_up_to_the_colors_spent() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");

    cast_prismatic_ending(&mut state, &[ManaType::Red], bears);

    assert!(state.exile.contains(&bears));
}

#[test]
fn prismatic_ending_with_one_color_leaves_a_two_mana_permanent() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");

    cast_prismatic_ending(&mut state, &[], bears);

    assert!(state.battlefield.contains(&bears));
}

fn cast_orims_chant(state: &mut GameState, kicked: bool) {
    let chant = in_hand(state, ALICE, "Orim's Chant");
    add_mana(state, ALICE, ManaType::White, 2);
    cast(state, ALICE, chant, vec![player(BOB)]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 0, max: 1, .. }
    ));
    let kicker = if kicked { vec![0] } else { vec![] };
    answer(state, ALICE, DecisionAnswer::Modes(kicker));
    resolve(state);
}

fn alice_attacks_with(state: &mut GameState, attacker: ObjectId) -> Result<(), ActionError> {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attackers = vec![AttackerInfo {
        object_id: attacker,
        target: AttackTarget::Player(BOB.into()),
    }];
    declare_attackers(state, ALICE, attackers)
}

#[test]
fn orims_chant_stops_the_target_player_from_casting_spells_this_turn() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    cast_orims_chant(&mut state, false);
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::White),
        1
    );

    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    pass_priority(&mut state, ALICE).unwrap();
    assert_illegal(
        cast(&mut state, BOB, bolt, vec![player(ALICE)]),
        CANT_CAST_SPELLS,
    );

    pass_priority(&mut state, BOB).unwrap();
    alice_attacks_with(&mut state, lions).unwrap();
}

#[test]
fn a_kicked_orims_chant_also_stops_creatures_from_attacking() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    cast_orims_chant(&mut state, true);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());

    assert_illegal(alice_attacks_with(&mut state, lions), CREATURES_CANT_ATTACK);
}

#[test]
fn high_noon_lets_each_player_cast_one_spell_each_turn() {
    let mut state = game();
    permanent(&mut state, BOB, "High Noon");
    let first = in_hand(&mut state, ALICE, "Lightning Bolt");
    let second = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, first, vec![player(BOB)]).unwrap();

    assert_illegal(
        cast(&mut state, ALICE, second, vec![player(BOB)]),
        SPELL_LIMIT_REACHED,
    );
}

#[test]
fn torpor_orb_stops_a_creature_that_enters_from_causing_triggers() {
    for with_orb in [false, true] {
        let mut state = game();
        permanent(&mut state, ALICE, "Soul Warden");
        if with_orb {
            permanent(&mut state, BOB, "Torpor Orb");
        }
        let lions = in_hand(&mut state, ALICE, "Savannah Lions");
        add_mana(&mut state, ALICE, ManaType::White, 1);

        cast(&mut state, ALICE, lions, vec![]).unwrap();
        resolve(&mut state);

        assert!(state.battlefield.contains(&lions));
        assert_eq!(state.stack.is_empty(), with_orb, "with_orb: {with_orb}");
    }
}

#[test]
fn a_game_saved_while_its_caster_chooses_a_mode_resumes_the_cast() {
    let mut state = game();
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    cast(&mut state, ALICE, charm, vec![]).unwrap();

    let saved = serde_json::to_string(&state).unwrap();
    let mut state: GameState = serde_json::from_str(&saved).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![1]));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(moon)]),
    );
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [moon]);
}
