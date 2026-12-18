use crate::engine::actions::legality::{LIFE_CANNOT_CHANGE, NOT_ENOUGH_LIFE};
use crate::engine::actions::ActionError;
use crate::engine::legal_actions::LegalAction;
use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::mana::{
    ManaCost, ManaPool, ManaProduction, ManaRestriction, ManaSymbol, ManaType, PaymentError,
    SpendPurpose,
};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;
use crate::store::action::GameAction;

const SHORT_POOL_MANA: ManaType = ManaType::Colorless;

/// The engine's refusals that mean the bot tapped too little mana, split
/// the pool badly, or could not pay Phyrexian mana with life. The engine
/// lists spells without checking their costs, so these are the bot's
/// mistakes.
const PAYMENT_REFUSALS: [&str; 4] = [
    "this mana cost needs an explicit manaPayment",
    "not enough mana",
    NOT_ENOUGH_LIFE,
    LIFE_CANNOT_CHANGE,
];

pub(crate) const ALL_MANA_TYPES: [ManaType; 6] = [
    ManaType::Colorless,
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
];

pub(crate) fn is_payment_refusal(error: &ActionError) -> bool {
    let ActionError::Illegal(message) = error else {
        return false;
    };
    let payment_errors = [
        PaymentError::WrongPaymentCount.to_string(),
        PaymentError::InvalidPayment(String::new()).to_string(),
        PaymentError::InsufficientMana.to_string(),
    ];
    PAYMENT_REFUSALS
        .iter()
        .any(|refusal| message.starts_with(refusal))
        || payment_errors
            .iter()
            .any(|refusal| message.starts_with(refusal.as_str()))
}

/// A mana ability the engine listed, whose mana can pay for what the bot
/// is paying for.
#[derive(Debug, Clone)]
struct ListedAbility {
    index: usize,
    produced: Vec<ManaProduction>,
}

#[derive(Debug, Clone)]
pub(crate) struct ManaSource {
    pub(crate) object_id: ObjectId,
    pub(crate) ability_index: usize,
    /// Every mana ability the engine listed for the object.
    abilities: Vec<ListedAbility>,
    /// Whether one of the abilities costs life or deals damage to the
    /// player, such as Barbarian Ring's or Fiery Islet's.
    hurts: bool,
}

impl ManaSource {
    fn ability_making(&self, wanted: &[ManaType]) -> Option<usize> {
        self.abilities
            .iter()
            .find(|ability| {
                ability
                    .produced
                    .iter()
                    .any(|production| wanted.contains(&production.mana_type))
            })
            .map(|ability| ability.index)
    }

    fn tapped_for(&self, ability_index: usize) -> Self {
        Self {
            ability_index,
            ..self.clone()
        }
    }

    fn mana_types(&self) -> usize {
        ALL_MANA_TYPES
            .iter()
            .filter(|mana_type| self.ability_making(&[**mana_type]).is_some())
            .count()
    }
}

/// One source per object, so tapping one never makes another listed
/// source illegal.
pub(crate) fn mana_sources(actions: &[LegalAction]) -> Vec<ManaSource> {
    sources_keeping(actions, |production| production.restriction.is_none())
}

/// The sources of `mana_sources`, with the abilities whose mana can be
/// spent only on a creature spell of a chosen type when it can pay for the
/// spell (CR 106.6), such as Cavern of Souls tapped for an Eldrazi.
pub(crate) fn mana_sources_for_spell(
    actions: &[LegalAction],
    purpose: &SpendPurpose,
) -> Vec<ManaSource> {
    sources_keeping(actions, |production| match &production.restriction {
        None => true,
        Some(restriction @ ManaRestriction::CreatureOfChosenType { .. }) => {
            restriction.allows(purpose)
        }
        Some(_) => false,
    })
}

fn sources_keeping(
    actions: &[LegalAction],
    keeps: impl Fn(&ManaProduction) -> bool,
) -> Vec<ManaSource> {
    let mut sources: Vec<ManaSource> = vec![];
    for action in actions {
        let LegalAction::ActivateManaAbility {
            object_id,
            ability_index,
            mana_produced,
            ..
        } = action
        else {
            continue;
        };
        if !mana_produced.iter().all(&keeps) {
            continue;
        }
        let ability = ListedAbility {
            index: *ability_index,
            produced: mana_produced.clone(),
        };
        match sources
            .iter_mut()
            .find(|source| source.object_id == *object_id)
        {
            Some(source) => source.abilities.push(ability),
            None => sources.push(ManaSource {
                object_id: *object_id,
                ability_index: *ability_index,
                abilities: vec![ability],
                hurts: false,
            }),
        }
    }
    sources
}

/// The sources the player can tap and stay in the game, each with the
/// abilities that keep the player in it. A mana ability that costs life or
/// hurts its controller, such as Fiery Islet's "Pay 1 life" at 1 life, makes
/// the player lose as soon as state-based actions are checked (CR 704.5a),
/// and then every object of theirs leaves the game (CR 800.4a).
pub(crate) fn survivable_sources(
    state: &GameState,
    player: &str,
    sources: Vec<ManaSource>,
) -> Vec<ManaSource> {
    sources
        .into_iter()
        .filter_map(|source| {
            let object_id = source.object_id;
            let abilities: Vec<ListedAbility> = source
                .abilities
                .into_iter()
                .filter(|ability| !spends_another_permanent(state, object_id, ability.index))
                .filter(|ability| {
                    !can_hurt(state, object_id, ability.index)
                        || survives_tapping(state, player, object_id, ability.index)
                })
                .collect();
            let ability_index = abilities.first()?.index;
            let hurts = abilities
                .iter()
                .any(|ability| can_hurt(state, object_id, ability.index));
            Some(ManaSource {
                object_id,
                ability_index,
                abilities,
                hurts,
            })
        })
        .collect()
}

fn listed_ability(
    state: &GameState,
    object_id: ObjectId,
    ability_index: usize,
) -> Option<ActivatedAbility> {
    state.effective_card(object_id).and_then(|card| {
        card.activated_abilities(ZoneType::Battlefield)
            .into_iter()
            .nth(ability_index)
    })
}

/// A mana ability that sacrifices another permanent, such as Gilded
/// Goose's "{T}, Sacrifice a Food", can take the permanent that another
/// listed source needs. The bot leaves these alone, so tapping one source
/// never makes another one illegal.
fn spends_another_permanent(state: &GameState, object_id: ObjectId, ability_index: usize) -> bool {
    listed_ability(state, object_id, ability_index).is_some_and(|ability| {
        ability
            .costs
            .iter()
            .any(|cost| matches!(cost, AbilityCost::Sacrifice { .. }))
    })
}

fn can_hurt(state: &GameState, object_id: ObjectId, ability_index: usize) -> bool {
    listed_ability(state, object_id, ability_index).is_some_and(|ability| {
        matches!(ability.effect, AbilityEffect::AddManaWithEffect { .. })
            || ability
                .costs
                .iter()
                .any(|cost| matches!(cost, AbilityCost::PayLife(_)))
    })
}

fn survives_tapping(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> bool {
    let mut trial = state.clone();
    let tap = GameAction::ActivateManaAbility {
        object_id,
        ability_index,
        chosen_permanent: None,
        paying_for: None,
    };
    tap.apply(&mut trial, player).is_ok()
        && trial
            .living_turn_order
            .iter()
            .any(|living| living == player)
}

/// A source for each colored or colorless symbol first, tapped for the
/// ability that makes the mana of the symbol, then the rest. Sources that
/// cannot hurt the player come first, then those that make fewer types of
/// mana.
pub(crate) fn tapping_order(sources: &[ManaSource], cost: &ManaCost) -> Vec<ManaSource> {
    let mut by_fewest_types: Vec<&ManaSource> = sources.iter().collect();
    by_fewest_types.sort_by_cached_key(|source| (source.hurts, source.mana_types()));
    let wanted: Vec<Vec<ManaType>> = cost
        .symbols
        .iter()
        .map(symbol_mana_types)
        .filter(|types| !types.is_empty())
        .collect();
    let mut symbol_of: Vec<Option<usize>> = vec![None; by_fewest_types.len()];
    for symbol in 0..wanted.len() {
        let mut visited = vec![false; by_fewest_types.len()];
        assign_source(
            symbol,
            &wanted,
            &by_fewest_types,
            &mut symbol_of,
            &mut visited,
        );
    }
    let mut order: Vec<ManaSource> = vec![];
    for (symbol, types) in wanted.iter().enumerate() {
        let assigned = symbol_of.iter().position(|taken| *taken == Some(symbol));
        let tapped = assigned.and_then(|position| {
            let source = by_fewest_types[position];
            Some(source.tapped_for(source.ability_making(types)?))
        });
        order.extend(tapped);
    }
    order.extend(
        by_fewest_types
            .iter()
            .zip(&symbol_of)
            .filter(|(_, taken)| taken.is_none())
            .map(|(source, _)| (*source).clone()),
    );
    order
}

fn assign_source(
    symbol: usize,
    wanted: &[Vec<ManaType>],
    sources: &[&ManaSource],
    symbol_of: &mut [Option<usize>],
    visited: &mut [bool],
) -> bool {
    for (position, source) in sources.iter().enumerate() {
        if visited[position] || source.ability_making(&wanted[symbol]).is_none() {
            continue;
        }
        visited[position] = true;
        let is_free = match symbol_of[position] {
            None => true,
            Some(holder) => assign_source(holder, wanted, sources, symbol_of, visited),
        };
        if is_free {
            symbol_of[position] = Some(symbol);
            return true;
        }
    }
    false
}

fn symbol_mana_types(symbol: &ManaSymbol) -> Vec<ManaType> {
    match symbol {
        ManaSymbol::Colored(color)
        | ManaSymbol::Phyrexian(color)
        | ManaSymbol::MonocoloredHybrid(color)
        | ManaSymbol::HybridPhyrexian(color, _) => vec![ManaType::from(*color)],
        ManaSymbol::Hybrid(first, second) => {
            vec![ManaType::from(*first), ManaType::from(*second)]
        }
        ManaSymbol::Colorless | ManaSymbol::ColorlessHybrid(_) => vec![ManaType::Colorless],
        ManaSymbol::Generic(_) | ManaSymbol::Snow | ManaSymbol::X => vec![],
    }
}

fn symbol_mana_type(symbol: &ManaSymbol) -> Option<ManaType> {
    symbol_mana_types(symbol).first().copied()
}

/// The payment of `cost` from `pool` with each {X} paid as `x` mana, which
/// announces X as `x` (CR 107.3a). Mana the pool lacks is still named, so a
/// short pool fails as a payment and not as a smaller X.
pub(crate) fn payment_with_x(pool: &ManaPool, cost: &ManaCost, x: u32) -> Vec<Vec<ManaType>> {
    let mut payments = payment_from_pool(pool, &with_x_paid(cost, x));
    let x_mana = usize::try_from(x).unwrap_or(usize::MAX);
    for (symbol, payment) in cost.symbols.iter().zip(payments.iter_mut()) {
        if *symbol == ManaSymbol::X {
            payment.resize(x_mana, SHORT_POOL_MANA);
        }
    }
    payments
}

/// `cost` with each {X} as `x` generic mana.
pub(crate) fn with_x_paid(cost: &ManaCost, x: u32) -> ManaCost {
    ManaCost {
        symbols: cost
            .symbols
            .iter()
            .map(|symbol| match symbol {
                ManaSymbol::X => ManaSymbol::Generic(x),
                other => *other,
            })
            .collect(),
    }
}

/// A payment of `cost` out of `pool`, one entry per symbol. Colored symbols
/// are paid first so generic mana does not eat the colors they need. A
/// symbol the pool cannot pay gets no mana, and the engine refuses it.
pub(crate) fn payment_from_pool(pool: &ManaPool, cost: &ManaCost) -> Vec<Vec<ManaType>> {
    let mut left = pool.clone();
    let mut take = |mana_type: ManaType| left.spend(mana_type, 1).then_some(mana_type);
    let mut payments: Vec<Option<Vec<ManaType>>> = cost
        .symbols
        .iter()
        .map(|symbol| {
            symbol_mana_type(symbol)
                .filter(|_| !matches!(symbol, ManaSymbol::Hybrid(..)))
                .map(|mana_type| take(mana_type).into_iter().collect())
        })
        .collect();
    for (symbol, payment) in cost.symbols.iter().zip(payments.iter_mut()) {
        let paid = match symbol {
            ManaSymbol::Generic(amount) => (0..*amount)
                .filter_map(|_| ALL_MANA_TYPES.into_iter().find_map(&mut take))
                .collect(),
            ManaSymbol::Hybrid(first, second) => take(ManaType::from(*first))
                .or_else(|| take(ManaType::from(*second)))
                .into_iter()
                .collect(),
            _ => continue,
        };
        *payment = Some(paid);
    }
    payments
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect()
}
