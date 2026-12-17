use crate::game::card::ObjectId;
use crate::game::continuous::EffectiveCard;
use crate::game::keyword::Keyword;

use super::GameState;

/// The letter that makes the plural of a creature type in a protection
/// quality, such as "Humans".
const PLURAL: &str = "s";

/// CR 702.16a: whether `protected` has protection from a quality of
/// `source`: one of its colors, or one of its subtypes ("protection from
/// Humans").
pub(crate) fn has_protection_from(protected: &EffectiveCard, source: &EffectiveCard) -> bool {
    protected.keywords.keys().any(|keyword| {
        let Keyword::Protection(quality) = keyword else {
            return false;
        };
        source
            .colors
            .iter()
            .any(|color| color.name() == quality.as_str())
            || source
                .subtypes
                .iter()
                .any(|subtype| format!("{subtype}{PLURAL}") == *quality)
    })
}

impl GameState {
    /// CR 702.16a: whether `object_id` has protection from a quality of
    /// `source_id`, read after continuous effects.
    pub(crate) fn is_protected_from(&self, object_id: ObjectId, source_id: ObjectId) -> bool {
        let Some(source) = self.effective_card(source_id) else {
            return false;
        };
        let Some(protected) = self.effective_card(object_id) else {
            return false;
        };
        has_protection_from(&protected, &source)
    }
}
