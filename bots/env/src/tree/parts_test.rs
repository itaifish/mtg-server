//! The part row of a candidate that picks a mode the engine asks as an
//! ability resolves or goes on the stack, a mode of a spell cast in a
//! resolution, and an activated ability an effect grants.

use mtg_bots_contract::features::{part_key, PartKind};
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::parts::PartId;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::cards::{all_card_names, card_by_name};
use mtg_engine::game::ability::{AbilityCost, ActivatedAbility};
use mtg_engine::game::card::{CardDefinition, CardInstance, ObjectId};
use mtg_engine::game::casting::{CastChoice, CastRequest, Mode};
use mtg_engine::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification,
};
use mtg_engine::game::effect::extended::{EffectMode, ExtendedAnswer, ExtendedEffect};
use mtg_engine::game::effect::Effect;
use mtg_engine::game::event::PendingTrigger;
use mtg_engine::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};
use mtg_engine::game::zone::ZoneType;
use mtg_engine::soak::{Deck, Matchup};
use serde_json::to_value;

use super::{effective_ability_part, option_part};
use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;

const SEED: u64 = 5;
/// A creature with a modal triggered ability of three modes.
const KIRK: &str = "Captain James T. Kirk";
/// An enchantment land whose second chapter grants "{2}, {T}: Create a
/// Construct".
const URZAS_SAGA: &str = "Urza's Saga";
const PROMPT: &str = "choose";
const ONE: u32 = 1;

struct Game {
    state: GameState,
    player: String,
}

fn game() -> Game {
    let env = Env::new(
        &preset_lists(Matchup {
            first: Deck::BorosEnergy,
            second: Deck::PinnacleAffinity,
        }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts");
    Game {
        state: env.state().clone(),
        player: env.player_id(Seat::Play).to_owned(),
    }
}

fn definition(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("the registry has {name}"))
        .clone()
}

fn put(game: &mut Game, definition: CardDefinition, zone: ZoneType) -> ObjectId {
    let id = game.state.new_object_id();
    game.state
        .objects
        .insert(id, CardInstance::new(id, game.player.as_str(), definition));
    game.state.move_object(id, zone);
    id
}

/// The effect of Kirk's modal trigger.
fn kirk_trigger() -> Effect {
    definition(KIRK)
        .abilities
        .triggered_in(ZoneType::Battlefield)
        .iter()
        .map(|ability| ability.effect.clone())
        .find(|effect| !kirk_modes_of(effect).is_empty())
        .expect("Kirk has a modal trigger")
}

fn kirk_modes_of(effect: &Effect) -> Vec<EffectMode> {
    match effect {
        Effect::Extended(extended) => match extended.as_ref() {
            ExtendedEffect::ChooseModes { modes, .. } => modes.clone(),
            _ => vec![],
        },
        _ => vec![],
    }
}

fn decision(game: &Game, labels: &[String], answer: AnswerContinuation) -> PendingDecision {
    PendingDecision {
        player_id: game.player.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE,
            max: ONE,
            options: labels.to_vec(),
        },
        prompt: PROMPT.to_owned(),
        continuation: Continuation::after(answer),
    }
}

fn mode_row(mode: &EffectMode) -> PartId {
    let fixed = Mode::fixed(mode.label.clone(), mode.effect.clone());
    let value = to_value(fixed).expect("a mode serializes");
    Tables::embedded()
        .parts
        .id(&part_key(PartKind::Mode, &value))
}

fn parts(game: &Game, decision: &PendingDecision, labels: &[String]) -> Vec<PartId> {
    labels
        .iter()
        .zip(0..)
        .map(|(label, index)| option_part(Tables::embedded(), &game.state, decision, label, index))
        .collect()
}

fn assert_known(parts: &[PartId], modes: &[EffectMode]) {
    let expected: Vec<PartId> = modes.iter().map(mode_row).collect();
    assert_eq!(parts, expected);
    assert!(
        parts.iter().all(|part| *part > PartId::UNKNOWN),
        "every mode has a row: {parts:?}"
    );
}

#[test]
fn a_modal_trigger_reads_the_rows_of_its_modes() {
    let mut game = game();
    let effect = kirk_trigger();
    let modes = kirk_modes_of(&effect);
    let source = put(&mut game, definition(KIRK), ZoneType::Battlefield);
    game.state.pending_triggers.push(PendingTrigger {
        source_id: source,
        controller: game.player.clone(),
        effect,
        needs_targets: false,
        target_optional: false,
        description: PROMPT.to_owned(),
    });
    let labels: Vec<String> = modes.iter().map(|mode| mode.label.clone()).collect();
    let trigger_index = game.state.pending_triggers.len() - 1;
    let asked = decision(
        &game,
        &labels,
        AnswerContinuation::TriggerModes { trigger_index },
    );
    assert_known(&parts(&game, &asked, &labels), &modes);
}

#[test]
fn a_choice_of_modes_as_an_ability_resolves_reads_the_rows_of_its_modes() {
    let game = game();
    let modes = kirk_modes_of(&kirk_trigger());
    let labels: Vec<String> = modes.iter().map(|mode| mode.label.clone()).collect();
    let options = modes.iter().map(|mode| mode.effect.clone()).collect();
    let asked = decision(
        &game,
        &labels,
        AnswerContinuation::ChooseOptions { options },
    );
    assert_known(&parts(&game, &asked, &labels), &modes);
}

#[test]
fn an_unknown_effect_is_unknown_and_other_choices_have_no_part() {
    let game = game();
    let labels = vec![PROMPT.to_owned(), PROMPT.to_owned()];
    let options = vec![Effect::Sequence(vec![])];
    let asked = decision(
        &game,
        &labels,
        AnswerContinuation::ChooseOptions { options },
    );
    assert_eq!(parts(&game, &asked, &labels), [PartId::UNKNOWN; 2]);
    let order = decision(&game, &labels, AnswerContinuation::TriggerOrder);
    assert_eq!(parts(&game, &order, &labels), [PartId::NONE; 2]);
}

#[test]
fn a_spell_cast_in_a_resolution_reads_the_rows_of_its_offered_modes() {
    let mut game = game();
    let (name, spell) = all_card_names()
        .into_iter()
        .filter_map(|name| card_by_name(name).map(|card| (name, card)))
        .filter(|(_, card)| card.casting.modes.is_some())
        .min_by_key(|(name, _)| *name)
        .expect("the registry has a modal spell");
    let options = spell
        .casting
        .modes
        .as_ref()
        .map(|modes| modes.options.clone())
        .unwrap_or_default();
    let object = put(&mut game, spell.clone(), ZoneType::Hand);
    let offered: Vec<u32> = (0..).take(options.len()).collect();
    let labels: Vec<String> = options.iter().map(|mode| mode.label.clone()).collect();
    let asked = decision(
        &game,
        &labels,
        AnswerContinuation::Extended(ExtendedAnswer::Cast {
            request: Box::new(CastRequest {
                object_id: object,
                ..CastRequest::default()
            }),
            choice: CastChoice::OfferedModes { offered },
        }),
    );
    let expected: Vec<PartId> = options
        .iter()
        .map(|mode| {
            let value = to_value(mode).expect("a mode serializes");
            Tables::embedded()
                .parts
                .id(&part_key(PartKind::Mode, &value))
        })
        .collect();
    let found = parts(&game, &asked, &labels);
    assert_eq!(found, expected, "{name}");
    assert!(found.iter().all(|part| *part > PartId::UNKNOWN), "{name}");
}

/// The abilities Urza's Saga's chapters grant.
fn saga_grants() -> Vec<ActivatedAbility> {
    definition(URZAS_SAGA)
        .abilities
        .triggered_in(ZoneType::Battlefield)
        .iter()
        .filter_map(|chapter| match &chapter.effect {
            Effect::Extended(extended) => match extended.as_ref() {
                ExtendedEffect::Continuous {
                    modification: Modification::AddActivatedAbility(ability),
                    ..
                } => Some(ability.as_ref().clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn granted_part(ability: ActivatedAbility) -> PartId {
    let mut game = game();
    let saga = put(&mut game, definition(URZAS_SAGA), ZoneType::Battlefield);
    game.state.add_continuous_effect(ContinuousEffect::new(
        saga,
        Layer::Ability,
        Duration::Indefinite,
        AffectedSelector::Object(saga),
        Modification::AddActivatedAbility(Box::new(ability)),
    ));
    effective_ability_part(Tables::embedded(), &game.state, saga, 0)
}

#[test]
fn an_ability_a_registry_card_grants_has_its_row() {
    let grants = saga_grants();
    assert!(!grants.is_empty(), "the Saga grants abilities");
    for ability in grants {
        let value = to_value(&ability).expect("an ability serializes");
        let row = Tables::embedded()
            .parts
            .id(&part_key(PartKind::Ability, &value));
        assert!(row > PartId::UNKNOWN);
        assert_eq!(granted_part(ability), row);
    }
}

#[test]
fn an_ability_no_registry_card_has_is_unknown() {
    let ability = ActivatedAbility::on_stack(vec![AbilityCost::TapSelf], Effect::Sequence(vec![]));
    assert_eq!(granted_part(ability), PartId::UNKNOWN);
}
