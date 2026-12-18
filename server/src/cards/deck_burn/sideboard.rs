use super::super::builders::{
    chosen, cost, instant, on_battlefield, sorcery, triggered, vanilla, FIRST_TARGET, M1, R, W,
};
use super::creatures::noncreature_spell;
use super::texts::{
    DEFLECTING_PALM_ID, DEFLECTING_PALM_TEXT, LITHOMANTIC_BARRAGE_ID, LITHOMANTIC_BARRAGE_TEXT,
    MAGEBANE_LIZARD_ID, MAGEBANE_LIZARD_TEXT, ROILING_VORTEX_ID, ROILING_VORTEX_TEXT,
    SMASH_TO_SMITHEREENS_ID, SMASH_TO_SMITHEREENS_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::CastingRules;
use crate::game::effect::burn::{BurnAmount, BurnEffect};
use crate::game::effect::{Effect, TargetKind};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::mana::Color;
use crate::game::phases_and_steps::{BeginningStep, Phase};

const LIZARD_POWER: i32 = 1;
const LIZARD_TOUGHNESS: i32 = 4;
const BARRAGE_DAMAGE: u32 = 1;
const BARRAGE_RAISED_DAMAGE: u32 = 5;
const VORTEX_UPKEEP_DAMAGE: u32 = 1;
const VORTEX_FREE_SPELL_DAMAGE: u32 = 5;
const SMASH_DAMAGE: u32 = 3;
const LIZARD_TRIGGER: &str = "Whenever a player casts a noncreature spell, this creature deals damage to that player equal to the number of noncreature spells they've cast this turn.";
const VORTEX_UPKEEP_TRIGGER: &str =
    "At the beginning of each player's upkeep, this enchantment deals 1 damage to them.";
const VORTEX_FREE_SPELL_TRIGGER: &str = "Whenever a player casts a spell, if no mana was spent to cast that spell, this enchantment deals 5 damage to that player.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        deflecting_palm(),
        magebane_lizard(),
        lithomantic_barrage(),
        roiling_vortex(),
        smash_to_smithereens(),
    ]
}

fn damage_that_player(amount: BurnAmount) -> Effect {
    BurnEffect::DamageThatPlayer {
        amount,
        player: None,
    }
    .into()
}

/// CR 615.1, 609.7a: the source is chosen as the spell resolves.
fn deflecting_palm() -> CardDefinition {
    CardDefinition {
        rules_text: DEFLECTING_PALM_TEXT.into(),
        ..instant(
            "Deflecting Palm",
            DEFLECTING_PALM_ID,
            cost(&[R, W]),
            &[Color::Red, Color::White],
            BurnEffect::DeflectNextDamage.into(),
        )
    }
}

/// CR 608.2h: the count is read as the ability resolves.
fn magebane_lizard() -> CardDefinition {
    let punish = triggered(
        TriggerEvent::SpellCast,
        vec![noncreature_spell()],
        damage_that_player(BurnAmount::NoncreatureSpellsCastThisTurn),
        LIZARD_TRIGGER,
    );
    CardDefinition {
        rules_text: MAGEBANE_LIZARD_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![punish]),
            ..Default::default()
        },
        ..vanilla(
            "Magebane Lizard",
            MAGEBANE_LIZARD_ID,
            cost(&[M1, R]),
            &[Color::Red],
            LIZARD_POWER,
            LIZARD_TOUGHNESS,
            &["Lizard"],
        )
    }
}

/// CR 101.2: "This spell can't be countered."
fn lithomantic_barrage() -> CardDefinition {
    CardDefinition {
        rules_text: LITHOMANTIC_BARRAGE_TEXT.into(),
        casting: CastingRules {
            cant_be_countered: true,
            ..Default::default()
        },
        ..sorcery(
            "Lithomantic Barrage",
            LITHOMANTIC_BARRAGE_ID,
            cost(&[R]),
            &[Color::Red],
            BurnEffect::DamageByTargetColor {
                target: chosen(
                    FIRST_TARGET,
                    vec![TargetKind::Creature, TargetKind::Planeswalker],
                ),
                amount: BARRAGE_DAMAGE,
                raised: BARRAGE_RAISED_DAMAGE,
                colors: vec![Color::White, Color::Blue],
            }
            .into(),
        )
    }
}

/// CR 601.2h: the second ability reads the mana spent on the spell.
/// CR 119.7: the third stops life gain for the rest of the turn.
fn roiling_vortex() -> CardDefinition {
    let upkeep = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        vec![],
        damage_that_player(BurnAmount::Fixed(VORTEX_UPKEEP_DAMAGE)),
        VORTEX_UPKEEP_TRIGGER,
    );
    let free_spell = triggered(
        TriggerEvent::SpellCast,
        vec![TriggerFilter::NoManaSpent],
        damage_that_player(BurnAmount::Fixed(VORTEX_FREE_SPELL_DAMAGE)),
        VORTEX_FREE_SPELL_TRIGGER,
    );
    let no_life = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[R]))],
        BurnEffect::OpponentsCantGainLife.into(),
    );
    CardDefinition {
        name: "Roiling Vortex".into(),
        oracle_id: ROILING_VORTEX_ID.into(),
        mana_cost: Some(cost(&[M1, R])),
        colors: vec![Color::Red],
        card_types: vec![CardType::Enchantment],
        rules_text: ROILING_VORTEX_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![no_life]),
            triggered: on_battlefield(vec![upkeep, free_spell]),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// CR 608.2h: the controller is read before the artifact is destroyed.
fn smash_to_smithereens() -> CardDefinition {
    CardDefinition {
        rules_text: SMASH_TO_SMITHEREENS_TEXT.into(),
        ..instant(
            "Smash to Smithereens",
            SMASH_TO_SMITHEREENS_ID,
            cost(&[M1, R]),
            &[Color::Red],
            BurnEffect::DestroyAndDamageController {
                target: chosen(FIRST_TARGET, vec![TargetKind::Artifact]),
                amount: SMASH_DAMAGE,
            }
            .into(),
        )
    }
}
