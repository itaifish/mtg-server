use super::super::builders::{
    card_type, chosen, cost, instant, not, restricted, sorcery, B, FIRST_TARGET, M1, M2, M3, U,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AdditionalCost, AlternativeCost, CastingRules, CostComponent};
use crate::game::effect::extended::{ExtendedEffect, ExtendedTargetKind, ObjectRef};
use crate::game::effect::{ControllerFilter, Effect, Selector, TargetKind, TargetSpec};
use crate::game::mana::Color;

const DROWN_LIFE_OR_DRAW: u32 = 1;
const CLING_LIFE: u32 = 3;
const CLING_ESCAPE_CARDS: u32 = 5;
const TOXIC_DELUGE_LABEL: &str = "Pay X life";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        counterspell(),
        force_of_negation(),
        spell_snare(),
        drown_in_the_loch(),
        cling_to_dust(),
        toxic_deluge(),
    ]
}

fn counter_target(target: TargetSpec, exile: bool) -> Effect {
    if exile {
        ExtendedEffect::CounterSpellExiling {
            spell: ObjectRef::Spec(target),
        }
        .into()
    } else {
        ExtendedEffect::CounterSpell {
            spell: ObjectRef::Spec(target),
        }
        .into()
    }
}

fn counterspell() -> CardDefinition {
    CardDefinition {
        rules_text: "Counter target spell.".into(),
        ..instant(
            "Counterspell",
            "cc187110-1148-4090-bbb8-e205694a39f5",
            cost(&[U, U]),
            &[Color::Blue],
            counter_target(chosen(FIRST_TARGET, vec![TargetKind::Spell]), false),
        )
    }
}

fn spell_snare() -> CardDefinition {
    let mana_value_two = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![crate::game::effect::Filter::ManaValueEqual(2)],
    );
    CardDefinition {
        rules_text: "Counter target spell with mana value 2.".into(),
        ..instant(
            "Spell Snare",
            "38877c68-b69b-4ee1-8e8f-5137a184a8f7",
            cost(&[U]),
            &[Color::Blue],
            counter_target(chosen(FIRST_TARGET, vec![mana_value_two]), false),
        )
    }
}

fn force_of_negation() -> CardDefinition {
    let noncreature_spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![not(card_type(CardType::Creature))],
    );
    CardDefinition {
        rules_text: "If it's not your turn, you may exile a blue card from your hand rather than pay this spell's mana cost.\nCounter target noncreature spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard.".into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::pitch(vec![Color::Blue])],
            ..Default::default()
        },
        ..instant(
            "Force of Negation",
            "ac2173f9-f223-440a-9231-fd98762bdc6f",
            cost(&[M1, U, U]),
            &[Color::Blue],
            counter_target(chosen(FIRST_TARGET, vec![noncreature_spell]), true),
        )
    }
}

fn drown_in_the_loch() -> CardDefinition {
    let within_graveyard_size =
        || vec![crate::game::effect::Filter::ManaValueAtMostControllerGraveyard];
    let spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        within_graveyard_size(),
    );
    let creature = restricted(
        TargetKind::Creature,
        ControllerFilter::Any,
        within_graveyard_size(),
    );
    CardDefinition {
        rules_text: "Choose one —\n• Counter target spell with mana value less than or equal to the number of cards in its controller's graveyard.\n• Destroy target creature with mana value less than or equal to the number of cards in its controller's graveyard.".into(),
        ..instant(
            "Drown in the Loch",
            "0f264e5b-264e-4e97-9a8d-8ae1d6a286ce",
            cost(&[U, B]),
            &[Color::Blue, Color::Black],
            ExtendedEffect::DrownInTheLoch {
                target: chosen(FIRST_TARGET, vec![spell, creature]),
            }
            .into(),
        )
    }
}

fn cling_to_dust() -> CardDefinition {
    CardDefinition {
        rules_text: "Exile target card from a graveyard. If it was a creature card, you gain 3 life. Otherwise, you draw a card.\nEscape—{3}{B}, Exile five other cards from your graveyard. (You may cast this card from your graveyard for its escape cost.)".into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::escape(
                cost(&[M3, B]),
                CLING_ESCAPE_CARDS,
            )],
            ..Default::default()
        },
        ..instant(
            "Cling to Dust",
            "9c44e556-4c7a-48bf-a108-c584f69c2cfa",
            cost(&[B]),
            &[Color::Black],
            ExtendedEffect::ExileGraveyardCard {
                target: chosen(
                    FIRST_TARGET,
                    vec![TargetKind::Extended(ExtendedTargetKind::CardInGraveyard)],
                ),
                life_if_creature: CLING_LIFE,
                draw_if_noncreature: DROWN_LIFE_OR_DRAW,
            }
            .into(),
        )
    }
}

fn toxic_deluge() -> CardDefinition {
    let creatures = TargetSpec::Each(Selector::Creatures {
        controller: ControllerFilter::Any,
        filters: vec![],
    });
    CardDefinition {
        rules_text: "As an additional cost to cast this spell, pay X life.\nAll creatures get -X/-X until end of turn.".into(),
        casting: CastingRules {
            additional_costs: vec![AdditionalCost {
                label: TOXIC_DELUGE_LABEL.into(),
                optional: false,
                mana: None,
                components: vec![CostComponent::PayLifeX],
            }],
            announces_x: true,
            ..Default::default()
        },
        ..sorcery(
            "Toxic Deluge",
            "afaef788-34d1-460b-b884-9d7ae6ddeb18",
            cost(&[M2, B]),
            &[Color::Black],
            ExtendedEffect::ModifyPowerToughnessByX {
                target: creatures,
                power_per_x: -1,
                toughness_per_x: -1,
            }
            .into(),
        )
    }
}
