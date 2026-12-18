use super::super::builders::{cost, on_battlefield, FIRST_TARGET, M0, M1, M2, M3};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{Duration, Layer, Modification, RuleAbility};
use crate::game::effect::extended::{ExtendedEffect, ExtendedTargetKind};
use crate::game::effect::{Effect, PlayerSpec, TargetKind};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::zone::ZoneType;

use super::super::builders::{artifact, chosen, statics};

pub(super) fn disruptor_flute() -> CardDefinition {
    // CR 614.1c: "As this artifact enters" is a replacement effect.
    let choose_name = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::ChooseCardName,
        is_self_replacement: true,
    };
    let cost_more = RuleAbility::NamedSpellsCostMore { amount: 3 };
    let silence = RuleAbility::CantActivateNamedAbilities {
        except_mana_abilities: true,
    };
    CardDefinition {
        rules_text: "Flash\nAs this artifact enters, choose a card name.\nSpells with the chosen name cost {3} more to cast.\nActivated abilities of sources with the chosen name can't be activated unless they're mana abilities.".into(),
        keywords: [(Keyword::Flash, 1)].into_iter().collect(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![
                choose_name,
                cost_more.into(),
                silence.into(),
            ]),
            ..Default::default()
        },
        ..artifact(
            "Disruptor Flute",
            "d6c46906-1339-4440-8cd0-2bb9890d4975",
            cost(&[M2]),
        )
    }
}

pub(super) fn grafdiggers_cage() -> CardDefinition {
    let no_entry = RuleAbility::CantEnterFrom {
        card_types: vec![CardType::Creature],
        zones: vec![ZoneType::Graveyard, ZoneType::Library],
    };
    let no_cast = RuleAbility::CantCastFrom(vec![ZoneType::Graveyard, ZoneType::Library]);
    CardDefinition {
        rules_text: "Creature cards in graveyards and libraries can't enter the battlefield.\nPlayers can't cast spells from graveyards or libraries.".into(),
        abilities: statics(vec![no_entry.into(), no_cast.into()]),
        ..artifact(
            "Grafdigger's Cage",
            "753cb2b2-24ce-484f-a2d0-be6fd2c67ebd",
            cost(&[M1]),
        )
    }
}

pub(super) fn liquimetal_coating() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        ExtendedEffect::Continuous {
            target: chosen(FIRST_TARGET, vec![TargetKind::Permanent]),
            layer: Layer::Type,
            modification: Modification::AddTypes {
                card_types: vec![CardType::Artifact],
                subtypes: vec![],
                supertypes: vec![],
            },
            duration: Duration::UntilEndOfTurn,
        }
        .into(),
    );
    CardDefinition {
        rules_text: "{T}: Target permanent becomes an artifact in addition to its other types until end of turn.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "Liquimetal Coating",
            "f4bdc551-c2eb-4a34-a3e3-b4a017c925af",
            cost(&[M2]),
        )
    }
}

pub(super) fn ensnaring_bridge() -> CardDefinition {
    let rule: StaticAbility = RuleAbility::CantAttackIfPowerGreaterThanControllersHand.into();
    CardDefinition {
        rules_text:
            "Creatures with power greater than the number of cards in your hand can't attack."
                .into(),
        abilities: statics(vec![rule]),
        ..artifact(
            "Ensnaring Bridge",
            "dade5835-ccaf-45e3-b9a3-46017e0384b3",
            cost(&[M3]),
        )
    }
}

pub(super) fn the_stone_brain() -> CardDefinition {
    let effect: Effect = Effect::Sequence(vec![
        ExtendedEffect::DeclareTarget {
            index: FIRST_TARGET,
            kinds: vec![TargetKind::Extended(ExtendedTargetKind::Opponent)],
        }
        .into(),
        ExtendedEffect::ExileNamedCards {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    ]);
    let ability = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M2])),
            AbilityCost::TapSelf,
            AbilityCost::ExileSelf,
        ],
        effect,
    )
    .only_as_sorcery();
    CardDefinition {
        rules_text: "{2}, {T}, Exile The Stone Brain: Choose a card name. Search target opponent's graveyard, hand, and library for up to four cards with that name and exile them. That player shuffles, then draws a card for each card exiled from their hand this way. Activate only as a sorcery.".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "The Stone Brain",
            "b28dcb41-5e47-4719-892f-da009a5d50b4",
            cost(&[M2]),
        )
    }
}

pub(super) fn tormods_crypt() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        ExtendedEffect::ExileGraveyard {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    );
    CardDefinition {
        rules_text: "{T}, Sacrifice this artifact: Exile target player's graveyard.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "Tormod's Crypt",
            "1573f7f9-672c-421a-b1ac-3d0d8aea59ca",
            cost(&[M0]),
        )
    }
}
