use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};

use super::frozen::{rules_of, while_frozen};
use super::Duration;
use crate::game::ability::StaticAbility;
use crate::game::ability::CARD_NAME_COUNTER_PREFIX;
use crate::game::card::{CardInstance, CardType, ObjectId, PlayerId};
use crate::game::counter::CounterType;
use crate::game::effect::extended::ObjectEpoch;
use crate::game::effect::ControllerFilter;
use crate::game::event::TriggerPlayerRef;
use crate::game::mana::Color;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

mod allosaurus;
mod casting;
mod control;
mod draws;
mod mana;
mod ponza;
mod ramp;

pub(crate) use control::CHOSEN_NUMBER_COUNTER_PREFIX;
pub use control::{chosen_number_counter, ControlRule};
pub use ponza::PonzaRule;
pub use ramp::RampRule;

pub const CANT_CAST_SPELLS: &str = "an effect says you can't cast spells now";
pub const SPELL_LIMIT_REACHED: &str = "you can't cast another spell this turn";
pub const CANT_CAST_FROM_ZONE: &str = "an effect says spells can't be cast from that zone";
/// CR 716.2a: a Class enters at level 1.
const FIRST_CLASS_LEVEL: u32 = 1;
const CLASS_LEVEL_COUNTER: &str = "level";

/// CR 716.2a: the counter that records each level a Class gained.
pub fn class_level_counter() -> CounterType {
    CounterType::Named(CLASS_LEVEL_COUNTER.into())
}

/// The shape of a stored `ObjectEpoch`. A build before the permission
/// carried an epoch wrote only the object id.
#[derive(Deserialize)]
#[serde(untagged)]
enum StoredObjectEpoch {
    Epoch(ObjectEpoch),
    LegacyId(ObjectId),
}

fn deserialize_object_epoch<'de, D>(deserializer: D) -> Result<ObjectEpoch, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(match StoredObjectEpoch::deserialize(deserializer)? {
        StoredObjectEpoch::Epoch(epoch) => epoch,
        StoredObjectEpoch::LegacyId(object_id) => ObjectEpoch {
            object_id,
            zone_timestamp: 0,
        },
    })
}

/// CR 604.1: a static ability that changes what players can do, instead of
/// the characteristics of objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleAbility {
    /// CR 101.2: "can't" beats "can". `who` is relative to the controller
    /// of the source.
    CantCastSpells {
        who: TriggerPlayerRef,
        window: CastWindow,
    },
    /// "Each player can't cast more than N spells each turn."
    MaxSpellsPerTurn(u32),
    /// CR 601.2f
    SpellsCostMore {
        spells: SpellFilter,
        amount: u32,
    },
    /// CR 601.2f: reduces only the generic part of a cost.
    SpellsCostLess {
        spells: SpellFilter,
        amount: u32,
    },
    /// CR 601.2f: "each spell that would cost less than N mana to cast
    /// costs N mana to cast". It applies after every other change.
    SpellCostFloor {
        minimum: u32,
        while_untapped: bool,
    },
    CantCastFrom(Vec<ZoneType>),
    /// "Creatures entering don't cause abilities to trigger."
    CreaturesEnteringDontTrigger,
    /// CR 602.5: activated abilities of the matching permanents can't be
    /// activated. `controller` is relative to the source's controller.
    CantActivateAbilities {
        controller: ControllerFilter,
        card_types: Vec<CardType>,
        except_mana_abilities: bool,
    },
    /// "Activated abilities of sources with the chosen name can't be
    /// activated unless they're mana abilities."
    CantActivateNamedAbilities {
        except_mana_abilities: bool,
    },
    /// "Spells with the chosen name cost more to cast."
    NamedSpellsCostMore {
        amount: u32,
    },
    /// "Creature cards in these zones can't enter the battlefield."
    CantEnterFrom {
        card_types: Vec<CardType>,
        zones: Vec<ZoneType>,
    },
    /// CR 508.1c: creatures with power greater than the number of cards
    /// in this permanent's controller's hand can't attack.
    CantAttackIfPowerGreaterThanControllersHand,
    /// CR 106.12b, 614.1a: "If a land is tapped for two or more mana, it
    /// produces {C} instead of any other type and amount."
    LandManaBecomesOneColorless,
    /// CR 601.2f: "Each spell a player casts costs {1} more to cast for each
    /// other spell that player has cast this turn."
    SpellsCostMorePerSpellThisTurn {
        amount: u32,
    },
    Control(ControlRule),
    /// CR 614.1a: "As long as you have `hand_at_most` or fewer cards in
    /// hand, if you would draw one or more cards, you draw that many
    /// cards plus `extra` instead."
    DrawsExtraWithSmallHand {
        hand_at_most: u32,
        extra: u32,
    },
    /// CR 716.2a: a Class ability that functions once the Class has at
    /// least this level.
    AtClassLevel {
        level: u32,
        rule: Box<RuleAbility>,
    },
    /// CR 614.1a: "If a source you control would deal noncombat damage to
    /// an opponent or a permanent an opponent controls, it deals that much
    /// damage plus `amount` instead."
    NoncombatDamageBonus {
        amount: u32,
    },
    Ramp(RampRule),
    Ponza(PonzaRule),
}

impl From<RuleAbility> for StaticAbility {
    fn from(ability: RuleAbility) -> Self {
        Self::Rule(ability)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastWindow {
    Always,
    /// During the turn of the controller of the source.
    DuringYourTurn,
}

/// The spells that a cost change applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellFilter {
    /// The caster, relative to the controller of the source.
    pub controller: ControllerFilter,
    /// Empty matches every card type.
    pub card_types: Vec<CardType>,
    pub excluded_card_types: Vec<CardType>,
    /// CR 105.2: the spell must have one of these colors. Empty matches
    /// every spell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    /// CR 105.2c: the spell must have no color.
    #[serde(default, skip_serializing_if = "is_false")]
    pub colorless: bool,
    /// CR 202.3: the spell must have at least this mana value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_mana_value: Option<u32>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl SpellFilter {
    pub fn any() -> Self {
        Self {
            controller: ControllerFilter::Any,
            card_types: vec![],
            excluded_card_types: vec![],
            colors: vec![],
            colorless: false,
            min_mana_value: None,
        }
    }

    /// The spells that the controller of the source casts.
    pub fn yours() -> Self {
        Self {
            controller: ControllerFilter::You,
            ..Self::any()
        }
    }

    pub fn with_types(mut self, card_types: &[CardType]) -> Self {
        self.card_types = card_types.to_vec();
        self
    }

    pub fn without_types(mut self, card_types: &[CardType]) -> Self {
        self.excluded_card_types = card_types.to_vec();
        self
    }

    pub fn with_colors(mut self, colors: &[Color]) -> Self {
        self.colors = colors.to_vec();
        self
    }

    pub fn colorless_with_mana_value_at_least(mut self, minimum: u32) -> Self {
        self.colorless = true;
        self.min_mana_value = Some(minimum);
        self
    }

    fn matches_qualities(&self, spell_colors: &[Color], mana_value: Option<u32>) -> bool {
        let color_matches =
            self.colors.is_empty() || self.colors.iter().any(|color| spell_colors.contains(color));
        let colorless_matches = !self.colorless || spell_colors.is_empty();
        let mana_value_matches = self
            .min_mana_value
            .is_none_or(|minimum| mana_value.is_some_and(|value| value >= minimum));
        color_matches && colorless_matches && mana_value_matches
    }

    fn matches(&self, spell_types: &[CardType], caster: &str, source_controller: &str) -> bool {
        let caster_matches = match self.controller {
            ControllerFilter::You => caster == source_controller,
            ControllerFilter::Opponent => caster != source_controller,
            ControllerFilter::Any => true,
        };
        let type_matches = self.card_types.is_empty()
            || self
                .card_types
                .iter()
                .any(|card_type| spell_types.contains(card_type));
        let excluded = self
            .excluded_card_types
            .iter()
            .any(|card_type| spell_types.contains(card_type));
        caster_matches && type_matches && !excluded
    }
}

/// CR 611.2: an effect of a resolved spell or ability that changes what
/// players can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEffect {
    pub kind: RuleEffectKind,
    pub duration: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleEffectKind {
    PlayerCantCastSpells(PlayerId),
    CreaturesCantAttack,
    /// The player may cast the card from exile while it stays there.
    MayCast {
        #[serde(alias = "object_id", deserialize_with = "deserialize_object_epoch")]
        object: ObjectEpoch,
        player: PlayerId,
    },
    /// CR 601.3b: the player may cast this exiled card without paying its
    /// mana cost.
    MayCastFree {
        #[serde(alias = "object_id", deserialize_with = "deserialize_object_epoch")]
        object: ObjectEpoch,
        player: PlayerId,
        /// CR 702.85a: the resulting spell's mana value must be less than
        /// this, as for a card that cascade found.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mana_value_below: Option<u32>,
    },
    /// CR 614.1a: "If it would die, exile it instead."
    ExileInsteadOfDying(ObjectEpoch),
    /// CR 701.43a: the permanent does not untap during the next untap step
    /// of `controller`.
    Exerted {
        object: ObjectEpoch,
        controller: PlayerId,
    },
    /// CR 701.19a: the next time the permanent would be destroyed this
    /// turn, it is regenerated instead.
    RegenerationShield(ObjectEpoch),
    /// The player may cast the card from their graveyard while it stays
    /// there.
    MayCastFromGraveyard {
        object: ObjectEpoch,
        player: PlayerId,
    },
    /// CR 702.185a: the owner may cast the warped card from exile after
    /// the turn it was exiled.
    MayCastWarped {
        object: ObjectEpoch,
        player: PlayerId,
        exiled_turn: u32,
    },
    /// CR 702.8a: the player may cast sorcery spells as though they had
    /// flash.
    MayCastSorceriesAsFlash(PlayerId),
    /// CR 305.1, 601.3b: the player may play the exiled card: play it as
    /// a land or cast it as a spell. CR 400.7: only while it stays the same
    /// object in exile.
    MayPlay {
        #[serde(alias = "object_id", deserialize_with = "deserialize_object_epoch")]
        object: ObjectEpoch,
        player: PlayerId,
    },
    /// CR 702.170a, 702.170d: the owner may cast the plotted card from
    /// exile without paying its mana cost, as a sorcery, on a turn after
    /// the turn it was exiled.
    MayCastPlotted {
        object: ObjectEpoch,
        player: PlayerId,
        exiled_turn: u32,
    },
    /// CR 702.34a: the card in the graveyard has flashback, and its
    /// flashback cost is its mana cost.
    GrantedFlashback {
        object: ObjectEpoch,
        player: PlayerId,
    },
    /// CR 601.2f: spells with one of `card_types` that the player casts
    /// cost `amount` generic mana less.
    SpellsCostLess {
        player: PlayerId,
        card_types: Vec<CardType>,
        amount: u32,
    },
    /// CR 400.11b: the card came from outside the game, and it goes back
    /// there in the cleanup step if it is still in exile.
    FromOutsideTheGame {
        object: ObjectEpoch,
        player: PlayerId,
    },
    /// CR 101.2: spells the player controls can't be countered.
    SpellsCantBeCountered(PlayerId),
    /// CR 702.11d: the player and the permanents they control have
    /// hexproof from each of `colors`.
    /// CR 611.2c: `permanents` are the ones the player controlled as the
    /// effect began.
    HexproofFromColors {
        player: PlayerId,
        colors: Vec<Color>,
        #[serde(default)]
        permanents: Vec<ObjectEpoch>,
    },
}

/// CR 601.2f: the changes that static abilities make to the cost of one
/// spell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CostChanges {
    pub increase: u32,
    pub reduction: u32,
    pub floor: Option<u32>,
}

impl GameState {
    pub fn add_rule_effect(&mut self, kind: RuleEffectKind, duration: Duration) {
        self.continuous_effects
            .rule_effects
            .push(RuleEffect { kind, duration });
    }

    fn rule_effects(&self) -> impl Iterator<Item = &RuleEffectKind> {
        self.continuous_effects
            .rule_effects
            .iter()
            .map(|effect| &effect.kind)
    }

    /// The rule-changing static abilities that function now, each with the
    /// permanent it is on. A permanent that lost its abilities has none
    /// (CR 613.1f).
    pub(crate) fn rule_abilities(&self) -> Vec<(ObjectId, RuleAbility)> {
        rules_of(self, || while_frozen(self, || self.gather_rule_abilities()))
            .as_ref()
            .clone()
    }

    fn gather_rule_abilities(&self) -> Vec<(ObjectId, RuleAbility)> {
        let is_rule = |ability: &StaticAbility| matches!(ability, StaticAbility::Rule(_));
        self.battlefield
            .iter()
            .filter(|source_id| {
                self.objects.get(source_id).is_some_and(|source| {
                    source
                        .definition
                        .abilities
                        .static_in(ZoneType::Battlefield)
                        .iter()
                        .any(is_rule)
                })
            })
            .filter_map(|source_id| Some((*source_id, self.effective_card(*source_id)?)))
            .flat_map(|(source_id, effective)| {
                effective
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .filter_map(|ability| match ability {
                        StaticAbility::Rule(RuleAbility::AtClassLevel { level, rule }) => {
                            (self.class_level(source_id) >= *level)
                                .then(|| (source_id, (**rule).clone()))
                        }
                        StaticAbility::Rule(rule) => Some((source_id, rule.clone())),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn controller_of(&self, object_id: ObjectId) -> Option<&PlayerId> {
        self.objects.get(&object_id).map(|card| card.controller())
    }

    /// CR 508.1c: whether an Ensnaring Bridge rule stops `attacker_id`.
    pub fn attack_prohibited_by_hand_size(&self, attacker_id: ObjectId) -> bool {
        let power = self
            .effective_card(attacker_id)
            .and_then(|card| card.power)
            .unwrap_or(0);
        self.rule_abilities().iter().any(|(source_id, rule)| {
            if !matches!(
                rule,
                RuleAbility::CantAttackIfPowerGreaterThanControllersHand
            ) {
                return false;
            }
            self.objects
                .get(source_id)
                .and_then(|source| self.player_zones.get(source.controller()))
                .is_some_and(|zones| power > zones.hand.len() as i32)
        })
    }

    /// CR 602.5, 101.2: whether a creature card may enter from `from_zone`
    /// under the current static abilities.
    pub fn entry_from_zone_prohibited(&self, object_id: ObjectId, from_zone: ZoneType) -> bool {
        let Some(effective) = self.effective_card(object_id) else {
            return false;
        };
        self.rule_abilities().iter().any(|(_, rule)| {
            let RuleAbility::CantEnterFrom { card_types, zones } = rule else {
                return false;
            };
            zones.contains(&from_zone)
                && card_types
                    .iter()
                    .all(|card_type| effective.card_types.contains(card_type))
        })
    }

    pub fn creatures_cant_attack(&self) -> bool {
        self.rule_effects()
            .any(|kind| matches!(kind, RuleEffectKind::CreaturesCantAttack))
    }

    pub(crate) fn creature_entries_dont_trigger(&self) -> bool {
        self.rule_abilities()
            .iter()
            .any(|(_, rule)| matches!(rule, RuleAbility::CreaturesEnteringDontTrigger))
    }

    /// CR 400.7: whether the object is still in the zone it was in at that
    /// stay.
    pub(crate) fn is_same_stay(&self, object: &ObjectEpoch) -> bool {
        self.objects
            .get(&object.object_id)
            .is_some_and(|card| card.zone_timestamp == object.zone_timestamp)
    }

    /// CR 702.185a: exiles a warped permanent and lets its owner cast it
    /// after this turn.
    pub(crate) fn exile_warped(&mut self, object_id: ObjectId) {
        self.move_object(object_id, ZoneType::Exile);
        if !self.exile.contains(&object_id) {
            return;
        }
        let (Some(object), Some(owner)) = (
            self.object_epoch(object_id),
            self.objects.get(&object_id).map(|card| card.owner.clone()),
        ) else {
            return;
        };
        self.log_warp_exiled(object_id, &owner);
        self.add_rule_effect(
            RuleEffectKind::MayCastWarped {
                object,
                player: owner,
                exiled_turn: self.turn_number,
            },
            Duration::Indefinite,
        );
    }

    /// CR 701.19a: sets up the regeneration of the permanent this turn.
    pub fn add_regeneration_shield(&mut self, object_id: ObjectId) {
        if !self.battlefield.contains(&object_id) {
            return;
        }
        if let Some(object) = self.object_epoch(object_id) {
            self.add_rule_effect(
                RuleEffectKind::RegenerationShield(object),
                Duration::UntilEndOfTurn,
            );
        }
    }

    /// CR 701.19a: uses up one regeneration shield of the permanent.
    /// Returns false when it has none.
    pub(crate) fn use_regeneration_shield(&mut self, object_id: ObjectId) -> bool {
        let position = self
            .continuous_effects
            .rule_effects
            .iter()
            .position(|effect| {
                matches!(
                    &effect.kind,
                    RuleEffectKind::RegenerationShield(object)
                        if object.object_id == object_id && self.is_at_epoch(object)
                )
            });
        let Some(position) = position else {
            return false;
        };
        self.continuous_effects.rule_effects.remove(position);
        true
    }

    /// The player may cast the card from their graveyard now.
    pub fn may_cast_from_graveyard(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.has_granted_flashback(player_id, object_id)
            || self.rule_effects().any(|kind| {
                matches!(
                    kind,
                    RuleEffectKind::MayCastFromGraveyard { object, player }
                        if object.object_id == object_id
                            && player == player_id
                            && self.is_same_stay(object)
                )
            })
    }

    /// CR 702.34a: an effect gave the card in the player's graveyard
    /// flashback with its mana cost as the flashback cost.
    pub fn has_granted_flashback(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.rule_effects().any(|kind| {
            matches!(
                kind,
                RuleEffectKind::GrantedFlashback { object, player }
                    if object.object_id == object_id
                        && player == player_id
                        && self.is_same_stay(object)
            )
        })
    }

    /// CR 716.2a: the level of a Class. It starts at 1, and each level
    /// counter raises it by one.
    pub fn class_level(&self, object_id: ObjectId) -> u32 {
        FIRST_CLASS_LEVEL
            + self
                .objects
                .get(&object_id)
                .map_or(0, |card| card.counter_count(&class_level_counter()))
    }

    /// CR 614.1a: each replacement effect that adds to the noncombat damage
    /// that a source of `controller` deals to an opponent or to an
    /// opponent's permanent, as the permanent it is on and the damage it
    /// adds.
    pub(crate) fn noncombat_damage_bonuses(&self, controller: &str) -> Vec<(ObjectId, u32)> {
        self.rule_abilities()
            .into_iter()
            .filter_map(|(source_id, rule)| match rule {
                RuleAbility::NoncombatDamageBonus { amount } => self
                    .controller_of(source_id)
                    .is_some_and(|source_controller| source_controller == controller)
                    .then_some((source_id, amount)),
                _ => None,
            })
            .collect()
    }

    /// CR 400.11b: the cards that came from outside the game and are still
    /// in exile go back there.
    pub(crate) fn return_unplayed_outside_cards(&mut self) {
        let unplayed: Vec<(ObjectId, PlayerId)> = self
            .rule_effects()
            .filter_map(|kind| match kind {
                RuleEffectKind::FromOutsideTheGame { object, player }
                    if self.exile.contains(&object.object_id) && self.is_same_stay(object) =>
                {
                    Some((object.object_id, player.clone()))
                }
                _ => None,
            })
            .collect();
        for (object_id, player) in unplayed {
            self.exile.retain(|card| *card != object_id);
            if let Some(zones) = self.player_zones.get_mut(&player) {
                zones.sideboard.insert(object_id);
            }
        }
    }

    pub(crate) fn is_at_epoch(&self, object: &ObjectEpoch) -> bool {
        self.battlefield.contains(&object.object_id)
            && self
                .objects
                .get(&object.object_id)
                .is_some_and(|card| card.zone_timestamp == object.zone_timestamp)
    }

    pub(crate) fn object_epoch(&self, object_id: ObjectId) -> Option<ObjectEpoch> {
        let card = self.objects.get(&object_id)?;
        Some(ObjectEpoch {
            object_id,
            zone_timestamp: card.zone_timestamp,
        })
    }

    /// CR 400.7: the card is in exile and is the object it was when
    /// `object` was read there.
    pub(crate) fn is_exiled_at_epoch(&self, object: &ObjectEpoch) -> bool {
        self.exile.contains(&object.object_id)
            && self
                .objects
                .get(&object.object_id)
                .is_some_and(|card| card.zone_timestamp == object.zone_timestamp)
    }

    /// CR 122.1h: "If a permanent with a finality counter on it would
    /// die, exile it instead."
    fn has_finality_counter(&self, object_id: ObjectId) -> bool {
        self.objects
            .get(&object_id)
            .is_some_and(|card| card.counter_count(&CounterType::Finality) > 0)
    }

    pub(crate) fn is_exiled_instead_of_dying(&self, object_id: ObjectId) -> bool {
        self.has_finality_counter(object_id)
            || self.rule_effects().any(|kind| {
                matches!(
                    kind,
                    RuleEffectKind::ExileInsteadOfDying(object)
                        if object.object_id == object_id && self.is_at_epoch(object)
                )
            })
    }

    /// CR 701.43a: exerts a permanent. It does not untap during the next
    /// untap step of its controller.
    pub fn exert(&mut self, object_id: ObjectId) {
        let Some(object) = self.object_epoch(object_id) else {
            return;
        };
        let Some(controller) = self.controller_of(object_id).cloned() else {
            return;
        };
        self.add_rule_effect(
            RuleEffectKind::Exerted { object, controller },
            Duration::Indefinite,
        );
    }

    #[cfg(test)]
    pub(crate) fn is_exerted(&self, object_id: ObjectId) -> bool {
        self.rule_effects().any(|kind| {
            matches!(
                kind,
                RuleEffectKind::Exerted { object, .. }
                    if object.object_id == object_id && self.is_at_epoch(object)
            )
        })
    }

    /// CR 701.43a, 502.3: the permanents that stay tapped in the untap step
    /// of `controller`. The exertion is used up.
    pub(crate) fn take_exerted(&mut self, controller: &str) -> BTreeSet<ObjectId> {
        let exerted: BTreeSet<ObjectId> = self
            .rule_effects()
            .filter_map(|kind| match kind {
                RuleEffectKind::Exerted {
                    object,
                    controller: player,
                } if player == controller && self.is_at_epoch(object) => Some(object.object_id),
                _ => None,
            })
            .collect();
        self.continuous_effects.rule_effects.retain(|effect| {
            !matches!(
                &effect.kind,
                RuleEffectKind::Exerted { controller: player, .. } if player == controller
            )
        });
        exerted
    }
}

pub const ACTIVATED_ABILITIES_CANT_BE_ACTIVATED: &str =
    "an effect says that activated ability can't be activated";

/// The card name chosen for a static ability, stored as a named counter.
fn chosen_name(card: &CardInstance) -> Option<&str> {
    card.counters
        .iter()
        .find_map(|entry| match &entry.counter_type {
            CounterType::Named(name) => name.strip_prefix(CARD_NAME_COUNTER_PREFIX),
            _ => None,
        })
}

fn controller_matches(filter: &ControllerFilter, controller: &str, rule_controller: &str) -> bool {
    match filter {
        ControllerFilter::You => controller == rule_controller,
        ControllerFilter::Opponent => controller != rule_controller,
        ControllerFilter::Any => true,
    }
}

#[cfg(test)]
mod tests_free_cast_limit;
#[cfg(test)]
#[path = "rules/tests_legacy_permissions.rs"]
mod tests_legacy_permissions;
