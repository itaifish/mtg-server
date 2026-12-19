#[cfg(test)]
use crate::game::ability::all_activated;
use crate::game::ability::{AbilityEffect, ActivatedAbility};
#[cfg(test)]
use crate::game::card::CardDefinition;
use crate::game::card::{CardInstance, CardType, ObjectId, Supertype};
use crate::game::continuous::EffectiveCard;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::Filter;
use crate::game::mana::{Color, ManaProduction, ManaType};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// The characteristics that a filter reads.
struct Subject<'a> {
    card_types: &'a [CardType],
    subtypes: &'a [String],
    supertypes: &'a [Supertype],
    colors: &'a [Color],
    power: Option<i32>,
    toughness: Option<i32>,
    /// CR 202.3a: an object with no mana cost has mana value 0.
    mana_value: u32,
    activated: Vec<ActivatedAbility>,
    attacking: bool,
    blocking: bool,
    token: bool,
    entered_this_turn: bool,
    source_id: Option<ObjectId>,
    object_id: ObjectId,
    zone_timestamp: u64,
}

impl Subject<'_> {
    fn matches(&self, filter: &Filter) -> bool {
        match filter {
            Filter::HasType(name) => self
                .card_types
                .iter()
                .any(|card_type| format!("{card_type:?}") == *name),
            Filter::HasSubtype(subtype) => self.subtypes.contains(subtype),
            Filter::HasColor(color) => self.colors.contains(color),
            Filter::PowerLessOrEqual(limit) => self.power.is_some_and(|power| power <= *limit),
            Filter::PowerGreaterOrEqual(limit) => self.power.is_some_and(|power| power >= *limit),
            Filter::ToughnessLessOrEqual(limit) => {
                self.toughness.is_some_and(|toughness| toughness <= *limit)
            }
            Filter::ManaValueLessOrEqual(limit) => self.mana_value <= *limit,
            Filter::ManaValueEqual(value) => self.mana_value == *value,
            // The controller's graveyard needs the game state, so this is
            // checked in `effective_matches_filters`.
            Filter::ManaValueAtMostControllerGraveyard => true,
            Filter::Extended(extended) => self.matches_extended(extended),
        }
    }

    fn matches_extended(&self, filter: &ExtendedFilter) -> bool {
        match filter {
            ExtendedFilter::Not(inner) => !self.matches(inner),
            ExtendedFilter::Colored => !self.colors.is_empty(),
            ExtendedFilter::Supertype(supertype) => self.supertypes.contains(supertype),
            ExtendedFilter::CardType(card_type) => self.card_types.contains(card_type),
            ExtendedFilter::Attacking => self.attacking,
            ExtendedFilter::Blocking => self.blocking,
            ExtendedFilter::ProducesMana(mana_type) => self.produces(*mana_type),
            ExtendedFilter::Token => self.token,
            ExtendedFilter::EnteredThisTurn => self.entered_this_turn,
            ExtendedFilter::OtherThanSource => self
                .source_id
                .is_some_and(|source| source != self.object_id),
            ExtendedFilter::OtherThanEventObject => false,
            ExtendedFilter::OtherThan(epoch) => {
                epoch.object_id != self.object_id || epoch.zone_timestamp != self.zone_timestamp
            }
            ExtendedFilter::AnyOf(filters) => filters.iter().any(|filter| self.matches(filter)),
            // CR 107.3: X is unknown until `bind_x` writes it in.
            ExtendedFilter::ManaValueAtMostX => false,
            ExtendedFilter::TriggeredAbility => false,
        }
    }

    fn produces(&self, mana_type: ManaType) -> bool {
        self.activated.iter().any(|ability| {
            let productions: Vec<&ManaProduction> = match &ability.effect {
                AbilityEffect::AddMana(productions) => productions.iter().collect(),
                AbilityEffect::AddManaConditional { base, bonus, .. } => {
                    base.iter().chain(bonus).collect()
                }
                AbilityEffect::AddManaWithEffect { produced, .. } => produced.iter().collect(),
                AbilityEffect::Effect(_) => vec![],
            };
            ability.is_mana_ability
                && productions
                    .iter()
                    .any(|production| production.mana_type == mana_type)
        })
    }
}

/// Whether the printed characteristics of a card match every filter.
#[cfg(test)]
pub fn card_matches_filters(definition: &CardDefinition, filters: &[Filter]) -> bool {
    let subject = Subject {
        card_types: &definition.card_types,
        subtypes: &definition.subtypes,
        supertypes: &definition.supertypes,
        colors: &definition.colors,
        power: definition.power,
        toughness: definition.toughness,
        mana_value: mana_value_of(definition),
        activated: all_activated(definition, ZoneType::Battlefield),
        attacking: false,
        blocking: false,
        token: definition.token_source.is_some(),
        entered_this_turn: false,
        source_id: None,
        object_id: 0,
        zone_timestamp: 0,
    };
    filters.iter().all(|filter| subject.matches(filter))
}

/// CR 613: whether the object matches every filter after continuous
/// effects. An object that is not on the battlefield is read as printed.
pub fn object_matches_filters(state: &GameState, object_id: ObjectId, filters: &[Filter]) -> bool {
    object_matches_filters_from(state, object_id, filters, None)
}

/// As `object_matches_filters`, with the source that a filter such as
/// "other than this permanent" refers to.
pub fn object_matches_filters_from(
    state: &GameState,
    object_id: ObjectId,
    filters: &[Filter],
    source_id: Option<ObjectId>,
) -> bool {
    let Some(effective) = state.effective_card(object_id) else {
        return false;
    };
    effective_matches_filters(state, object_id, &effective, filters, source_id)
}

/// As `object_matches_filters_from`, for characteristics the caller has
/// already worked out. A layer 7 effect that counts permanents reads their
/// types without their power and toughness (CR 613.4).
pub(crate) fn effective_matches_filters(
    state: &GameState,
    object_id: ObjectId,
    effective: &EffectiveCard,
    filters: &[Filter],
    source_id: Option<ObjectId>,
) -> bool {
    let card = state.objects.get(&object_id);
    let on_battlefield = state.battlefield.contains(&object_id);
    let attacking = on_battlefield
        && state.combat.as_ref().is_some_and(|combat| {
            combat
                .attackers
                .iter()
                .any(|attacker| attacker.object_id == object_id)
        });
    let blocking = on_battlefield
        && state.combat.as_ref().is_some_and(|combat| {
            combat
                .blockers
                .iter()
                .any(|blocker| !blocker.removed && blocker.object_id == object_id)
        });
    let activated = if on_battlefield {
        effective.activated_abilities(ZoneType::Battlefield)
    } else {
        vec![]
    };
    let subject = Subject {
        card_types: &effective.card_types,
        subtypes: &effective.subtypes,
        supertypes: &effective.supertypes,
        colors: &effective.colors,
        power: effective.power,
        toughness: effective.toughness,
        mana_value: state.mana_value(object_id),
        activated,
        attacking,
        blocking,
        token: card.is_some_and(CardInstance::is_token),
        entered_this_turn: state.entered_battlefield_this_turn(object_id),
        source_id,
        object_id,
        zone_timestamp: card.map_or(0, |card| card.zone_timestamp),
    };
    filters.iter().all(|filter| match filter {
        Filter::ManaValueAtMostControllerGraveyard => {
            let controller = state
                .objects
                .get(&object_id)
                .map(|card| card.controller().clone());
            controller.is_some_and(|controller| {
                state.mana_value(object_id) <= state.graveyard_size(&controller)
            })
        }
        _ => subject.matches(filter),
    })
}

#[cfg(test)]
fn mana_value_of(definition: &CardDefinition) -> u32 {
    definition
        .mana_cost
        .as_ref()
        .map_or(0, |cost| cost.mana_value())
}
