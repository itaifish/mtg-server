use super::super::builders::{
    chosen, cost, enters, on_battlefield, restricted, vanilla, B, FIRST_TARGET, M2, M3, W,
};
use super::super::deck_affinity::pay_life_or_tapped;
use super::super::lands::surveil_land;
use crate::game::ability::{Abilities, ActivatedAbility, PLAINS, SWAMP};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, TargetKind};
use crate::game::mana::{Color, ManaType};

const MODAL_LAND_LIFE: u32 = 3;
const WITCH_ENCHANTER_ORACLE_ID: &str = "0355249a-8e4e-41db-9cea-1b901faffbe6";
const BOGGART_TRAWLER_ORACLE_ID: &str = "727f3201-1cfc-4ab2-9dfe-be4f7251f42f";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        surveil_land(
            "Shadowy Backstreet",
            "216a2a92-9ca3-4ca3-8af7-686c13b04290",
            [PLAINS, SWAMP],
            "({T}: Add {W} or {B}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
        ),
        witch_enchanter(),
        boggart_trawler(),
    ]
}

/// CR 712.1, 712.12: the land face of a modal double-faced card, which is
/// played in place of casting the front face.
fn modal_land(
    name: &str,
    oracle_id: &str,
    mana_type: ManaType,
    rules_text: &str,
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: rules_text.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(mana_type)]),
            static_abilities: on_battlefield(vec![pay_life_or_tapped(MODAL_LAND_LIFE)]),
            ..Default::default()
        },
        modal: true,
        ..Default::default()
    }
}

fn witch_enchanter() -> CardDefinition {
    let opponents = |kind| restricted(kind, ControllerFilter::Opponent, vec![]);
    let destroy = enters(
        Effect::Destroy {
            target: chosen(
                FIRST_TARGET,
                vec![
                    opponents(TargetKind::Artifact),
                    opponents(TargetKind::Enchantment),
                ],
            ),
        },
        "When this creature enters, destroy target artifact or enchantment an opponent controls.",
    );
    let meadow = modal_land(
        "Witch-Blessed Meadow",
        WITCH_ENCHANTER_ORACLE_ID,
        ManaType::White,
        "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {W}.",
    );
    CardDefinition {
        rules_text: "When this creature enters, destroy target artifact or enchantment an opponent controls.".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![destroy]),
            ..Default::default()
        },
        back_face: Some(Box::new(meadow)),
        modal: true,
        ..vanilla(
            "Witch Enchanter",
            WITCH_ENCHANTER_ORACLE_ID,
            cost(&[M3, W]),
            &[Color::White],
            2,
            2,
            &["Human", "Warlock"],
        )
    }
}

fn boggart_trawler() -> CardDefinition {
    let exile_graveyard = enters(
        ExtendedEffect::ExileGraveyard {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
        "When this creature enters, exile target player's graveyard.",
    );
    let bog = modal_land(
        "Boggart Bog",
        BOGGART_TRAWLER_ORACLE_ID,
        ManaType::Black,
        "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {B}.",
    );
    CardDefinition {
        rules_text: "When this creature enters, exile target player's graveyard.".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile_graveyard]),
            ..Default::default()
        },
        back_face: Some(Box::new(bog)),
        modal: true,
        ..vanilla(
            "Boggart Trawler",
            BOGGART_TRAWLER_ORACLE_ID,
            cost(&[M2, B]),
            &[Color::Black],
            3,
            1,
            &["Goblin"],
        )
    }
}
