use super::super::builders::{
    card_type, chosen, cost, filter, instant, not, restricted, sorcery, B, FIRST_TARGET, M1, M2, R,
    U,
};
use super::super::deck_rakdos::cycling;
use super::super::deck_reanimator::spells::flashback;
use super::texts::{
    FAITHLESS_LOOTING_ID, FAITHLESS_LOOTING_TEXT, PERSIST_ID, PERSIST_TEXT, PYROCLASM_ID,
    PYROCLASM_TEXT, THOUGHT_SCOUR_ID, THOUGHT_SCOUR_TEXT, UNEARTH_ID, UNEARTH_TEXT,
};
use crate::game::ability::AbilityCost;
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::mana::Color;

const LOOTING_CARDS: u32 = 2;
const UNEARTH_MANA_VALUE: u32 = 3;
const SCOUR_MILL: u32 = 2;
const PYROCLASM_DAMAGE: u32 = 2;
const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        faithless_looting(),
        persist(),
        unearth(),
        thought_scour(),
        pyroclasm(),
    ]
}

fn draw_a_card() -> Effect {
    Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    }
}

fn creature_card_in_your_graveyard(filters: Vec<Filter>) -> TargetSpec {
    let mut all = vec![card_type(CardType::Creature)];
    all.extend(filters);
    chosen(
        FIRST_TARGET,
        vec![restricted(
            TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
            ControllerFilter::You,
            all,
        )],
    )
}

/// CR 702.34a
fn faithless_looting() -> CardDefinition {
    let effect = Effect::Sequence(vec![
        Effect::DrawCards {
            count: Value::Constant(LOOTING_CARDS),
            player: PlayerSpec::Controller,
        },
        Effect::Discard {
            count: Value::Constant(LOOTING_CARDS),
            player: PlayerSpec::Controller,
        },
    ]);
    CardDefinition {
        rules_text: FAITHLESS_LOOTING_TEXT.into(),
        casting: flashback(cost(&[M2, R])),
        ..sorcery(
            "Faithless Looting",
            FAITHLESS_LOOTING_ID,
            cost(&[R]),
            &[Color::Red],
            effect,
        )
    }
}

/// CR 122.6a: the card gets the counter right after it enters.
fn persist() -> CardDefinition {
    let nonlegendary = not(filter(ExtendedFilter::Supertype(Supertype::Legendary)));
    CardDefinition {
        rules_text: PERSIST_TEXT.into(),
        ..sorcery(
            "Persist",
            PERSIST_ID,
            cost(&[M1, B]),
            &[Color::Black],
            ReanimatorEffect::ReturnWithCounter {
                target: creature_card_in_your_graveyard(vec![nonlegendary]),
                counter: CounterType::minus_one_minus_one(),
            }
            .into(),
        )
    }
}

/// CR 702.29a
fn unearth() -> CardDefinition {
    let small = Filter::ManaValueLessOrEqual(UNEARTH_MANA_VALUE);
    CardDefinition {
        rules_text: UNEARTH_TEXT.into(),
        abilities: cycling(AbilityCost::Mana(cost(&[M2])), draw_a_card()),
        ..sorcery(
            "Unearth",
            UNEARTH_ID,
            cost(&[B]),
            &[Color::Black],
            ToolboxEffect::ReturnToBattlefield {
                targets: vec![creature_card_in_your_graveyard(vec![small])],
            }
            .into(),
        )
    }
}

/// CR 701.17a
fn thought_scour() -> CardDefinition {
    CardDefinition {
        rules_text: THOUGHT_SCOUR_TEXT.into(),
        ..instant(
            "Thought Scour",
            THOUGHT_SCOUR_ID,
            cost(&[U]),
            &[Color::Blue],
            Effect::Sequence(vec![
                Effect::Mill {
                    count: Value::Constant(SCOUR_MILL),
                    player: PlayerSpec::TargetPlayer(FIRST_TARGET),
                },
                draw_a_card(),
            ]),
        )
    }
}

fn pyroclasm() -> CardDefinition {
    CardDefinition {
        rules_text: PYROCLASM_TEXT.into(),
        ..sorcery(
            "Pyroclasm",
            PYROCLASM_ID,
            cost(&[M1, R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(PYROCLASM_DAMAGE),
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::Any,
                    filters: vec![],
                }),
            },
        )
    }
}
