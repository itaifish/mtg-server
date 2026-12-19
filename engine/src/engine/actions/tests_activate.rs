use super::activate::activate_ability;
use super::activate::LOYALTY_ALREADY_ACTIVATED;
use super::combat::declare_attackers;
use super::legality::is_defending;
use super::tests_support::{
    assert_illegal, cast_and_resolve, creature, main_phase_game, on_battlefield, pass_all,
    registered, ALICE, BOB,
};
use super::{activate_mana_ability, resolve_choice};
use crate::cards::tokens;
use crate::engine::legal_actions::{attack_targets, for_player, LegalAction};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::effect::{Effect, Filter, PlayerSpec, TargetKind, TargetSpec, TokenSource, Value};
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::tests_helper::{stack_library, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, CombatState, DecisionAnswer, DecisionKind};
use crate::game::zone::ZoneType;

const ARID_MESA: &str = "Arid Mesa";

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
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected a mode choice, got {other:?}"),
    };
    assert_eq!(options.len(), 3);

    // The top card is first in the list. Take the Mountain.
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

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
        DecisionKind::ChooseMode { options, .. } => options.len() - 1,
        other => panic!("expected a mode choice, got {other:?}"),
    };
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![last as u32])).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.player_zones[ALICE].library.len(), 3);
    assert!(!state.battlefield.contains(&library[0]));
}

#[test]
fn a_sacrifice_cost_asks_for_a_matching_permanent_and_puts_it_in_the_graveyard() {
    let mut state = main_phase_game();
    let fodder = on_battlefield(&mut state, ALICE, creature(1, 1));
    let source = on_battlefield(
        &mut state,
        ALICE,
        CardDefinition {
            name: "Test Altar".into(),
            card_types: vec![CardType::Artifact],
            abilities: Abilities {
                activated: std::collections::HashMap::from([(
                    ZoneType::Battlefield,
                    vec![ActivatedAbility::on_stack(
                        vec![AbilityCost::Sacrifice {
                            count: 1,
                            filters: vec![Filter::HasType("Creature".into())],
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
    assert!(matches!(decision.kind, DecisionKind::ChooseMode { .. }));
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();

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
            abilities: Abilities {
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
        .loyalty_activated_at
        .contains_key(&planeswalker));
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
            abilities: Abilities {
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

    let actions = for_player(&state, ALICE);
    let mana_actions: Vec<_> = actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                LegalAction::ActivateManaAbility { object_id, .. }
                    if *object_id == token
            )
        })
        .collect();
    assert_eq!(mana_actions.len(), 5);

    activate_mana_ability(&mut state, ALICE, token, 0).unwrap();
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
    cast_and_resolve(&mut state, effect, vec![]).unwrap();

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
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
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
    let attacker = on_battlefield(&mut state, ALICE, creature(2, 2));

    let targets = attack_targets(&state, ALICE);
    assert!(targets.contains(&AttackTarget::Planeswalker(walker)));

    declare_attackers(
        &mut state,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Planeswalker(walker),
        }],
    )
    .unwrap();

    assert!(is_defending(&state, state.combat.as_ref().unwrap(), BOB));
}

#[test]
fn an_attacking_token_enters_tapped_and_attacking_the_chosen_player() {
    let mut state = main_phase_game();
    state.combat = Some(CombatState {
        attackers: vec![],
        blockers: vec![],
        blockers_declared: false,
        ..Default::default()
    });
    let effect = Effect::CreateTokenAttacking {
        token: TokenSource::Defined(Box::new(tokens::warrior())),
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    };
    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    let decision = state.pending_decision.as_ref().expect("the attack target");
    let index = match &decision.kind {
        DecisionKind::ChooseMode { options, .. } => options
            .iter()
            .position(|option| option == "Attack bob")
            .unwrap() as u32,
        other => panic!("expected a mode choice, got {other:?}"),
    };
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![index])).unwrap();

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
            abilities: Abilities {
                activated: std::collections::HashMap::from([(
                    ZoneType::Battlefield,
                    vec![ActivatedAbility::on_stack(
                        vec![],
                        Effect::DealDamage {
                            amount: Value::Constant(1),
                            target: TargetSpec::Chosen {
                                index: 0,
                                valid_kinds: vec![TargetKind::Creature],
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
