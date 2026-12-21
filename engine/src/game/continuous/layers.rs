use std::rc::Rc;

use crate::game::ability::{Abilities, StaticAbility, BASIC_LAND_TYPES};
use crate::game::card::{CardInstance, CardType, ObjectId};
use crate::game::effect::{ControllerFilter, Selector};
use crate::game::event::effective_matches_filters;
use crate::game::keyword::Keyword;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::frozen::effects_of;
use super::statics::has_static_continuous;
use super::{AffectedSelector, ContinuousEffect, Duration, EffectiveCard, Layer, Modification};

/// CR 613.1: the number of the last layer.
const LAST_LAYER: u8 = 7;
/// CR 613.1g: layers 1 to 6 set every characteristic but power and
/// toughness.
const TYPE_LAYERS_END: u8 = 6;
/// CR 613.4a: the layer of the characteristic-defining abilities that set
/// power and toughness.
const CDA_LAYER: Layer = Layer::PowerToughnessA;
/// CR 303.4
const AURA: &str = "Aura";

/// CR 205.3i: the land types. A land that gets a new basic land type keeps
/// every subtype that is not on this list.
const LAND_TYPES: [&str; 16] = [
    "Cave",
    "Desert",
    "Forest",
    "Gate",
    "Island",
    "Lair",
    "Locus",
    "Mine",
    "Mountain",
    "Plains",
    "Power-Plant",
    "Sphere",
    "Swamp",
    "Tower",
    "Town",
    "Urza's",
];

impl GameState {
    /// CR 613: the computed characteristics of `object_id`, or `None` if the
    /// object is not in the game. CR 604.3: an object that is not on the
    /// battlefield has its printed characteristics with its
    /// characteristic-defining abilities applied.
    pub fn effective_card(&self, object_id: ObjectId) -> Option<EffectiveCard> {
        self.characteristics(object_id, &self.layered_effects(), false)
    }

    /// CR 614.12: the characteristics that `object_id` would have on the
    /// battlefield. Replacement effects that change how it enters read
    /// these.
    pub fn effective_card_as_entering(&self, object_id: ObjectId) -> Option<EffectiveCard> {
        self.characteristics(object_id, &self.layered_effects(), true)
    }

    /// CR 613: the computed characteristics of every permanent, with the
    /// continuous effects gathered once for all of them.
    pub(crate) fn effective_permanents(&self) -> Vec<(ObjectId, EffectiveCard)> {
        self.effective_cards(&self.battlefield)
    }

    /// CR 613: the computed characteristics of each of `object_ids` that
    /// is in the game, with the continuous effects gathered once for all
    /// of them.
    pub fn effective_cards<'a>(
        &self,
        object_ids: impl IntoIterator<Item = &'a ObjectId>,
    ) -> Vec<(ObjectId, EffectiveCard)> {
        let effects = self.layered_effects();
        object_ids
            .into_iter()
            .filter_map(|object_id| {
                Some((
                    *object_id,
                    self.characteristics(*object_id, &effects, false)?,
                ))
            })
            .collect()
    }

    /// CR 613.1f: whether a continuous effect gives a permanent a
    /// replacement ability.
    pub(crate) fn grants_replacement(&self) -> bool {
        self.layered_effects()
            .iter()
            .any(|effect| matches!(effect.modification, Modification::AddReplacement(_)))
    }

    /// CR 613.1f: whether a continuous effect gives a permanent a
    /// triggered ability.
    pub(crate) fn grants_triggered_ability(&self) -> bool {
        self.layered_effects()
            .iter()
            .any(|effect| matches!(effect.modification, Modification::AddTriggeredAbility(_)))
    }

    pub fn has_effective_keyword(&self, object_id: ObjectId, keyword: &Keyword) -> bool {
        self.effective_card(object_id)
            .is_some_and(|card| card.has_keyword(keyword))
    }

    /// CR 611.2c: adds the effect of a resolving spell or ability. The
    /// objects it names are affected only while they stay the permanents
    /// they are now.
    pub fn add_continuous_effect(&mut self, mut effect: ContinuousEffect) {
        effect.affected_epochs = effect
            .affected_objects()
            .iter()
            .filter_map(|object_id| {
                let card = self.objects.get(object_id)?;
                Some((*object_id, card.zone_timestamp))
            })
            .collect();
        self.continuous_effects.add(effect);
    }

    /// Every continuous effect that applies now: the stored effects of
    /// resolved spells and abilities, and the effects of the static
    /// abilities of permanents (CR 611.3).
    fn layered_effects(&self) -> Rc<Vec<ContinuousEffect>> {
        effects_of(self, || self.gather_layered_effects())
    }

    fn gather_layered_effects(&self) -> Vec<ContinuousEffect> {
        let mut effects: Vec<ContinuousEffect> = self
            .continuous_effects
            .active(&self.battlefield)
            .cloned()
            .collect();
        let statics = self.static_effects();
        if statics.is_empty() {
            return effects;
        }

        // CR 613.6: a static ability that another effect removed has no
        // effect. One pass with every static ability shows which sources
        // keep theirs. Abilities are set by layer 6 (CR 613.1f), so the
        // pass skips power and toughness. With no effect that removes
        // abilities, every source keeps them and the pass is skipped.
        let mut with_statics = effects.clone();
        with_statics.extend(statics.iter().cloned());
        if !with_statics.iter().any(removes_abilities) {
            effects.extend(statics);
            return effects;
        }
        effects.extend(statics.into_iter().filter(|effect| {
            self.characteristics_through(effect.source, &with_statics, false, TYPE_LAYERS_END)
                .is_some_and(|source| has_static_continuous(&source.abilities))
        }));
        effects
    }

    fn characteristics(
        &self,
        object_id: ObjectId,
        effects: &[ContinuousEffect],
        as_entering: bool,
    ) -> Option<EffectiveCard> {
        self.characteristics_through(object_id, effects, as_entering, LAST_LAYER)
    }

    /// The characteristics after the layers up to `last_layer` (CR 613.1).
    fn characteristics_through(
        &self,
        object_id: ObjectId,
        effects: &[ContinuousEffect],
        as_entering: bool,
        last_layer: u8,
    ) -> Option<EffectiveCard> {
        let card = self.objects.get(&object_id)?;
        let mut effective = EffectiveCard::from_printed(card);
        if let Some(colors) = self.split_spell_colors(object_id) {
            effective.colors = colors;
        }
        // CR 702.103b, 205.1a: the creature type and the creature subtypes
        // are replaced while the spell is a bestowed Aura spell.
        if self.is_bestowed_spell(object_id) {
            effective.card_types = vec![CardType::Enchantment];
            effective.subtypes = vec![AURA.into()];
        }
        // CR 604.3: a characteristic-defining ability functions in every
        // zone. On the battlefield it is one of `effects`.
        let defining = if self.battlefield.contains(&object_id) || CDA_LAYER.number() > last_layer {
            vec![]
        } else {
            characteristic_defining_effects(card)
        };

        if as_entering || self.battlefield.contains(&object_id) {
            for layer in Layer::ORDER
                .into_iter()
                .filter(|layer| layer.number() <= last_layer)
            {
                let mut in_layer: Vec<&ContinuousEffect> = effects
                    .iter()
                    .chain(&defining)
                    .filter(|effect| effect.layer == layer)
                    .collect();
                in_layer.sort_by_key(|effect| (effect.timestamp, effect.source));
                let mut counters_applied = layer != Layer::Ability;
                for effect in in_layer {
                    if !counters_applied && effect.timestamp > card.zone_timestamp {
                        add_keyword_counters(card, &mut effective);
                        counters_applied = true;
                    }
                    if self.effect_affects(effect, card, &effective) {
                        let counted = self.counted_for(effect, effects);
                        apply(self, card.id, effect, layer, counted, &mut effective);
                    }
                }
                if !counters_applied {
                    add_keyword_counters(card, &mut effective);
                }
            }
        } else {
            add_keyword_counters(card, &mut effective);
            for effect in &defining {
                let counted = self.counted_for(effect, effects);
                apply(self, card.id, effect, effect.layer, counted, &mut effective);
            }
            self.apply_statics_of_zone(card, &mut effective);
        }

        // CR 613.4c: +1/+1 and -1/-1 counters apply in layer 7c.
        if let Some(power) = effective.power {
            let modifier = card.pt_counter_modifier();
            effective.power = Some(power + modifier.power);
            effective.toughness = effective
                .toughness
                .map(|toughness| toughness + modifier.toughness);
        }
        Some(effective)
    }

    /// CR 113.6: a static ability of a card that says it functions in the
    /// zone the card is in, such as "As long as Grist isn't on the
    /// battlefield, it's a 1/1 Insect creature in addition to its other
    /// types."
    fn apply_statics_of_zone(&self, card: &CardInstance, effective: &mut EffectiveCard) {
        let statics = &card.definition.abilities.static_abilities;
        if statics.keys().all(|zone| *zone == ZoneType::Battlefield) {
            return;
        }
        let Some((zone, _)) = self.find_zone(card.id) else {
            return;
        };
        for ability in card.definition.abilities.static_in(zone) {
            let StaticAbility::Continuous(ability) = ability else {
                continue;
            };
            if ability.affected != AffectedSelector::Source {
                continue;
            }
            let effect = ContinuousEffect::new(
                card.id,
                ability.layer,
                Duration::WhileSourceOnBattlefield,
                AffectedSelector::Source,
                ability.modification.clone(),
            );
            apply(self, card.id, &effect, ability.layer, 0, effective);
        }
    }

    /// CR 613.4c: how many permanents a "for each" power and toughness
    /// effect counts. Their types come from layers 1 to 6, so two such
    /// effects never wait on each other.
    fn counted_for(&self, effect: &ContinuousEffect, effects: &[ContinuousEffect]) -> u32 {
        let count = match &effect.modification {
            Modification::ModifyPTPerCount { count, .. }
            | Modification::SetPTToCount(count)
            | Modification::SetPTToCountPlus { count, .. } => count,
            Modification::SetPTToDomain => return self.domain_of_source(effect, effects),
            _ => return 0,
        };
        let Some(source) = self.objects.get(&effect.source) else {
            return 0;
        };
        let (controller, filters, creatures_only) = match count {
            Selector::Creatures {
                controller,
                filters,
            } => (controller, filters, true),
            Selector::Permanents {
                controller,
                filters,
            } => (controller, filters, false),
            Selector::Players { .. } => return 0,
        };
        let matching = self
            .battlefield
            .iter()
            .filter(|object_id| {
                let Some(card) = self.objects.get(object_id) else {
                    return false;
                };
                let controller_matches = match controller {
                    ControllerFilter::You => card.controller() == source.controller(),
                    ControllerFilter::Opponent => card.controller() != source.controller(),
                    ControllerFilter::Any => true,
                };
                if !controller_matches {
                    return false;
                }
                let Some(typed) =
                    self.characteristics_through(**object_id, effects, false, TYPE_LAYERS_END)
                else {
                    return false;
                };
                (!creatures_only || typed.is_creature())
                    && effective_matches_filters(
                        self,
                        **object_id,
                        &typed,
                        filters,
                        Some(effect.source),
                    )
            })
            .count();
        u32::try_from(matching).unwrap_or(u32::MAX)
    }

    /// CR 207.2c, 613.4a: the basic land types among the lands of the
    /// controller of the effect's source. Their types come from layers 1
    /// to 6.
    fn domain_of_source(&self, effect: &ContinuousEffect, effects: &[ContinuousEffect]) -> u32 {
        let Some(source) = self.objects.get(&effect.source) else {
            return 0;
        };
        let lands: Vec<EffectiveCard> = self
            .battlefield
            .iter()
            .filter(|object_id| {
                self.objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == source.controller())
            })
            .filter_map(|object_id| {
                self.characteristics_through(*object_id, effects, false, TYPE_LAYERS_END)
            })
            .collect();
        basic_land_types_among(lands.iter())
    }

    /// CR 207.2c: domain counts the basic land types among lands
    /// `player_id` controls.
    pub fn domain_count(&self, player_id: &str) -> u32 {
        let lands: Vec<EffectiveCard> = self
            .effective_permanents()
            .into_iter()
            .filter(|(object_id, _)| {
                self.objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == player_id)
            })
            .map(|(_, effective)| effective)
            .collect();
        basic_land_types_among(lands.iter())
    }

    fn effect_affects(
        &self,
        effect: &ContinuousEffect,
        card: &CardInstance,
        effective: &EffectiveCard,
    ) -> bool {
        let same_object = effect
            .affected_epochs
            .get(&card.id)
            .is_none_or(|epoch| *epoch == card.zone_timestamp);
        match &effect.affected {
            AffectedSelector::Source => effect.source == card.id,
            AffectedSelector::Object(affected) => *affected == card.id && same_object,
            AffectedSelector::Objects(objects) => objects.contains(&card.id) && same_object,
            AffectedSelector::Filter(filter) => {
                let Some(source) = self.objects.get(&effect.source) else {
                    return false;
                };
                filter.matches(card, effective, effect.source, source.controller())
            }
            AffectedSelector::Matching {
                controller,
                filters,
            } => {
                let Some(source) = self.objects.get(&effect.source) else {
                    return false;
                };
                let controller_matches = match controller {
                    ControllerFilter::You => card.controller() == source.controller(),
                    ControllerFilter::Opponent => card.controller() != source.controller(),
                    ControllerFilter::Any => true,
                };
                controller_matches
                    && effective_matches_filters(
                        self,
                        card.id,
                        effective,
                        filters,
                        Some(effect.source),
                    )
            }
            AffectedSelector::AttachedTo => self
                .objects
                .get(&effect.source)
                .and_then(|source| source.attached_to)
                .is_some_and(|attached| {
                    attached.object_id == card.id && attached.zone_timestamp == card.zone_timestamp
                }),
        }
    }
}

impl EffectiveCard {
    fn from_printed(card: &CardInstance) -> Self {
        let definition = &card.definition;
        Self {
            power: definition.power,
            toughness: definition.toughness,
            card_types: definition.card_types.clone(),
            subtypes: definition.subtypes.clone(),
            supertypes: definition.supertypes.clone(),
            colors: definition.colors.clone(),
            keywords: card.keywords.clone(),
            abilities: definition.abilities.clone(),
        }
    }
}

/// CR 604.3a: the printed abilities of `card` that define its power and
/// toughness. Such an ability affects only the object it is on and has no
/// condition.
fn characteristic_defining_effects(card: &CardInstance) -> Vec<ContinuousEffect> {
    card.definition
        .abilities
        .static_in(ZoneType::Battlefield)
        .iter()
        .filter_map(|ability| match ability {
            StaticAbility::Continuous(ability)
                if ability.layer == CDA_LAYER
                    && ability.affected == AffectedSelector::Source
                    && ability.condition.is_none() =>
            {
                Some(ContinuousEffect {
                    timestamp: card.zone_timestamp,
                    ..ContinuousEffect::new(
                        card.id,
                        ability.layer,
                        Duration::WhileSourceOnBattlefield,
                        AffectedSelector::Source,
                        ability.modification.clone(),
                    )
                })
            }
            _ => None,
        })
        .collect()
}

/// CR 122.1b, 613.1f: keyword counters add their keywords in layer 6, so an
/// earlier effect in layer 4 such as Blood Moon (CR 305.7) does not remove
/// them. CR 613.7c gives each counter the timestamp of when it was put on.
/// Counters carry no timestamp here, so they take the timestamp of the
/// object entering its zone.
fn add_keyword_counters(card: &CardInstance, effective: &mut EffectiveCard) {
    for keyword in card.keyword_counter_grants() {
        *effective.keywords.entry(keyword).or_insert(0) += 1;
    }
}

fn apply(
    state: &GameState,
    object_id: ObjectId,
    effect: &ContinuousEffect,
    layer: Layer,
    counted: u32,
    effective: &mut EffectiveCard,
) {
    match (layer, &effect.modification) {
        (
            Layer::Type,
            Modification::SetTypes {
                card_types,
                subtypes,
                supertypes,
            },
        ) => {
            if let Some(card_types) = card_types {
                effective.card_types = card_types.clone();
            }
            if let Some(subtypes) = subtypes {
                effective.subtypes = subtypes.clone();
            }
            if let Some(supertypes) = supertypes {
                effective.supertypes = supertypes.clone();
            }
        }
        (
            Layer::Type,
            Modification::AddTypes {
                card_types,
                subtypes,
                supertypes,
            },
        ) => {
            add_missing(&mut effective.card_types, card_types);
            add_missing(&mut effective.subtypes, subtypes);
            add_missing(&mut effective.supertypes, supertypes);
        }
        (Layer::Type, Modification::SetLandTypes(land_types)) => {
            set_land_types(effective, land_types);
        }
        (Layer::Color, Modification::SetColors(colors)) => {
            effective.colors = colors.clone();
        }
        (Layer::Ability, Modification::AddKeyword(keyword)) => {
            *effective.keywords.entry(keyword.clone()).or_insert(0) += 1;
        }
        (Layer::Ability, Modification::RemoveKeyword(keyword)) => {
            effective.keywords.remove(keyword);
        }
        (Layer::Ability, Modification::AddActivatedAbility(ability)) => {
            effective
                .abilities
                .activated
                .entry(ZoneType::Battlefield)
                .or_default()
                .push((**ability).clone());
        }
        (Layer::Ability, Modification::AddTriggeredAbility(ability)) => {
            effective
                .abilities
                .triggered
                .entry(ZoneType::Battlefield)
                .or_default()
                .push((**ability).clone());
        }
        (Layer::Ability, Modification::AddReplacement(ability)) => {
            effective
                .abilities
                .static_abilities
                .entry(ZoneType::Battlefield)
                .or_default()
                .push((**ability).clone());
        }
        (Layer::Ability, Modification::RemoveAbilities) => {
            effective.keywords.clear();
            effective.abilities = Abilities::default();
        }
        (
            Layer::PowerToughnessA | Layer::PowerToughnessB,
            Modification::SetPT { power, toughness },
        ) => {
            effective.power = Some(*power);
            effective.toughness = Some(*toughness);
        }
        (Layer::PowerToughnessB, Modification::SetPTToManaValue) => {
            let mana_value = i32::try_from(state.mana_value(object_id)).unwrap_or(i32::MAX);
            effective.power = Some(mana_value);
            effective.toughness = Some(mana_value);
        }
        (Layer::PowerToughnessA, Modification::SetPTToCount(_) | Modification::SetPTToDomain) => {
            let counted = i32::try_from(counted).unwrap_or(i32::MAX);
            effective.power = Some(counted);
            effective.toughness = Some(counted);
        }
        (Layer::PowerToughnessA, Modification::SetPTToCountPlus { bonus, .. }) => {
            let counted = i32::try_from(counted)
                .unwrap_or(i32::MAX)
                .saturating_add(*bonus);
            effective.power = Some(counted);
            effective.toughness = Some(counted);
        }
        (Layer::PowerToughnessA, Modification::SetPTToCardTypesInGraveyard { toughness_bonus }) => {
            let controller = state.objects.get(&object_id).map(|card| card.controller());
            let types = controller.map_or(0, |player| state.card_types_in_graveyard(player));
            let types = i32::try_from(types).unwrap_or(i32::MAX);
            effective.power = Some(types);
            effective.toughness = Some(types.saturating_add(*toughness_bonus));
        }
        (
            Layer::PowerToughnessC,
            Modification::ModifyPTPerCardsInGraveyard {
                power,
                toughness,
                per,
            },
        ) => {
            let controller = state
                .objects
                .get(&effect.source)
                .map(|card| card.controller());
            let cards = controller.map_or(0, |player| state.graveyard_size(player));
            let times = i32::try_from(cards.checked_div(*per).unwrap_or(0)).unwrap_or(i32::MAX);
            modify_pt(
                effective,
                power.saturating_mul(times),
                toughness.saturating_mul(times),
            );
        }
        (Layer::PowerToughnessC, Modification::ModifyPT { power, toughness }) => {
            modify_pt(effective, *power, *toughness);
        }
        (
            Layer::PowerToughnessC,
            Modification::ModifyPTPerCount {
                power, toughness, ..
            },
        ) => {
            let times = i32::try_from(counted).unwrap_or(i32::MAX);
            modify_pt(
                effective,
                power.saturating_mul(times),
                toughness.saturating_mul(times),
            );
        }
        _ => {}
    }
}

/// CR 305.6: how many of the five basic land types the lands among
/// `permanents` have.
fn basic_land_types_among<'a>(permanents: impl Iterator<Item = &'a EffectiveCard>) -> u32 {
    let lands: Vec<&EffectiveCard> = permanents
        .filter(|permanent| permanent.card_types.contains(&CardType::Land))
        .collect();
    let types = BASIC_LAND_TYPES
        .iter()
        .filter(|land_type| {
            lands
                .iter()
                .any(|land| land.subtypes.iter().any(|subtype| subtype == *land_type))
        })
        .count();
    u32::try_from(types).unwrap_or(u32::MAX)
}

/// CR 305.7, 613.1f: the modifications that take abilities away.
fn removes_abilities(effect: &ContinuousEffect) -> bool {
    matches!(
        effect.modification,
        Modification::RemoveAbilities | Modification::SetLandTypes(_)
    )
}

fn modify_pt(effective: &mut EffectiveCard, power: i32, toughness: i32) {
    if let Some(current) = effective.power {
        effective.power = Some(current + power);
    }
    if let Some(current) = effective.toughness {
        effective.toughness = Some(current + toughness);
    }
}

fn add_missing<T: Clone + PartialEq>(current: &mut Vec<T>, added: &[T]) {
    for item in added {
        if !current.contains(item) {
            current.push(item.clone());
        }
    }
}

fn set_land_types(effective: &mut EffectiveCard, land_types: &[String]) {
    if !effective.card_types.contains(&CardType::Land) {
        return;
    }
    effective
        .subtypes
        .retain(|subtype| !LAND_TYPES.contains(&subtype.as_str()));
    effective.subtypes.extend(land_types.iter().cloned());
    effective.keywords.clear();
    effective.abilities = Abilities::default();
}

#[cfg(test)]
#[path = "tests_cda_zones.rs"]
mod tests_cda_zones;
