use std::collections::HashMap;

use super::super::builders::{
    card_type, chosen, cost, enters, filter, not, on_battlefield, restricted, subtypes, C,
    FIRST_TARGET, G, M1, M2, M3, M4, R, U,
};
use super::texts::*;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility, FOREST, ISLAND,
    MOUNTAIN, PLAINS, SWAMP,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::CastingRules;
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Duration, Layer, Modification, StaticContinuous,
};
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{
    ExtendedCondition, ExtendedEffect, ExtendedFilter, ObjectAction,
};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::supplemental::{PermanentChoice, SupplementalEffect};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, TargetKind,
    TokenSource, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaProduction, ManaType};
use crate::game::zone::ZoneType;

const CAVE: &str = "Cave";
const DRYAD: &str = "Dryad";
const ONE_MANA: u32 = 1;
const ONE: u32 = 1;
const ARBOR_POWER: i32 = 1;
const ARBOR_TOUGHNESS: i32 = 1;
/// Roiling Canopy: "at least five other Forests", so six with the new one.
const CANOPY_FORESTS: u32 = 6;
const CANOPY_BONUS: i32 = 3;
const EARTHBEND_COUNTERS: u32 = 2;
/// CR 305.6: the basic land types.
const BASIC_LAND_TYPES: [&str; 5] = [PLAINS, ISLAND, SWAMP, MOUNTAIN, FOREST];
const BOUNCE_TEXT: &str = "When this land enters, return a land you control to its owner's hand.";
const VESTIGE_TRIGGER: &str = "When this land enters, add one mana of any color.";
const CASCADE_TRIGGER: &str = "When this land enters, target creature an opponent controls doesn't untap during its controller's next untap step.";
const CANOPY_TRIGGER: &str = "Whenever a Forest you control enters, if you control at least five other Forests, target creature you control gets +3/+3 until end of turn.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        tolaria_west(),
        crumbling_vestige(),
        bounce_land(
            "Simic Growth Chamber",
            SIMIC_GROWTH_CHAMBER_ID,
            SIMIC_GROWTH_CHAMBER_TEXT,
            [ManaType::Green, ManaType::Blue],
        ),
        bounce_land(
            "Gruul Turf",
            GRUUL_TURF_ID,
            GRUUL_TURF_TEXT,
            [ManaType::Red, ManaType::Green],
        ),
        echoing_deeps(),
        hanweir_battlements(),
        mirrorpool(),
        boseiju(),
        dryad_arbor(),
        vesuva(),
        yavimaya(),
        roiling_canopy(),
        skyline_cascade(),
        ba_sing_se(),
    ]
}

fn land(name: &str, oracle_id: &str, rules_text: &str, abilities: Abilities) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: rules_text.into(),
        abilities,
        ..Default::default()
    }
}

/// CR 614.1d: "This land enters tapped."
fn enters_tapped() -> StaticAbility {
    entry(EventModification::EntersTapped)
}

fn entry(modification: EventModification) -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification,
        is_self_replacement: true,
    }
}

fn tapped_land(activated: Vec<ActivatedAbility>, triggered: Vec<TriggeredAbility>) -> Abilities {
    Abilities {
        activated: on_battlefield(activated),
        triggered: on_battlefield(triggered),
        static_abilities: on_battlefield(vec![enters_tapped()]),
    }
}

/// CR 702.52a: transmute is an activated ability that works only while the
/// card is in its owner's hand, at sorcery speed.
fn tolaria_west() -> CardDefinition {
    let transmute = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M1, U, U])),
            AbilityCost::DiscardSelf,
        ],
        Effect::SearchLibrary {
            filter: LibraryFilter {
                mana_value_at_most: Some(0),
                ..Default::default()
            },
            destination: ZoneType::Hand,
            count: ONE,
            reveal: true,
            tapped: false,
            shuffle: true,
        },
    )
    .only_as_sorcery();
    let mut abilities = tapped_land(vec![ActivatedAbility::tap_for(ManaType::Blue)], vec![]);
    abilities.activated.insert(ZoneType::Hand, vec![transmute]);
    land(
        "Tolaria West",
        TOLARIA_WEST_ID,
        TOLARIA_WEST_TEXT,
        abilities,
    )
}

fn crumbling_vestige() -> CardDefinition {
    let add_mana = enters(
        ComboEffect::AddManaAnyColor {
            remaining: ONE,
            player: PlayerSpec::Controller,
        }
        .into(),
        VESTIGE_TRIGGER,
    );
    land(
        "Crumbling Vestige",
        CRUMBLING_VESTIGE_ID,
        CRUMBLING_VESTIGE_TEXT,
        tapped_land(
            vec![ActivatedAbility::tap_for(ManaType::Colorless)],
            vec![add_mana],
        ),
    )
}

/// The Ravnica bounce lands: they enter tapped, return a land, and tap for
/// two mana.
fn bounce_land(
    name: &str,
    oracle_id: &str,
    rules_text: &str,
    produces: [ManaType; 2],
) -> CardDefinition {
    let return_land = enters(
        SupplementalEffect::ChooseControlledPermanent {
            chooser: PlayerSpec::Controller,
            candidates: PermanentChoice::Matching(vec![card_type(CardType::Land)]),
            action: ObjectAction::ReturnToHand,
        }
        .into(),
        BOUNCE_TEXT,
    );
    let two_mana = ActivatedAbility::mana(
        vec![AbilityCost::TapSelf],
        produces
            .iter()
            .map(|mana_type| ManaProduction::new(*mana_type, ONE_MANA))
            .collect(),
    );
    land(
        name,
        oracle_id,
        rules_text,
        tapped_land(vec![two_mana], vec![return_land]),
    )
}

fn echoing_deeps() -> CardDefinition {
    let copy = entry(EventModification::EntersAsCopy {
        from: ZoneType::Graveyard,
        extra_subtypes: subtypes(&[CAVE]),
    });
    CardDefinition {
        subtypes: subtypes(&[CAVE]),
        ..land(
            "Echoing Deeps",
            ECHOING_DEEPS_ID,
            ECHOING_DEEPS_TEXT,
            Abilities {
                activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Colorless)]),
                static_abilities: on_battlefield(vec![copy]),
                ..Default::default()
            },
        )
    }
}

/// The meld ability does nothing here: no registered card is named Hanweir
/// Garrison, so the land never controls one.
fn hanweir_battlements() -> CardDefinition {
    let haste = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[R])), AbilityCost::TapSelf],
        ExtendedEffect::Continuous {
            target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
            layer: Layer::Ability,
            modification: Modification::AddKeyword(Keyword::Haste),
            duration: Duration::UntilEndOfTurn,
        }
        .into(),
    );
    let meld = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M3, R, R])), AbilityCost::TapSelf],
        Effect::Described {
            text: "If you control this land and a creature named Hanweir Garrison, exile them, then meld them into Hanweir, the Writhing Township".into(),
        },
    );
    land(
        "Hanweir Battlements",
        HANWEIR_BATTLEMENTS_ID,
        HANWEIR_BATTLEMENTS_TEXT,
        Abilities {
            activated: on_battlefield(vec![
                ActivatedAbility::tap_for(ManaType::Colorless),
                haste,
                meld,
            ]),
            ..Default::default()
        },
    )
}

fn mirrorpool() -> CardDefinition {
    let your_spell = restricted(
        TargetKind::Spell,
        ControllerFilter::You,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Instant),
            card_type(CardType::Sorcery),
        ]))],
    );
    let copy_spell = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M2, C])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        RampEffect::CopyTargetSpell {
            target: chosen(FIRST_TARGET, vec![your_spell]),
        }
        .into(),
    );
    let your_creature = restricted(TargetKind::Creature, ControllerFilter::You, vec![]);
    let copy_creature = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M4, C])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::CreateToken {
            token: TokenSource::CopyOf(chosen(FIRST_TARGET, vec![your_creature])),
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
    );
    land(
        "Mirrorpool",
        MIRRORPOOL_ID,
        MIRRORPOOL_TEXT,
        tapped_land(
            vec![
                ActivatedAbility::tap_for(ManaType::Colorless),
                copy_spell,
                copy_creature,
            ],
            vec![],
        ),
    )
}

fn legendary_creatures() -> Value {
    Value::Count(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![filter(ExtendedFilter::Supertype(Supertype::Legendary))],
    })
}

/// CR 207.2c: channel works only while the card is in its owner's hand.
fn boseiju() -> CardDefinition {
    let opponents = |kind, filters| restricted(kind, ControllerFilter::Opponent, filters);
    let target = || {
        chosen(
            FIRST_TARGET,
            vec![
                opponents(TargetKind::Artifact, vec![]),
                opponents(TargetKind::Enchantment, vec![]),
                opponents(
                    TargetKind::Land,
                    vec![not(filter(ExtendedFilter::Supertype(Supertype::Basic)))],
                ),
            ],
        )
    };
    let basic_typed_land = LibraryFilter {
        card_types: vec![CardType::Land],
        any_subtypes: subtypes(&BASIC_LAND_TYPES),
        ..Default::default()
    };
    let channel = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M1, G])), AbilityCost::DiscardSelf],
        ControlEffect::ForTargetController {
            target: target(),
            first: Box::new(Effect::Destroy { target: target() }),
            then: Box::new(Effect::SearchLibrary {
                filter: basic_typed_land,
                destination: ZoneType::Battlefield,
                count: ONE,
                reveal: false,
                tapped: false,
                shuffle: true,
            }),
            power_as_x: false,
        }
        .into(),
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        casting: CastingRules {
            hand_ability_reduction: Some(legendary_creatures()),
            ..Default::default()
        },
        ..land(
            "Boseiju, Who Endures",
            BOSEIJU_ID,
            BOSEIJU_TEXT,
            Abilities {
                activated: HashMap::from([
                    (
                        ZoneType::Battlefield,
                        vec![ActivatedAbility::tap_for(ManaType::Green)],
                    ),
                    (ZoneType::Hand, vec![channel]),
                ]),
                ..Default::default()
            },
        )
    }
}

/// CR 305.6: its Forest type gives it "{T}: Add {G}." CR 302.6: as a
/// creature it can't tap until it has been under its controller's control
/// since their most recent turn began.
fn dryad_arbor() -> CardDefinition {
    CardDefinition {
        card_types: vec![CardType::Land, CardType::Creature],
        subtypes: subtypes(&[FOREST, DRYAD]),
        colors: vec![Color::Green],
        power: Some(ARBOR_POWER),
        toughness: Some(ARBOR_TOUGHNESS),
        ..land(
            "Dryad Arbor",
            DRYAD_ARBOR_ID,
            DRYAD_ARBOR_TEXT,
            Abilities::default(),
        )
    }
}

fn vesuva() -> CardDefinition {
    let copy = entry(EventModification::EntersAsCopy {
        from: ZoneType::Battlefield,
        extra_subtypes: vec![],
    });
    land(
        "Vesuva",
        VESUVA_ID,
        VESUVA_TEXT,
        Abilities {
            static_abilities: on_battlefield(vec![copy]),
            ..Default::default()
        },
    )
}

/// CR 305.7 does not apply: the lands gain the Forest type and keep their
/// other types and abilities.
fn yavimaya() -> CardDefinition {
    let every_land = AffectedFilter {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Land],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![],
        exclude_source: false,
    };
    let are_forests: StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(every_land),
        modification: Modification::AddTypes {
            card_types: vec![],
            subtypes: subtypes(&[FOREST]),
            supertypes: vec![],
        },
        condition: None,
    }
    .into();
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        ..land(
            "Yavimaya, Cradle of Growth",
            YAVIMAYA_ID,
            YAVIMAYA_TEXT,
            Abilities {
                static_abilities: on_battlefield(vec![are_forests]),
                ..Default::default()
            },
        )
    }
}

/// CR 603.4: the intervening "if" is checked as the ability triggers and
/// again as it resolves.
fn roiling_canopy() -> CardDefinition {
    let forests = Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![Filter::HasSubtype(FOREST.into())],
    };
    let pump = TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![
                card_type(CardType::Land),
                Filter::HasSubtype(FOREST.into()),
            ]),
            TriggerFilter::InterveningIf(Condition::Extended(ExtendedCondition::ControlsAtLeast {
                selector: forests,
                count: CANOPY_FORESTS,
            })),
        ],
        effect: ExtendedEffect::Continuous {
            target: chosen(
                FIRST_TARGET,
                vec![restricted(
                    TargetKind::Creature,
                    ControllerFilter::You,
                    vec![],
                )],
            ),
            layer: Layer::PowerToughnessC,
            modification: Modification::ModifyPT {
                power: CANOPY_BONUS,
                toughness: CANOPY_BONUS,
            },
            duration: Duration::UntilEndOfTurn,
        }
        .into(),
        needs_targets: true,
        target_optional: false,
        description: CANOPY_TRIGGER.into(),
    };
    land(
        "Roiling Canopy",
        ROILING_CANOPY_ID,
        ROILING_CANOPY_TEXT,
        tapped_land(vec![ActivatedAbility::tap_for(ManaType::Green)], vec![pump]),
    )
}

fn skyline_cascade() -> CardDefinition {
    let freeze = enters(
        RampEffect::DoesntUntapNextUntapStep {
            target: chosen(
                FIRST_TARGET,
                vec![restricted(
                    TargetKind::Creature,
                    ControllerFilter::Opponent,
                    vec![],
                )],
            ),
        }
        .into(),
        CASCADE_TRIGGER,
    );
    land(
        "Skyline Cascade",
        SKYLINE_CASCADE_ID,
        SKYLINE_CASCADE_TEXT,
        tapped_land(
            vec![ActivatedAbility::tap_for(ManaType::Blue)],
            vec![freeze],
        ),
    )
}

fn ba_sing_se() -> CardDefinition {
    let basic_land = Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![
            card_type(CardType::Land),
            filter(ExtendedFilter::Supertype(Supertype::Basic)),
        ],
    };
    let earthbend = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2, G])), AbilityCost::TapSelf],
        RampEffect::Earthbend {
            target: chosen(
                FIRST_TARGET,
                vec![restricted(TargetKind::Land, ControllerFilter::You, vec![])],
            ),
            counters: EARTHBEND_COUNTERS,
        }
        .into(),
    )
    .only_as_sorcery();
    land(
        "Ba Sing Se",
        BA_SING_SE_ID,
        BA_SING_SE_TEXT,
        Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Green), earthbend]),
            static_abilities: on_battlefield(vec![entry(EventModification::EntersTappedUnless(
                Condition::ControlPermanent(basic_land),
            ))]),
            ..Default::default()
        },
    )
}
