use super::super::builders::{
    chosen, cost, filter, instant, on_battlefield, restricted, sorcery, FIRST_TARGET, M1, M2, U, W,
};
use super::super::deck_affinity::pay_life_or_tapped;
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{CastingRules, TargetReduction};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ObjectRef};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, TargetKind, TargetSpec,
    Value,
};
use crate::game::mana::{Color, ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

const PREORDAIN_SCRY: u32 = 2;
const UNDOING_DRAW: u32 = 7;
const AMBUSH_DAMAGE: u32 = 3;
const FIELD_LIFE: u32 = 3;
/// Mystical Dispute: "unless its controller pays {3}".
const DISPUTE_TAX: ManaSymbol = ManaSymbol::Generic(3);
const DISPUTE_REDUCTION: u32 = 2;
const ONE: u32 = 1;
const ERODE_SEARCH: &str =
    "Search your library for a basic land card, put it onto the battlefield tapped, then shuffle";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        preordain(),
        days_undoing(),
        erode(),
        razorgrass_ambush(),
        silence(),
        mystical_dispute(),
        supreme_verdict(),
    ]
}

fn preordain() -> CardDefinition {
    CardDefinition {
        rules_text: "Scry 2, then draw a card. (To scry 2, look at the top two cards of your library, then put any number of them on the bottom and the rest on top in any order.)".into(),
        ..sorcery(
            "Preordain",
            "ac641490-ca14-48d7-8cc4-b69ce984befa",
            cost(&[U]),
            &[Color::Blue],
            Effect::Sequence(vec![
                Effect::Scry {
                    count: Value::Constant(PREORDAIN_SCRY),
                    player: PlayerSpec::Controller,
                },
                Effect::DrawCards {
                    count: Value::Constant(ONE),
                    player: PlayerSpec::Controller,
                },
            ]),
        )
    }
}

fn days_undoing() -> CardDefinition {
    CardDefinition {
        rules_text: "Each player shuffles their hand and graveyard into their library, then draws seven cards. If it's your turn, end the turn. (Exile all spells and abilities from the stack, including this card. Discard down to your maximum hand size. Damage wears off, and \"this turn\" and \"until end of turn\" effects end.)".into(),
        ..sorcery(
            "Day's Undoing",
            "810a6cf5-e9f4-48e1-8e06-3e0af85633ce",
            cost(&[M2, U]),
            &[Color::Blue],
            Effect::Sequence(vec![
                ControlEffect::ShuffleHandAndGraveyardIntoLibrary {
                    player: PlayerSpec::Each,
                }
                .into(),
                Effect::DrawCards {
                    count: Value::Constant(UNDOING_DRAW),
                    player: PlayerSpec::Each,
                },
                ControlEffect::EndTheTurnIfYours.into(),
            ]),
        )
    }
}

fn erode() -> CardDefinition {
    let target = || {
        chosen(
            FIRST_TARGET,
            vec![TargetKind::Creature, TargetKind::Planeswalker],
        )
    };
    let search = Effect::SearchLibrary {
        filter: LibraryFilter {
            card_types: vec![CardType::Land],
            basic: true,
            ..Default::default()
        },
        destination: ZoneType::Battlefield,
        count: ONE,
        reveal: false,
        tapped: true,
        shuffle: true,
    };
    CardDefinition {
        rules_text: "Destroy target creature or planeswalker. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.".into(),
        ..instant(
            "Erode",
            "2e467fab-e808-44d3-99bf-e3621baeb7cb",
            cost(&[W]),
            &[Color::White],
            ControlEffect::ForTargetController {
                target: target(),
                first: Box::new(Effect::Destroy { target: target() }),
                then: Box::new(
                    ExtendedEffect::May {
                        effect: search,
                        description: ERODE_SEARCH.into(),
                    }
                    .into(),
                ),
                power_as_x: false,
            }
            .into(),
        )
    }
}

/// CR 712.1, 712.12: the front face is the instant, and the back face is a
/// land that is played in place of casting the front.
fn razorgrass_ambush() -> CardDefinition {
    let razorgrass_field = CardDefinition {
        name: "Razorgrass Field".into(),
        oracle_id: "5da954fa-9001-4557-825c-1462035d21ed".into(),
        card_types: vec![CardType::Land],
        rules_text: "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {W}.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::White)]),
            static_abilities: on_battlefield(vec![pay_life_or_tapped(FIELD_LIFE)]),
            ..Default::default()
        },
        modal: true,
        ..Default::default()
    };
    let attacking_or_blocking = restricted(
        TargetKind::Creature,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::AnyOf(vec![
            filter(ExtendedFilter::Attacking),
            filter(ExtendedFilter::Blocking),
        ]))],
    );
    CardDefinition {
        rules_text: "Razorgrass Ambush deals 3 damage to target attacking or blocking creature."
            .into(),
        back_face: Some(Box::new(razorgrass_field)),
        modal: true,
        ..instant(
            "Razorgrass Ambush",
            "5da954fa-9001-4557-825c-1462035d21ed",
            cost(&[M1, W]),
            &[Color::White],
            Effect::DealDamage {
                amount: Value::Constant(AMBUSH_DAMAGE),
                target: chosen(FIRST_TARGET, vec![attacking_or_blocking]),
            },
        )
    }
}

fn silence() -> CardDefinition {
    CardDefinition {
        rules_text: "Your opponents can't cast spells this turn.".into(),
        ..instant(
            "Silence",
            "8aed54cb-d1bb-45ad-adbe-38e55d84ff31",
            cost(&[W]),
            &[Color::White],
            ExtendedEffect::PlayerCantCastSpells {
                player: PlayerSpec::Opponent,
            }
            .into(),
        )
    }
}

fn mystical_dispute() -> CardDefinition {
    CardDefinition {
        rules_text: "This spell costs {2} less to cast if it targets a blue spell.\nCounter target spell unless its controller pays {3}.".into(),
        casting: CastingRules {
            target_reduction: Some(TargetReduction {
                amount: DISPUTE_REDUCTION,
                filters: vec![Filter::HasColor(Color::Blue)],
            }),
            ..Default::default()
        },
        ..instant(
            "Mystical Dispute",
            "48390b8d-db41-48a5-9bac-316660ab7252",
            cost(&[M2, U]),
            &[Color::Blue],
            ExtendedEffect::CounterUnlessPays {
                entry: ObjectRef::Spec(chosen(FIRST_TARGET, vec![TargetKind::Spell])),
                cost: cost(&[DISPUTE_TAX]),
            }
            .into(),
        )
    }
}

fn supreme_verdict() -> CardDefinition {
    CardDefinition {
        rules_text: "This spell can't be countered.\nDestroy all creatures.".into(),
        casting: CastingRules {
            cant_be_countered: true,
            ..Default::default()
        },
        ..sorcery(
            "Supreme Verdict",
            "0230de18-8d15-4cfa-9d42-7ccddd9f9570",
            cost(&[M1, W, W, U]),
            &[Color::Blue, Color::White],
            Effect::Destroy {
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::Any,
                    filters: vec![],
                }),
            },
        )
    }
}
