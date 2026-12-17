use super::super::builders::{
    card_type, chosen, cost, instant, not, on_battlefield, restricted, sorcery, triggered, B,
    FIRST_TARGET, G, M1, M2, W, X,
};
use super::texts::{
    ABRUPT_DECAY_ID, ABRUPT_DECAY_TEXT, BIRTHING_RITUAL_ID, BIRTHING_RITUAL_TEXT, CHORD_ID,
    CHORD_TEXT, DEWDROP_CURE_ID, DEWDROP_CURE_TEXT,
};
use crate::game::ability::Abilities;
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AdditionalCost, CastingRules};
use crate::game::effect::extended::{ExtendedEffect, ExtendedTargetKind};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, TargetKind,
    Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::phases_and_steps::{EndingStep, Phase};

const ONE: u32 = 1;
const RITUAL_LOOK: u32 = 7;
const DECAY_MANA_VALUE: u32 = 3;
const CURE_MANA_VALUE: u32 = 2;
const CURE_TARGETS: usize = 2;
const CURE_GIFT_TARGETS: usize = 3;
const CURE_FEWEST: usize = 0;
const GIFT_A_CARD: &str = "Gift a card";
const RITUAL_TRIGGER: &str = "At the beginning of your end step, if you control a creature, look at the top seven cards of your library. Then you may sacrifice a creature. If you do, you may put a creature card with mana value X or less from among those cards onto the battlefield, where X is 1 plus the sacrificed creature's mana value. Put the rest on the bottom of your library in a random order.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        chord_of_calling(),
        birthing_ritual(),
        abrupt_decay(),
        dewdrop_cure(),
    ]
}

/// CR 702.51a: the caster may tap creatures for the cost. CR 107.3a: X is
/// announced first, and the search reads it.
fn chord_of_calling() -> CardDefinition {
    CardDefinition {
        rules_text: CHORD_TEXT.into(),
        casting: CastingRules {
            convoke: true,
            ..Default::default()
        },
        ..instant(
            "Chord of Calling",
            CHORD_ID,
            cost(&[X, G, G, G]),
            &[Color::Green],
            RampEffect::SearchWithManaValueAtMostX {
                filter: LibraryFilter {
                    card_types: vec![CardType::Creature],
                    ..Default::default()
                },
            }
            .into(),
        )
    }
}

/// CR 603.4: "if you control a creature" is checked as the ability
/// triggers and again as it resolves.
fn birthing_ritual() -> CardDefinition {
    let controls_a_creature = Condition::ControlPermanent(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    });
    let ritual = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::InterveningIf(controls_a_creature),
        ],
        ToolboxEffect::BirthingRitual { look: RITUAL_LOOK }.into(),
        RITUAL_TRIGGER,
    );
    CardDefinition {
        name: "Birthing Ritual".into(),
        oracle_id: BIRTHING_RITUAL_ID.into(),
        mana_cost: Some(cost(&[M1, G])),
        colors: vec![Color::Green],
        card_types: vec![CardType::Enchantment],
        rules_text: BIRTHING_RITUAL_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![ritual]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn abrupt_decay() -> CardDefinition {
    let small_nonland_permanent = restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![
            not(card_type(CardType::Land)),
            Filter::ManaValueLessOrEqual(DECAY_MANA_VALUE),
        ],
    );
    CardDefinition {
        rules_text: ABRUPT_DECAY_TEXT.into(),
        casting: CastingRules {
            cant_be_countered: true,
            ..Default::default()
        },
        ..instant(
            "Abrupt Decay",
            ABRUPT_DECAY_ID,
            cost(&[B, G]),
            &[Color::Black, Color::Green],
            Effect::Destroy {
                target: chosen(FIRST_TARGET, vec![small_nonland_permanent]),
            },
        )
    }
}

/// CR 702.174a: gift is an optional additional cost with nothing to pay.
/// CR 702.174e, 702.174j: the opponent draws before the cards return.
fn dewdrop_cure() -> CardDefinition {
    let returns = |count: usize| -> Effect {
        let targets = (FIRST_TARGET..count)
            .map(|index| {
                chosen(
                    index,
                    vec![restricted(
                        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
                        ControllerFilter::You,
                        vec![
                            card_type(CardType::Creature),
                            Filter::ManaValueLessOrEqual(CURE_MANA_VALUE),
                        ],
                    )],
                )
            })
            .collect();
        ToolboxEffect::ReturnToBattlefield { targets }.into()
    };
    let gift = Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Opponent,
    };
    let effect = ExtendedEffect::IfKicked {
        then: Effect::Sequence(vec![gift, returns(CURE_GIFT_TARGETS)]),
        otherwise: Some(returns(CURE_TARGETS)),
    };
    CardDefinition {
        rules_text: DEWDROP_CURE_TEXT.into(),
        casting: CastingRules {
            additional_costs: vec![AdditionalCost {
                label: GIFT_A_CARD.into(),
                optional: true,
                mana: None,
                components: vec![],
            }],
            ..Default::default()
        },
        ..sorcery(
            "Dewdrop Cure",
            DEWDROP_CURE_ID,
            cost(&[M2, W]),
            &[Color::White],
            RampEffect::UpToTargets {
                fewest: CURE_FEWEST,
                effect: Box::new(effect.into()),
            }
            .into(),
        )
    }
}
