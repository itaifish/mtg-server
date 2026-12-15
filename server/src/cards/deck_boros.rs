use std::collections::{BTreeMap, HashMap};

use super::builders::{
    cost, on_battlefield, sorcery, subtypes, vanilla, FIRST_TARGET, M1, M3, R, W,
};
use super::tokens;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect, ExtendedFilter};
use crate::game::effect::{
    target_requirements, Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector,
    TargetKind, TargetSpec, TokenDefinition, TokenSource, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};
use crate::game::zone::ZoneType;

const X: ManaSymbol = ManaSymbol::X;
const CAT: &str = "Cat";
const PYROMANCER_DISCARD: u32 = 2;
const PYROMANCER_DRAW: u32 = 2;
const PYROMANCER_GRAVEYARD_TOKENS: u32 = 2;
const BOMBARDMENT_DAMAGE: u32 = 1;
const WEAR_TEAR_FUSED_MODE: u32 = 2;
const WRATH_TYPES: [CardType; 3] = [
    CardType::Artifact,
    CardType::Creature,
    CardType::Enchantment,
];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        ajani_nacatl_pariah(),
        seasoned_pyromancer(),
        goblin_bombardment(),
        sanctifier_en_vec(),
        wrath_of_the_skies(),
        wear_tear(),
    ]
}

fn triggered(
    trigger: TriggerEvent,
    filters: Vec<TriggerFilter>,
    effect: Effect,
    description: &str,
) -> TriggeredAbility {
    TriggeredAbility {
        trigger,
        filters,
        needs_targets: !target_requirements(&effect).is_empty(),
        target_optional: false,
        effect,
        description: description.into(),
    }
}

fn enters_battlefield() -> TriggerEvent {
    TriggerEvent::EntersZone {
        zone: ZoneType::Battlefield,
    }
}

fn keywords(printed: &[Keyword]) -> BTreeMap<Keyword, u32> {
    printed
        .iter()
        .cloned()
        .map(|keyword| (keyword, 1))
        .collect()
}

fn chosen(index: usize, kinds: Vec<TargetKind>) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: kinds,
    }
}

fn any_target() -> Vec<TargetKind> {
    vec![
        TargetKind::Player,
        TargetKind::Creature,
        TargetKind::Planeswalker,
    ]
}

fn create_token(token: TokenDefinition, count: u32) -> Effect {
    Effect::CreateToken {
        token: TokenSource::Defined(token),
        count: Value::Constant(count),
        player: PlayerSpec::Controller,
    }
}

/// CR 712: Ajani's back face is a planeswalker. It is stored on the front
/// face and the permanent becomes it when it transforms.
fn ajani_nacatl_avenger() -> CardDefinition {
    let plus_two = ActivatedAbility::loyalty(
        2,
        Effect::AddCounters {
            target: TargetSpec::Each(Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![Filter::HasSubtype(CAT.into())],
            }),
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(1),
        },
    );
    let red_permanent_other_than_ajani =
        Condition::Extended(ExtendedCondition::ControlPermanentOtherThanSource {
            selector: Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![
                    Filter::HasColor(Color::Red),
                    Filter::Extended(ExtendedFilter::OtherThanSource),
                ],
            },
        });
    let reflexive_damage = ExtendedEffect::Reflexive {
        effect: Effect::DealDamage {
            amount: Value::Count(Selector::Creatures {
                controller: ControllerFilter::You,
                filters: vec![],
            }),
            target: chosen(FIRST_TARGET, any_target()),
        },
        condition: Some(red_permanent_other_than_ajani),
        description: "When you do, if you control a red permanent other than Ajani, he deals \
                      damage equal to the number of creatures you control to any target."
            .into(),
    };
    let zero = ActivatedAbility::loyalty(
        0,
        Effect::Sequence(vec![
            create_token(tokens::cat_warrior(), 1),
            reflexive_damage.into(),
        ]),
    );
    let minus_four = ActivatedAbility::loyalty(
        -4,
        ExtendedEffect::EachOpponentChoosesAndSacrificesRest.into(),
    );
    CardDefinition {
        name: "Ajani, Nacatl Avenger".into(),
        oracle_id: "2588f348-d7a3-46c8-9ace-dca53ed5ef99".into(),
        colors: vec![Color::Red, Color::White],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Ajani"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(3),
        rules_text: "+2: Put a +1/+1 counter on each Cat you control.\n0: Create a 2/1 white Cat \
                     Warrior creature token. When you do, if you control a red permanent other \
                     than Ajani, he deals damage equal to the number of creatures you control \
                     to any target.\n−4: Each opponent chooses an artifact, a creature, an enchantment, and a \
                     planeswalker from among the nonland permanents they control, then \
                     sacrifices the rest."
            .into(),
        abilities: Abilities {
            activated: on_battlefield(vec![plus_two, zero, minus_four]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn ajani_nacatl_pariah() -> CardDefinition {
    let enters = triggered(
        enters_battlefield(),
        vec![TriggerFilter::IsSelf],
        create_token(tokens::cat_warrior(), 1),
        "When Ajani enters, create a 2/1 white Cat Warrior creature token.",
    );
    let may_transform = ExtendedEffect::May {
        effect: ExtendedEffect::ExileAndReturnTransformed {
            target: TargetSpec::Source,
        }
        .into(),
        description: "Exile Ajani, then return him to the battlefield transformed".into(),
    };
    let cats_die = triggered(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Graveyard,
        },
        vec![
            TriggerFilter::ObjectMatches(vec![Filter::HasSubtype(CAT.into())]),
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
            TriggerFilter::OncePerBatch,
        ],
        may_transform.into(),
        "Whenever one or more other Cats you control die, you may exile Ajani, then return \
         him to the battlefield transformed under his owner's control.",
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        keywords: keywords(&[Keyword::Transform]),
        rules_text: "When Ajani enters, create a 2/1 white Cat Warrior creature token.\nWhenever \
                     one or more other Cats you control die, you may exile Ajani, then return \
                     him to the battlefield transformed under his owner's control."
            .into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters, cats_die]),
            ..Default::default()
        },
        back_face: Some(Box::new(ajani_nacatl_avenger())),
        ..vanilla(
            "Ajani, Nacatl Pariah",
            "2588f348-d7a3-46c8-9ace-dca53ed5ef99",
            cost(&[M1, W]),
            &[Color::White],
            1,
            2,
            &["Cat", "Warrior"],
        )
    }
}

fn seasoned_pyromancer() -> CardDefinition {
    let enters = triggered(
        enters_battlefield(),
        vec![TriggerFilter::IsSelf],
        ExtendedEffect::DiscardThenDraw {
            discard: PYROMANCER_DISCARD,
            draw: PYROMANCER_DRAW,
            token: Some(tokens::elemental()),
        }
        .into(),
        "When this creature enters, discard two cards, then draw two cards. For each nonland \
         card discarded this way, create a 1/1 red Elemental creature token.",
    );
    let from_graveyard = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M3, R, R])), AbilityCost::ExileSelf],
        create_token(tokens::elemental(), PYROMANCER_GRAVEYARD_TOKENS),
    );
    CardDefinition {
        rules_text: "When this creature enters, discard two cards, then draw two cards. For \
                     each nonland card discarded this way, create a 1/1 red Elemental creature \
                     token.\n{3}{R}{R}, Exile this card from your graveyard: Create two 1/1 red \
                     Elemental creature tokens."
            .into(),
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Graveyard, vec![from_graveyard])]),
            triggered: on_battlefield(vec![enters]),
            ..Default::default()
        },
        ..vanilla(
            "Seasoned Pyromancer",
            "02238355-9c84-4ae0-b850-269f460144a8",
            cost(&[M1, R, R]),
            &[Color::Red],
            2,
            2,
            &["Human", "Shaman"],
        )
    }
}

fn goblin_bombardment() -> CardDefinition {
    let ping = ActivatedAbility::on_stack(
        vec![AbilityCost::Sacrifice {
            count: 1,
            filters: vec![Filter::Extended(ExtendedFilter::CardType(
                CardType::Creature,
            ))],
        }],
        Effect::DealDamage {
            amount: Value::Constant(BOMBARDMENT_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        },
    );
    CardDefinition {
        name: "Goblin Bombardment".into(),
        oracle_id: "edad60c6-80de-4033-af1b-a703ac332983".into(),
        mana_cost: Some(cost(&[M1, R])),
        colors: vec![Color::Red],
        card_types: vec![CardType::Enchantment],
        rules_text: "Sacrifice a creature: This enchantment deals 1 damage to any target.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ping]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn sanctifier_en_vec() -> CardDefinition {
    let enters = triggered(
        enters_battlefield(),
        vec![TriggerFilter::IsSelf],
        ExtendedEffect::ExileCardsFromGraveyards {
            colors: vec![Color::Black, Color::Red],
        }
        .into(),
        "When this creature enters, exile all cards that are black or red from all graveyards.",
    );
    let replacement = |color| StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Graveyard,
        },
        filters: vec![TriggerFilter::ObjectMatches(vec![Filter::HasColor(color)])],
        modification: EventModification::RedirectToZone(ZoneType::Exile),
        is_self_replacement: false,
    };
    CardDefinition {
        keywords: keywords(&[
            Keyword::Protection("black".into()),
            Keyword::Protection("red".into()),
        ]),
        rules_text: "Protection from black and from red\nWhen this creature enters, exile all \
                     cards that are black or red from all graveyards.\nIf a black or red \
                     permanent, spell, or card not on the battlefield would be put into a \
                     graveyard, exile it instead."
            .into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters]),
            static_abilities: on_battlefield(vec![
                replacement(Color::Black),
                replacement(Color::Red),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Sanctifier en-Vec",
            "810d3afe-c644-444f-a4d9-88b323f0b581",
            cost(&[W, W]),
            &[Color::White],
            2,
            2,
            &["Human", "Cleric"],
        )
    }
}

fn wrath_of_the_skies() -> CardDefinition {
    let destroy = ExtendedEffect::DestroyEach {
        card_types: WRATH_TYPES.to_vec(),
        max_mana_value: Value::XValue,
    };
    CardDefinition {
        rules_text: "You get X {E}, then you may pay any amount of {E}. Destroy each artifact, \
                     creature, and enchantment with mana value less than or equal to the amount \
                     of {E} paid this way."
            .into(),
        ..sorcery(
            "Wrath of the Skies",
            "21efa6f2-3e7c-4576-b5a3-0b75b2843442",
            cost(&[X, W, W]),
            &[Color::White],
            Effect::Sequence(vec![
                Effect::GainEnergy {
                    amount: Value::XValue,
                    player: PlayerSpec::Controller,
                },
                ExtendedEffect::PayAnyAmountOfEnergy {
                    then: destroy.into(),
                }
                .into(),
            ]),
        )
    }
}

fn wear_tear() -> CardDefinition {
    let wear = Mode {
        label: "Wear: Destroy target artifact.".into(),
        effect: ModeEffect::Fixed(Effect::Destroy {
            target: chosen(FIRST_TARGET, vec![TargetKind::Artifact]),
        }),
    };
    let tear = Mode {
        label: "Tear: Destroy target enchantment.".into(),
        effect: ModeEffect::Fixed(Effect::Destroy {
            target: chosen(FIRST_TARGET, vec![TargetKind::Enchantment]),
        }),
    };
    let fused = Mode {
        label: "Wear + Tear: Destroy target artifact and target enchantment.".into(),
        effect: ModeEffect::Fixed(Effect::Sequence(vec![
            Effect::Destroy {
                target: chosen(FIRST_TARGET, vec![TargetKind::Artifact]),
            },
            Effect::Destroy {
                target: chosen(1, vec![TargetKind::Enchantment]),
            },
        ])),
    };
    CardDefinition {
        name: "Wear // Tear".into(),
        oracle_id: "9842734c-1eac-4509-a731-4c22017ae586".into(),
        mana_cost: Some(cost(&[M1, R, W])),
        colors: vec![Color::Red, Color::White],
        card_types: vec![CardType::Instant],
        keywords: keywords(&[Keyword::Fuse]),
        rules_text: "Wear {1}{R}: Destroy target artifact.\nFuse\n//\nTear {W}: Destroy target \
                     enchantment.\nFuse"
            .into(),
        casting: CastingRules {
            modes: Some(Modes {
                min: 1,
                max: 1,
                options: vec![wear, tear, fused],
            }),
            mode_costs: vec![cost(&[M1, R]), cost(&[W]), cost(&[M1, R, W])],
            fused_mode: Some(WEAR_TEAR_FUSED_MODE),
            ..Default::default()
        },
        ..Default::default()
    }
}
