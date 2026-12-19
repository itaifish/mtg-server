use super::object_matches_filters_from;
use crate::game::ability::chosen_color_counter;
use crate::game::card::{CardInstance, ObjectId};
use crate::game::effect::extended::{ExtendedCondition, ObjectEpoch};
use crate::game::effect::{Condition, ControllerFilter, Filter, Selector};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

pub const FILTERED_PLAYERS: &str = "a player selector with filters";

impl GameState {
    /// The players and permanents that `selector` matches, where "you" is
    /// the player `you`. Players come in turn order and permanents in
    /// object order. Permanents are read after continuous effects (CR 613).
    /// The error names a selector the engine cannot evaluate.
    pub fn select(&self, selector: &Selector, you: &str) -> Result<Vec<SpellTarget>, &'static str> {
        self.select_from_source(selector, you, None)
    }

    fn select_from_source(
        &self,
        selector: &Selector,
        you: &str,
        source_id: Option<ObjectId>,
    ) -> Result<Vec<SpellTarget>, &'static str> {
        let (controller, filters, creatures_only) = match selector {
            Selector::Creatures {
                controller,
                filters,
            } => (controller, filters, true),
            Selector::Permanents {
                controller,
                filters,
            } => (controller, filters, false),
            Selector::Players { filters } => return self.select_players(filters),
        };

        Ok(self
            .battlefield
            .iter()
            .filter(|object_id| {
                self.objects
                    .get(object_id)
                    .is_some_and(|card| is_controlled_by(card, controller, you))
                    && (!creatures_only
                        || self
                            .effective_card(**object_id)
                            .is_some_and(|card| card.is_creature()))
                    && object_matches_filters_from(self, **object_id, filters, source_id)
            })
            .map(|object_id| SpellTarget::Object(*object_id))
            .collect())
    }

    fn select_players(&self, filters: &[Filter]) -> Result<Vec<SpellTarget>, &'static str> {
        // Every filter describes an object, so none can apply to a player.
        if !filters.is_empty() {
            return Err(FILTERED_PLAYERS);
        }
        Ok(self
            .living_turn_order
            .iter()
            .cloned()
            .map(SpellTarget::Player)
            .collect())
    }

    /// Whether `condition` is true for the player `you`.
    pub fn condition_holds(&self, condition: &Condition, you: &str) -> Result<bool, &'static str> {
        self.condition_holds_from(condition, you, None)
    }

    /// As `condition_holds`, with the source that "other than this
    /// permanent" filters refer to.
    pub fn condition_holds_from(
        &self,
        condition: &Condition,
        you: &str,
        source_id: Option<ObjectId>,
    ) -> Result<bool, &'static str> {
        let life_total = || {
            self.get_player(you)
                .map(|player| i64::from(player.life_total))
        };
        Ok(match condition {
            Condition::ControlPermanent(selector) => !self
                .select_from_source(selector, you, source_id)?
                .is_empty(),
            Condition::OpponentControlsPermanent(selector) => self
                .select_from_source(selector, you, source_id)?
                .iter()
                .any(|target| self.is_controlled_by_opponent(target, you)),
            Condition::LifeAtOrBelow(limit) => {
                life_total().is_some_and(|life| life <= i64::from(*limit))
            }
            Condition::LifeAtOrAbove(limit) => {
                life_total().is_some_and(|life| life >= i64::from(*limit))
            }
            Condition::ControlsAll(selectors) => selectors.iter().all(|selector| {
                self.select_from_source(selector, you, source_id)
                    .is_ok_and(|found| !found.is_empty())
            }),
            // The ability's source is not part of this check. Mana abilities
            // evaluate it in `mana_produced`.
            Condition::SourceHasImprint => false,
            Condition::StackIsEmpty => self.stack.is_empty(),
            Condition::Extended(extended) => match extended {
                ExtendedCondition::Not(inner) => {
                    !self.condition_holds_from(inner, you, source_id)?
                }
                ExtendedCondition::GainedLifeThisTurn => self.life_gained_this_turn(you) > 0,
                ExtendedCondition::HandEmpty => self
                    .player_zones
                    .get(you)
                    .is_none_or(|zones| zones.hand.is_empty()),
                ExtendedCondition::HasCityBlessing => self
                    .get_player(you)
                    .is_some_and(|player| player.city_blessing),
                ExtendedCondition::ControlPermanentOtherThanSource { selector } => !self
                    .select_from_source(selector, you, source_id)?
                    .is_empty(),
                ExtendedCondition::ControlsAtLeast { selector, count } => {
                    self.select_from_source(selector, you, source_id)?.len() >= *count as usize
                }
                ExtendedCondition::ControlsAtMost { selector, count } => {
                    self.select_from_source(selector, you, source_id)?.len() <= *count as usize
                }
                ExtendedCondition::HandSizeLessThan(limit) => self.hand_size(you) < *limit as usize,
                ExtendedCondition::CardTypesInGraveyardAtLeast(count) => {
                    self.card_types_in_graveyard(you) >= *count
                }
                ExtendedCondition::PermanentLeftBattlefieldThisTurn => {
                    self.permanent_left_battlefield_this_turn(you)
                }
                ExtendedCondition::ClassLevelIs(level) => {
                    source_id.is_some_and(|source_id| self.class_level(source_id) == *level)
                }
                ExtendedCondition::DuringYourTurn => self.active_player().id == you,
                ExtendedCondition::PlayedLandThisTurn => self.played_land_this_turn(you),
                ExtendedCondition::LandEnteredThisTurn => {
                    self.turn_trackers.lands_entered_under(you) > 0
                }
                ExtendedCondition::CardsInGraveyardAtLeast(count) => self
                    .player_zones
                    .get(you)
                    .is_some_and(|zones| zones.graveyard.len() >= *count as usize),
                ExtendedCondition::SourceChoseColor(color) => source_id
                    .and_then(|source_id| self.objects.get(&source_id))
                    .is_some_and(|source| source.counter_count(&chosen_color_counter(*color)) > 0),
                ExtendedCondition::SourceHasCounter(counter) => source_id
                    .and_then(|source_id| self.objects.get(&source_id))
                    .is_some_and(|source| source.counter_count(counter) > 0),
                ExtendedCondition::YourTurnWhileSourceExiledAt(zone_timestamp) => {
                    self.active_player().id == you
                        && source_id.is_some_and(|object_id| {
                            self.is_exiled_at_epoch(&ObjectEpoch {
                                object_id,
                                zone_timestamp: *zone_timestamp,
                            })
                        })
                }
            },
        })
    }

    pub(crate) fn hand_size(&self, player_id: &str) -> usize {
        self.player_zones
            .get(player_id)
            .map_or(0, |zones| zones.hand.len())
    }

    fn is_controlled_by_opponent(&self, target: &SpellTarget, you: &str) -> bool {
        match target {
            SpellTarget::Object(object_id) => self
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() != you),
            SpellTarget::Player(_) => false,
        }
    }
}

fn is_controlled_by(card: &CardInstance, filter: &ControllerFilter, you: &str) -> bool {
    match filter {
        ControllerFilter::You => card.controller() == you,
        ControllerFilter::Opponent => card.controller() != you,
        ControllerFilter::Any => true,
    }
}
