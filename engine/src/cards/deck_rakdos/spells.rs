use super::super::builders::{
    artifact, chosen, cost, filter, instant, not, on_battlefield, restricted, sorcery, triggered,
    B, FIRST_TARGET, M1, R, X,
};
use super::revolt;
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ObjectAction};
use crate::game::effect::supplemental::{PermanentChoice, SupplementalEffect};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const THOUGHTSEIZE_LIFE: u32 = 2;
const PUSH_MANA_VALUE: u32 = 2;
const PUSH_REVOLT_MANA_VALUE: u32 = 4;
const DELUGE_ALL: i32 = -1;
const DELUGE_GREEN_OR_WHITE: i32 = -2;
const ONE_CARD: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        thoughtseize(),
        fatal_push(),
        glistening_deluge(),
        end_of_the_hunt(),
        meltdown(),
        nihil_spellbomb(),
    ]
}

fn thoughtseize() -> CardDefinition {
    CardDefinition {
        rules_text: "Target player reveals their hand. You choose a nonland card from it. That player discards that card. You lose 2 life.".into(),
        ..sorcery(
            "Thoughtseize",
            "edd8d1e8-be43-4c38-bb3a-83081fbaf0b5",
            cost(&[B]),
            &[Color::Black],
            Effect::Sequence(vec![
                ExtendedEffect::ChooseFromHand {
                    player: PlayerSpec::TargetPlayer(FIRST_TARGET),
                    filters: vec![not(filter(ExtendedFilter::CardType(CardType::Land)))],
                    destination: ZoneType::Graveyard,
                }
                .into(),
                Effect::LoseLife {
                    amount: Value::Constant(THOUGHTSEIZE_LIFE),
                    player: PlayerSpec::Controller,
                },
            ]),
        )
    }
}

fn fatal_push() -> CardDefinition {
    let destroy = |limit| -> Effect {
        SupplementalEffect::DestroyIfManaValueAtMost {
            target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
            limit,
        }
        .into()
    };
    CardDefinition {
        rules_text: "Destroy target creature if it has mana value 2 or less.\nRevolt — Destroy that creature if it has mana value 4 or less instead if a permanent left the battlefield under your control this turn.".into(),
        ..instant(
            "Fatal Push",
            "16437a83-be52-44cd-a768-a767c9347eb2",
            cost(&[B]),
            &[Color::Black],
            Effect::Conditional {
                condition: revolt(),
                then_effect: Box::new(destroy(PUSH_REVOLT_MANA_VALUE)),
                else_effect: Some(Box::new(destroy(PUSH_MANA_VALUE))),
            },
        )
    }
}

fn glistening_deluge() -> CardDefinition {
    let shrink = |filters: Vec<Filter>, amount: i32| -> Effect {
        ExtendedEffect::Continuous {
            target: TargetSpec::Each(Selector::Creatures {
                controller: ControllerFilter::Any,
                filters,
            }),
            layer: Layer::PowerToughnessC,
            modification: Modification::ModifyPT {
                power: amount,
                toughness: amount,
            },
            duration: Duration::UntilEndOfTurn,
        }
        .into()
    };
    let green_or_white = filter(ExtendedFilter::AnyOf(vec![
        Filter::HasColor(Color::Green),
        Filter::HasColor(Color::White),
    ]));
    CardDefinition {
        rules_text: "All creatures get -1/-1 until end of turn. Creatures that are green and/or white get an additional -2/-2 until end of turn.".into(),
        ..sorcery(
            "Glistening Deluge",
            "706833f7-af50-45bf-8f1d-d3a5a31cf2c8",
            cost(&[M1, B, B]),
            &[Color::Black],
            Effect::Sequence(vec![
                shrink(vec![], DELUGE_ALL),
                shrink(vec![green_or_white], DELUGE_GREEN_OR_WHITE),
            ]),
        )
    }
}

fn end_of_the_hunt() -> CardDefinition {
    let creature_or_planeswalker = filter(ExtendedFilter::AnyOf(vec![
        filter(ExtendedFilter::CardType(CardType::Creature)),
        filter(ExtendedFilter::CardType(CardType::Planeswalker)),
    ]));
    CardDefinition {
        rules_text: "Target opponent exiles a creature or planeswalker they control with the greatest mana value among creatures and planeswalkers they control.".into(),
        ..sorcery(
            "End of the Hunt",
            "74b8182e-54be-444a-97b1-84fc5fd3c290",
            cost(&[M1, B]),
            &[Color::Black],
            Effect::Sequence(vec![
                ExtendedEffect::DeclareTarget {
                    index: FIRST_TARGET,
                    kinds: vec![restricted(
                        TargetKind::Player,
                        ControllerFilter::Opponent,
                        vec![],
                    )],
                }
                .into(),
                SupplementalEffect::ChooseControlledPermanent {
                    chooser: PlayerSpec::TargetPlayer(FIRST_TARGET),
                    candidates: PermanentChoice::GreatestManaValue(vec![creature_or_planeswalker]),
                    action: ObjectAction::Exile,
                }
                .into(),
            ]),
        )
    }
}

fn meltdown() -> CardDefinition {
    CardDefinition {
        rules_text: "Destroy each artifact with mana value X or less.".into(),
        ..sorcery(
            "Meltdown",
            "8fd85a54-f0c7-4e9f-a4b4-b9b513b98d95",
            cost(&[X, R]),
            &[Color::Red],
            ExtendedEffect::DestroyEach {
                card_types: vec![CardType::Artifact],
                max_mana_value: Value::X,
            }
            .into(),
        )
    }
}

fn nihil_spellbomb() -> CardDefinition {
    let exile = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        ExtendedEffect::ExileGraveyard {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    );
    // CR 603.10a: it triggers from the battlefield as it leaves.
    let draw = triggered(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Graveyard,
        },
        vec![TriggerFilter::IsSelf],
        SupplementalEffect::MayPayMana {
            cost: cost(&[B]),
            then: Effect::DrawCards {
                count: Value::Constant(ONE_CARD),
                player: PlayerSpec::Controller,
            },
        }
        .into(),
        "When this artifact is put into a graveyard from the battlefield, you may pay {B}. If you do, draw a card.",
    );
    CardDefinition {
        rules_text: "{T}, Sacrifice this artifact: Exile target player's graveyard.\nWhen this artifact is put into a graveyard from the battlefield, you may pay {B}. If you do, draw a card.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![exile]),
            triggered: on_battlefield(vec![draw]),
            ..Default::default()
        },
        ..artifact(
            "Nihil Spellbomb",
            "b713e49f-1b13-42d1-91f2-cc7a579e7614",
            cost(&[M1]),
        )
    }
}
