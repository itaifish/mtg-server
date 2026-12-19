use std::collections::HashMap;

use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind, ObjectRef};
use crate::game::effect::ponza::PonzaEffect;
use crate::game::effect::{
    target_requirements, ControllerFilter, TargetKind, TargetSpec, Value, ANY_TARGET,
};
use crate::game::effect::{Effect, Filter};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

pub(super) const W: ManaSymbol = ManaSymbol::Colored(Color::White);
pub(super) const U: ManaSymbol = ManaSymbol::Colored(Color::Blue);
pub(super) const B: ManaSymbol = ManaSymbol::Colored(Color::Black);
pub(super) const R: ManaSymbol = ManaSymbol::Colored(Color::Red);
pub(super) const G: ManaSymbol = ManaSymbol::Colored(Color::Green);
pub(super) const M0: ManaSymbol = ManaSymbol::Generic(0);
pub(super) const M1: ManaSymbol = ManaSymbol::Generic(1);
pub(super) const M2: ManaSymbol = ManaSymbol::Generic(2);
pub(super) const M3: ManaSymbol = ManaSymbol::Generic(3);
pub(super) const M4: ManaSymbol = ManaSymbol::Generic(4);
pub(super) const M5: ManaSymbol = ManaSymbol::Generic(5);
pub(super) const M6: ManaSymbol = ManaSymbol::Generic(6);
pub(super) const M7: ManaSymbol = ManaSymbol::Generic(7);
pub(super) const M8: ManaSymbol = ManaSymbol::Generic(8);
pub(super) const M10: ManaSymbol = ManaSymbol::Generic(10);
pub(super) const X: ManaSymbol = ManaSymbol::X;
pub(super) const C: ManaSymbol = ManaSymbol::Colorless;

pub(super) const FIRST_TARGET: usize = 0;
/// CR 208.2: the printed `*` of a power or toughness that an ability of the
/// card sets.
pub(super) const STAR: i32 = 0;

const CHARGE: &str = "charge";

const MANA_DORK_POWER: i32 = 1;
const MANA_DORK_TOUGHNESS: i32 = 1;

/// CR 107.4a, 107.4c: the letter inside the braces of each mana symbol.
pub(super) const MANA_TYPE_LETTERS: [(ManaType, &str); 6] = [
    (ManaType::White, "W"),
    (ManaType::Blue, "U"),
    (ManaType::Black, "B"),
    (ManaType::Red, "R"),
    (ManaType::Green, "G"),
    (ManaType::Colorless, "C"),
];

const MISSING_MANA_TYPE_LETTER: &str = "MANA_TYPE_LETTERS has no row for this mana type";

pub(super) fn mana_type_letter(mana_type: ManaType) -> &'static str {
    MANA_TYPE_LETTERS
        .iter()
        .find(|(candidate, _)| *candidate == mana_type)
        .map(|(_, letter)| *letter)
        .expect(MISSING_MANA_TYPE_LETTER)
}

pub(super) fn cost(symbols: &[ManaSymbol]) -> ManaCost {
    ManaCost {
        symbols: symbols.to_vec(),
    }
}

pub(super) fn subtypes(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

pub(super) fn on_battlefield<T>(abilities: Vec<T>) -> HashMap<ZoneType, Vec<T>> {
    HashMap::from([(ZoneType::Battlefield, abilities)])
}

/// `Filter::HasType` holds the type's `Debug` name, which is what
/// `card_matches_filters` compares it with.
pub(super) fn has_type(card_type: CardType) -> Filter {
    Filter::HasType(format!("{card_type:?}"))
}

pub(super) fn basic_land(name: &str, oracle_id: &str) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&[name]),
        supertypes: vec![Supertype::Basic],
        ..Default::default()
    }
}

pub(super) fn vanilla(
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
    power: i32,
    toughness: i32,
    creature_types: &[&str],
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        colors: colors.to_vec(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(creature_types),
        power: Some(power),
        toughness: Some(toughness),
        ..Default::default()
    }
}

pub(super) fn instant(
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
    effect: Effect,
) -> CardDefinition {
    spell(
        CardType::Instant,
        name,
        oracle_id,
        mana_cost,
        colors,
        effect,
    )
}

pub(super) fn sorcery(
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
    effect: Effect,
) -> CardDefinition {
    spell(
        CardType::Sorcery,
        name,
        oracle_id,
        mana_cost,
        colors,
        effect,
    )
}

fn spell(
    card_type: CardType,
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
    effect: Effect,
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        colors: colors.to_vec(),
        card_types: vec![card_type],
        spell_effect: Some(effect),
        ..Default::default()
    }
}

/// A 1/1 creature with "{T}: Add one mana of type `produces`."
pub(super) fn mana_dork(
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
    creature_types: &[&str],
    produces: ManaType,
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        colors: colors.to_vec(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(creature_types),
        power: Some(MANA_DORK_POWER),
        toughness: Some(MANA_DORK_TOUGHNESS),
        rules_text: format!("{{T}}: Add {{{}}}.", mana_type_letter(produces)),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(produces)]),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn card(
    card_type: CardType,
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        card_types: vec![card_type],
        ..Default::default()
    }
}

pub(super) fn artifact(name: &str, oracle_id: &str, mana_cost: ManaCost) -> CardDefinition {
    card(CardType::Artifact, name, oracle_id, mana_cost)
}

pub(super) fn statics(abilities: Vec<StaticAbility>) -> Abilities {
    Abilities {
        static_abilities: on_battlefield(abilities),
        ..Default::default()
    }
}

pub(super) fn triggered(
    trigger: TriggerEvent,
    filters: Vec<TriggerFilter>,
    effect: Effect,
    description: &str,
) -> TriggeredAbility {
    TriggeredAbility {
        trigger,
        filters,
        needs_targets: !target_requirements(&effect).is_empty(),
        target_optional: false,
        effect,
        description: description.into(),
    }
}

pub(super) fn enters(effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        effect,
        description,
    )
}

pub(super) fn chosen(index: usize, kinds: Vec<TargetKind>) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: kinds,
    }
}

pub(super) fn filter(extended: ExtendedFilter) -> Filter {
    Filter::Extended(extended)
}

pub(super) fn not(filter: Filter) -> Filter {
    Filter::Extended(ExtendedFilter::Not(Box::new(filter)))
}

pub(super) fn card_type(card_type: CardType) -> Filter {
    filter(ExtendedFilter::CardType(card_type))
}

pub(super) fn colored() -> Filter {
    filter(ExtendedFilter::Colored)
}

pub(super) fn restricted(
    kind: TargetKind,
    controller: ControllerFilter,
    filters: Vec<Filter>,
) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller,
        filters,
    })
}

/// CR 115.4
pub(super) fn any_target() -> Vec<TargetKind> {
    ANY_TARGET.to_vec()
}

pub(super) fn charge() -> CounterType {
    CounterType::Named(CHARGE.into())
}

pub(super) fn enters_with(counter: CounterType, count: Value) -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersWithValue { counter, count },
        is_self_replacement: true,
    }
}

/// CR 702.21a: "Ward\u{2014}Pay `life` life."
pub(super) fn ward_pay_life(life: u32, description: &str) -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::BecomesTarget,
        filters: vec![TriggerFilter::ControlledBy(TriggerPlayerRef::Opponent)],
        effect: PonzaEffect::CounterUnlessPaysLife {
            entry: ObjectRef::EventObject,
            life,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: description.into(),
    }
}
