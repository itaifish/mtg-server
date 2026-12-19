use super::super::builders::{
    artifact, charge, chosen, cost, enters_with, on_battlefield, statics, triggered, FIRST_TARGET,
    M0, M1, M2, X,
};
use super::metalcraft;
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, Supertype};
use crate::game::continuous::RuleAbility;
use crate::game::effect::extended::{ExtendedEffect, ExtendedValue, ObjectRef};
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::zone::ZoneType;

const CLAWS_LIFE: u32 = 1;
/// Damping Sphere: {1} more for each other spell.
const SPHERE_TAX: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        mishras_bauble(),
        engineered_explosives(),
        claws_of_gix(),
        welding_jar(),
        mox_opal(),
        pithing_needle(),
        vexing_bauble(),
        damping_sphere(),
    ]
}

fn draw_one() -> Effect {
    Effect::DrawCards {
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn activated(abilities: Vec<ActivatedAbility>) -> Abilities {
    Abilities {
        activated: on_battlefield(abilities),
        ..Default::default()
    }
}

fn mishras_bauble() -> CardDefinition {
    let draw_next_upkeep = ExtendedEffect::DelayedTrigger {
        trigger: TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        filters: vec![],
        effect: draw_one(),
        description: "Draw a card at the beginning of the next turn's upkeep.".into(),
    };
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        Effect::Sequence(vec![
            ExtendedEffect::LookAtTopOfLibrary {
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            }
            .into(),
            draw_next_upkeep.into(),
        ]),
    );
    CardDefinition {
        rules_text: "{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep.".into(),
        abilities: activated(vec![ability]),
        ..artifact(
            "Mishra's Bauble",
            "63afc3d1-7653-476e-838f-fc18d4a62a21",
            cost(&[M0]),
        )
    }
}

/// CR 702.44a: sunburst on a noncreature permanent counts charge counters.
fn engineered_explosives() -> CardDefinition {
    let sunburst = enters_with(charge(), Value::Extended(ExtendedValue::ColorsOfManaSpent));
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2])), AbilityCost::SacrificeSelf],
        ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { counter: charge() }.into(),
    );
    CardDefinition {
        rules_text: "Sunburst (This artifact enters with a charge counter on it for each color of mana spent to cast it.)\n{2}, Sacrifice this artifact: Destroy each nonland permanent with mana value equal to the number of charge counters on this artifact.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            static_abilities: on_battlefield(vec![sunburst]),
            ..Default::default()
        },
        ..artifact(
            "Engineered Explosives",
            "95fd897e-9086-42c4-8e0d-61bb02333c5f",
            cost(&[X]),
        )
    }
}

fn claws_of_gix() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M1])),
            AbilityCost::Sacrifice {
                count: 1,
                filters: vec![],
            },
        ],
        Effect::GainLife {
            amount: Value::Constant(CLAWS_LIFE),
            player: PlayerSpec::Controller,
        },
    );
    CardDefinition {
        rules_text: "{1}, Sacrifice a permanent: You gain 1 life.".into(),
        abilities: activated(vec![ability]),
        ..artifact(
            "Claws of Gix",
            "c4d384d7-f294-4b2d-9971-a4689c150255",
            cost(&[M0]),
        )
    }
}

fn welding_jar() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::SacrificeSelf],
        ExtendedEffect::Regenerate {
            target: chosen(FIRST_TARGET, vec![TargetKind::Artifact]),
        }
        .into(),
    );
    CardDefinition {
        rules_text: "Sacrifice this artifact: Regenerate target artifact.".into(),
        abilities: activated(vec![ability]),
        ..artifact(
            "Welding Jar",
            "e4a6c421-bef1-4360-a2dc-ae9c61d86b2f",
            cost(&[M0]),
        )
    }
}

fn mox_opal() -> CardDefinition {
    let abilities = ActivatedAbility::mana_of_any_color(&[AbilityCost::TapSelf])
        .into_iter()
        .map(|ability| ability.only_if(metalcraft()))
        .collect();
    CardDefinition {
        rules_text: "Metalcraft — {T}: Add one mana of any color. Activate only if you control three or more artifacts.".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: activated(abilities),
        ..artifact(
            "Mox Opal",
            "de2440de-e948-4811-903c-0bbe376ff64d",
            cost(&[M0]),
        )
    }
}

fn pithing_needle() -> CardDefinition {
    // CR 614.1c: "As this artifact enters" is a replacement effect.
    let choose_name = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::ChooseCardName,
        is_self_replacement: true,
    };
    let silence = RuleAbility::CantActivateNamedAbilities {
        except_mana_abilities: true,
    };
    CardDefinition {
        rules_text: "As this artifact enters, choose a card name.\nActivated abilities of sources with the chosen name can't be activated unless they're mana abilities.".into(),
        abilities: statics(vec![choose_name, silence.into()]),
        ..artifact(
            "Pithing Needle",
            "a188fe7e-68de-4c7c-806c-bfe8fc7b44bf",
            cost(&[M1]),
        )
    }
}

fn vexing_bauble() -> CardDefinition {
    let counter_free_spells = triggered(
        TriggerEvent::SpellCast,
        vec![TriggerFilter::NoManaSpent],
        ExtendedEffect::CounterSpell {
            spell: ObjectRef::EventObject,
        }
        .into(),
        "Whenever a player casts a spell, if no mana was spent to cast it, counter that spell.",
    );
    let draw = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M1])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        draw_one(),
    );
    CardDefinition {
        rules_text: "Whenever a player casts a spell, if no mana was spent to cast it, counter that spell.\n{1}, {T}, Sacrifice this artifact: Draw a card.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![draw]),
            triggered: on_battlefield(vec![counter_free_spells]),
            ..Default::default()
        },
        ..artifact(
            "Vexing Bauble",
            "4514777d-0589-4631-978b-ff244167c176",
            cost(&[M1]),
        )
    }
}

fn damping_sphere() -> CardDefinition {
    let rules: Vec<StaticAbility> = vec![
        RuleAbility::LandManaBecomesOneColorless.into(),
        RuleAbility::SpellsCostMorePerSpellThisTurn { amount: SPHERE_TAX }.into(),
    ];
    CardDefinition {
        rules_text: "If a land is tapped for two or more mana, it produces {C} instead of any other type and amount.\nEach spell a player casts costs {1} more to cast for each other spell that player has cast this turn.".into(),
        abilities: statics(rules),
        ..artifact(
            "Damping Sphere",
            "fd50d76c-7654-47b9-a5b6-d075874e4357",
            cost(&[M2]),
        )
    }
}
