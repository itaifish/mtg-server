use std::collections::BTreeSet;

use crate::engine::actions::ActionError;
use crate::engine::legal_actions::LegalAction;
use crate::game::ability::{AbilityCost, AbilityEffect};
use crate::game::card::ObjectId;
use crate::game::mana::{ManaCost, ManaPool, ManaProduction, ManaSymbol, ManaType, PaymentError};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;
use crate::store::action::GameAction;

const SHORT_POOL_MANA: ManaType = ManaType::Colorless;

/// The engine's refusals that mean the bot tapped too little mana, split
/// the pool badly, or could not pay Phyrexian mana with life. The engine
/// lists spells without checking their costs, so these are the bot's
/// mistakes.
const PAYMENT_REFUSALS: [&str; 3] = [
    "this mana cost needs an explicit manaPayment",
    "not enough mana",
    "not enough life to pay",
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

/// A mana ability the engine listed, with no restriction on what the mana
/// pays for.
#[derive(Debug, Clone)]
pub(crate) struct ManaSource {
    pub(crate) object_id: ObjectId,
    pub(crate) ability_index: usize,
    produced: Vec<ManaProduction>,
}

/// One listed mana ability per object, so tapping one never makes another
/// listed source illegal.
pub(crate) fn mana_sources(actions: &[LegalAction]) -> Vec<ManaSource> {
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    actions
        .iter()
        .filter_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced,
                ..
            } if mana_produced
                .iter()
                .all(|production| production.restriction.is_none()) =>
            {
                Some(ManaSource {
                    object_id: *object_id,
                    ability_index: *ability_index,
                    produced: mana_produced.clone(),
                })
            }
            _ => None,
        })
        .filter(|source| seen.insert(source.object_id))
        .collect()
}

/// The sources the player can tap and stay in the game. A mana ability
/// that costs life or hurts its controller, such as Fiery Islet's "Pay 1
/// life" at 1 life, makes the player lose as soon as state-based actions
/// are checked (CR 704.5a), and then every object of theirs leaves the game
/// (CR 800.4a).
pub(crate) fn survivable_sources(
    state: &GameState,
    player: &str,
    sources: Vec<ManaSource>,
) -> Vec<ManaSource> {
    sources
        .into_iter()
        .filter(|source| !spends_another_permanent(state, source))
        .filter(|source| !can_hurt(state, source) || survives_tapping(state, player, source))
        .collect()
}

/// A mana ability that sacrifices another permanent, such as Gilded
/// Goose's "{T}, Sacrifice a Food", can take the permanent that another
/// listed source needs. The bot leaves these alone, so tapping one source
/// never makes another one illegal.
fn spends_another_permanent(state: &GameState, source: &ManaSource) -> bool {
    state
        .effective_card(source.object_id)
        .and_then(|card| {
            card.activated_abilities(ZoneType::Battlefield)
                .into_iter()
                .nth(source.ability_index)
        })
        .is_some_and(|ability| {
            ability
                .costs
                .iter()
                .any(|cost| matches!(cost, AbilityCost::Sacrifice { .. }))
        })
}

fn can_hurt(state: &GameState, source: &ManaSource) -> bool {
    state
        .effective_card(source.object_id)
        .and_then(|card| {
            card.activated_abilities(ZoneType::Battlefield)
                .into_iter()
                .nth(source.ability_index)
        })
        .is_some_and(|ability| {
            matches!(ability.effect, AbilityEffect::AddManaWithEffect { .. })
                || ability
                    .costs
                    .iter()
                    .any(|cost| matches!(cost, AbilityCost::PayLife(_)))
        })
}

fn survives_tapping(state: &GameState, player: &str, source: &ManaSource) -> bool {
    let mut trial = state.clone();
    let tap = GameAction::ActivateManaAbility {
        object_id: source.object_id,
        ability_index: source.ability_index,
        chosen_permanent: None,
        paying_for: None,
    };
    tap.apply(&mut trial, player).is_ok()
        && trial
            .living_turn_order
            .iter()
            .any(|living| living == player)
}

/// A source for each colored or colorless symbol first, then the rest in
/// the engine's order.
pub(crate) fn tapping_order(sources: &[ManaSource], cost: &ManaCost) -> Vec<ManaSource> {
    let mut order: Vec<ManaSource> = vec![];
    let mut used: BTreeSet<ObjectId> = BTreeSet::new();
    for needed in cost.symbols.iter().filter_map(symbol_mana_type) {
        let source = sources.iter().find(|source| {
            !used.contains(&source.object_id)
                && source
                    .produced
                    .iter()
                    .any(|production| production.mana_type == needed)
        });
        if let Some(source) = source {
            used.insert(source.object_id);
            order.push(source.clone());
        }
    }
    order.extend(
        sources
            .iter()
            .filter(|source| used.insert(source.object_id))
            .cloned(),
    );
    order
}

fn symbol_mana_type(symbol: &ManaSymbol) -> Option<ManaType> {
    match symbol {
        ManaSymbol::Colored(color)
        | ManaSymbol::Phyrexian(color)
        | ManaSymbol::MonocoloredHybrid(color)
        | ManaSymbol::Hybrid(color, _)
        | ManaSymbol::HybridPhyrexian(color, _) => Some(ManaType::from(*color)),
        ManaSymbol::Colorless | ManaSymbol::ColorlessHybrid(_) => Some(ManaType::Colorless),
        ManaSymbol::Generic(_) | ManaSymbol::Snow | ManaSymbol::X => None,
    }
}

/// A payment of `cost` out of `pool`, one entry per symbol. Colored symbols
/// are paid first so generic mana does not eat the colors they need. A
/// symbol the pool cannot pay gets no mana, and the engine refuses it.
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
