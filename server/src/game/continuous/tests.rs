use std::collections::BTreeMap;

use super::{AffectedFilter, AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::ability::{Abilities, AbilityEffect, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId, Supertype};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, Value};
use crate::game::keyword::Keyword;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

fn permanent(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state.move_object(id, ZoneType::Battlefield);
    id
}

fn creature(name: &str, power: i32, toughness: i32) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        power: Some(power),
        toughness: Some(toughness),
        ..Default::default()
    }
}

#[test]
fn no_effects_returns_printed_characteristics() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature("Bear", 2, 2));

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.power, Some(2));
    assert_eq!(effective.toughness, Some(2));
    assert!(effective.is_creature());
}

#[test]
fn modify_pt_is_applied_in_layer_7c() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature("Bear", 2, 2));
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::ModifyPT {
            power: 2,
            toughness: -1,
        },
    ));

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.power, Some(4));
    assert_eq!(effective.toughness, Some(1));
}

#[test]
fn anthem_filter_applies_to_the_sources_controller_only() {
    let mut state = two_player_game();
    let source = permanent(
        &mut state,
        "alice",
        CardDefinition {
            name: "Anthem".into(),
            card_types: vec![CardType::Enchantment],
            ..Default::default()
        },
    );
    let mine = permanent(&mut state, "alice", creature("Mine", 2, 2));
    let theirs = permanent(&mut state, "bob", creature("Theirs", 2, 2));
    state.continuous_effects.add(ContinuousEffect::new(
        source,
        Layer::PowerToughnessC,
        Duration::WhileSourceOnBattlefield,
        AffectedSelector::Filter(AffectedFilter {
            controller: ControllerFilter::You,
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![],
            exclude_source: false,
        }),
        Modification::ModifyPT {
            power: 1,
            toughness: 1,
        },
    ));

    assert_eq!(state.effective_card(mine).unwrap().power, Some(3));
    assert_eq!(state.effective_card(theirs).unwrap().power, Some(2));
}

#[test]
fn remove_abilities_clears_printed_keywords_and_type_change_adds_mountain_mana() {
    let mut state = two_player_game();
    let printed_ability = ActivatedAbility {
        costs: vec![],
        effect: AbilityEffect::Effect(Box::new(Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        })),
        is_mana_ability: false,
        activate_only_as_sorcery: false,
        target_optional: false,
        condition: None,
        special_action: false,
    };
    let mut definition = CardDefinition {
        name: "Nonbasic".into(),
        card_types: vec![CardType::Land],
        subtypes: vec!["Desert".into()],
        supertypes: vec![Supertype::Snow],
        keywords: BTreeMap::from([(Keyword::Haste, 1)]),
        ..Default::default()
    };
    definition.abilities = Abilities {
        activated: std::collections::HashMap::from([(
            ZoneType::Battlefield,
            vec![printed_ability],
        )]),
        ..Default::default()
    };
    let id = permanent(&mut state, "alice", definition);
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::Type,
        Duration::WhileSourceOnBattlefield,
        AffectedSelector::Object(id),
        Modification::SetTypes {
            card_types: Some(vec![CardType::Land]),
            subtypes: Some(vec!["Mountain".into()]),
            supertypes: None,
        },
    ));
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::Ability,
        Duration::WhileSourceOnBattlefield,
        AffectedSelector::Object(id),
        Modification::RemoveAbilities,
    ));

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.card_types, vec![CardType::Land]);
    assert_eq!(effective.subtypes, vec!["Mountain".to_string()]);
    assert!(effective.supertypes.contains(&Supertype::Snow));
    assert!(!effective.has_keyword(&Keyword::Haste));
    assert!(effective.abilities.activated.is_empty());
    let activated = effective.activated_abilities(ZoneType::Battlefield);
    assert_eq!(activated.len(), 1);
    assert!(activated[0].is_mana_ability);
}

#[test]
fn until_end_of_turn_effects_are_removed_by_cleanup() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature("Bear", 2, 2));
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::ModifyPT {
            power: 2,
            toughness: 2,
        },
    ));
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::PowerToughnessC,
        Duration::WhileSourceOnBattlefield,
        AffectedSelector::Object(id),
        Modification::ModifyPT {
            power: 1,
            toughness: 1,
        },
    ));

    let battlefield = state.battlefield.clone();
    state.continuous_effects.cleanup_end_of_turn(&battlefield);

    assert_eq!(state.continuous_effects.len(), 1);
    assert_eq!(state.effective_card(id).unwrap().power, Some(3));
}

#[test]
fn static_effect_is_ignored_when_its_source_leaves() {
    let mut state = two_player_game();
    let source = permanent(&mut state, "alice", creature("Lord", 1, 1));
    let target = permanent(&mut state, "alice", creature("Bear", 2, 2));
    state.continuous_effects.add(ContinuousEffect::new(
        source,
        Layer::PowerToughnessC,
        Duration::WhileSourceOnBattlefield,
        AffectedSelector::Object(target),
        Modification::ModifyPT {
            power: 2,
            toughness: 2,
        },
    ));
    assert_eq!(state.effective_card(target).unwrap().power, Some(4));

    state.move_object(source, ZoneType::Graveyard);

    assert_eq!(state.effective_card(target).unwrap().power, Some(2));
}
