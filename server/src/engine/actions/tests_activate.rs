use super::activate::activate_ability;
use super::activate::LOYALTY_ALREADY_ACTIVATED;
use super::tests_support::{assert_illegal, main_phase_game, on_battlefield, pass_all, ALICE, BOB};
use crate::cards::{card_by_name, tokens};
use crate::game::ability::{AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::effect::{Effect, PlayerSpec, TargetSpec, TokenSource, Value};
use crate::game::mana::ManaType;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::tests_helper::{stack_library, two_player_game};
use crate::game::state::{AttackTarget, DecisionAnswer};
use crate::game::zone::ZoneType;

const ARID_MESA: &str = "Arid Mesa";

fn registered(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("{name} is not registered"))
        .clone()
}

#[test]
fn a_fetch_land_searches_the_library_and_puts_the_land_onto_the_battlefield() {
    let mut state = main_phase_game();
    let mesa = on_battlefield(&mut state, ALICE, registered(ARID_MESA));
    let library = stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);

    activate_ability(&mut state, ALICE, mesa, 0, vec![], &[]).unwrap();

    assert_eq!(state.get_player(ALICE).unwrap().life_total, 19);
    assert!(state.player_zones[ALICE].graveyard.contains(&mesa));
    assert!(matches!(
        state.stack.entries().last().unwrap().kind,
        StackEntryKind::Ability { .. }
    ));

    pass_all(&mut state).unwrap();
    let decision = state
        .pending_decision
        .as_ref()
        .expect("the search decision");
    assert_eq!(decision.player_id, ALICE);
    let options = match &decision.kind {
        crate::game::state::DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected a mode choice, got {other:?}"),
    };
    assert_eq!(options.len(), 3);

    // The top card is first in the list. Take the Mountain.
    super::resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.battlefield.contains(&library[0]));
    assert!(!state.player_zones[ALICE].library.contains(&library[0]));
}

#[test]
fn a_search_can_fail_to_find_and_still_shuffles() {
    let mut state = main_phase_game();
    let mesa = on_battlefield(&mut state, ALICE, registered(ARID_MESA));
    let library = stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);

    activate_ability(&mut state, ALICE, mesa, 0, vec![], &[]).unwrap();
    pass_all(&mut state).unwrap();
    // The last mode is the explicit "find nothing" choice.
    let last = match &state.pending_decision.as_ref().unwrap().kind {
        crate::game::state::DecisionKind::ChooseMode { options, .. } => options.len() - 1,
        other => panic!("expected a mode choice, got {other:?}"),
    };
    super::resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![last as u32])).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.player_zones[ALICE].library.len(), 3);
    assert!(!state.battlefield.contains(&library[0]));
}

#[test]
fn a_sacrifice_cost_asks_for_a_matching_permanent_and_puts_it_in_the_graveyard() {
    let mut state = main_phase_game();
    let fodder = on_battlefield(&mut state, ALICE, super::tests_support::creature(1, 1));
    let source = on_battlefield(
        &mut state,
        ALICE,
        CardDefinition {
            name: "Test Altar".into(),
            card_types: vec![CardType::Artifact],
            abilities: crate::game::ability::Abilities {
                activated: std::collections::HashMap::from([(
                    ZoneType::Battlefield,
                    vec![ActivatedAbility::on_stack(
                        vec![AbilityCost::Sacrifice {
                            count: 1,
                            filters: vec![crate::game::effect::Filter::HasType("Creature".into())],
                        }],
                        Effect::GainLife {
                            amount: Value::Constant(1),
                            player: PlayerSpec::Controller,
                        },
                    )],
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
    );

    activate_ability(&mut state, ALICE, source, 0, vec![], &[]).unwrap();

    let decision = state.pending_decision.as_ref().expect("the cost decision");
    assert!(matches!(
        decision.kind,
        crate::game::state::DecisionKind::ChooseMode { .. }
    ));
    super::resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.player_zones[ALICE].graveyard.contains(&fodder));
    assert_eq!(state.stack.len(), 1);
}

#[test]
fn a_loyalty_ability_is_sorcery_speed_and_once_per_turn() {
    let mut state = main_phase_game();
    let planeswalker = on_battlefield(
        &mut state,
        ALICE,
        CardDefinition {
            name: "Test Walker".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(3),
            abilities: crate::game::ability::Abilities {
                activated: std::collections::HashMap::from([(
                    ZoneType::Battlefield,
                    vec![
                        ActivatedAbility::loyalty(
                            1,
                            Effect::GainLife {
                                amount: Value::Constant(1),
                                player: PlayerSpec::Controller,
                            },
                        ),
                        ActivatedAbility::loyalty(
                            -2,
                            Effect::GainLife {
                                amount: Value::Constant(1),
                                player: PlayerSpec::Controller,
                            },
                        ),
                    ],
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
    );

    activate_ability(&mut state, ALICE, planeswalker, 0, vec![], &[]).unwrap();
    assert_eq!(state.objects[&planeswalker].total_loyalty(), 4);
    assert!(state
        .turn_trackers
        .loyalty_activated
        .contains(&planeswalker));
    pass_all(&mut state).unwrap();

    assert_illegal(
        activate_ability(&mut state, ALICE, planeswalker, 1, vec![], &[]),
        LOYALTY_ALREADY_ACTIVATED,
    );
}

#[test]
fn a_loyalty_ability_cannot_be_activated_on_the_opponents_turn() {
    let mut state = main_phase_game();
    let planeswalker = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            name: "Test Walker".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(3),
            abilities: crate::game::ability::Abilities {
                activated: std::collections::HashMap::from([(
                    ZoneType::Battlefield,
                    vec![ActivatedAbility::loyalty(
                        1,
                        Effect::GainLife {
                            amount: Value::Constant(1),
                            player: PlayerSpec::Controller,
                        },
                    )],
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
    );

    assert!(activate_ability(&mut state, BOB, planeswalker, 0, vec![], &[]).is_err());
}

#[test]
fn a_treasure_token_sacrifices_itself_for_one_mana_of_any_color() {
    let mut state = main_phase_game();
    let token = on_battlefield(&mut state, ALICE, tokens::treasure().into());

    let actions = crate::engine::legal_actions::for_player(&state, ALICE);
    let mana_actions: Vec<_> = actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                crate::engine::legal_actions::LegalAction::ActivateManaAbility { object_id, .. }
                    if *object_id == token
            )
        })
        .collect();
    assert_eq!(mana_actions.len(), 5);

    super::activate_mana_ability(&mut state, ALICE, token, 0).unwrap();
    assert!(!state.battlefield.contains(&token));
    assert!(!state.objects.contains_key(&token));
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::White),
        1
    );
}

#[test]
fn amass_creates_an_army_and_adds_counters_and_the_subtype() {
    let mut state = main_phase_game();
    let effect = Effect::Amass {
        subtype: "Zombie".into(),
        count: Value::Constant(2),
        player: PlayerSpec::Controller,
    };
    super::tests_support::cast_and_resolve(&mut state, effect, vec![]).unwrap();

    let army = state
        .battlefield
        .iter()
        .copied()
        .find(|id| state.objects[id].definition.name == "Zombie Army")
        .expect("the Army token");
    let card = &state.objects[&army];
    assert!(card.is_token());
    assert_eq!(card.counter_count(&CounterType::plus_one_plus_one()), 2);
    assert_eq!(card.effective_power(), Some(2));
    assert!(card
        .definition
        .subtypes
        .iter()
        .any(|subtype| subtype == "Zombie"));
}

#[test]
fn a_planeswalker_is_a_legal_attack_target_for_an_opponent() {
    let mut state = two_player_game();
    state.phase = crate::game::phases_and_steps::Phase::Combat(
        crate::game::phases_and_steps::CombatStep::DeclareAttackers,
    );
    let walker = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            name: "Test Walker".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(3),
            ..Default::default()
        },
    );
    let attacker = on_battlefield(&mut state, ALICE, super::tests_support::creature(2, 2));

    let targets = crate::engine::legal_actions::attack_targets(&state, ALICE);
    assert!(targets.contains(&AttackTarget::Planeswalker(walker)));

    super::combat::declare_attackers(
        &mut state,
        ALICE,
        vec![crate::game::state::AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Planeswalker(walker),
        }],
    )
    .unwrap();

    assert!(super::legality::is_defending(
        &state,
        state.combat.as_ref().unwrap(),
        BOB
    ));
}

#[test]
fn an_attacking_token_enters_tapped_and_attacking_the_chosen_player() {
    let mut state = main_phase_game();
    state.combat = Some(crate::game::state::CombatState {
        attackers: vec![],
        blockers: vec![],
        blockers_declared: false,
        dealt_first_strike: Default::default(),
    });
    let effect = Effect::CreateTokenAttacking {
        token: TokenSource::Defined(tokens::warrior()),
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    };
    super::tests_support::cast_and_resolve(&mut state, effect, vec![]).unwrap();

    let decision = state.pending_decision.as_ref().expect("the attack target");
    let index = match &decision.kind {
        crate::game::state::DecisionKind::ChooseMode { options, .. } => options
            .iter()
            .position(|option| option == "Attack bob")
            .unwrap()
            as u32,
        other => panic!("expected a mode choice, got {other:?}"),
    };
    super::resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![index])).unwrap();

    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.attackers.len(), 1);
    let token = combat.attackers[0].object_id;
    assert!(state.objects[&token].tapped);
    assert_eq!(state.objects[&token].definition.name, "Warrior");
}

#[test]
fn a_target_that_does_not_match_the_ability_is_rejected() {
    let mut state = main_phase_game();
    let source = on_battlefield(
        &mut state,
        ALICE,
        CardDefinition {
            name: "Test Pinger".into(),
            card_types: vec![CardType::Creature],
            power: Some(1),
            toughness: Some(1),
            abilities: crate::game::ability::Abilities {
                activated: std::collections::HashMap::from([(
                    ZoneType::Battlefield,
                    vec![ActivatedAbility::on_stack(
                        vec![],
                        Effect::DealDamage {
                            amount: Value::Constant(1),
                            target: TargetSpec::Chosen {
                                index: 0,
                                valid_kinds: vec![crate::game::effect::TargetKind::Creature],
                            },
                        },
                    )],
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
    );

    assert!(activate_ability(
        &mut state,
        ALICE,
        source,
        0,
        vec![SpellTarget::Player(BOB.into())],
        &[]
    )
    .is_err());
}

#[test]
fn red_and_white_are_two_of_the_treasure_colors() {
    let mut state = main_phase_game();
    let token = on_battlefield(&mut state, ALICE, tokens::treasure().into());
    super::activate_mana_ability(&mut state, ALICE, token, 0).unwrap();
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

    super::activate_mana_ability(&mut state, ALICE, mine, 0).unwrap();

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

    super::activate_mana_ability(&mut state, ALICE, temple, 1).unwrap();

    let slot = &state.get_player(ALICE).unwrap().mana_pool.colorless;
    assert_eq!(slot.unrestricted, 0);
    assert_eq!(slot.restricted.len(), 1);
    assert_eq!(slot.restricted[0].amount, 2);
    assert!(matches!(
        slot.restricted[0].restriction,
        crate::game::mana::ManaRestriction::EldraziSpellOrAbility
    ));
}

#[test]
fn ugins_labyrinth_imprints_a_card_and_returns_it() {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, ALICE, registered("Ugin's Labyrinth"));
    let big_card = crate::game::state::tests_helper::add_object(
        &mut state,
        ALICE,
        CardDefinition {
            name: "Colorless Seven".into(),
            mana_cost: Some(crate::game::mana::ManaCost {
                symbols: vec![crate::game::mana::ManaSymbol::Generic(7)],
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
    super::tests_support::push_ability(
        &mut state,
        ALICE,
        land,
        Effect::Imprint {
            filter: crate::game::effect::LibraryFilter {
                colorless: true,
                mana_value_at_least: Some(7),
                ..Default::default()
            },
        },
        vec![],
    );

    pass_all(&mut state).unwrap();
    super::resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();
    super::resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

    assert!(state.exile.contains(&big_card));
    assert!(state.objects[&land].counters.iter().any(|entry| matches!(
        &entry.counter_type,
        CounterType::Named(name) if name.starts_with("Imprint:")
    )));

    super::activate_mana_ability(&mut state, ALICE, land, 0).unwrap();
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
    let parlor = crate::game::state::tests_helper::add_to_hand(&mut state, "Elegant Parlor", ALICE);
    stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);

    super::land::play_land(&mut state, ALICE, parlor).unwrap();
    assert!(state.objects[&parlor].tapped);

    pass_all(&mut state).unwrap();
    assert!(matches!(
        state
            .pending_decision
            .as_ref()
            .map(|decision| &decision.kind),
        Some(crate::game::state::DecisionKind::YesNo)
    ));
}

#[test]
fn arena_of_glory_exerts_for_two_red_mana() {
    let mut state = main_phase_game();
    let arena = on_battlefield(&mut state, ALICE, registered("Arena of Glory"));
    on_battlefield(&mut state, ALICE, registered("Mountain"));
    state.add_mana(ALICE, ManaType::Red, 1);

    let abilities = crate::game::ability::all_activated(
        &state.objects[&arena].definition,
        ZoneType::Battlefield,
    );
    assert_eq!(abilities.len(), 2);

    super::activate_mana_ability(&mut state, ALICE, arena, 1).unwrap();
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        2
    );
    assert!(state.turn_trackers.exerted.contains(&arena));
}
