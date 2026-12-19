use crate::engine::actions::ActionError;
use crate::game::card::CardType;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::valakut::ValakutEffect;
use crate::game::effect::{Effect, LibraryFilter};
use crate::game::zone::ZoneType;

const SEARCH_PROMPT: &str =
    "Search your library for up to that many land cards and put them onto the battlefield tapped";

pub(super) fn resolve(effect: &ValakutEffect, work: &mut Vec<Effect>) -> Result<(), ActionError> {
    match effect {
        ValakutEffect::SearchLandsForDamage { amount } => {
            let search = Effect::SearchLibrary {
                filter: LibraryFilter {
                    card_types: vec![CardType::Land],
                    ..Default::default()
                },
                destination: ZoneType::Battlefield,
                count: *amount,
                reveal: false,
                tapped: true,
                shuffle: true,
            };
            work.push(
                ExtendedEffect::May {
                    effect: search,
                    description: SEARCH_PROMPT.into(),
                }
                .into(),
            );
        }
    }
    Ok(())
}
