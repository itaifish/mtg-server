use super::activate::activate_ability;
use super::land::play_land;
use super::tests_support::{
    main_phase_game, on_battlefield, pass_all, push_ability, registered, ALICE,
};
use super::{activate_mana_ability, resolve_choice};
use crate::cards::tokens;
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::effect::{Effect, LibraryFilter};
use crate::game::mana::{ManaCost, ManaRestriction, ManaSymbol, ManaType};
use crate::game::state::tests_helper::{add_object, add_to_hand, stack_library};
use crate::game::state::{DecisionAnswer, DecisionKind};
use crate::game::zone::ZoneType;

#[test]
fn red_and_white_are_two_of_the_treasure_colors() {
    let mut state = main_phase_game();
    let token = on_battlefield(&mut state, ALICE, tokens::treasure().into());
    activate_mana_ability(&mut state, ALICE, token, 0).unwrap();
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::White), 1);
    assert_eq!(pool.available(ManaType::Red), 0);
}

#[test]
fn urza_lands_add_bonus_mana_with_the_whole_set() {
    let mut state = main_phase_game();
    let mine = on_battlefield(&mut state, ALICE, registered("Urza's Mine"));
    on_battlefield(&mut state, ALICE, registered("Urza's Power Plant"));
    on_battlefield(&mut state, ALICE, registered("Urza's Tower"));

    activate_mana_ability(&mut state, ALICE, mine, 0).unwrap();

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Colorless),
        2
    );
}

#[test]
fn eldrazi_temple_makes_restricted_colorless_mana() {
    let mut state = main_phase_game();
    let temple = on_battlefield(&mut state, ALICE, registered("Eldrazi Temple"));

    activate_mana_ability(&mut state, ALICE, temple, 1).unwrap();

    let slot = &state.get_player(ALICE).unwrap().mana_pool.colorless;
    assert_eq!(slot.unrestricted, 0);
    assert_eq!(slot.restricted.len(), 1);
    assert_eq!(slot.restricted[0].amount, 2);
    assert!(matches!(
        slot.restricted[0].restriction,
        ManaRestriction::EldraziSpellOrAbility
    ));
}

#[test]
fn ugins_labyrinth_imprints_a_card_and_returns_it() {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, ALICE, registered("Ugin's Labyrinth"));
    let big_card = add_object(
        &mut state,
        ALICE,
        CardDefinition {
            name: "Colorless Seven".into(),
            mana_cost: Some(ManaCost {
                symbols: vec![ManaSymbol::Generic(7)],
            }),
            card_types: vec![CardType::Artifact],
            ..Default::default()
        },
    );
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .hand
        .insert(big_card);
    push_ability(
        &mut state,
        ALICE,
        land,
        Effect::Imprint {
            filter: LibraryFilter {
                colorless: true,
                mana_value_at_least: Some(7),
                ..Default::default()
            },
        },
        vec![],
    );

    pass_all(&mut state).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

    assert!(state.exile.contains(&big_card));
    assert!(state.objects[&land].counters.iter().any(|entry| matches!(
        &entry.counter_type,
        CounterType::Named(name) if name.starts_with("Imprint:")
    )));

    activate_mana_ability(&mut state, ALICE, land, 0).unwrap();
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Colorless),
        2
    );

    state.objects.get_mut(&land).unwrap().tapped = false;
    activate_ability(&mut state, ALICE, land, 1, vec![], &[]).unwrap();
    pass_all(&mut state).unwrap();

    assert!(!state.exile.contains(&big_card));
    assert!(state.player_zones[ALICE].hand.contains(&big_card));
}

#[test]
fn elegant_parlor_enters_tapped_and_triggers_surveil() {
    let mut state = main_phase_game();
    let parlor = add_to_hand(&mut state, "Elegant Parlor", ALICE);
    stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);

    play_land(&mut state, ALICE, parlor).unwrap();
    assert!(state.objects[&parlor].tapped);

    pass_all(&mut state).unwrap();
    assert!(matches!(
        state
            .pending_decision
            .as_ref()
            .map(|decision| &decision.kind),
        Some(DecisionKind::YesNo)
    ));
}

#[test]
fn arena_of_glory_exerts_for_two_red_mana() {
    let mut state = main_phase_game();
    let arena = on_battlefield(&mut state, ALICE, registered("Arena of Glory"));
    on_battlefield(&mut state, ALICE, registered("Mountain"));
    state.add_mana(ALICE, ManaType::Red, 1);

    let abilities = state
        .effective_card(arena)
        .unwrap()
        .activated_abilities(ZoneType::Battlefield);
    assert_eq!(abilities.len(), 2);

    activate_mana_ability(&mut state, ALICE, arena, 1).unwrap();
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        2
    );
    assert!(state.is_exerted(arena));
}
