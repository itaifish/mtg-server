use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardInstance, ObjectId, PlayerId, Supertype};
use crate::game::continuous::{AffectedSelector, Layer, Modification, StaticContinuous};
use crate::game::effect::extended::{ExtendedAnswer, ObjectRef};
use crate::game::effect::toolbox::{ToolboxEffect, ToolboxStep};
use crate::game::effect::{Effect, LibraryFilter, PlayerSpec, Value};
use crate::game::event::{GameEvent, TriggerEvent, TriggerFilter};
use crate::game::zone::ZoneType;

use super::choice::AnswerContinuation;
use super::GameState;

pub(crate) const RING_NAME: &str = "The Ring";
const RING_LEGENDARY: &str =
    "Your Ring-bearer is legendary and can't be blocked by creatures with greater power.";
const RING_LOOT: &str = "Whenever your Ring-bearer attacks, draw a card, then discard a card.";
const RING_SACRIFICE: &str = "Whenever your Ring-bearer becomes blocked by a creature, the blocking creature's controller sacrifices it at end of combat.";
const RING_DRAIN: &str =
    "Whenever your Ring-bearer deals combat damage to a player, each opponent loses 3 life.";
/// CR 701.54c: the number of temptations that gives the Ring each ability.
const LOOT_LEVEL: u32 = 2;
const SACRIFICE_LEVEL: u32 = 3;
const DRAIN_LEVEL: u32 = 4;
const RING_DRAIN_LIFE: u32 = 3;
const ONE: u32 = 1;
const RULES_SEPARATOR: &str = "\n";

/// CR 701.54: the Ring of one player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingState {
    /// CR 701.54c: how many times the Ring has tempted the player.
    pub tempted: u32,
    /// CR 701.54c: the emblem named The Ring.
    pub emblem: ObjectId,
    /// CR 701.54a
    pub bearer: Option<ObjectId>,
}

/// CR 607.2a: a card exiled with a permanent, for the ability of that
/// permanent that refers to "the exiled card".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExiledWith {
    pub source: ObjectId,
    pub card: ObjectId,
    /// The source has left the battlefield since it exiled the card.
    pub released: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolboxState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rings: BTreeMap<PlayerId, RingState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exiled_with: Vec<ExiledWith>,
}

impl ToolboxState {
    pub fn is_empty(&self) -> bool {
        self.rings.is_empty() && self.exiled_with.is_empty()
    }
}

impl AnswerContinuation {
    /// Hidden cards the decision shows in addition to its legal choices.
    pub(crate) fn revealed_cards(&self) -> &[ObjectId] {
        match self {
            Self::Extended(ExtendedAnswer::Toolbox(
                ToolboxStep::RitualSacrifice { looked } | ToolboxStep::RitualPut { looked },
            )) => looked,
            Self::Extended(ExtendedAnswer::MoveChosenFromRevealed { revealed, .. }) => revealed,
            _ => &[],
        }
    }
}

impl GameState {
    /// CR 701.26a: taps the permanent. Returns whether it was untapped.
    pub(crate) fn tap_permanent(&mut self, object_id: ObjectId) -> bool {
        let Some(card) = self.objects.get_mut(&object_id) else {
            return false;
        };
        if card.tapped {
            return false;
        }
        card.tapped = true;
        let watches = card
            .definition
            .abilities
            .triggered_in(ZoneType::Battlefield)
            .iter()
            .any(|ability| ability.trigger == TriggerEvent::BecomesTapped);
        if watches {
            let controller = card.controller().clone();
            self.emit_event(&GameEvent::BecameTapped {
                object_id,
                controller,
            });
        }
        true
    }

    /// CR 701.54c: the Ring tempts the player one more time. The player
    /// gets the emblem the first time.
    pub(crate) fn tempt_with_ring(&mut self, player_id: &PlayerId) {
        if !self.toolbox.rings.contains_key(player_id) {
            let emblem = self.create_ring_emblem(player_id);
            self.toolbox.rings.insert(
                player_id.clone(),
                RingState {
                    tempted: 0,
                    emblem,
                    bearer: None,
                },
            );
        }
        if let Some(ring) = self.toolbox.rings.get_mut(player_id) {
            ring.tempted = ring.tempted.saturating_add(ONE);
        }
        self.refresh_ring_emblem(player_id);
    }

    fn create_ring_emblem(&mut self, controller: &PlayerId) -> ObjectId {
        let id = self.new_object_id();
        let definition = CardDefinition {
            name: RING_NAME.into(),
            ..Default::default()
        };
        let mut emblem = CardInstance::new(id, controller.clone(), definition);
        emblem.controller = Some(controller.clone());
        emblem.is_emblem = true;
        emblem.zone_timestamp = self.continuous_effects.take_timestamp();
        self.objects.insert(id, emblem);
        self.command.insert(id);
        id
    }

    /// CR 701.54a: the creature becomes the Ring-bearer of its controller.
    pub(crate) fn set_ring_bearer(&mut self, player_id: &PlayerId, creature: ObjectId) {
        if let Some(ring) = self.toolbox.rings.get_mut(player_id) {
            ring.bearer = Some(creature);
        }
        self.refresh_ring_emblem(player_id);
    }

    /// CR 701.54c: the emblem has the abilities of its level, and makes
    /// the Ring-bearer legendary.
    fn refresh_ring_emblem(&mut self, player_id: &PlayerId) {
        let Some(ring) = self.toolbox.rings.get(player_id).cloned() else {
            return;
        };
        let legendary: Vec<StaticAbility> = ring
            .bearer
            .map(|bearer| {
                StaticContinuous {
                    layer: Layer::Type,
                    affected: AffectedSelector::Object(bearer),
                    modification: Modification::AddTypes {
                        card_types: vec![],
                        subtypes: vec![],
                        supertypes: vec![Supertype::Legendary],
                    },
                    condition: None,
                }
                .into()
            })
            .into_iter()
            .collect();
        let text = [
            (ONE, RING_LEGENDARY),
            (LOOT_LEVEL, RING_LOOT),
            (SACRIFICE_LEVEL, RING_SACRIFICE),
            (DRAIN_LEVEL, RING_DRAIN),
        ]
        .iter()
        .filter(|(level, _)| ring.tempted >= *level)
        .map(|(_, line)| *line)
        .collect::<Vec<_>>()
        .join(RULES_SEPARATOR);
        if let Some(emblem) = self.objects.get_mut(&ring.emblem) {
            emblem.definition.rules_text = text;
            emblem.definition.abilities = Abilities {
                static_abilities: [(ZoneType::Battlefield, legendary)].into(),
                ..Default::default()
            };
        }
    }

    /// CR 701.54a, 701.54e: the player whose Ring-bearer the permanent is.
    pub(crate) fn ring_bearer_owner(&self, object_id: ObjectId) -> Option<&PlayerId> {
        if !self.battlefield.contains(&object_id) {
            return None;
        }
        let controller = self.objects.get(&object_id)?.controller();
        self.toolbox
            .rings
            .iter()
            .find(|(player, ring)| ring.bearer == Some(object_id) && *player == controller)
            .map(|(player, _)| player)
    }

    /// CR 701.54c: the Ring-bearer "can't be blocked by creatures with
    /// greater power".
    pub(crate) fn ring_stops_block(&self, attacker: ObjectId, blocker: ObjectId) -> bool {
        if self.ring_bearer_owner(attacker).is_none() {
            return false;
        }
        let power = |object_id| {
            self.effective_card(object_id)
                .and_then(|card| card.power)
                .unwrap_or(0)
        };
        power(blocker) > power(attacker)
    }

    /// CR 701.54c: the triggered abilities the Ring has for each player,
    /// with the Ring-bearer they watch.
    pub(crate) fn ring_triggers(&self) -> Vec<(ObjectId, PlayerId, Vec<TriggeredAbility>)> {
        self.toolbox
            .rings
            .iter()
            .filter_map(|(player, ring)| {
                let bearer = ring.bearer?;
                self.ring_bearer_owner(bearer)?;
                let abilities = ring_abilities(ring.tempted);
                (!abilities.is_empty()).then(|| (bearer, player.clone(), abilities))
            })
            .collect()
    }

    /// CR 701.54a: a permanent that leaves the battlefield stops being a
    /// Ring-bearer. CR 607.2a: the cards exiled with it are released to
    /// its leaves-the-battlefield ability.
    pub(crate) fn toolbox_left_battlefield(&mut self, object_id: ObjectId) {
        let owners: Vec<PlayerId> = self
            .toolbox
            .rings
            .iter()
            .filter(|(_, ring)| ring.bearer == Some(object_id))
            .map(|(player, _)| player.clone())
            .collect();
        for player in owners {
            if let Some(ring) = self.toolbox.rings.get_mut(&player) {
                ring.bearer = None;
            }
            self.refresh_ring_emblem(&player);
        }
        for link in &mut self.toolbox.exiled_with {
            if link.source == object_id {
                link.released = true;
            }
        }
    }

    /// CR 607.2a: links an exiled card to the permanent that exiled it.
    pub(crate) fn link_exiled_with(&mut self, source: ObjectId, card: ObjectId) {
        self.toolbox.exiled_with.push(ExiledWith {
            source,
            card,
            released: false,
        });
    }

    /// CR 607.2a: whether a card was exiled with the permanent before it
    /// left the battlefield and has not been taken yet.
    pub(crate) fn has_released_exile(&self, source: ObjectId) -> bool {
        self.toolbox
            .exiled_with
            .iter()
            .any(|link| link.source == source && link.released)
    }

    /// CR 607.2a: one card that was exiled with the permanent before it
    /// left the battlefield. Each card is returned once.
    pub(crate) fn take_released_exile(&mut self, source: ObjectId) -> Option<ObjectId> {
        let position = self
            .toolbox
            .exiled_with
            .iter()
            .position(|link| link.source == source && link.released)?;
        Some(self.toolbox.exiled_with.remove(position).card)
    }

    /// CR 113.6: whether a search finds the card, with the characteristics
    /// the card has in the zone it is in.
    pub(crate) fn card_matches_search(&self, object_id: ObjectId, filter: &LibraryFilter) -> bool {
        let Some(card) = self.objects.get(&object_id) else {
            return false;
        };
        let statics = &card.definition.abilities.static_abilities;
        if statics.keys().all(|zone| *zone == ZoneType::Battlefield) {
            return filter.matches(&card.definition);
        }
        let Some(effective) = self.effective_card(object_id) else {
            return false;
        };
        filter.matches(&CardDefinition {
            card_types: effective.card_types,
            subtypes: effective.subtypes,
            supertypes: effective.supertypes,
            colors: effective.colors,
            ..card.definition.clone()
        })
    }

    pub(crate) fn creature_cards_in_graveyard(&self, player_id: &str) -> u32 {
        let count = self
            .player_zones
            .get(player_id)
            .map(|zones| {
                zones
                    .graveyard
                    .iter()
                    .filter(|card| {
                        self.effective_card(**card)
                            .is_some_and(|effective| effective.is_creature())
                    })
                    .count()
            })
            .unwrap_or(0);
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}

/// CR 701.54c: the triggered abilities of the Ring after `tempted`
/// temptations. The source of each is the Ring-bearer.
fn ring_abilities(tempted: u32) -> Vec<TriggeredAbility> {
    let loot = TriggeredAbility {
        trigger: TriggerEvent::Attacks,
        filters: vec![TriggerFilter::SourceAttacks],
        effect: Effect::Sequence(vec![
            Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
            Effect::Discard {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
        ]),
        needs_targets: false,
        target_optional: false,
        description: RING_LOOT.into(),
    };
    let sacrifice = TriggeredAbility {
        trigger: TriggerEvent::BecomesBlocked,
        filters: vec![],
        effect: ToolboxEffect::SacrificeAtEndOfCombat {
            creature: ObjectRef::EventObject,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: RING_SACRIFICE.into(),
    };
    let drain = TriggeredAbility {
        trigger: TriggerEvent::DamageDealt,
        filters: vec![
            TriggerFilter::IsSelf,
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
        ],
        effect: Effect::LoseLife {
            amount: Value::Constant(RING_DRAIN_LIFE),
            player: PlayerSpec::Opponent,
        },
        needs_targets: false,
        target_optional: false,
        description: RING_DRAIN.into(),
    };
    [
        (LOOT_LEVEL, loot),
        (SACRIFICE_LEVEL, sacrifice),
        (DRAIN_LEVEL, drain),
    ]
    .into_iter()
    .filter(|(level, _)| tempted >= *level)
    .map(|(_, ability)| ability)
    .collect()
}
