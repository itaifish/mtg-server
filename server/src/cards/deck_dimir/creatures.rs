use std::collections::BTreeMap;

use super::super::builders::{
    any_target, card_type, chosen, cost, enters, filter, on_battlefield, restricted, statics,
    subtypes, triggered, vanilla, B, FIRST_TARGET, M1, M2, U,
};
use super::super::tokens;
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, CastingRules, DELVE_GENERIC_COST};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Duration, Layer, Modification, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedValue};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const ONE: u32 = 1;
const BOWMASTERS_DAMAGE: u32 = 1;
const ORC_SUBTYPE: &str = "Orc";
const CLUE_COUNT: u32 = 1;
const FROG_EXILE_COST: u32 = 3;
const TAMYO_LOYALTY: u32 = 3;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        murktide_regent(),
        orcish_bowmasters(),
        psychic_frog(),
        subtlety(),
        tamiyo_inquisitive_student(),
        harbinger_of_the_seas(),
    ]
}

fn harbinger_of_the_seas() -> CardDefinition {
    let nonbasic_lands = AffectedFilter {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Land],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![Supertype::Basic],
        exclude_source: false,
    };
    let are_islands: crate::game::ability::StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(nonbasic_lands),
        modification: Modification::SetLandTypes(subtypes(&["Island"])),
        condition: None,
    }
    .into();
    CardDefinition {
        rules_text: "Nonbasic lands are Islands.".into(),
        abilities: statics(vec![are_islands]),
        ..vanilla(
            "Harbinger of the Seas",
            "84910453-e5dc-4bff-8554-86a5f4ab2746",
            cost(&[M1, U, U]),
            &[Color::Blue],
            2,
            2,
            &["Merfolk", "Wizard"],
        )
    }
}

fn murktide_regent() -> CardDefinition {
    let delve_costs: Vec<AlternativeCost> = (0..=DELVE_GENERIC_COST)
        .map(AlternativeCost::delve)
        .collect();
    let instant_or_sorcery = filter(ExtendedFilter::AnyOf(vec![
        card_type(CardType::Instant),
        card_type(CardType::Sorcery),
    ]));
    let leaves_graveyard = triggered(
        TriggerEvent::LeavesZone {
            zone: crate::game::zone::ZoneType::Graveyard,
        },
        vec![
            TriggerFilter::OwnedBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![instant_or_sorcery]),
        ],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(ONE),
        },
        "Whenever an instant or sorcery card leaves your graveyard, put a +1/+1 counter on this creature.",
    );
    CardDefinition {
        rules_text: "Delve (Each card you exile from your graveyard while casting this spell pays for {1}.)\nFlying\nThis creature enters with a +1/+1 counter on it for each instant and sorcery card exiled with it.\nWhenever an instant or sorcery card leaves your graveyard, put a +1/+1 counter on this creature.".into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![leaves_graveyard]),
            static_abilities: on_battlefield(vec![super::super::builders::enters_with(
                CounterType::plus_one_plus_one(),
                Value::Extended(ExtendedValue::InstantsAndSorceriesExiledWithSource),
            )]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: delve_costs,
            ..Default::default()
        },
        ..vanilla(
            "Murktide Regent",
            "7f993ac7-c2cd-413c-a106-2c051a77ebf6",
            cost(&[super::super::builders::M5, U, U]),
            &[Color::Blue],
            3,
            3,
            &["Dragon"],
        )
    }
}

fn orcish_bowmasters() -> CardDefinition {
    let ping_and_amass = |description: &str| {
        let damage = Effect::DealDamage {
            amount: Value::Constant(BOWMASTERS_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        };
        let amass = Effect::Amass {
            subtype: ORC_SUBTYPE.into(),
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        };
        (damage, amass, description.to_string())
    };
    let etb_description =
        "When this creature enters, it deals 1 damage to any target. Then amass Orcs 1.";
    let (damage, amass, description) = ping_and_amass(etb_description);
    let etb = enters(Effect::Sequence(vec![damage, amass]), &description);
    let draw_description = "Whenever an opponent draws a card except the first one they draw in each of their draw steps, this creature deals 1 damage to any target. Then amass Orcs 1.";
    let (damage, amass, description) = ping_and_amass(draw_description);
    let draw_trigger = triggered(
        TriggerEvent::CardDrawn,
        vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::Opponent),
            TriggerFilter::DrawExceptFirstInDrawStep,
        ],
        Effect::Sequence(vec![damage, amass]),
        &description,
    );
    CardDefinition {
        rules_text: "Flash\nWhen this creature enters and whenever an opponent draws a card except the first one they draw in each of their draw steps, this creature deals 1 damage to any target. Then amass Orcs 1.".into(),
        keywords: BTreeMap::from([(Keyword::Flash, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![etb, draw_trigger]),
            ..Default::default()
        },
        ..vanilla(
            "Orcish Bowmasters",
            "ea5103f5-27e0-4eb1-902c-7f34652d6bf3",
            cost(&[M1, B]),
            &[Color::Black],
            1,
            1,
            &["Orc", "Archer"],
        )
    }
}

fn psychic_frog() -> CardDefinition {
    let draw = triggered(
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsSelf,
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayerOrPlaneswalker,
        ],
        Effect::DrawCards {
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
        "Whenever this creature deals combat damage to a player or planeswalker, draw a card.",
    );
    let discard_for_counter = ActivatedAbility::on_stack(
        vec![AbilityCost::Discard(ONE)],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(ONE),
        },
    );
    let flying = ExtendedEffect::Continuous {
        target: TargetSpec::Source,
        layer: Layer::Ability,
        modification: Modification::AddKeyword(Keyword::Flying),
        duration: Duration::UntilEndOfTurn,
    };
    let exile_for_flying = ActivatedAbility::on_stack(
        vec![AbilityCost::ExileFromGraveyard {
            count: FROG_EXILE_COST,
            filters: vec![],
        }],
        flying.into(),
    );
    CardDefinition {
        rules_text: "Whenever this creature deals combat damage to a player or planeswalker, draw a card.\nDiscard a card: Put a +1/+1 counter on this creature.\nExile three cards from your graveyard: This creature gains flying until end of turn.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![discard_for_counter, exile_for_flying]),
            triggered: on_battlefield(vec![draw]),
            ..Default::default()
        },
        ..vanilla(
            "Psychic Frog",
            "e157ad1e-be35-47f3-92db-01799f8fb6a5",
            cost(&[U, B]),
            &[Color::Blue, Color::Black],
            1,
            2,
            &["Frog"],
        )
    }
}

fn subtlety() -> CardDefinition {
    let creature_or_planeswalker_spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Creature),
            card_type(CardType::Planeswalker),
        ]))],
    );
    let etb = TriggeredAbility {
        target_optional: true,
        ..enters(
            ExtendedEffect::PutSpellOnLibrary {
                target: chosen(FIRST_TARGET, vec![creature_or_planeswalker_spell]),
            }
            .into(),
            "When this creature enters, choose up to one target creature spell or planeswalker spell. Its owner puts it on their choice of the top or bottom of their library.",
        )
    };
    CardDefinition {
        rules_text: "Flash\nFlying\nWhen this creature enters, choose up to one target creature spell or planeswalker spell. Its owner puts it on their choice of the top or bottom of their library.\nEvoke—Exile a blue card from your hand.".into(),
        keywords: BTreeMap::from([(Keyword::Flash, ONE), (Keyword::Flying, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![etb]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::evoke_by_exiling(vec![Color::Blue])],
            ..Default::default()
        },
        ..vanilla(
            "Subtlety",
            "377179d5-ac83-4d34-b5b1-f3d8caa60f79",
            cost(&[M2, U, U]),
            &[Color::Blue],
            3,
            3,
            &["Elemental", "Incarnation"],
        )
    }
}

fn tamiyo_inquisitive_student() -> CardDefinition {
    let investigate = Effect::CreateToken {
        token: crate::game::effect::TokenSource::Defined(Box::new(tokens::clue())),
        count: Value::Constant(CLUE_COUNT),
        player: PlayerSpec::Controller,
    };
    let attacks = triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        investigate,
        "Whenever Tamiyo attacks, investigate. (Create a Clue token. It's an artifact with \"{2}, Sacrifice this token: Draw a card.\")",
    );
    let transform = triggered(
        TriggerEvent::CardDrawn,
        vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::DrawnCardNumberThisTurn(3),
        ],
        ExtendedEffect::ExileAndReturnTransformed {
            target: TargetSpec::Source,
        }
        .into(),
        "When you draw your third card in a turn, exile Tamiyo, then return her to the battlefield transformed under her owner's control.",
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: "Flying\nWhenever Tamiyo attacks, investigate. (Create a Clue token. It's an artifact with \"{2}, Sacrifice this token: Draw a card.\")\nWhen you draw your third card in a turn, exile Tamiyo, then return her to the battlefield transformed under her owner's control.".into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![attacks, transform]),
            ..Default::default()
        },
        back_face: Some(Box::new(tamiyo_seasoned_scholar())),
        ..vanilla(
            "Tamiyo, Inquisitive Student",
            "1ed9e351-0000-4b75-8ecb-d15bd88df68a",
            cost(&[U]),
            &[Color::Blue],
            0,
            3,
            &["Moonfolk", "Wizard"],
        )
    }
}

fn tamiyo_seasoned_scholar() -> CardDefinition {
    let instant_or_sorcery = restricted(
        TargetKind::Extended(crate::game::effect::extended::ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Instant),
            card_type(CardType::Sorcery),
        ]))],
    );
    let attack_penalty = TriggeredAbility {
        trigger: TriggerEvent::Attacks,
        filters: vec![TriggerFilter::AttacksYouOrYourPlaneswalker],
        effect: Effect::ModifyPowerToughness {
            target: TargetSpec::Source,
            power: -1,
            toughness: 0,
        },
        needs_targets: false,
        target_optional: false,
        description: "Whenever a creature attacks you or a planeswalker you control, it gets -1/-0 until end of turn.".into(),
    };
    let affected_creatures = crate::game::continuous::AffectedFilter {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![],
        exclude_source: false,
    };
    let plus_two = ActivatedAbility::loyalty(
        2,
        ExtendedEffect::ContinuousUntilNextTurn {
            affected: affected_creatures,
            layer: Layer::Ability,
            modification: Modification::AddTriggeredAbility(Box::new(attack_penalty)),
        }
        .into(),
    );
    let minus_three = ActivatedAbility::loyalty(
        -3,
        Effect::Bounce {
            target: chosen(FIRST_TARGET, vec![instant_or_sorcery]),
        },
    );
    let minus_seven = ActivatedAbility::loyalty(
        -7,
        Effect::Sequence(vec![
            Effect::DrawCards {
                count: Value::Extended(ExtendedValue::LibrarySizeHalfRoundedUp),
                player: PlayerSpec::Controller,
            },
            ExtendedEffect::NoMaximumHandSize {
                player: PlayerSpec::Controller,
            }
            .into(),
        ]),
    );
    CardDefinition {
        name: "Tamiyo, Seasoned Scholar".into(),
        oracle_id: "1ed9e351-0000-4b75-8ecb-d15bd88df68a".into(),
        colors: vec![Color::Blue],
        card_types: vec![CardType::Planeswalker],
        subtypes: vec!["Tamiyo".into()],
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(TAMYO_LOYALTY),
        rules_text: "+2: Until your next turn, whenever a creature attacks you or a planeswalker you control, it gets -1/-0 until end of turn.\n−3: Return target instant or sorcery card from your graveyard to your hand. If it's a green card, add one mana of any color.\n−7: Draw cards equal to half the number of cards in your library, rounded up. You get an emblem with \"You have no maximum hand size.\"".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![plus_two, minus_three, minus_seven]),
            ..Default::default()
        },
        ..Default::default()
    }
}
