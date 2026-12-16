use super::super::builders::{
    cost, instant, on_battlefield, sorcery, FIRST_TARGET, M1, M2, M3, M4, R, W, X,
};
use super::super::creatures::not;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AdditionalCost, CastingRules};
use crate::game::continuous::RuleAbility;
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedValue, ObjectRef};
use crate::game::effect::{Effect, Filter, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

use super::{card, chosen, restricted, statics, CHARGE};

const TRINISPHERE_MINIMUM: u32 = 3;
const HIGH_NOON_SPELLS_PER_TURN: u32 = 1;
const HIGH_NOON_DAMAGE: u32 = 5;

pub(super) fn chalice_of_the_void() -> CardDefinition {
    let charge = || CounterType::Named(CHARGE.into());
    let enters_with_x_counters = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersWithValue {
            counter: charge(),
            count: Value::X,
        },
        is_self_replacement: true,
    };
    let counter_spell = TriggeredAbility {
        trigger: TriggerEvent::SpellCast,
        filters: vec![TriggerFilter::SpellManaValueEqualsSourceCounters(charge())],
        effect: ExtendedEffect::CounterSpell {
            spell: ObjectRef::EventObject,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: "Whenever a player casts a spell with mana value equal to the number of \
                      charge counters on this artifact, counter that spell."
            .into(),
    };
    CardDefinition {
        rules_text: "This artifact enters with X charge counters on it.\nWhenever a player \
                     casts a spell with mana value equal to the number of charge counters on \
                     this artifact, counter that spell."
            .into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![counter_spell]),
            static_abilities: on_battlefield(vec![enters_with_x_counters]),
            ..Default::default()
        },
        ..card(
            CardType::Artifact,
            "Chalice of the Void",
            "74027ba4-a6ba-4696-baf1-60ef0b27ee0a",
            cost(&[X, X]),
            &[],
        )
    }
}

pub(super) fn trinisphere() -> CardDefinition {
    let floor: StaticAbility = RuleAbility::SpellCostFloor {
        minimum: TRINISPHERE_MINIMUM,
        while_untapped: true,
    }
    .into();
    CardDefinition {
        rules_text: "As long as this artifact is untapped, each spell that would cost less than \
                     three mana to cast costs three mana to cast."
            .into(),
        abilities: statics(vec![floor]),
        ..card(
            CardType::Artifact,
            "Trinisphere",
            "69d994f2-b8f6-425f-9655-977c2144d40c",
            cost(&[M3]),
            &[],
        )
    }
}

/// CR 614.1a: "If a card or token would be put into a graveyard from
/// anywhere, exile it instead."
pub(super) fn rest_in_peace() -> CardDefinition {
    let exile_instead = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Graveyard,
        },
        filters: vec![],
        modification: EventModification::RedirectToZone(ZoneType::Exile),
        is_self_replacement: false,
    };
    let exile_graveyards = TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: ExtendedEffect::ExileGraveyard {
            player: PlayerSpec::Each,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: "When this enchantment enters, exile all graveyards.".into(),
    };
    CardDefinition {
        rules_text: "When this enchantment enters, exile all graveyards.\nIf a card or token \
                     would be put into a graveyard from anywhere, exile it instead."
            .into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile_graveyards]),
            static_abilities: on_battlefield(vec![exile_instead]),
            ..Default::default()
        },
        ..card(
            CardType::Enchantment,
            "Rest in Peace",
            "087f9ad7-e74f-40e2-8102-1ed2925d0418",
            cost(&[M1, W]),
            &[Color::White],
        )
    }
}

pub(super) fn celestial_purge() -> CardDefinition {
    let permanent_of = |color| restricted(TargetKind::Permanent, vec![Filter::HasColor(color)]);
    CardDefinition {
        rules_text: "Exile target black or red permanent.".into(),
        ..instant(
            "Celestial Purge",
            "ec1f6188-2516-46ac-8a03-7b7285b23a62",
            cost(&[M1, W]),
            &[Color::White],
            Effect::Exile {
                target: chosen(
                    FIRST_TARGET,
                    vec![permanent_of(Color::Black), permanent_of(Color::Red)],
                ),
            },
        )
    }
}

/// CR 702.146a: converge counts the colors of mana spent to cast the spell.
pub(super) fn prismatic_ending() -> CardDefinition {
    let nonland_permanent = restricted(
        TargetKind::Permanent,
        vec![not(ExtendedFilter::CardType(CardType::Land))],
    );
    CardDefinition {
        rules_text:
            "Converge \u{2014} Exile target nonland permanent if its mana value is less than \
                     or equal to the number of colors of mana spent to cast this spell."
                .into(),
        ..sorcery(
            "Prismatic Ending",
            "2cb98ca9-d7bb-416b-a17e-ee5f8e4d78f2",
            cost(&[X, W]),
            &[Color::White],
            ExtendedEffect::ExileIfManaValueAtMost {
                target: chosen(FIRST_TARGET, vec![nonland_permanent]),
                limit: Value::Extended(ExtendedValue::ColorsOfManaSpent),
            }
            .into(),
        )
    }
}

pub(super) fn orims_chant() -> CardDefinition {
    CardDefinition {
        rules_text: "Kicker {W} (You may pay an additional {W} as you cast this spell.)\nTarget player can't cast spells this turn. If this spell was \
                     kicked, creatures can't attack this turn."
            .into(),
        casting: CastingRules {
            additional_costs: vec![AdditionalCost::kicker(cost(&[W]))],
            ..Default::default()
        },
        ..instant(
            "Orim's Chant",
            "26d3a818-7faf-443a-a6bd-9773edaedf17",
            cost(&[W]),
            &[Color::White],
            Effect::Sequence(vec![
                ExtendedEffect::PlayerCantCastSpells {
                    player: PlayerSpec::TargetPlayer(FIRST_TARGET),
                }
                .into(),
                ExtendedEffect::IfKicked {
                    then: ExtendedEffect::CreaturesCantAttack.into(),
                    otherwise: None,
                }
                .into(),
            ]),
        )
    }
}

pub(super) fn high_noon() -> CardDefinition {
    let one_spell_each_turn: StaticAbility =
        RuleAbility::MaxSpellsPerTurn(HIGH_NOON_SPELLS_PER_TURN).into();
    let ping = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M4, R])),
            AbilityCost::SacrificeSelf,
        ],
        Effect::DealDamage {
            amount: Value::Constant(HIGH_NOON_DAMAGE),
            target: TargetSpec::Chosen {
                index: FIRST_TARGET,
                valid_kinds: vec![
                    TargetKind::Player,
                    TargetKind::Creature,
                    TargetKind::Planeswalker,
                ],
            },
        },
    );
    CardDefinition {
        rules_text: "Each player can't cast more than one spell each turn.\n{4}{R}, Sacrifice \
                     this enchantment: It deals 5 damage to any target."
            .into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ping]),
            static_abilities: on_battlefield(vec![one_spell_each_turn]),
            ..Default::default()
        },
        ..card(
            CardType::Enchantment,
            "High Noon",
            "3c8cbf0f-0288-4b5e-bd4f-0f208670b6b5",
            cost(&[M1, W]),
            &[Color::White],
        )
    }
}

pub(super) fn torpor_orb() -> CardDefinition {
    let silence: StaticAbility = RuleAbility::CreaturesEnteringDontTrigger.into();
    CardDefinition {
        rules_text: "Creatures entering don't cause abilities to trigger.".into(),
        abilities: statics(vec![silence]),
        ..card(
            CardType::Artifact,
            "Torpor Orb",
            "97326cad-b13c-4e52-82ce-850a39e5ff08",
            cost(&[M2]),
            &[],
        )
    }
}
