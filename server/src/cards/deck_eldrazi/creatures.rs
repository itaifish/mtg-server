use std::collections::{BTreeMap, HashMap};

use super::super::builders::{
    card_type, chosen, colored, cost, filter, not, on_battlefield, restricted, triggered, vanilla,
    ward_pay_life, C, FIRST_TARGET, G, M1, M7, R, U,
};
use super::texts::{
    ELDRAZI_LINEBREAKER_ID, ELDRAZI_LINEBREAKER_TEXT, IT_THAT_HERALDS_THE_END_ID,
    IT_THAT_HERALDS_THE_END_TEXT, SIRE_OF_SEVEN_DEATHS_ID, SIRE_OF_SEVEN_DEATHS_TEXT,
    WASTESCAPE_BATTLEMAGE_ID, WASTESCAPE_BATTLEMAGE_TEXT,
};
use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AdditionalCost, CastingRules};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, RuleAbility, SpellFilter, StaticContinuous,
};
use crate::game::effect::eldrazi::EldraziEffect;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{ControllerFilter, Effect, Filter, Selector, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::zone::ZoneType;

const ELDRAZI: &str = "Eldrazi";
const KEYWORD_INSTANCE: u32 = 1;
const HERALD_SIZE: i32 = 2;
const HERALD_REDUCTION: u32 = 1;
const HERALD_MANA_VALUE: u32 = 7;
const HERALD_ANTHEM: i32 = 1;
const BATTLEMAGE_SIZE: i32 = 2;
const GREEN_KICKER: u32 = 0;
const BLUE_KICKER: u32 = 1;
const LINEBREAKER_SIZE: i32 = 3;
const SIRE_SIZE: i32 = 7;
const SIRE_WARD_LIFE: u32 = 7;
const SIRE_WARD: &str = "Ward\u{2014}Pay 7 life.";
const SIRE_KEYWORDS: [Keyword; 6] = [
    Keyword::Reach,
    Keyword::FirstStrike,
    Keyword::Vigilance,
    Keyword::Menace,
    Keyword::Trample,
    Keyword::Lifelink,
];
const GREEN_KICKER_TRIGGER: &str = "When you cast this spell, if it was kicked with its {G} \
                                    kicker, exile target artifact or enchantment an opponent \
                                    controls.";
const BLUE_KICKER_TRIGGER: &str = "When you cast this spell, if it was kicked with its {1}{U} \
                                   kicker, return target creature an opponent controls to its \
                                   owner's hand.";
const LINEBREAKER_TRIGGER: &str = "At the beginning of combat on your turn, target creature you \
                                   control gains haste and gets +X/+0 until end of turn, where \
                                   X is the number of Eldrazi you control.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        it_that_heralds_the_end(),
        wastescape_battlemage(),
        eldrazi_linebreaker(),
        sire_of_seven_deaths(),
    ]
}

fn eldrazi() -> Filter {
    Filter::HasSubtype(ELDRAZI.into())
}

fn it_that_heralds_the_end() -> CardDefinition {
    let cheaper = RuleAbility::SpellsCostLess {
        spells: SpellFilter::yours().colorless_with_mana_value_at_least(HERALD_MANA_VALUE),
        amount: HERALD_REDUCTION,
    };
    // CR 613.4c
    let anthem: StaticAbility = StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Matching {
            controller: ControllerFilter::You,
            filters: vec![
                card_type(CardType::Creature),
                not(colored()),
                filter(ExtendedFilter::OtherThanSource),
            ],
        },
        modification: Modification::ModifyPT {
            power: HERALD_ANTHEM,
            toughness: HERALD_ANTHEM,
        },
        condition: None,
    }
    .into();
    CardDefinition {
        rules_text: IT_THAT_HERALDS_THE_END_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![cheaper.into(), anthem]),
            ..Default::default()
        },
        ..vanilla(
            "It That Heralds the End",
            IT_THAT_HERALDS_THE_END_ID,
            cost(&[M1, C]),
            &[],
            HERALD_SIZE,
            HERALD_SIZE,
            &[ELDRAZI, "Drone"],
        )
    }
}

/// CR 603.4, 702.33f: each cast trigger checks the kicker it names.
fn kicked_cast_trigger(kicker: u32, effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::IsSelf,
            TriggerFilter::CastWithOptionalCost(kicker),
        ],
        effect,
        description,
    )
}

fn wastescape_battlemage() -> CardDefinition {
    let artifact_or_enchantment = restricted(
        TargetKind::Permanent,
        ControllerFilter::Opponent,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Artifact),
            card_type(CardType::Enchantment),
        ]))],
    );
    let exile = kicked_cast_trigger(
        GREEN_KICKER,
        Effect::Exile {
            target: chosen(FIRST_TARGET, vec![artifact_or_enchantment]),
        },
        GREEN_KICKER_TRIGGER,
    );
    let opposing_creature = restricted(TargetKind::Creature, ControllerFilter::Opponent, vec![]);
    let bounce = kicked_cast_trigger(
        BLUE_KICKER,
        Effect::Bounce {
            target: chosen(FIRST_TARGET, vec![opposing_creature]),
        },
        BLUE_KICKER_TRIGGER,
    );
    CardDefinition {
        rules_text: WASTESCAPE_BATTLEMAGE_TEXT.into(),
        casting: CastingRules {
            additional_costs: vec![
                AdditionalCost::kicker(cost(&[G])),
                AdditionalCost::kicker(cost(&[M1, U])),
            ],
            ..Default::default()
        },
        abilities: Abilities {
            // CR 113.6k: "when you cast this spell" functions on the stack.
            triggered: HashMap::from([(ZoneType::Stack, vec![exile, bounce])]),
            ..Default::default()
        },
        ..vanilla(
            "Wastescape Battlemage",
            WASTESCAPE_BATTLEMAGE_ID,
            cost(&[M1, C]),
            &[],
            BATTLEMAGE_SIZE,
            BATTLEMAGE_SIZE,
            &[ELDRAZI, "Wizard"],
        )
    }
}

/// CR 702.114a: devoid makes the card colorless, though its mana cost has
/// a red symbol.
fn eldrazi_linebreaker() -> CardDefinition {
    let your_creature = restricted(TargetKind::Creature, ControllerFilter::You, vec![]);
    let combat = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Combat(CombatStep::BeginningOfCombat),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
        EldraziEffect::HasteAndPowerByCount {
            target: chosen(FIRST_TARGET, vec![your_creature]),
            count: Value::Count(Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![eldrazi()],
            }),
        }
        .into(),
        LINEBREAKER_TRIGGER,
    );
    CardDefinition {
        rules_text: ELDRAZI_LINEBREAKER_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Trample, KEYWORD_INSTANCE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![combat]),
            ..Default::default()
        },
        ..vanilla(
            "Eldrazi Linebreaker",
            ELDRAZI_LINEBREAKER_ID,
            cost(&[M1, C, R]),
            &[],
            LINEBREAKER_SIZE,
            LINEBREAKER_SIZE,
            &[ELDRAZI],
        )
    }
}

fn sire_of_seven_deaths() -> CardDefinition {
    CardDefinition {
        rules_text: SIRE_OF_SEVEN_DEATHS_TEXT.into(),
        keywords: SIRE_KEYWORDS
            .iter()
            .cloned()
            .map(|keyword| (keyword, KEYWORD_INSTANCE))
            .collect(),
        abilities: Abilities {
            triggered: on_battlefield(vec![ward_pay_life(SIRE_WARD_LIFE, SIRE_WARD)]),
            ..Default::default()
        },
        ..vanilla(
            "Sire of Seven Deaths",
            SIRE_OF_SEVEN_DEATHS_ID,
            cost(&[M7]),
            &[],
            SIRE_SIZE,
            SIRE_SIZE,
            &[ELDRAZI],
        )
    }
}
