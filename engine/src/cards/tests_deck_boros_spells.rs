use super::tests_deck_boros::payment;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, in_graveyard, in_hand, in_library, life, object,
    permanent, player, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, ActionError,
};
use crate::game::casting::CastRequest;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};

#[test]
fn goblin_bombardment_sacrifices_a_creature_to_deal_one_damage() {
    let mut state = game();
    let bombardment = permanent(&mut state, ALICE, "Goblin Bombardment");
    let lions = permanent(&mut state, ALICE, "Savannah Lions");

    activate_ability(&mut state, ALICE, bombardment, 0, vec![player(BOB)], &[]).unwrap();
    assert!(matches!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseMode { .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 19);
    assert!(graveyard(&state, ALICE).contains(&lions));
    assert!(state.battlefield.contains(&bombardment));
}

#[test]
fn sanctifier_exiles_black_and_red_cards_from_every_graveyard() {
    let mut state = game();
    let sanctifier = in_hand(&mut state, ALICE, "Sanctifier en-Vec");
    let black_card = in_graveyard(&mut state, BOB, "Walking Corpse");
    let red_card = in_graveyard(&mut state, BOB, "Lightning Bolt");
    let white_card = in_graveyard(&mut state, BOB, "Plains");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, sanctifier, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.exile.contains(&black_card));
    assert!(state.exile.contains(&red_card));
    assert!(graveyard(&state, BOB).contains(&white_card));
}

#[test]
fn sanctifier_exiles_a_red_spell_instead_of_letting_it_reach_a_graveyard() {
    let mut state = game();
    permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&bolt));
    assert!(!graveyard(&state, ALICE).contains(&bolt));
}

#[test]
fn sanctifier_cannot_be_targeted_by_a_red_spell() {
    let mut state = game();
    let sanctifier = permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    let result = cast(&mut state, ALICE, bolt, vec![object(sanctifier)]);

    assert!(matches!(result, Err(ActionError::Illegal(message)) if message == ILLEGAL_TARGET));
}

#[test]
fn wrath_of_the_skies_destroys_permanents_at_the_paid_energy_mana_value() {
    let mut state = game();
    let chalice = permanent(&mut state, BOB, "Chalice of the Void");
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let bombardment = permanent(&mut state, BOB, "Goblin Bombardment");
    let survivor = permanent(&mut state, BOB, "Seasoned Pyromancer");
    let wrath = in_hand(&mut state, ALICE, "Wrath of the Skies");
    add_mana(&mut state, ALICE, ManaType::White, 4);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wrath,
            x: Some(2),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseNumber { min: 0, max: 2 }
    );
    answer(&mut state, ALICE, DecisionAnswer::Number(2));

    let bob_graveyard = graveyard(&state, BOB);
    assert!(bob_graveyard.contains(&chalice));
    assert!(bob_graveyard.contains(&lions));
    assert!(bob_graveyard.contains(&bombardment));
    assert!(state.battlefield.contains(&survivor));
}

#[test]
fn wear_and_tear_can_be_fused_to_destroy_an_artifact_and_an_enchantment() {
    let mut state = game();
    let artifact = permanent(&mut state, BOB, "Chalice of the Void");
    let enchantment = permanent(&mut state, BOB, "Blood Moon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![2]),
            targets: Some(vec![object(artifact), object(enchantment)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    let bob_graveyard = graveyard(&state, BOB);
    assert!(bob_graveyard.contains(&artifact));
    assert!(bob_graveyard.contains(&enchantment));
}

#[test]
fn tear_can_be_cast_on_its_own() {
    let mut state = game();
    let enchantment = permanent(&mut state, BOB, "Blood Moon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![1]),
            targets: Some(vec![object(enchantment)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&enchantment));
}

#[test]
fn high_noon_sacrifices_itself_to_deal_five_damage() {
    let mut state = game();
    let high_noon = permanent(&mut state, ALICE, "High Noon");
    add_mana(&mut state, ALICE, ManaType::Red, 5);

    activate_ability(
        &mut state,
        ALICE,
        high_noon,
        0,
        vec![player(BOB)],
        &payment(&[
            &[ManaType::Red, ManaType::Red, ManaType::Red, ManaType::Red],
            &[ManaType::Red],
        ]),
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 15);
    assert!(graveyard(&state, ALICE).contains(&high_noon));
}

#[test]
fn ocelot_pride_copies_tokens_that_entered_this_turn_with_the_citys_blessing() {
    use super::tests_support::go_to_end_step;

    let mut state = game();
    permanent(&mut state, ALICE, "Ocelot Pride");
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    state.get_player_mut(ALICE).unwrap().city_blessing = true;

    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    assert_eq!(tokens_named(&state, "Cat Warrior").len(), 1);
    state.gain_life(ALICE, 1);
    go_to_end_step(&mut state);
    resolve(&mut state);

    assert_eq!(tokens_named(&state, "Cat").len(), 2);
    assert_eq!(tokens_named(&state, "Cat Warrior").len(), 2);
}

#[test]
fn plains_and_mountain_tap_for_their_mana() {
    let mut state = game();
    let plains = permanent(&mut state, ALICE, "Plains");
    let mountain = permanent(&mut state, ALICE, "Mountain");

    activate_mana_ability(&mut state, ALICE, plains, 0).unwrap();
    activate_mana_ability(&mut state, ALICE, mountain, 0).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.white.unrestricted, 1);
    assert_eq!(pool.red.unrestricted, 1);
}

#[test]
fn fetch_lands_find_a_land_with_the_right_basic_type() {
    for land in ["Arid Mesa", "Marsh Flats", "Flooded Strand"] {
        let mut state = game();
        let fetch = permanent(&mut state, ALICE, land);
        let library = in_library(&mut state, ALICE, &["Forest", "Plains"]);
        let plains = library[1];

        activate_ability(&mut state, ALICE, fetch, 0, vec![], &[]).unwrap();
        resolve(&mut state);
        answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));

        assert!(state.battlefield.contains(&plains), "{land}");
        assert!(!state.player_zones[ALICE].library.contains(&plains));
    }
}

#[test]
fn lightning_bolt_deals_three_damage_to_a_player() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 17);
}

#[test]
fn sanctifier_protection_includes_both_colors() {
    let mut state = game();
    let sanctifier = permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let keywords = &state.objects[&sanctifier].definition.keywords;

    assert!(keywords.contains_key(&Keyword::Protection("black".into())));
    assert!(keywords.contains_key(&Keyword::Protection("red".into())));
}
