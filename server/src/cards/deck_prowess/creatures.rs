use std::collections::{BTreeMap, HashMap};

use super::super::builders::{cost, on_battlefield, triggered, vanilla, M1, R};
use super::super::deck_rakdos::DELIRIUM_CARD_TYPES;
use crate::game::ability::{
    noncreature_spell_cast, source_gets_until_end_of_turn, Abilities, AbilityCost,
    ActivatedAbility, StaticAbility,
};
use crate::game::card::CardDefinition;
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::effect::tempo::TempoEffect;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaCost};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const CHANNELER_DELIRIUM_BONUS: i32 = 2;
const SHOW_OFF_POWER_BONUS: i32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        monastery_swiftspear(),
        dragons_rage_channeler(),
        slickshot_show_off(),
    ]
}

fn monastery_swiftspear() -> CardDefinition {
    CardDefinition {
        rules_text: "Haste\nProwess (Whenever you cast a noncreature spell, this creature gets +1/+1 until end of turn.)".into(),
        keywords: BTreeMap::from([(Keyword::Haste, ONE), (Keyword::Prowess, ONE)]),
        ..vanilla(
            "Monastery Swiftspear",
            "dafd2713-d1bc-474b-b390-d2ff20b5375e",
            cost(&[R]),
            &[Color::Red],
            1,
            2,
            &["Human", "Monk"],
        )
    }
}

/// "As long as there are four or more card types among cards in your
/// graveyard, this creature [modification]."
fn with_delirium(layer: Layer, modification: Modification) -> StaticAbility {
    StaticContinuous {
        layer,
        affected: AffectedSelector::Source,
        modification,
        condition: Some(StaticCondition::CardTypesInGraveyardAtLeast(
            DELIRIUM_CARD_TYPES,
        )),
    }
    .into()
}

fn dragons_rage_channeler() -> CardDefinition {
    let surveil = triggered(
        TriggerEvent::SpellCast,
        noncreature_spell_cast(),
        Effect::Surveil {
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
        "Whenever you cast a noncreature spell, surveil 1.",
    );
    CardDefinition {
        rules_text: "Whenever you cast a noncreature spell, surveil 1. (Look at the top card of your library. You may put that card into your graveyard.)\nDelirium — As long as there are four or more card types among cards in your graveyard, this creature gets +2/+2, has flying, and attacks each combat if able.".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![surveil]),
            static_abilities: on_battlefield(vec![
                with_delirium(
                    Layer::PowerToughnessC,
                    Modification::ModifyPT {
                        power: CHANNELER_DELIRIUM_BONUS,
                        toughness: CHANNELER_DELIRIUM_BONUS,
                    },
                ),
                with_delirium(Layer::Ability, Modification::AddKeyword(Keyword::Flying)),
                with_delirium(
                    Layer::Ability,
                    Modification::AddKeyword(Keyword::AttacksEachCombat),
                ),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Dragon's Rage Channeler",
            "0c016ccc-a341-4b76-87ba-69c639d2746d",
            cost(&[R]),
            &[Color::Red],
            1,
            1,
            &["Human", "Shaman"],
        )
    }
}

/// CR 702.170a: "Plot [cost]" means "Any time you have priority during
/// your main phase while the stack is empty, you may exile this card from
/// your hand and pay [cost]. It becomes a plotted card." CR 116.2k: it is
/// a special action.
fn plot(mana: ManaCost) -> HashMap<ZoneType, Vec<ActivatedAbility>> {
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(mana), AbilityCost::ExileSelf],
        TempoEffect::PlotSource.into(),
    )
    .only_as_sorcery()
    .without_stack();
    HashMap::from([(ZoneType::Hand, vec![ability])])
}

fn slickshot_show_off() -> CardDefinition {
    let grows = triggered(
        TriggerEvent::SpellCast,
        noncreature_spell_cast(),
        source_gets_until_end_of_turn(SHOW_OFF_POWER_BONUS, 0).into(),
        "Whenever you cast a noncreature spell, this creature gets +2/+0 until end of turn.",
    );
    CardDefinition {
        rules_text: "Flying, haste\nWhenever you cast a noncreature spell, this creature gets +2/+0 until end of turn.\nPlot {1}{R} (You may pay {1}{R} and exile this card from your hand. Cast it as a sorcery on a later turn without paying its mana cost. Plot only as a sorcery.)".into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE), (Keyword::Haste, ONE)]),
        abilities: Abilities {
            activated: plot(cost(&[M1, R])),
            triggered: on_battlefield(vec![grows]),
            ..Default::default()
        },
        ..vanilla(
            "Slickshot Show-Off",
            "74c7a029-59aa-4511-8e4c-f8f167cda4e2",
            cost(&[M1, R]),
            &[Color::Red],
            1,
            2,
            &["Bird", "Wizard"],
        )
    }
}
