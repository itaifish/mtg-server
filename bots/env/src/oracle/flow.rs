//! Oracle layer 2: whether a mana cost can be paid from the mana pool and the
//! mana abilities a player can still activate. The payment is a max-flow
//! from mana to cost symbols, where each mana goes to one symbol it may pay.
//!
//! A symbol with two kinds of payment, such as `{2/W}` (one white or two of
//! any) or a Phyrexian `{B/P}` (one black or 2 life), is not a flow edge, so
//! the oracle tries each way of paying those symbols. A source whose
//! abilities add more than one mana, such as Urza's Tower, is tried with
//! each of its abilities and untapped.

use std::collections::VecDeque;

use mtg_engine::game::mana::{Color, ManaCost, ManaSymbol, ManaType, SymbolPayment};

/// The six mana types, in the order the type sets below use as bits.
const MANA_TYPES: [ManaType; 6] = [
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
    ManaType::Colorless,
];
const ANY_TYPE: TypeSet = TypeSet(0b11_1111);
/// CR 107.4f: a Phyrexian symbol paid with life costs 2 life.
const PHYREXIAN_LIFE: i64 = 2;
/// CR 107.4e: the generic half of `{2/W}` is two mana.
const MONOCOLORED_HYBRID_GENERIC: u32 = 2;
/// More ways than this to pay the symbols with two kinds of payment, or to
/// choose the abilities of sources that add more than one mana, are not
/// tried, and the cost reads as one the oracle cannot model.
const MOST_BRANCHES: usize = 4_096;

/// The mana types one mana may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TypeSet(u8);

impl TypeSet {
    pub(crate) fn of(mana_type: ManaType) -> Self {
        let bit = MANA_TYPES
            .iter()
            .position(|known| *known == mana_type)
            .expect("MANA_TYPES lists every mana type");
        Self(1 << bit)
    }

    pub(crate) fn bits(self) -> u8 {
        self.0
    }

    fn color(color: Color) -> Self {
        Self::of(ManaType::from(color))
    }

    fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// A mana source the player can activate once: one ability's mana each.
/// An ability whose mana cannot pay for this cost adds an empty bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) bundles: Vec<Vec<ManaType>>,
}

impl Source {
    /// Whether every ability adds at most one mana, so the source is one
    /// flexible mana in the flow.
    fn is_single(&self) -> bool {
        self.bundles.iter().all(|bundle| bundle.len() <= 1)
    }

    fn types(&self) -> TypeSet {
        self.bundles
            .iter()
            .flatten()
            .fold(TypeSet(0), |types, mana_type| {
                types.union(TypeSet::of(*mana_type))
            })
    }
}

/// What a payment can use: the pool's mana that may pay this cost, the
/// sources still untapped, and the life the player can pay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Supply {
    pub(crate) pool: Vec<ManaType>,
    pub(crate) sources: Vec<Source>,
    pub(crate) life: i64,
}

/// The cost could not be modeled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unmodeled(pub(crate) String);

/// One way to pay the symbols: the mana each needs, with the index of
/// the symbol it pays, and the life paid.
#[derive(Debug, Clone, Default)]
struct Demand {
    units: Vec<TypeSet>,
    symbols: Vec<usize>,
    life: i64,
}

/// Every way to pay the symbols of `cost` with `x` as X.
fn demands(cost: &ManaCost, x: u32) -> Result<Vec<Demand>, Unmodeled> {
    let mut ways = vec![Demand::default()];
    for (index, symbol) in cost.symbols.iter().enumerate() {
        let options: Vec<(Vec<TypeSet>, i64)> = match *symbol {
            ManaSymbol::Colored(color) => vec![(vec![TypeSet::color(color)], 0)],
            ManaSymbol::Generic(amount) => vec![(vec![ANY_TYPE; amount as usize], 0)],
            ManaSymbol::Colorless => vec![(vec![TypeSet::of(ManaType::Colorless)], 0)],
            ManaSymbol::Hybrid(first, second) => {
                vec![(vec![TypeSet::color(first).union(TypeSet::color(second))], 0)]
            }
            ManaSymbol::ColorlessHybrid(color) => vec![(
                vec![TypeSet::color(color).union(TypeSet::of(ManaType::Colorless))],
                0,
            )],
            ManaSymbol::MonocoloredHybrid(color) => vec![
                (vec![TypeSet::color(color)], 0),
                (vec![ANY_TYPE; MONOCOLORED_HYBRID_GENERIC as usize], 0),
            ],
            ManaSymbol::Phyrexian(color) => {
                vec![(vec![TypeSet::color(color)], 0), (vec![], PHYREXIAN_LIFE)]
            }
            ManaSymbol::HybridPhyrexian(first, second) => vec![
                (vec![TypeSet::color(first).union(TypeSet::color(second))], 0),
                (vec![], PHYREXIAN_LIFE),
            ],
            ManaSymbol::X => vec![(vec![ANY_TYPE; x as usize], 0)],
            ManaSymbol::Snow => return Err(Unmodeled("a snow mana symbol".into())),
        };
        if ways.len() * options.len() > MOST_BRANCHES {
            return Err(Unmodeled(
                "too many ways to pay hybrid or Phyrexian symbols".into(),
            ));
        }
        ways = ways
            .into_iter()
            .flat_map(|way| {
                options.iter().map(move |(units, life)| {
                    let mut way = way.clone();
                    way.units.extend(units.iter().copied());
                    way.symbols.extend(std::iter::repeat_n(index, units.len()));
                    way.life += life;
                    way
                })
            })
            .collect();
    }
    Ok(ways)
}

/// Whether bundle `big` holds every mana of bundle `small`.
fn holds(big: &[ManaType], small: &[ManaType]) -> bool {
    MANA_TYPES.iter().all(|mana_type| {
        let count = |bundle: &[ManaType]| bundle.iter().filter(|mana| *mana == mana_type).count();
        count(big) >= count(small)
    })
}

/// The bundles of a source that no other of its bundles holds. More mana
/// never makes a cost harder to pay, so the others need no trial.
fn largest(bundles: &[Vec<ManaType>]) -> Vec<Vec<ManaType>> {
    let mut sorted: Vec<Vec<ManaType>> = bundles
        .iter()
        .filter(|bundle| !bundle.is_empty())
        .map(|bundle| {
            let mut bundle = bundle.clone();
            bundle.sort_by_key(|mana| TypeSet::of(*mana));
            bundle
        })
        .collect();
    sorted.sort_by_key(|bundle| std::cmp::Reverse(bundle.len()));
    sorted.dedup();
    let mut kept: Vec<Vec<ManaType>> = vec![];
    for bundle in sorted {
        if !kept.iter().any(|known| holds(known, &bundle)) {
            kept.push(bundle);
        }
    }
    kept
}

/// The ways `count` alike sources can each add one of `options` bundles or
/// nothing, as the mana they add together.
fn group_choices(options: &[Vec<ManaType>], count: usize) -> Vec<Vec<ManaType>> {
    let mut ways: Vec<(Vec<ManaType>, usize)> = vec![(vec![], 0)];
    for option in options {
        let mut next = vec![];
        for (mana, used) in &ways {
            for taken in 0..=(count - used) {
                let mut mana = mana.clone();
                for _ in 0..taken {
                    mana.extend(option.iter().copied());
                }
                next.push((mana, used + taken));
            }
        }
        ways = next;
    }
    ways.into_iter().map(|(mana, _)| mana).collect()
}

/// The fixed mana of each choice of abilities for the sources that add more
/// than one mana. Alike sources, such as two Urza's Towers, are one group,
/// so the choices count how many of the group add each bundle.
fn multi_choices(sources: &[&Source]) -> Result<Vec<Vec<ManaType>>, Unmodeled> {
    let mut groups: Vec<(Vec<Vec<ManaType>>, usize)> = vec![];
    for source in sources {
        let options = largest(&source.bundles);
        match groups.iter_mut().find(|(known, _)| *known == options) {
            Some((_, count)) => *count += 1,
            None => groups.push((options, 1)),
        }
    }
    let mut choices: Vec<Vec<ManaType>> = vec![vec![]];
    for (options, count) in groups {
        let group = group_choices(&options, count);
        if choices.len() * group.len() > MOST_BRANCHES {
            return Err(Unmodeled(
                "too many sources that add more than one mana".into(),
            ));
        }
        choices = choices
            .into_iter()
            .flat_map(|chosen| {
                group.iter().map(move |added| {
                    let mut chosen = chosen.clone();
                    chosen.extend(added.iter().copied());
                    chosen
                })
            })
            .collect();
    }
    Ok(choices)
}

/// A flow network on at most a few dozen nodes.
struct Network {
    capacity: Vec<Vec<i64>>,
}

impl Network {
    fn new(nodes: usize) -> Self {
        Self {
            capacity: vec![vec![0; nodes]; nodes],
        }
    }

    fn add(&mut self, from: usize, to: usize, capacity: i64) {
        self.capacity[from][to] += capacity;
    }

    /// Edmonds-Karp: the largest flow from `source` to `sink`.
    fn max_flow(&mut self, source: usize, sink: usize) -> i64 {
        let nodes = self.capacity.len();
        let mut total = 0;
        loop {
            let mut parent = vec![usize::MAX; nodes];
            parent[source] = source;
            let mut queue = VecDeque::from([source]);
            while let Some(node) = queue.pop_front() {
                for next in 0..nodes {
                    if parent[next] == usize::MAX && self.capacity[node][next] > 0 {
                        parent[next] = node;
                        queue.push_back(next);
                    }
                }
            }
            if parent[sink] == usize::MAX {
                return total;
            }
            let mut bottleneck = i64::MAX;
            let mut node = sink;
            while node != source {
                bottleneck = bottleneck.min(self.capacity[parent[node]][node]);
                node = parent[node];
            }
            let mut node = sink;
            while node != source {
                self.capacity[parent[node]][node] -= bottleneck;
                self.capacity[node][parent[node]] += bottleneck;
                node = parent[node];
            }
            total += bottleneck;
        }
    }
}

/// Whether `supply` (fixed mana and flexible mana, each with the types it
/// may be) covers every unit of `demand`.
fn covers(fixed: &[TypeSet], demand: &[TypeSet]) -> bool {
    if fixed.len() < demand.len() {
        return false;
    }
    let mut supplies: Vec<(TypeSet, i64)> = vec![];
    for types in fixed {
        match supplies.iter_mut().find(|(known, _)| known == types) {
            Some((_, count)) => *count += 1,
            None => supplies.push((*types, 1)),
        }
    }
    let mut needs: Vec<(TypeSet, i64)> = vec![];
    for types in demand {
        match needs.iter_mut().find(|(known, _)| known == types) {
            Some((_, count)) => *count += 1,
            None => needs.push((*types, 1)),
        }
    }
    let source = 0;
    let sink = 1;
    let first_supply = 2;
    let first_need = first_supply + supplies.len();
    let mut network = Network::new(first_need + needs.len());
    for (index, (types, count)) in supplies.iter().enumerate() {
        network.add(source, first_supply + index, *count);
        for (need_index, (wanted, _)) in needs.iter().enumerate() {
            if types.meets(*wanted) {
                network.add(first_supply + index, first_need + need_index, *count);
            }
        }
    }
    for (index, (_, count)) in needs.iter().enumerate() {
        network.add(first_need + index, sink, *count);
    }
    let wanted: i64 = needs.iter().map(|(_, count)| count).sum();
    network.max_flow(source, sink) == wanted
}

/// Whether `supply` can pay `cost` with `x` as X.
pub(crate) fn payable(cost: &ManaCost, x: u32, supply: &Supply) -> Result<bool, Unmodeled> {
    let (single, multi): (Vec<&Source>, Vec<&Source>) =
        supply.sources.iter().partition(|source| source.is_single());
    let flexible: Vec<TypeSet> = single
        .iter()
        .map(|source| source.types())
        .filter(|types| types.0 != 0)
        .collect();
    let pool: Vec<TypeSet> = supply.pool.iter().map(|mana| TypeSet::of(*mana)).collect();
    let choices = multi_choices(&multi)?;
    for demand in demands(cost, x)? {
        if demand.life > supply.life {
            continue;
        }
        for chosen in &choices {
            let fixed: Vec<TypeSet> = pool
                .iter()
                .copied()
                .chain(chosen.iter().map(|mana| TypeSet::of(*mana)))
                .chain(flexible.iter().copied())
                .collect();
            if covers(&fixed, &demand.units) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// A payment of each symbol of `cost` from exactly the mana in `pool`, as
/// the engine takes an explicit payment: one entry per symbol, with the
/// mana types that pay it. A Phyrexian symbol paid with life has no mana.
/// `None` when the pool cannot pay.
pub(crate) fn assignment(
    cost: &ManaCost,
    x: u32,
    pool: &[ManaType],
    life: i64,
) -> Result<Option<Vec<SymbolPayment>>, Unmodeled> {
    for demand in demands(cost, x)? {
        if demand.life > life || demand.units.len() > pool.len() {
            continue;
        }
        let source = 0;
        let sink = 1;
        let first_supply = 2;
        let first_need = first_supply + pool.len();
        let mut network = Network::new(first_need + demand.units.len());
        for (index, mana) in pool.iter().enumerate() {
            network.add(source, first_supply + index, 1);
            for (need, wanted) in demand.units.iter().enumerate() {
                if TypeSet::of(*mana).meets(*wanted) {
                    network.add(first_supply + index, first_need + need, 1);
                }
            }
        }
        for need in 0..demand.units.len() {
            network.add(first_need + need, sink, 1);
        }
        let wanted = i64::try_from(demand.units.len()).unwrap_or(i64::MAX);
        if network.max_flow(source, sink) != wanted {
            continue;
        }
        let mut payments: Vec<SymbolPayment> = cost
            .symbols
            .iter()
            .map(|_| SymbolPayment { paid_with: vec![] })
            .collect();
        for (need, symbol) in demand.symbols.iter().enumerate() {
            let paid = (0..pool.len())
                .find(|index| network.capacity[first_need + need][first_supply + index] > 0);
            if let Some(index) = paid {
                payments[*symbol].paid_with.push(pool[index]);
            }
        }
        return Ok(Some(payments));
    }
    Ok(None)
}

#[cfg(test)]
#[path = "flow_test.rs"]
mod tests;
