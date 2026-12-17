use serde::{Deserialize, Serialize};

use super::RuleAbility;
use crate::game::ability::StaticAbility;
use crate::game::card::{CardType, ObjectId};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// CR 305.2: a player may play one land on each of their turns.
const LANDS_PER_TURN: u32 = 1;

/// Rules of the land ramp decks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RampRule {
    /// "Lands you control enter untapped." CR 616.1: when a land has an
    /// ability that says it enters tapped, its controller orders the two
    /// effects, and the engine applies this one last.
    LandsYouControlEnterUntapped,
    /// CR 502.3: "[Subtype]s don't untap during their controllers' untap
    /// steps."
    DontUntap { subtype: String },
    /// CR 305.2a: "You may play an additional land on each of your turns."
    AdditionalLandEachTurn,
    /// CR 305.1: "You may play lands from your graveyard."
    PlayLandsFromGraveyard,
    /// CR 101.2: "Players can't cast noncreature spells from" these zones.
    /// The hand is never one of them.
    CantCastNoncreatureFrom(Vec<ZoneType>),
    /// CR 702.81a: "Instant and sorcery cards in your graveyard have
    /// retrace", on an emblem.
    Retrace,
}

impl GameState {
    fn ramp_rules(&self) -> impl Iterator<Item = (ObjectId, RampRule)> {
        self.rule_abilities()
            .into_iter()
            .filter_map(|(source_id, rule)| match rule {
                RuleAbility::Ramp(rule) => Some((source_id, rule)),
                _ => None,
            })
    }

    /// Whether a land that `controller` puts onto the battlefield enters
    /// untapped whatever else says.
    pub(crate) fn land_enters_untapped(&self, object_id: ObjectId, controller: &str) -> bool {
        let is_land = self
            .effective_card_as_entering(object_id)
            .is_some_and(|card| card.card_types.contains(&CardType::Land));
        is_land
            && self.ramp_rules().any(|(source_id, rule)| {
                rule == RampRule::LandsYouControlEnterUntapped
                    && self
                        .controller_of(source_id)
                        .is_some_and(|source_controller| source_controller == controller)
            })
    }

    /// CR 502.3: whether a rule keeps the permanent tapped in its
    /// controller's untap step.
    pub(crate) fn kept_from_untapping(&self, object_id: ObjectId) -> bool {
        let Some(card) = self.effective_card(object_id) else {
            return false;
        };
        self.ramp_rules().any(|(_, rule)| match rule {
            RampRule::DontUntap { subtype } => card.subtypes.contains(&subtype),
            RampRule::LandsYouControlEnterUntapped
            | RampRule::AdditionalLandEachTurn
            | RampRule::PlayLandsFromGraveyard
            | RampRule::CantCastNoncreatureFrom(_)
            | RampRule::Retrace => false,
        })
    }

    fn controls_ramp_rule(
        &self,
        wanted: &RampRule,
        player_id: &str,
    ) -> impl Iterator<Item = ObjectId> + '_ {
        let wanted = wanted.clone();
        let player_id = player_id.to_string();
        self.ramp_rules().filter_map(move |(source_id, rule)| {
            (rule == wanted
                && self
                    .controller_of(source_id)
                    .is_some_and(|controller| *controller == player_id))
            .then_some(source_id)
        })
    }

    /// CR 305.2, 305.2a: how many lands the player may play this turn.
    pub(crate) fn land_plays_allowed(&self, player_id: &str) -> u32 {
        let additional = self
            .controls_ramp_rule(&RampRule::AdditionalLandEachTurn, player_id)
            .count();
        LANDS_PER_TURN + u32::try_from(additional).unwrap_or(u32::MAX)
    }

    /// CR 305.1: whether an effect lets the player play lands from their
    /// graveyard.
    pub(crate) fn may_play_lands_from_graveyard(&self, player_id: &str) -> bool {
        self.controls_ramp_rule(&RampRule::PlayLandsFromGraveyard, player_id)
            .next()
            .is_some()
    }

    /// CR 702.81a, 114.4: whether an emblem the player controls gives the
    /// instant or sorcery card in their graveyard retrace.
    pub(crate) fn has_retrace(&self, player_id: &str, object_id: ObjectId) -> bool {
        let in_graveyard = self
            .player_zones
            .get(player_id)
            .is_some_and(|zones| zones.graveyard.contains(&object_id));
        let is_instant_or_sorcery = self.objects.get(&object_id).is_some_and(|card| {
            card.definition.card_types.contains(&CardType::Instant)
                || card.definition.card_types.contains(&CardType::Sorcery)
        });
        in_graveyard && is_instant_or_sorcery && self.controls_retrace_emblem(player_id)
    }

    fn controls_retrace_emblem(&self, player_id: &str) -> bool {
        self.command.iter().any(|emblem_id| {
            self.objects.get(emblem_id).is_some_and(|emblem| {
                emblem.is_emblem
                    && emblem.controller() == player_id
                    && emblem
                        .definition
                        .abilities
                        .static_in(ZoneType::Battlefield)
                        .iter()
                        .any(|ability| {
                            matches!(
                                ability,
                                StaticAbility::Rule(RuleAbility::Ramp(RampRule::Retrace))
                            )
                        })
            })
        })
    }

    /// CR 101.2: whether a rule forbids casting a spell with `spell_types`
    /// from `from_zone`.
    pub(crate) fn noncreature_cast_prohibited(
        &self,
        spell_types: &[CardType],
        from_zone: ZoneType,
    ) -> bool {
        from_zone != ZoneType::Hand
            && !spell_types.contains(&CardType::Creature)
            && self.ramp_rules().any(|(_, rule)| {
                matches!(rule, RampRule::CantCastNoncreatureFrom(zones) if zones.contains(&from_zone))
            })
    }
}
