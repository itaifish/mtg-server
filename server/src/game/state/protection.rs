use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;

use super::GameState;

impl GameState {
    /// CR 702.16a: whether `object_id` has protection from a color of
    /// `source_id`, read after continuous effects.
    pub(crate) fn is_protected_from(&self, object_id: ObjectId, source_id: ObjectId) -> bool {
        let Some(source) = self.effective_card(source_id) else {
            return false;
        };
        let Some(protected) = self.effective_card(object_id) else {
            return false;
        };
        source.colors.iter().any(|color| {
            protected
                .keywords
                .contains_key(&Keyword::Protection(color.name().to_string()))
        })
    }
}
