use std::collections::{BTreeMap, HashMap};

use super::super::builders::{
    card_type, chosen, cost, enters, filter, not, on_battlefield, restricted, triggered, vanilla,
    FIRST_TARGET, M1, M2, M4, U, W, X,
};
use super::lands::{land_face, with_land_face, LandEntry};
use super::texts::{
    HYDROELECTRIC_LABORATORY_TEXT, HYDROELECTRIC_SPECIMEN_ID, HYDROELECTRIC_SPECIMEN_TEXT,
    TAMESHI_ID, TAMESHI_TEXT, THUNDERTRAP_TRAINER_ID, THUNDERTRAP_TRAINER_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AdditionalCost, CastingRules};
use crate::game::effect::belcher::BelcherEffect;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::zone::ZoneType;

const TRAINER_POWER: i32 = 1;
const TRAINER_TOUGHNESS: i32 = 2;
const TRAINER_LOOK: u32 = 4;
const OFFSPRING: &str = "Offspring";
const SPECIMEN_POWER: i32 = 1;
const SPECIMEN_TOUGHNESS: i32 = 4;
const TAMESHI_POWER: i32 = 2;
const TAMESHI_TOUGHNESS: i32 = 3;
const ONE_CARD: u32 = 1;
const KEYWORD_INSTANCE: u32 = 1;
const TRAINER_TRIGGER: &str = "When this creature enters, look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.";
const OFFSPRING_TRIGGER: &str =
    "When this creature enters, if its offspring cost was paid, create a 1/1 token copy of it.";
const SPECIMEN_TRIGGER: &str = "When this creature enters, you may change the target of target instant or sorcery spell with a single target to this creature.";
const SPECIMEN_MAY: &str = "Change the target of that spell to this creature";
const TAMESHI_TRIGGER: &str =
    "Whenever one or more noncreature permanents are returned to hand, draw a card.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![thundertrap_trainer(), hydroelectric_specimen(), tameshi()]
}

/// CR 702.175a: offspring is an optional additional cost, and a creature
/// whose offspring cost was paid creates a 1/1 token copy of itself as it
/// enters.
fn thundertrap_trainer() -> CardDefinition {
    let look = enters(
        ControlEffect::LookAtTopMayTake {
            count: TRAINER_LOOK,
            filters: vec![
                not(card_type(CardType::Creature)),
                not(card_type(CardType::Land)),
            ],
        }
        .into(),
        TRAINER_TRIGGER,
    );
    let mut offspring = enters(BelcherEffect::OffspringCopy.into(), OFFSPRING_TRIGGER);
    offspring.filters.push(TriggerFilter::OptionalCostPaid);
    CardDefinition {
        rules_text: THUNDERTRAP_TRAINER_TEXT.into(),
        casting: CastingRules {
            additional_costs: vec![AdditionalCost {
                label: OFFSPRING.into(),
                optional: true,
                mana: Some(cost(&[M4])),
                components: vec![],
            }],
            ..Default::default()
        },
        abilities: Abilities {
            triggered: on_battlefield(vec![offspring, look]),
            ..Default::default()
        },
        ..vanilla(
            "Thundertrap Trainer",
            THUNDERTRAP_TRAINER_ID,
            cost(&[M1, U]),
            &[Color::Blue],
            TRAINER_POWER,
            TRAINER_TOUGHNESS,
            &["Otter", "Wizard"],
        )
    }
}

fn hydroelectric_specimen() -> CardDefinition {
    let instant_or_sorcery = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Instant),
            card_type(CardType::Sorcery),
        ]))],
    );
    let retarget = enters(
        ExtendedEffect::May {
            effect: BelcherEffect::RetargetToSource {
                spell: chosen(FIRST_TARGET, vec![instant_or_sorcery]),
            }
            .into(),
            description: SPECIMEN_MAY.into(),
        }
        .into(),
        SPECIMEN_TRIGGER,
    );
    let front = CardDefinition {
        rules_text: HYDROELECTRIC_SPECIMEN_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flash, KEYWORD_INSTANCE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![retarget]),
            ..Default::default()
        },
        ..vanilla(
            "Hydroelectric Specimen",
            HYDROELECTRIC_SPECIMEN_ID,
            cost(&[M2, U]),
            &[Color::Blue],
            SPECIMEN_POWER,
            SPECIMEN_TOUGHNESS,
            &["Weird"],
        )
    };
    let back = land_face(
        "Hydroelectric Laboratory",
        HYDROELECTRIC_SPECIMEN_ID,
        HYDROELECTRIC_LABORATORY_TEXT,
        LandEntry::PayLifeOrTapped,
        &[ManaType::Blue],
    );
    with_land_face(front, back)
}

/// CR 603.10a: a land returned to its owner's hand is a noncreature
/// permanent as it leaves, even when its card is a creature card in the
/// hand.
fn tameshi() -> CardDefinition {
    let draw = triggered(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Hand,
        },
        vec![
            TriggerFilter::LeftBattlefieldAsNoncreature,
            TriggerFilter::OncePerTurn,
        ],
        Effect::DrawCards {
            count: Value::Constant(ONE_CARD),
            player: PlayerSpec::Controller,
        },
        TAMESHI_TRIGGER,
    );
    let artifact_or_enchantment_card = restricted(
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![
            filter(ExtendedFilter::AnyOf(vec![
                card_type(CardType::Artifact),
                card_type(CardType::Enchantment),
            ])),
            filter(ExtendedFilter::ManaValueAtMostX),
        ],
    );
    let reanimate = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[X, W])),
            AbilityCost::ReturnLandToHand,
        ],
        BelcherEffect::ReturnIfManaValueAtMostX {
            target: chosen(FIRST_TARGET, vec![artifact_or_enchantment_card]),
        }
        .into(),
    )
    .only_as_sorcery();
    CardDefinition {
        rules_text: TAMESHI_TEXT.into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Battlefield, vec![reanimate])]),
            triggered: on_battlefield(vec![draw]),
            ..Default::default()
        },
        ..vanilla(
            "Tameshi, Reality Architect",
            TAMESHI_ID,
            cost(&[M2, U]),
            &[Color::Blue],
            TAMESHI_POWER,
            TAMESHI_TOUGHNESS,
            &["Moonfolk", "Wizard"],
        )
    }
}
