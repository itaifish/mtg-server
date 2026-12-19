use std::collections::{BTreeMap, HashMap};

use super::super::builders::{cost, instant, sorcery, B, FIRST_TARGET, G, M1, M2, R, U};
use super::texts::*;
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, TriggeredAbility};
use crate::game::card::CardDefinition;
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::extended::{ExtendedEffect, ExtendedTargetKind};
use crate::game::effect::living_end::{time_counter, LivingEndEffect};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, Selector, TargetKind, TargetSpec};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaCost};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const LIVING_END_TIME_COUNTERS: u32 = 3;
const BETRAYAL_TIME_COUNTERS: u32 = 3;
const OUTBURST_POWER_BONUS: i32 = 1;
const REMOVE_TIME_COUNTER: &str =
    "At the beginning of your upkeep, if this card is suspended, remove a time counter from it.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![living_end(), violent_outburst(), inevitable_betrayal()]
}

/// CR 702.62a: "Suspend N—[cost]" means "If you could begin to cast this
/// card by putting it onto the stack from your hand, you may pay [cost] and
/// exile it with N time counters on it. This action doesn't use the stack"
/// and "At the beginning of your upkeep, if this card is suspended, remove
/// a time counter from it." CR 116.2f: it is a special action.
pub(in crate::cards) fn suspend(time_counters: u32, mana: ManaCost) -> Abilities {
    let exile = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(mana), AbilityCost::ExileSelf],
        LivingEndEffect::Suspend { time_counters }.into(),
    )
    .only_as_sorcery()
    .without_stack();
    let upkeep = TriggeredAbility {
        trigger: TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        filters: vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::SourceHasCounter(time_counter()),
        ],
        effect: LivingEndEffect::RemoveTimeCounter.into(),
        needs_targets: false,
        target_optional: false,
        description: REMOVE_TIME_COUNTER.into(),
    };
    Abilities {
        activated: HashMap::from([(ZoneType::Hand, vec![exile])]),
        triggered: HashMap::from([(ZoneType::Exile, vec![upkeep])]),
        ..Default::default()
    }
}

/// CR 202.1b: the card has no mana cost, so it is cast only without paying
/// one, through cascade or suspend.
fn living_end() -> CardDefinition {
    CardDefinition {
        rules_text: LIVING_END_TEXT.into(),
        mana_cost: None,
        abilities: suspend(LIVING_END_TIME_COUNTERS, cost(&[M2, B, B])),
        ..sorcery(
            "Living End",
            LIVING_END_ID,
            cost(&[]),
            &[Color::Black],
            LivingEndEffect::LivingEnd.into(),
        )
    }
}

fn violent_outburst() -> CardDefinition {
    let team_pump = ExtendedEffect::Continuous {
        target: TargetSpec::Each(Selector::Creatures {
            controller: ControllerFilter::You,
            filters: vec![],
        }),
        layer: Layer::PowerToughnessC,
        modification: Modification::ModifyPT {
            power: OUTBURST_POWER_BONUS,
            toughness: 0,
        },
        duration: Duration::UntilEndOfTurn,
    };
    CardDefinition {
        rules_text: VIOLENT_OUTBURST_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Cascade, ONE)]),
        ..instant(
            "Violent Outburst",
            VIOLENT_OUTBURST_ID,
            cost(&[M1, R, G]),
            &[Color::Red, Color::Green],
            team_pump.into(),
        )
    }
}

fn inevitable_betrayal() -> CardDefinition {
    let steal = Effect::Sequence(vec![
        ExtendedEffect::DeclareTarget {
            index: FIRST_TARGET,
            kinds: vec![TargetKind::Extended(ExtendedTargetKind::Opponent)],
        }
        .into(),
        LivingEndEffect::StealCreatureFromLibrary {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    ]);
    CardDefinition {
        rules_text: INEVITABLE_BETRAYAL_TEXT.into(),
        mana_cost: None,
        abilities: suspend(BETRAYAL_TIME_COUNTERS, cost(&[M1, U, U])),
        ..sorcery(
            "Inevitable Betrayal",
            INEVITABLE_BETRAYAL_ID,
            cost(&[]),
            &[Color::Blue],
            steal,
        )
    }
}
