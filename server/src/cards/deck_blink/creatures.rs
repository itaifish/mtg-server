use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, enters, enters_with, filter, not, on_battlefield, restricted,
    triggered, vanilla, B, FIRST_TARGET, M1, M3, U, W,
};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, AlternativeCostKind, CastingRules};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, RuleAbility, StaticCondition, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind, ExtendedValue};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, TargetKind, TargetSpec, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::phases_and_steps::{CombatStep, EndingStep, Phase};

const ONE: u32 = 1;
const TIME: &str = "time";
const AVATAR: &str = "Avatar";
const IMPENDING_COUNTERS: u32 = 5;
const OVERLORD_MILL: u32 = 4;
const EMPEROR_ADAPT: u32 = 2;
const RIDDLER_SMALL_HAND: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        flickerwisp(),
        phelia_exuberant_shepherd(),
        overlord_of_the_balemurk(),
        emperor_of_bones(),
        quantum_riddler(),
    ]
}

fn time_counter() -> CounterType {
    CounterType::Named(TIME.into())
}

/// CR 109.5: "another target permanent" that also passes `filters`.
fn other_permanent(filters: Vec<Filter>) -> TargetSpec {
    let mut all = vec![filter(ExtendedFilter::OtherThanSource)];
    all.extend(filters);
    chosen(
        FIRST_TARGET,
        vec![restricted(
            TargetKind::Permanent,
            ControllerFilter::Any,
            all,
        )],
    )
}

fn flickerwisp() -> CardDefinition {
    let exile = enters(
        BlinkEffect::ExileUntilEndStep {
            target: other_permanent(vec![]),
            reward_source: false,
        }
        .into(),
        "When this creature enters, exile another target permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
    );
    CardDefinition {
        rules_text: "Flying\nWhen this creature enters, exile another target permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step.".into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile]),
            ..Default::default()
        },
        ..vanilla(
            "Flickerwisp",
            "b23a3d30-6b8e-4aad-890f-db0c3af43ace",
            cost(&[M1, W, W]),
            &[Color::White],
            3,
            1,
            &["Elemental"],
        )
    }
}

fn phelia_exuberant_shepherd() -> CardDefinition {
    let exile = TriggeredAbility {
        target_optional: true,
        ..triggered(
            TriggerEvent::Attacks,
            vec![TriggerFilter::SourceAttacks],
            BlinkEffect::ExileUntilEndStep {
                target: other_permanent(vec![not(card_type(CardType::Land))]),
                reward_source: true,
            }
            .into(),
            "Whenever Phelia attacks, exile up to one other target nonland permanent. At the beginning of the next end step, return that card to the battlefield under its owner's control. If it entered under your control, put a +1/+1 counter on Phelia.",
        )
    };
    CardDefinition {
        rules_text: "Flash\nWhenever Phelia attacks, exile up to one other target nonland permanent. At the beginning of the next end step, return that card to the battlefield under its owner's control. If it entered under your control, put a +1/+1 counter on Phelia.".into(),
        supertypes: vec![Supertype::Legendary],
        keywords: BTreeMap::from([(Keyword::Flash, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile]),
            ..Default::default()
        },
        ..vanilla(
            "Phelia, Exuberant Shepherd",
            "5d86a59a-ba1f-45f7-b829-dca6f9f3e624",
            cost(&[M1, W]),
            &[Color::White],
            2,
            2,
            &["Dog"],
        )
    }
}

/// CR 702.176a: impending. The three parts read the time counters, which
/// only the impending cost puts on this permanent:
/// - it enters with the counters if the impending cost was paid;
/// - it isn't a creature while it has one;
/// - its controller removes one at the beginning of their end step.
fn impending_abilities() -> (Vec<StaticAbility>, TriggeredAbility) {
    let enters_with_time = enters_with(
        time_counter(),
        Value::Extended(ExtendedValue::IfCastFor {
            kind: AlternativeCostKind::Impending,
            amount: IMPENDING_COUNTERS,
        }),
    );
    // CR 205.1a: without the creature type it has no creature subtypes.
    let not_a_creature: StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Source,
        modification: Modification::SetTypes {
            card_types: Some(vec![CardType::Enchantment]),
            subtypes: Some(vec![]),
            supertypes: None,
        },
        condition: Some(StaticCondition::SourceHasCounter(time_counter())),
    }
    .into();
    let remove_counter = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::SourceHasCounter(time_counter()),
        ],
        Effect::RemoveCounters {
            target: TargetSpec::Source,
            counter: time_counter(),
            count: Value::Constant(ONE),
        },
        "At the beginning of your end step, remove a time counter from this permanent.",
    );
    (vec![enters_with_time, not_a_creature], remove_counter)
}

fn overlord_of_the_balemurk() -> CardDefinition {
    let mill_then_return = || {
        Effect::Sequence(vec![
            Effect::Mill {
                count: Value::Constant(OVERLORD_MILL),
                player: PlayerSpec::Controller,
            },
            BlinkEffect::MayReturnFromGraveyard {
                any_of: vec![
                    LibraryFilter {
                        card_types: vec![CardType::Creature],
                        not_subtypes: vec![AVATAR.into()],
                        ..Default::default()
                    },
                    LibraryFilter {
                        card_types: vec![CardType::Planeswalker],
                        ..Default::default()
                    },
                ],
            }
            .into(),
        ])
    };
    let description = "Whenever this permanent enters or attacks, mill four cards, then you may return a non-Avatar creature card or a planeswalker card from your graveyard to your hand.";
    let on_enter = enters(mill_then_return(), description);
    let on_attack = triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        mill_then_return(),
        description,
    );
    let (statics, remove_counter) = impending_abilities();
    CardDefinition {
        rules_text: "Impending 5—{1}{B} (If you cast this spell for its impending cost, it enters with five time counters and isn't a creature until the last is removed. At the beginning of your end step, remove a time counter from it.)\nWhenever this permanent enters or attacks, mill four cards, then you may return a non-Avatar creature card or a planeswalker card from your graveyard to your hand.".into(),
        card_types: vec![CardType::Enchantment, CardType::Creature],
        abilities: Abilities {
            triggered: on_battlefield(vec![on_enter, on_attack, remove_counter]),
            static_abilities: on_battlefield(statics),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::impending(cost(&[M1, B]))],
            ..Default::default()
        },
        ..vanilla(
            "Overlord of the Balemurk",
            "652e87af-7cf0-407f-9fb7-1a630fb8dd47",
            cost(&[M3, B, B]),
            &[Color::Black],
            5,
            5,
            &[AVATAR, "Horror"],
        )
    }
}

/// CR 607.2a: the three abilities are linked. The second and the third
/// read the cards the first exiled.
fn emperor_of_bones() -> CardDefinition {
    let exile = TriggeredAbility {
        target_optional: true,
        ..triggered(
            TriggerEvent::PhaseStarted {
                phase: Phase::Combat(CombatStep::BeginningOfCombat),
            },
            vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
            BlinkEffect::ExileLinked {
                target: chosen(
                    FIRST_TARGET,
                    vec![TargetKind::Extended(ExtendedTargetKind::CardInGraveyard)],
                ),
            }
            .into(),
            "At the beginning of combat on your turn, exile up to one target card from a graveyard.",
        )
    };
    let adapt = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M1, B]))],
        BlinkEffect::Adapt {
            count: EMPEROR_ADAPT,
        }
        .into(),
    );
    let reanimate = triggered(
        TriggerEvent::CountersPutOnSource(CounterType::plus_one_plus_one()),
        vec![],
        BlinkEffect::ReturnLinkedCreature.into(),
        "Whenever one or more +1/+1 counters are put on this creature, put a creature card exiled with this creature onto the battlefield under your control with a finality counter on it. It gains haste. Sacrifice it at the beginning of the next end step.",
    );
    CardDefinition {
        rules_text: "At the beginning of combat on your turn, exile up to one target card from a graveyard.\n{1}{B}: Adapt 2. (If this creature has no +1/+1 counters on it, put two +1/+1 counters on it.)\nWhenever one or more +1/+1 counters are put on this creature, put a creature card exiled with this creature onto the battlefield under your control with a finality counter on it. It gains haste. Sacrifice it at the beginning of the next end step.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![adapt]),
            triggered: on_battlefield(vec![exile, reanimate]),
            ..Default::default()
        },
        ..vanilla(
            "Emperor of Bones",
            "cb70a360-898e-443a-b053-38e35ea2baa2",
            cost(&[M1, B]),
            &[Color::Black],
            2,
            2,
            &["Skeleton", "Noble"],
        )
    }
}

fn quantum_riddler() -> CardDefinition {
    let draw = enters(
        Effect::DrawCards {
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
        "When this creature enters, draw a card.",
    );
    let extra_draw: StaticAbility = RuleAbility::DrawsExtraWithSmallHand {
        hand_at_most: RIDDLER_SMALL_HAND,
        extra: ONE,
    }
    .into();
    CardDefinition {
        rules_text: "Flying\nWhen this creature enters, draw a card.\nAs long as you have one or fewer cards in hand, if you would draw one or more cards, you draw that many cards plus one instead.\nWarp {1}{U} (You may cast this card from your hand for its warp cost. Exile this creature at the beginning of the next end step, then you may cast it from exile on a later turn.)".into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![draw]),
            static_abilities: on_battlefield(vec![extra_draw]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::warp(cost(&[M1, U]))],
            ..Default::default()
        },
        ..vanilla(
            "Quantum Riddler",
            "58582fac-4c42-4a1c-9ab1-4a892b500da4",
            cost(&[M3, U, U]),
            &[Color::Blue],
            4,
            6,
            &["Sphinx"],
        )
    }
}
