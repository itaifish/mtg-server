use super::super::builders::{
    artifact, card, cost, enters, on_battlefield, FIRST_TARGET, G, M1, M2, M3,
};
use super::texts::*;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{RampRule, RuleAbility};
use crate::game::effect::extended::{ExtendedEffect, ObjectRef};
use crate::game::effect::ramp::{LandDropFollowUp, RampEffect};
use crate::game::effect::{Effect, LibraryFilter, PlayerSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const CAVE_LIFE: u32 = 4;
const ISLAND: &str = "Island";
const SPELUNKING_TRIGGER: &str = "When this enchantment enters, draw a card, then you may put a land card from your hand onto the battlefield. If you put a Cave onto the battlefield this way, you gain 4 life.";
const AMULET_TRIGGER: &str = "Whenever a permanent you control enters tapped, untap it.";
const GENESIS_TRIGGER: &str = "When Genesis Device enters, search your library for a basic land card or Planet card, put it onto the battlefield tapped, then shuffle.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        spelunking(),
        amulet_of_vigor(),
        genesis_device(),
        relic_of_progenitus(),
        choke(),
    ]
}

fn draw_one() -> Effect {
    Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    }
}

fn spelunking() -> CardDefinition {
    let arrival = enters(
        Effect::Sequence(vec![
            draw_one(),
            RampEffect::PutLandFromHand {
                tapped: false,
                follow_up: LandDropFollowUp::GainLifeIfCave(CAVE_LIFE),
            }
            .into(),
        ]),
        SPELUNKING_TRIGGER,
    );
    let untapped: StaticAbility = RuleAbility::Ramp(RampRule::LandsYouControlEnterUntapped).into();
    CardDefinition {
        colors: vec![Color::Green],
        rules_text: SPELUNKING_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![arrival]),
            static_abilities: on_battlefield(vec![untapped]),
            ..Default::default()
        },
        ..card(
            CardType::Enchantment,
            "Spelunking",
            SPELUNKING_ID,
            cost(&[M2, G]),
        )
    }
}

fn amulet_of_vigor() -> CardDefinition {
    let untap = TriggeredAbility {
        trigger: TriggerEvent::EntersTapped,
        filters: vec![TriggerFilter::ControlledBy(TriggerPlayerRef::You)],
        effect: RampEffect::UntapObject {
            object: ObjectRef::EventObject,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: AMULET_TRIGGER.into(),
    };
    CardDefinition {
        rules_text: AMULET_OF_VIGOR_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![untap]),
            ..Default::default()
        },
        ..artifact("Amulet of Vigor", AMULET_OF_VIGOR_ID, cost(&[M1]))
    }
}

/// No registered card is a Planet, so the search finds basic lands.
fn genesis_device() -> CardDefinition {
    let basic_land = enters(
        Effect::SearchLibrary {
            filter: LibraryFilter {
                card_types: vec![CardType::Land],
                basic: true,
                ..Default::default()
            },
            destination: ZoneType::Battlefield,
            count: ONE,
            reveal: false,
            tapped: true,
            shuffle: true,
        },
        GENESIS_TRIGGER,
    );
    let reshape = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M3, G, G])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        RampEffect::SacrificeLandsThenSearch.into(),
    )
    .only_as_sorcery();
    CardDefinition {
        colors: vec![Color::Green],
        supertypes: vec![Supertype::Legendary],
        rules_text: GENESIS_DEVICE_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![reshape]),
            triggered: on_battlefield(vec![basic_land]),
            ..Default::default()
        },
        ..artifact("Genesis Device", GENESIS_DEVICE_ID, cost(&[M2, G]))
    }
}

fn relic_of_progenitus() -> CardDefinition {
    let exile_one = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        RampEffect::PlayerExilesGraveyardCard {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    );
    let exile_all = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M1])), AbilityCost::ExileSelf],
        Effect::Sequence(vec![
            ExtendedEffect::ExileGraveyard {
                player: PlayerSpec::Each,
            }
            .into(),
            draw_one(),
        ]),
    );
    CardDefinition {
        rules_text: RELIC_OF_PROGENITUS_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![exile_one, exile_all]),
            ..Default::default()
        },
        ..artifact("Relic of Progenitus", RELIC_OF_PROGENITUS_ID, cost(&[M1]))
    }
}

fn choke() -> CardDefinition {
    let islands: StaticAbility = RuleAbility::Ramp(RampRule::DontUntap {
        subtype: ISLAND.into(),
    })
    .into();
    CardDefinition {
        colors: vec![Color::Green],
        rules_text: CHOKE_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![islands]),
            ..Default::default()
        },
        ..card(CardType::Enchantment, "Choke", CHOKE_ID, cost(&[M2, G]))
    }
}
