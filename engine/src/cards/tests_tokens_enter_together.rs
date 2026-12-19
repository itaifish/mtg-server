use super::builders::{cost, has_type, W};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, custom_permanent, game, life, permanent, resolve,
    tokens_named, ALICE,
};
use crate::game::ability::{Abilities, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, ContinuousEffect, Duration, Layer, Modification,
};
use crate::game::effect::{
    ControllerFilter, Effect, PlayerSpec, TokenDefinition, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::mana::{Color, ManaType};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const WARDEN_TOKEN: &str = "Warden";
const WARRIOR: &str = "Warrior";
const TWIN_WARDENS: &str = "Twin Wardens";
const TOKEN_COUNT: u32 = 2;
const LIFE_PER_TRIGGER: u32 = 1;
/// Each of the two tokens sees the other enter.
const LIFE_FROM_TWO_TOKENS: i32 = 2;
const WARDEN_SIZE: i32 = 1;

/// "Whenever another creature enters, you gain 1 life."
fn another_creature_enters() -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![
            TriggerFilter::ObjectMatches(vec![has_type(CardType::Creature)]),
            TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
        ],
        effect: Effect::GainLife {
            amount: Value::Constant(LIFE_PER_TRIGGER),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: "Whenever another creature enters, you gain 1 life.".into(),
    }
}

fn warden_token() -> TokenDefinition {
    TokenDefinition {
        name: WARDEN_TOKEN.into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        colors: vec![Color::White],
        power: Some(WARDEN_SIZE),
        toughness: Some(WARDEN_SIZE),
        keywords: Default::default(),
        abilities: Abilities {
            triggered: [(ZoneType::Battlefield, vec![another_creature_enters()])].into(),
            ..Default::default()
        },
    }
}

/// A test-only sorcery: "Create two Warden tokens."
fn twin_wardens() -> CardDefinition {
    CardDefinition {
        name: TWIN_WARDENS.into(),
        mana_cost: Some(cost(&[W])),
        colors: vec![Color::White],
        card_types: vec![CardType::Sorcery],
        spell_effect: Some(Effect::CreateToken {
            token: TokenSource::Defined(Box::new(warden_token())),
            count: Value::Constant(TOKEN_COUNT),
            player: PlayerSpec::Controller,
        }),
        ..Default::default()
    }
}

/// Resolves the stack, ordering triggers as they come and declining any
/// optional choice.
fn resolve_everything(state: &mut GameState) {
    while !state.stack.is_empty() || state.pending_decision.is_some() {
        let kind = state
            .pending_decision
            .as_ref()
            .map(|decision| decision.kind.clone());
        match kind {
            Some(DecisionKind::OrderObjects { objects }) => {
                answer(state, ALICE, DecisionAnswer::Order(objects));
            }
            Some(_) => answer(state, ALICE, DecisionAnswer::YesNo(false)),
            None => resolve(state),
        }
    }
}

// CR 603.6a: tokens that one effect creates enter at the same time, so each
// sees the other enter.
#[test]
fn tokens_created_together_see_each_other_enter() {
    let mut state = game();
    let spell = custom_permanent(&mut state, ALICE, twin_wardens());
    state.battlefield.remove(&spell);
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .hand
        .insert(spell);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    let before = life(&state, ALICE);

    cast(&mut state, ALICE, spell, vec![]).unwrap();
    resolve_everything(&mut state);

    assert_eq!(tokens_named(&state, WARDEN_TOKEN).len(), 2);
    assert_eq!(life(&state, ALICE), before + LIFE_FROM_TWO_TOKENS);
}

// CR 702.181a, 603.6a: the mobilized Warriors enter at the same time.
#[test]
fn mobilized_warriors_see_each_other_enter() {
    let mut state = game();
    let voice = permanent(&mut state, ALICE, "Voice of Victory");
    let warriors = AffectedFilter {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Creature],
        subtypes: vec![WARRIOR.into()],
        supertypes: vec![],
        excluded_supertypes: vec![],
        exclude_source: false,
    };
    let grant = ContinuousEffect::new(
        voice,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Filter(warriors),
        Modification::AddTriggeredAbility(Box::new(another_creature_enters())),
    );
    state.continuous_effects.add(grant);
    let before = life(&state, ALICE);

    attack_bob(&mut state, &[voice]);
    resolve_everything(&mut state);

    assert_eq!(tokens_named(&state, WARRIOR).len(), 2);
    assert_eq!(life(&state, ALICE), before + LIFE_FROM_TWO_TOKENS);
}
