use super::super::builders::{cost, sorcery, subtypes, C, FIRST_TARGET, M7, X};
use super::super::creatures::{eldrazi_spawn, filter};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes, TargetLimit};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::{
    ControllerFilter, Effect, PlayerSpec, Selector, TargetKind, TargetSpec, TokenSource, Value,
};

use super::{card, chosen, mode, restricted};

const ELDRAZI: &str = "Eldrazi";
const KOZILEKS_COMMAND_MODES: u32 = 2;

/// CR 308: a kindred card has the creature type Eldrazi without being a
/// creature.
fn kindred_eldrazi(definition: CardDefinition) -> CardDefinition {
    let mut card_types = vec![CardType::Tribal];
    card_types.extend(definition.card_types.iter().copied());
    CardDefinition {
        card_types,
        subtypes: subtypes(&[ELDRAZI]),
        ..definition
    }
}

pub(super) fn all_is_dust() -> CardDefinition {
    let colored_permanents = Selector::Permanents {
        controller: ControllerFilter::Any,
        filters: vec![filter(ExtendedFilter::Colored)],
    };
    kindred_eldrazi(CardDefinition {
        rules_text: "Each player sacrifices all permanents they control that are one or more \
                     colors."
            .into(),
        ..sorcery(
            "All Is Dust",
            "14693689-d087-43b6-9c3f-63ab0648fc20",
            cost(&[M7]),
            &[],
            ExtendedEffect::Sacrifice {
                target: TargetSpec::Each(colored_permanents),
            }
            .into(),
        )
    })
}

pub(super) fn kozileks_command() -> CardDefinition {
    let target_player = PlayerSpec::TargetPlayer(FIRST_TARGET);
    let creature_with_small_mana_value = restricted(
        TargetKind::Creature,
        vec![filter(ExtendedFilter::ManaValueAtMostX)],
    );
    let card_in_graveyard = TargetKind::Extended(ExtendedTargetKind::CardInGraveyard);
    let modes = Modes {
        min: KOZILEKS_COMMAND_MODES,
        max: KOZILEKS_COMMAND_MODES,
        options: vec![
            mode(
                "Target player creates X 0/1 colorless Eldrazi Spawn creature tokens with \
                 \"Sacrifice this token: Add {C}.\"",
                Effect::CreateToken {
                    token: TokenSource::Defined(Box::new(eldrazi_spawn())),
                    count: Value::X,
                    player: target_player.clone(),
                },
            ),
            mode(
                "Target player scries X, then draws a card.",
                Effect::Sequence(vec![
                    ExtendedEffect::Scry {
                        count: Value::X,
                        player: target_player.clone(),
                    }
                    .into(),
                    Effect::DrawCards {
                        count: Value::Constant(1),
                        player: target_player,
                    },
                ]),
            ),
            mode(
                "Exile target creature with mana value X or less.",
                Effect::Exile {
                    target: chosen(FIRST_TARGET, vec![creature_with_small_mana_value]),
                },
            ),
            Mode {
                label: "Exile up to X target cards from graveyards.".into(),
                effect: ModeEffect::PerTarget {
                    limit: TargetLimit::UpToX,
                    effect: Effect::Exile {
                        target: chosen(FIRST_TARGET, vec![card_in_graveyard]),
                    },
                },
            },
        ],
    };
    kindred_eldrazi(CardDefinition {
        rules_text: "Choose two \u{2014}\n• Target player creates X 0/1 colorless Eldrazi Spawn \
                     creature tokens with \"Sacrifice this token: Add {C}.\"\n• Target player \
                     scries X, then draws a card.\n• Exile target creature with mana value X or \
                     less.\n• Exile up to X target cards from graveyards."
            .into(),
        casting: CastingRules {
            modes: Some(modes),
            ..Default::default()
        },
        ..card(
            CardType::Instant,
            "Kozilek's Command",
            "2f2c549d-0293-4b9d-b9a8-ff392800f3a5",
            cost(&[X, C, C]),
            &[],
        )
    })
}
