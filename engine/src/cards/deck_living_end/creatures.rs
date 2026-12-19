use std::collections::{BTreeMap, HashMap};

use super::super::builders::{
    card_type, chosen, cost, enters, filter, on_battlefield, restricted, statics, triggered,
    vanilla, FIRST_TARGET, G, M1, M2, M3, M4, M5, M6, R, U, W,
};
use super::super::deck_rakdos::cycling;
use super::super::tokens;
use super::texts::*;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, TriggeredAbility, FOREST, MOUNTAIN,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Duration, Layer, Modification, RuleAbility, StaticContinuous,
};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::{
    ControllerFilter, Effect, LibraryFilter, PlayerSpec, TargetKind, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const TWO: u32 = 2;
const SKYTURTLE_WARD: u32 = 2;
const OLIPHAUNT_POWER_BONUS: i32 = 2;
const WAKER_POWER_PENALTY: i32 = -1;
const WAKER_LOOK: u32 = 2;
/// "If {G}{G} was spent" and "if {U}{U} was spent".
const WISTFULNESS_MANA_OF_A_COLOR: u32 = 2;
const ELEMENTAL_INCARNATION: [&str; 2] = ["Elemental", "Incarnation"];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        colossal_skyturtle(),
        endurance(),
        generous_ent(),
        shardless_agent(),
        oliphaunt(),
        seasoned_cryomancer(),
        striped_riverwinder(),
        waker_of_waves(),
        wistfulness(),
        clarion_conqueror(),
    ]
}

fn hybrid_green_blue() -> ManaSymbol {
    ManaSymbol::Hybrid(Color::Green, Color::Blue)
}

/// CR 702.29e: landcycling searches for a card of the land type.
fn landcycling(land_type: &str, mana: ManaCost) -> Abilities {
    let search = Effect::SearchLibrary {
        filter: LibraryFilter {
            any_subtypes: vec![land_type.into()],
            ..Default::default()
        },
        destination: ZoneType::Hand,
        count: ONE,
        reveal: true,
        tapped: false,
        shuffle: true,
    };
    cycling(AbilityCost::Mana(mana), search)
}

/// CR 702.163a: channel is an activated ability that discards the card from
/// the hand as a cost.
fn channel(mana: ManaCost, effect: Effect) -> ActivatedAbility {
    ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(mana), AbilityCost::DiscardSelf],
        effect,
    )
}

fn draw(count: u32) -> Effect {
    Effect::DrawCards {
        count: Value::Constant(count),
        player: PlayerSpec::Controller,
    }
}

fn colossal_skyturtle() -> CardDefinition {
    let card_in_your_graveyard = restricted(
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![],
    );
    let regrow = channel(
        cost(&[M2, G]),
        Effect::Bounce {
            target: chosen(FIRST_TARGET, vec![card_in_your_graveyard]),
        },
    );
    let bounce = channel(
        cost(&[M1, U]),
        Effect::Bounce {
            target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
        },
    );
    let mut definition = vanilla(
        "Colossal Skyturtle",
        COLOSSAL_SKYTURTLE_ID,
        cost(&[M4, G, G, U]),
        &[Color::Green, Color::Blue],
        6,
        5,
        &["Turtle"],
    );
    definition.card_types = vec![CardType::Enchantment, CardType::Creature];
    CardDefinition {
        rules_text: COLOSSAL_SKYTURTLE_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE), (Keyword::Ward(SKYTURTLE_WARD), ONE)]),
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Hand, vec![regrow, bounce])]),
            ..Default::default()
        },
        ..definition
    }
}

fn endurance() -> CardDefinition {
    let etb = TriggeredAbility {
        target_optional: true,
        ..enters(
            LivingEndEffect::GraveyardToBottom {
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            }
            .into(),
            "When this creature enters, up to one target player puts all the cards from their graveyard on the bottom of their library in a random order.",
        )
    };
    CardDefinition {
        rules_text: ENDURANCE_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flash, ONE), (Keyword::Reach, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![etb]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::evoke_by_exiling(vec![Color::Green])],
            ..Default::default()
        },
        ..vanilla(
            "Endurance",
            ENDURANCE_ID,
            cost(&[M1, G, G]),
            &[Color::Green],
            3,
            4,
            &ELEMENTAL_INCARNATION,
        )
    }
}

fn generous_ent() -> CardDefinition {
    let food = enters(
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(tokens::food())),
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
        "When this creature enters, create a Food token.",
    );
    let mut abilities = landcycling(FOREST, cost(&[M1]));
    abilities.triggered = on_battlefield(vec![food]);
    CardDefinition {
        rules_text: GENEROUS_ENT_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Reach, ONE)]),
        abilities,
        ..vanilla(
            "Generous Ent",
            GENEROUS_ENT_ID,
            cost(&[M5, G]),
            &[Color::Green],
            5,
            7,
            &["Treefolk"],
        )
    }
}

fn shardless_agent() -> CardDefinition {
    let mut definition = vanilla(
        "Shardless Agent",
        SHARDLESS_AGENT_ID,
        cost(&[M1, G, U]),
        &[Color::Green, Color::Blue],
        2,
        2,
        &["Human", "Rogue"],
    );
    definition.card_types = vec![CardType::Artifact, CardType::Creature];
    CardDefinition {
        rules_text: SHARDLESS_AGENT_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Cascade, ONE)]),
        ..definition
    }
}

fn oliphaunt() -> CardDefinition {
    let another_creature_you_control = restricted(
        TargetKind::Creature,
        ControllerFilter::You,
        vec![filter(ExtendedFilter::OtherThanSource)],
    );
    let target = chosen(FIRST_TARGET, vec![another_creature_you_control]);
    let pump = Effect::Sequence(vec![
        ExtendedEffect::Continuous {
            target: target.clone(),
            layer: Layer::PowerToughnessC,
            modification: Modification::ModifyPT {
                power: OLIPHAUNT_POWER_BONUS,
                toughness: 0,
            },
            duration: Duration::UntilEndOfTurn,
        }
        .into(),
        ExtendedEffect::Continuous {
            target,
            layer: Layer::Ability,
            modification: Modification::AddKeyword(Keyword::Trample),
            duration: Duration::UntilEndOfTurn,
        }
        .into(),
    ]);
    let attacks = triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        pump,
        "Whenever this creature attacks, another target creature you control gets +2/+0 and gains trample until end of turn.",
    );
    let mut abilities = landcycling(MOUNTAIN, cost(&[M1]));
    abilities.triggered = on_battlefield(vec![attacks]);
    CardDefinition {
        rules_text: OLIPHAUNT_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Trample, ONE)]),
        abilities,
        ..vanilla(
            "Oliphaunt",
            OLIPHAUNT_ID,
            cost(&[M5, R]),
            &[Color::Red],
            6,
            4,
            &["Elephant"],
        )
    }
}

fn seasoned_cryomancer() -> CardDefinition {
    let etb = enters(
        Effect::Sequence(vec![
            draw(TWO),
            LivingEndEffect::DiscardThenStun { count: TWO }.into(),
        ]),
        "When this creature enters, draw two cards, then discard two cards. When you discard one or more nonland cards this way, tap up to that many target creatures and put a stun counter on each of them.",
    );
    let from_graveyard = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M3, U, U])), AbilityCost::ExileSelf],
        draw(TWO),
    );
    CardDefinition {
        rules_text: SEASONED_CRYOMANCER_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![etb]),
            activated: HashMap::from([(ZoneType::Graveyard, vec![from_graveyard])]),
            ..Default::default()
        },
        ..vanilla(
            "Seasoned Cryomancer",
            SEASONED_CRYOMANCER_ID,
            cost(&[M1, U, U]),
            &[Color::Blue],
            2,
            2,
            &["Human", "Wizard"],
        )
    }
}

fn striped_riverwinder() -> CardDefinition {
    CardDefinition {
        rules_text: STRIPED_RIVERWINDER_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Hexproof, ONE)]),
        abilities: cycling(AbilityCost::Mana(cost(&[U])), draw(ONE)),
        ..vanilla(
            "Striped Riverwinder",
            STRIPED_RIVERWINDER_ID,
            cost(&[M6, U]),
            &[Color::Blue],
            5,
            5,
            &["Serpent"],
        )
    }
}

fn waker_of_waves() -> CardDefinition {
    let opponents_creatures = AffectedFilter {
        controller: ControllerFilter::Opponent,
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![],
        exclude_source: false,
    };
    let weaker = StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Filter(opponents_creatures),
        modification: Modification::ModifyPT {
            power: WAKER_POWER_PENALTY,
            toughness: 0,
        },
        condition: None,
    }
    .into();
    let look = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M1, U])), AbilityCost::DiscardSelf],
        LivingEndEffect::LookOneToHandRestToGraveyard { count: WAKER_LOOK }.into(),
    );
    CardDefinition {
        rules_text: WAKER_OF_WAVES_TEXT.into(),
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Hand, vec![look])]),
            ..statics(vec![weaker])
        },
        ..vanilla(
            "Waker of Waves",
            WAKER_OF_WAVES_ID,
            cost(&[M5, U, U]),
            &[Color::Blue],
            7,
            7,
            &["Whale"],
        )
    }
}

fn wistfulness() -> CardDefinition {
    let artifact_or_enchantment = restricted(
        TargetKind::Permanent,
        ControllerFilter::Opponent,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Artifact),
            card_type(CardType::Enchantment),
        ]))],
    );
    let exile = enters(
        LivingEndEffect::IfColorSpentAtLeast {
            color: Color::Green,
            amount: WISTFULNESS_MANA_OF_A_COLOR,
            effect: Box::new(Effect::Exile {
                target: chosen(FIRST_TARGET, vec![artifact_or_enchantment]),
            }),
        }
        .into(),
        "When this creature enters, if {G}{G} was spent to cast it, exile target artifact or enchantment an opponent controls.",
    );
    let loot = enters(
        LivingEndEffect::IfColorSpentAtLeast {
            color: Color::Blue,
            amount: WISTFULNESS_MANA_OF_A_COLOR,
            effect: Box::new(Effect::Sequence(vec![
                draw(TWO),
                Effect::Discard {
                    count: Value::Constant(ONE),
                    player: PlayerSpec::Controller,
                },
            ])),
        }
        .into(),
        "When this creature enters, if {U}{U} was spent to cast it, draw two cards, then discard a card.",
    );
    CardDefinition {
        rules_text: WISTFULNESS_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile, loot]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::evoke(ManaCost {
                symbols: vec![hybrid_green_blue(), hybrid_green_blue()],
            })],
            ..Default::default()
        },
        ..vanilla(
            "Wistfulness",
            WISTFULNESS_ID,
            ManaCost {
                symbols: vec![
                    ManaSymbol::Generic(3),
                    hybrid_green_blue(),
                    hybrid_green_blue(),
                ],
            },
            &[Color::Green, Color::Blue],
            6,
            5,
            &ELEMENTAL_INCARNATION,
        )
    }
}

/// CR 109.2: the rule names permanents, so a card in a hand keeps its
/// abilities, such as cycling.
fn clarion_conqueror() -> CardDefinition {
    let rules = [
        CardType::Artifact,
        CardType::Creature,
        CardType::Planeswalker,
    ]
    .into_iter()
    .map(|card_type| {
        RuleAbility::CantActivateAbilities {
            controller: ControllerFilter::Any,
            card_types: vec![card_type],
            except_mana_abilities: false,
        }
        .into()
    })
    .collect();
    CardDefinition {
        rules_text: CLARION_CONQUEROR_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: statics(rules),
        ..vanilla(
            "Clarion Conqueror",
            CLARION_CONQUEROR_ID,
            cost(&[M2, W]),
            &[Color::White],
            3,
            3,
            &["Dragon"],
        )
    }
}
