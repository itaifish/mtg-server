use super::super::builders::{cost, on_battlefield, subtypes, triggered, M1, M2};
use super::tokens::construct;
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{Effect, LibraryFilter, PlayerSpec, TargetSpec, TokenSource, Value};
use crate::game::event::TriggerEvent;
use crate::game::mana::ManaType;
use crate::game::state::SAGA_SUBTYPE;
use crate::game::zone::ZoneType;

const URZAS_SUBTYPE: &str = "Urza's";
const CHAPTER_I: u32 = 1;
const CHAPTER_II: u32 = 2;
const CHAPTER_III: u32 = 3;

/// CR 714.2: "This Saga gains '[ability]'." The ability lasts as long as
/// the Saga stays on the battlefield.
fn gains(ability: ActivatedAbility) -> Effect {
    ExtendedEffect::Continuous {
        target: TargetSpec::Source,
        layer: Layer::Ability,
        modification: Modification::AddActivatedAbility(Box::new(ability)),
        duration: Duration::Indefinite,
    }
    .into()
}

fn chapter(number: u32, effect: Effect, description: &str) -> TriggeredAbility {
    triggered(TriggerEvent::Chapter(number), vec![], effect, description)
}

pub(super) fn urzas_saga() -> CardDefinition {
    let tap_for_colorless = ActivatedAbility::tap_for(ManaType::Colorless);
    let make_construct = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2])), AbilityCost::TapSelf],
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(construct())),
            count: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
    );
    let tutor = Effect::SearchLibrary {
        filter: LibraryFilter {
            card_types: vec![CardType::Artifact],
            mana_cost_in: vec![cost(&[]), cost(&[M1])],
            ..Default::default()
        },
        destination: ZoneType::Battlefield,
        count: 1,
        reveal: false,
        tapped: false,
        shuffle: true,
    };
    let chapters = vec![
        chapter(
            CHAPTER_I,
            gains(tap_for_colorless),
            "I — This Saga gains \"{T}: Add {C}.\"",
        ),
        chapter(
            CHAPTER_II,
            gains(make_construct),
            "II — This Saga gains \"{2}, {T}: Create a 0/0 colorless Construct artifact creature token with 'This token gets +1/+1 for each artifact you control.'\"",
        ),
        chapter(
            CHAPTER_III,
            tutor,
            "III — Search your library for an artifact card with mana cost {0} or {1}, put it onto the battlefield, then shuffle.",
        ),
    ];
    CardDefinition {
        name: "Urza's Saga".into(),
        oracle_id: "4c6a0c30-b547-4eff-8ff4-0ca25803c076".into(),
        card_types: vec![CardType::Enchantment, CardType::Land],
        subtypes: subtypes(&[URZAS_SUBTYPE, SAGA_SUBTYPE]),
        rules_text: "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)\nI — This Saga gains \"{T}: Add {C}.\"\nII — This Saga gains \"{2}, {T}: Create a 0/0 colorless Construct artifact creature token with 'This token gets +1/+1 for each artifact you control.'\"\nIII — Search your library for an artifact card with mana cost {0} or {1}, put it onto the battlefield, then shuffle.".into(),
        abilities: Abilities {
            triggered: on_battlefield(chapters),
            ..Default::default()
        },
        ..Default::default()
    }
}
