use super::super::builders::{
    chosen, cost, on_battlefield, restricted, subtypes, triggered, FIRST_TARGET, M2, U,
};
use super::super::tokens::illusion;
use super::texts::{THEORIST_ID, THEORIST_TEXT};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::counter::CounterType;
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::{
    ControllerFilter, Effect, PlayerSpec, Selector, TargetKind, TargetSpec, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::phases_and_steps::{BeginningStep, Phase};

const THEORIST_LOYALTY: u32 = 3;
const ONE: u32 = 1;
const ULTIMATE_DRAW: u32 = 3;
const TOKEN_LOYALTY: i32 = 1;
const BOUNCE_LOYALTY: i32 = -2;
const ULTIMATE_LOYALTY: i32 = -6;
const DRAW_STEP_TRIGGER: &str = "At the beginning of each opponent's draw step, you draw a card.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![the_theorist()]
}

fn draw(count: u32) -> Effect {
    Effect::DrawCards {
        count: Value::Constant(count),
        player: PlayerSpec::Controller,
    }
}

/// CR 606: the loyalty abilities. With one opponent, "for each opponent,
/// up to one target artifact or creature that player controls" is up to
/// one target an opponent controls.
fn the_theorist() -> CardDefinition {
    let opponent_draw_step = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Draw),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::Opponent)],
        draw(ONE),
        DRAW_STEP_TRIGGER,
    );
    let illusion_token = ActivatedAbility::loyalty(
        TOKEN_LOYALTY,
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(illusion())),
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
    );
    let bounce = ActivatedAbility::loyalty(
        BOUNCE_LOYALTY,
        Effect::Bounce {
            target: chosen(
                FIRST_TARGET,
                vec![
                    restricted(TargetKind::Artifact, ControllerFilter::Opponent, vec![]),
                    restricted(TargetKind::Creature, ControllerFilter::Opponent, vec![]),
                ],
            ),
        },
    )
    .optional_target();
    let ultimate = ActivatedAbility::loyalty(
        ULTIMATE_LOYALTY,
        Effect::Sequence(vec![
            draw(ULTIMATE_DRAW),
            Effect::AddCounters {
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::You,
                    filters: vec![],
                }),
                counter: CounterType::plus_one_plus_one(),
                count: Value::Extended(ExtendedValue::CardsInHand),
            },
        ]),
    );
    CardDefinition {
        name: "The Theorist, Jace Beleren".into(),
        oracle_id: THEORIST_ID.into(),
        mana_cost: Some(cost(&[M2, U, U])),
        colors: vec![Color::Blue],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Jace"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(THEORIST_LOYALTY),
        rules_text: THEORIST_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![illusion_token, bounce, ultimate]),
            triggered: on_battlefield(vec![opponent_draw_step]),
            ..Default::default()
        },
        ..Default::default()
    }
}
