use std::collections::BTreeSet;

use crate::engine::actions::ActionError;
use crate::engine::legal_actions::LegalAction;
use crate::game::card::ObjectId;
use crate::game::mana::{ManaCost, ManaPool, ManaProduction, ManaSymbol, ManaType, PaymentError};

/// The engine's refusals that mean the bot tapped too little mana, split
/// the pool badly, or could not pay Phyrexian mana with life. The engine
/// lists spells without checking their costs, so these are the bot's
/// mistakes.
const PAYMENT_REFUSALS: [&str; 3] = [
    "this mana cost needs an explicit manaPayment",
    "not enough mana",
    "not enough life to pay",
];

const ALL_MANA_TYPES: [ManaType; 6] = [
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
