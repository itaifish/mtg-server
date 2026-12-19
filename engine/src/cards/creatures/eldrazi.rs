use super::super::builders::{cost, on_battlefield, vanilla, C, FIRST_TARGET, M10, M2, M3, M5, R};
use crate::game::ability::{Abilities, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::CastingRules;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, PlayerRef};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, Selector, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::zone::ZoneType;

use super::{
    chosen, colored_permanent, colorless, create_token, eldrazi_spawn, enters_battlefield, filter,
    keywords, not, restricted, target_opponent, this_attacks, this_enters, triggered, when_cast,
    ONE,
};

const SECOND_TARGET: usize = 1;
const ULAMOG_EXILED_CARDS: u32 = 20;
const ELDRAZI: &str = "Eldrazi";

pub(super) fn glaring_fleshraker() -> CardDefinition {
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

pub(super) fn thought_knot_seer() -> CardDefinition {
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

pub(super) fn devourer_of_destiny() -> CardDefinition {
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

pub(super) fn ulamog_the_ceaseless_hunger() -> CardDefinition {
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

pub(super) fn obsidian_charmaw() -> CardDefinition {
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
