use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::extended::ObjectEpoch;
use crate::game::mana::Color;
use crate::game::state::GameState;

use super::RuleEffectKind;

impl GameState {
    /// CR 101.2: a resolved effect says spells `controller` controls can't
    /// be countered this turn, such as Veil of Summer's.
    pub(crate) fn spells_cant_be_countered_this_turn(&self, controller: &str) -> bool {
        self.rule_effects().any(|kind| {
            matches!(kind, RuleEffectKind::SpellsCantBeCountered(player) if player == controller)
        })
    }

    /// CR 702.11d: "hexproof from [quality]". The player `protected` can't
    /// be the target of a spell or ability of one of the listed colors that
    /// an opponent controls.
    pub(crate) fn has_hexproof_from_source(
        &self,
        protected: &PlayerId,
        source_controller: &str,
        source_id: Option<ObjectId>,
    ) -> bool {
        self.hexproof_from_source(protected, source_controller, source_id, |player, _| {
            player == protected
        })
    }

    /// CR 702.11d, 611.2c: the permanent can't be the target of a spell or
    /// ability of one of the listed colors that an opponent of its
    /// controller controls, when it was among the permanents the effect
    /// locked as it began.
    pub(crate) fn permanent_has_hexproof_from_source(
        &self,
        object_id: ObjectId,
        source_controller: &str,
        source_id: Option<ObjectId>,
    ) -> bool {
        let Some(epoch) = self.object_epoch(object_id) else {
            return false;
        };
        let Some(controller) = self.objects.get(&object_id).map(|card| card.controller()) else {
            return false;
        };
        self.hexproof_from_source(controller, source_controller, source_id, |_, permanents| {
            permanents.contains(&epoch)
        })
    }

    fn hexproof_from_source(
        &self,
        protected: &PlayerId,
        source_controller: &str,
        source_id: Option<ObjectId>,
        covers: impl Fn(&PlayerId, &[ObjectEpoch]) -> bool,
    ) -> bool {
        if protected == source_controller {
            return false;
        }
        let Some(source_colors) = source_id
            .and_then(|source_id| self.effective_card(source_id))
            .map(|source| source.colors)
        else {
            return false;
        };
        self.rule_effects().any(|kind| match kind {
            RuleEffectKind::HexproofFromColors {
                player,
                colors,
                permanents,
            } => {
                covers(player, permanents)
                    && colors.iter().any(|color| source_colors.contains(color))
            }
            _ => false,
        })
    }

    /// CR 700.5: the number of mana symbols of one of `colors` among the
    /// mana costs of the permanents `player_id` controls. A hybrid symbol
    /// counts once.
    pub(crate) fn devotion(&self, player_id: &str, colors: &[Color]) -> u32 {
        let symbols = self
            .battlefield
            .iter()
            .filter_map(|object_id| self.objects.get(object_id))
            .filter(|card| card.controller() == player_id)
            .filter_map(|card| card.definition.mana_cost.as_ref())
            .flat_map(|cost| cost.symbols.iter())
            .filter(|symbol| symbol.colors().iter().any(|color| colors.contains(color)))
            .count();
        u32::try_from(symbols).unwrap_or(u32::MAX)
    }
}
