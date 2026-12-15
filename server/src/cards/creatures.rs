use std::collections::{BTreeMap, HashMap};

use super::builders::{cost, on_battlefield, subtypes, vanilla, FIRST_TARGET, M1, M2, M3, R, W};
use super::tokens;
use crate::game::ability::{
    Abilities, AbilityCost, AbilityEffect, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{CastWindow, Duration, Layer, Modification, RuleAbility};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{
    EffectMode, ExtendedCondition, ExtendedEffect, ExtendedFilter, ExtendedTargetKind, PlayerCost,
    PlayerRef,
};
use crate::game::effect::{
    target_requirements, Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector,
    TargetKind, TargetSpec, TokenDefinition, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaProduction, ManaSymbol, ManaType};
use crate::game::phases_and_steps::{BeginningStep, EndingStep, Phase};
use crate::game::zone::ZoneType;

pub(super) const C: ManaSymbol = ManaSymbol::Colorless;
const M5: ManaSymbol = ManaSymbol::Generic(5);
const M10: ManaSymbol = ManaSymbol::Generic(10);

const SECOND_TARGET: usize = 1;
const ONE: Value = Value::Constant(1);
const GUIDE_ENERGY_COST: u32 = 3;
const GUIDE_COUNTERS: u32 = 2;
const MOBILIZE_COUNT: u32 = 2;
const ULAMOG_EXILED_CARDS: u32 = 20;
const KIRK_MODES_WITH_CARDS_IN_HAND: u32 = 1;
const ANGEL: &str = "Angel";
const ELDRAZI: &str = "Eldrazi";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        guide_of_souls(),
        voice_of_victory(),
        ragavan_nimble_pilferer(),
        captain_james_t_kirk(),
        ocelot_pride(),
        glaring_fleshraker(),
        thought_knot_seer(),
        devourer_of_destiny(),
        ulamog_the_ceaseless_hunger(),
        obsidian_charmaw(),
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

/// CR 508.1m: "whenever this creature attacks".
fn this_attacks(effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        effect,
        description,
    )
}

/// CR 603.6a: "when this creature enters".
fn this_enters(effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        enters_battlefield(),
        vec![TriggerFilter::IsSelf],
        effect,
        description,
    )
}

/// CR 113.6k: "when you cast this spell" functions on the stack.
fn when_cast(effect: Effect, description: &str) -> HashMap<ZoneType, Vec<TriggeredAbility>> {
    HashMap::from([(
        ZoneType::Stack,
        vec![triggered(
            TriggerEvent::SpellCast,
            vec![TriggerFilter::IsSelf],
            effect,
            description,
        )],
    )])
}

fn keywords(printed: &[Keyword]) -> BTreeMap<Keyword, u32> {
    printed
        .iter()
        .cloned()
        .map(|keyword| (keyword, 1))
        .collect()
}

fn chosen(index: usize, kind: TargetKind) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: vec![kind],
    }
}

fn restricted(kind: TargetKind, controller: ControllerFilter, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller,
        filters,
    })
}

pub(super) fn filter(extended: ExtendedFilter) -> Filter {
    Filter::Extended(extended)
}

pub(super) fn not(extended: ExtendedFilter) -> Filter {
    filter(ExtendedFilter::Not(Box::new(filter(extended))))
}

/// CR 105.2c: a colorless object has no color.
pub(super) fn colorless() -> Filter {
    not(ExtendedFilter::Colored)
}

/// "Target permanent that's one or more colors."
fn colored_permanent() -> TargetKind {
    restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::Colored)],
    )
}

/// "Target opponent", for the nodes that name the target as a player.
fn target_opponent(index: usize) -> Effect {
    ExtendedEffect::DeclareTarget {
        index,
        kinds: vec![TargetKind::Extended(ExtendedTargetKind::Opponent)],
    }
    .into()
}

fn creature_token(name: &str, color: Option<Color>, power: i32, toughness: i32) -> TokenDefinition {
    TokenDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        subtypes: name.split(' ').map(String::from).collect(),
        colors: color.into_iter().collect(),
        power: Some(power),
        toughness: Some(toughness),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

fn create_token(token: TokenDefinition, count: Value, player: PlayerSpec) -> Effect {
    Effect::CreateToken {
        token: TokenSource::Defined(token),
        count,
        player,
    }
}

/// A 0/1 colorless Eldrazi Spawn creature token with "Sacrifice this
/// token: Add {C}."
pub(super) fn eldrazi_spawn() -> TokenDefinition {
    let sacrifice_for_mana = ActivatedAbility {
        costs: vec![AbilityCost::SacrificeSelf],
        effect: AbilityEffect::AddMana(vec![ManaProduction::new(ManaType::Colorless, 1)]),
        is_mana_ability: true,
        activate_only_as_sorcery: false,
        target_optional: false,
    };
    TokenDefinition {
        abilities: Abilities {
            activated: on_battlefield(vec![sacrifice_for_mana]),
            ..Default::default()
        },
        ..creature_token("Eldrazi Spawn", None, 0, 1)
    }
}

fn guide_of_souls() -> CardDefinition {
    let attacking_creature = || {
        chosen(
            FIRST_TARGET,
            restricted(
                TargetKind::Creature,
                ControllerFilter::Any,
                vec![filter(ExtendedFilter::Attacking)],
            ),
        )
    };
    // CR 613.1d: it is an Angel while it stays on the battlefield.
    let becomes_an_angel = ExtendedEffect::Continuous {
        target: attacking_creature(),
        layer: Layer::Type,
        modification: Modification::AddTypes {
            card_types: vec![],
            subtypes: subtypes(&[ANGEL]),
            supertypes: vec![],
        },
        duration: Duration::Indefinite,
    };
    let when_you_do = Effect::Sequence(vec![
        Effect::AddCounters {
            target: attacking_creature(),
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(GUIDE_COUNTERS),
        },
        Effect::AddCounters {
            target: attacking_creature(),
            counter: CounterType::Flying,
            count: ONE,
        },
        becomes_an_angel.into(),
    ]);
    let triggered = on_battlefield(vec![
        triggered(
            enters_battlefield(),
            vec![
                TriggerFilter::ObjectMatches(vec![filter(ExtendedFilter::CardType(
                    CardType::Creature,
                ))]),
                TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
                TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            ],
            Effect::Sequence(vec![
                Effect::GainLife {
                    amount: ONE,
                    player: PlayerSpec::Controller,
                },
                Effect::GainEnergy {
                    amount: ONE,
                    player: PlayerSpec::Controller,
                },
            ]),
            "Whenever another creature you control enters, you gain 1 life and get {E}.",
        ),
        triggered(
            TriggerEvent::Attacks,
            vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
            ExtendedEffect::MayPay {
                cost: PlayerCost::Energy(GUIDE_ENERGY_COST),
                then: when_you_do,
                description: "When you do, put two +1/+1 counters and a flying counter on target \
                              attacking creature. It becomes an Angel in addition to its other \
                              types."
                    .into(),
            }
            .into(),
            "Whenever you attack, you may pay {E}{E}{E}.",
        ),
    ]);
    CardDefinition {
        rules_text: "Whenever another creature you control enters, you gain 1 life and get {E}.\n\
                     Whenever you attack, you may pay {E}{E}{E}. When you do, put two +1/+1 \
                     counters and a flying counter on target attacking creature. It becomes an \
                     Angel in addition to its other types."
            .into(),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..vanilla(
            "Guide of Souls",
            "b304ac72-7f40-40de-b8d6-6392909b6029",
            cost(&[W]),
            &[Color::White],
            1,
            2,
            &["Human", "Cleric"],
        )
    }
}

fn voice_of_victory() -> CardDefinition {
    let no_spells_on_your_turn: StaticAbility = RuleAbility::CantCastSpells {
        who: TriggerPlayerRef::Opponent,
        window: CastWindow::DuringYourTurn,
    }
    .into();
    CardDefinition {
        rules_text: "Mobilize 2\nYour opponents can't cast spells during your turn.".into(),
        keywords: keywords(&[Keyword::Mobilize]),
        abilities: Abilities {
            triggered: on_battlefield(vec![this_attacks(
                ExtendedEffect::Mobilize {
                    count: MOBILIZE_COUNT,
                }
                .into(),
                "Mobilize 2",
            )]),
            static_abilities: on_battlefield(vec![no_spells_on_your_turn]),
            ..Default::default()
        },
        ..vanilla(
            "Voice of Victory",
            "b12cbda1-ac09-49eb-96b3-a4df27bc37ea",
            cost(&[M1, W]),
            &[Color::White],
            1,
            3,
            &["Human", "Bard"],
        )
    }
}

// TODO: "create a Treasure token", which needs a mana ability that adds
// one mana of any color.
fn ragavan_nimble_pilferer() -> CardDefinition {
    let pilfer = triggered(
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsSelf,
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
        ],
        Effect::Sequence(vec![
            create_token(tokens::treasure(), ONE, PlayerSpec::Controller),
            ExtendedEffect::ExileTopOfLibrary {
                player: PlayerRef::EventPlayer,
                count: 1,
                may_cast: true,
            }
            .into(),
        ]),
        "Whenever Ragavan deals combat damage to a player, create a Treasure token and exile the \
         top card of that player's library. Until end of turn, you may cast that card.",
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: "Whenever Ragavan deals combat damage to a player, create a Treasure token \
                     and exile the top card of that player's library. Until end of turn, you may \
                     cast that card.\nDash {1}{R}"
            .into(),
        keywords: keywords(&[Keyword::Dash]),
        abilities: Abilities {
            triggered: on_battlefield(vec![pilfer]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::dash(cost(&[M1, R]))],
            ..Default::default()
        },
        ..vanilla(
            "Ragavan, Nimble Pilferer",
            "37108cd4-bbab-4ce3-9ed6-f60e8422e703",
            cost(&[R]),
            &[Color::Red],
            2,
            1,
            &["Monkey", "Pirate"],
        )
    }
}

/// CR 700.2: "Choose one. If you have no cards in hand, choose one or more
/// instead." The modes are chosen as the ability resolves.
fn kirk_modes() -> Effect {
    let modes = vec![
        EffectMode {
            label: "Discard a card, then draw a card.".into(),
            effect: Effect::Sequence(vec![
                Effect::Discard {
                    count: ONE,
                    player: PlayerSpec::Controller,
                },
                Effect::DrawCards {
                    count: ONE,
                    player: PlayerSpec::Controller,
                },
            ]),
        },
        EffectMode {
            label: "Create a 1/1 red Officer creature token.".into(),
            effect: create_token(
                creature_token("Officer", Some(Color::Red), 1, 1),
                ONE,
                PlayerSpec::Controller,
            ),
        },
        EffectMode {
            label: "Creatures you control get +1/+0 until end of turn.".into(),
            effect: ExtendedEffect::Continuous {
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::You,
                    filters: vec![],
                }),
                layer: Layer::PowerToughnessC,
                modification: Modification::ModifyPT {
                    power: 1,
                    toughness: 0,
                },
                duration: Duration::UntilEndOfTurn,
            }
            .into(),
        },
    ];
    let choose = |max: u32| -> Effect {
        ExtendedEffect::ChooseModes {
            min: 1,
            max,
            modes: modes.clone(),
        }
        .into()
    };
    let every_mode = u32::try_from(modes.len()).unwrap_or(u32::MAX);
    Effect::Conditional {
        condition: Condition::Extended(ExtendedCondition::HandEmpty),
        then_effect: Box::new(choose(every_mode)),
        else_effect: Some(Box::new(choose(KIRK_MODES_WITH_CARDS_IN_HAND))),
    }
}

fn captain_james_t_kirk() -> CardDefinition {
    const DESCRIPTION: &str = "Whenever Captain Kirk enters or attacks, choose one. If you have \
                               no cards in hand, choose one or more instead.";
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: format!(
            "{DESCRIPTION}\n• Discard a card, then draw a card.\n• Create a 1/1 red Officer \
             creature token.\n• Creatures you control get +1/+0 until end of turn."
        ),
        abilities: Abilities {
            triggered: on_battlefield(vec![
                this_enters(kirk_modes(), DESCRIPTION),
                this_attacks(kirk_modes(), DESCRIPTION),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Captain James T. Kirk",
            "19edde54-153f-46b8-8a8d-a20fdef0667f",
            cost(&[M2, R]),
            &[Color::Red],
            2,
            2,
            &["Human", "Officer"],
        )
    }
}

// CR 702.131c: the city's blessing is a permanent designation.
fn ocelot_pride() -> CardDefinition {
    let end_step = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::InterveningIf(Condition::Extended(
                ExtendedCondition::GainedLifeThisTurn,
            )),
        ],
        Effect::Sequence(vec![
            create_token(
                creature_token("Cat", Some(Color::White), 1, 1),
                ONE,
                PlayerSpec::Controller,
            ),
            Effect::Conditional {
                condition: Condition::Extended(ExtendedCondition::HasCityBlessing),
                then_effect: Box::new(
                    ExtendedEffect::CreateTokenCopies {
                        selector: Selector::Permanents {
                            controller: ControllerFilter::You,
                            filters: vec![
                                Filter::Extended(ExtendedFilter::Token),
                                Filter::Extended(ExtendedFilter::EnteredThisTurn),
                            ],
                        },
                    }
                    .into(),
                ),
                else_effect: None,
            },
        ]),
        "At the beginning of your end step, if you gained life this turn, create a 1/1 white Cat \
         creature token. Then if you have the city's blessing, for each token you control that \
         entered this turn, create a token that's a copy of it.",
    );
    CardDefinition {
        rules_text: "First strike, lifelink\nAscend\nAt the beginning of your end step, if you \
                     gained life this turn, create a 1/1 white Cat creature token. Then if you \
                     have the city's blessing, for each token you control that entered this \
                     turn, create a token that's a copy of it."
            .into(),
        keywords: keywords(&[Keyword::FirstStrike, Keyword::Lifelink, Keyword::Ascend]),
        abilities: Abilities {
            triggered: on_battlefield(vec![end_step]),
            ..Default::default()
        },
        ..vanilla(
            "Ocelot Pride",
            "b4ce2c8f-a19c-461e-8a2e-0ec2bd3ebca3",
            cost(&[W]),
            &[Color::White],
            1,
            1,
            &["Cat"],
        )
    }
}

fn glaring_fleshraker() -> CardDefinition {
    let spawn = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![colorless()]),
        ],
        create_token(eldrazi_spawn(), ONE, PlayerSpec::Controller),
        "Whenever you cast a colorless spell, create a 0/1 colorless Eldrazi Spawn creature \
         token with \"Sacrifice this token: Add {C}.\"",
    );
    let rake = triggered(
        enters_battlefield(),
        vec![
            TriggerFilter::ObjectMatches(vec![
                filter(ExtendedFilter::CardType(CardType::Creature)),
                colorless(),
            ]),
            TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
        ],
        ExtendedEffect::DamagePlayers {
            amount: ONE,
            player: PlayerSpec::Opponent,
        }
        .into(),
        "Whenever another colorless creature you control enters, this creature deals 1 damage \
         to each opponent.",
    );
    CardDefinition {
        rules_text: "Whenever you cast a colorless spell, create a 0/1 colorless Eldrazi Spawn \
                     creature token with \"Sacrifice this token: Add {C}.\"\nWhenever another \
                     colorless creature you control enters, this creature deals 1 damage to each \
                     opponent."
            .into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![spawn, rake]),
            ..Default::default()
        },
        ..vanilla(
            "Glaring Fleshraker",
            "0ffce5e0-6b1d-4d1a-9318-1a1a219df532",
            cost(&[M2, C]),
            &[],
            2,
            2,
            &[ELDRAZI, "Drone"],
        )
    }
}

fn thought_knot_seer() -> CardDefinition {
    let enters = this_enters(
        Effect::Sequence(vec![
            target_opponent(FIRST_TARGET),
            ExtendedEffect::ChooseFromHand {
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
                filters: vec![not(ExtendedFilter::CardType(CardType::Land))],
                destination: ZoneType::Exile,
            }
            .into(),
        ]),
        "When this creature enters, target opponent reveals their hand. You choose a nonland \
         card from it and exile that card.",
    );
    // CR 603.10a: it triggers from the battlefield as it leaves.
    let leaves = triggered(
        TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        Effect::Sequence(vec![
            target_opponent(FIRST_TARGET),
            Effect::DrawCards {
                count: ONE,
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            },
        ]),
        "When this creature leaves the battlefield, target opponent draws a card.",
    );
    CardDefinition {
        rules_text: "When this creature enters, target opponent reveals their hand. You choose \
                     a nonland card from it and exile that card.\nWhen this creature leaves the \
                     battlefield, target opponent draws a card."
            .into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters, leaves]),
            ..Default::default()
        },
        ..vanilla(
            "Thought-Knot Seer",
            "cef7396d-2168-4282-bf38-670ca9eebd91",
            cost(&[M3, C]),
            &[],
            4,
            4,
            &[ELDRAZI],
        )
    }
}

// TODO: "You may reveal this card from your opening hand. If you do, at the
// beginning of your first upkeep, look at the top four cards of your
// library. You may put one of those cards back on top of your library.
// Exile the rest." It needs an action before the first turn.
fn devourer_of_destiny() -> CardDefinition {
    const CAST_TRIGGER: &str =
        "When you cast this spell, exile target permanent that's one or more colors.";
    let opening_hand = TriggeredAbility {
        trigger: TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        filters: vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::FirstUpkeep,
            TriggerFilter::SourceRevealedFromOpeningHand,
        ],
        effect: ExtendedEffect::DevourerUpkeep.into(),
        needs_targets: false,
        target_optional: false,
        description: "At the beginning of your first upkeep, look at the top four cards of \
                      your library. You may put one of those cards back on top of your \
                      library. Exile the rest."
            .into(),
    };
    let mut triggered = when_cast(
        Effect::Exile {
            target: chosen(FIRST_TARGET, colored_permanent()),
        },
        CAST_TRIGGER,
    );
    triggered.insert(ZoneType::Hand, vec![opening_hand]);
    CardDefinition {
        rules_text: format!(
            "You may reveal this card from your opening hand. If you do, at the beginning of \
             your first upkeep, look at the top four cards of your library. You may put one of \
             those cards back on top of your library. Exile the rest.\n{CAST_TRIGGER}"
        ),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..vanilla(
            "Devourer of Destiny",
            "89215e6d-ebe7-4eb0-9999-11ee2e6eb1d2",
            cost(&[M5, C, C]),
            &[],
            6,
            6,
            &[ELDRAZI],
        )
    }
}

fn ulamog_the_ceaseless_hunger() -> CardDefinition {
    const CAST_TRIGGER: &str = "When you cast this spell, exile two target permanents.";
    const ATTACK_TRIGGER: &str = "Whenever Ulamog attacks, defending player exiles the top \
                                  twenty cards of their library.";
    let mut triggered = when_cast(
        Effect::Sequence(vec![
            Effect::Exile {
                target: chosen(FIRST_TARGET, TargetKind::Permanent),
            },
            Effect::Exile {
                target: chosen(SECOND_TARGET, TargetKind::Permanent),
            },
        ]),
        CAST_TRIGGER,
    );
    triggered.extend(on_battlefield(vec![this_attacks(
        ExtendedEffect::ExileTopOfLibrary {
            player: PlayerRef::DefendingPlayer,
            count: ULAMOG_EXILED_CARDS,
            may_cast: false,
        }
        .into(),
        ATTACK_TRIGGER,
    )]));
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: format!("{CAST_TRIGGER}\nIndestructible\n{ATTACK_TRIGGER}"),
        keywords: keywords(&[Keyword::Indestructible]),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..vanilla(
            "Ulamog, the Ceaseless Hunger",
            "0bfa4512-e35a-4c93-b324-80ec659f5a97",
            cost(&[M10]),
            &[],
            10,
            10,
            &[ELDRAZI],
        )
    }
}

fn obsidian_charmaw() -> CardDefinition {
    let colorless_lands = Selector::Permanents {
        controller: ControllerFilter::Opponent,
        filters: vec![
            filter(ExtendedFilter::CardType(CardType::Land)),
            filter(ExtendedFilter::ProducesMana(ManaType::Colorless)),
        ],
    };
    let nonbasic_land = restricted(
        TargetKind::Land,
        ControllerFilter::Opponent,
        vec![not(ExtendedFilter::Supertype(Supertype::Basic))],
    );
    CardDefinition {
        rules_text: "This spell costs {1} less to cast for each land your opponents control \
                     that could produce {C}.\nFlying\nWhen this creature enters, destroy target \
                     nonbasic land an opponent controls."
            .into(),
        keywords: keywords(&[Keyword::Flying]),
        abilities: Abilities {
            triggered: on_battlefield(vec![this_enters(
                Effect::Destroy {
                    target: chosen(FIRST_TARGET, nonbasic_land),
                },
                "When this creature enters, destroy target nonbasic land an opponent controls.",
            )]),
            ..Default::default()
        },
        casting: CastingRules {
            generic_reduction: Some(Value::Count(colorless_lands)),
            ..Default::default()
        },
        ..vanilla(
            "Obsidian Charmaw",
            "c995bc01-f278-4088-9ae2-1b50f87b2a61",
            cost(&[M3, R, R]),
            &[Color::Red],
            4,
            4,
            &["Dragon"],
        )
    }
}
