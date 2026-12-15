use super::builders::{
    cost, instant, on_battlefield, sorcery, subtypes, FIRST_TARGET, M1, M2, M3, M4, R, W,
};
use super::creatures::{eldrazi_spawn, filter, not, C};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility, MOUNTAIN,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AdditionalCost, CastingRules, Mode, ModeEffect, Modes, TargetLimit};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, RuleAbility, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{
    ExtendedEffect, ExtendedFilter, ExtendedTargetKind, ExtendedValue, ObjectRef,
};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, TokenSource,
    Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::zone::ZoneType;

const X: ManaSymbol = ManaSymbol::X;
const M7: ManaSymbol = ManaSymbol::Generic(7);
const PHYREXIAN_BLACK: ManaSymbol = ManaSymbol::Phyrexian(Color::Black);

pub(super) const CHARGE: &str = "charge";
const ELDRAZI: &str = "Eldrazi";
const GALVANIC_ENERGY: u32 = 3;
const THRABEN_DAMAGE_PER_CREATURE: u32 = 2;
const DISMEMBER_CHANGE: i32 = -5;
const TRINISPHERE_MINIMUM: u32 = 3;
const HIGH_NOON_SPELLS_PER_TURN: u32 = 1;
const HIGH_NOON_DAMAGE: u32 = 5;
const KOZILEKS_COMMAND_MODES: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        blood_moon(),
        galvanic_discharge(),
        thraben_charm(),
        chalice_of_the_void(),
        trinisphere(),
        dismember(),
        all_is_dust(),
        kozileks_command(),
        rest_in_peace(),
        celestial_purge(),
        prismatic_ending(),
        orims_chant(),
        high_noon(),
        torpor_orb(),
    ]
}

fn card(
    card_type: CardType,
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        colors: colors.to_vec(),
        card_types: vec![card_type],
        ..Default::default()
    }
}

fn chosen(index: usize, kinds: Vec<TargetKind>) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: kinds,
    }
}

fn restricted(kind: TargetKind, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller: ControllerFilter::Any,
        filters,
    })
}

fn mode(label: &str, effect: Effect) -> Mode {
    Mode {
        label: label.into(),
        effect: ModeEffect::Fixed(effect),
    }
}

fn statics(abilities: Vec<StaticAbility>) -> Abilities {
    Abilities {
        static_abilities: on_battlefield(abilities),
        ..Default::default()
    }
}

/// CR 305.7: nonbasic lands lose their land types and the abilities of
/// their rules text, and are Mountains.
fn blood_moon() -> CardDefinition {
    let nonbasic_lands = AffectedFilter {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Land],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![Supertype::Basic],
        exclude_source: false,
    };
    let are_mountains: StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(nonbasic_lands),
        modification: Modification::SetLandTypes(subtypes(&[MOUNTAIN])),
        condition: None,
    }
    .into();
    CardDefinition {
        rules_text: "Nonbasic lands are Mountains.".into(),
        abilities: statics(vec![are_mountains]),
        ..card(
            CardType::Enchantment,
            "Blood Moon",
            "94fac5fe-97d5-4c12-a80c-8efff9d853ae",
            cost(&[M2, R]),
            &[Color::Red],
        )
    }
}

fn galvanic_discharge() -> CardDefinition {
    let damage = Effect::DealDamage {
        amount: Value::XValue,
        target: chosen(
            FIRST_TARGET,
            vec![TargetKind::Creature, TargetKind::Planeswalker],
        ),
    };
    CardDefinition {
        rules_text: "Choose target creature or planeswalker. You get {E}{E}{E}, then you may \
                     pay any amount of {E}. Galvanic Discharge deals that much damage to that \
                     permanent."
            .into(),
        ..instant(
            "Galvanic Discharge",
            "ef0f06f1-3991-4897-bf62-d4cab7ec79a0",
            cost(&[R]),
            &[Color::Red],
            Effect::Sequence(vec![
                Effect::GainEnergy {
                    amount: Value::Constant(GALVANIC_ENERGY),
                    player: PlayerSpec::Controller,
                },
                ExtendedEffect::PayAnyAmountOfEnergy { then: damage }.into(),
            ]),
        )
    }
}

fn thraben_charm() -> CardDefinition {
    let creatures_you_control = Value::Count(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    });
    let modes = Modes {
        min: 1,
        max: 1,
        options: vec![
            mode(
                "Thraben Charm deals damage equal to twice the number of creatures you control \
                 to target creature.",
                Effect::DealDamage {
                    amount: Value::Extended(ExtendedValue::Times {
                        factor: THRABEN_DAMAGE_PER_CREATURE,
                        value: Box::new(creatures_you_control),
                    }),
                    target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
                },
            ),
            mode(
                "Destroy target enchantment.",
                Effect::Destroy {
                    target: chosen(FIRST_TARGET, vec![TargetKind::Enchantment]),
                },
            ),
            Mode {
                label: "Exile any number of target players' graveyards.".into(),
                effect: ModeEffect::PerTarget {
                    limit: TargetLimit::Any,
                    effect: ExtendedEffect::ExileGraveyard {
                        player: PlayerSpec::TargetPlayer(FIRST_TARGET),
                    }
                    .into(),
                },
            },
        ],
    };
    CardDefinition {
        rules_text:
            "Choose one \u{2014}\n• Thraben Charm deals damage equal to twice the number of \
                     creatures you control to target creature.\n• Destroy target enchantment.\n• \
                     Exile any number of target players' graveyards."
                .into(),
        casting: CastingRules {
            modes: Some(modes),
            ..Default::default()
        },
        ..card(
            CardType::Instant,
            "Thraben Charm",
            "7eccd10d-f224-4467-af25-f2b768993f9f",
            cost(&[M1, W]),
            &[Color::White],
        )
    }
}

fn chalice_of_the_void() -> CardDefinition {
    let charge = || CounterType::Named(CHARGE.into());
    let enters_with_x_counters = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersWithValue {
            counter: charge(),
            count: Value::XValue,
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

fn trinisphere() -> CardDefinition {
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

/// CR 107.4f: each {B/P} is paid with {B} or with 2 life.
fn dismember() -> CardDefinition {
    CardDefinition {
        rules_text: "Target creature gets -5/-5 until end of turn.".into(),
        ..instant(
            "Dismember",
            "fd74f8eb-0253-42dd-8277-186d4934da38",
            cost(&[M1, PHYREXIAN_BLACK, PHYREXIAN_BLACK]),
            &[Color::Black],
            Effect::ModifyPowerToughness {
                target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
                power: DISMEMBER_CHANGE,
                toughness: DISMEMBER_CHANGE,
            },
        )
    }
}

/// CR 308: a kindred card has the creature type Eldrazi without being a
/// creature.
fn kindred_eldrazi(definition: CardDefinition) -> CardDefinition {
    let mut card_types = vec![CardType::Tribal];
    card_types.extend(definition.card_types.iter().copied());
    CardDefinition {
        card_types,
        subtypes: subtypes(&[ELDRAZI]),
        ..definition
    }
}

fn all_is_dust() -> CardDefinition {
    let colored_permanents = Selector::Permanents {
        controller: ControllerFilter::Any,
        filters: vec![filter(ExtendedFilter::Colored)],
    };
    kindred_eldrazi(CardDefinition {
        rules_text: "Each player sacrifices all permanents they control that are one or more \
                     colors."
            .into(),
        ..sorcery(
            "All Is Dust",
            "14693689-d087-43b6-9c3f-63ab0648fc20",
            cost(&[M7]),
            &[],
            ExtendedEffect::Sacrifice {
                target: TargetSpec::Each(colored_permanents),
            }
            .into(),
        )
    })
}

fn kozileks_command() -> CardDefinition {
    let target_player = PlayerSpec::TargetPlayer(FIRST_TARGET);
    let creature_with_small_mana_value = restricted(
        TargetKind::Creature,
        vec![filter(ExtendedFilter::ManaValueAtMostX)],
    );
    let card_in_graveyard = TargetKind::Extended(ExtendedTargetKind::CardInGraveyard);
    let modes = Modes {
        min: KOZILEKS_COMMAND_MODES,
        max: KOZILEKS_COMMAND_MODES,
        options: vec![
            mode(
                "Target player creates X 0/1 colorless Eldrazi Spawn creature tokens with \
                 \"Sacrifice this token: Add {C}.\"",
                Effect::CreateToken {
                    token: TokenSource::Defined(eldrazi_spawn()),
                    count: Value::XValue,
                    player: target_player.clone(),
                },
            ),
            mode(
                "Target player scries X, then draws a card.",
                Effect::Sequence(vec![
                    ExtendedEffect::Scry {
                        count: Value::XValue,
                        player: target_player.clone(),
                    }
                    .into(),
                    Effect::DrawCards {
                        count: Value::Constant(1),
                        player: target_player,
                    },
                ]),
            ),
            mode(
                "Exile target creature with mana value X or less.",
                Effect::Exile {
                    target: chosen(FIRST_TARGET, vec![creature_with_small_mana_value]),
                },
            ),
            Mode {
                label: "Exile up to X target cards from graveyards.".into(),
                effect: ModeEffect::PerTarget {
                    limit: TargetLimit::UpToX,
                    effect: Effect::Exile {
                        target: chosen(FIRST_TARGET, vec![card_in_graveyard]),
                    },
                },
            },
        ],
    };
    kindred_eldrazi(CardDefinition {
        rules_text: "Choose two \u{2014}\n• Target player creates X 0/1 colorless Eldrazi Spawn \
                     creature tokens with \"Sacrifice this token: Add {C}.\"\n• Target player \
                     scries X, then draws a card.\n• Exile target creature with mana value X or \
                     less.\n• Exile up to X target cards from graveyards."
            .into(),
        casting: CastingRules {
            modes: Some(modes),
            ..Default::default()
        },
        ..card(
            CardType::Instant,
            "Kozilek's Command",
            "2f2c549d-0293-4b9d-b9a8-ff392800f3a5",
            cost(&[X, C, C]),
            &[],
        )
    })
}

/// CR 614.1a: "If a card or token would be put into a graveyard from
/// anywhere, exile it instead."
fn rest_in_peace() -> CardDefinition {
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

fn celestial_purge() -> CardDefinition {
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
fn prismatic_ending() -> CardDefinition {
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

fn orims_chant() -> CardDefinition {
    CardDefinition {
        rules_text: "Kicker {W}\nTarget player can't cast spells this turn. If this spell was \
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

fn high_noon() -> CardDefinition {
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

fn torpor_orb() -> CardDefinition {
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
