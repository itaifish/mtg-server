use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, not, on_battlefield, triggered, vanilla, FIRST_TARGET, M5, R,
};
use super::controlled_by;
use super::texts::{
    CHANDRAS_INCINERATOR_ID, CHANDRAS_INCINERATOR_TEXT, EIDOLON_OF_THE_GREAT_REVEL_ID,
    EIDOLON_OF_THE_GREAT_REVEL_TEXT, GOBLIN_GUIDE_ID, GOBLIN_GUIDE_TEXT,
};
use crate::game::ability::Abilities;
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::CastingRules;
use crate::game::effect::burn::{BurnAmount, BurnEffect};
use crate::game::effect::extended::{ExtendedValue, TargetController};
use crate::game::effect::{Filter, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const GUIDE_SIZE: i32 = 2;
const EIDOLON_SIZE: i32 = 2;
const EIDOLON_DAMAGE: u32 = 2;
const EIDOLON_MANA_VALUE: u32 = 3;
const INCINERATOR_SIZE: i32 = 6;
const KEYWORD_INSTANCE: u32 = 1;
const UNBOUND_DAMAGE: u32 = 0;
const GUIDE_TRIGGER: &str = "Whenever this creature attacks, defending player reveals the top card of their library. If it's a land card, that player puts it into their hand.";
const EIDOLON_TRIGGER: &str = "Whenever a player casts a spell with mana value 3 or less, this creature deals 2 damage to that player.";
const INCINERATOR_TRIGGER: &str = "Whenever a source you control deals noncombat damage to an opponent, this creature deals that much damage to target creature or planeswalker that player controls.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        goblin_guide(),
        eidolon_of_the_great_revel(),
        chandras_incinerator(),
    ]
}

fn keyword(keyword: Keyword) -> BTreeMap<Keyword, u32> {
    BTreeMap::from([(keyword, KEYWORD_INSTANCE)])
}

/// CR 506.2: the defending player is the player the Guide attacks, or the
/// controller of the planeswalker it attacks.
fn goblin_guide() -> CardDefinition {
    let reveal = triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        BurnEffect::DefenderRevealsTop.into(),
        GUIDE_TRIGGER,
    );
    CardDefinition {
        rules_text: GOBLIN_GUIDE_TEXT.into(),
        keywords: keyword(Keyword::Haste),
        abilities: Abilities {
            triggered: on_battlefield(vec![reveal]),
            ..Default::default()
        },
        ..vanilla(
            "Goblin Guide",
            GOBLIN_GUIDE_ID,
            cost(&[R]),
            &[Color::Red],
            GUIDE_SIZE,
            GUIDE_SIZE,
            &["Goblin", "Scout"],
        )
    }
}

/// CR 202.3: the mana value of a spell on the stack counts the X it was
/// cast with.
fn eidolon_of_the_great_revel() -> CardDefinition {
    let punish = triggered(
        TriggerEvent::SpellCast,
        vec![TriggerFilter::ObjectMatches(vec![
            Filter::ManaValueLessOrEqual(EIDOLON_MANA_VALUE),
        ])],
        BurnEffect::DamageThatPlayer {
            amount: BurnAmount::Fixed(EIDOLON_DAMAGE),
            player: None,
        }
        .into(),
        EIDOLON_TRIGGER,
    );
    CardDefinition {
        rules_text: EIDOLON_OF_THE_GREAT_REVEL_TEXT.into(),
        card_types: vec![CardType::Enchantment, CardType::Creature],
        abilities: Abilities {
            triggered: on_battlefield(vec![punish]),
            ..Default::default()
        },
        ..vanilla(
            "Eidolon of the Great Revel",
            EIDOLON_OF_THE_GREAT_REVEL_ID,
            cost(&[R, R]),
            &[Color::Red],
            EIDOLON_SIZE,
            EIDOLON_SIZE,
            &["Spirit"],
        )
    }
}

/// CR 601.2f: the reduction counts the noncombat damage dealt to opponents
/// so far this turn. CR 603.2: the trigger reads the damage of the event
/// and the player it was dealt to. CR 603.3d: its target is a permanent
/// that player controls.
fn chandras_incinerator() -> CardDefinition {
    let that_players = |kind: TargetKind| controlled_by(kind, TargetController::EventPlayer);
    let redirect = triggered(
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::Not(Box::new(TriggerFilter::IsCombatDamage)),
            TriggerFilter::DamageTargetIsOpponent,
        ],
        BurnEffect::DealThatMuchDamage {
            amount: UNBOUND_DAMAGE,
            player: None,
            target: chosen(
                FIRST_TARGET,
                vec![
                    that_players(TargetKind::Creature),
                    that_players(TargetKind::Planeswalker),
                ],
            ),
        }
        .into(),
        INCINERATOR_TRIGGER,
    );
    CardDefinition {
        rules_text: CHANDRAS_INCINERATOR_TEXT.into(),
        keywords: keyword(Keyword::Trample),
        abilities: Abilities {
            triggered: on_battlefield(vec![redirect]),
            ..Default::default()
        },
        casting: CastingRules {
            generic_reduction: Some(Value::Extended(
                ExtendedValue::NoncombatDamageToOpponentsThisTurn,
            )),
            ..Default::default()
        },
        ..vanilla(
            "Chandra's Incinerator",
            CHANDRAS_INCINERATOR_ID,
            cost(&[M5, R]),
            &[Color::Red],
            INCINERATOR_SIZE,
            INCINERATOR_SIZE,
            &["Elemental"],
        )
    }
}

/// "Whenever a player casts a noncreature spell".
pub(super) fn noncreature_spell() -> TriggerFilter {
    TriggerFilter::ObjectMatches(vec![not(card_type(CardType::Creature))])
}
